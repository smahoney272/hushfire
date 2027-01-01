//! Games listed for everyone (ADR 0113): who can list one, exactly what a stranger is told, and everyone a listing
//! is kept from, who can't tell there is one.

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
#[path = "common/zips.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod zips;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt as _;
use hushfire_server::account;
use hushfire_server::packs::{Licences, PackRules};
use serde_json::{Value, json};
use tower::ServiceExt as _;

use club::club;
use listed::{FIND, Listing, game, game_saying, in_hours, says, search, titles};
use spaces::teen;
use team::SignedIn;

#[tokio::test]
async fn a_stranger_is_told_what_a_listing_says_and_nothing_more() {
    let listing = Listing::new().await;
    let game = game();
    let path = listing.made(game.clone()).await;
    let id = path.rsplit('/').next().unwrap();
    let mut told = json!({
        "id": id, "starts_at": game["starts_at"], "says": says(), "page_opens": false, "by": "Nia", "space": "Night Owls",
        "group": null, "audience": "mixed", "mine": false, "free": 12, "seat": null,
        "called": null, "waiting": 0, "standby": 0, "stands_by": false, "still_coming": null, "answer_by": null, "late_hours": 24, "weeks": null, "regular": false, "kudos": [], "follows": [], "trusted": false, "late_to_leave": false, "way": "instant", "turn": null, "until": null, "room": null, "address": null, "features": false, "featured": false, "live": false, "stream_opens": false,
    });
    assert_eq!(listing.directory(&listing.sol).await, [told.clone()]);
    let server = &listing.club.server;
    let page = server.get(&path, &listing.sol).await;
    assert_eq!(page, (StatusCode::OK, told.clone()));
    // Someone of 16 can play in a mixed space, so they see its games.
    let tia = server.sign_up_born("tia", teen()).await;
    assert!(listing.sees(&tia, &path).await);
    told["mine"] = json!(true);
    assert_eq!(listing.directory(&listing.club.nia).await, [told]);

    // Nobody sees anything without an account, since we don't know how old they are.
    for (method, path, body) in [
        (Method::POST, FIND, search(&json!({}))),
        (Method::GET, path.as_str(), Value::Null),
    ] {
        let (status, _) = server.stranger(method, path, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn a_listing_is_kept_from_people_it_isnt_for() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    assert!(listing.sees(&listing.sol, &path).await);

    // Whichever of them blocked the other.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
                 SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
                 JOIN account_methods AS t ON t.tenant = o.tenant
                 WHERE (o.subject, t.subject) IN (('nia@example.org', 'sol@example.org'),
                                                ('bo@example.org', 'nia@example.org'))";
    club.server.sql(block).await;
    assert!(!listing.sees(&listing.sol, &path).await);
    assert!(!listing.sees(&club.bo, &path).await);

    // Someone banned from the space.
    assert!(listing.sees(&club.cai, &path).await);
    let member = spaces::id_of(&club.server.space(&club.ana, &club.space).await, "Cai");
    let ban = json!({ "member": member, "rule": "abuse", "reason": "Rule 2." });
    let bans = format!("/api/spaces/{}/bans", club.space);
    club.server.done(&bans, &club.mo, ban).await;
    assert!(!listing.sees(&club.cai, &path).await);
}

#[tokio::test]
async fn an_adults_only_spaces_games_are_kept_from_minors() {
    let listing = Listing::new().await;
    let server = &listing.club.server;
    let body = json!({ "name": "Late Table", "audience": "adults-only", "called": "Ana" });
    let made = server.done("/api/spaces", &listing.club.ana, body).await;
    let space = made["space"].as_str().unwrap();
    server
        .change(
            &listing.club.ana,
            space,
            "lists-games",
            json!({ "on": true }),
        )
        .await;
    let at = format!("/api/spaces/{space}/listings");
    let made = server.done(&at, &listing.club.ana, game()).await;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    assert!(listing.sees(&listing.sol, &path).await);
    let tia = server.sign_up_born("tia", teen()).await;
    assert!(!listing.sees(&tia, &path).await);
}

#[tokio::test]
async fn a_listing_goes_once_whoever_made_it_couldnt() {
    let listing = Listing::new().await;
    let path = listing.made(game()).await;
    listing.club.role("Nia", "narrator", false).await;
    assert!(!listing.sees(&listing.sol, &path).await);
    listing.club.role("Nia", "narrator", true).await;
    assert!(listing.sees(&listing.sol, &path).await);
}

#[tokio::test]
async fn a_space_lists_nothing_until_its_owner_says_so() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let switch = format!("/api/spaces/{}/lists-games", club.space);
    for who in [&club.nia, &club.mo, &club.bo] {
        let no = listing.no(who, &switch, json!({ "on": false })).await;
        assert_eq!(no, "not-allowed");
    }
    let no = listing
        .no(&listing.sol, &switch, json!({ "on": false }))
        .await;
    assert_eq!(no, "not-found");

    // Turning it off takes down what's there, for good.
    listing.switch(false).await;
    assert!(!listing.sees(&listing.sol, &path).await);
    let no = listing.no(&club.nia, &listing.at(), game()).await;
    assert_eq!(no, "lists-no-games");
    listing.switch(true).await;
    assert_eq!(listing.directory(&listing.sol).await, Vec::<Value>::new());
    let changes = club.server.log().await;
    let changes = changes
        .iter()
        .filter(|e| e.contains("listing-games-changed"));
    assert_eq!(changes.count(), 3);
}

#[tokio::test]
async fn only_someone_who_runs_games_there_can_list_one() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let no = listing.no(&club.bo, &listing.at(), game()).await;
    assert_eq!(no, "not-allowed");
    let no = listing.no(&listing.sol, &listing.at(), game()).await;
    assert_eq!(no, "not-found");

    // A new account has to wait, and someone under 18 can't be found by strangers this way.
    let server = &club.server;
    for (name, born, why) in [
        ("Wren", team::born(), "new-account"),
        ("Tia", teen(), "under-18"),
    ] {
        let who = server.sign_up_born(&name.to_lowercase(), born).await;
        server.join(&who, &club.link, name).await;
        club.role(name, "narrator", true).await;
        assert_eq!(listing.no(&who, &listing.at(), game()).await, why);
    }

    // They can have so many waiting.
    for _ in 0..10 {
        listing.made(game()).await;
    }
    let no = listing.no(&club.nia, &listing.at(), game()).await;
    assert_eq!(no, "too-many-listings");
}

#[tokio::test]
async fn a_group_only_its_members_know_of_isnt_named() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let group = club.group().await;
    let at = format!("/api/groups/{group}/listings");
    club.server.done(&at, &club.nia, game()).await;
    assert_eq!(
        listing.directory(&listing.sol).await[0]["group"],
        "Quiet table"
    );
    let joining = format!("/api/groups/{group}/joining");
    club.server
        .done(&joining, &club.ana, json!({ "joining": "by-link" }))
        .await;
    let found = listing.directory(&listing.sol).await;
    assert_eq!(
        (&found[0]["group"], &found[0]["space"]),
        (&Value::Null, &json!("Night Owls"))
    );
}

#[tokio::test]
async fn a_listing_has_to_make_sense() {
    let listing = Listing::new().await;
    for (field, value, why) in [
        ("title", json!("..."), "bad-name"),
        ("title", json!("Tapioca night"), "name-blocked"),
        ("about", json!("Bring tapioca."), "name-blocked"),
        ("about", json!("x".repeat(501)), "bad-listing"),
        ("game", json!("tapioca"), "bad-listing"),
        ("minutes", json!(4), "bad-listing"),
        ("seats", json!(1), "bad-listing"),
        ("language", json!("English, mostly"), "bad-listing"),
        ("questions", json!(["a", "b", "c", "d"]), "bad-listing"),
        ("questions", json!(["x".repeat(101)]), "bad-listing"),
        ("questions", json!(["Tapioca?"]), "name-blocked"),
    ] {
        let mut game = game();
        game["says"][field] = value;
        let no = listing.no(&listing.club.nia, &listing.at(), game).await;
        assert_eq!(no, why, "{field}");
    }
    for at in [in_hours(0) - 60, in_hours(24 * 91)] {
        let game = json!({ "starts_at": at, "says": says() });
        let no = listing.no(&listing.club.nia, &listing.at(), game).await;
        assert_eq!(no, "bad-listing");
    }
}

#[tokio::test]
async fn whoever_made_one_changes_it_and_a_moderator_can_take_it_down() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let mut changed = game();
    changed["says"]["title"] = json!("Night of Embers");
    // Not even the space's owner writes under Nia's name.
    for who in [&club.ana, &listing.sol] {
        assert_eq!(listing.no(who, &path, changed.clone()).await, "not-found");
    }
    club.server.done(&path, &club.nia, changed).await;
    let title = &listing.directory(&listing.sol).await[0]["says"]["title"];
    assert_eq!(title, "Night of Embers");

    let remove = format!("{path}/remove");
    for who in [&club.bo, &listing.sol] {
        assert_eq!(listing.no(who, &remove, Value::Null).await, "not-found");
    }
    club.server.done(&remove, &club.mo, Value::Null).await;
    assert!(!listing.sees(&club.nia, &path).await);
    let path = listing.made(game()).await;
    club.server
        .done(&format!("{path}/remove"), &club.nia, Value::Null)
        .await;
    assert!(!listing.sees(&club.nia, &path).await);
    // Only a moderator's is written down.
    let log = club.server.log().await;
    let removed = log.iter().filter(|e| e.contains("listing-removed"));
    assert_eq!(removed.count(), 1);
}

fn complaint(category: &str) -> Value {
    json!({ "category": category, "words": "It's an advert." })
}

#[tokio::test]
async fn a_reported_listing_goes_to_its_places_moderators_as_the_reporter_saw_it() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let report = format!("{path}/report");
    let (_, seen) = club.server.get(&path, &listing.sol).await;
    let made = club
        .server
        .done(&report, &listing.sol, complaint("spam"))
        .await;
    let id = made["report"].as_str().unwrap();
    // What it says afterwards doesn't change what was reported.
    let mut changed = game();
    changed["says"]["title"] = json!("Night of Embers");
    club.server.done(&path, &club.nia, changed).await;
    // Another report of it joins the first.
    club.server
        .done(&report, &club.bo, complaint("abuse"))
        .await;

    assert_eq!(club.queue(&club.mo).await, Some(vec![id.to_owned()]));
    let (status, view) = club.case(&club.mo, id).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let reports = view["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0]["words"], "It's an advert.");
    assert_eq!(reports[0]["evidence"]["listing"], seen);
    assert_eq!(
        reports[1]["evidence"]["listing"]["says"]["title"],
        "Night of Embers"
    );
    // Neither whoever made it nor whoever reported it can read the case.
    for who in [&club.nia, &club.bo, &listing.sol] {
        assert_eq!(club.case(who, id).await.0, StatusCode::NOT_FOUND);
    }
    // An urgent one is the instance's.
    let urgent = club.server.done(&report, &club.cai, complaint("threats"));
    urgent.await;
    assert_eq!(club.queue(&club.mo).await, Some(Vec::new()));
}

#[tokio::test]
async fn only_someone_who_can_see_a_listing_reports_it_and_not_their_own() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let report = format!("{path}/report");
    let mut long = complaint("spam");
    long["words"] = json!("x".repeat(5000));
    assert_eq!(listing.no(&listing.sol, &report, long).await, "too-long");
    let own = listing.no(&club.nia, &report, complaint("spam")).await;
    assert_eq!(own, "not-here");
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
                 SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
                 JOIN account_methods AS t ON t.tenant = o.tenant
                 WHERE (o.subject, t.subject) = ('nia@example.org', 'sol@example.org')";
    club.server.sql(block).await;
    let nothing = "/api/listings/0198c0de-0000-7000-8000-000000000000/report";
    for path in [report.as_str(), nothing] {
        let no = listing.no(&listing.sol, path, complaint("spam")).await;
        assert_eq!(no, "not-here", "{path}");
    }
    let (status, _) = club
        .server
        .stranger(Method::POST, &report, complaint("spam"))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_hidden_listing_is_gone_for_everyone_until_thats_undone() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    let report = format!("{path}/report");
    let made = club.server.done(&report, &listing.sol, complaint("spam"));
    let made = made.await;
    let case = club
        .server
        .claim(&club.mo, made["report"].as_str().unwrap());
    let case = case.await;
    let offered = async || {
        let (_, view) = club.server.get(&case, &club.mo).await;
        let measures = view["measures"].as_array().unwrap();
        measures.contains(&json!("hide-listing"))
    };
    assert!(offered().await);
    let act = club.server.act(&club.mo, &case, "hide-listing", json!({}));
    let action = act.await;
    assert!(!offered().await);
    let again = json!({ "kind": "hide-listing", "reason": "Again." });
    let no = listing
        .no(&club.mo, &format!("{case}/actions"), again)
        .await;
    assert_eq!(no, "not-offered");
    for who in [&listing.sol, &club.bo, &club.nia] {
        assert!(!listing.sees(who, &path).await);
    }
    // Not even whoever made it can touch it, but they're told why it went.
    assert_eq!(listing.no(&club.nia, &path, game()).await, "not-found");
    let remove = format!("{path}/remove");
    let no = listing.no(&club.nia, &remove, Value::Null).await;
    assert_eq!(no, "not-found");
    let (_, told) = club.server.get("/api/account/actions", &club.nia).await;
    let told = told.to_string();
    assert!(told.contains("Because: hide-listing."), "{told}");

    let lift = format!("/api/moderation/actions/{action}/lift");
    club.server
        .done(&lift, &club.op, json!({ "reason": "It wasn't an advert." }))
        .await;
    assert!(listing.sees(&listing.sol, &path).await);

    // Nothing is left to hide once the game has started.
    assert!(offered().await);
    club.server
        .sql("UPDATE listings SET starts_at = now()")
        .await;
    assert!(!offered().await);
}

#[tokio::test]
async fn the_directory_comes_in_pages_that_say_nothing_of_what_was_left_out() {
    let listing = Listing::new().await;
    let club = &listing.club;
    listing.made(game()).await;
    // Every other one is Mo's, who doesn't run games.
    let many = "INSERT INTO listings (tenant, scope, made_by, starts_at, says)
                SELECT l.tenant, l.scope, CASE WHEN n % 2 = 0 THEN l.made_by ELSE mo.account END,
                       l.starts_at + make_interval(mins => n), l.says
                FROM listings AS l, generate_series(1, 240) AS n, account_methods AS mo
                WHERE mo.subject = 'mo@example.org'";
    club.server.sql(many).await;
    for order in ["soonest", "fit"] {
        let (mut body, mut sizes, mut seen) = (search(&json!({})), vec![], vec![]);
        body["order"] = json!(order);
        loop {
            let page = listing.search(&listing.sol, body.clone()).await;
            let listings = page["listings"].as_array().unwrap();
            sizes.push(listings.len());
            let listings: Vec<&Value> = listings.iter().map(|l| &l["listing"]).collect();
            seen.extend(listings.iter().map(|l| l["starts_at"].as_u64().unwrap()));
            assert!(listings.iter().all(|l| l["by"] == "Nia"));
            let Some(next) = page["next"].as_str() else {
                break;
            };
            // It's the last one they were shown.
            let last = listings.last().unwrap()["id"].as_str().unwrap();
            assert!(next.ends_with(last), "{next}");
            body["after"] = json!(next);
        }
        assert_eq!(sizes, [50, 50, 21], "{order}");
        assert!(order == "fit" || seen.is_sorted_by(|a, b| a < b));
        // Each is there once, whichever order they're in.
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 121, "{order}");
    }
}

#[tokio::test]
async fn a_game_that_started_isnt_listed_and_is_deleted_a_day_later() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    club.server
        .sql("UPDATE listings SET starts_at = now() - interval '23 hours'")
        .await;
    assert!(!listing.sees(&listing.sol, &path).await);
    let left = async || {
        let state = &club.server.state;
        account::store::sweep(&state.db, &state.tenant.id)
            .await
            .unwrap();
        let count = "SELECT count(*) FROM listings";
        let left: i64 = sqlx::query_scalar(count)
            .fetch_one(&club.server.owner)
            .await
            .unwrap();
        left
    };
    assert_eq!(left().await, 1);
    club.server
        .sql("UPDATE listings SET starts_at = now() - interval '25 hours'")
        .await;
    assert_eq!(left().await, 0);
}

#[tokio::test]
async fn an_invite_only_instance_has_no_directory() {
    let club = club().await;
    let (status, _) = club.server.post(FIND, &club.nia, search(&json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let at = format!("/api/spaces/{}/listings", club.space);
    let (status, _) = club.server.post(&at, &club.nia, game()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn only_games_that_are_everything_wanted_are_found() {
    let listing = Listing::new().await;
    listing.made(game_saying(2, "Ash", json!({}))).await;
    let low = json!({
        "about": "Slow and quiet, for old hands.", "game": "low-tide", "minutes": 180, "narrated": false,
        "talking": "text", "experience": "played", "taking": "request", "language": "pt-BR",
        "comforts": ["captions", "screen-reader"],
    });
    listing.made(game_saying(30, "Embers", low)).await;
    let (ash, embers) = (vec!["Ash"], vec!["Embers"]);
    for (wanted, found) in [
        (json!({}), vec!["Ash", "Embers"]),
        (json!({ "game": "low-tide" }), embers.clone()),
        (json!({ "from": in_hours(24) }), embers.clone()),
        (json!({ "until": in_hours(24) }), ash.clone()),
        (json!({ "minutes": 90 }), ash.clone()),
        (json!({ "narrated": false }), embers.clone()),
        // People can talk as they like in Ash, so it's also for someone who types.
        (json!({ "talking": "text" }), vec!["Ash", "Embers"]),
        (json!({ "talking": "voice" }), ash.clone()),
        (json!({ "experience": "played" }), embers.clone()),
        (json!({ "taking": "instant" }), ash.clone()),
        (json!({ "language": "pt" }), embers.clone()),
        (json!({ "language": "pt-PT" }), embers.clone()),
        (json!({ "comforts": ["captions"] }), vec!["Ash", "Embers"]),
        (
            json!({ "comforts": ["captions", "screen-reader"] }),
            embers.clone(),
        ),
        (json!({ "audience": "mixed" }), vec!["Ash", "Embers"]),
        (json!({ "audience": "adults-only" }), vec![]),
        (json!({ "game": "low-tide", "narrated": true }), vec![]),
        // What can't be one of its words or games is no error.
        (json!({ "game": "\u{0}" }), vec![]),
        (json!({ "words": "' & !:* \u{0}" }), vec!["Ash", "Embers"]),
    ] {
        assert_eq!(listing.found(&wanted).await, found, "{wanted}");
    }
}

#[tokio::test]
async fn words_are_looked_for_in_what_a_listing_shows_and_nowhere_else() {
    let listing = Listing::new().await;
    let club = &listing.club;
    listing.made(game_saying(2, "Ash", json!({}))).await;
    for words in [
        "ash",
        "ASH",
        "new players",
        "welc",
        "ash werewolf",
        "owls",
        "players, new!",
    ] {
        assert_eq!(
            listing.found(&json!({ "words": words })).await,
            ["Ash"],
            "{words}"
        );
    }
    // Who runs it is shown, but the directory finds games and not people.
    for words in ["embers", "ash embers", "nia"] {
        let found = listing.found(&json!({ "words": words })).await;
        assert!(found.is_empty(), "{words}");
    }
    // One in a group says so only once anyone in the space may join that.
    let groups = format!("/api/spaces/{}/groups", club.space);
    let body = json!({ "name": "Hidden Nook", "joining": "by-link" });
    let made = club.server.done(&groups, &club.ana, body).await;
    let group = made["group"].as_str().unwrap();
    let at = format!("/api/groups/{group}/listings");
    let (status, told) = club
        .server
        .post(&at, &club.ana, game_saying(3, "Hush", json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{told}");
    let nook = json!({ "words": "nook" });
    assert_eq!(listing.found(&nook).await, Vec::<String>::new());
    club.server
        .sql("UPDATE scopes SET joining = 'open' WHERE name = 'Hidden Nook'")
        .await;
    assert_eq!(listing.found(&nook).await, ["Hush"]);
}

#[tokio::test]
async fn the_ones_that_fit_best_come_first_and_say_why() {
    let listing = Listing::new().await;
    let german = json!({ "language": "de" });
    listing.made(game_saying(2, "Soon in German", german)).await;
    listing.made(game_saying(3, "Soon", json!({}))).await;
    listing
        .made(game_saying(24 * 3, "This week", json!({})))
        .await;
    listing.made(game_saying(24 * 20, "Later", json!({}))).await;
    let mut body = search(&json!({}));
    body["order"] = json!("fit");
    body["language"] = json!("en-GB");
    // What time it is when this runs decides whether they start at a good one, so it's left out.
    let whys = |found: &Value| -> Vec<Vec<Value>> {
        let whys = found["listings"].as_array().unwrap().iter();
        whys.map(|l| {
            let why = l["why"].as_array().unwrap().iter();
            why.filter(|why| *why != "hour").cloned().collect()
        })
        .collect()
    };
    let found = listing.search(&listing.sol, body.clone()).await;
    let places = |title: &str| titles(&found).iter().position(|t| t == title);
    assert!(places("Soon") < places("Later"), "{found}");
    assert!(
        places("Later") < places("Soon in German") || places("Later") == Some(3),
        "{found}"
    );
    for (title, why) in titles(&found).iter().zip(whys(&found)) {
        let expected = match title.as_str() {
            "Soon in German" => json!(["seats", "day"]),
            "Soon" => json!(["seats", "language", "day"]),
            "This week" => json!(["seats", "language", "week"]),
            _ => json!(["seats", "language"]),
        };
        assert_eq!(json!(why), expected, "{title}");
    }
    // The soonest first is only that, and says nothing.
    let soonest = listing.search(&listing.sol, search(&json!({}))).await;
    assert_eq!(
        titles(&soonest),
        ["Soon in German", "Soon", "This week", "Later"]
    );
    assert!(
        soonest["listings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["why"] == json!([]))
    );
}

#[tokio::test]
async fn a_good_time_of_day_is_by_the_clock_of_whoevers_looking() {
    let listing = Listing::new().await;
    listing.made(game_saying(48, "Ash", json!({}))).await;
    // Three in the afternoon in UTC, which is one in the morning ten hours east.
    let at = "UPDATE listings SET starts_at = date_trunc('day', now() AT TIME ZONE 'UTC')
                  AT TIME ZONE 'UTC' + interval '2 days 15 hours'";
    listing.club.server.sql(at).await;
    for (utc_offset, good) in [(0, true), (600, false), (-420, true), (-480, false)] {
        let mut body = search(&json!({}));
        body["order"] = json!("fit");
        body["utc_offset"] = json!(utc_offset);
        let found = listing.search(&listing.sol, body).await;
        let why = found["listings"][0]["why"].as_array().unwrap();
        assert_eq!(why.contains(&json!("hour")), good, "{utc_offset}");
    }
}

/// Saves a search, and returns where it is.
async fn saves(listing: &Listing, who: &SignedIn, name: &str, wanted: Value) -> String {
    let body = json!({ "name": name, "wanted": wanted, "utc_offset": 0 });
    let made = listing.club.server.done(SEARCHES, who, body).await;
    format!("{SEARCHES}/{}", made["id"].as_str().unwrap())
}

const SEARCHES: &str = "/api/searches";

/// The names of someone's searches, with how many games are new in each.
async fn saved(listing: &Listing, who: &SignedIn) -> Vec<(String, u64)> {
    let (status, all) = listing.club.server.get(SEARCHES, who).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let one = |s: &Value| {
        let name = s["name"].as_str().unwrap().to_owned();
        (name, s["new"].as_u64().unwrap())
    };
    all.as_array().unwrap().iter().map(one).collect()
}

/// What a calendar app is given at a link: how it was answered, and the file with its long lines joined up.
async fn calendar(listing: &Listing, path: &str) -> (StatusCode, String) {
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let router = hushfire_server::router(listing.club.server.state.clone());
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    if status == StatusCode::OK {
        let header = |name: &str| response.headers()[name].to_str().unwrap().to_owned();
        assert_eq!(header("content-type"), "text/calendar; charset=utf-8");
        assert_eq!(header("cache-control"), "no-store");
    }
    let file = response.into_body().collect().await.unwrap().to_bytes();
    let file = String::from_utf8(file.to_vec()).unwrap();
    (status, file.replace("\r\n ", ""))
}

/// Gives a search a calendar link.
async fn linked(listing: &Listing, who: &SignedIn, search: &str) -> String {
    let server = &listing.club.server;
    let path = format!("{search}/link");
    let made = server.done(&path, who, Value::Null).await;
    made["path"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_saved_search_says_whats_new_since_its_owner_looked() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    listing.made(game()).await;
    let tide = saves(&listing, sol, " Low  Tide ", json!({ "game": "low-tide" })).await;
    saves(&listing, sol, "Anything", json!({})).await;
    let none = |name: &str| (name.to_owned(), 0);
    // What was there when they saved it isn't new.
    assert_eq!(
        saved(&listing, sol).await,
        [none("Anything"), none("Low Tide")]
    );

    let low = json!({ "game": "low-tide" });
    listing.made(game_saying(3, "At the pier", low)).await;
    let one = |name: &str| (name.to_owned(), 1);
    assert_eq!(
        saved(&listing, sol).await,
        [one("Anything"), one("Low Tide")]
    );
    server.done(&format!("{tide}/seen"), sol, Value::Null).await;
    assert_eq!(
        saved(&listing, sol).await,
        [one("Anything"), none("Low Tide")]
    );

    // Whoever listed it isn't told of their own.
    saves(&listing, &listing.club.nia, "Mine", json!({})).await;
    listing.made(game()).await;
    assert_eq!(saved(&listing, &listing.club.nia).await, [none("Mine")]);

    // Nor is someone it's kept from told that there's one.
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
             SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
             JOIN account_methods AS t ON t.tenant = o.tenant
             WHERE o.subject = 'nia@example.org' AND t.subject = 'sol@example.org'",
        )
        .await;
    assert_eq!(
        saved(&listing, sol).await,
        [none("Anything"), none("Low Tide")]
    );
}

#[tokio::test]
async fn a_saved_search_is_its_owners_alone() {
    let listing = Listing::new().await;
    let (server, sol, bo) = (&listing.club.server, &listing.sol, &listing.club.bo);
    let search = saves(&listing, sol, "Weekends", json!({ "when": "weekend" })).await;
    assert_eq!(saved(&listing, bo).await, []);
    for act in ["seen", "link", "unlink", "remove"] {
        let path = format!("{search}/{act}");
        assert_eq!(listing.no(bo, &path, Value::Null).await, "not-found");
        let (status, _) = server.stranger(Method::POST, &path, Value::Null).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{act}");
    }
    let (_, all) = server.get(SEARCHES, sol).await;
    assert_eq!(all[0]["wanted"]["when"], "weekend");
    assert_eq!(all[0]["linked"], false);
    server
        .done(&format!("{search}/remove"), sol, Value::Null)
        .await;
    assert_eq!(saved(&listing, sol).await, []);
}

#[tokio::test]
async fn a_search_has_to_have_a_name_and_there_can_be_ten() {
    let listing = Listing::new().await;
    let sol = &listing.sol;
    let body =
        |name: &str, wanted: Value| json!({ "name": name, "wanted": wanted, "utc_offset": 0 });
    for no in [
        body("", json!({})),
        body("...", json!({})),
        body(&"a".repeat(41), json!({})),
        body("Long", json!({ "words": "a".repeat(3000) })),
        body("Nothing", json!({ "words": "\u{0}" })),
    ] {
        assert_eq!(listing.no(sol, SEARCHES, no).await, "bad-search");
    }
    // Times are soon over, so they aren't kept.
    saves(&listing, sol, "0", json!({ "from": 5, "until": 6 })).await;
    let (_, all) = listing.club.server.get(SEARCHES, sol).await;
    assert_eq!(all[0]["wanted"]["from"], Value::Null);
    assert_eq!(all[0]["wanted"]["until"], Value::Null);
    for more in 1..10 {
        saves(&listing, sol, &more.to_string(), json!({})).await;
    }
    let no = listing.no(sol, SEARCHES, body("One more", json!({}))).await;
    assert_eq!(no, "too-many-searches");
}

#[tokio::test]
async fn a_calendar_link_shows_what_its_owner_would_be_shown_now() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let search = saves(&listing, sol, "Low Tide", json!({ "game": "low-tide" })).await;
    let link = linked(&listing, sol, &search).await;
    listing.made(game()).await;
    let low = json!({ "game": "low-tide", "about": "Bring; a friend" });
    let path = listing.made(game_saying(3, "At the pier", low)).await;

    let (status, file) = calendar(&listing, &link).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(file.matches("BEGIN:VEVENT").count(), 1, "{file}");
    let id = path.rsplit('/').next().unwrap();
    for has in [
        "X-WR-CALNAME:Low Tide\r\n",
        "SUMMARY:At the pier\r\n",
        "Night Owls\\n\\nBring\\; a friend",
        &format!("UID:{id}@"),
        &format!("/games/{id}\r\n"),
    ] {
        assert!(file.contains(has), "{has} isn't in {file}");
    }
    // Nothing says whose it is, or who runs the game.
    for not in ["sol", "Sol", "Nia", "example.org\r\nATTENDEE"] {
        assert!(!file.contains(not), "{not} is in {file}");
    }

    // It's what they'd be shown now, not when it was made.
    listing.club.role("Nia", "narrator", false).await;
    let (_, file) = calendar(&listing, &link).await;
    assert_eq!(file.matches("BEGIN:VEVENT").count(), 0);
    listing.club.role("Nia", "narrator", true).await;
    listing.switch(false).await;
    let (_, file) = calendar(&listing, &link).await;
    assert_eq!(file.matches("BEGIN:VEVENT").count(), 0);
    server.sql("DELETE FROM saved_searches").await;
    assert_eq!(calendar(&listing, &link).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_calendar_link_can_be_replaced_and_stopped() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let search = saves(&listing, sol, "Anything", json!({})).await;
    let first = linked(&listing, sol, &search).await;
    let second = linked(&listing, sol, &search).await;
    let gone = calendar(&listing, &first).await;
    assert_eq!(gone.0, StatusCode::NOT_FOUND);
    // One that never was is answered the same.
    let never = format!("/api/calendars/{}.ics", "0".repeat(64));
    assert_eq!(calendar(&listing, &never).await, gone);
    assert_eq!(calendar(&listing, "/api/calendars/x").await, gone);
    assert_eq!(calendar(&listing, &second).await.0, StatusCode::OK);
    server
        .done(&format!("{search}/unlink"), sol, Value::Null)
        .await;
    assert_eq!(calendar(&listing, &second).await, gone);
}

#[tokio::test]
async fn days_are_by_the_clock_of_whoevers_looking() {
    let listing = Listing::new().await;
    let now = in_hours(0);
    // Their clock says it's a few minutes past eleven at night, so today has less than an hour left.
    let minutes = i64::try_from(now / 60 % (24 * 60)).unwrap();
    let mut utc_offset = 23 * 60 - minutes;
    if utc_offset > 12 * 60 {
        utc_offset -= 24 * 60;
    }
    listing
        .made(game_saying(2, "Past midnight", json!({})))
        .await;
    let titles_when = async |when: &str| {
        let mut body = search(&json!({ "when": when }));
        body["utc_offset"] = json!(utc_offset);
        titles(&listing.search(&listing.sol, body).await)
    };
    assert_eq!(titles_when("today").await, [""; 0]);
    assert_eq!(titles_when("tomorrow").await, ["Past midnight"]);
    assert_eq!(titles_when("week").await, ["Past midnight"]);
}

#[tokio::test]
async fn games_to_play_now_start_soon_and_have_a_free_seat() {
    let listing = Listing::new().await;
    let server = &listing.club.server;
    let made = async |minutes: u64, title: &str| {
        let mut game = game_saying(1, title, json!({ "seats": 2 }));
        game["starts_at"] = json!(in_hours(0) + minutes * 60);
        listing.made(game).await
    };
    made(10, "Any minute").await;
    let full = made(12, "Full").await;
    made(20, "In a while").await;
    let wanted = json!({ "when": "soon", "free": true });
    let soon = async || titles(&listing.search(&listing.sol, search(&wanted)).await);
    let mut both = soon().await;
    both.sort_unstable();
    assert_eq!(both, ["Any minute", "Full"]);
    for (who, called) in [(&listing.club.mo, "Mo"), (&listing.club.bo, "Bo")] {
        let body = json!({ "called": called, "note": "" });
        server.done(&format!("{full}/seat"), who, body).await;
    }
    assert_eq!(soon().await, ["Any minute"]);
}

#[tokio::test]
async fn a_game_in_person_is_listed_only_where_nobody_is_under_18() {
    let listing = Listing::new().await;
    let (server, ana, sol) = (&listing.club.server, &listing.club.ana, &listing.sol);
    let meets = |area: &str| game_saying(3, "Round the fire", json!({ "area": area }));
    let no = listing
        .no(&listing.club.nia, &listing.at(), meets("Leeds"))
        .await;
    assert_eq!(no, "in-person-for-adults");

    let space = listing.adults().await;
    let at = format!("/api/spaces/{space}/listings");
    for no in ["", "...", "12 Mill Lane", "LS1", &"a".repeat(61)] {
        assert_eq!(listing.no(ana, &at, meets(no)).await, "bad-area", "{no}");
    }
    assert_eq!(listing.no(ana, &at, meets("Tapioca")).await, "name-blocked");
    let made = server.done(&at, ana, meets("  North  Leeds ")).await;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    let (_, page) = server.get(&path, sol).await;
    assert_eq!(page["says"]["area"], "North Leeds");
    listing.made(game()).await;
    let online = ["Night of Ash"];
    let person = ["Round the fire"];
    assert_eq!(listing.found(&json!({ "in_person": true })).await, person);
    assert_eq!(listing.found(&json!({ "in_person": false })).await, online);
    assert_eq!(listing.found(&json!({ "words": "leeds" })).await, person);

    // Once people under 18 can join the space, nobody is shown it.
    server
        .sql("UPDATE scope_settings SET safety = '{\"audiences\": [\"mixed\"]}'")
        .await;
    assert!(!listing.sees(sol, &path).await);
}

/// A game a few hours from now that costs something.
fn paid(price: &str, page: &str) -> Value {
    let cost = json!({ "price": price, "page": page });
    game_saying(3, "Supper and murder", json!({ "cost": cost }))
}

const SHOP: &str = "https://shop.example.org/supper";

#[tokio::test]
async fn a_game_can_cost_something_and_says_where_to_pay() {
    let listing = Listing::new().await;
    let (server, nia, at) = (&listing.club.server, &listing.club.nia, listing.at());
    for (price, page) in [
        ("", SHOP),
        ("  ", SHOP),
        (&*"4".repeat(31), SHOP),
        ("£4", ""),
        ("£4", "shop.example.org"),
        ("£4", "http://shop.example.org/supper"),
        ("£4", "javascript:alert(1)"),
        ("£4", "https://shop.example.org/supper and more"),
    ] {
        let no = listing.no(nia, &at, paid(price, page)).await;
        assert_eq!(no, "bad-cost", "{price} {page}");
    }
    let no = listing.no(nia, &at, paid("4 tapioca", SHOP)).await;
    assert_eq!(no, "name-blocked");

    let path = listing.made(paid(" £4 ", SHOP)).await;
    listing.made(game()).await;
    // Under-18s can join the space, so nobody there is given the address as a link.
    let tia = server.sign_up_born("tia", teen()).await;
    for who in [&listing.sol, &tia] {
        let (_, page) = server.get(&path, who).await;
        assert_eq!(page["says"]["cost"], json!({ "price": "£4", "page": SHOP }));
        assert_eq!(page["page_opens"], false);
    }
    let paid_for = ["Supper and murder"];
    assert_eq!(listing.found(&json!({ "costs": true })).await, paid_for);
    assert_eq!(
        listing.found(&json!({ "costs": false })).await,
        ["Night of Ash"]
    );

    // Among adults it's a link.
    let space = listing.adults().await;
    let at = format!("/api/spaces/{space}/listings");
    let made = server.done(&at, &listing.club.ana, paid("£4", SHOP)).await;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    let (_, page) = server.get(&path, &listing.sol).await;
    assert_eq!(page["page_opens"], true);
}

#[tokio::test]
async fn a_space_under_18s_can_join_can_do_without_games_that_cost_something() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let path = listing.made(paid("£4", SHOP)).await;
    assert!(listing.sees(sol, &path).await);
    let free = listing.made(game()).await;
    let adults = listing.adults().await;
    let at = format!("/api/spaces/{adults}/listings");
    let made = server.done(&at, &listing.club.ana, paid("£4", SHOP)).await;
    let theirs = format!("/api/listings/{}", made["id"].as_str().unwrap());

    server
        .sql("UPDATE scope_settings SET safety = safety || '{\"minor_paid\": \"off\"}'")
        .await;
    assert!(!listing.sees(sol, &path).await);
    assert!(listing.sees(sol, &free).await);
    let no = listing
        .no(&listing.club.nia, &listing.at(), paid("£4", SHOP))
        .await;
    assert_eq!(no, "no-paid-games");
    // It's only about places people under 18 can be.
    assert!(listing.sees(sol, &theirs).await);
}

#[tokio::test]
async fn nobody_who_has_a_seat_is_asked_for_more() {
    let listing = Listing::new().await;
    let (server, nia, sol) = (&listing.club.server, &listing.club.nia, &listing.sol);
    let path = listing.made(paid("£4", SHOP)).await;
    let change = async |body: Value| server.post(&path, nia, body).await;
    let (status, _) = change(paid("£5", SHOP)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    server
        .done(
            &format!("{path}/seat"),
            sol,
            json!({ "called": "Sol", "note": "" }),
        )
        .await;
    let no = json!({ "reason": "price-set" });
    assert_eq!(change(paid("£6", SHOP)).await, (StatusCode::CONFLICT, no));
    // Where to pay can be put right, and it can stop costing anything, but not start again.
    let moved = "https://shop.example.org/supper-club";
    for body in [paid("£5", moved), game()] {
        assert_eq!(change(body).await.0, StatusCode::NO_CONTENT);
    }
    let (status, _) = change(paid("£5", SHOP)).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_game_whose_licence_is_against_selling_cant_cost_something() {
    let mut listing = Listing::new().await;
    let licences = Licences::new(&["CC-BY-NC-4.0".to_owned()]).unwrap();
    let rules = PackRules {
        licences,
        ..PackRules::default()
    };
    let club = &mut listing.club;
    club.server.state = club.server.state.clone().with_packs(rules);
    let packs = "/api/console/packs";
    let file = zips::lantern("CC-BY-4.0", "CC-BY-NC-4.0");
    let send = async |method, path: String| {
        let sent = zips::send(&club.server, method, &path, Some(&club.op), file.clone());
        sent.await.1
    };
    let report = send(Method::POST, format!("{packs}/check")).await;
    let version = report["pack"]["fingerprint"].as_str().unwrap();
    send(Method::PUT, format!("{packs}/{version}")).await;

    let nia = &listing.club.nia;
    let mut game = paid("£4", SHOP);
    game["says"]["game"] = json!(zips::GAME);
    let no = listing.no(nia, &listing.at(), game.clone()).await;
    assert_eq!(no, "not-for-sale");
    game["says"].as_object_mut().unwrap().remove("cost");
    listing.made(game).await;
}
