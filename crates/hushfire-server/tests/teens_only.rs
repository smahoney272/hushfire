//! Spaces for teenagers only (ADR 0062), over the server's own routes: what an instance needs before it
//! offers them, which adults are let into one, and who sees its reports.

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
#[path = "common/listed.rs"]
mod listed;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::moderation::Role;
use hushfire_server::room::protocol::Admission;
use hushfire_server::safety::Born;
use serde_json::{Value, json};
use spaces::{id_of, teen};
use team::{ORIGIN, Server, SignedIn, born, person};

const CHECKLIST: &str = "/api/console/safeguarding";
const VETTED: &str = "/api/console/vetted";
const SAFETY: &str = "/api/console/safety";

fn filled() -> Value {
    json!({ "lead": "Sam Reed, safe@example.org", "response_hours": 12, "waived": false })
}

fn waived() -> Value {
    json!({ "lead": "", "response_hours": null, "waived": true, "agreed": true })
}

fn vetting(name: &str, on: impl Into<Value>) -> Value {
    json!({ "who": format!("{name}@example.org"), "checked_on": on.into() })
}

/// Changes one safety setting, or says why not.
async fn set(server: &Server, op: &SignedIn, name: &str, value: Value) -> Result<(), Value> {
    let (_, stored) = server.get(SAFETY, op).await;
    let mut settings = stored["settings"].clone();
    settings[name] = value;
    let body = json!({ "version": stored["version"], "settings": settings, "loosen": true });
    let (status, body) = server.post(SAFETY, op, body).await;
    if status == StatusCode::NO_CONTENT {
        Ok(())
    } else {
        Err(body["reason"].clone())
    }
}

async fn offer(server: &Server, op: &SignedIn) -> Result<(), Value> {
    let all = json!(["mixed", "adults-only", "teens-only"]);
    set(server, op, "audiences", all).await
}

/// A teens-only space. Vera, who's vetted, owns it, and the teenagers Tia and Tom are in it. Mo is the
/// instance's vetted moderator, and Al an adult nobody has checked.
struct Club {
    server: Server,
    op: SignedIn,
    mo: SignedIn,
    vera: SignedIn,
    tia: SignedIn,
    tom: SignedIn,
    al: SignedIn,
    space: String,
    link: String,
}

fn making(called: &str) -> Value {
    json!({ "name": "Young Owls", "audience": "teens-only", "called": called })
}

impl Club {
    async fn new() -> Self {
        Self::on(Box::pin(Server::start()).await).await
    }

    /// One whose space lists its games, on an instance that does, with accounts old enough to.
    async fn listing() -> Self {
        Box::pin(Self::listing_with(|_| ())).await
    }

    /// The same, with more of its configuration changed.
    async fn listing_with(change: impl FnOnce(&mut InstanceConfig)) -> Self {
        let server = Server::start_with(|config| {
            config.public.rooms.online = OnlineRooms::Public;
            change(config);
        });
        let club = Self::on(Box::pin(server).await).await;
        club.age_accounts().await;
        let on = json!({ "on": true });
        club.server
            .change(&club.vera, &club.space, "lists-games", on)
            .await;
        club
    }

    /// Everyone who has an account made it two days ago.
    async fn age_accounts(&self) {
        let sql = "UPDATE accounts SET created_at = now() - interval '2 days'";
        self.server.sql(sql).await;
    }

    async fn on(server: Server) -> Self {
        let op = server.hire("op", Role::Operator).await;
        let mo = server.hire("mo", Role::Moderator).await;
        let vera = server.sign_up("vera").await;
        let al = server.sign_up("al").await;
        let tia = server.sign_up_born("tia", teen()).await;
        let tom = server.sign_up_born("tom", teen()).await;
        for name in ["mo", "vera"] {
            server.done(VETTED, &op, vetting(name, "2026-01-31")).await;
        }
        server.done(CHECKLIST, &op, filled()).await;
        offer(&server, &op).await.unwrap();
        let made = server.done("/api/spaces", &vera, making("Vera")).await;
        let space = made["space"].as_str().unwrap().to_owned();
        let link = server.link(&vera, &space).await;
        server.join(&tia, &link, "Tia").await;
        server.join(&tom, &link, "Tom").await;
        Self {
            server,
            op,
            mo,
            vera,
            tia,
            tom,
            al,
            space,
            link,
        }
    }

    fn at(&self) -> String {
        format!("/api/spaces/{}", self.space)
    }

    /// Why someone can't come in, or nothing if they can.
    async fn shut(&self, who: &SignedIn) -> Value {
        self.server.get(&self.at(), who).await.1["reason"].clone()
    }

    async fn role(&self, name: &str, role: &str, has: bool) -> Value {
        let view = self.server.space(&self.vera, &self.space).await;
        let body = json!({ "member": id_of(&view, name), "role": role, "has": has });
        let path = format!("{}/roles", self.at());
        self.server.post(&path, &self.vera, body).await.1["reason"].clone()
    }

    /// Who somebody's shown, and whether each is kept out.
    async fn members(&self, who: &SignedIn) -> Vec<(String, bool)> {
        let view = self.server.space(who, &self.space).await;
        let members = view["members"].as_array().unwrap().iter();
        let one = |m: &Value| {
            let name = m["name"].as_str().unwrap().to_owned();
            (name, m["kept_out"].as_bool().unwrap())
        };
        members.map(one).collect()
    }

    async fn enter(
        &self,
        path: &str,
        who: &SignedIn,
        (name, born): (&str, Born),
    ) -> Result<Admission, Value> {
        let mut body = json!({ "who": { "name": name }, "born": born });
        if path == "/api/rooms" {
            body["place"] = json!({ "space": self.space });
        }
        let (status, body) = self.server.post(path, who, body).await;
        if status == StatusCode::CREATED {
            Ok(serde_json::from_value(body).unwrap())
        } else {
            Err(body["reason"].clone())
        }
    }

    async fn vet(&self, name: &str, on: impl Into<Value>) {
        let body = vetting(name, on);
        self.server.done(VETTED, &self.op, body).await;
    }
}

#[tokio::test]
async fn nothing_is_offered_until_the_checklist_is_done() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    server.hire("mo", Role::Moderator).await;
    server.sign_up("vera").await;
    server.sign_up_born("tia", teen()).await;
    let ready = async || server.get(CHECKLIST, &op).await.1["ready"].clone();
    assert_eq!(offer(&server, &op).await, Err(json!("teens-only")));
    server.done(CHECKLIST, &op, filled()).await;
    // Vetting someone outside the team isn't enough: the reports need someone.
    server
        .done(VETTED, &op, vetting("vera", "2026-01-31"))
        .await;
    assert_eq!(ready().await, false);
    assert_eq!(offer(&server, &op).await, Err(json!("teens-only")));
    server.done(VETTED, &op, vetting("mo", "2026-02-01")).await;
    assert_eq!(ready().await, true);
    // A private room can't be for teenagers only, so it can't be all there is.
    let only = set(&server, &op, "audiences", json!(["teens-only"])).await;
    assert_eq!(only, Err(json!("no-audience")));
    offer(&server, &op).await.unwrap();

    // While they're offered, nothing they depend on goes.
    let mut no_lead = filled();
    no_lead["lead"] = json!(" ");
    let mut no_time = filled();
    no_time["response_hours"] = Value::Null;
    let gone = json!({ "who": "mo@example.org", "role": null });
    let audits = json!({ "who": "mo@example.org", "role": "auditor" });
    for (path, body) in [
        (CHECKLIST, no_lead),
        (CHECKLIST, no_time),
        (VETTED, vetting("mo", Value::Null)),
        ("/api/console/team", gone),
        ("/api/console/team", audits),
    ] {
        let why = server.refused(path, &op, body.clone()).await;
        assert_eq!(why, "checklist-in-use", "{body}");
    }
    server.done(VETTED, &op, vetting("vera", Value::Null)).await;

    for (body, why) in [
        (vetting("nobody", "2026-01-01"), "no-account"),
        (vetting("tia", "2026-01-01"), "under-18"),
        (vetting("vera", "2026-02-30"), "bad-date"),
        (vetting("vera", "2999-01-01"), "bad-date"),
        (vetting("vera", "yesterday"), "bad-date"),
    ] {
        assert_eq!(server.refused(VETTED, &op, body).await, why);
    }
    let mut late = filled();
    late["response_hours"] = json!(73);
    assert_eq!(server.refused(CHECKLIST, &op, late).await, "bad-hours");

    // Everyone can read what's filled in, but not who's vetted.
    let (_, page) = server
        .stranger(Method::GET, "/api/safety", Value::Null)
        .await;
    assert_eq!(page["safeguarding"], filled());
    assert!(!page.to_string().contains("example.org\",\"checked"));
    let log = server.log().await;
    let done = |what: &str| log.iter().filter(|action| *action == what).count();
    assert_eq!(done("safeguarding-changed"), 1);
    assert_eq!(done("vetting-changed"), 3);
}

#[tokio::test]
async fn only_an_operator_fills_it_in_and_waiving_it_takes_agreement() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ada = server.hire("ada", Role::Auditor).await;
    for who in [&mo, &ada] {
        assert_eq!(server.get(CHECKLIST, who).await.0, StatusCode::FORBIDDEN);
        for (path, body) in [(CHECKLIST, waived()), (VETTED, vetting("mo", "2026-01-01"))] {
            assert_eq!(server.refused(path, who, body).await, "not-allowed");
        }
    }
    let mut unsure = waived();
    unsure["agreed"] = json!(false);
    assert_eq!(server.refused(CHECKLIST, &op, unsure).await, "loosens");
    // Doing without vetting takes the waiver.
    let any = async || set(&server, &op, "teens_only_staff", json!("any-adult")).await;
    assert_eq!(any().await, Err(json!("unvetted-staff")));
    server.done(CHECKLIST, &op, waived()).await;
    offer(&server, &op).await.unwrap();
    // Waiving it doesn't open them to adults nobody has checked. That's the operator's to choose as well.
    let why = server.refused("/api/spaces", &mo, making("Mo")).await;
    assert_eq!(why, "not-vetted");
    any().await.unwrap();
    server.done("/api/spaces", &mo, making("Mo")).await;
    let mut back = filled();
    back["lead"] = json!("");
    assert_eq!(
        server.refused(CHECKLIST, &op, back).await,
        "checklist-in-use"
    );
    let (_, page) = server
        .stranger(Method::GET, "/api/safety", Value::Null)
        .await;
    assert_eq!(page["safeguarding"]["waived"], true);
    let departures = page["departures"].as_array().unwrap();
    let looser = json!({ "setting": "teens_only_staff", "direction": "looser" });
    assert!(departures.contains(&looser), "{departures:?}");
}

#[tokio::test]
async fn an_adult_comes_in_only_once_theyre_vetted_and_have_a_role() {
    let club = Club::new().await;
    let server = &club.server;
    assert_eq!(club.shut(&club.tia).await, Value::Null);
    let named = |name: &str| json!({ "name": name });
    // Nobody unchecked gets in by the link, or makes one of their own.
    let why = server.refused(&club.link, &club.al, named("Al")).await;
    assert_eq!(why, "not-vetted");
    let why = server.refused("/api/spaces", &club.al, making("Al")).await;
    assert_eq!(why, "not-vetted");

    club.vet("al", "2026-03-01").await;
    server.join(&club.al, &club.link, "Al").await;
    assert_eq!(club.shut(&club.al).await, "needs-role");
    let seen = |out: &[(&str, bool)]| -> Vec<(String, bool)> {
        out.iter().map(|(n, k)| ((*n).to_owned(), *k)).collect()
    };
    // Only whoever could let them in is told they're waiting.
    let all = [
        ("Vera", false),
        ("Tia", false),
        ("Tom", false),
        ("Al", true),
    ];
    assert_eq!(club.members(&club.vera).await, seen(&all));
    assert_eq!(club.members(&club.tia).await, seen(&all[..3]));
    // Nor do they get into a room, or a group.
    assert_eq!(club.role("Tia", "narrator", true).await, Value::Null);
    let room = club
        .enter("/api/rooms", &club.tia, ("Tia", teen()))
        .await
        .unwrap();
    let people = format!("/api/rooms/{}/people", room.room);
    let refused = club.enter(&people, &club.al, ("Al", born())).await;
    assert_eq!(refused.err().unwrap(), "members-only");
    let body = json!({ "name": "Quiet table", "joining": "open" });
    let path = format!("{}/groups", club.at());
    let made = server.done(&path, &club.vera, body).await;
    let group = format!("/api/groups/{}", made["group"].as_str().unwrap());
    server
        .done(&format!("{group}/join"), &club.tom, json!({}))
        .await;
    let why = server
        .refused(&format!("{group}/join"), &club.al, json!({}))
        .await;
    assert_eq!(why, "needs-role");

    assert_eq!(club.role("Al", "narrator", true).await, Value::Null);
    assert_eq!(club.shut(&club.al).await, Value::Null);
    let seat = club.enter(&people, &club.al, ("Al", born())).await.unwrap();
    server.enter(&seat).await;
    assert_eq!(server.get(&group, &club.al).await.0, StatusCode::OK);

    // It closes to them at once when they aren't vetted any more, or have nothing to do there.
    club.vet("al", Value::Null).await;
    assert_eq!(club.shut(&club.al).await, "not-vetted");
    assert_eq!(server.get(&group, &club.al).await.0, StatusCode::FORBIDDEN);
    assert_eq!(club.role("Al", "moderator", true).await, "not-vetted");
    club.vet("al", "2026-03-01").await;
    assert_eq!(club.shut(&club.al).await, Value::Null);
    assert_eq!(club.role("Al", "narrator", false).await, Value::Null);
    assert_eq!(club.shut(&club.al).await, "needs-role");
    // They can always leave.
    let leave = format!("{}/leave", club.at());
    server.done(&leave, &club.al, json!({})).await;

    // Someone who turns 18 is an adult like any other.
    server
        .sql(
            "UPDATE accounts SET age_band = '18+' WHERE id IN (
                  SELECT account FROM scope_members WHERE name = 'Tia')",
        )
        .await;
    assert_eq!(club.shut(&club.tia).await, "not-vetted");
}

#[tokio::test]
async fn an_operator_can_keep_them_to_the_instances_own_team() {
    let club = Club::new().await;
    set(
        &club.server,
        &club.op,
        "teens_only_staff",
        json!("vetted-team"),
    )
    .await
    .unwrap();
    assert_eq!(club.shut(&club.vera).await, "not-vetted");
    club.server.join(&club.mo, &club.link, "Mo").await;
    assert_eq!(club.shut(&club.mo).await, "needs-role");
    // It has nobody to run it now, and an operator can give it someone who may.
    let (_, ownerless) = club.server.get("/api/console/spaces", &club.op).await;
    let one = &ownerless[0];
    assert_eq!(
        (&one["owner_not_vetted"], &one["owner_banned"]),
        (&json!(true), &json!(false))
    );
    let candidates = one["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1, "{candidates:?}");
    assert_eq!(candidates[0]["name"], "Mo");
    let path = format!("/api/console/spaces/{}/owner", club.space);
    let body = json!({ "member": candidates[0]["member"] });
    club.server.done(&path, &club.op, body).await;
    assert_eq!(club.shut(&club.mo).await, Value::Null);
    let view = club.server.space(&club.mo, &club.space).await;
    assert_eq!(view["deletes"], true);
}

#[tokio::test]
async fn its_reports_are_only_for_people_who_are_vetted() {
    let club = Club::new().await;
    let server = &club.server;
    let max = server.hire("max", Role::Moderator).await;
    assert_eq!(club.role("Tia", "narrator", true).await, Value::Null);
    let room = club
        .enter("/api/rooms", &club.tia, ("Tia", teen()))
        .await
        .unwrap();
    let people = format!("/api/rooms/{}/people", room.room);
    let seat = club
        .enter(&people, &club.tom, ("Tom", teen()))
        .await
        .unwrap();
    let mut tia = server.enter(&room).await;
    let mut tom = server.enter(&seat).await;
    // One for the space's own moderators, then one that goes straight to the instance's.
    let abuse = tia.report(person(1), "abuse").await;
    let harm = tom.report(person(0), "child-safety").await;
    for (id, queue, category) in [
        (abuse, "elsewhere", "abuse"),
        (harm, "cases", "child-safety"),
    ] {
        let path = format!("/api/moderation/cases/{id}");
        // Neither the operator nor the other moderator has been checked.
        for (who, sees) in [(&club.mo, true), (&club.op, false), (&max, false)] {
            let (_, desk) = server.get("/api/moderation", who).await;
            let listed = desk[queue].as_array().unwrap();
            assert_eq!(listed.iter().any(|c| c["id"] == *id), sees, "{category}");
            let status = server.get(&path, who).await.0;
            assert_eq!(status == StatusCode::OK, sees, "{category}");
        }
    }
    // They can't see into its queue either.
    let desk = format!("{}/moderation", club.at());
    assert_eq!(server.get(&desk, &max).await.0, StatusCode::NOT_FOUND);

    // If the last vetted one deletes their account, an operator has to be able to look.
    server
        .sql(
            "DELETE FROM accounts WHERE id IN (
                  SELECT account FROM account_methods WHERE subject = 'mo@example.org')",
        )
        .await;
    for (who, sees) in [(&club.op, 1), (&max, 0)] {
        let cases = server.cases(who).await;
        assert_eq!(cases.len(), sees);
    }
}

#[tokio::test]
async fn a_moderator_who_loses_their_vetting_loses_the_queue() {
    let club = Club::new().await;
    club.vet("al", "2026-03-01").await;
    club.server.join(&club.al, &club.link, "Al").await;
    assert_eq!(club.role("Al", "moderator", true).await, Value::Null);
    let desk = format!("{}/moderation", club.at());
    assert_eq!(club.server.get(&desk, &club.al).await.0, StatusCode::OK);
    club.vet("al", Value::Null).await;
    assert_eq!(
        club.server.get(&desk, &club.al).await.0,
        StatusCode::NOT_FOUND
    );
    // What was recorded about them is in their download while it's kept.
    let (_, data) = club.server.get("/api/account/data", &club.vera).await;
    assert_eq!(data["vetted_on"], "2026-01-31");
}

#[tokio::test]
async fn an_adult_is_out_of_its_rooms_as_soon_as_it_closes_to_them() {
    let club = Club::new().await;
    club.vet("al", "2026-03-01").await;
    club.server.join(&club.al, &club.link, "Al").await;
    assert_eq!(club.role("Al", "narrator", true).await, Value::Null);
    let room = club
        .enter("/api/rooms", &club.al, ("Al", born()))
        .await
        .unwrap();
    let mut al = club.server.enter(&room).await;
    let people = format!("/api/rooms/{}/people", room.room);
    let mut others = Vec::new();
    for who in [("Tia", &club.tia), ("Tom", &club.tom)] {
        let seat = club.enter(&people, who.1, (who.0, teen())).await.unwrap();
        others.push(club.server.enter(&seat).await);
    }

    // Losing the only role that let them in.
    assert_eq!(club.role("Al", "narrator", false).await, Value::Null);
    assert_eq!(al.ends().await["reason"], "refused");
    assert_eq!(club.role("Al", "narrator", true).await, Value::Null);

    // The same in the middle of a game, which waits for nobody.
    let mut al = club.server.enter(&room).await;
    for name in ["una", "vic", "wes"] {
        let who = club.server.sign_up_born(name, teen()).await;
        club.server.join(&who, &club.link, name).await;
        let seat = club.enter(&people, &who, (name, teen())).await.unwrap();
        others.push(club.server.enter(&seat).await);
    }
    al.say(&json!("start")).await;
    al.until("view").await;
    club.vet("al", Value::Null).await;
    assert_eq!(al.ends().await["reason"], "refused");
    let mut again = club.server.enter(&room).await;
    assert_eq!(again.ends().await["reason"], "refused");
    // The teenagers are still there.
    for screen in &mut others {
        screen.settle().await;
    }
}

impl Club {
    /// Someone lists a game in the space that starts in a few hours, and this is where it is.
    async fn lists(&self, who: &SignedIn, title: &str) -> String {
        let game = listed::game_saying(3, title, json!({}));
        let at = format!("{}/listings", self.at());
        let made = self.server.done(&at, who, game).await;
        format!("/api/listings/{}", made["id"].as_str().unwrap())
    }

    /// Whether someone's shown a listing, which its own page and the directory have to agree about.
    async fn sees(&self, who: &SignedIn, path: &str) -> bool {
        let (status, _) = self.server.get(path, who).await;
        let search = listed::search(&json!({}));
        let (_, found) = self.server.post(listed::FIND, who, search).await;
        let id = path.rsplit('/').next().unwrap();
        let listings = found["listings"].as_array().unwrap();
        let there = listings.iter().any(|one| one["listing"]["id"] == id);
        assert_eq!(status == StatusCode::OK, there, "{path}");
        there
    }
}

#[tokio::test]
async fn its_listed_games_are_shown_to_teenagers_and_no_adult_but_those_who_help_run_it() {
    let club = Box::pin(Club::listing()).await;
    let server = &club.server;
    let path = club.lists(&club.vera, "Young embers").await;
    // Zoe's in no space.
    let zoe = server.sign_up_born("zoe", teen()).await;
    for who in [&club.tia, &zoe, &club.vera] {
        assert!(club.sees(who, &path).await);
    }
    let (_, page) = server.get(&path, &zoe).await;
    assert_eq!(page["audience"], "teens-only");

    // Neither someone nobody's checked, nor the instance's own team, nor someone vetted with nothing to do there.
    club.vet("al", "2026-03-01").await;
    server.join(&club.al, &club.link, "Al").await;
    for who in [&club.al, &club.op, &club.mo] {
        assert!(!club.sees(who, &path).await);
        let seat = json!({ "called": "Al", "note": "" });
        let no = server.refused(&format!("{path}/seat"), who, seat).await;
        assert_eq!(no, "not-found");
        let host = server.get(&format!("{path}/host"), who).await;
        assert_eq!(host.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(club.role("Al", "narrator", true).await, Value::Null);
    assert!(club.sees(&club.al, &path).await);
    club.age_accounts().await;
    let theirs = club.lists(&club.al, "Al's embers").await;
    assert!(club.sees(&zoe, &theirs).await);

    // Once they aren't vetted, their own game goes from everyone too.
    club.vet("al", Value::Null).await;
    assert!(!club.sees(&club.al, &path).await);
    assert!(!club.sees(&zoe, &theirs).await);
    // Someone under 18 still can't put themself in front of strangers.
    assert_eq!(club.role("Tia", "narrator", true).await, Value::Null);
    let at = format!("{}/listings", club.at());
    let game = listed::game_saying(3, "Tia's", json!({}));
    assert_eq!(server.refused(&at, &club.tia, game).await, "under-18");
}

#[tokio::test]
async fn an_adult_it_closes_to_is_out_of_a_listed_games_room() {
    let club = Box::pin(Club::listing()).await;
    let server = &club.server;
    club.vet("al", "2026-03-01").await;
    server.join(&club.al, &club.link, "Al").await;
    assert_eq!(club.role("Al", "narrator", true).await, Value::Null);
    let path = club.lists(&club.al, "Young embers").await;
    let zoe = server.sign_up_born("zoe", teen()).await;
    let seat = json!({ "called": "Zoe", "note": "" });
    server.done(&format!("{path}/seat"), &zoe, seat).await;
    let soon = "UPDATE listings SET starts_at = now() + interval '5 minutes'";
    server.sql(soon).await;

    let room = format!("{path}/room");
    let mut screens = Vec::new();
    for (who, name) in [(&club.al, "Al"), (&zoe, "Zoe")] {
        let made = server.done(&room, who, json!({ "name": name })).await;
        let admission: Admission = serde_json::from_value(made).unwrap();
        screens.push(server.enter(&admission).await);
    }
    let mut zoes = screens.pop().unwrap();
    let mut als = screens.pop().unwrap();
    club.vet("al", Value::Null).await;
    assert_eq!(als.ends().await["reason"], "refused");
    zoes.settle().await;
    let no = server.post(&room, &club.al, json!({ "name": "Al" })).await;
    assert_eq!(no.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn its_games_are_never_in_the_public_feed() {
    let feeds = |config: &mut InstanceConfig| {
        config.public.rooms.feed = true;
        config.tenant = team::own_tenant();
    };
    let club = Box::pin(Club::listing_with(feeds)).await;
    let server = &club.server;
    club.lists(&club.vera, "Young embers").await;
    let at = format!("{}/in-feed", club.at());
    let no = server.refused(&at, &club.vera, json!({ "on": true })).await;
    assert_eq!(no, "bad-audience");
    // Not even if the database says so.
    server.sql("UPDATE scopes SET in_feed = lists_games").await;
    let feed = server.request(Method::GET, "/api/feed", None, ORIGIN, Value::Null);
    let (status, feed) = feed.await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(feed["games"], json!([]));
}

#[tokio::test]
async fn a_report_about_its_listed_game_is_only_for_people_who_are_vetted() {
    let club = Box::pin(Club::listing()).await;
    let path = club.lists(&club.vera, "Young embers").await;
    let ned = club.server.hire("ned", Role::Moderator).await;
    let report = json!({ "category": "abuse", "words": "It's an advert." });
    let at = format!("{path}/report");
    let made = club.server.done(&at, &club.tia, report).await;
    let id = made["report"].clone();
    let page = format!("/api/moderation/cases/{}", id.as_str().unwrap());
    for (who, sees) in [(&club.mo, true), (&ned, false), (&club.op, false)] {
        let status = club.server.get(&page, who).await.0;
        assert_eq!(status == StatusCode::OK, sees);
    }
}
