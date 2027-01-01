//! Leagues (ADR 0145): who runs, joins and sees them, which games count, and when.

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

use axum::http::StatusCode;
use hushfire_server::names::{Names, NamesConfig};
use serde_json::{Value, json};

use club::{Club, club};
use team::{SignedIn, Table, born};

const NARRATOR: usize = 0;
const NONE: [Value; 0] = [];

impl Club {
    fn leagues(&self) -> String {
        format!("/api/spaces/{}/leagues", self.space)
    }

    async fn league_at(&self, name: &str) -> String {
        let body = json!({ "name": name });
        self.server.done(&self.leagues(), &self.ana, body).await;
        let seen = self.shown(&self.ana).await;
        let id = seen["leagues"].as_array().unwrap().last().unwrap()["id"].clone();
        format!("{}/{}", self.leagues(), id.as_str().unwrap())
    }

    async fn shown(&self, who: &SignedIn) -> Value {
        let (status, body) = self.server.get(&self.leagues(), who).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn joins(&self, who: &SignedIn, league: &str) {
        self.server
            .done(&format!("{league}/join"), who, json!({}))
            .await;
    }

    /// The first league's seasons, as `[season, [place, name, points, games, wins]…]`.
    async fn table(&self, who: &SignedIn) -> Value {
        let seen = self.shown(who).await;
        let seasons = seen["leagues"][0]["seasons"].as_array().unwrap().iter();
        let person = |p: &Value| json!([p["place"], p["name"], p["points"], p["games"], p["wins"]]);
        let season = |s: &Value| {
            let people = s["people"].as_array().unwrap().iter().map(person);
            json!([s["season"], people.collect::<Vec<_>>()])
        };
        seasons.map(season).collect()
    }

    /// A game that the league counts.
    async fn league_game(&self, dee: &SignedIn, league: &str) -> Table {
        let id = league.rsplit('/').next().unwrap();
        self.big_game(dee, Some((id, "Winter nights"))).await
    }
}

#[tokio::test]
async fn a_game_counts_for_those_who_joined_once_everything_in_it_is_shown() {
    let club = Box::pin(club()).await;
    let dee = club.server.sign_up("dee").await;
    club.server.join(&dee, &club.link, "Dee").await;
    let league = club.league_at("Winter nights").await;
    for who in [&club.bo, &club.cai, &club.mo, &club.nia] {
        club.joins(who, &league).await;
    }
    let nobody = json!([[
        1,
        [
            [1, "Bo", 0, 0, 0],
            [1, "Cai", 0, 0, 0],
            [1, "Mo", 0, 0, 0],
            [1, "Nia", 0, 0, 0]
        ]
    ]]);
    let mut table = Box::pin(club.league_game(&dee, &league)).await;
    whole::play(&mut table).await;
    // It's over, but the Narrator could still go back, and nobody has been shown who was who.
    assert_eq!(club.table(&club.bo).await, nobody);
    whole::reveal(&mut table).await;
    // The village won. Nia ran it, and Ana and Dee haven't joined.
    let after = json!([[
        1,
        [
            [1, "Cai", 3, 1, 1],
            [1, "Mo", 3, 1, 1],
            [3, "Bo", 1, 1, 0],
            [4, "Nia", 0, 0, 0]
        ]
    ]]);
    assert_eq!(club.table(&dee).await, after);
    let undo = json!({ "act": { "reference": 9, "action": "undo" } });
    table.screens[NARRATOR].does(&undo, 9).await;
    assert_eq!(club.table(&club.bo).await, nobody);
    whole::ends(&mut table).await;
    whole::reveal(&mut table).await;
    assert_eq!(club.table(&club.bo).await, after);

    // The next season starts from nothing, once however often it's asked for, and the last one stays.
    let season = format!("{league}/season");
    for _ in 0..2 {
        club.server
            .done(&season, &club.ana, json!({ "after": 1 }))
            .await;
    }
    let first = json!([
        1,
        [[1, "Cai", 3, 1, 1], [1, "Mo", 3, 1, 1], [3, "Bo", 1, 1, 0]]
    ]);
    assert_eq!(
        club.table(&club.bo).await,
        json!([[2, nobody[0][1]], first])
    );

    let (_, data) = club.server.get("/api/account/data", &club.cai).await;
    let mine = json!([{ "name": "Winter nights", "space": "Night Owls", "season": 1, "games": 1, "wins": 1 }]);
    assert_eq!(data["leagues"], mine);

    // Leaving takes everything with it, and so does leaving the space.
    club.server
        .done(&format!("{league}/leave"), &club.cai, json!({}))
        .await;
    let left = format!("/api/spaces/{}/leave", club.space);
    club.server.done(&left, &club.mo, json!({})).await;
    club.joins(&club.cai, &league).await;
    let now = json!([
        [
            2,
            [[1, "Bo", 0, 0, 0], [1, "Cai", 0, 0, 0], [1, "Nia", 0, 0, 0]]
        ],
        [1, [[1, "Bo", 1, 1, 0]]],
    ]);
    assert_eq!(club.table(&club.bo).await, now);
}

#[tokio::test]
async fn only_whoever_changes_the_spaces_settings_runs_them_and_only_its_members_see_them() {
    let club = Box::pin(club()).await;
    let stranger = club.server.sign_up("sol").await;
    let league = club.league_at("Winter nights").await;
    let seen = club.shown(&club.bo).await;
    assert_eq!(seen["manages"], false);
    assert_eq!(club.shown(&club.ana).await["manages"], true);
    let one = &seen["leagues"][0];
    assert_eq!(
        [&one["name"], &one["season"], &one["joined"]],
        [&json!("Winter nights"), &json!(1), &json!(false)]
    );

    let server = &club.server;
    let after = json!({ "after": 1 });
    let asks = [
        (club.leagues(), json!({ "name": "Mine" })),
        (format!("{league}/season"), after.clone()),
        (format!("{league}/remove"), json!({})),
    ];
    for (path, body) in &asks {
        for (who, why) in [
            (&club.nia, "not-allowed"),
            (&club.mo, "not-allowed"),
            (&club.op, "not-found"),
            (&stranger, "not-found"),
        ] {
            assert_eq!(server.refused(path, who, body.clone()).await, why, "{path}");
        }
    }
    let join = format!("{league}/join");
    for who in [&stranger, &club.op] {
        assert_eq!(
            server.get(&club.leagues(), who).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(server.refused(&join, who, json!({})).await, "not-found");
    }
    // Another space's owner can't reach it through their own.
    let other = server.make(&stranger, "Elsewhere", "Sol").await;
    let id = league.rsplit('/').next().unwrap();
    let theirs = format!("/api/spaces/{other}/leagues/{id}");
    assert_eq!(
        server
            .refused(&format!("{theirs}/join"), &stranger, json!({}))
            .await,
        "not-found"
    );
    assert_eq!(
        server
            .refused(&format!("{theirs}/season"), &stranger, after)
            .await,
        "not-found"
    );
    server
        .done(&format!("{theirs}/remove"), &stranger, json!({}))
        .await;
    assert_eq!(
        club.shown(&club.bo).await["leagues"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    server
        .done(&format!("{league}/remove"), &club.ana, json!({}))
        .await;
    assert_eq!(club.shown(&club.bo).await["leagues"], json!(NONE));
    let (_, log) = server
        .get(&format!("/api/spaces/{}/log", club.space), &club.ana)
        .await;
    let entries = log["page"]["entries"].as_array().unwrap().iter();
    let entries = entries.map(|e| &e["says"]);
    let ours = entries.filter(|e| e["thing"] == "Winter nights");
    let did: Vec<&Value> = ours.map(|e| &e["action"]).collect();
    assert_eq!(did, ["league-removed", "league-made"]);
}

#[tokio::test]
async fn a_space_has_so_many_and_their_names_are_checked() {
    let mut club = Box::pin(club()).await;
    let mut names = NamesConfig::default();
    names.block.push("tapioca".to_owned());
    club.server.state = club
        .server
        .state
        .clone()
        .with_names(Names::new(&names).unwrap());
    let asking = |name: &str| json!({ "name": name });
    let at = club.leagues();
    let why = club.server.refused(&at, &club.ana, asking("  ")).await;
    assert_eq!(why, "bad-name");
    let why = club
        .server
        .refused(&at, &club.ana, asking("tapioca league"))
        .await;
    assert_eq!(why, "name-blocked");
    for number in 1..=5 {
        club.league_at(&format!("League {number}")).await;
    }
    let why = club
        .server
        .refused(&at, &club.ana, asking("League 6"))
        .await;
    assert_eq!(why, "too-many-leagues");
}

#[tokio::test]
async fn someone_banned_isnt_in_the_standings_they_joined() {
    let club = Box::pin(club()).await;
    let league = club.league_at("Winter nights").await;
    for who in [&club.bo, &club.cai] {
        club.joins(who, &league).await;
    }
    let mut room = club.room().await;
    let case = room.report("abuse").await;
    let case = club.server.claim(&club.mo, &case).await;
    club.server.act(&club.mo, &case, "ban", json!({})).await;
    assert_eq!(
        club.table(&club.bo).await,
        json!([[1, [[1, "Bo", 0, 0, 0]]]])
    );
}

#[tokio::test]
async fn a_room_counts_only_in_a_league_of_its_own_space() {
    let club = Box::pin(club()).await;
    let league = club.league_at("Winter nights").await;
    let id = league.rsplit('/').next().unwrap();
    let group = club.group().await;
    let (_, seen) = club
        .server
        .get(&format!("/api/groups/{group}/leagues"), &club.bo)
        .await;
    assert_eq!(
        [&seen["leagues"][0]["id"], &seen["manages"]],
        [&json!(id), &json!(false)]
    );
    let elsewhere = club.server.make(&club.nia, "Elsewhere", "Nia").await;
    let opens = async |place: Value, league: &str| {
        let mut body = json!({ "who": { "name": "Nia" }, "born": born(), "league": league });
        if !place.is_null() {
            body["place"] = place;
        }
        let (status, body) = club.server.post("/api/rooms", &club.nia, body).await;
        (status, body["reason"].clone())
    };
    let made = (StatusCode::CREATED, Value::Null);
    let refused = (StatusCode::FORBIDDEN, json!("no-league"));
    assert_eq!(opens(json!({ "space": club.space }), id).await, made);
    assert_eq!(opens(json!({ "group": group }), id).await, made);
    assert_eq!(opens(json!({ "space": elsewhere }), id).await, refused);
    assert_eq!(opens(Value::Null, id).await, refused);
    // Rooms outlive the league they counted in.
    club.server
        .done(&format!("{league}/remove"), &club.ana, json!({}))
        .await;
    assert_eq!(opens(json!({ "space": club.space }), id).await, refused);
}
