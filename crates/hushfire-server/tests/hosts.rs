//! A page for whoever runs a listed game (ADR 0137): it's shown to those who are shown the game, says nothing of what
//! they do in another space, and a moderator can hide what they wrote.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/listed.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod listed;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use listed::{Listing, game};
use team::SignedIn;

fn words() -> Value {
    json!({ "about": "I run gentle games for new players.", "links": ["https://example.org/nia"] })
}

impl Listing {
    fn own(&self) -> String {
        format!("/api/spaces/{}/host", self.club.space)
    }

    async fn writes(&self, words: Value) {
        self.club
            .server
            .change(&self.club.nia, &self.club.space, "host", words)
            .await;
    }

    /// The page of whoever runs a listed game, as someone sees it.
    async fn host(&self, who: &SignedIn, listing: &str) -> Value {
        let (status, page) = self.club.server.get(&format!("{listing}/host"), who).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        page
    }
}

#[tokio::test]
async fn a_host_is_shown_with_what_they_wrote_and_their_games_in_that_space_only() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let bare = listing.host(&listing.sol, &path).await;
    assert_eq!((&bare["about"], &bare["links"]), (&json!(""), &json!([])));

    listing.writes(words()).await;
    let page = listing.host(&listing.sol, &path).await;
    let (_, shown) = club.server.get(&path, &listing.sol).await;
    let told = json!({
        "name": "Nia", "space": "Night Owls", "mine": false, "trusted": false, "kudos": [],
        "about": "I run gentle games for new players.",
        // People under 18 can be in this space, and nobody has said this site is fine for them.
        "links": [{ "url": "https://example.org/nia", "opens": false }],
        "games": [shown],
    });
    assert_eq!(page, told);
    assert_eq!(listing.host(&club.nia, &path).await["mine"], true);

    let (_, data) = club.server.get("/api/account/data", &club.nia).await;
    let wrote = json!([{
        "space": "Night Owls", "about": words()["about"], "links": words()["links"],
    }]);
    assert_eq!(data["hosts"], wrote);

    // In another space they've said nothing, and their games in this one aren't mentioned.
    let space = listing.adults().await;
    let at = format!("/api/spaces/{space}/listings");
    let (status, made) = club.server.post(&at, &club.ana, game()).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let there = format!("/api/listings/{}", made["id"].as_str().unwrap());
    let host = json!({ "about": "Late nights.", "links": ["https://example.org/ana"] });
    club.server.change(&club.ana, &space, "host", host).await;
    let page = listing.host(&listing.sol, &there).await;
    assert_eq!(page["about"], "Late nights.");
    assert_eq!(page["games"].as_array().unwrap().len(), 1);
    // Only adults are there.
    assert_eq!(page["links"][0]["opens"], true);
    let (_, here) = club.server.get(&listing.own(), &club.ana).await;
    assert_eq!(here["words"], json!({ "about": "", "links": [] }));
}

#[tokio::test]
async fn whoever_cant_see_the_game_cant_see_its_host() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    listing.writes(words()).await;
    let page = format!("{path}/host");
    let nothing = "/api/listings/0198c0de-0000-7000-8000-000000000000/host";
    let missing = club.server.get(nothing, &listing.sol).await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);

    let (status, _) = club.server.stranger(Method::GET, &page, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
                 SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
                 JOIN account_methods AS t ON t.tenant = o.tenant
                 WHERE (o.subject, t.subject) = ('nia@example.org', 'sol@example.org')";
    club.server.sql(block).await;
    assert_eq!(club.server.get(&page, &listing.sol).await, missing);
    listing.switch(false).await;
    assert_eq!(club.server.get(&page, &club.bo).await, missing);

    // What they wrote is theirs to read and change, and only for someone who runs games there.
    for who in [&club.bo, &listing.sol] {
        let (status, _) = club.server.get(&listing.own(), who).await;
        assert!(status.is_client_error(), "{status}");
        let (status, _) = club.server.post(&listing.own(), who, words()).await;
        assert!(status.is_client_error(), "{status}");
    }
}

#[tokio::test]
async fn what_a_host_writes_is_checked() {
    let listing = Listing::new().await;
    let nia = &listing.club.nia;
    let own = listing.own();
    let said = |about: &str, links: Value| json!({ "about": about, "links": links });
    let four = json!([
        "https://a.example",
        "https://b.example",
        "https://c.example",
        "https://d.example"
    ]);
    let long = format!("https://example.org/{}", "x".repeat(200));
    for bad in [
        said(&"x".repeat(501), json!([])),
        said("", four),
        said("", json!([long])),
        said("", json!(["http://example.org"])),
        said("", json!(["javascript:alert(1)"])),
        said("", json!(["https://nia@example.org"])),
        said("", json!(["see https://example.org"])),
    ] {
        assert_eq!(
            listing.no(nia, &own, bad.clone()).await,
            "bad-host-words",
            "{bad}"
        );
    }
    let blocked = said("Tapioca for all", json!([]));
    assert_eq!(listing.no(nia, &own, blocked).await, "name-blocked");
    // Empty lines and doubles in the form are nothing.
    let twice = json!(["https://a.example", " ", "https://a.example"]);
    listing.writes(said("  Hello  ", twice)).await;
    let (_, now) = listing.club.server.get(&own, nia).await;
    let kept = said("Hello", json!(["https://a.example"]));
    assert_eq!(now, json!({ "words": kept, "hidden": false }));
}

#[tokio::test]
async fn a_moderator_hides_what_a_host_wrote_until_they_change_it_or_its_undone() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    listing.writes(words()).await;
    let report = json!({ "category": "spam", "words": "It's an advert." });
    let to = format!("{path}/report");
    let made = club.server.done(&to, &listing.sol, report).await;
    let id = made["report"].as_str().unwrap();
    let case = club.server.claim(&club.mo, id).await;
    let (_, view) = club.server.get(&case, &club.mo).await;
    assert!(
        view["measures"]
            .as_array()
            .unwrap()
            .contains(&json!("hide-host"))
    );
    let evidence = view["reports"][0]["evidence"]["host"].clone();
    assert_eq!(evidence["about"], words()["about"]);
    assert_eq!(evidence["links"], words()["links"]);

    let action = club
        .server
        .act(&club.mo, &case, "hide-host", json!({}))
        .await;
    let about = async || listing.host(&listing.sol, &path).await["about"].clone();
    assert_eq!(about().await, "");
    let (_, view) = club.server.get(&case, &club.mo).await;
    assert!(
        !view["measures"]
            .as_array()
            .unwrap()
            .contains(&json!("hide-host"))
    );
    // Its host still sees the words, and that they're hidden. Saving the same ones doesn't show them.
    listing.writes(words()).await;
    let (_, own) = club.server.get(&listing.own(), &club.nia).await;
    assert_eq!(own, json!({ "words": words(), "hidden": true }));
    assert_eq!(about().await, "");

    let lift = format!("/api/moderation/actions/{action}/lift");
    let because = json!({ "reason": "It wasn't an advert." });
    club.server.done(&lift, &club.op, because).await;
    assert_eq!(about().await, words()["about"]);

    club.server
        .act(&club.mo, &case, "hide-host", json!({}))
        .await;
    listing
        .writes(json!({ "about": "I run games.", "links": [] }))
        .await;
    assert_eq!(about().await, "I run games.");
}
