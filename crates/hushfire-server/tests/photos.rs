//! Photos people upload (ADR 0060), over the server's own routes: who can have one, who is ever told of one, and
//! what moderators do about them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/club.rs"]
mod club;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use std::io::Cursor;

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use club::{Club, NONE, club};
use http_body_util::BodyExt;
use hushfire_server::account::photo::{LIMIT, MOST_UPLOADED, SIDE};
use hushfire_server::account::store as accounts;
use hushfire_server::safety::Photos;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use spaces::teen;
use team::{ORIGIN, Server, SignedIn, person};
use tower::ServiceExt;
use uuid::Uuid;

const PHOTO: &str = "/api/account/photo";

/// A photo all of one colour.
fn png(shade: u8) -> Vec<u8> {
    let photo = RgbImage::from_pixel(60, 40, Rgb([shade, 90, 90]));
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(photo)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

impl Server {
    async fn send(
        &self,
        method: Method,
        path: &str,
        who: Option<&SignedIn>,
        body: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(path);
        request = request.header("origin", ORIGIN);
        if let Some(who) = who {
            request = request.header("cookie", &who.cookie);
        }
        let response = hushfire_server::router(self.state.clone())
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, bytes.to_vec())
    }

    async fn try_upload(&self, who: &SignedIn, file: Vec<u8>) -> (StatusCode, Value) {
        let (status, _, body) = self.send(Method::PUT, PHOTO, Some(who), file).await;
        (status, serde_json::from_slice(&body).unwrap())
    }

    /// Uploads one, and returns its id.
    async fn upload(&self, who: &SignedIn, shade: u8) -> String {
        let (status, body) = self.try_upload(who, png(shade)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["photo"].as_str().unwrap().to_owned()
    }

    async fn not_uploaded(&self, who: &SignedIn, file: Vec<u8>) -> String {
        let (status, body) = self.try_upload(who, file).await;
        assert!(!status.is_success(), "{body}");
        body["reason"].as_str().unwrap().to_owned()
    }

    async fn is_shown(&self, photo: &str) -> bool {
        let path = format!("/api/photos/{photo}");
        let (status, ..) = self.send(Method::GET, &path, None, Vec::new()).await;
        assert!([StatusCode::OK, StatusCode::NOT_FOUND].contains(&status));
        status == StatusCode::OK
    }

    async fn photo_of(&self, who: &SignedIn) -> Value {
        self.get("/api/account", who).await.1["photo"].clone()
    }

    async fn set_photos(&self, photos: Photos) {
        let now = self.state.rules.stored().await.unwrap();
        let mut settings = now.settings;
        settings.photos = photos;
        let rules = &self.state.rules;
        rules
            .change(Uuid::new_v4(), now.version, settings, true)
            .await
            .unwrap();
    }

    async fn sweep(&self) {
        accounts::sweep(&self.state.db, &self.state.tenant.id)
            .await
            .unwrap();
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.owner)
            .await
            .unwrap()
    }
}

impl Club {
    /// The photo a member has, as someone else is shown them.
    async fn seen(&self, by: &SignedIn, name: &str) -> Value {
        let view = self.server.space(by, &self.space).await;
        let members = view["members"].as_array().unwrap();
        members.iter().find(|m| m["name"] == name).unwrap()["photo"].clone()
    }

    async fn teen(&self) -> SignedIn {
        let tia = self.server.sign_up_born("tia", teen()).await;
        self.server.join(&tia, &self.link, "Tia").await;
        tia
    }
}

#[tokio::test]
async fn an_uploaded_photo_becomes_a_small_jpeg_and_its_owner_can_replace_or_remove_it() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    assert_eq!(server.photo_of(&ana).await, Value::Null);
    let first = server.upload(&ana, 200).await;
    assert_eq!(server.photo_of(&ana).await, first.as_str());

    let path = format!("/api/photos/{first}");
    let (status, headers, jpeg) = server.send(Method::GET, &path, None, Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    for (name, value) in [
        ("content-type", "image/jpeg"),
        ("cache-control", "private, max-age=300"),
        ("x-content-type-options", "nosniff"),
        ("content-security-policy", "default-src 'none'; sandbox"),
        ("cross-origin-resource-policy", "same-origin"),
    ] {
        assert_eq!(headers[name], value);
    }
    let photo = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).unwrap();
    assert_eq!((photo.width(), photo.height()), (SIDE, SIDE));

    let second = server.upload(&ana, 20).await;
    assert_ne!(first, second);
    assert!(!server.is_shown(&first).await);
    // Changing the rest of the profile leaves it alone.
    let profile =
        json!({ "name": "Ana", "pronouns": null, "pronouns_for": "everyone", "picture": "owl" });
    let changed = server.request(
        Method::PUT,
        "/api/account/profile",
        Some(&ana),
        ORIGIN,
        profile,
    );
    assert_eq!(changed.await.1["photo"], second.as_str());

    let (_, _, body) = server
        .send(Method::DELETE, PHOTO, Some(&ana), Vec::new())
        .await;
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        (&body["photo"], &body["profile"]["picture"]),
        (&Value::Null, &json!("owl"))
    );
    assert!(!server.is_shown(&second).await);
}

#[tokio::test]
async fn only_an_adult_who_is_signed_in_can_upload_one_and_only_a_photo() {
    let server = Server::start().await;
    let (status, ..) = server.send(Method::PUT, PHOTO, None, png(1)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let tia = server.sign_up_born("tia", teen()).await;
    assert_eq!(server.not_uploaded(&tia, png(1)).await, "not-offered");

    let ana = server.sign_up("ana").await;
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>".to_vec();
    assert_eq!(server.not_uploaded(&ana, svg).await, "bad-photo");
    let huge = vec![0; MOST_UPLOADED + 1];
    assert_eq!(server.not_uploaded(&ana, huge).await, "photo-too-large");
    let kept = server.upload(&ana, 9).await;

    server.set_photos(Photos::Off).await;
    assert_eq!(server.not_uploaded(&ana, png(1)).await, "not-offered");
    assert!(!server.is_shown(&kept).await);
    let public = server.stranger(Method::GET, "/api/instance", Value::Null);
    assert_eq!(public.await.1["safety"]["photos"], false);
    // They can still delete it.
    let (status, ..) = server
        .send(Method::DELETE, PHOTO, Some(&ana), Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(server.count("SELECT count(*) FROM photos").await, 0);
}

#[tokio::test]
async fn an_account_can_only_send_so_many() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    for shade in 0..LIMIT {
        server.upload(&ana, u8::try_from(shade).unwrap()).await;
    }
    assert_eq!(server.not_uploaded(&ana, png(99)).await, "too-many");
    let bo = server.sign_up("bo").await;
    server.upload(&bo, 99).await;
}

#[tokio::test]
async fn nobody_under_18_is_told_a_member_has_one() {
    let club = club().await;
    let tia = club.teen().await;
    let photo = club.server.upload(&club.bo, 50).await;
    assert_eq!(club.seen(&club.cai, "Bo").await, photo.as_str());
    let view = club.server.space(&tia, &club.space).await;
    assert!(!view.to_string().contains(&photo));
    assert_eq!(club.seen(&tia, "Bo").await, Value::Null);

    let group = club.group().await;
    let path = format!("/api/groups/{group}");
    club.server
        .post(&format!("{path}/join"), &tia, json!({}))
        .await;
    let (_, view) = club.server.get(&path, &club.cai).await;
    assert!(view.to_string().contains(&photo));
    let (status, view) = club.server.get(&path, &tia).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!view.to_string().contains(&photo));

    // The space is for all ages.
    club.server.set_photos(Photos::AdultsOnlyPlaces).await;
    assert_eq!(club.seen(&club.cai, "Bo").await, Value::Null);
}

#[tokio::test]
async fn a_room_tells_only_its_adults_of_photos_before_during_and_after_a_game() {
    let club = club().await;
    let server = &club.server;
    let tia = club.teen().await;
    let narrators = server.upload(&club.nia, 30).await;
    let photo = server.upload(&club.bo, 50).await;
    let mut room = club.room().await;
    let path = format!("/api/rooms/{}/people", room.id);
    let seat = club
        .admitted(
            &path,
            &tia,
            json!({ "who": { "name": "Tia" }, "born": teen() }),
        )
        .await;
    let mut teens = server.enter(&seat).await;
    let mut guests = Vec::new();
    for name in ["Dee", "Eli", "Fay"] {
        let body = json!({ "who": { "name": name }, "born": team::born() });
        let who = server.sign_up(&name.to_lowercase()).await;
        server.join(&who, &club.link, name).await;
        let seat = club.admitted(&path, &who, body).await;
        guests.push(server.enter(&seat).await);
    }
    let nia = &mut room.screens[0];
    nia.settle().await;
    let lobby = nia.last("lobby").unwrap().to_string();
    assert!(
        lobby.contains(&narrators) && lobby.contains(&photo),
        "{lobby}"
    );

    nia.say(&json!("start")).await;
    for screen in room.screens.iter_mut().chain([&mut teens]) {
        screen.until("view").await;
    }
    let playing = room.screens[2].until("room").await.to_string();
    assert!(playing.contains(&photo), "{playing}");
    // One that comes late gets it all afresh.
    let mut again = server.enter(&seat).await;
    again.until("view").await;

    // What the teen reports with holds no photo either.
    let report = again.report(person(1), "abuse").await;
    let evidence: String = sqlx::query_scalar("SELECT evidence::text FROM reports WHERE id = $1")
        .bind(Uuid::parse_str(&report).unwrap())
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert!(evidence.contains("\"Bo\"") && !evidence.contains(&photo));
    assert_eq!(server.count("SELECT count(*) FROM report_photos").await, 0);
    for heard in [&teens.heard, &again.heard] {
        let heard = json!(heard).to_string();
        assert!(!heard.contains(&photo) && !heard.contains(&narrators));
        assert!(!heard.contains("photo"), "it isn't even said there's one");
    }
    drop(guests);
}

#[tokio::test]
async fn a_room_keeps_the_photo_someone_came_in_with_until_its_deleted() {
    let club = club().await;
    let server = &club.server;
    let first = server.upload(&club.bo, 50).await;
    let mut room = club.room().await;
    let second = server.upload(&club.bo, 80).await;
    server.sweep().await;
    assert!(server.is_shown(&first).await && server.is_shown(&second).await);
    assert_eq!(club.seen(&club.cai, "Bo").await, second.as_str());

    let (_, data) = server.get("/api/account/data", &club.bo).await;
    let photos = data["photos"].as_array().unwrap();
    assert_eq!(photos.len(), 2);
    // Base64 of how every JPEG starts.
    assert!(photos[0]["jpeg"].as_str().unwrap().starts_with("/9j/"));

    let screen = &mut room.screens[2];
    screen.settle().await;
    screen.heard.clear();
    server
        .send(Method::DELETE, PHOTO, Some(&club.bo), Vec::new())
        .await;
    assert!(!server.is_shown(&first).await && !server.is_shown(&second).await);
    let lobby = screen.until("lobby").await.to_string();
    assert!(!lobby.contains("photo"), "{lobby}");

    // One nobody is shown any more is deleted.
    let third = server.upload(&club.bo, 90).await;
    server.sql("UPDATE profiles SET photo = NULL").await;
    server.sweep().await;
    assert!(!server.is_shown(&third).await);
}

#[tokio::test]
async fn a_photo_goes_with_its_account_at_once() {
    let club = club().await;
    let photo = club.server.upload(&club.bo, 50).await;
    club.server
        .sql("UPDATE accounts SET deletion_due = now() + interval '1 day'")
        .await;
    assert!(!club.server.is_shown(&photo).await);
    club.server
        .sql("UPDATE accounts SET deletion_due = now()")
        .await;
    club.server.sweep().await;
    assert_eq!(club.server.count("SELECT count(*) FROM photos").await, 0);
}

#[tokio::test]
async fn a_photo_in_a_space_can_be_reported_to_the_instances_team_and_taken_down() {
    let club = club().await;
    let server = &club.server;
    let photo = server.upload(&club.bo, 50).await;
    let report = format!("/api/photos/{photo}/report");
    let body = json!({ "category": "intimate-images", "words": "" });
    let own = server.refused(&report, &club.bo, body.clone()).await;
    assert_eq!(own, "not-here");
    let made = server.done(&report, &club.cai, body.clone()).await;
    let id = made["report"].as_str().unwrap();
    assert_eq!(club.instance().await.0, [id]);
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);

    // Changing it loses no evidence.
    let next = server.upload(&club.bo, 80).await;
    let case = server.claim(&club.op, id).await;
    let (_, view) = club.case(&club.op, id).await;
    assert_eq!(view["reports"][0]["photo"], id);
    let copy = format!("{case}/photos/{id}");
    let (status, headers, jpeg) = server
        .send(Method::GET, &copy, Some(&club.op), Vec::new())
        .await;
    assert_eq!(
        (status, &headers["cache-control"]),
        (StatusCode::OK, &"no-store".parse().unwrap())
    );
    assert!(jpeg.starts_with(&[0xFF, 0xD8]));
    assert_eq!(server.log().await.last().unwrap(), "evidence-read");
    for other in [&club.mo, &club.cai, &club.bo] {
        let (status, ..) = server
            .send(Method::GET, &copy, Some(other), Vec::new())
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let handed = server
        .done(
            &format!("{case}/evidence"),
            &club.op,
            json!({ "reason": "The police asked." }),
        )
        .await;
    assert!(
        handed["reports"][0]["photo"]
            .as_str()
            .unwrap()
            .starts_with("/9j/")
    );

    let action = server.act(&club.op, &case, "remove-photo", json!({})).await;
    // Only what was reported is taken down, and it can't come back, from anyone.
    assert!(!server.is_shown(&photo).await && server.is_shown(&next).await);
    assert_eq!(
        server.not_uploaded(&club.bo, png(50)).await,
        "photo-taken-down"
    );
    assert_eq!(
        server.not_uploaded(&club.cai, png(50)).await,
        "photo-taken-down"
    );
    let (_, view) = club.case(&club.op, id).await;
    assert!(!view["measures"].to_string().contains("remove-photo"));
    let (_, told) = server.get("/api/account/actions", &club.bo).await;
    assert!(told.to_string().contains("remove-photo"), "{told}");

    let undone = json!({ "reason": "It was a mistake." });
    server
        .done(
            &format!("/api/moderation/actions/{action}/lift"),
            &club.op,
            undone,
        )
        .await;
    assert!(!server.is_shown(&photo).await);
    server.upload(&club.bo, 50).await;
}

#[tokio::test]
async fn a_photo_reported_in_a_room_goes_from_it_when_its_taken_down() {
    let club = club().await;
    let server = &club.server;
    let photo = server.upload(&club.cai, 50).await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;

    // The space's moderator sees it, and leaves taking it down everywhere to the instance's team.
    server.claim(&club.mo, &id).await;
    let (_, view) = club.case(&club.mo, &id).await;
    assert_eq!(view["reports"][0]["photo"], id.as_str());
    assert!(!view["measures"].to_string().contains("remove-photo"));

    let case = server.claim(&club.op, &id).await;
    let bos = &mut room.screens[1];
    bos.settle().await;
    bos.heard.clear();
    server.act(&club.op, &case, "remove-photo", json!({})).await;
    let lobby = bos.until("lobby").await.to_string();
    assert!(!lobby.contains(&photo), "{lobby}");
    assert_eq!(server.photo_of(&club.cai).await, Value::Null);
}
