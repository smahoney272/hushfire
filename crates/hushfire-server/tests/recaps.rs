//! Looking back on a game that's over (ADR 0152): who can, what it says and whom it names.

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
#[path = "common/whole.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod whole;

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use club::{Club, club};
use hushfire_server::names::{Names, NamesConfig};
use hushfire_server::retention::{Keeping, sweep};
use hushfire_server::tenant::TenantId;
use team::{Server, SignedIn, Table};

const GAMES: &str = "/api/account/games";

impl Club {
    async fn dee(&self) -> SignedIn {
        let dee = self.server.sign_up("dee").await;
        self.server.join(&dee, &self.link, "Dee").await;
        dee
    }

    /// Someone in the space who wasn't in the game.
    async fn eve(&self) -> SignedIn {
        let eve = self.server.sign_up("eve").await;
        self.server.join(&eve, &self.link, "Eve").await;
        eve
    }

    /// A game played to its reveal, which the village wins.
    async fn played(&self, dee: &SignedIn) -> Table {
        let mut table = Box::pin(self.big_game(dee, None)).await;
        whole::play(&mut table).await;
        whole::reveal(&mut table).await;
        table
    }

    async fn lets(&self, who: &str) {
        let path = format!("/api/spaces/{}/recaps", self.space);
        self.server
            .done(&path, &self.ana, json!({ "who": who }))
            .await;
    }

    /// Where someone looks back on their only game, and whether they're told they can.
    async fn own(&self, who: &SignedIn) -> (String, bool) {
        let (_, all) = self.server.get(GAMES, who).await;
        let game = &all["games"][0];
        let id = game["id"].as_str().unwrap();
        (format!("{GAMES}/{id}/recap"), game["recap"] == true)
    }

    /// The space's games, or nothing if someone isn't told of any.
    async fn there(&self, who: &SignedIn) -> Option<Vec<String>> {
        let at = format!("/api/spaces/{}/games", self.space);
        let (status, all) = self.server.get(&at, who).await;
        if status == StatusCode::NOT_FOUND {
            return None;
        }
        let recap = |one: &Value| format!("{at}/{}/recap", one["id"].as_str().unwrap());
        Some(all.as_array().unwrap().iter().map(recap).collect())
    }

    async fn sees(&self, who: &SignedIn, path: &str) -> Value {
        let (status, body) = self.server.get(path, who).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Neither the recap at `path` nor the game a moment at a time is there for them.
    async fn gone(&self, who: &SignedIn, path: &str) {
        for path in [path, &path.replace("/recap", "/replay")] {
            let (status, body) = self.server.get(path, who).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        }
    }

    /// The game a moment at a time, which has the same story as its recap.
    async fn replays(&self, who: &SignedIn, path: &str) -> Vec<Value> {
        let recap = self.sees(who, path).await;
        let moments = self.sees(who, &path.replace("/recap", "/replay")).await;
        let moments = moments.as_array().unwrap().clone();
        let lines: Vec<Value> = moments
            .iter()
            .flat_map(|m| m["lines"].as_array().unwrap().clone())
            .collect();
        assert_eq!(json!(lines), recap["went"]["lines"]);
        moments
    }
}

const NOBODY: Value = Value::Null;

#[tokio::test]
async fn those_who_were_in_a_game_can_look_back_on_it() {
    let club = Box::pin(club()).await;
    let (dee, eve) = (club.dee().await, club.eve().await);
    let mut table = Box::pin(club.big_game(&dee, None)).await;
    whole::play(&mut table).await;
    whole::reveal(&mut table).await;
    whole::settle(&mut table).await;
    let shown = table.screens[1].last("view").unwrap()["view"]["reveal"].clone();
    let (path, can) = club.own(&club.bo).await;
    assert!(can);
    let seen = club.sees(&club.bo, &path).await;
    // It's what everyone was shown when it was over, and nobody's own part of the screen.
    let reveal = &seen["went"]["view"]["reveal"];
    assert_eq!(reveal["seats"].as_array().unwrap().len(), 5);
    assert_eq!(*reveal, shown);
    assert_eq!(seen["went"]["view"]["you"], NOBODY);
    assert_eq!(seen["you"], 0);
    assert_eq!(seen["names"], json!([null, "Cai", "Mo", "Ana", "Dee"]));
    let moments = club.replays(&club.bo, &path).await;
    // When its phases began, for a video, and the reveal last.
    let at = path.replace("/recap", "/chapters");
    let chapters = club.sees(&club.bo, &at).await;
    let chapters = chapters.as_array().unwrap();
    assert!(chapters.len() > 2 && chapters.iter().all(|c| c["at"].is_u64()));
    assert_eq!(chapters.last().unwrap()["when"], NOBODY);
    // Nobody else is told, even a member who can look back on the game.
    let (status, _) = club.server.get(&at, &eve).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let told = moments.iter().flat_map(|m| m["told"].as_array().unwrap());
    // Everyone's side of it is there, and not only Bo's own.
    let seats: BTreeSet<u64> = told.map(|t| t["seat"].as_u64().unwrap()).collect();
    assert_eq!(seats, (0..5).collect());
    // Whoever ran it had no seat.
    let (nias, _) = club.own(&club.nia).await;
    let seen = club.sees(&club.nia, &nias).await;
    assert_eq!(seen["you"], NOBODY);
    assert_eq!(seen["names"], json!(["Bo", "Cai", "Mo", "Ana", "Dee"]));

    // The address is Bo's alone, and by default the space's other members are told of nothing.
    for who in [&club.cai, &eve, &club.op] {
        club.gone(who, &path).await;
    }
    for who in [&eve, &club.ana, &club.op] {
        assert_eq!(club.there(who).await, None);
    }

    // Someone who takes themself out isn't named to the others, and can't look back either.
    let leave = path.replace("/recap", "/leave");
    club.server.done(&leave, &club.bo, json!({})).await;
    club.gone(&club.bo, &path).await;
    let seen = club.sees(&club.nia, &nias).await;
    assert_eq!(seen["names"], json!([null, "Cai", "Mo", "Ana", "Dee"]));

    // Going back takes it away until the game's over again.
    let undo = json!({ "act": { "reference": 9, "action": "undo" } });
    table.screens[0].does(&undo, 9).await;
    club.gone(&club.nia, &nias).await;
}

#[tokio::test]
async fn a_spaces_members_can_if_it_lets_them_and_the_players_were_told() {
    let club = Box::pin(club()).await;
    let (dee, eve) = (club.dee().await, club.eve().await);
    Box::pin(club.played(&dee)).await;
    // The players of that one weren't told anyone else would see it.
    club.lets("members").await;
    assert_eq!(club.there(&eve).await.unwrap(), [""; 0]);
    let table = Box::pin(club.played(&dee)).await;
    drop(table);
    let there = club.there(&eve).await.unwrap();
    assert_eq!(there.len(), 1);
    let seen = club.sees(&eve, &there[0]).await;
    assert_eq!(seen["you"], NOBODY);
    assert_eq!(seen["names"], json!(["Bo", "Cai", "Mo", "Ana", "Dee"]));
    club.replays(&eve, &there[0]).await;

    // Whoever hides what they play is a seat to someone who wasn't there, and still named to those who were.
    let hides = |games: bool, hidden: Value| json!({ "games": games, "hidden": hidden, "kudos": true, "describes": null, "record": false });
    let shown = "/api/account/shown";
    let server = &club.server;
    server.done(shown, &club.bo, hides(false, json!([]))).await;
    server
        .done(shown, &club.cai, hides(true, json!(["werewolf"])))
        .await;
    let seen = club.sees(&eve, &there[0]).await;
    assert_eq!(seen["names"], json!([null, null, "Mo", "Ana", "Dee"]));
    let seen = club.sees(&club.mo, &there[0]).await;
    assert_eq!(seen["names"], json!(["Bo", "Cai", null, "Ana", "Dee"]));
    assert_eq!(seen["you"], 2);

    // Nobody outside the space is told of any, and members no longer are when it changes its mind.
    let sol = server.sign_up("sol").await;
    for who in [&sol, &club.op] {
        assert_eq!(club.there(who).await, None);
        club.gone(who, &there[0]).await;
    }
    club.lets("players").await;
    assert_eq!(club.there(&eve).await, None);
    club.gone(&eve, &there[0]).await;
    assert!(club.own(&club.mo).await.1);

    // Only someone who changes its settings can choose, and nobody at all deletes what there is.
    let path = format!("/api/spaces/{}/recaps", club.space);
    let refused = server
        .refused(&path, &club.bo, json!({ "who": "members" }))
        .await;
    assert_eq!(refused, "not-allowed");
    club.lets("nobody").await;
    let (own, can) = club.own(&club.mo).await;
    assert!(!can);
    club.gone(&club.mo, &own).await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM past_logs")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}

#[tokio::test]
async fn where_anyone_under_18_could_be_its_kept_for_90_days() {
    let club = Box::pin(club()).await;
    let dee = club.dee().await;
    Box::pin(club.played(&dee)).await;
    let days: Option<i32> = sqlx::query_scalar(
        "SELECT round(extract(epoch FROM l.until - now()) / 86400)::integer FROM past_logs AS l",
    )
    .fetch_one(&club.server.owner)
    .await
    .unwrap();
    assert_eq!(days, Some(90));
    club.server
        .sql("UPDATE past_logs SET until = now() - interval '1 minute'")
        .await;
    // It's gone the moment it's due, and the summary stays.
    let (path, can) = club.own(&club.bo).await;
    assert!(!can);
    club.gone(&club.bo, &path).await;
    sweep(&club.server.state.db, &TenantId::main(), Keeping::default())
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM past_logs) + 10 * (SELECT count(*) FROM past_games)",
    )
    .fetch_one(&club.server.owner)
    .await
    .unwrap();
    assert_eq!(left, 10);
}

#[tokio::test]
async fn a_narrators_note_is_for_whoever_can_look_back_and_can_be_hidden() {
    let server = Server::start_with(|config| {
        let names = NamesConfig {
            block: vec!["tapioca".to_owned()],
            ..NamesConfig::default()
        };
        config.names = Names::new(&names).unwrap();
    })
    .await;
    let club = Box::pin(Club::on(server)).await;
    let server = &club.server;
    let (dee, eve) = (club.dee().await, club.eve().await);
    club.lets("members").await;
    drop(Box::pin(club.played(&dee)).await);
    let (nias, bos) = (club.own(&club.nia).await.0, club.own(&club.bo).await.0);
    let there = club.there(&eve).await.unwrap().remove(0);
    let write = |path: &str| path.replace("/recap", "/note");
    let says = |words: &str| json!({ "words": words });

    // Only whoever ran it writes one, and its words are checked.
    let refused = server.refused(&write(&bos), &club.bo, says("Hello.")).await;
    assert_eq!(refused, "not-found");
    for bad in ["All tapioca.".to_owned(), "a".repeat(1001)] {
        let refused = server.refused(&write(&nias), &club.nia, says(&bad)).await;
        assert_eq!(refused, "bad-game-note");
    }
    server
        .done(&write(&nias), &club.nia, says("A close one."))
        .await;
    server
        .done(
            &write(&nias),
            &club.nia,
            says(" The seer \n\n nearly had it. "),
        )
        .await;
    let own = club.sees(&club.nia, &nias).await["notes"].clone();
    let id = own[0]["id"].as_str().unwrap().to_owned();
    let note = |mine: bool, hidden: bool| json!([{ "id": id, "words": "The seer\nnearly had it.", "mine": mine, "hidden": hidden }]);
    assert_eq!(own, note(true, false));
    for (who, path) in [(&club.bo, &bos), (&eve, &there)] {
        assert_eq!(club.sees(who, path).await["notes"], note(false, false));
    }

    // Whoever can see it can report it, and nobody else.
    let report = format!("/api/account/notes/{id}/report");
    let given = json!({ "category": "abuse", "words": "" });
    let sol = server.sign_up("sol").await;
    for who in [&sol, &club.nia] {
        let refused = server.refused(&report, who, given.clone()).await;
        assert_eq!(refused, "not-here");
    }
    server.done(&report, &eve, given).await;
    let (queue, _) = club.instance().await;
    let case = server.claim(&club.op, &queue[0]).await;
    let (_, view) = server.get(&case, &club.op).await;
    let kept = json!({ "game": "werewolf", "words": "The seer\nnearly had it." });
    assert_eq!(view["reports"][0]["evidence"]["note"], kept);
    let action = server.act(&club.op, &case, "hide-setup", json!({})).await;
    assert_eq!(club.sees(&club.bo, &bos).await["notes"], json!([]));
    assert_eq!(club.sees(&club.nia, &nias).await["notes"], note(true, true));
    let refused = server
        .refused(&write(&nias), &club.nia, says("Again."))
        .await;
    assert_eq!(refused, "bad-game-note");
    let lift = format!("/api/moderation/actions/{action}/lift");
    server
        .done(&lift, &club.op, json!({ "reason": "It was fine." }))
        .await;
    assert_eq!(club.sees(&club.bo, &bos).await["notes"], note(false, false));

    // It isn't shown across a block, and goes when it's taken out or whoever wrote it leaves.
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
              SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
              JOIN account_methods AS t ON t.tenant = o.tenant
              WHERE o.subject = 'bo@example.org' AND t.subject = 'nia@example.org'",
        )
        .await;
    assert_eq!(club.sees(&club.bo, &bos).await["notes"], json!([]));
    server.done(&write(&nias), &club.nia, says("")).await;
    assert_eq!(club.sees(&eve, &there).await["notes"], json!([]));
    server.done(&write(&nias), &club.nia, says("Bye.")).await;
    let leave = nias.replace("/recap", "/leave");
    server.done(&leave, &club.nia, json!({})).await;
    assert_eq!(club.sees(&eve, &there).await["notes"], json!([]));
}

impl Club {
    /// What someone with no account is answered.
    async fn anyone(&self, path: &str) -> (StatusCode, Value) {
        self.server.stranger(Method::GET, path, Value::Null).await
    }

    /// Makes a game's link from someone's page of it, or turns it off.
    async fn shares(&self, who: &SignedIn, own: &str, shared: bool) {
        let path = own.replace("/recap", "/share");
        self.server
            .done(&path, who, json!({ "shared": shared }))
            .await;
    }

    /// Where a game's link leads, for someone who was in it.
    async fn link(&self, who: &SignedIn, own: &str) -> Option<String> {
        let sharing = self.sees(who, own).await["sharing"].clone();
        let link = sharing["link"].as_str()?;
        Some(format!("/api/recaps/{link}"))
    }

    /// Neither the recap at a link nor its replay is there.
    async fn unshared(&self, link: &str) {
        for path in [link, &format!("{link}/replay")] {
            let (status, body) = self.anyone(path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        }
    }
}

#[tokio::test]
async fn a_shared_game_names_nobody_and_stops_when_anyone_in_it_says_so() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let (dee, eve) = (club.dee().await, club.eve().await);
    club.lets("anyone").await;
    drop(Box::pin(club.played(&dee)).await);
    let (nias, bos) = (club.own(&club.nia).await.0, club.own(&club.bo).await.0);
    // Members can look back as well, and nobody has a link until someone who was in it makes one.
    let there = club.there(&eve).await.unwrap().remove(0);
    let nothing = json!({ "link": null });
    assert_eq!(club.sees(&club.bo, &bos).await["sharing"], nothing);
    assert_eq!(club.sees(&eve, &there).await["sharing"], NOBODY);
    let not_eves = bos.replace("/recap", "/share");
    let refused = server.refused(&not_eves, &eve, json!({ "shared": true }));
    assert_eq!(refused.await, "not-found");

    let note = nias.replace("/recap", "/note");
    let says = json!({ "words": "Bo bluffed well." });
    server.done(&note, &club.nia, says).await;
    club.shares(&club.bo, &bos, true).await;
    let link = club.link(&club.nia, &nias).await.unwrap();
    // Making it again leaves it as it was.
    club.shares(&club.nia, &nias, true).await;
    assert_eq!(club.link(&club.bo, &bos).await.as_ref(), Some(&link));

    let (status, shared) = club.anyone(&link).await;
    assert_eq!(status, StatusCode::OK, "{shared}");
    let own = club.sees(&club.bo, &bos).await;
    assert_eq!(shared["went"], own["went"]);
    let keys: Vec<&String> = shared.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["game", "minutes", "pack", "started_at", "went"]);
    let (_, moments) = club.anyone(&format!("{link}/replay")).await;
    let replay = club.sees(&club.bo, &bos.replace("/recap", "/replay")).await;
    assert_eq!(moments, replay);
    for said in [&shared, &moments] {
        let said = said.to_string();
        for private in ["\"Bo\"", "Nia", "Dee", "bluffed", "Night Owls"] {
            assert!(!said.contains(private), "{private}");
        }
    }
    // Someone who was in it is told no more there than anyone.
    assert_eq!(server.get(&link, &club.bo).await.1, shared);

    // Anyone in it can turn it off, and the next link is another.
    club.shares(&club.nia, &nias, false).await;
    club.unshared(&link).await;
    club.shares(&club.bo, &bos, true).await;
    let next = club.link(&club.bo, &bos).await.unwrap();
    assert_ne!(next, link);
    club.unshared(&link).await;
    club.unshared("/api/recaps/nonsense").await;

    // It stops while the space doesn't allow it, or the game's pack isn't one that everyone's offered.
    club.lets("members").await;
    club.unshared(&next).await;
    assert_eq!(club.sees(&club.bo, &bos).await["sharing"], NOBODY);
    club.lets("anyone").await;
    assert_eq!(club.anyone(&next).await.0, StatusCode::OK);
    server
        .sql("UPDATE past_games SET pack = 'sha256:own'")
        .await;
    club.unshared(&next).await;
    assert_eq!(club.sees(&club.bo, &bos).await["sharing"], NOBODY);
    server.sql("UPDATE past_games SET pack = NULL").await;
    assert_eq!(club.anyone(&next).await.0, StatusCode::OK);
    // It goes with the game.
    server
        .sql("UPDATE past_logs SET until = now() - interval '1 minute'")
        .await;
    club.unshared(&next).await;
}

#[tokio::test]
async fn a_game_whose_players_werent_told_cant_be_shared() {
    let club = Box::pin(club()).await;
    let dee = club.dee().await;
    club.lets("members").await;
    drop(Box::pin(club.played(&dee)).await);
    club.lets("anyone").await;
    let (path, _) = club.own(&club.bo).await;
    assert_eq!(club.sees(&club.bo, &path).await["sharing"], NOBODY);
    let share = path.replace("/recap", "/share");
    let refused = club
        .server
        .refused(&share, &club.bo, json!({ "shared": true }));
    assert_eq!(refused.await, "not-found");
}
