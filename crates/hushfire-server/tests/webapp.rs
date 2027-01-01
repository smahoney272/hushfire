//! The server sends the web app: a release that's nobody's, made this instance's
//! ([ADR 0172](../../../docs/adr/0172-serving-the-app.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fs;
use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::config::{
    ENV_APP, ENV_DATABASE_URL, ENV_SMTP_URL, ENV_VALKEY_URL, InstanceConfig, VoiceConfig,
};
use hushfire_server::webapp::{WebApp, WebAppError};
use hushfire_server::{AppState, db, router, valkey};
use tower::ServiceExt;

const PAGE: &str = include_str!("../../../apps/web/index.html");
const WORKER: &str = "precache([{url:\"index.html\",revision:\"0\"},\
    {url:\"brand/lantern.svg\",revision:\"0\"},{url:\"assets/a-1.js\",revision:null},\
    {url:\"manifest.webmanifest\",revision:\"0\"},{url:\"brand/lantern.svg\",revision:\"0\"}])";

/// A release of the app in `app`, and an instance's files in `instance`.
fn files(at: &Path) {
    let put = |path: &str, text: &str| {
        let path = at.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("app/index.html", PAGE);
    put("app/manifest.webmanifest", "{}");
    put("app/sw.js", WORKER);
    put("app/workbox-1.js", "workbox");
    put("app/assets/a-1.js", "the app");
    put("app/assets/a-1.js.br", "the app, smaller");
    put("app/brand/lantern-maskable.svg", "<svg>release</svg>");
    let instance = include_str!("../fixtures/instance/complete.toml").to_owned()
        + "\n[copy]\nen = \"copy.en.ftl\"\n";
    put("instance/instance.toml", &instance);
    put(
        "instance/copy.en.ftl",
        "space = club\n    .plural = clubs\n",
    );
    put("instance/brand/lantern.svg", "<svg>ours</svg>");
    put("instance/brand/private.svg", "<svg>ours alone</svg>");
}

fn config(at: &Path) -> InstanceConfig {
    let app = at.join("app").to_str().unwrap().to_owned();
    InstanceConfig::from_file(&at.join("instance/instance.toml"), |name| match name {
        ENV_APP => Some(app.clone()),
        ENV_DATABASE_URL => Some("postgres://never-public@127.0.0.1:1/none".to_owned()),
        ENV_SMTP_URL => Some("smtp://never-public@127.0.0.1:1".to_owned()),
        ENV_VALKEY_URL => Some("redis://:never-public@127.0.0.1:1".to_owned()),
        _ => None,
    })
    .unwrap()
}

/// The server's routes. Nothing here needs a database.
fn serving(config: &InstanceConfig) -> Router {
    let mut state = AppState::new(
        db::connect_lazy(&config.database).unwrap(),
        valkey::Valkey::connect_lazy(&config.valkey).unwrap(),
        config.tenant.clone(),
        config.public.clone(),
    );
    state.app = WebApp::open(config).unwrap();
    router(state)
}

async fn ask(server: &Router, path: &str, headers: &[(&str, &str)]) -> Response<Body> {
    let mut request = Request::get(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    server.clone().oneshot(request).await.unwrap()
}

async fn text(response: Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn header<'a>(response: &'a Response<Body>, name: &str) -> &'a str {
    response
        .headers()
        .get(name)
        .map_or("", |v| v.to_str().unwrap())
}

/// What a browser says it takes when it opens a page.
const OPENS: (&str, &str) = ("accept", "text/html,application/xhtml+xml,*/*;q=0.8");

#[tokio::test]
async fn every_page_is_the_app_with_the_instances_name_on_it_and_none_of_its_secrets() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let server = serving(&config(at.path()));
    for path in ["/", "/index.html", "/online/abc", "/games/now?when=soon"] {
        let answer = ask(&server, path, &[OPENS]).await;
        assert_eq!(answer.status(), StatusCode::OK, "{path}");
        assert_eq!(header(&answer, "cache-control"), "no-cache");
        assert_eq!(header(&answer, "x-content-type-options"), "nosniff");
        assert_eq!(header(&answer, "referrer-policy"), "same-origin");
        assert!(header(&answer, "content-security-policy").contains("default-src 'self'"));
        let page = text(answer).await;
        assert!(page.contains("<title>The Lantern Club</title>"), "{page}");
        assert!(page.contains("space = club"), "its own words");
        for hidden in ["never-public", "postgres", "%INSTANCE_"] {
            assert!(!page.contains(hidden), "{hidden} is in the page");
        }
    }
}

#[tokio::test]
async fn an_address_the_server_doesnt_know_isnt_taken_for_a_page_when_the_app_asks_it() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let server = serving(&config(at.path()));
    for path in [
        "/api/nothing",
        "/rooms/a/b/c",
        "/health/none",
        "/assets/old-2.js",
    ] {
        let answer = ask(&server, path, &[OPENS]).await;
        assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{path}");
    }
    let picture = ask(&server, "/missing.png", &[("accept", "image/*")]).await;
    assert_eq!(picture.status(), StatusCode::NOT_FOUND);
    let post = Request::post("/online").body(Body::empty()).unwrap();
    let answer = server.clone().oneshot(post).await.unwrap();
    assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn files_named_for_what_they_hold_are_kept_and_sent_small() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let server = serving(&config(at.path()));
    let asset = ask(
        &server,
        "/assets/a-1.js",
        &[("accept-encoding", "gzip, br")],
    )
    .await;
    assert_eq!(header(&asset, "content-encoding"), "br");
    assert!(header(&asset, "cache-control").contains("immutable"));
    assert_eq!(text(asset).await, "the app, smaller");
    let other = ask(&server, "/workbox-1.js", &[]).await;
    assert_eq!(header(&other, "cache-control"), "no-cache");
    assert_eq!(text(other).await, "workbox");
}

#[tokio::test]
async fn the_instances_pictures_come_from_beside_its_file_and_nothing_else_does() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let server = serving(&config(at.path()));
    let ours = ask(&server, "/brand/lantern.svg", &[]).await;
    assert_eq!(header(&ours, "content-type"), "image/svg+xml");
    assert_eq!(text(ours).await, "<svg>ours</svg>");
    let releases = ask(&server, "/brand/lantern-maskable.svg", &[]).await;
    assert_eq!(text(releases).await, "<svg>release</svg>");
    for path in [
        "/brand/private.svg",
        "/instance.toml",
        "/../instance/instance.toml",
        "/%2e%2e/instance/instance.toml",
        "/..%2finstance%2finstance.toml",
        "/..%5cinstance%5cinstance.toml",
    ] {
        let answer = ask(&server, path, &[]).await;
        assert!(answer.status().is_client_error(), "{path}");
        assert!(!text(answer).await.contains("never-public"), "{path}");
    }
}

#[tokio::test]
async fn a_phone_fetches_the_page_again_only_when_the_instance_changes() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let before = config(at.path());
    let server = serving(&before);
    let page = ask(&server, "/", &[OPENS]).await;
    let tag = header(&page, "etag").to_owned();
    let again = ask(&server, "/", &[OPENS, ("if-none-match", &tag)]).await;
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    let worker = text(ask(&server, "/sw.js", &[]).await).await;
    assert!(!worker.contains("revision:\"0\""), "{worker}");
    assert!(worker.contains("{url:\"assets/a-1.js\",revision:null}"));

    let same = text(ask(&serving(&before), "/sw.js", &[]).await).await;
    assert_eq!(worker, same, "a restart changes nothing");
    let mut after = before;
    after.public.identity.name = "The Lantern Society".to_owned();
    let server = serving(&after);
    assert_ne!(worker, text(ask(&server, "/sw.js", &[]).await).await);
    let page = ask(&server, "/", &[OPENS, ("if-none-match", &tag)]).await;
    assert_eq!(page.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_server_that_isnt_given_the_app_sends_none() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let mut config = config(at.path());
    config.app = None;
    let answer = ask(&serving(&config), "/", &[OPENS]).await;
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_page_may_reach_the_voice_server() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let mut config = config(at.path());
    config.voice = Some(Box::new(VoiceConfig {
        url: "wss://voice.example.org".parse().unwrap(),
        api_url: "http://livekit:7880".parse().unwrap(),
        api_key: "key".to_owned(),
        api_secret: hushfire_server::config::Secret::new("never-public".to_owned()),
    }));
    let page = ask(&serving(&config), "/", &[OPENS]).await;
    let policy = header(&page, "content-security-policy");
    assert!(policy.contains("wss://voice.example.org"), "{policy}");
    assert!(!policy.contains("livekit"), "{policy}");
}

#[test]
fn an_app_built_for_one_instance_is_refused_and_so_is_an_empty_folder() {
    let at = tempfile::tempdir().unwrap();
    files(at.path());
    let config = config(at.path());
    fs::write(at.path().join("app/index.html"), "<title>Someone's</title>").unwrap();
    let refused = WebApp::open(&config).unwrap_err();
    assert!(matches!(refused, WebAppError::NotARelease(_)), "{refused}");
    fs::remove_file(at.path().join("app/index.html")).unwrap();
    let refused = WebApp::open(&config).unwrap_err();
    assert!(matches!(refused, WebAppError::Read { .. }), "{refused}");
}
