//! People's data rights (ADR 0026): what an account's download holds, what it must never hold,
//! and what deleting the account takes with it. Against a real Postgres and Valkey (Docker must be
//! running, unless `pnpm check` shares them).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::account::secret::Token;
use hushfire_server::account::store::{self as accounts, MethodKind};
use hushfire_server::db::TenantTx;
use hushfire_server::moderation::blocks;
use hushfire_server::moderation::store::{self as moderation, NewAction, NewReport};
use hushfire_server::moderation::{About, Actor, Category, Measure, Role, Scope, Someone};
use hushfire_server::safety::{Age, AgeBand, AgeGiven, Born};
use hushfire_server::{AppState, db};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use common::{Database, database};

struct Server {
    state: AppState,
    owner: sqlx::PgPool,
    _database: Database,
}

impl Server {
    async fn start() -> Self {
        let database = database().await;
        let state = hushfire_server::prepare(&database.config).await.unwrap();
        let owner = database.owner().await;
        Self {
            state,
            owner,
            _database: database,
        }
    }

    async fn begin(&self) -> TenantTx {
        db::begin(&self.state.db, &self.state.tenant.id)
            .await
            .unwrap()
    }

    /// Makes an account with one address, and signs in to it. Returns it and its cookie.
    async fn account(&self, address: &str) -> (Uuid, String) {
        let tenant = &self.state.tenant.id;
        let age = Age {
            band: AgeBand::Adult,
            given: AgeGiven::Declared,
        };
        let born = Born {
            year: 1987,
            month: 11,
        };
        let token = Token::random().unwrap();
        let mut tx = self.begin().await;
        let id = accounts::create_account(&mut tx, tenant, Uuid::new_v4(), born, age)
            .await
            .unwrap();
        accounts::add_method(&mut tx, tenant, id, MethodKind::Email, address)
            .await
            .unwrap();
        let place = Some("Leeds, United Kingdom");
        accounts::start_session(&mut tx, tenant, id, &token.hash(), "phone", place)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        (id, format!("__Host-session={}", token.expose()))
    }

    /// Runs statements as the owner, with the tenant as `$1`.
    async fn run(&self, statements: &[&'static str], account: Uuid) {
        for sql in statements {
            sqlx::query(*sql)
                .bind(self.state.tenant.id.as_str())
                .bind(account)
                .execute(&self.owner)
                .await
                .unwrap();
        }
    }

    /// Puts an account in a room it runs, with a note it wrote, beside a player called Bo.
    async fn room(&self, id: &'static str, narrator: Uuid) {
        let tenant = self.state.tenant.id.as_str();
        sqlx::query(
            "INSERT INTO rooms (tenant, id, audience, plays) VALUES ($1, $2, 'mixed', 'werewolf')",
        )
        .bind(tenant)
        .bind(id)
        .execute(&self.owner)
        .await
        .unwrap();
        for (person, name, account) in [(0, "Nia", Some(narrator)), (1, "Bo", None)] {
            sqlx::query(
                "INSERT INTO room_people (tenant, room, person, key_hash, name, pronouns, narrator,
                                          place, age_band, age_given, account, rather_simple,
                                          rather_not, last_team, last_team_at)
                 VALUES ($1, $2, $3, '\\x00', $4, 'they/them', $3 = 0, $3, '18+', 'declared', $5,
                         true, '{werewolves}', 'village', now())",
            )
            .bind(tenant)
            .bind(id)
            .bind(person)
            .bind(name)
            .bind(account)
            .execute(&self.owner)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO room_games (tenant, room, game, header) VALUES ($1, $2, 1, '{}')")
            .bind(tenant)
            .bind(id)
            .execute(&self.owner)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO room_texts (tenant, room, game, id, words, written_at, batch, written_by)
             VALUES ($1, $2, 1, 7, $3, 86400, 1, 0)",
        )
        .bind(tenant)
        .bind(id)
        .bind(format!("A note in {id}"))
        .execute(&self.owner)
        .await
        .unwrap();
    }

    async fn notes(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT words FROM room_texts ORDER BY words")
            .fetch_all(&self.owner)
            .await
            .unwrap()
    }

    async fn download(&self, cookie: Option<&str>) -> (StatusCode, Option<String>, String) {
        let mut request = Request::get("/api/account/data");
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
        }
        let response = hushfire_server::router(self.state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let cache = response
            .headers()
            .get("cache-control")
            .map(|value| value.to_str().unwrap().to_owned());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, cache, String::from_utf8(bytes.to_vec()).unwrap())
    }

    async fn data(&self, cookie: &str) -> (Value, String) {
        let (status, _, text) = self.download(Some(cookie)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        (serde_json::from_str(&text).unwrap(), text)
    }

    async fn act(&self, measure: Measure, by: Uuid, subject: Uuid, reason: &str) {
        let mut tx = self.begin().await;
        let action = NewAction {
            report: None,
            acting_for: None,
            scope: Scope::Instance,
            measure,
            subject: Some(Someone::Account(subject)),
            by: Actor::Person(Someone::Account(by), Role::Moderator),
            rule: None,
            reason: reason.to_owned(),
        };
        moderation::act(&mut tx, &self.state.tenant.id, &action)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    async fn report(&self, by: Uuid, subject: Uuid, words: &str) {
        let mut tx = self.begin().await;
        let report = NewReport {
            place: None,
            room: Some(("a-room".to_owned(), Some(2))),
            reporter: Some(Someone::Account(by)),
            about: About::Person,
            subject: Some(Someone::Account(subject)),
            photo: None,
            category: Category::Threats,
            words: words.to_owned(),
            evidence: json!({ "messages": ["someone else's words"] }),
        };
        moderation::file_report(&mut tx, &self.state.tenant.id, &report)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    async fn block(&self, by: Uuid, whom: Uuid) {
        let mut tx = self.begin().await;
        blocks::block(&mut tx, &self.state.tenant.id, by, whom, "Zed the blocked")
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
}

/// Has them take a seat, save a search, wait for a game and give one up.
async fn joins_games(server: &Server, nia: Uuid) {
    let seat = "INSERT INTO listing_seats (tenant, listing, account, state, called, note, answers)
                SELECT tenant, id, $2, 'asked', 'Nia', 'I am new', '[{\"question\": \"New?\", \"answer\": \"Yes\"}]' FROM listings WHERE tenant = $1";
    server.run(&[seat], nia).await;
    let search = "INSERT INTO saved_searches (tenant, account, name, wanted, utc_offset, link_hash)
                  VALUES ($1, $2, 'Weekends', '{\"when\": \"weekend\"}', 60, 'x')";
    server.run(&[search], nia).await;
    let waits = "INSERT INTO quick_play (tenant, account, game, audience, language)
                 VALUES ($1, $2, 'werewolf', 'mixed', 'en')";
    server.run(&[waits], nia).await;
    let record = "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
                  VALUES ($1, $2, gen_random_uuid(), 'low-tide', now(), 'gave-up')";
    server.run(&[record], nia).await;
    let news = "INSERT INTO news (tenant, account, kind, title, starts_at)
                VALUES ($1, $2, 'removed', 'Embers', now())";
    server.run(&[news], nia).await;
    let by_email = r#"INSERT INTO news_choices (tenant, account, paces, zone, stop_key) VALUES ($1, $2,
        '{"seats":"daily","answers":"never","invitations":"never","asking":"never","reminders":"never","changes":"never"}', 'UTC', 'x')"#;
    server.run(&[by_email], nia).await;
    let past = "WITH past AS (
                    INSERT INTO past_games (tenant, room, number, game, modifiers, players, narrated, sides, drawn,
                                            started_at, ended_at)
                    VALUES ($1, 'r', 1, 'werewolf', '{}', 7, true, '{village}', false, now() - interval '40 minutes',
                            now()) RETURNING id)
                INSERT INTO past_seats (tenant, past, account, ran, role, side, won)
                SELECT $1, id, $2, false, 'seer', 'village', true FROM past";
    server.run(&[past], nia).await;
    let thanks = "INSERT INTO kudos (tenant, given_to, given_by, kind)
                  SELECT tenant, id, $2, 'good-sport' FROM accounts WHERE tenant = $1 AND id <> $2
                  UNION ALL
                  SELECT tenant, $2, id, 'welcoming' FROM accounts WHERE tenant = $1 AND id <> $2";
    server.run(&[thanks], nia).await;
}

/// What [`joins_games`] left is all there.
fn holds_its_games(data: &Value) {
    assert_eq!(data["seats"][0]["game"], "Night of Ash");
    assert_eq!(data["seats"][0]["note"], "I am new");
    assert_eq!(data["seats"][0]["answers"][0]["answer"], "Yes");
    assert_eq!(data["news"][0]["game"], "Embers");
    assert_eq!(data["news_by_email"]["paces"]["seats"], "daily");
    assert_eq!(data["kudos"], json!([{ "kind": "welcoming", "count": 1 }]));
    assert_eq!(
        data["thanked"],
        json!([{ "kind": "good-sport", "count": 1 }])
    );
    assert_eq!(data["quick_play"]["game"], "werewolf");
    assert_eq!(data["record"][0]["game"], "low-tide");
    assert_eq!(data["record"][0]["became"], "gave-up");
    let past = &data["games"][0];
    assert_eq!(
        json!([past["game"], past["minutes"], past["role"]]),
        json!(["werewolf", 40, "seer"])
    );
    let search = &data["searches"][0];
    let search = json!([search["name"], search["wanted"]["when"], search["linked"]]);
    assert_eq!(search, json!(["Weekends", "weekend", true]));
}

#[tokio::test]
async fn a_download_holds_what_the_account_does() {
    let server = Server::start().await;
    let (nia, cookie) = server.account("nia@example.org").await;
    let (bo, _) = server.account("bo@example.org").await;
    server.room("room-one", nia).await;
    server.block(nia, bo).await;
    server.report(nia, bo, "He said it twice.").await;
    server
        .act(Measure::Warning, bo, nia, "Rule 2: no threats.")
        .await;
    server
        .run(
            &["UPDATE accounts SET country = 'GB' WHERE tenant = $1 AND id = $2"],
            nia,
        )
        .await;

    let keep = "INSERT INTO account_setups (tenant, account, name, game, modifiers, changes)
                VALUES ($1, $2, 'No seer', 'werewolf', '{teams-only}', '{\"without\":[\"seer\"]}')";
    server.run(&[keep], nia).await;
    let list = "WITH space AS (
                    INSERT INTO scopes (tenant, id, kind, name)
                    VALUES ($1, gen_random_uuid(), 'space', 'Night Owls') RETURNING id)
                INSERT INTO listings (tenant, scope, made_by, starts_at, says)
                SELECT $1, id, $2, to_timestamp(4102444800), '{
                    \"title\": \"Night of Ash\", \"about\": \"\", \"game\": \"werewolf\", \"minutes\": 90,
                    \"seats\": 12, \"narrated\": true, \"talking\": \"voice\", \"experience\": \"any\",
                    \"taking\": \"instant\", \"language\": \"en\", \"comforts\": []}' FROM space";
    server.run(&[list], nia).await;

    joins_games(&server, nia).await;

    // Someone else wrote it, and it's theirs to have marked.
    let marked = "INSERT INTO room_messages (tenant, id, room, person, words)
                  SELECT tenant, gen_random_uuid(), room, 40, 'Hello' FROM room_people
                  WHERE tenant = $1 AND account = $2";
    server.run(&[marked], nia).await;
    let mark = "INSERT INTO room_reactions (tenant, message, person, reaction)
                SELECT p.tenant, m.id, p.person, 'laugh' FROM room_people AS p
                JOIN room_messages AS m ON m.tenant = p.tenant AND m.room = p.room
                WHERE p.tenant = $1 AND p.account = $2 AND m.words = 'Hello'";
    server.run(&[mark], nia).await;

    let (_, cache, _) = server.download(Some(&cookie)).await;
    assert_eq!(cache.as_deref(), Some("no-store"));
    let (data, _) = server.data(&cookie).await;
    assert_eq!(data["format"], 3);
    assert_eq!(data["account"]["id"], json!(nia));
    assert_eq!(
        data["account"]["born"],
        json!({ "year": 1987, "month": 11 })
    );
    assert_eq!(data["account"]["age_band"], "18+");
    assert_eq!(data["account"]["age_given"], "declared");
    assert_eq!(data["account"]["country"], "GB");
    let made = data["made"].as_str().unwrap();
    assert!(made.len() == 20 && made.ends_with('Z'), "{made}");
    assert_eq!(data["sign_in_methods"][0]["kind"], "email");
    assert_eq!(data["sign_in_methods"][0]["subject"], "nia@example.org");
    assert_eq!(data["recovery_codes_left"], 0);
    assert_eq!(data["sessions"][0]["device"], "phone");
    assert_eq!(data["sessions"][0]["place"], "Leeds, United Kingdom");
    let room = &data["rooms"][0];
    assert_eq!(room["room"], "room-one");
    assert_eq!(room["name"], "Nia");
    assert_eq!(room["pronouns"], "they/them");
    assert_eq!(room["narrator"], true);
    assert_eq!(room["rather_simple"], true);
    assert_eq!(room["rather_not"], json!(["werewolves"]));
    assert_eq!(room["last_team"], "village");
    assert_eq!(room["reactions"], json!(["laugh"]));
    assert_eq!(
        room["notes"],
        json!([{ "game": 1, "words": "A note in room-one", "written": "1970-01-02T00:00:00Z" }])
    );
    assert_eq!(
        data["setups"],
        json!([{
            "name": "No seer", "game": "werewolf", "modifiers": ["teams-only"],
            "changes": { "without": ["seer"] }, "space": null, "published": false,
        }])
    );
    assert_eq!(data["listings"][0]["says"]["title"], "Night of Ash");
    assert_eq!(data["listings"][0]["place"], "Night Owls");
    holds_its_games(&data);
    assert_eq!(data["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(data["reports"][0]["words"], "He said it twice.");
    assert_eq!(data["reports"][0]["category"], "threats");
    assert_eq!(data["reports"][0]["outcome"], Value::Null);
    assert_eq!(data["actions"][0]["kind"], "warning");
    assert_eq!(data["actions"][0]["reason"], "Rule 2: no threats.");
}

#[tokio::test]
async fn a_download_never_says_what_others_did_or_who_they_are() {
    let server = Server::start().await;
    let (nia, _) = server.account("nia@example.org").await;
    let (bo, cookie) = server.account("bo@example.org").await;
    let (_, before) = server.data(&cookie).await;
    // None of this is Bo's to know.
    server.room("nias-room", nia).await;
    server.block(nia, bo).await;
    server.report(nia, bo, "A report about Bo").await;
    server
        .act(Measure::Note, nia, bo, "A private note about Bo")
        .await;
    server.act(Measure::Warning, bo, nia, "Bo warned Nia").await;
    let (data, after) = server.data(&cookie).await;
    for list in [
        "photos",
        "past_names",
        "rooms",
        "spaces",
        "packs",
        "blocks",
        "reports",
        "actions",
    ] {
        assert_eq!(data[list], json!([]), "{list}");
    }
    // Only the times it was made and the session was used have moved.
    assert_eq!(before.len(), after.len());

    // What Bo did, and was told, names nobody else.
    server.block(bo, nia).await;
    server.report(bo, nia, "Bo's own report").await;
    server.act(Measure::Warning, nia, bo, "Rule 2").await;
    let (data, text) = server.data(&cookie).await;
    assert_eq!(data["reports"].as_array().unwrap().len(), 1);
    assert_eq!(data["actions"].as_array().unwrap().len(), 1);
    for secret in [
        &nia.to_string(),
        "nia@example.org",
        "someone else's words",
        "Zed the blocked",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

#[tokio::test]
async fn a_player_isnt_given_the_narrators_notes() {
    let server = Server::start().await;
    let (nia, _) = server.account("nia@example.org").await;
    let (bo, cookie) = server.account("bo@example.org").await;
    server.room("room-one", nia).await;
    server
        .run(
            &["UPDATE room_people SET account = $2 WHERE tenant = $1 AND person = 1"],
            bo,
        )
        .await;
    let (data, text) = server.data(&cookie).await;
    assert_eq!(data["rooms"][0]["name"], "Bo");
    assert_eq!(data["rooms"][0]["narrator"], false);
    assert_eq!(data["rooms"][0]["notes"], json!([]));
    assert!(!text.contains("Nia"), "{text}");
}

#[tokio::test]
async fn notes_stay_with_whoever_wrote_them_when_the_lead_changes_hands() {
    let server = Server::start().await;
    let (nia, theirs) = server.account("nia@example.org").await;
    let (bo, cookie) = server.account("bo@example.org").await;
    server.room("room-one", nia).await;
    server
        .run(
            &[
                "UPDATE room_people SET account = $2 WHERE tenant = $1 AND person = 1",
                "UPDATE room_people SET narrator = false, co_narrator = true
                 WHERE tenant = $1 AND person = 0 AND $2::uuid IS NOT NULL",
                "UPDATE room_people SET narrator = true
                 WHERE tenant = $1 AND person = 1 AND $2::uuid IS NOT NULL",
            ],
            bo,
        )
        .await;
    let (data, _) = server.data(&cookie).await;
    assert_eq!(data["rooms"][0]["narrator"], true);
    assert_eq!(data["rooms"][0]["notes"], json!([]));
    let (data, _) = server.data(&theirs).await;
    assert_eq!(data["rooms"][0]["narrator"], true);
    assert_eq!(data["rooms"][0]["notes"][0]["words"], "A note in room-one");
}

#[tokio::test]
async fn a_download_needs_the_account_signed_in() {
    let server = Server::start().await;
    let (status, _, text) = server.download(None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(text.contains("signed-out"), "{text}");
}

#[tokio::test]
async fn deleting_an_account_deletes_the_notes_it_wrote_and_no_others() {
    let server = Server::start().await;
    let (nia, _) = server.account("nia@example.org").await;
    let (cai, _) = server.account("cai@example.org").await;
    server.room("nias-room", nia).await;
    server.room("cais-room", cai).await;
    // Nia plays in Cai's room, whose notes are Cai's.
    server
        .run(
            &[
                "UPDATE room_people SET account = $2
                 WHERE tenant = $1 AND room = 'cais-room' AND person = 1",
                "UPDATE accounts SET deletion_due = now() + interval '1 day'
                 WHERE tenant = $1 AND id = $2",
            ],
            nia,
        )
        .await;
    let sweep = || accounts::sweep(&server.state.db, &server.state.tenant.id);
    sweep().await.unwrap();
    assert_eq!(
        server.notes().await,
        ["A note in cais-room", "A note in nias-room"],
        "not until the wait is over"
    );
    server
        .run(
            &["UPDATE accounts SET deletion_due = now() WHERE tenant = $1 AND id = $2"],
            nia,
        )
        .await;
    assert_eq!(sweep().await.unwrap().accounts, 1);
    assert_eq!(server.notes().await, ["A note in cais-room"]);
}

/// Every column that names an account. A new one fails this test until someone has decided whether
/// what it holds belongs in the download (`src/account/store/data.rs`) and what deleting the
/// account does to it.
#[tokio::test]
async fn everything_kept_about_an_account_has_been_considered() {
    let server = Server::start().await;
    let found: Vec<String> = sqlx::query_scalar(
        "SELECT c.conrelid::regclass::text || '.' || a.attname
         FROM pg_constraint AS c
         JOIN pg_attribute AS a ON a.attrelid = c.conrelid AND a.attnum = ANY(c.conkey)
         WHERE c.contype = 'f' AND c.confrelid = 'accounts'::regclass AND a.attname <> 'tenant'
         ORDER BY 1",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    assert_eq!(
        found,
        [
            "account_methods.account",
            // The setups they keep.
            "account_setups.account",
            // The older age they asked for.
            "age_requests.account",
            // Whether they decided someone's appeal, which is the instance's record.
            "appeals.decided_by",
            // Who blocked them, which they're never told.
            "blocks.blocked",
            "blocks.blocker",
            // What they wrote to others outside games.
            "conversations.account",
            "conversations.other",
            // An address waiting to be added. It's gone within the hour.
            "email_challenges.account",
            // The spaces whose games they follow. Who follows them is never told.
            "follows.account",
            "follows.person",
            // Their friends, those they asked and those who asked them.
            "friends.account",
            // Who has them as a friend, which is the same thing the other way.
            "friends.friend",
            // The listed games they came to or didn't.
            "game_records.account",
            // The listed games they run that repeat.
            "game_series.made_by",
            // Their role in the team.
            "instance_team.account",
            // How many, both ways. Not who.
            "kudos.given_by",
            "kudos.given_to",
            // Their seats in listed games.
            "listing_seats.account",
            "listing_templates.account",
            // The games they listed.
            "listings.made_by",
            // What a space's moderators noted about them, which is private, and what they noted as one.
            "member_notes.about",
            "member_notes.writer",
            // What they did as a moderator, which is the instance's record.
            "moderation_actions.given_by",
            // Except private notes.
            "moderation_actions.subject",
            // What they were told of their games.
            "news.account",
            "news.friend",
            // Which of it they want by email.
            "news_choices.account",
            // Whether their packs wait.
            "pack_publishers.account",
            // Their profile, and the names they had before.
            "past_names.account",
            // What they wrote about games they ran.
            "past_notes.account",
            // The games it played or ran.
            "past_seats.account",
            // Its photos.
            "photos.account",
            "profiles.account",
            // The setups they published, which stay when they go.
            "published_setups.account",
            // What they last waited to play, for a day.
            "quick_play.account",
            // Whom they let reach them.
            "reach.account",
            // How many are left.
            "recovery_codes.account",
            // That they told someone outside about a case, which is the instance's record.
            "referrals.recorded_by",
            // The games they're a regular in.
            "regulars.account",
            // Only that they were in the room, which the report itself says to nobody.
            "report_present.account",
            "reports.claimed_by",
            "reports.reporter",
            // A report about them, which they're never told.
            "reports.subject",
            // What they wrote in rooms' chat.
            "room_messages.account",
            "room_people.account",
            // The searches they saved.
            "saved_searches.account",
            // Being in a space or a group, and their roles there, with those the space made.
            "scope_members.account",
            // Their personal space, which holds nothing of its own.
            "scopes.account",
            "sessions.account",
            // The setups in the directory they've played, and which they like.
            "setup_players.account",
            // The packs they asked an operator for, which stay asked for.
            "space_pack_requests.asked_by",
            // The packs they added for spaces, which stay when they go.
            "space_packs.added_by",
            // The setups they shared in spaces, which stay too.
            "space_setups.shared_by",
            // How many they played with lately. Not who.
            "tablemates.account",
            "tablemates.mate",
            // What they wrote as a space's moderator, and the threads its moderators have with them.
            "team_messages.writer",
            "team_threads.account",
            // How the games they listed from a template went.
            "template_games.account",
            // When they were last vetted.
            "vetted.account",
        ]
    );
}
