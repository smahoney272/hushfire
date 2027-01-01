//! Serving the web app ([ADR 0172](../../../docs/adr/0172-serving-the-app.md)).
//!
//! A release has one build of the app for every instance. The server reads it when it starts, puts in what's the
//! instance's own (its name, colours, words and pictures), and sends it from the address everything else is at. An
//! instance can still build the app itself and have a web server send it: this is on only if [`ENV_APP`](crate::config::ENV_APP)
//! names a folder.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::header::{
    ACCEPT, ALLOW, CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, ETAG, IF_NONE_MATCH,
    REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::AppState;
use crate::config::InstanceConfig;

mod page;

use page::{Brand, kind_of};

const PAGE: &str = "index.html";
const MANIFEST: &str = "manifest.webmanifest";
const WORKER: &str = "sw.js";

/// Files here have their contents in their names, so a browser never has to ask for one twice.
const ASSETS: &str = "/assets/";
/// What the server answers itself, where a wrong address isn't one of the app's pages.
const NOT_THE_APP: [&str; 3] = ["/api/", "/rooms/", "/health/"];

const FOR_EVER: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const ASK_FIRST: HeaderValue = HeaderValue::from_static("no-cache");

/// Why the app can't be served.
#[derive(Debug, thiserror::Error)]
pub enum WebAppError {
    /// A file of it can't be read.
    #[error("can't read {path}: {source}")]
    Read {
        /// Which file.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
    /// The folder has something else in it, or an app built for one instance.
    #[error("{0} isn't from a release of the app: build it with `pnpm build:app`")]
    NotARelease(PathBuf),
    /// Something the instance file says can't be put in a page.
    #[error("the instance can't be put in the app's page: {0}")]
    Unsendable(String),
}

/// The app as this instance has it.
#[derive(Debug, Clone)]
pub struct WebApp(Arc<Kept>);

#[derive(Debug)]
struct Kept {
    files: ServeDir,
    /// What's different from the release, by its path.
    own: BTreeMap<String, Own>,
    policy: HeaderValue,
}

/// A file the server made or an operator supplied.
#[derive(Debug, Clone)]
struct Own {
    kind: &'static str,
    body: Bytes,
    tag: HeaderValue,
}

/// A name for these contents and no others.
fn revision(body: &[u8]) -> String {
    let mut text = String::new();
    for byte in Sha256::digest(body).iter().take(16) {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

impl Own {
    fn new(kind: &'static str, body: impl Into<Bytes>) -> Result<Self, WebAppError> {
        let body = body.into();
        let tag = HeaderValue::from_str(&format!("\"{}\"", revision(&body)))
            .map_err(|error| WebAppError::Unsendable(error.to_string()))?;
        Ok(Self { kind, body, tag })
    }
}

impl WebApp {
    /// Reads the release and makes it this instance's. Nothing if the instance's app is served some other way.
    ///
    /// # Errors
    ///
    /// Returns a [`WebAppError`] if the folder can't be read or isn't a release's.
    pub fn open(config: &InstanceConfig) -> Result<Option<Self>, WebAppError> {
        let Some(app) = &config.app else {
            return Ok(None);
        };
        let read = |path: PathBuf| {
            std::fs::read(&path).map_err(|source| WebAppError::Read { path, source })
        };
        let text = |file: &str| {
            let path = app.folder.join(file);
            String::from_utf8(read(path.clone())?).map_err(|_| WebAppError::NotARelease(path))
        };
        let brand = Brand {
            public: &config.public,
            copy: &app.copy,
            public_url: &config.server.public_url,
        };
        let unsendable = |error: serde_json::Error| WebAppError::Unsendable(error.to_string());

        let html = text(PAGE)?;
        if !html.contains("%INSTANCE_DATA%") {
            return Err(WebAppError::NotARelease(app.folder.join(PAGE)));
        }
        let html = brand.page(&html).map_err(unsendable)?;
        let manifest = serde_json::to_vec(&brand.manifest()).map_err(unsendable)?;
        let mut own = BTreeMap::from([
            (PAGE.to_owned(), Own::new("text/html; charset=utf-8", html)?),
            (
                MANIFEST.to_owned(),
                Own::new("application/manifest+json", manifest)?,
            ),
        ]);
        // Only the pictures the instance file names: the rest of that folder is nobody else's business.
        let icons = &config.public.icons;
        let named = [&icons.favicon, &icons.app, &icons.maskable]
            .into_iter()
            .chain(&icons.social_preview)
            .filter(|picture| !picture.starts_with("https://"));
        for picture in named {
            let beside = app.beside.as_ref().map(|folder| folder.join(picture));
            if let Some(path) = beside.filter(|path| path.is_file()) {
                own.insert(picture.clone(), Own::new(kind_of(picture), read(path)?)?);
            } else if !app.folder.join(picture).is_file() {
                tracing::warn!(
                    picture,
                    "the instance file names a picture that isn't beside it"
                );
            }
        }
        let mut worker = text(WORKER)?;
        for (path, file) in &own {
            match page::revise(&worker, path, &revision(&file.body)) {
                Some(revised) => worker = revised,
                None if path == PAGE => {
                    return Err(WebAppError::NotARelease(app.folder.join(WORKER)));
                }
                // Phones ask for it each time.
                None => {}
            }
        }
        own.insert(
            WORKER.to_owned(),
            Own::new("text/javascript; charset=utf-8", worker)?,
        );

        let policy = brand.policy(config.voice.as_ref().map(|voice| &voice.url));
        let policy = HeaderValue::from_str(&policy)
            .map_err(|error| WebAppError::Unsendable(error.to_string()))?;
        let files = ServeDir::new(&app.folder)
            .append_index_html_on_directories(false)
            .precompressed_br()
            .precompressed_gzip();
        Ok(Some(Self(Arc::new(Kept { files, own, policy }))))
    }

    async fn answer(&self, request: Request) -> Response {
        let path = request.uri().path().to_owned();
        if NOT_THE_APP.iter().any(|one| path.starts_with(one)) {
            return StatusCode::NOT_FOUND.into_response();
        }
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return (StatusCode::METHOD_NOT_ALLOWED, [(ALLOW, "GET, HEAD")]).into_response();
        }
        let asked = request.headers().clone();
        let file = path.trim_start_matches('/');
        let mut response = if let Some(own) = self.0.own.get(file) {
            send(own, &asked)
        } else if file.is_empty() {
            self.page(&asked)
        } else {
            self.file(request, &path, &asked).await
        };
        let headers = response.headers_mut();
        headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        // Addresses here can be all someone needs to join a room, so no other site is told them.
        headers.insert(REFERRER_POLICY, HeaderValue::from_static("same-origin"));
        headers.insert(CONTENT_SECURITY_POLICY, self.0.policy.clone());
        response
    }

    /// A file as it's in the release, or the page if there isn't one and a page was asked for: the app has pages the
    /// server knows nothing of.
    async fn file(&self, request: Request, path: &str, asked: &HeaderMap) -> Response {
        let Ok(found) = self.0.files.clone().oneshot(request).await;
        if found.status() == StatusCode::NOT_FOUND {
            let wants_page = asked
                .get(ACCEPT)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|kinds| kinds.contains("text/html"));
            return if wants_page && !path.starts_with(ASSETS) {
                self.page(asked)
            } else {
                StatusCode::NOT_FOUND.into_response()
            };
        }
        let mut response = found.map(Body::new);
        let kept = if path.starts_with(ASSETS) && !response.status().is_client_error() {
            FOR_EVER
        } else {
            ASK_FIRST
        };
        response.headers_mut().insert(CACHE_CONTROL, kept);
        response
    }

    fn page(&self, asked: &HeaderMap) -> Response {
        self.0.own.get(PAGE).map_or_else(
            || StatusCode::NOT_FOUND.into_response(),
            |page| send(page, asked),
        )
    }
}

/// Sends one of the instance's own files, unless the browser has it as it is.
fn send(own: &Own, asked: &HeaderMap) -> Response {
    let has_it = asked
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|tags| tags.to_str().ok())
        .flat_map(|tags| tags.split(','))
        .any(|tag| tag.trim().trim_start_matches("W/") == own.tag);
    let headers = [(CACHE_CONTROL, ASK_FIRST), (ETAG, own.tag.clone())];
    if has_it {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    let kind = [(CONTENT_TYPE, own.kind)];
    (headers, kind, own.body.clone()).into_response()
}

/// Everything the server has no route for: the app's files and pages, if it serves them.
pub(crate) async fn app(State(state): State<AppState>, request: Request) -> Response {
    match &state.app {
        Some(app) => app.answer(request).await,
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
