//! A space with people in every role, for tests of its moderation.

use axum::http::StatusCode;
use hushfire_server::db;
use hushfire_server::moderation::{Role, queues};
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use crate::spaces::id_of;
use crate::team::{Screen, Server, SignedIn, Table, born, person};

/// A space with its owner Ana, its moderator Mo, Nia who runs its games, and its members Bo and Cai. Op runs
/// the instance, and isn't in it.
pub(crate) struct Club {
    pub(crate) server: Server,
    pub(crate) op: SignedIn,
    pub(crate) ana: SignedIn,
    pub(crate) mo: SignedIn,
    pub(crate) nia: SignedIn,
    pub(crate) bo: SignedIn,
    pub(crate) cai: SignedIn,
    pub(crate) space: String,
    pub(crate) link: String,
}

/// Nia is person 0, Bo 1 and Cai 2.
pub(crate) struct Room {
    pub(crate) id: String,
    pub(crate) screens: Vec<Screen>,
}

impl Room {
    /// Bo reports Cai.
    pub(crate) async fn report(&mut self, category: &str) -> String {
        self.screens[1].report(person(2), category).await
    }
}

pub(crate) async fn club() -> Club {
    Box::pin(Club::new()).await
}

impl Club {
    pub(crate) async fn new() -> Self {
        Box::pin(Self::on(Server::start().await)).await
    }

    /// One on a server of the test's own.
    pub(crate) async fn on(server: Server) -> Self {
        let op = server.hire("op", Role::Operator).await;
        let ana = server.sign_up("ana").await;
        let space = server.make(&ana, "Night Owls", "Ana").await;
        let link = server.link(&ana, &space).await;
        let mut others = Vec::new();
        for name in ["Mo", "Nia", "Bo", "Cai"] {
            let who = server.sign_up(&name.to_lowercase()).await;
            server.join(&who, &link, name).await;
            others.push(who);
        }
        let [mo, nia, bo, cai] = others.try_into().unwrap();
        let club = Self {
            server,
            op,
            ana,
            mo,
            nia,
            bo,
            cai,
            space,
            link,
        };
        club.role("Mo", "moderator", true).await;
        club.role("Nia", "narrator", true).await;
        club
    }

    pub(crate) async fn role(&self, name: &str, role: &str, has: bool) {
        let view = self.server.space(&self.ana, &self.space).await;
        let body = json!({ "member": id_of(&view, name), "role": role, "has": has });
        let ana = &self.ana;
        self.server.change(ana, &self.space, "roles", body).await;
    }

    /// A group with Ana, Nia, Bo and Cai in it.
    pub(crate) async fn group(&self) -> String {
        let path = format!("/api/spaces/{}/groups", self.space);
        let body = json!({ "name": "Quiet table", "joining": "open" });
        let (_, made) = self.server.post(&path, &self.ana, body).await;
        let group = made["group"].as_str().unwrap().to_owned();
        for who in [&self.nia, &self.bo, &self.cai] {
            let path = format!("/api/groups/{group}/join");
            self.server.post(&path, who, json!({})).await;
        }
        group
    }

    pub(crate) async fn admitted(&self, path: &str, who: &SignedIn, body: Value) -> Admission {
        let (status, body) = self.server.post(path, who, body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    /// A game Nia runs in the space with Bo, who's dealt the werewolf, Cai, Mo, Ana and Dee, in the league with this id and
    /// name if there's one. It's started, for `whole::play` to play.
    pub(crate) async fn big_game(&self, dee: &SignedIn, league: Option<(&str, &str)>) -> Table {
        let named = |name: &str| json!({ "who": { "name": name }, "born": born() });
        let mut body = named("Nia");
        body["place"] = json!({ "space": self.space });
        body["league"] = json!(league.map(|(id, _)| id));
        let mut seats = vec![self.admitted("/api/rooms", &self.nia, body).await];
        let path = format!("/api/rooms/{}/people", seats[0].room);
        for (who, name) in [
            (&self.bo, "Bo"),
            (&self.cai, "Cai"),
            (&self.mo, "Mo"),
            (&self.ana, "Ana"),
            (dee, "Dee"),
        ] {
            seats.push(self.admitted(&path, who, named(name)).await);
        }
        let mut screens = Vec::new();
        for seat in &seats {
            screens.push(self.server.enter(seat).await);
        }
        for screen in &mut screens {
            let lobby = screen.until("lobby").await;
            assert_eq!(lobby["league"], json!(league.map(|(_, name)| name)));
        }
        screens[0].say(&json!("start")).await;
        for screen in &mut screens {
            screen.until("view").await;
        }
        Table { seats, screens }
    }

    /// A room Nia opened in a place, with Bo and Cai in it.
    pub(crate) async fn room_in(&self, place: Value) -> Room {
        let named = |name: &str| json!({ "who": { "name": name }, "born": born() });
        let mut body = named("Nia");
        body["place"] = place;
        let opened = self.admitted("/api/rooms", &self.nia, body).await;
        let mut screens = vec![self.server.enter(&opened).await];
        let path = format!("/api/rooms/{}/people", opened.room);
        for (who, name) in [(&self.bo, "Bo"), (&self.cai, "Cai")] {
            let seat = self.admitted(&path, who, named(name)).await;
            screens.push(self.server.enter(&seat).await);
        }
        Room {
            id: opened.room,
            screens,
        }
    }

    pub(crate) async fn room(&self) -> Room {
        self.room_in(json!({ "space": self.space })).await
    }

    /// The ids of the cases in the space's queue, as someone's shown them, or `None` if they aren't.
    pub(crate) async fn queue(&self, who: &SignedIn) -> Option<Vec<String>> {
        self.queue_at(who, &format!("/api/spaces/{}/moderation", self.space))
            .await
    }

    pub(crate) async fn group_queue(&self, who: &SignedIn, group: &str) -> Option<Vec<String>> {
        self.queue_at(who, &format!("/api/groups/{group}/moderation"))
            .await
    }

    pub(crate) async fn queue_at(&self, who: &SignedIn, path: &str) -> Option<Vec<String>> {
        let (status, desk) = self.server.get(path, who).await;
        if status == StatusCode::NOT_FOUND {
            return None;
        }
        assert_eq!(status, StatusCode::OK, "{desk}");
        Some(ids(&desk["cases"]))
    }

    /// The ids of the cases in the instance's own queue, and in every place's.
    pub(crate) async fn instance(&self) -> (Vec<String>, Vec<String>) {
        let (_, desk) = self.server.get("/api/moderation", &self.op).await;
        (ids(&desk["cases"]), ids(&desk["elsewhere"]))
    }

    /// What someone's told of a case.
    pub(crate) async fn case(&self, who: &SignedIn, id: &str) -> (StatusCode, Value) {
        let path = format!("/api/moderation/cases/{id}");
        self.server.get(&path, who).await
    }

    pub(crate) async fn sweep(&self) -> usize {
        let state = &self.server.state;
        let mut tx = db::begin(&state.db, &state.tenant.id).await.unwrap();
        let moved = queues::sweep(&mut tx, &state.tenant.id).await.unwrap();
        tx.commit().await.unwrap();
        moved
    }
}

pub(crate) fn ids(cases: &Value) -> Vec<String> {
    let cases = cases.as_array().unwrap().iter();
    cases
        .map(|case| case["id"].as_str().unwrap().to_owned())
        .collect()
}

pub(crate) const NONE: [&str; 0] = [];
