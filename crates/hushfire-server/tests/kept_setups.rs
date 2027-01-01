//! Setups people keep with their account and share in a space (ADR 0103): who sees them, who can change them,
//! and what's refused.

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

use axum::http::StatusCode;
use hushfire_server::names::{Names, NamesConfig};
use serde_json::{Value, json};

use club::{Club, club};
use team::SignedIn;

const MINE: &str = "/api/account/setups";

/// A setup of Folk Werewolf with no seer.
fn setup(name: &str) -> Value {
    json!({
        "name": name, "game": "werewolf", "modifiers": ["teams-only"],
        "changes": { "without": ["seer"] },
    })
}

async fn post(club: &Club, who: &SignedIn, path: &str, body: Value) -> (StatusCode, Value) {
    let (status, answer) = club.server.post(path, who, body).await;
    (status, answer["reason"].clone())
}

async fn list(club: &Club, who: &SignedIn, path: &str) -> Value {
    let (status, found) = club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    found
}

fn done() -> (StatusCode, Value) {
    (StatusCode::NO_CONTENT, Value::Null)
}

fn refused(status: StatusCode, why: &str) -> (StatusCode, Value) {
    (status, json!(why))
}

#[tokio::test]
async fn an_account_keeps_its_own_setups_and_nobody_else_sees_them() {
    let club = club().await;
    let kept = post(&club, &club.nia, MINE, setup("  No   seer ")).await;
    assert_eq!(kept, done());
    assert_eq!(
        list(&club, &club.nia, MINE).await,
        json!([setup("No seer")])
    );
    assert_eq!(list(&club, &club.ana, MINE).await, json!([]));

    // Keeping another with that name replaces it. What it changes isn't checked: its pack may be back.
    let mut other = setup("No seer");
    other["changes"] = json!({ "without": ["long-gone"] });
    assert_eq!(post(&club, &club.nia, MINE, other.clone()).await, done());
    assert_eq!(list(&club, &club.nia, MINE).await, json!([other]));

    let path = format!("{MINE}/remove");
    let gone = json!({ "name": "No seer" });
    assert_eq!(post(&club, &club.ana, &path, gone.clone()).await, done());
    assert_eq!(list(&club, &club.nia, MINE).await, json!([other]));
    assert_eq!(post(&club, &club.nia, &path, gone).await, done());
    assert_eq!(list(&club, &club.nia, MINE).await, json!([]));
}

#[tokio::test]
async fn an_account_keeps_only_so_many_setups_of_a_reasonable_size() {
    let club = club().await;
    let bad = refused(StatusCode::BAD_REQUEST, "bad-setup");
    for name in ["", " ", "...", "\u{202e}odd", &"n".repeat(41)] {
        assert_eq!(
            post(&club, &club.nia, MINE, setup(name)).await,
            bad,
            "{name}"
        );
    }
    let mut large = setup("Large");
    let roles: Vec<String> = (0..2000).map(|n| format!("role-{n}")).collect();
    large["changes"] = json!({ "without": roles });
    assert_eq!(post(&club, &club.nia, MINE, large).await, bad);

    for n in 0..50 {
        let kept = post(&club, &club.nia, MINE, setup(&format!("Setup {n}"))).await;
        assert_eq!(kept, done());
    }
    let full = refused(StatusCode::CONFLICT, "too-many-setups");
    assert_eq!(post(&club, &club.nia, MINE, setup("Another")).await, full);
    // One it has can still be changed.
    assert_eq!(post(&club, &club.nia, MINE, setup("Setup 7")).await, done());
}

#[tokio::test]
async fn a_setup_is_shared_with_whoever_runs_games_there_or_in_a_group() {
    let club = club().await;
    let path = format!("/api/spaces/{}/setups", club.space);
    assert_eq!(
        post(&club, &club.nia, &path, setup("No seer")).await,
        done()
    );
    let told = |removes| json!([{ "setup": setup("No seer"), "by": "Nia", "removes": removes }]);
    assert_eq!(list(&club, &club.nia, &path).await, told(true));
    assert_eq!(list(&club, &club.ana, &path).await, told(true));

    // Members who don't run games aren't shown them, and nobody outside is told there's such a space.
    let not_allowed = refused(StatusCode::FORBIDDEN, "not-allowed");
    assert_eq!(
        post(&club, &club.bo, &path, setup("Mine")).await,
        not_allowed
    );
    assert_eq!(
        club.server.get(&path, &club.bo).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        club.server.get(&path, &club.op).await.0,
        StatusCode::NOT_FOUND
    );

    // Nia runs games in the space, and so in its groups, where nothing is taken out.
    let group = club.group().await;
    let in_group = format!("/api/groups/{group}/setups");
    assert_eq!(list(&club, &club.nia, &in_group).await, told(false));
    assert_eq!(
        club.server.get(&in_group, &club.bo).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_shared_setup_has_to_be_playable_there_with_a_name_that_is_allowed() {
    let mut club = club().await;
    let path = format!("/api/spaces/{}/setups", club.space);
    let bad = refused(StatusCode::BAD_REQUEST, "bad-setup");
    for (field, value) in [
        ("game", json!("nonesuch")),
        ("modifiers", json!(["nonesuch"])),
        ("changes", json!({ "without": ["werewolf"] })),
    ] {
        let mut given = setup("Odd");
        given[field] = value;
        assert_eq!(post(&club, &club.nia, &path, given).await, bad, "{field}");
    }
    let names = Names::new(&NamesConfig {
        block: vec!["tapioca".to_owned()],
        ..NamesConfig::default()
    });
    club.server.state = club.server.state.clone().with_names(names.unwrap());
    let blocked = refused(StatusCode::BAD_REQUEST, "name-blocked");
    assert_eq!(
        post(&club, &club.nia, &path, setup("Tapioca night")).await,
        blocked
    );
    assert_eq!(list(&club, &club.nia, &path).await, json!([]));
}

#[tokio::test]
async fn a_shared_setup_is_its_sharers_to_change_and_a_moderators_to_take_out() {
    let club = club().await;
    let path = format!("/api/spaces/{}/setups", club.space);
    let out = format!("{path}/remove");
    let named = json!({ "name": "No seer" });
    assert_eq!(
        post(&club, &club.nia, &path, setup("No seer")).await,
        done()
    );
    let mut again = setup("No seer");
    again["modifiers"] = json!([]);
    let taken = refused(StatusCode::CONFLICT, "setup-name-taken");
    assert_eq!(post(&club, &club.ana, &path, again.clone()).await, taken);
    assert_eq!(post(&club, &club.nia, &path, again.clone()).await, done());
    assert_eq!(list(&club, &club.ana, &path).await[0]["setup"], again);

    let not_allowed = refused(StatusCode::FORBIDDEN, "not-allowed");
    assert_eq!(
        post(&club, &club.bo, &out, named.clone()).await,
        not_allowed
    );
    assert_eq!(post(&club, &club.mo, &out, named.clone()).await, done());
    assert_eq!(list(&club, &club.nia, &path).await, json!([]));
    // Taking out something that's gone is fine, and only what a moderator did is logged.
    assert_eq!(post(&club, &club.mo, &out, named.clone()).await, done());
    assert_eq!(
        post(&club, &club.nia, &path, setup("No seer")).await,
        done()
    );
    assert_eq!(post(&club, &club.nia, &out, named).await, done());
    let logged = club.server.log().await;
    let removed = logged.iter().filter(|action| *action == "setup-removed");
    assert_eq!(removed.count(), 1);
}
