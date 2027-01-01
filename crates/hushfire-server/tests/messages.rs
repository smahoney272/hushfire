//! Direct messages (ADR 0135): who can write to whom, who reads what, and what nobody is told.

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

use axum::http::{Method, StatusCode};
use hushfire_server::names::{Names, NamesConfig};
use hushfire_server::retention::Keeping;
use hushfire_server::safety::DirectMessages;
use serde_json::{Value, json};
use uuid::Uuid;

use club::{Club, club};
use spaces::{id_of, teen};
use team::{Server, SignedIn};

const MESSAGES: &str = "/api/messages";
const NOTHING: [Value; 0] = [];

async fn get(server: &Server, path: &str, who: &SignedIn) -> Value {
    let (status, body) = server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Whom to write to, as a member of the club's space.
async fn member(club: &Club, name: &str) -> Value {
    let view = club.server.space(&club.ana, &club.space).await;
    json!({ "member": { "space": club.space, "member": id_of(&view, name) } })
}

/// Opens a conversation and returns where it is.
async fn open(server: &Server, who: &SignedIn, to: Value) -> String {
    let opened = server.done(MESSAGES, who, to).await;
    format!("{MESSAGES}/{}", opened["id"].as_str().unwrap())
}

async fn says(server: &Server, who: &SignedIn, at: &str, words: &str) {
    let body = json!({ "words": words });
    server.done(&format!("{at}/send"), who, body).await;
}

async fn cant_say(server: &Server, who: &SignedIn, at: &str, words: &str) -> String {
    let body = json!({ "words": words });
    server.refused(&format!("{at}/send"), who, body).await
}

/// What someone reads in a conversation: whether each is theirs, and what it says.
async fn reads(server: &Server, who: &SignedIn, at: &str) -> Vec<Value> {
    let view = get(server, at, who).await;
    let one = |one: &Value| json!([one["mine"], one["words"]]);
    view["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(one)
        .collect()
}

/// Someone's conversations: with whom, whether there's something new, and the last thing said.
async fn all(server: &Server, who: &SignedIn) -> Vec<Value> {
    let all = get(server, MESSAGES, who).await;
    let one = |one: &Value| json!([one["name"], one["unread"], one["last"]]);
    all.as_array().unwrap().iter().map(one).collect()
}

async fn news(server: &Server, who: &SignedIn) -> Vec<Value> {
    let all = get(server, "/api/news", who).await;
    let one = |one: &Value| json!([one["kind"], one["title"]]);
    all.as_array().unwrap().iter().map(one).collect()
}

/// Everyone with an account has just played with everyone else, by the start of their address.
const ALL_PLAYED: &str = "INSERT INTO tablemates (tenant, account, mate, known_as)
    SELECT a.tenant, a.account, b.account, split_part(b.subject, '@', 1) FROM account_methods AS a
    JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
    WHERE a.kind = 'email' AND b.kind = 'email'";

/// The one with this name in one of someone's lists of friends.
async fn known(server: &Server, who: &SignedIn, list: &str, name: &str) -> Value {
    let page = get(server, "/api/friends", who).await;
    let found = page[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("no {name} in {page}"))["id"].clone()
}

#[tokio::test]
async fn two_members_of_a_space_write_to_each_other_and_nobody_else_reads_it() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let at = open(server, ana, member(&club, "Bo").await).await;
    // Nothing is there until something's said, and it's the same conversation from either side.
    assert_eq!(all(server, bo).await, NOTHING);
    assert_eq!(open(server, bo, member(&club, "Ana").await).await, at);
    says(
        server,
        ana,
        &at,
        "Fancy  a game? https://example.org/tapioca",
    )
    .await;
    says(server, ana, &at, "Tonight?").await;

    let first = "Fancy a game? https://example.org/tapioca";
    assert_eq!(all(server, bo).await, [json!(["Ana", true, "Tonight?"])]);
    assert_eq!(all(server, ana).await, [json!(["Bo", false, "Tonight?"])]);
    // It's news once, without what was said.
    assert_eq!(news(server, bo).await, [json!(["messaged", "Ana"])]);
    assert_eq!(
        reads(server, bo, &at).await,
        [json!([false, first]), json!([false, "Tonight?"])]
    );
    let view = get(server, &at, bo).await;
    assert_eq!(
        view["messages"][0]["links"],
        json!(["https://example.org/tapioca"])
    );

    // Whoever isn't in it is told there's nothing there, a moderator of the space and the operator included.
    for who in [&club.cai, &club.mo, &club.op] {
        let (status, _) = server.get(&at, who).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(cant_say(server, who, &at, "Hello").await, "not-found");
        for act in ["answer", "clear", "block"] {
            let path = format!("{at}/{act}");
            assert_eq!(
                server.refused(&path, who, json!({})).await,
                "not-found",
                "{act}"
            );
        }
        assert_eq!(all(server, who).await, NOTHING);
    }

    // Once it's read it isn't news. Ana isn't told.
    let before = get(server, &at, ana).await;
    let last = view["messages"][1]["id"].clone();
    let read = format!("{at}/read");
    server.done(&read, bo, json!({ "to": last })).await;
    assert_eq!(news(server, bo).await, NOTHING);
    assert_eq!(all(server, bo).await, [json!(["Ana", false, "Tonight?"])]);
    assert_eq!(get(server, &at, ana).await, before);

    // Each takes back only their own.
    let back = format!("{at}/of/{}/take-back", last.as_str().unwrap());
    assert_eq!(server.refused(&back, bo, json!({})).await, "not-found");
    server.done(&back, ana, json!({})).await;
    assert_eq!(
        reads(server, bo, &at).await,
        [json!([false, first]), json!([false, null])]
    );
    // Deleting it all is for whoever does it.
    server.done(&format!("{at}/clear"), bo, json!({})).await;
    assert_eq!(all(server, bo).await, NOTHING);
    assert_eq!(reads(server, bo, &at).await, NOTHING);
    assert_eq!(reads(server, ana, &at).await.len(), 2);
    says(server, bo, &at, "Go on then.").await;
    assert_eq!(reads(server, bo, &at).await, [json!([true, "Go on then."])]);
    assert_eq!(reads(server, ana, &at).await.len(), 3);
}

#[tokio::test]
async fn a_block_ends_it_and_isnt_said_to_have() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let at = open(server, ana, member(&club, "Bo").await).await;
    says(server, ana, &at, "Hello").await;
    server.done(&format!("{at}/block"), bo, json!({})).await;
    let blocked = get(server, "/api/account/blocks", bo).await;
    assert_eq!(blocked[0]["name"], "Ana", "{blocked}");
    for who in [ana, bo] {
        assert_eq!(cant_say(server, who, &at, "Hello?").await, "cant-message");
    }
    // They can still read it, to report it.
    assert_eq!(reads(server, bo, &at).await, [json!([false, "Hello"])]);
    // Someone who has left the space hears of the rule, and not of anyone.
    let with_cai = open(server, ana, member(&club, "Cai").await).await;
    says(server, ana, &with_cai, "Hello").await;
    let leave = format!("/api/spaces/{}/leave", club.space);
    server.done(&leave, &club.cai, json!({})).await;
    assert_eq!(cant_say(server, ana, &with_cai, "Hello?").await, "not-here");
}

#[tokio::test]
async fn adults_and_minors_cant_write_to_each_other_and_minors_send_no_links() {
    let club = Box::pin(Club::on(with_a_blocked_word().await)).await;
    let (server, bo) = (&club.server, &club.bo);
    let kit = server.sign_up_born("kit", teen()).await;
    let ash = server.sign_up_born("ash", teen()).await;
    server.join(&kit, &club.link, "Kit").await;
    server.join(&ash, &club.link, "Ash").await;
    let to_kit = member(&club, "Kit").await;
    let to_bo = member(&club, "Bo").await;
    let no = server.refused(MESSAGES, bo, to_kit).await;
    assert_eq!(no, "cant-message");
    assert_eq!(server.refused(MESSAGES, &kit, to_bo.clone()).await, no);
    // It's what someone who's blocked is told.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
        SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
        JOIN account_methods AS t ON t.tenant = o.tenant
        WHERE o.subject = 'bo@example.org' AND t.subject = 'cai@example.org'";
    server.sql(block).await;
    assert_eq!(server.refused(MESSAGES, &club.cai, to_bo).await, no);

    let at = open(server, &kit, member(&club, "Ash").await).await;
    says(server, &kit, &at, "Hello, Ash.").await;
    assert_eq!(
        cant_say(server, &kit, &at, "See https://example.org/x").await,
        "no-links"
    );
    assert_eq!(
        cant_say(server, &kit, &at, "You tapioca").await,
        "blocked-word"
    );
    assert_eq!(
        reads(server, &ash, &at).await,
        [json!([false, "Hello, Ash."])]
    );
}

#[tokio::test]
async fn friends_can_write_from_anywhere_and_names_stay_apart() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    // They're in another space too, under other names.
    let other = server.make(ana, "Quiet Table", "Nightjar").await;
    let link = server.link(ana, &other).await;
    server.join(bo, &link, "Badger").await;
    let here = open(server, ana, member(&club, "Bo").await).await;
    let view = server.space(ana, &other).await;
    let to = json!({ "member": { "space": other, "member": id_of(&view, "Badger") } });
    let there = open(server, ana, to).await;
    assert_ne!(here, there);
    says(server, ana, &here, "Hello").await;
    says(server, ana, &there, "Good evening").await;
    let bos = all(server, bo).await;
    assert_eq!(
        bos,
        [
            json!(["Nightjar", true, "Good evening"]),
            json!(["Ana", true, "Hello"])
        ]
    );

    // Made friends in the first, they go on there once the space is gone.
    server
        .done("/api/friends/ask", ana, member(&club, "Bo").await)
        .await;
    server
        .done("/api/friends/ask", bo, member(&club, "Ana").await)
        .await;
    let friend = known(server, ana, "friends", "Bo").await;
    assert_eq!(open(server, ana, json!({ "friend": friend })).await, here);
    server.sql("DELETE FROM scopes WHERE kind = 'space'").await;
    says(server, ana, &here, "Still there?").await;
    // Whose friend it is matters.
    let mine = json!({ "friend": friend });
    assert_eq!(server.refused(MESSAGES, &club.cai, mine).await, "not-found");
}

async fn with_a_blocked_word() -> Server {
    let block = vec!["tapioca".to_owned()];
    let names = NamesConfig {
        block,
        ..NamesConfig::default()
    };
    Server::start_with(|config| config.names = Names::new(&names).unwrap()).await
}

/// Lets anyone write to anyone.
async fn everyone(server: &Server) {
    let rules = &server.state.rules;
    let now = rules.stored().await.unwrap();
    let mut settings = now.settings;
    settings.direct_messages = DirectMessages::Everyone;
    let changed = rules
        .change(Uuid::from_u128(7), now.version, settings, true)
        .await;
    changed.unwrap();
}

#[tokio::test]
async fn a_stranger_writes_once_where_the_settings_allow_it_and_waits() {
    let server = Server::start().await;
    let (sol, eve) = (server.sign_up("sol").await, server.sign_up("eve").await);
    let kit = server.sign_up_born("kit", teen()).await;
    server.sql(ALL_PLAYED).await;
    let played = known(&server, &sol, "played", "eve").await;
    let to = json!({ "played": played });
    // By default only friends and people who share a space can, and the list says so.
    let writes = async || {
        let page = get(&server, "/api/friends", &sol).await;
        json!([page["writes_to_friends"], page["writes_to_played"]])
    };
    assert_eq!(writes().await, json!([true, false]));
    assert_eq!(server.refused(MESSAGES, &sol, to.clone()).await, "not-here");
    everyone(&server).await;
    assert_eq!(writes().await, json!([true, true]));
    let at = open(&server, &sol, to.clone()).await;
    says(&server, &sol, &at, "Good game!").await;
    assert_eq!(
        cant_say(&server, &sol, &at, "Hello?").await,
        "no-answer-yet"
    );
    assert_eq!(get(&server, &at, &sol).await["waiting"], false);
    assert_eq!(get(&server, &at, &eve).await["waiting"], true);
    // Deleting it leaves it unanswered.
    server.done(&format!("{at}/clear"), &eve, json!({})).await;
    assert_eq!(
        cant_say(&server, &sol, &at, "Hello?").await,
        "no-answer-yet"
    );
    server.done(&format!("{at}/answer"), &eve, json!({})).await;
    says(&server, &sol, &at, "Another?").await;
    // Whoever plays a minor isn't shown them, and can't write by their id either.
    assert_eq!(
        get(&server, "/api/friends", &kit).await["played"],
        json!([])
    );
    // It's only for the one whose list it's on.
    assert_eq!(server.refused(MESSAGES, &eve, to).await, "not-found");
}

#[tokio::test]
async fn a_report_keeps_what_was_said_for_the_instances_team_who_can_stop_them_writing() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let at = open(server, ana, member(&club, "Bo").await).await;
    says(server, bo, &at, "What is it?").await;
    says(server, ana, &at, "You tapioca.").await;
    let view = get(server, &at, bo).await;
    let [mine, theirs] = [0, 1].map(|n| view["messages"][n]["id"].as_str().unwrap().to_owned());
    let path = |message: &str| format!("{at}/of/{message}/report");
    let body = json!({ "category": "abuse", "words": "It hurt." });
    assert_eq!(
        server.refused(&path(&mine), bo, body.clone()).await,
        "not-here"
    );
    assert_eq!(
        server
            .refused(&path(&theirs), &club.cai, body.clone())
            .await,
        "not-here"
    );
    // Taking it back afterwards, or first, hides nothing from moderators.
    server
        .done(&format!("{at}/of/{theirs}/take-back"), ana, json!({}))
        .await;
    server.done(&path(&theirs), bo, body).await;

    // The space's moderators don't see it.
    assert_eq!(club.queue(&club.mo).await.unwrap(), club::NONE);
    let (queue, _) = club.instance().await;
    let [id] = &queue[..] else {
        panic!("one case: {queue:?}")
    };
    let claimed = server.claim(&club.op, id).await;
    let (_, case) = club.case(&club.op, id).await;
    let direct = &case["reports"][0]["evidence"]["direct"];
    assert_eq!(direct["reported"], "Ana");
    assert_eq!(direct["message"], theirs.as_str());
    let said: Vec<_> = direct["messages"].as_array().unwrap().iter().collect();
    assert_eq!(said.len(), 2);
    assert_eq!(said[1]["words"], "You tapioca.");
    assert_eq!(said[1]["taken_back"], true);

    let mute = json!({ "days": 1 });
    server.act(&club.op, &claimed, "mute-chat", mute).await;
    assert_eq!(cant_say(server, ana, &at, "Sorry").await, "muted");
    says(server, bo, &at, "Bye").await;
}

#[tokio::test]
async fn someone_can_write_only_so_much_and_only_when_signed_in() {
    let club = club().await;
    let (server, ana) = (&club.server, &club.ana);
    let at = open(server, ana, member(&club, "Bo").await).await;
    for (words, why) in [
        (" \n", "no-words"),
        ("a\u{202e}b", "no-words"),
        (&*"x".repeat(501), "too-long"),
    ] {
        assert_eq!(cant_say(server, ana, &at, words).await, why);
    }
    for n in 0..20 {
        says(server, ana, &at, &format!("Message {n}")).await;
    }
    assert_eq!(cant_say(server, ana, &at, "Another").await, "too-fast");
    assert_eq!(
        server
            .refused(MESSAGES, ana, member(&club, "Ana").await)
            .await,
        "not-found"
    );
    let sol = server.sign_up("sol").await;
    let bo = member(&club, "Bo").await;
    assert_eq!(
        server.refused(MESSAGES, &sol, bo.clone()).await,
        "not-found"
    );
    let (status, _) = server.stranger(Method::GET, MESSAGES, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Earlier ones come a page at a time.
    let more = "INSERT INTO direct_messages (tenant, conversation, writer, words)
        SELECT c.tenant, c.id, c.account, 'More' FROM conversations AS c, generate_series(1, 40) WHERE c.began";
    server.sql(more).await;
    let last = get(server, &at, ana).await;
    assert_eq!(last["messages"].as_array().unwrap().len(), 50);
    assert_eq!(last["earlier"], true);
    let first = last["messages"][0]["id"].as_str().unwrap();
    let before = get(server, &format!("{at}?before={first}"), ana).await;
    assert_eq!(before["messages"].as_array().unwrap().len(), 10);
    assert_eq!(before["messages"][0]["words"], "Message 0");
    assert_eq!(before["earlier"], false);

    // After 30 days it's gone.
    let old = "UPDATE direct_messages SET sent_at = now() - interval '31 days'";
    server.sql(old).await;
    server
        .sql("UPDATE conversations SET opened_at = now() - interval '31 days'")
        .await;
    let state = &server.state;
    hushfire_server::retention::sweep(&state.db, &state.tenant.id, Keeping::default())
        .await
        .unwrap();
    let (status, _) = server.get(&at, ana).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
