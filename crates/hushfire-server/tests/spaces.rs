//! Spaces and groups (community.md section 2) against a real Postgres: who's in them, what each may do,
//! who can change that, and how settings come down to them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::time::Duration;

use hushfire_server::account::store::create_account;
use hushfire_server::moderation::audit::entries;
use hushfire_server::moderation::store::{NewAction, act};
use hushfire_server::moderation::{Actor, Audited, Measure, Role, Scope, Someone};
use hushfire_server::safety::{
    Age, Audience, Born, ChangeError, DirectMessages, Month, SafetySettings, Tightening, Video,
};
use hushfire_server::spaces::members::{NewSpace, join_space, make_space};
use hushfire_server::spaces::settings::{SettingsError, asked, change};
use hushfire_server::spaces::store::{
    Refused, RoleChange, SpaceError, access, change_role, join_group, make_group, personal_space,
    remove_member,
};
use hushfire_server::spaces::{
    Access, At, GroupId, Joining, Permission, Place, SpaceId, SpaceRole,
};
use hushfire_server::{AppState, db};
use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};
use uuid::Uuid;

use common::{Database, database, new_database};

type Tx = Transaction<'static, Postgres>;

struct Club {
    state: AppState,
    owner_pool: PgPool,
    _database: Database,
    /// Owns the space.
    ana: Uuid,
    space: SpaceId,
    /// Ana's group in it.
    group: GroupId,
}

impl Club {
    async fn new() -> Self {
        let database = database().await;
        let state = hushfire_server::prepare(&database.config).await.unwrap();
        let ana = account(&state).await;
        let tenant = &state.tenant.id;
        let mut tx = db::begin(&state.db, tenant).await.unwrap();
        let space = make_space(&mut tx, tenant, named("Night Owls", ana))
            .await
            .unwrap();
        let group = make_group(&mut tx, tenant, ana, space, "Tuesdays", Joining::Open)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        Self {
            owner_pool: database.owner().await,
            state,
            _database: database,
            ana,
            space,
            group,
        }
    }

    async fn tx(&self) -> Tx {
        db::begin(&self.state.db, &self.state.tenant.id)
            .await
            .unwrap()
    }

    const fn space(&self) -> Place {
        Place::Space(self.space)
    }

    const fn group(&self) -> Place {
        Place::Group(self.group)
    }

    /// Someone in the space with these roles.
    async fn member(&self, roles: &[SpaceRole]) -> Uuid {
        let who = account(&self.state).await;
        assert!(self.join(self.space(), who).await);
        for role in roles {
            self.change(self.ana, self.space(), who, RoleChange::Give(*role))
                .await
                .unwrap();
        }
        who
    }

    async fn join(&self, place: Place, who: Uuid) -> bool {
        let mut tx = self.tx().await;
        let tenant = &self.state.tenant.id;
        let joined = match place {
            // A name nobody else has.
            Place::Space(space) => join_space(&mut tx, tenant, space, who, &who.to_string())
                .await
                .is_ok(),
            Place::Group(group) => join_group(&mut tx, tenant, group, who).await.unwrap(),
        };
        tx.commit().await.unwrap();
        joined
    }

    async fn change(
        &self,
        by: Uuid,
        place: Place,
        whom: Uuid,
        change: RoleChange,
    ) -> Result<(), SpaceError> {
        let mut tx = self.tx().await;
        change_role(&mut tx, &self.state.tenant.id, by, place, whom, change).await?;
        tx.commit().await.unwrap();
        Ok(())
    }

    async fn remove(&self, by: Uuid, place: Place, whom: Uuid) -> Result<(), SpaceError> {
        let mut tx = self.tx().await;
        remove_member(&mut tx, &self.state.tenant.id, by, place, whom).await?;
        tx.commit().await.unwrap();
        Ok(())
    }

    async fn access(&self, who: Uuid, place: Place) -> Access {
        let mut tx = self.tx().await;
        access(&mut tx, &self.state.tenant.id, who, place)
            .await
            .unwrap()
            .unwrap()
    }

    async fn hire(&self, who: Uuid, role: &str) {
        sqlx::query("INSERT INTO instance_team (tenant, account, role) VALUES ($1, $2, $3)")
            .bind(self.state.tenant.id.as_str())
            .bind(who)
            .bind(role)
            .execute(&self.owner_pool)
            .await
            .unwrap();
    }

    async fn ban(&self, who: Uuid, scope: Scope) {
        let mut tx = self.tx().await;
        let action = NewAction {
            report: None,
            acting_for: None,
            scope,
            measure: Measure::Ban(None),
            subject: Some(Someone::Account(who)),
            rule: None,
            by: Actor::System,
            reason: "Threats.".to_owned(),
        };
        act(&mut tx, &self.state.tenant.id, &action).await.unwrap();
        tx.commit().await.unwrap();
    }

    /// What was done in a place and in which role, oldest first.
    async fn log(&self, place: Place) -> Vec<(Audited, Option<Role>)> {
        let mut tx = self.tx().await;
        let found = entries(&mut tx, &self.state.tenant.id, &place.into(), None, 100)
            .await
            .unwrap();
        let said = found.iter().rev().map(|entry| {
            let role = match entry.entry.by {
                Actor::Person(_, role) => Some(role),
                Actor::System => None,
            };
            (entry.entry.action, role)
        });
        said.collect()
    }

    async fn set(
        &self,
        by: Uuid,
        place: Place,
        version: i64,
        settings: Tightening,
        confirmed: bool,
    ) -> Result<(), SettingsError> {
        change(&self.state.rules, by, place, version, settings, confirmed).await
    }
}

/// A space for everyone 13 or over.
const fn named(name: &str, owner: Uuid) -> NewSpace<'_> {
    NewSpace {
        name,
        audience: Audience::Mixed,
        owner,
        called: "Ana",
    }
}

async fn account(state: &AppState) -> Uuid {
    let tenant = &state.tenant.id;
    let id = Uuid::new_v4();
    let born = Born {
        year: 1990,
        month: 1,
    };
    let age = Age::declared(born, Month::now()).unwrap();
    let mut tx = db::begin(&state.db, tenant).await.unwrap();
    create_account(&mut tx, tenant, id, born, age)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    id
}

fn refusal(result: Result<(), SpaceError>) -> Refused {
    match result.unwrap_err() {
        SpaceError::Refused(why) => why,
        SpaceError::Sqlx(error) => panic!("{error}"),
    }
}

#[tokio::test]
async fn every_account_has_a_personal_space_nobody_else_can_be_in() {
    let club = Club::new().await;
    let tenant = &club.state.tenant.id;
    let bo = account(&club.state).await;
    let mut tx = club.tx().await;
    let own = personal_space(&mut tx, tenant, bo).await.unwrap().unwrap();
    let place = Place::Space(own);
    assert_ne!(
        personal_space(&mut tx, tenant, club.ana).await.unwrap(),
        Some(own)
    );
    drop(tx);

    assert_eq!(club.access(bo, place).await.at, At::Personal { own: true });
    assert!(club.access(bo, place).await.may(Permission::RunGames));
    let anas = club.access(club.ana, place).await;
    assert!(!Permission::ALL.into_iter().any(|p| anas.may(p)));
    assert!(!club.join(place, club.ana).await);
    let mut tx = club.tx().await;
    let group = make_group(&mut tx, tenant, bo, own, "Mine", Joining::Open).await;
    assert_eq!(refusal(group.map(drop)), Refused::NotAllowed);
}

/// The rows are checked by the database too, whatever the server asks it for.
#[tokio::test]
async fn the_database_keeps_the_chain_in_shape() {
    let club = Club::new().await;
    let tenant = club.state.tenant.id.as_str();
    let bo = account(&club.state).await;
    let mut tx = club.tx().await;
    let own = personal_space(&mut tx, &club.state.tenant.id, bo)
        .await
        .unwrap()
        .unwrap();
    drop(tx);
    // A group in a personal space, and one in a group.
    for parent in [own.0, club.group.0] {
        let mut tx = club.tx().await;
        let made = sqlx::query(
            "INSERT INTO scopes (tenant, id, kind, parent, name)
             VALUES ($1, gen_random_uuid(), 'group', $2, 'Nested')",
        )
        .bind(tenant)
        .bind(parent)
        .execute(&mut *tx)
        .await;
        assert!(made.is_err());
    }
    // Being in a group without its space, and in someone's personal space.
    for (scope, kind, parent) in [
        (club.group.0, "group", Some(club.space.0)),
        (own.0, "space", None),
    ] {
        let mut tx = club.tx().await;
        let joined = sqlx::query(
            "INSERT INTO scope_members (tenant, scope, account, kind, parent, name, name_key)
             VALUES ($1, $2, $3, $4, $5, $6, $6)",
        )
        .bind(tenant)
        .bind(scope)
        .bind(bo)
        .bind(kind)
        .bind(parent)
        .bind(parent.is_none().then_some("bo"))
        .execute(&mut *tx)
        .await;
        assert!(joined.is_err());
    }
}

/// An upgrade gives a personal space to every account there already, in every tenant, even when the
/// tables' owner isn't a superuser and row-level security holds it too.
#[tokio::test]
async fn accounts_from_before_get_a_personal_space() {
    let database = new_database().await;
    let owner = database.owner().await;
    // An owner of its own, which belongs to nobody else's database.
    let login = format!("owner_{}", Uuid::new_v4().simple());
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&owner)
        .await
        .unwrap();
    sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE ROLE {login} LOGIN PASSWORD 'plain' NOSUPERUSER;
         ALTER DATABASE {name} OWNER TO {login}"
    )))
    .execute(&owner)
    .await
    .unwrap();
    let url = database
        .owner_url()
        .replace("postgres:postgres@", &format!("{login}:plain@"));
    let plain = PgPool::connect(&url).await.unwrap();
    let before = sqlx::migrate::Migrator {
        migrations: db::MIGRATOR
            .iter()
            .filter(|m| m.version < 27)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    before.run(&plain).await.unwrap();
    for tenant in ["main", "main", "night-owls"] {
        sqlx::query(
            "INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
             VALUES ($1, gen_random_uuid(), 1990, 1, '18+', 'declared')",
        )
        .bind(tenant)
        .execute(&owner)
        .await
        .unwrap();
    }
    db::MIGRATOR.run(&plain).await.unwrap();
    let found: Vec<(String, i64)> = sqlx::query_as(
        "SELECT a.tenant, count(s.id) FROM accounts AS a
         LEFT JOIN scopes AS s ON s.tenant = a.tenant AND s.account = a.id AND s.kind = 'personal'
         GROUP BY a.tenant ORDER BY a.tenant",
    )
    .fetch_all(&owner)
    .await
    .unwrap();
    assert_eq!(
        found,
        [("main".to_owned(), 2), ("night-owls".to_owned(), 1)]
    );
    let forced: bool =
        sqlx::query_scalar("SELECT relforcerowsecurity FROM pg_class WHERE relname = 'accounts'")
            .fetch_one(&owner)
            .await
            .unwrap();
    assert!(forced);
}

#[tokio::test]
async fn a_role_reaches_down_the_chain_and_never_up_or_across() {
    let club = Club::new().await;
    let tenant = &club.state.tenant.id;
    let bo = club.member(&[SpaceRole::Moderator]).await;
    let cai = club.member(&[]).await;
    assert!(club.join(club.group(), cai).await);
    club.change(
        club.ana,
        club.group(),
        cai,
        RoleChange::Give(SpaceRole::Moderator),
    )
    .await
    .unwrap();
    let mut tx = club.tx().await;
    let other = make_group(
        &mut tx,
        tenant,
        club.ana,
        club.space,
        "Fridays",
        Joining::Open,
    )
    .await
    .unwrap();
    let elsewhere = make_space(&mut tx, tenant, named("Elsewhere", club.ana))
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let table = [
        (bo, club.space(), true),
        (bo, club.group(), true),
        (bo, Place::Group(other), true),
        (bo, Place::Space(elsewhere), false),
        (cai, club.space(), false),
        (cai, club.group(), true),
        (cai, Place::Group(other), false),
        (cai, Place::Space(elsewhere), false),
    ];
    for (who, place, expected) in table {
        let access = club.access(who, place).await;
        assert_eq!(access.may(Permission::Moderate), expected, "{place:?}");
    }
    // A group's id isn't a space's.
    let mut tx = club.tx().await;
    let wrong = Place::Space(SpaceId(club.group.0));
    assert_eq!(access(&mut tx, tenant, bo, wrong).await.unwrap(), None);
}

#[tokio::test]
async fn only_someone_above_a_role_can_give_or_take_it() {
    let club = Club::new().await;
    let admin = club.member(&[SpaceRole::Admin]).await;
    let moderator = club.member(&[SpaceRole::Moderator]).await;
    let bo = club.member(&[]).await;
    let (give, take) = (RoleChange::Give, RoleChange::Take);
    let space = club.space();
    for (by, whom, change) in [
        (admin, bo, give(SpaceRole::Admin)),
        (admin, admin, give(SpaceRole::Owner)),
        (admin, club.ana, take(SpaceRole::Owner)),
        (moderator, bo, give(SpaceRole::Narrator)),
        (bo, bo, give(SpaceRole::Narrator)),
    ] {
        let refused = refusal(club.change(by, space, whom, change).await);
        assert_eq!(refused, Refused::NotAllowed, "{change:?}");
    }
    club.change(admin, space, bo, give(SpaceRole::Narrator))
        .await
        .unwrap();
    club.change(admin, space, moderator, take(SpaceRole::Moderator))
        .await
        .unwrap();
    // Anyone can give up their own.
    club.change(admin, space, admin, take(SpaceRole::Admin))
        .await
        .unwrap();
    assert!(
        !club
            .access(admin, space)
            .await
            .may(Permission::ManageMembers)
    );

    let outside = account(&club.state).await;
    let refused = club
        .change(club.ana, space, outside, give(SpaceRole::Narrator))
        .await;
    assert_eq!(refusal(refused), Refused::NotAMember);
    let log = club.log(space).await;
    let changes = log
        .iter()
        .filter(|(action, _)| *action == Audited::RoleChanged);
    // Two while setting up, then the three above. A refusal isn't one.
    assert_eq!(changes.count(), 5);
}

#[tokio::test]
async fn taking_someone_out_takes_their_groups_and_roles() {
    let club = Club::new().await;
    let admin = club.member(&[SpaceRole::Admin]).await;
    let other = club.member(&[SpaceRole::Admin]).await;
    let bo = club.member(&[SpaceRole::Narrator]).await;
    assert!(club.join(club.group(), bo).await);

    let refused = refusal(club.remove(admin, club.space(), other).await);
    assert_eq!(refused, Refused::NotAllowed);
    let refused = refusal(club.remove(bo, club.space(), admin).await);
    assert_eq!(refused, Refused::NotAllowed);

    club.remove(admin, club.space(), bo).await.unwrap();
    for place in [club.space(), club.group()] {
        assert!(!club.access(bo, place).await.may(Permission::TakePart));
    }
    // Coming back doesn't bring the role back.
    assert!(club.join(club.space(), bo).await);
    assert!(
        !club
            .access(bo, club.space())
            .await
            .may(Permission::RunGames)
    );
    // Leaving is their own business, so it isn't in the log.
    club.remove(bo, club.space(), bo).await.unwrap();
    let removed = club.log(club.space()).await;
    let removed = removed
        .iter()
        .filter(|(action, _)| *action == Audited::MemberRemoved);
    assert_eq!(removed.count(), 1);
}

#[tokio::test]
async fn a_space_keeps_an_owner_even_when_two_leave_at_once() {
    let club = Club::new().await;
    let bo = club.member(&[SpaceRole::Owner]).await;
    let tenant = &club.state.tenant.id;
    let mut first = club.tx().await;
    remove_member(&mut first, tenant, club.ana, club.space(), club.ana)
        .await
        .unwrap();
    // Bo leaves while Ana's going hasn't been saved, and has to wait to hear of it.
    let second = club.remove(bo, club.space(), bo);
    tokio::pin!(second);
    let early = tokio::time::timeout(Duration::from_millis(500), &mut second).await;
    assert!(early.is_err(), "it didn't wait: {early:?}");
    first.commit().await.unwrap();
    assert_eq!(refusal(second.await), Refused::LastOwner);
}

/// Deleting an account can't wait for its spaces, so a space can lose its last owner that way.
#[tokio::test]
async fn an_operator_gives_an_owner_to_a_space_without_one_and_only_then() {
    let club = Club::new().await;
    let bo = club.member(&[]).await;
    let operator = account(&club.state).await;
    club.hire(operator, "operator").await;
    let give = RoleChange::Give(SpaceRole::Owner);
    let refused = club.change(operator, club.space(), bo, give).await;
    assert_eq!(refusal(refused), Refused::NotAllowed);

    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(club.ana)
        .execute(&club.owner_pool)
        .await
        .unwrap();
    club.change(operator, club.space(), bo, give).await.unwrap();
    assert!(club.access(bo, club.space()).await.may(Permission::Delete));
    assert_eq!(
        club.log(club.space()).await.last(),
        Some(&(Audited::RoleChanged, Some(Role::Operator)))
    );
}

#[tokio::test]
async fn an_owner_whos_banned_isnt_one_the_space_can_keep() {
    let club = Club::new().await;
    let bo = club.member(&[SpaceRole::Owner]).await;
    let operator = account(&club.state).await;
    club.hire(operator, "operator").await;
    club.ban(club.ana, Scope::Instance).await;
    let refused = club.remove(bo, club.space(), bo).await;
    assert_eq!(refusal(refused), Refused::LastOwner);

    club.ban(bo, Scope::Space(club.space.0.to_string())).await;
    let cai = account(&club.state).await;
    assert!(club.join(club.space(), cai).await);
    let give = RoleChange::Give(SpaceRole::Owner);
    club.change(operator, club.space(), cai, give)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_ban_reaches_as_far_as_the_place_it_was_given_in() {
    let club = Club::new().await;
    let group_id = club.group.0.to_string();
    let space_id = club.space.0.to_string();
    for (scope, in_space, in_group) in [
        (Scope::Group(group_id), true, false),
        (Scope::Space(space_id), false, false),
        (Scope::Instance, false, false),
        (Scope::Space(Uuid::new_v4().to_string()), true, true),
    ] {
        let who = club.member(&[SpaceRole::Narrator]).await;
        assert!(club.join(club.group(), who).await);
        club.ban(who, scope.clone()).await;
        for (place, expected) in [(club.space(), in_space), (club.group(), in_group)] {
            let access = club.access(who, place).await;
            assert_eq!(access.may(Permission::RunGames), expected, "{place:?}");
        }
    }
}

#[tokio::test]
async fn settings_come_down_the_chain_and_only_tighten() {
    let club = Club::new().await;
    let read = |place| club.state.rules.read_in(place);
    let instance = club.state.rules.read().await.unwrap().settings();
    assert_eq!(
        read(club.group()).await.unwrap().settings(),
        SafetySettings {
            audiences: [Audience::Mixed].into_iter().collect(),
            ..instance
        }
    );

    // A space starts by asking for its audience, and nothing else.
    let start = Tightening {
        audiences: Some([Audience::Mixed].into_iter().collect()),
        ..Tightening::default()
    };
    let quiet = Tightening {
        direct_messages: Some(DirectMessages::Off),
        ..start
    };
    club.set(club.ana, club.space(), 1, quiet, false)
        .await
        .unwrap();
    // A group that asks for more than its space allows gets what its space allows.
    let loud = Tightening {
        direct_messages: Some(DirectMessages::Everyone),
        video: Some(Video::Off),
        ..Tightening::default()
    };
    club.set(club.ana, club.group(), 0, loud, false)
        .await
        .unwrap();
    let group = read(club.group()).await.unwrap().settings();
    assert_eq!(group.direct_messages, DirectMessages::Off);
    assert_eq!(group.video, Video::Off);
    let space = read(club.space()).await.unwrap().settings();
    assert_eq!(space.video, instance.video);

    // Undoing it is loosening, which they have to agree to.
    let undo = |confirmed| club.set(club.ana, club.space(), 2, start, confirmed);
    let Err(SettingsError::Change(ChangeError::Loosens(which))) = undo(false).await else {
        panic!("it wasn't stopped");
    };
    assert_eq!(which, ["direct_messages"]);
    undo(true).await.unwrap();
    let stale = undo(true).await;
    assert!(matches!(
        stale,
        Err(SettingsError::Change(ChangeError::Stale))
    ));
    let mut tx = club.tx().await;
    let now = asked(&mut tx, &club.state.tenant.id, club.space())
        .await
        .unwrap();
    assert_eq!((now.version, now.settings), (3, start));
    drop(tx);

    let changes = club.log(club.space()).await;
    let changes = changes
        .iter()
        .filter(|(action, _)| *action == Audited::SafetyChanged);
    assert_eq!(changes.count(), 2);
}

#[tokio::test]
async fn only_who_runs_a_place_changes_its_settings() {
    let club = Club::new().await;
    let moderator = club.member(&[SpaceRole::Moderator]).await;
    let operator = account(&club.state).await;
    club.hire(operator, "operator").await;
    let less = Tightening {
        video: Some(Video::Off),
        ..Tightening::default()
    };
    for who in [moderator, operator] {
        let refused = club.set(who, club.space(), 1, less, true).await;
        assert!(matches!(
            refused,
            Err(SettingsError::Space(SpaceError::Refused(
                Refused::NotAllowed
            )))
        ));
    }
    // Nobody can offer rooms for no one.
    let nobody = Tightening {
        audiences: Some([Audience::TeensOnly].into_iter().collect()),
        ..Tightening::default()
    };
    let refused = club.set(club.ana, club.space(), 1, nobody, true).await;
    assert!(matches!(
        refused,
        Err(SettingsError::Change(ChangeError::Invalid(_)))
    ));
}
