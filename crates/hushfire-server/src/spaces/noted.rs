//! What a space's moderators note about its members, for each other
//! ([ADR 0181](../../../../docs/adr/0181-looking-after-a-space.md)).
//!
//! Visibility: everyone who moderates the space reads them, except one about themself. The member is never told that
//! there is one, and nor is the instance's team, unless a role in the space lets them moderate it.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use super::protocol::{MemberNote, Noting, SpaceRefused};
use super::routes::{No, SignedIn, begin};
use super::store::{access, entry};
use super::{Permission, Place, SpaceId, members};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::audit::log;
use crate::moderation::{Audited, Role};
use crate::tenant::TenantId;

/// The most characters in one.
const MOST_WORDS: usize = 500;
/// The most there can be about one member of a space.
const MOST: i64 = 50;
/// For how long they're kept, in days, as what moderators did is.
const KEPT_DAYS: i32 = 365;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/spaces/{space}/members/{member}/notes",
            get(read).post(write),
        )
        .route("/api/spaces/{space}/notes/{note}/remove", post(remove))
}

/// The role in the space that lets them read its notes. To anyone else there's nothing to find.
async fn moderates(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    space: SpaceId,
) -> Result<Role, No> {
    let access = access(tx, tenant, me, Place::Space(space)).await?;
    access
        .and_then(|access| access.own_role(Permission::Moderate))
        .ok_or(No(SpaceRefused::NotFound))
}

/// The account of the member the notes are about, who can't be whoever asks.
async fn about(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    (space, member): (SpaceId, Uuid),
) -> Result<Uuid, No> {
    let account = members::account_of(tx, tenant, space, member).await?;
    account
        .filter(|account| *account != me)
        .ok_or(No(SpaceRefused::NotAMember))
}

/// `GET /api/spaces/{space}/members/{member}/notes`: what's noted about a member, the latest first.
async fn read(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, member)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<MemberNote>>, No> {
    let tenant = &state.tenant.id;
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    moderates(&mut tx, tenant, me, space).await?;
    let about = about(&mut tx, tenant, me, (space, member)).await?;
    let notes = sqlx::query_as(
        "SELECT n.id, n.words, m.name AS by, extract(epoch FROM n.written_at)::bigint AS at
         FROM member_notes AS n
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = n.scope AND m.account = n.writer
         WHERE n.tenant = $1 AND n.scope = $2 AND n.about = $3 ORDER BY n.written_at DESC, n.id",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(about)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(notes))
}

/// `POST /api/spaces/{space}/members/{member}/notes`: notes something about a member.
async fn write(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, member)): Path<(Uuid, Uuid)>,
    Json(Noting { words }): Json<Noting>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    let role = moderates(&mut tx, tenant, me, space).await?;
    let about = about(&mut tx, tenant, me, (space, member)).await?;
    let words = words.trim();
    if words.is_empty() || words.chars().count() > MOST_WORDS || words.contains('\0') {
        return Err(No(SpaceRefused::BadMemberNote));
    }
    let there: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM member_notes WHERE tenant = $1 AND scope = $2 AND about = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(about)
    .fetch_one(&mut *tx)
    .await?;
    if there >= MOST {
        return Err(No(SpaceRefused::TooManyNotes));
    }
    sqlx::query(
        "INSERT INTO member_notes (tenant, scope, about, writer, words) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(about)
    .bind(me)
    .bind(words)
    .execute(&mut *tx)
    .await?;
    // That there's one, and not what it says.
    let entry = entry(
        Place::Space(space),
        me,
        role,
        Audited::MemberNoted,
        Some(about),
    );
    log(&mut tx, tenant, &entry).await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

/// `POST /api/spaces/{space}/notes/{note}/remove`: any of its moderators can, and it's logged.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, note)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    let role = moderates(&mut tx, tenant, me, space).await?;
    let about: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM member_notes WHERE tenant = $1 AND scope = $2 AND id = $3 AND about <> $4
         RETURNING about",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(note)
    .bind(me)
    .fetch_optional(&mut *tx)
    .await?;
    let about = about.ok_or(No(SpaceRefused::NotFound))?;
    let entry = entry(
        Place::Space(space),
        me,
        role,
        Audited::MemberNoteRemoved,
        Some(about),
    );
    log(&mut tx, tenant, &entry).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes those that are too old to keep. Returns how many there were.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(tx: &mut TenantTx, tenant: &TenantId) -> Result<u64, sqlx::Error> {
    let done = sqlx::query(
        "DELETE FROM member_notes WHERE tenant = $1 AND written_at < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(KEPT_DAYS)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected())
}

/// A note an account wrote about someone, in its own download. It doesn't say whom it's about.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, serde::Serialize, sqlx::FromRow)]
pub struct MemberNoteData {
    /// The space it's in.
    pub space: String,
    /// What it says.
    pub words: String,
    /// When they wrote it.
    pub written: String,
}

/// Those an account wrote, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn written(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<MemberNoteData>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT s.name AS space, n.words,
                  to_char(n.written_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS written
           FROM member_notes AS n JOIN scopes AS s ON s.tenant = $1 AND s.id = n.scope
           WHERE n.tenant = $1 AND n.writer = $2 ORDER BY n.written_at DESC, n.id"#,
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
