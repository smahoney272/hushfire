//! What a Narrator wrote about a game they ran ([ADR 0156](../../../../docs/adr/0156-sharing-a-recap.md)).
//!
//! Visibility: whoever can look back on the game sees them, unless there's a block between them and whoever wrote one. One
//! that a moderator hid is shown only to whoever wrote it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{RecapNote, WritesNote};
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::moderation::form::{self, Refused, ReportMade, ThingReport, may_report, refuse};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Someone, blocks};
use crate::names::Verdict;
use crate::room::identity::{showable, tidy};
use crate::room::protocol::ReportRefused;
use crate::safety::Audience;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};
use crate::tenant::TenantId;

/// The longest one, in characters.
const MOST: usize = 1000;

/// `POST /api/account/games/{game}/note`: writes or changes someone's own about a game they ran, or takes it out if it has
/// no words.
pub(super) async fn write(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(line): Path<Uuid>,
    Json(given): Json<WritesNote>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    // Written in lines, which are kept, and each is tidied.
    let lines: Vec<String> = given.words.lines().map(tidy).collect();
    let shown = lines.iter().all(|line| showable(line));
    let lines: Vec<String> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    let words = lines.join("\n");
    if !words.is_empty() {
        // Whoever can see it can change later, so its words are checked as they would be where under-18s are.
        let policy = state.rules.read().await.map_err(unavailable)?;
        let allowed = words.chars().count() <= MOST
            && shown
            && state.names.text(&words, policy.name_rules(Audience::Mixed)) == Verdict::Allow;
        if !allowed {
            return Err(No(SpaceRefused::BadGameNote));
        }
    }
    let mut tx = begin(&state).await?;
    let past: Option<Uuid> = sqlx::query_scalar(
        "SELECT s.past FROM past_seats AS s JOIN past_logs AS l ON l.tenant = $1 AND l.past = s.past
         WHERE s.tenant = $1 AND s.account = $2 AND s.id = $3 AND s.ran AND (l.until IS NULL OR l.until > now())",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(line)
    .fetch_optional(&mut *tx)
    .await?;
    let past = past.ok_or(No(SpaceRefused::NotFound))?;
    if words.is_empty() {
        forget(&mut tx, tenant, me, Some(past)).await?;
    } else {
        let written = sqlx::query(
            "INSERT INTO past_notes (tenant, past, account, words) VALUES ($1, $2, $3, $4)
             ON CONFLICT (tenant, past, account) DO UPDATE SET words = excluded.words, written_at = now()
             WHERE past_notes.tenant = $1 AND past_notes.hidden_by IS NULL",
        )
        .bind(tenant.as_str())
        .bind(past)
        .bind(me)
        .bind(&words)
        .execute(&mut *tx)
        .await?;
        if written.rows_affected() == 0 {
            // A moderator hid what's there.
            return Err(No(SpaceRefused::BadGameNote));
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes out what someone wrote about a game, or about all of them. One that was hidden stays hidden, so that it can't be
/// written again.
pub(super) async fn forget(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    past: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM past_notes
         WHERE tenant = $1 AND account = $2 AND ($3::uuid IS NULL OR (past = $3 AND hidden_by IS NULL))",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(past)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Those of a game, for someone who can look back on it.
pub(super) async fn of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    past: Uuid,
) -> Result<Vec<RecapNote>, sqlx::Error> {
    let found: Vec<(Uuid, Uuid, String, bool)> = sqlx::query_as(
        "SELECT id, account, words, hidden_by IS NOT NULL FROM past_notes
         WHERE tenant = $1 AND past = $2 AND (hidden_by IS NULL OR account = $3) ORDER BY id",
    )
    .bind(tenant.as_str())
    .bind(past)
    .bind(me)
    .fetch_all(&mut **tx)
    .await?;
    let by: Vec<Uuid> = found.iter().map(|(_, account, ..)| *account).collect();
    let blocked = blocks::between(tx, tenant, me, &by).await?;
    let shown = found
        .into_iter()
        .filter(|(_, by, ..)| !blocked.contains(by));
    Ok(shown
        .map(|(id, by, words, hidden)| RecapNote {
            id,
            words,
            mine: by == me,
            hidden,
        })
        .collect())
}

/// What a report about one names it as.
fn thing(id: Uuid) -> String {
    format!("note:{id}")
}

/// `POST /api/account/notes/{note}/report`: reports one to the instance's team. Whoever wrote it isn't told.
///
/// # Errors
///
/// Refuses one that says too much, a note that isn't shown to them or is their own, and an account that has made too many
/// reports today.
pub(super) async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(form::unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let found: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT n.account, g.game, n.words FROM past_notes AS n JOIN past_games AS g ON g.tenant = $1 AND g.id = n.past
         WHERE n.tenant = $1 AND n.id = $2 AND n.hidden_by IS NULL AND n.account <> $3 AND (EXISTS (
                   SELECT 1 FROM past_seats AS s WHERE s.tenant = $1 AND s.past = g.id AND s.account = $3)
               OR (g.for_members AND EXISTS (
                   SELECT 1 FROM scope_members AS m WHERE m.tenant = $1 AND m.scope = g.scope AND m.account = $3)))",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(me)
    .fetch_optional(&mut *tx)
    .await
    .map_err(form::unavailable)?;
    let (account, game, wrote) = found.ok_or_else(|| refuse(ReportRefused::NotHere))?;
    let report = NewReport {
        place: None,
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Pack(thing(id)),
        subject: Some(Someone::Account(account)),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "note": { "game": game, "words": wrote } }),
    };
    let made = file_report(&mut tx, tenant, &report).await;
    let made = made.map_err(form::unavailable)?;
    tx.commit().await.map_err(form::unavailable)?;
    announce(made, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: made })))
}

/// The note a case is about, if it's still shown.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn to_hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM past_notes
         WHERE tenant = $1 AND hidden_by IS NULL AND 'note:' || id::text IN (
             SELECT about_id FROM reports
             WHERE tenant = $1 AND about = 'pack' AND (id = $2 OR part_of = $2))
         LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Hides the note an action is about, if it's about one, from everyone but whoever wrote it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE past_notes SET hidden_by = $2
         WHERE tenant = $1 AND hidden_by IS NULL AND id::text = (
             SELECT content FROM moderation_actions
             WHERE tenant = $1 AND id = $2 AND kind = 'hide-setup')",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Shows it again, when the action is lifted.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn show_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE past_notes SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// What someone wrote about a game they ran, as their own copy of their details has it.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct NoteData {
    /// The game, by its id.
    pub game: String,
    /// When it started, in seconds since 1970.
    pub started_at: i64,
    /// What they wrote.
    pub words: String,
}

/// Those an account wrote.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of_account(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<NoteData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT g.game, extract(epoch FROM g.started_at)::bigint AS started_at, n.words
         FROM past_notes AS n JOIN past_games AS g ON g.tenant = $1 AND g.id = n.past
         WHERE n.tenant = $1 AND n.account = $2 ORDER BY g.started_at DESC, n.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
