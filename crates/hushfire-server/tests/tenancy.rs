//! Tenants kept apart in Postgres (ADR 0027), against a real Postgres started in a container
//! (Docker must be running): every table carries the tenant in its keys and has a row-level
//! security policy, two tenants run side by side without seeing each other, a query with no
//! tenant sees nothing, and the server's login can't get past the policies.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use hushfire_board::SetupChanges;
use hushfire_board::Wish;
use hushfire_server::account;
use hushfire_server::db::{self, SHARED_TABLES, TENANT_TABLES};
use hushfire_server::retention::{Keeping, sweep};
use hushfire_server::room::identity::{KeyHash, RoomId};
use hushfire_server::room::protocol::{Introduction, PersonId};
use hushfire_server::room::store::{Belongs, Games, Member, Part, Store};
use hushfire_server::safety::{Age, AgeBand, AgeGiven, Audience};
use hushfire_server::tenant::TenantId;
use sqlx::{AssertSqlSafe, PgPool};

use common::{Database, database};

/// A database, migrated, with the server's pool and the owner's.
async fn migrated() -> (Database, PgPool, PgPool) {
    let database = database().await;
    hushfire_server::migrate_database(&database.config)
        .await
        .unwrap();
    let server = db::connect_lazy(&database.config.database).unwrap();
    let owner = database.owner().await;
    (database, server, owner)
}

fn tenant(id: &str) -> TenantId {
    id.parse().unwrap()
}

fn narrator(name: &str) -> Member {
    Member {
        id: PersonId(0),
        key: KeyHash(vec![1, 2, 3]),
        intro: Introduction {
            name: name.to_owned(),
            pronouns: None,
        },
        picture: None,
        photo: None,
        age: Age {
            band: AgeBand::Adult,
            given: AgeGiven::Declared,
        },
        country: None,
        part: Part::Lead,
        account: None,
        wish: Wish::default(),
    }
}

/// Opens a room in a tenant, with its Narrator.
async fn open(pool: &PgPool, tenant: &TenantId, room: &RoomId, name: &str) -> Store {
    let store = Store::new(pool.clone(), tenant.clone(), room.clone());
    store
        .create(
            Belongs::default(),
            Audience::AdultsOnly,
            &Games {
                plays: "werewolf",
                pack: None,
                modifiers: BTreeSet::new(),
                changes: SetupChanges::default(),
                spread_teams: false,
                without: BTreeSet::new(),
            },
            &narrator(name),
            None,
        )
        .await
        .unwrap();
    store
}

/// A game, a batch and a note in a room, written by the owner, as a game would leave them, and an
/// account with a way in, a session, an email code, a recovery code and a passkey. That account
/// has blocked another, which it has reported, and a moderator has acted.
async fn play(owner: &PgPool, tenant: &TenantId, room: &RoomId) {
    let rows = format!(
        "INSERT INTO room_games (tenant, room, game, header) VALUES ('{t}', '{r}', 1, '{{}}');
         INSERT INTO room_batches (tenant, room, game, batch, body, accepted_at)
             VALUES ('{t}', '{r}', 1, 0, '{{}}', 0);
         INSERT INTO room_texts (tenant, room, game, id, words, written_at, batch)
             VALUES ('{t}', '{r}', 1, 7, 'words', 0, 0);
         INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
             VALUES ('{t}', '{a}', 1990, 1, '18+', 'declared');
         INSERT INTO room_messages (tenant, id, room, person, words, account)
             VALUES ('{t}', '{a}', '{r}', 1, 'words', '{a}');
         INSERT INTO room_reactions (tenant, message, person, reaction)
             VALUES ('{t}', '{a}', 2, 'agree');
         INSERT INTO account_methods (tenant, id, account, kind, subject)
             VALUES ('{t}', '{a}', '{a}', 'email', 'same@example.org');
         INSERT INTO sessions (tenant, token_hash, id, account, expires_at, device)
             VALUES ('{t}', '\\x01', '{a}', '{a}', now() + interval '1 day', 'phone');
         INSERT INTO email_challenges (tenant, id, secret_hash, address, expires_at, tries_left)
             VALUES ('{t}', '{a}', '\\x02', 'same@example.org', now() + interval '1 hour', 5);
         INSERT INTO recovery_codes (tenant, account, code_hash)
             VALUES ('{t}', '{a}', '\\x03');
         INSERT INTO passkeys (tenant, method, credential, name)
             VALUES ('{t}', '{a}', '{{}}', 'Phone');
         INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
             VALUES ('{t}', '{b}', 1990, 1, '18+', 'declared');
         INSERT INTO blocks (tenant, blocker, blocked) VALUES ('{t}', '{a}', '{b}');
         INSERT INTO kudos (tenant, given_to, given_by, kind) VALUES ('{t}', '{a}', '{b}', 'welcoming');
         INSERT INTO friends (tenant, account, friend, known_as, state) VALUES ('{t}', '{a}', '{b}', 'Bo', 'asked');
         INSERT INTO tablemates (tenant, account, mate, known_as) VALUES ('{t}', '{a}', '{b}', 'Bo');
         INSERT INTO reach (tenant, account, messages, requests, status, friends) VALUES ('{t}', '{a}', 'nobody', 'nobody', 'nobody', 'nobody');
         INSERT INTO conversations (tenant, id, account, other, known_as, began) VALUES ('{t}', '{a}', '{a}', '{b}', 'Bo', true);
         INSERT INTO direct_messages (tenant, conversation, writer, words) VALUES ('{t}', '{a}', '{a}', 'words');
         INSERT INTO reports (tenant, id, level, reporter_kind, reporter, about, subject,
                              category, words, evidence)
             VALUES ('{t}', '{a}', 'instance', 'account', '{a}', 'person', '{b}', 'abuse',
                     'words', '{{}}');
         INSERT INTO moderation_actions (tenant, id, report, level, kind, subject, given_by_kind,
                                         reason)
             VALUES ('{t}', '{a}', '{a}', 'instance', 'warning', '{b}', 'system', 'words');
         INSERT INTO instance_team (tenant, account, role) VALUES ('{t}', '{a}', 'moderator');
         INSERT INTO report_present (tenant, report, account) VALUES ('{t}', '{a}', '{b}');
         INSERT INTO appeals (tenant, action, words) VALUES ('{t}', '{a}', 'words');
         INSERT INTO audit_log (tenant, level, actor_kind, action, target)
             VALUES ('{t}', 'instance', 'system', 'action-taken', '{b}');
         INSERT INTO audit_log_cleared (tenant, entry, at, digest, fingerprint)
             VALUES ('{t}', 2, now(), '\\x04', '\\x05');
         INSERT INTO safety_settings (tenant, version, settings, from_file)
             VALUES ('{t}', 1, '{{}}', true);
         INSERT INTO allowed_names (tenant, key) VALUES ('{t}', 'word');
         UPDATE reports SET legal_hold = true WHERE tenant = '{t}';
         INSERT INTO referrals (tenant, id, report, authority, referred_at)
             VALUES ('{t}', '{a}', '{a}', 'police', now());
         INSERT INTO instance_setup (tenant) VALUES ('{t}') ON CONFLICT DO NOTHING;
         INSERT INTO setup_codes (tenant, code_hash) VALUES ('{t}', '\\x06');
         INSERT INTO games_off (tenant, game) VALUES ('{t}', 'low-tide');
         INSERT INTO packs (tenant, fingerprint, document)
             VALUES ('{t}', 'sha256:' || encode(sha256('words'), 'hex'), 'words');
         INSERT INTO installed_packs (tenant, pack, fingerprint)
             SELECT tenant, 'lantern', fingerprint FROM packs WHERE tenant = '{t}';
         INSERT INTO pack_art (tenant, fingerprint, name, media_type, bytes)
             SELECT tenant, fingerprint, 'seer.svg', 'image/svg+xml', '\\x07' FROM packs WHERE tenant = '{t}';
         INSERT INTO notices (tenant, kind, words) VALUES ('{t}', 'announcement', 'words');
         INSERT INTO profiles (tenant, account, name) VALUES ('{t}', '{a}', 'Ana');
         INSERT INTO past_names (tenant, account, name) VALUES ('{t}', '{a}', 'Anna');
         INSERT INTO photos (tenant, id, account, jpeg, digest)
             VALUES ('{t}', '{a}', '{a}', '\\xff', sha256('\\xff'));
         INSERT INTO report_photos (tenant, report, jpeg, digest)
             VALUES ('{t}', '{a}', '\\xff', sha256('\\xff'));
         INSERT INTO taken_photos (tenant, digest, action)
             VALUES ('{t}', sha256('\\xff'), '{a}');
         INSERT INTO taken_packs (tenant, fingerprint, action)
             VALUES ('{t}', 'sha256:taken', '{a}');
         INSERT INTO safeguarding (tenant, waived) VALUES ('{t}', true);
         INSERT INTO pack_publishers (tenant, account) VALUES ('{t}', '{a}');
         INSERT INTO vetted (tenant, account, checked_on)
             VALUES ('{t}', '{a}', '2026-01-31');
         INSERT INTO country_settings (tenant, version, countries) VALUES ('{t}', 1, '{{}}');
         INSERT INTO statement_words (tenant, language, kind, rule, words)
             VALUES ('{t}', 'en', '', 'abuse', 'words');
         INSERT INTO transparency_counts (tenant, month, counted, name, result, amount)
             VALUES ('{t}', '2026-01-01', 'report', 'abuse', 'action', 1);
         INSERT INTO age_requests (tenant, account, born_year, born_month)
             VALUES ('{t}', '{a}', 1990, 5);",
        t = tenant.as_str(),
        r = room.as_str(),
        // The same account id, address and secrets in each tenant, as can happen once there are
        // many: every key includes the tenant.
        a = PLAYER,
        b = "00000000-0000-4000-8000-000000000008",
    );
    let rows = rows + club(tenant).as_str();
    sqlx::raw_sql(AssertSqlSafe(rows))
        .execute(owner)
        .await
        .unwrap();
}

/// The account [`play`] makes.
const PLAYER: &str = "00000000-0000-4000-8000-000000000007";

/// The SQL that makes a space that account owns, with a row of everything a space has.
fn club(tenant: &TenantId) -> String {
    format!(
        "INSERT INTO scopes (tenant, id, kind, name) VALUES ('{t}', '{a}', 'space', 'Club');
         INSERT INTO scope_members (tenant, scope, account, kind, name, name_key)
             VALUES ('{t}', '{a}', '{a}', 'space', 'Ana', 'ana');
         INSERT INTO scope_roles (tenant, scope, account, role)
             VALUES ('{t}', '{a}', '{a}', 'owner');
         INSERT INTO custom_roles (tenant, id, scope, name, name_key, can)
             VALUES ('{t}', '{a}', '{a}', 'Helper', 'helper', '{{run-games}}');
         INSERT INTO custom_role_holders (tenant, scope, account, role)
             VALUES ('{t}', '{a}', '{a}', '{a}');
         INSERT INTO role_names (tenant, scope, role, name, name_key)
             VALUES ('{t}', '{a}', 'narrator', 'Host', 'host');
         INSERT INTO space_packs (tenant, scope, pack, fingerprint)
             SELECT tenant, '{a}', 'lantern', fingerprint FROM packs WHERE tenant = '{t}';
         INSERT INTO space_pack_requests (tenant, scope, pack, fingerprint)
             SELECT tenant, '{a}', 'lantern', fingerprint FROM packs WHERE tenant = '{t}';
         INSERT INTO account_setups (tenant, account, name, game, modifiers, changes)
             VALUES ('{t}', '{a}', 'No seer', 'werewolf', '{{}}', '{{}}');
         INSERT INTO published_setups (tenant, account, name, game, modifiers, changes, played)
             VALUES ('{t}', '{a}', 'No seer', 'werewolf', '{{}}', '{{}}', 'x');
         INSERT INTO setup_plays (tenant, played, game) VALUES ('{t}', 'x', 'werewolf');
         INSERT INTO setup_players (tenant, played, account) VALUES ('{t}', 'x', '{a}');
         INSERT INTO leagues (tenant, scope, name) VALUES ('{t}', '{a}', 'Winter');
         INSERT INTO league_players (tenant, league, account, scope)
             SELECT tenant, id, '{a}', scope FROM leagues WHERE tenant = '{t}';
         INSERT INTO league_results (tenant, league, account, room, game, season, won)
             SELECT tenant, id, '{a}', 'r', 1, 1, true FROM leagues WHERE tenant = '{t}';
         INSERT INTO past_games (tenant, room, number, game, modifiers, players, narrated, sides, drawn, started_at, ended_at)
             VALUES ('{t}', 'r', 1, 'werewolf', '{{}}', 5, true, '{{}}', false, now(), now());
         INSERT INTO past_seats (tenant, past, account, ran, won)
             SELECT tenant, id, '{a}', false, true FROM past_games WHERE tenant = '{t}';
         INSERT INTO past_logs (tenant, past, log) SELECT tenant, id, '{{}}' FROM past_games WHERE tenant = '{t}';
         INSERT INTO past_notes (tenant, past, account, words)
             SELECT tenant, id, '{a}', 'Well played.' FROM past_games WHERE tenant = '{t}';
         INSERT INTO discord_tables (tenant, room, guild, guild_name, category) VALUES ('{t}', 'r', '1', 'Owls', '2');
         INSERT INTO discord_mutes (tenant, guild, member, room) VALUES ('{t}', '1', '3', 'r');
         INSERT INTO discord_boards (tenant, scope, guild, guild_name, channel, channel_name)
             VALUES ('{t}', '{a}', '1', 'Owls', '4', 'games');
         INSERT INTO discord_role_sources (tenant, scope, guild, guild_name) VALUES ('{t}', '{a}', '1', 'Owls');
         INSERT INTO discord_role_pairs (tenant, scope, role, discord_role, discord_name)
             VALUES ('{t}', '{a}', 'narrator', '6', 'Hosts');
         INSERT INTO discord_role_followers (tenant, scope, account) VALUES ('{t}', '{a}', '{a}');
         INSERT INTO discord_roles_given (tenant, scope, account, role) VALUES ('{t}', '{a}', '{a}', 'narrator');
         INSERT INTO discord_posts (tenant, listing, channel, message, said) VALUES ('{t}', '{a}', '4', '5', 'A game');
         INSERT INTO turnouts (tenant, listing, scope, starts_at, came, gave_up, absent)
         SELECT tenant, gen_random_uuid(), id, now(), 1, 0, 0 FROM scopes WHERE tenant = '{t}' AND kind = 'space' LIMIT 1;
         INSERT INTO listings (tenant, scope, made_by, starts_at, says)
             VALUES ('{t}', '{a}', '{a}', now(), '{{}}');
         INSERT INTO game_series (tenant, scope, made_by, weeks, starts, zone, says)
             VALUES ('{t}', '{a}', '{a}', 1, now(), 'UTC', '{{}}');
         INSERT INTO listing_templates (tenant, account, name, says) VALUES ('{t}', '{a}', 'Tuesdays', '{{}}');
         INSERT INTO template_games (tenant, listing, account, template, starts_at, seats, taken, came, gave_up, absent)
             SELECT tenant, id, account, id, now(), 8, 1, 1, 0, 0 FROM listing_templates WHERE tenant = '{t}';
         INSERT INTO regulars (tenant, series, account, called)
             SELECT tenant, id, '{a}', 'Bo' FROM game_series WHERE tenant = '{t}';
         INSERT INTO hosts (tenant, scope, account, about, links)
             VALUES ('{t}', '{a}', '{a}', 'I run games.', '{{}}');
         INSERT INTO listing_seats (tenant, listing, account, state, called)
             SELECT tenant, id, '{a}', 'playing', 'Bo' FROM listings WHERE tenant = '{t}';
         INSERT INTO team_threads (tenant, scope, account) VALUES ('{t}', '{a}', '{a}');
         INSERT INTO member_notes (tenant, scope, about, writer, words)
             SELECT tenant, '{a}', '{a}', id, 'Kind.' FROM accounts WHERE tenant = '{t}' AND id <> '{a}';
         INSERT INTO team_messages (tenant, thread, writer, from_team, words)
             SELECT tenant, id, '{a}', true, 'Hello' FROM team_threads WHERE tenant = '{t}';
         INSERT INTO news (tenant, account, kind, listing)
             SELECT tenant, '{a}', 'accepted', id FROM listings WHERE tenant = '{t}';
         INSERT INTO follows (tenant, account, space) VALUES ('{t}', '{a}', '{a}');
         INSERT INTO news_choices (tenant, account, paces, zone, stop_key) VALUES ('{t}', '{a}', '{{}}', 'UTC', 'x');
         INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
             VALUES ('{t}', '{a}', '{a}', 'werewolf', now(), 'came');
         INSERT INTO quick_play (tenant, account, game, audience, language)
             VALUES ('{t}', '{a}', 'werewolf', 'mixed', 'en');
         INSERT INTO saved_searches (tenant, account, name, wanted, utc_offset)
             VALUES ('{t}', '{a}', 'Weekends', '{{}}', 0);
         INSERT INTO space_setups (tenant, scope, name, game, modifiers, changes)
             VALUES ('{t}', '{a}', 'No seer', 'werewolf', '{{}}', '{{}}');
         INSERT INTO scope_settings (tenant, scope, version, safety)
             VALUES ('{t}', '{a}', 1, '{{}}');",
        t = tenant.as_str(),
        a = PLAYER,
    )
}

/// How many rows of each tenant table a tenant's transaction sees.
async fn seen(pool: &PgPool, tenant: &TenantId) -> BTreeMap<&'static str, i64> {
    let mut tx = db::begin(pool, tenant).await.unwrap();
    let mut counts = BTreeMap::new();
    for table in TENANT_TABLES {
        let count = format!("SELECT count(*) FROM {table}");
        let n: i64 = sqlx::query_scalar(AssertSqlSafe(count))
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        counts.insert(*table, n);
    }
    tx.commit().await.unwrap();
    counts
}

/// What [`seen`] finds once [`play`] has run, but for the tables whose count is given.
fn played(but: &[(&'static str, i64)]) -> BTreeMap<&'static str, i64> {
    let mut counts: BTreeMap<_, _> = TENANT_TABLES.iter().map(|table| (*table, 1)).collect();
    counts.insert("accounts", 2);
    // One, and a personal space for each account.
    counts.insert("scopes", 3);
    counts.extend(but.iter().copied());
    counts
}

/// The same for the tables of games that are over.
fn allowed_in_history(table: &str) -> (&'static [&'static str], &'static [&'static str]) {
    let changes: &[&str] = match table {
        "past_logs" => &["link"],
        "past_seats" => &["account"],
        "past_notes" => &["hidden_by", "words", "written_at"],
        _ => &[],
    };
    (&["DELETE", "INSERT", "SELECT"], changes)
}

/// What the server may do with what someone chose to be sent.
fn allowed_in_news_choices() -> (&'static [&'static str], &'static [&'static str]) {
    (
        &["DELETE", "INSERT", "SELECT"],
        &[
            "mailed_at",
            "paces",
            "quiet_from",
            "quiet_until",
            "refused",
            "since",
            "way",
            "zone",
        ],
    )
}

/// The same for the tables of games that strangers can find.
fn allowed_in_directory(table: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match table {
        "listings" => (
            &["DELETE", "INSERT", "SELECT"],
            &[
                "address",
                "announced_at",
                "answer_by",
                "featured_at",
                "hidden_by",
                "invite",
                "says",
                "series",
                "starts_at",
            ],
        ),
        "listing_templates" => (
            &["DELETE", "INSERT", "SELECT"],
            &["hidden_by", "kept_at", "says", "weeks"],
        ),
        "game_series" => (
            &["DELETE", "INSERT", "SELECT"],
            &[
                "address",
                "hidden_by",
                "says",
                "session",
                "starts",
                "stuck",
                "stuck_since",
                "tried_at",
            ],
        ),
        "listing_seats" => (
            &["DELETE", "INSERT", "SELECT"],
            &[
                "absence",
                "answers",
                "came_at",
                "coming_at",
                "given_at",
                "note",
                "offered_until",
                "standby",
                "state",
                "waits_from",
            ],
        ),
        "quick_play" => (
            &["DELETE", "INSERT", "SELECT"],
            &[
                "audience",
                "game",
                "language",
                "matched_at",
                "party",
                "seen_at",
                "since",
            ],
        ),
        "game_records" => (&["DELETE", "INSERT", "SELECT"], &["became", "starts_at"]),
        "follows" | "regulars" | "member_notes" => (&["DELETE", "INSERT", "SELECT"], &[]),
        "friends" => (&["DELETE", "INSERT", "SELECT"], &["since", "state"]),
        "conversations" => (
            &["DELETE", "INSERT", "SELECT"],
            &["cleared_to", "read_to", "waiting"],
        ),
        "direct_messages" | "team_messages" => (&["DELETE", "INSERT", "SELECT"], &["removed"]),
        "team_threads" => (
            &["DELETE", "INSERT", "SELECT"],
            &["read_to", "team_read_to"],
        ),
        "hosts" => (
            &["DELETE", "INSERT", "SELECT"],
            &["about", "hidden_by", "links"],
        ),
        "reach" => (
            &["DELETE", "INSERT", "SELECT"],
            &["friends", "messages", "requests", "status"],
        ),
        "tablemates" => (&["DELETE", "INSERT", "SELECT"], &["known_as", "played_at"]),
        "saved_searches" => (
            &["DELETE", "INSERT", "SELECT"],
            &["link_hash", "seen_at", "tells"],
        ),
        "news" => (
            &["DELETE", "INSERT", "SELECT"],
            &["at", "id", "mailed_at", "seen_at", "title"],
        ),
        _ => panic!("{table} isn't one of the directory's"),
    }
}

/// The same for spaces and groups.
fn allowed_in_scopes() -> (&'static [&'static str], &'static [&'static str]) {
    (
        &["DELETE", "INSERT", "SELECT"],
        &[
            "in_feed",
            "invite",
            "joining",
            "keep_chat_days",
            "keep_games_days",
            "late_hours",
            "lists_games",
            "name",
            "recaps",
        ],
    )
}

/// What the server may do to a whole table, and the columns it may change where it can't change
/// every one. Records of safety can't be rewritten or deleted (safety.md sections 4, 5 and 8).
fn allowed(table: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match table {
        "allowed_names"
        | "blocks"
        | "custom_role_holders"
        | "discord_role_pairs"
        | "discord_roles_given"
        | "role_names"
        | "room_reactions"
        | "games_off"
        | "kudos"
        | "league_players"
        | "notices"
        | "pack_publishers"
        | "past_names"
        | "photos"
        | "scope_roles"
        | "setup_codes"
        | "taken_packs"
        | "taken_photos" => (&["DELETE", "INSERT", "SELECT"], &[]),
        "reports" => (
            &["INSERT", "SELECT"],
            &[
                "claimed_at",
                "claimed_by",
                "closed_at",
                "legal_hold",
                "level",
                "outcome",
                "scope",
                "status",
                "told",
            ],
        ),
        "moderation_actions" => (&["INSERT", "SELECT"], &["lifted_at", "seen_at"]),
        // What someone wrote can be taken down, and changed only along with what it said before,
        // which a trigger sees to (ADR 0087, tests/chat.rs).
        "room_messages" => (
            &["DELETE", "INSERT", "SELECT"],
            &["account", "earlier_words", "removed", "words"],
        ),
        "appeals" => (
            &["INSERT", "SELECT"],
            &[
                "decided_at",
                "decided_by",
                "level",
                "outcome",
                "reason",
                "scope",
            ],
        ),
        // It may add an entry too, but not say which number, time or fingerprint it has: see
        // tests/audit_log.rs.
        "audit_log" | "audit_log_cleared" | "held_accounts" | "instance_team" => (&["SELECT"], &[]),
        "instance_setup"
        | "pack_art"
        | "referrals"
        | "report_photos"
        | "report_present"
        | "country_settings"
        | "transparency_counts"
        | "safety_settings"
        | "scope_settings" => (&["INSERT", "SELECT"], &[]),
        "packs" => (&["DELETE", "INSERT", "SELECT"], &["unused_since"]),
        "installed_packs" => (&["DELETE", "INSERT", "SELECT"], &["fingerprint"]),
        "space_packs" => (
            &["DELETE", "INSERT", "SELECT"],
            &["added_by", "asked_at", "fingerprint", "refused_because"],
        ),
        "space_pack_requests" => (
            &["DELETE", "INSERT", "SELECT"],
            &["asked_at", "asked_by", "fingerprint", "refused_because"],
        ),
        "setup_plays" => (&["DELETE", "INSERT", "SELECT"], &["times"]),
        "setup_players" => (&["DELETE", "INSERT", "SELECT"], &["liked"]),
        "leagues" => (&["DELETE", "INSERT", "SELECT"], &["season"]),
        "league_results" => (&["DELETE", "INSERT", "SELECT"], &["won"]),
        "past_games" | "past_logs" | "past_notes" | "past_seats" | "template_games"
        | "turnouts" => allowed_in_history(table),
        "published_setups" => (&["DELETE", "INSERT", "SELECT"], &["hidden_by"]),
        "space_setups" => (
            &["DELETE", "INSERT", "SELECT"],
            &["changes", "game", "modifiers"],
        ),
        "scopes" => allowed_in_scopes(),
        "listings" | "listing_seats" | "game_records" | "follows" | "friends" | "conversations"
        | "reach" | "hosts" | "direct_messages" | "news" | "tablemates" | "quick_play"
        | "saved_searches" | "game_series" | "regulars" | "listing_templates" | "team_threads"
        | "team_messages" | "member_notes" => allowed_in_directory(table),
        "news_choices" => allowed_in_news_choices(),
        "safeguarding" => (&["INSERT", "SELECT", "UPDATE"], &[]),
        "scope_members" => (&["DELETE", "INSERT", "SELECT"], &["name", "name_key"]),
        "discord_role_followers" => (&["DELETE", "INSERT", "SELECT"], &["checked_at"]),
        "custom_roles" => (
            &["DELETE", "INSERT", "SELECT"],
            &["can", "name", "name_key"],
        ),
        _ => (&["DELETE", "INSERT", "SELECT", "UPDATE"], &[]),
    }
}

/// How a key or a reference can start, so that it starts with the tenant.
const KEYS: [&str; 5] = [
    "PRIMARY KEY (tenant,",
    "PRIMARY KEY (tenant)",
    "FOREIGN KEY (tenant,",
    "UNIQUE (tenant,",
    "UNIQUE NULLS NOT DISTINCT (tenant,",
];

#[tokio::test]
async fn every_table_belongs_to_a_tenant_and_is_guarded_or_is_shared() {
    let (_database, _server, owner) = migrated().await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public' ORDER BY 1",
    )
    .fetch_all(&owner)
    .await
    .unwrap();
    for table in &tables {
        assert!(
            TENANT_TABLES.contains(&table.as_str()) || SHARED_TABLES.contains(&table.as_str()),
            "`{table}` is neither a tenant table nor shared: give it `tenant`, its keys, its \
             policy and its grant, and add it to db::TENANT_TABLES"
        );
    }
    for table in TENANT_TABLES {
        assert!(tables.iter().any(|t| t == table), "`{table}` is missing");

        let (rls, forced): (bool, bool) = sqlx::query_as(
            "SELECT relrowsecurity, relforcerowsecurity FROM pg_class
             WHERE oid = ('public.' || $1)::regclass",
        )
        .bind(table)
        .fetch_one(&owner)
        .await
        .unwrap();
        assert!(rls && forced, "`{table}` has no forced row-level security");

        let policies: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT cmd::text, coalesce(qual, ''), coalesce(with_check, '') FROM pg_policies
             WHERE schemaname = 'public' AND tablename = $1",
        )
        .bind(table)
        .fetch_all(&owner)
        .await
        .unwrap();
        let guard = "(tenant = current_setting('hushfire.tenant'::text, true))";
        assert_eq!(
            policies,
            [("ALL".to_owned(), guard.to_owned(), guard.to_owned())],
            "`{table}`'s policy"
        );

        let not_null: bool = sqlx::query_scalar(
            "SELECT attnotnull FROM pg_attribute
             WHERE attrelid = ('public.' || $1)::regclass AND attname = 'tenant'",
        )
        .bind(table)
        .fetch_one(&owner)
        .await
        .unwrap();
        assert!(not_null, "`{table}`.tenant can be null");

        // The primary key, and every reference, starts with the tenant.
        let keys: Vec<(String, String)> = sqlx::query_as(
            "SELECT contype::text, pg_get_constraintdef(oid) FROM pg_constraint
             WHERE conrelid = ('public.' || $1)::regclass AND contype IN ('p', 'f', 'u')",
        )
        .bind(table)
        .fetch_all(&owner)
        .await
        .unwrap();
        assert!(
            keys.iter().any(|(kind, _)| kind == "p"),
            "`{table}` has no key"
        );
        for (_, definition) in &keys {
            assert!(
                KEYS.iter().any(|s| definition.starts_with(s)),
                "`{table}`: {definition}"
            );
            if let Some((_, target)) = definition.split_once("REFERENCES ") {
                assert!(target.contains("(tenant,"), "`{table}`: {definition}");
            }
        }

        // The server may do what the table needs, and nothing more.
        let (whole, columns) = allowed(table);
        let privileges: Vec<String> = sqlx::query_scalar(
            "SELECT privilege_type::text FROM information_schema.role_table_grants
             WHERE grantee = $1 AND table_name = $2 ORDER BY 1",
        )
        .bind(db::SERVER_ROLE)
        .bind(table)
        .fetch_all(&owner)
        .await
        .unwrap();
        assert_eq!(privileges, whole, "`{table}`");
        if !whole.contains(&"UPDATE") {
            let changes: Vec<String> = sqlx::query_scalar(
                "SELECT column_name::text FROM information_schema.role_column_grants
                 WHERE grantee = $1 AND table_name = $2 AND privilege_type = 'UPDATE'
                 ORDER BY column_name::text COLLATE \"C\"",
            )
            .bind(db::SERVER_ROLE)
            .bind(table)
            .fetch_all(&owner)
            .await
            .unwrap();
            assert_eq!(changes, columns, "`{table}`'s columns");
        }
    }
}

/// The tables that keep something once everyone in a tenant has gone.
const KEPT: &[&str] = &[
    "reports",
    "moderation_actions",
    "appeals",
    "audit_log",
    "audit_log_cleared",
    "safety_settings",
    "country_settings",
    "statement_words",
    "transparency_counts",
    "allowed_names",
    "held_accounts",
    "referrals",
    "instance_setup",
    "setup_codes",
    "games_off",
    "notices",
    "packs",
    "installed_packs",
    "pack_art",
    "space_packs",
    "space_pack_requests",
    "space_setups",
    "published_setups",
    "setup_plays",
    "leagues",
    // A space keeps how many came to its games, and not who.
    "turnouts",
    // A space outlives whoever made it. Their personal spaces and their places in others go.
    "scopes",
    "scope_settings",
    "custom_roles",
    "role_names",
    // What the operator says about looking after young people.
    "safeguarding",
    // A photo that was reported is evidence, and one that was taken down stays down.
    "report_photos",
    "taken_photos",
    // So does a pack.
    "taken_packs",
    // The channels our bot has yet to delete on Discord, and those it has yet to unmute.
    "discord_tables",
    "discord_mutes",
    // A space's channel for its games, the posts our bot has yet to take down there, and what its roles follow.
    "discord_boards",
    "discord_role_sources",
    "discord_role_pairs",
    "discord_posts",
];

#[tokio::test]
async fn two_tenants_side_by_side_never_see_each_others_rooms() {
    let (_database, server, owner) = migrated().await;
    let (main, owls) = (tenant("main"), tenant("night-owls"));
    // The same room id in both, as can happen once there are many.
    let room = RoomId::random().unwrap();
    let in_main = open(&server, &main, &room, "Ana").await;
    let in_owls = Store::new(server.clone(), owls.clone(), room.clone());
    assert!(in_main.exists().await.unwrap());
    assert!(!in_owls.exists().await.unwrap());
    assert!(in_owls.load().await.unwrap().is_none());

    let in_owls = open(&server, &owls, &room, "Bo").await;
    play(&owner, &main, &room).await;
    play(&owner, &owls, &room).await;
    let name = |store: Store| async move {
        let stored = store.load().await.unwrap().unwrap();
        stored.members[0].intro.name.clone()
    };
    assert_eq!(name(in_main.clone()).await, "Ana");
    assert_eq!(name(in_owls.clone()).await, "Bo");
    assert_eq!(seen(&server, &main).await, played(&[]));
    assert_eq!(seen(&server, &owls).await, played(&[]));

    // Writes stay in their tenant.
    in_main.remove(PersonId(0)).await.unwrap();
    assert_eq!(seen(&server, &main).await, played(&[("room_people", 0)]));
    assert_eq!(name(in_owls.clone()).await, "Bo");

    // So does the sweep: both rooms are old, and only the swept tenant's goes.
    sqlx::query("UPDATE rooms SET active_at = now() - interval '40 days'")
        .execute(&owner)
        .await
        .unwrap();
    let swept = sweep(&server, &owls, Keeping::default()).await.unwrap();
    assert_eq!(swept.rooms, 1);
    let no_rooms = [
        ("rooms", 0),
        ("room_people", 0),
        ("room_games", 0),
        ("room_batches", 0),
        ("room_texts", 0),
        ("room_messages", 0),
        ("room_reactions", 0),
    ];
    assert_eq!(seen(&server, &owls).await, played(&no_rooms));
    assert_eq!(seen(&server, &main).await, played(&[("room_people", 0)]));

    // And the accounts' sweep: both are due, and only the swept tenant's goes.
    sqlx::raw_sql(
        "UPDATE accounts SET deletion_due = now() - interval '1 day';
         UPDATE email_challenges SET expires_at = now() - interval '1 day'",
    )
    .execute(&owner)
    .await
    .unwrap();
    let swept = account::store::sweep(&server, &owls).await.unwrap();
    assert_eq!((swept.accounts, swept.challenges), (2, 1));
    // The records of safety outlive the accounts they're about. The settings, the names moderators
    // allowed, the games turned off and setting the instance up are nobody's.
    let left = TENANT_TABLES
        .iter()
        .map(|table| (*table, i64::from(KEPT.contains(table))));
    assert_eq!(seen(&server, &owls).await, left.collect());
    assert_eq!(seen(&server, &main).await, played(&[("room_people", 0)]));

    in_main.delete().await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
        .fetch_one(&owner)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_query_with_no_tenant_sees_nothing_and_writes_nothing() {
    let (database, server, owner) = migrated().await;
    let main = tenant("main");
    let room = RoomId::random().unwrap();
    open(&server, &main, &room, "Ana").await;
    play(&owner, &main, &room).await;

    // A plain query, outside any tenant's transaction.
    for table in TENANT_TABLES {
        let count = format!("SELECT count(*) FROM {table}");
        let n: i64 = sqlx::query_scalar(AssertSqlSafe(count))
            .fetch_one(&server)
            .await
            .unwrap();
        assert_eq!(n, 0, "`{table}` shows rows to a query with no tenant");
    }
    let deleted = sqlx::query("DELETE FROM rooms")
        .execute(&server)
        .await
        .unwrap();
    assert_eq!(deleted.rows_affected(), 0);
    let written =
        sqlx::query("INSERT INTO rooms (tenant, id, audience) VALUES ('main', 'x', 'mixed')")
            .execute(&server)
            .await;
    assert!(written.is_err(), "wrote a row with no tenant set");

    // A tenant's setting ends with its transaction, so the connection it used, back in the pool,
    // carries it to nobody.
    let mut one = database.config.database.clone();
    one.max_connections = 1;
    let single = db::connect_lazy(&one).unwrap();
    assert_eq!(seen(&single, &main).await, played(&[]));
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
        .fetch_one(&single)
        .await
        .unwrap();
    assert_eq!(after, 0);
}

#[tokio::test]
async fn a_pool_waits_for_a_connection_as_long_as_its_config_says() {
    let database = database().await;
    let mut config = database.config.database.clone();
    config.connection_wait = Duration::from_secs(45);
    let server = db::connect_lazy(&config).unwrap();
    let owner = db::connect_owner(&config).await.unwrap();
    for pool in [server, owner] {
        assert_eq!(pool.options().get_acquire_timeout(), config.connection_wait);
    }
}

#[tokio::test]
async fn a_room_in_one_tenant_cant_refer_to_another_tenants() {
    let (_database, server, owner) = migrated().await;
    let (main, owls) = (tenant("main"), tenant("night-owls"));
    let room = RoomId::random().unwrap();
    open(&server, &main, &room, "Ana").await;

    // Even the owner, whom the policies don't stop here, can't link across: the keys refuse it.
    let across = format!(
        "INSERT INTO room_people
         (tenant, room, person, key_hash, name, narrator, place, age_band, age_given)
         VALUES ('night-owls', '{}', 1, '\\x00', 'Bo', false, 1, '18+', 'declared')",
        room.as_str()
    );
    let refused = sqlx::query(AssertSqlSafe(across.clone()))
        .execute(&owner)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("foreign key"), "{refused}");

    // Nor can the server, in the other tenant's transaction.
    let mut tx = db::begin(&server, &owls).await.unwrap();
    assert!(
        sqlx::query(AssertSqlSafe(across))
            .execute(&mut *tx)
            .await
            .is_err()
    );
    drop(tx);

    // And a tenant's transaction can't write another tenant's rows.
    let mut tx = db::begin(&server, &owls).await.unwrap();
    let theirs =
        sqlx::query("INSERT INTO rooms (tenant, id, audience) VALUES ('main', 'y', 'mixed')")
            .execute(&mut *tx)
            .await
            .unwrap_err();
    assert!(
        theirs.to_string().contains("row-level security"),
        "{theirs}"
    );
}

#[tokio::test]
async fn the_servers_login_cant_get_past_the_policies() {
    let (database, server, _owner) = migrated().await;
    let main = tenant("main");

    for refused in [
        "ALTER TABLE rooms DISABLE ROW LEVEL SECURITY",
        "ALTER TABLE rooms NO FORCE ROW LEVEL SECURITY",
        "DROP POLICY tenant ON rooms",
        "CREATE TABLE elsewhere (tenant text)",
        "SET ROLE postgres",
    ] {
        let mut tx = db::begin(&server, &main).await.unwrap();
        let result = sqlx::raw_sql(AssertSqlSafe(refused))
            .execute(&mut *tx)
            .await;
        assert!(result.is_err(), "the server's login could: {refused}");
    }
    // Turning row security off makes a query fail rather than see everything.
    let mut tx = db::begin(&server, &main).await.unwrap();
    sqlx::query("SET LOCAL row_security = off")
        .execute(&mut *tx)
        .await
        .unwrap();
    let off = sqlx::query("SELECT count(*) FROM rooms")
        .execute(&mut *tx)
        .await;
    assert!(off.is_err(), "row_security = off showed rows");
    drop(tx);

    // A server configured to serve as the owner, a superuser, serves nothing, and says why.
    let mut as_owner = database.config.database.clone();
    as_owner.url = as_owner.migration_url.clone().unwrap();
    let pool = db::connect_lazy(&as_owner).unwrap();
    assert!(db::ping(&pool).await.is_err());
    let mut config = database.config.clone();
    config.database = as_owner;
    let error = hushfire_server::prepare(&config)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("row-level security"), "{error}");
    assert!(error.contains("superuser"), "{error}");

    // So does one that belongs to no role of the server's.
    let stranger = "CREATE ROLE hushfire_test_stranger LOGIN PASSWORD 'stranger'";
    let owner = database.owner().await;
    sqlx::raw_sql(stranger).execute(&owner).await.ok();
    let mut as_stranger = database.config.database.clone();
    as_stranger.url = hushfire_server::config::Secret::new(
        database
            .config
            .database
            .url
            .expose()
            .replace(common::SERVER_LOGIN, "hushfire_test_stranger")
            .replace("test-server-password", "stranger"),
    );
    let error = db::check_server_login(&as_stranger)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("does not belong to the hushfire_server role"),
        "{error}"
    );
    db::check_server_login(&database.config.database)
        .await
        .unwrap();
}

#[tokio::test]
async fn migrating_needs_the_owners_login() {
    let database = database().await;
    let mut config = database.config.clone();
    config.database.migration_url = None;
    let error = hushfire_server::migrate_database(&config)
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("DATABASE_MIGRATION_URL"),
        "{error}"
    );
    assert!(hushfire_server::prepare(&config).await.is_err());
}
