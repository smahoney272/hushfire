//! A club whose space lists its games, for the tests about listings.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::names::{Names, NamesConfig};
use serde_json::{Value, json};

use super::club::Club;
use super::team::{Server, SignedIn};

pub(crate) const HOUR: u64 = 60 * 60;

pub(crate) fn in_hours(hours: u64) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    now.as_secs() + hours * HOUR
}

pub(crate) fn says() -> Value {
    json!({
        "title": "Night of Ash", "about": "New players welcome.", "game": "werewolf", "minutes": 90,
        "seats": 12, "narrated": true, "talking": "either", "experience": "new",
        "taking": "instant", "language": "en", "comforts": ["text-only", "captions"],
        "questions": [], "standby": 0, "late": false, "lets_go": false,
    })
}

pub(crate) const FIND: &str = "/api/listings/find";

/// Looking for games, the soonest first, in English and by UTC.
pub(crate) fn search(wanted: &Value) -> Value {
    json!({ "wanted": wanted, "order": "soonest", "language": "en", "utc_offset": 0, "after": null })
}

pub(crate) fn titles(found: &Value) -> Vec<String> {
    let title = |l: &Value| l["listing"]["says"]["title"].as_str().unwrap().to_owned();
    let listings = found["listings"].as_array().unwrap();
    listings.iter().map(title).collect()
}

/// A game some hours from now, that says these things too.
pub(crate) fn game_saying(hours: u64, title: &str, more: Value) -> Value {
    let mut game = json!({ "starts_at": in_hours(hours), "says": says() });
    game["says"]["title"] = json!(title);
    let Value::Object(more) = more else {
        panic!("not an object")
    };
    game["says"].as_object_mut().unwrap().extend(more);
    game
}

pub(crate) fn game() -> Value {
    json!({ "starts_at": in_hours(2), "says": says() })
}

/// A club whose space lists its games, on an instance that does, with accounts old enough to.
pub(crate) struct Listing {
    pub(crate) club: Club,
    /// In no space.
    pub(crate) sol: SignedIn,
}

impl Listing {
    pub(crate) async fn new() -> Self {
        Self::with(|_| {}).await
    }

    /// One on an instance set up like this too.
    pub(crate) async fn with(change: impl FnOnce(&mut InstanceConfig)) -> Self {
        let server = Server::start_with(|config| {
            change(config);
            config.public.rooms.online = OnlineRooms::Public;
            config.public.content.enabled_games =
                vec!["werewolf".to_owned(), "low-tide".to_owned()];
            let block = vec!["tapioca".to_owned()];
            let names = NamesConfig {
                block,
                ..NamesConfig::default()
            };
            config.names = Names::new(&names).unwrap();
        });
        let club = Box::pin(Club::on(Box::pin(server).await)).await;
        let sol = club.server.sign_up("sol").await;
        let listing = Self { club, sol };
        listing.age_accounts().await;
        listing.switch(true).await;
        listing.played("nia").await;
        listing
    }

    /// Someone comes to three listed games, so they aren't new to them.
    pub(crate) async fn played(&self, name: &str) {
        let sql = "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
                   SELECT tenant, account, gen_random_uuid(), 'werewolf', now() - interval '9 days', 'came'
                   FROM account_methods, generate_series(1, 3) WHERE subject = $1 || '@example.org'";
        let ran = sqlx::query(sql).bind(name);
        ran.execute(&self.club.server.owner).await.unwrap();
    }

    /// Everyone who has an account made it two days ago.
    pub(crate) async fn age_accounts(&self) {
        let sql = "UPDATE accounts SET created_at = now() - interval '2 days'";
        self.club.server.sql(sql).await;
    }

    pub(crate) async fn switch(&self, on: bool) {
        let club = &self.club;
        let body = json!({ "on": on });
        club.server
            .change(&club.ana, &club.space, "lists-games", body)
            .await;
    }

    /// A space of Ana's for adults only that lists its games.
    pub(crate) async fn adults(&self) -> String {
        let (server, ana) = (&self.club.server, &self.club.ana);
        let body = json!({ "name": "Late Table", "audience": "adults-only", "called": "Ana" });
        let made = server.done("/api/spaces", ana, body).await;
        let space = made["space"].as_str().unwrap().to_owned();
        let on = json!({ "on": true });
        server.change(ana, &space, "lists-games", on).await;
        space
    }

    pub(crate) fn at(&self) -> String {
        format!("/api/spaces/{}/listings", self.club.space)
    }

    /// Nia lists a game, and this is where it is.
    pub(crate) async fn made(&self, body: Value) -> String {
        let (status, made) = self
            .club
            .server
            .post(&self.at(), &self.club.nia, body)
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        format!("/api/listings/{}", made["id"].as_str().unwrap())
    }

    pub(crate) async fn no(&self, who: &SignedIn, path: &str, body: Value) -> String {
        self.club.server.refused(path, who, body).await
    }

    pub(crate) async fn directory(&self, who: &SignedIn) -> Vec<Value> {
        let found = self.search(who, search(&json!({}))).await;
        let listings = found["listings"].as_array().unwrap();
        listings.iter().map(|l| l["listing"].clone()).collect()
    }

    pub(crate) async fn search(&self, who: &SignedIn, body: Value) -> Value {
        let (status, found) = self.club.server.post(FIND, who, body).await;
        assert_eq!(status, StatusCode::OK, "{found}");
        found
    }

    /// What Sol finds, by title, when the soonest come first.
    pub(crate) async fn found(&self, wanted: &Value) -> Vec<String> {
        let found = self.search(&self.sol, search(wanted)).await;
        titles(&found)
    }

    /// Whether someone sees a listing. The directory and its own page have to agree, and if they don't see it, its
    /// page answers as one that never was does.
    pub(crate) async fn sees(&self, who: &SignedIn, path: &str) -> bool {
        let id = path.rsplit('/').next().unwrap();
        let listed = self.directory(who).await.iter().any(|l| l["id"] == id);
        let page = self.club.server.get(path, who).await;
        if !listed {
            let nothing = "/api/listings/0198c0de-0000-7000-8000-000000000000";
            assert_eq!(page, self.club.server.get(nothing, who).await);
            assert_eq!(page.0, StatusCode::NOT_FOUND);
        }
        assert_eq!(page.0 == StatusCode::OK, listed);
        listed
    }
}
