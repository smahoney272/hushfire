//! What people say in listed games, kept to say again (ADR 0140): only they see their own, and only whoever runs games in a
//! space sees what's shared there. Those published are for whoever runs games anywhere (ADR 0144).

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

use axum::http::StatusCode;
use hushfire_server::packs::PackRules;
use hushfire_server::{db, listings};
use serde_json::{Value, json};

use listed::{Listing, game};
use team::SignedIn;

fn kept(name: &str, shared: bool) -> Value {
    kept_for(name, if shared { "space" } else { "mine" })
}

fn kept_for(name: &str, keeps: &str) -> Value {
    json!({ "name": name, "says": game()["says"], "weeks": 2, "keeps": keeps })
}

impl Listing {
    fn templates(&self) -> String {
        format!("/api/spaces/{}/templates", self.club.space)
    }

    /// What someone is shown there: each one's name, who shared it and whether they can take it out.
    async fn shown(&self, who: &SignedIn, path: &str) -> Vec<Value> {
        let (status, all) = self.club.server.get(path, who).await;
        assert_eq!(status, StatusCode::OK, "{all}");
        let all = all["templates"].as_array().unwrap().iter();
        all.map(|one| json!([one["name"], one["keeps"], one["by"], one["removes"]]))
            .collect()
    }

    async fn out(&self, who: &SignedIn, name: &str) -> String {
        let (_, all) = self.club.server.get(&self.templates(), who).await;
        let mut all = all["templates"].as_array().unwrap().iter();
        let one = all.find(|one| one["name"] == name).unwrap();
        format!("/api/templates/{}/remove", one["id"].as_str().unwrap())
    }
}

#[tokio::test]
async fn someones_own_are_theirs_alone_and_shared_ones_are_for_whoever_runs_games_there() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, ana) = (&club.server, &club.nia, &club.ana);
    let path = listing.templates();
    server.done(&path, nia, kept("Tuesdays", false)).await;
    server.done(&path, nia, kept("For newcomers", true)).await;
    let own = json!(["Tuesdays", "mine", null, true]);
    let shared = json!(["For newcomers", "space", "Nia", true]);
    assert_eq!(
        listing.shown(nia, &path).await,
        [own.clone(), shared.clone()]
    );
    // Ana moderates, so can take it out.
    assert_eq!(
        listing.shown(ana, &path).await,
        std::slice::from_ref(&shared)
    );
    let (_, all) = server.get(&path, ana).await;
    let one = &all["templates"][0];
    assert_eq!(one["says"], game()["says"]);
    assert_eq!(one["weeks"], 2);
    let keys: Vec<&String> = one.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "by", "hidden", "id", "keeps", "mine", "name", "removes", "says", "weeks"
        ]
    );

    // The same in a group of the space, and nobody else is told there are any.
    let group = club.group().await;
    let in_group = format!("/api/groups/{group}/templates");
    assert_eq!(listing.shown(nia, &in_group).await, [own, shared]);
    assert_eq!(server.get(&path, &club.bo).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        server.get(&path, &listing.sol).await.0,
        StatusCode::NOT_FOUND
    );
    let given = kept("Mine", false);
    assert_eq!(listing.no(&club.bo, &path, given).await, "not-allowed");

    let (_, data) = server.get("/api/account/data", nia).await;
    let names: Vec<Value> = data["listing_templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| json!([one["name"], one["space"]]))
        .collect();
    assert_eq!(
        names,
        [
            json!(["Tuesdays", null]),
            json!(["For newcomers", "Night Owls"])
        ]
    );
}

#[tokio::test]
async fn whoever_kept_one_changes_or_deletes_it_and_a_moderator_takes_out_a_shared_one() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    let path = listing.templates();
    for shared in [false, true] {
        server.done(&path, nia, kept("Tuesdays", shared)).await;
    }
    // The same name in the same place replaces it, and someone else can use it too.
    let mut again = kept("Tuesdays", true);
    again["says"]["seats"] = json!(7);
    server.done(&path, nia, again).await;
    server.done(&path, &club.ana, kept("Tuesdays", true)).await;
    assert_eq!(listing.shown(nia, &path).await.len(), 3);
    let (_, all) = server.get(&path, nia).await;
    let seats = all["templates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["says"]["seats"] == 7);
    assert_eq!(seats.count(), 1);

    let own = listing.out(nia, "Tuesdays").await;
    for who in [&club.mo, &club.bo, &listing.sol] {
        assert_eq!(listing.no(who, &own, Value::Null).await, "not-found");
    }
    server.done(&own, nia, Value::Null).await;
    server.done(&path, nia, kept("Newcomers", true)).await;
    let shared = listing.out(nia, "Newcomers").await;
    assert_eq!(
        listing.no(&club.bo, &shared, Value::Null).await,
        "not-found"
    );
    server.done(&shared, &club.mo, Value::Null).await;
    assert_eq!(listing.no(nia, &shared, Value::Null).await, "not-found");
    let logged = server.log().await;
    let removed = logged.iter().filter(|action| *action == "template-removed");
    assert_eq!(removed.count(), 1);
}

#[tokio::test]
async fn one_has_to_be_something_that_could_be_listed_there() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.templates();
    for (field, value, why) in [
        ("game", json!("nonesuch"), "bad-listing"),
        ("title", json!("Tapioca night"), "name-blocked"),
        ("about", json!("All tapioca."), "name-blocked"),
        ("area", json!("Leeds"), "in-person-for-adults"),
    ] {
        let mut given = kept("Odd", true);
        given["says"][field] = value;
        assert_eq!(listing.no(&club.nia, &path, given).await, why, "{field}");
    }
    let mut given = kept("Odd", false);
    given["weeks"] = json!(5);
    assert_eq!(listing.no(&club.nia, &path, given).await, "bad-listing");
    let given = kept("Tapioca night", true);
    assert_eq!(listing.no(&club.nia, &path, given).await, "name-blocked");
    for at in 0..20 {
        let given = kept(&format!("Number {at}"), false);
        club.server.done(&path, &club.nia, given).await;
    }
    let no = listing.no(&club.nia, &path, kept("One more", false)).await;
    assert_eq!(no, "too-many-templates");
    club.server
        .done(&path, &club.nia, kept("Number 3", false))
        .await;
    club.server
        .done(&path, &club.nia, kept("One more", true))
        .await;
}

#[tokio::test]
async fn a_published_one_is_for_whoever_runs_games_anywhere_and_doesnt_say_whose_it_is() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    let path = listing.templates();
    let private = kept("Just me", false);
    server.done(&path, nia, private).await;
    server
        .done(&path, nia, kept_for("Newcomers", "everyone"))
        .await;
    // It's beside anything of their own by the same name.
    server.done(&path, nia, kept("Newcomers", false)).await;

    // Sol runs a space of their own, which nobody here is in.
    let elsewhere = server.make(sol, "Elsewhere", "Sol").await;
    let theirs = format!("/api/spaces/{elsewhere}/templates");
    let (_, all) = server.get(&theirs, sol).await;
    assert_eq!(all["publishes"], true);
    let shown = all["templates"].as_array().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["says"], game()["says"]);
    assert_eq!(
        json!([
            shown[0]["keeps"],
            shown[0]["by"],
            shown[0]["mine"],
            shown[0]["removes"]
        ]),
        json!(["everyone", null, false, false])
    );
    let id = shown[0]["id"].as_str().unwrap();
    let remove = format!("/api/templates/{id}/remove");
    assert_eq!(listing.no(sol, &remove, json!({})).await, "not-found");

    // Someone reports it, and the instance's team hides it.
    let report = format!("/api/templates/{id}/report");
    let given = json!({ "category": "spam", "words": "" });
    assert_eq!(
        server.refused(&report, nia, given.clone()).await,
        "not-here"
    );
    server.done(&report, sol, given).await;
    let (queue, _) = club.instance().await;
    let [case] = &queue[..] else {
        panic!("one case: {queue:?}")
    };
    let case = server.claim(&club.op, case).await;
    let (_, view) = server.get(&case, &club.op).await;
    let evidence = &view["reports"][0]["evidence"]["template"];
    assert_eq!(evidence["name"], "Newcomers");
    let action = server.act(&club.op, &case, "hide-setup", json!({})).await;
    let (_, all) = server.get(&theirs, sol).await;
    assert_eq!(all["templates"], json!([]));
    let (_, own) = server.get(&path, nia).await;
    assert_eq!(own["templates"][2]["hidden"], true, "{own}");
    let again = kept_for("Newcomers", "everyone");
    assert_eq!(listing.no(nia, &path, again).await, "name-blocked");
    let lift = format!("/api/moderation/actions/{action}/lift");
    let because = json!({ "reason": "It was fine." });
    server.done(&lift, &club.op, because).await;
    let (_, all) = server.get(&theirs, sol).await;
    assert_eq!(all["templates"][0]["name"], "Newcomers");

    let (_, data) = server.get("/api/account/data", nia).await;
    let published = data["listing_templates"].as_array().unwrap().iter();
    assert_eq!(published.filter(|one| one["published"] == true).count(), 1);
    server.done(&remove, nia, json!({})).await;
    let (_, all) = server.get(&theirs, sol).await;
    assert_eq!(all["templates"], json!([]));
}

#[tokio::test]
async fn a_published_one_says_no_area_and_nothing_minors_couldnt_be_shown() {
    let mut listing = Listing::new().await;
    let path = format!("/api/spaces/{}/templates", listing.adults().await);
    let ana = &listing.club.ana;
    let mut given = kept_for("Pub night", "everyone");
    given["says"]["area"] = json!("Leeds");
    listing.club.server.done(&path, ana, given).await;
    let (_, all) = listing.club.server.get(&path, ana).await;
    let one = &all["templates"][0];
    assert_eq!(one["says"].get("area"), None, "{one}");

    // Its words are for anyone, though adults alone could be shown them in that space.
    let mut rude = kept_for("Rude", "everyone");
    rude["says"]["about"] = json!("All tapioca.");
    assert_eq!(listing.no(ana, &path, rude).await, "name-blocked");

    let rules = PackRules {
        published_setups: false,
        ..PackRules::default()
    };
    let server = &mut listing.club.server;
    server.state = server.state.clone().with_packs(rules);
    let given = kept_for("Another", "everyone");
    let (server, ana) = (&listing.club.server, &listing.club.ana);
    assert_eq!(server.refused(&path, ana, given).await, "not-allowed");
    // Nobody else is shown those there are.
    let (_, all) = server.get(&listing.templates(), &listing.club.nia).await;
    assert_eq!(all, json!({ "publishes": false, "templates": [] }));
    let (_, all) = server.get(&path, ana).await;
    assert_eq!(all["templates"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn whoever_lists_games_from_a_template_sees_how_they_went_and_nobody_else_does() {
    const RAN: &str = "/api/account/templates";
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, bo) = (&club.server, &club.nia, &club.bo);
    let path = listing.templates();
    server.done(&path, nia, kept("Tuesdays", true)).await;
    server.done(&path, &club.ana, kept("Mine", false)).await;
    let id = async |who: &SignedIn, name: &str| {
        let (_, all) = server.get(&path, who).await;
        let mut all = all["templates"].as_array().unwrap().iter();
        all.find(|one| one["name"] == name).unwrap()["id"].clone()
    };
    let seats = game()["says"]["seats"].clone();
    // One from it, and one that claims to be from a template she can't use.
    for (template, played) in [
        (id(nia, "Tuesdays").await, true),
        (id(&club.ana, "Mine").await, false),
    ] {
        let mut body = game();
        body["template"] = template;
        let made = listing.made(body).await;
        let seat = json!({ "called": "Bo", "note": "" });
        server.done(&format!("{made}/seat"), bo, seat).await;
        if played {
            let name = json!({ "name": "Bo" });
            server
                .sql("UPDATE listings SET starts_at = now() + interval '10 minutes'")
                .await;
            server
                .post(&format!("{made}/room"), nia, json!({ "name": "Nia" }))
                .await;
            server.post(&format!("{made}/room"), bo, name).await;
        }
    }
    server
        .sql("
            INSERT INTO room_games (tenant, room, game, header) SELECT tenant, id, 1, '{}' FROM rooms;
            INSERT INTO past_games (tenant, room, number, game, modifiers, players, narrated, sides, drawn, started_at,
                                    ended_at, listing)
            SELECT tenant, id, 1, 'werewolf', '{}', 7, true, '{village}', false, now(), now(), listing FROM rooms;
            UPDATE listings SET starts_at = now() - interval '25 hours'")
        .await;
    let mut tx = db::begin(&server.state.db, &server.state.tenant.id)
        .await
        .unwrap();
    listings::sweep(&mut tx, &server.state.tenant.id)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let (status, ran) = server.get(RAN, nia).await;
    assert_eq!(status, StatusCode::OK, "{ran}");
    let went = json!([{
        "name": "Tuesdays", "game": "werewolf", "pack": null, "listed": 1, "seats": seats, "taken": 1,
        "came": 1, "gave_up": 0, "absent": 0, "decided": 1, "won": [{ "side": "village", "games": 1 }],
    }]);
    assert_eq!(ran, went);
    for who in [&club.ana, bo] {
        assert_eq!(server.get(RAN, who).await.1, json!([]));
    }

    // It goes when she stops keeping her games.
    let keeps = json!({ "keeps": false });
    server.done("/api/account/games", nia, keeps).await;
    assert_eq!(server.get(RAN, nia).await.1, json!([]));
}
