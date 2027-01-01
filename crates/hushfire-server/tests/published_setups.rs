//! Setups published for everyone (ADR 0142): who's shown them, that nobody is told who published one, and what's refused.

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

use axum::http::{Method, StatusCode};
use hushfire_server::names::{Names, NamesConfig};
use hushfire_server::packs::PackRules;
use serde_json::{Value, json};

use club::{Club, club};
use team::{Server, SignedIn};

const SETUPS: &str = "/api/setups";
const NONE: [Value; 0] = [];

/// A setup of Folk Werewolf without some roles.
fn without(name: &str, roles: &[&str]) -> Value {
    json!({ "name": name, "game": "werewolf", "modifiers": [], "changes": { "without": roles } })
}

async fn all(server: &Server, who: &SignedIn) -> Value {
    let (status, body) = server.get(SETUPS, who).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Those people have published, as someone is shown them.
async fn theirs(server: &Server, who: &SignedIn) -> Vec<Value> {
    let all = all(server, who).await;
    let setups = all["setups"].as_array().unwrap().iter();
    setups.filter(|one| !one["id"].is_null()).cloned().collect()
}

async fn publish(server: &Server, who: &SignedIn, setup: Value) {
    server.done(SETUPS, who, setup).await;
}

fn at(setup: &Value, act: &str) -> String {
    format!("{SETUPS}/{}/{act}", setup["id"].as_str().unwrap())
}

#[tokio::test]
async fn one_is_shown_to_everyone_and_nobody_is_told_whose_it_is() {
    let Club {
        server, nia, bo, ..
    } = club().await;
    let shipped = all(&server, &bo).await;
    assert_eq!(shipped["publishes"], true);
    let first = &shipped["setups"][0];
    assert_eq!(first["setup"]["game"], "werewolf");
    assert_eq!(first["setup"]["name"], "");
    let roles = first["roles"].as_u64().unwrap();

    publish(&server, &nia, without("  No   seer ", &["seer"])).await;
    let seen = theirs(&server, &bo).await;
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["setup"], without("No seer", &["seer"]));
    assert_eq!(seen[0]["mine"], false);
    assert_eq!(seen[0]["roles"], roles - 1);
    assert_eq!(seen[0]["players"], first["players"]);
    let keys: Vec<&String> = seen[0].as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "at", "complex", "hidden", "id", "key", "liked", "likes", "mine", "played", "players",
            "plays", "roles", "setup"
        ]
    );
    assert_eq!(theirs(&server, &nia).await[0]["mine"], true);
    let (status, _) = server.stranger(Method::GET, SETUPS, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Only whoever published it takes it out.
    let path = at(&seen[0], "remove");
    assert_eq!(server.refused(&path, &bo, json!({})).await, "not-found");
    server.done(&path, &nia, json!({})).await;
    assert_eq!(theirs(&server, &bo).await, NONE);
}

#[tokio::test]
async fn it_has_to_be_something_new_that_can_be_played() {
    let mut club = club().await;
    let mut names = NamesConfig::default();
    names.block.push("tapioca".to_owned());
    club.server.state = club
        .server
        .state
        .clone()
        .with_names(Names::new(&names).unwrap());
    let (server, nia, bo) = (&club.server, &club.nia, &club.bo);
    let refused = async |who: &SignedIn, setup: Value| server.refused(SETUPS, who, setup).await;
    for bad in [
        without("", &["seer"]),
        without("Nobody", &["nonesuch"]),
        json!({ "name": "Odd", "game": "nonesuch", "modifiers": [], "changes": {} }),
        json!({ "name": "Odd", "game": "werewolf", "modifiers": ["nonesuch"], "changes": {} }),
    ] {
        assert_eq!(refused(nia, bad.clone()).await, "bad-setup", "{bad}");
    }
    let blocked = without("Tapioca", &["seer"]);
    assert_eq!(refused(nia, blocked).await, "name-blocked");
    // As the game comes, and as someone else has it already, whatever it's called.
    assert_eq!(refused(nia, without("Plain", &[])).await, "there-already");
    publish(server, nia, without("No seer", &["seer"])).await;
    let again = without("Seerless", &["seer"]);
    assert_eq!(refused(bo, again).await, "there-already");

    // So many in a day. Taking one out makes room for one.
    let teams = |n: u16| {
        json!({ "name": format!("For {n}"), "game": "werewolf", "modifiers": [],
                                 "changes": { "players": { "min": 6, "max": n } } })
    };
    for n in 7..11 {
        publish(server, nia, teams(n)).await;
    }
    assert_eq!(refused(nia, teams(11)).await, "too-many-today");
    server
        .sql("UPDATE published_setups SET made_at = now() - interval '2 days'")
        .await;
    publish(server, nia, teams(11)).await;
}

#[tokio::test]
async fn an_instance_can_leave_publishing_out() {
    let mut club = club().await;
    publish(&club.server, &club.nia, without("No seer", &["seer"])).await;
    let rules = PackRules {
        published_setups: false,
        ..PackRules::default()
    };
    club.server.state = club.server.state.clone().with_packs(rules);
    let (server, nia) = (&club.server, &club.nia);
    assert_eq!(all(server, nia).await["publishes"], false);
    // Whoever published one can still take it out.
    assert_eq!(theirs(server, nia).await.len(), 1);
    assert_eq!(theirs(server, &club.bo).await, NONE);
    let setup = without("No fool", &["seer"]);
    assert_eq!(server.refused(SETUPS, nia, setup).await, "not-here");
}

#[tokio::test]
async fn the_instances_team_hides_one_thats_reported() {
    let club = club().await;
    let (server, nia, bo) = (&club.server, &club.nia, &club.bo);
    publish(server, nia, without("Rude name", &["seer"])).await;
    let one = theirs(server, bo).await[0].clone();
    let path = at(&one, "report");
    let given = json!({ "category": "abuse", "words": "The name." });
    assert_eq!(server.refused(&path, nia, given.clone()).await, "not-here");
    server.done(&path, bo, given).await;

    // It isn't any space's to deal with.
    assert_eq!(club.queue(&club.mo).await.unwrap(), club::NONE);
    let (queue, _) = club.instance().await;
    let [id] = &queue[..] else {
        panic!("one case: {queue:?}")
    };
    let case = server.claim(&club.op, id).await;
    let (_, view) = server.get(&case, &club.op).await;
    let evidence = &view["reports"][0]["evidence"]["setup"];
    assert_eq!(evidence["name"], "Rude name");
    let action = server.act(&club.op, &case, "hide-setup", json!({})).await;
    assert_eq!(theirs(server, bo).await, NONE);
    // Whoever published it sees that it's hidden, and can't clear it away to publish it again as it was.
    let own = theirs(server, nia).await;
    assert_eq!(own[0]["hidden"], true);
    let remove = at(&own[0], "remove");
    assert_eq!(server.refused(&remove, nia, json!({})).await, "not-found");

    // The setup itself can be published under another name. Then that one stays if this is undone.
    publish(server, bo, without("No seer", &["seer"])).await;
    let lift = format!("/api/moderation/actions/{action}/lift");
    let because = json!({ "reason": "It was only a joke." });
    server.done(&lift, &club.op, because).await;
    let names: Vec<Value> = theirs(server, &club.cai)
        .await
        .iter()
        .map(|one| one["setup"]["name"].clone())
        .collect();
    assert_eq!(names, ["No seer"]);

    // It's in the download of whoever published it, and stays when they go.
    let (_, data) = server.get("/api/account/data", bo).await;
    let kept = data["setups"].as_array().unwrap();
    assert_eq!(kept[0]["published"], true, "{data}");
    server
        .sql("DELETE FROM accounts WHERE id IN (SELECT account FROM published_setups)")
        .await;
    assert_eq!(theirs(server, &club.cai).await[0]["mine"], false);
}

/// How often one has been played, how many like it, and whether they've done either.
fn liking(one: &Value) -> Value {
    json!([one["plays"], one["likes"], one["played"], one["liked"]])
}

#[tokio::test]
async fn those_who_played_one_can_like_it_once() {
    let Club {
        server,
        nia,
        bo,
        cai,
        ..
    } = club().await;
    let seats = json!({ "players": { "min": 5, "max": 9 } });
    let small = json!({ "name": "Small", "game": "werewolf", "modifiers": [], "changes": seats });
    publish(&server, &nia, small).await;
    let mut table = server.playing_with(&json!({ "changes": seats })).await;
    for (who, seat) in [(&nia, 0), (&bo, 1)] {
        let (status, _) = server.keep(who, &table.seats[seat]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let one = theirs(&server, &bo).await[0].clone();
    assert_eq!(liking(&one), json!([0, 0, false, false]));
    let like = |likes: bool| json!({ "key": one["key"], "likes": likes });
    let at = "/api/setups/like";
    assert_eq!(server.refused(at, &bo, like(true)).await, "not-found");

    whole::play(&mut table).await;
    let seen = async |who: &SignedIn| liking(&theirs(&server, who).await[0]);
    assert_eq!(seen(&bo).await, json!([1, 0, true, false]));
    for who in [&bo, &nia, &bo] {
        server.done(at, who, like(true)).await;
    }
    assert_eq!(seen(&bo).await, json!([1, 2, true, true]));
    // Cai wasn't in it, and is told only how many.
    assert_eq!(server.refused(at, &cai, like(true)).await, "not-found");
    assert_eq!(seen(&cai).await, json!([1, 2, false, false]));
    server.done(at, &bo, like(false)).await;
    assert_eq!(seen(&bo).await, json!([1, 1, true, false]));
    // The game as it comes is another setup.
    let plain = all(&server, &bo).await["setups"][0].clone();
    assert_eq!(liking(&plain), json!([0, 0, false, false]));

    let (_, data) = server.get("/api/account/data", &nia).await;
    let played = json!([{ "game": "werewolf", "name": "Small", "liked": true }]);
    assert_eq!(data["setups_played"], played);
    // All of that goes with it.
    server
        .done(&self::at(&one, "remove"), &nia, json!({}))
        .await;
    let (_, data) = server.get("/api/account/data", &nia).await;
    assert_eq!(data["setups_played"], json!([]));
}

#[tokio::test]
async fn a_game_as_it_comes_can_be_liked_and_other_setups_arent_noted() {
    let Club { server, bo, .. } = club().await;
    let changed = json!({ "changes": { "players": { "min": 5, "max": 9 } } });
    for opened in [json!({}), changed] {
        let mut table = server.playing_with(&opened).await;
        server.keep(&bo, &table.seats[1]).await;
        whole::play(&mut table).await;
    }
    let plain = all(&server, &bo).await["setups"][0].clone();
    assert_eq!(liking(&plain), json!([1, 0, true, false]));
    let (_, data) = server.get("/api/account/data", &bo).await;
    let played = json!([{ "game": "werewolf", "name": null, "liked": false }]);
    assert_eq!(data["setups_played"], played);
}
