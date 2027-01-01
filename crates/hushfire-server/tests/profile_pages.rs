//! Someone's profile page (ADR 0151): who's shown it, exactly what it says, and what it never does.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use club::Club;
use spaces::{id_of, teen};
use team::{ORIGIN, Server, SignedIn};

const SHOWN: &str = "/api/account/shown";

/// A club on an instance with two games.
async fn two_games() -> Club {
    let server = Server::start_with(|config| {
        config.public.content.enabled_games = vec!["werewolf".to_owned(), "low-tide".to_owned()];
    });
    Box::pin(Club::on(Box::pin(server).await)).await
}

impl Club {
    /// Someone's page in the space.
    async fn page_of(&self, name: &str) -> String {
        let view = self.server.space(&self.ana, &self.space).await;
        format!(
            "/api/spaces/{}/members/{}/profile",
            self.space,
            id_of(&view, name)
        )
    }

    async fn sees(&self, who: &SignedIn, page: &str) -> Value {
        let (status, body) = self.server.get(page, who).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn gone(&self, who: &SignedIn, page: &str) {
        let (status, body) = self.server.get(page, who).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }

    /// Everyone in the space has played two games of Folk Werewolf and one of Low Tide, and one only some space has.
    async fn played(&self) {
        self.server
            .sql(
                "WITH past AS (
                     INSERT INTO past_games (tenant, room, number, game, modifiers, players, narrated, sides, drawn,
                                             started_at, ended_at)
                     SELECT 'main', 'r', n, game, '{}', 5, true, '{village}', false, now(), now()
                     FROM unnest('{werewolf,werewolf,low-tide,our-own-secret}'::text[]) WITH ORDINALITY AS g (game, n)
                     RETURNING id)
                 INSERT INTO past_seats (tenant, past, account, ran, role, side, won)
                 SELECT 'main', past.id, m.account, false, 'seer', 'village', true
                 FROM past, (SELECT DISTINCT account FROM scope_members) AS m",
            )
            .await;
    }

    async fn sets(&self, name: &str, value: Value) {
        let (_, stored) = self.server.get("/api/console/safety", &self.op).await;
        let mut settings = stored["settings"].clone();
        settings[name] = value;
        let body = json!({ "version": stored["version"], "settings": settings, "loosen": true });
        let set = self
            .server
            .post("/api/console/safety", &self.op, body)
            .await;
        assert_eq!(set.0, StatusCode::NO_CONTENT, "{}", set.1);
    }
}

fn games(page: &Value) -> Vec<&str> {
    let games = page["games"].as_array().unwrap().iter();
    games.map(|one| one["game"].as_str().unwrap()).collect()
}

const NO_GAMES: [&str; 0] = [];

#[tokio::test]
async fn it_says_this_much_of_someone_and_no_more() {
    let club = Box::pin(two_games()).await;
    let server = &club.server;
    club.played().await;
    server
        .sql(
            "INSERT INTO kudos (tenant, given_to, given_by, kind)
             SELECT 'main', b.account, a.id, 'welcoming' FROM accounts AS a
             JOIN scope_members AS b ON b.name = 'Bo' AND b.account <> a.id",
        )
        .await;
    server
        .sql("UPDATE profiles SET pronouns = 'he/him', pronouns_for = 'spaces' WHERE true")
        .await;
    server
        .sql(
            "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
             SELECT 'main', account, gen_random_uuid(), 'werewolf', now() - interval '3 days', 'gave-up'
             FROM scope_members WHERE name = 'Bo'",
        )
        .await;
    let page = club.page_of("Bo").await;
    let seen = club.sees(&club.cai, &page).await;
    // A game that only a space has would say which space he's in, so it isn't there.
    let expected = json!({
        "name": "Bo", "pronouns": null, "picture": null, "photo": null, "describes": null,
        "games": [{ "game": "low-tide", "pack": null }, { "game": "werewolf", "pack": null }],
        "kudos": [{ "kind": "welcoming", "count": 5 }], "reliable": null,
    });
    assert_eq!(seen, expected);

    // He says more, and leaves a game out.
    let more = json!({ "games": true, "hidden": ["low-tide"], "kudos": true, "describes": "some",
                       "record": true });
    server.done(SHOWN, &club.bo, more.clone()).await;
    let seen = club.sees(&club.cai, &page).await;
    assert_eq!(games(&seen), ["werewolf"]);
    assert_eq!(seen["describes"], "some");
    assert_eq!(seen["reliable"], json!({ "gave_up": 1, "absent": 0 }));
    let own = club.sees(&club.bo, SHOWN).await;
    assert_eq!(own["shows"], more);
    assert_eq!(games(&own), ["low-tide", "werewolf"]);
    assert_eq!(games(&own["page"]), ["werewolf"]);
    assert_eq!(own["games_kept_back"], false);
    let (_, data) = server.get("/api/account/data", &club.bo).await;
    assert_eq!(data["shown"], more);

    let none =
        json!({ "games": false, "hidden": [], "kudos": false, "describes": null, "record": false });
    server.done(SHOWN, &club.bo, none).await;
    let seen = club.sees(&club.cai, &page).await;
    assert_eq!(games(&seen), NO_GAMES);
    assert_eq!(seen["kudos"], json!([]));
}

#[tokio::test]
async fn its_shown_only_to_people_who_know_them_as_they_know_them() {
    let club = Box::pin(two_games()).await;
    let server = &club.server;
    club.played().await;
    let page = club.page_of("Bo").await;
    let sol = server.sign_up("sol").await;
    club.gone(&sol, &page).await;
    let out = server.request(Method::GET, &page, None, ORIGIN, Value::Null);
    assert_eq!(out.await.0, StatusCode::UNAUTHORIZED);

    server
        .sql(
            "INSERT INTO friends (tenant, id, account, friend, known_as, state)
             SELECT 'main', md5(a.subject)::uuid, a.account, b.account, 'Bo from Leeds', 'friends'
             FROM account_methods AS a JOIN account_methods AS b ON b.subject = 'bo@example.org'
             WHERE a.subject = 'sol@example.org'",
        )
        .await;
    let (_, all) = server.get("/api/friends", &sol).await;
    let id = all["friends"][0]["id"].as_str().unwrap().to_owned();
    server
        .sql(
            "WITH photo AS (
                 INSERT INTO photos (tenant, id, account, jpeg, digest)
                 SELECT 'main', gen_random_uuid(), account, 'x', decode(repeat('00', 32), 'hex') FROM scope_members WHERE name = 'Bo'
                 RETURNING id, account)
             INSERT INTO profiles (tenant, account, photo) SELECT 'main', account, id FROM photo
             ON CONFLICT (tenant, account) DO UPDATE SET photo = excluded.photo",
        )
        .await;
    // His photo is on it only where the space they share shows it to whoever's looking.
    let view = server.space(&club.cai, &club.space).await;
    let listed = view["members"].as_array().unwrap().iter();
    let listed = listed.clone().find(|one| one["name"] == "Bo").unwrap()["photo"].clone();
    assert_eq!(club.sees(&club.cai, &page).await["photo"], listed);
    assert_ne!(listed, Value::Null);

    let page = format!("/api/friends/{id}/profile");
    let seen = club.sees(&sol, &page).await;
    assert_eq!(seen["photo"], Value::Null);
    assert_eq!(seen["name"], "Bo from Leeds");
    assert_eq!(games(&seen), ["low-tide", "werewolf"]);
    // It's an address for them alone.
    club.gone(&club.cai, &page).await;

    // Either side of a block is told there's nothing there.
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
             SELECT 'main', b.account, a.account, 'Sol' FROM account_methods AS a
             JOIN account_methods AS b ON b.subject = 'bo@example.org' WHERE a.subject = 'sol@example.org'",
        )
        .await;
    club.gone(&sol, &page).await;
}

#[tokio::test]
async fn someone_under_18_is_only_shown_where_they_share_a_space_and_never_what_they_play() {
    let club = Box::pin(two_games()).await;
    let server = &club.server;
    let tia = server.sign_up_born("tia", teen()).await;
    server.join(&tia, &club.link, "Tia").await;
    club.played().await;
    let page = club.page_of("Tia").await;
    assert_eq!(games(&club.sees(&club.bo, &page).await), NO_GAMES);
    assert_eq!(club.sees(&tia, SHOWN).await["games_kept_back"], true);
    // Unless the people who run it say so.
    club.sets("minor_histories", json!("allowed")).await;
    assert_eq!(
        games(&club.sees(&club.bo, &page).await),
        ["low-tide", "werewolf"]
    );

    // Someone who only played with her lately is told there's nothing there, and that they've a page isn't said.
    let sol = server.sign_up("sol").await;
    server
        .sql(
            "INSERT INTO tablemates (tenant, account, mate, known_as)
             SELECT 'main', a.account, b.account, 'Someone' FROM account_methods AS a
             JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
             WHERE a.subject IN ('sol@example.org', 'tia@example.org', 'bo@example.org')
               AND b.subject IN ('sol@example.org', 'tia@example.org', 'bo@example.org')",
        )
        .await;
    for (subject, status) in [
        ("tia@example.org", StatusCode::NOT_FOUND),
        ("bo@example.org", StatusCode::OK),
    ] {
        let mate: uuid::Uuid = sqlx::query_scalar(
            "SELECT t.id FROM tablemates AS t
             JOIN account_methods AS a ON a.account = t.account AND a.subject = 'sol@example.org'
             JOIN account_methods AS b ON b.account = t.mate AND b.subject = $1",
        )
        .bind(subject)
        .fetch_one(&server.owner)
        .await
        .unwrap();
        let page = format!("/api/friends/played/{mate}/profile");
        assert_eq!(server.get(&page, &sol).await.0, status, "{subject}");
    }
}
