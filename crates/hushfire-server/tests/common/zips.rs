//! A small pack in a zip, and sending it as someone's browser does.

use std::io::{Cursor, Write};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::team::{ORIGIN, Server, SignedIn};

/// The game the pack has.
pub(crate) const GAME: &str = "lantern-vigil";

pub(crate) const MANIFEST: &str = "id: lantern\nversion: 1.0.0\nlicence: CC-BY-4.0\nprovenance: original\n\
    rating: teen\ncontent-tags: [horror]\nbase-language: en\nteams: [keepers, shades]\nplan:\n  \
    start: day\n  phases:\n    - id: day\n      exits:\n        - when: advance\n          then: end\n";

/// The lantern pack in a zip, with a change to its manifest.
pub(crate) fn lantern(from: &str, to: &str) -> Vec<u8> {
    zipped(&MANIFEST.replace(from, to))
}

/// The lantern pack in a zip, with this manifest.
pub(crate) fn zipped(manifest: &str) -> Vec<u8> {
    zipped_with(manifest, "", &[])
}

/// The lantern pack in a zip, with a script that its watcher's ability uses.
#[allow(
    dead_code,
    reason = "not every test that sends packs sends one of these"
)]
pub(crate) fn scripted(source: &str) -> Vec<u8> {
    scripted_at("1.0.0", source)
}

/// The same, as this version.
#[allow(
    dead_code,
    reason = "not every test that sends packs sends one of these"
)]
pub(crate) fn scripted_at(version: &str, source: &str) -> Vec<u8> {
    let manifest = MANIFEST.replace("1.0.0", version);
    let ability = "\nabilities:\n  - ability:\n      id: count\n      trigger: { event: { event: death-told } }\n      \
                   body:\n        - set: { name: count, value: { script: { script: how-many } } }\n";
    zipped_with(&manifest, ability, &[("scripts/how-many.rhai", source)])
}

/// The lantern pack in a zip, with this picture for its watcher.
#[allow(
    dead_code,
    reason = "not every test that sends packs sends one of these"
)]
pub(crate) fn pictured(picture: &str) -> Vec<u8> {
    zipped_with(MANIFEST, "\nicon: lamp.svg", &[("art/lamp.svg", picture)])
}

fn zipped_with(manifest: &str, ability: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let watcher = format!("team: keepers{ability}");
    let mut words = "pack-name = Lantern\nteam-keepers = Keepers\nteam-shades = Shades\n\
        role-watcher = Watcher\nrole-shade = Shade\nsetup-vigil = Vigil\n"
        .to_owned();
    if more.iter().any(|(path, _)| path.starts_with("art/")) {
        words.push_str("art-lamp = A lit lamp\n");
    }
    let files = [
        ("pack.yaml", manifest),
        ("roles/watcher.yaml", watcher.as_str()),
        ("roles/shade.yaml", "team: shades"),
        (
            "setups/vigil.yaml",
            "players: { min: 2, max: 2 }\nroles: [watcher, shade]\nsettings:\n  \
             counts: [{ players: 2, keepers: 1, shades: 1 }]\n",
        ),
        ("i18n/en.ftl", words.as_str()),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, text) in files.into_iter().chain(more.iter().copied()) {
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Sends a file as someone's browser does.
pub(crate) async fn send(
    server: &Server,
    method: Method,
    path: &str,
    who: Option<&SignedIn>,
    file: Vec<u8>,
) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri(path);
    let mut request = request
        .header("content-type", "application/zip")
        .header("origin", ORIGIN);
    if let Some(who) = who {
        request = request.header("cookie", &who.cookie);
    }
    let response = hushfire_server::router(server.state.clone())
        .oneshot(request.body(Body::from(file)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
