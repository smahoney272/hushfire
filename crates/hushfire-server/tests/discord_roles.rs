//! Roles in a space that follow a Discord server's ([ADR 0187](../../../docs/adr/0187-roles-from-discord.md)), against a
//! stand-in for Discord: who sets it up, whose roles follow, and that nothing given by hand is ever taken back.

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

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use club::Club;
use hushfire_server::config::{DiscordConfig, Secret, SignInMethod};
use hushfire_server::spaces::discord_roles::follow_all;
use serde_json::{Value, json};
use team::{Server, SignedIn};
use tokio::net::TcpListener;

/// Two servers that Ana owns on Discord, and their roles.
const OWLS: &str = "500";
const BATS: &str = "501";
const HOSTS: &str = "700";
const HELPERS: &str = "701";

/// Who they are on Discord.
const ANA: &str = "100";
const BO: &str = "103";
const CAI: &str = "104";

/// Discord, as far as roles need it.
#[derive(Default)]
struct World {
    /// The roles each person on "Owls" has.
    people: BTreeMap<&'static str, Vec<&'static str>>,
    shut: bool,
    /// Whom it was asked about, and how often.
    asked: BTreeMap<String, usize>,
}

type Shared = Arc<Mutex<World>>;

fn no(status: StatusCode, code: u32) -> Response {
    (status, Json(json!({ "code": code, "message": "No" }))).into_response()
}

fn answer(world: &Shared, method: &Method, uri: &Uri) -> Response {
    assert_eq!(method, Method::GET, "it changes nothing on Discord");
    let mut world = world.lock().unwrap();
    let path = uri.path().strip_prefix("/api/v10/").unwrap();
    let path: Vec<&str> = path.split('/').collect();
    let role = |id: &str, name: &str, position: u8, managed: bool| json!({ "id": id, "name": name, "position": position, "managed": managed, "permissions": "0" });
    let said = match path.as_slice() {
        ["users", "@me", "guilds"] => json!([
            { "id": OWLS, "name": "Owls", "permissions": "0" },
            { "id": BATS, "name": "Bats", "permissions": "0" },
        ]),
        ["guilds", ..] if world.shut => return no(StatusCode::FORBIDDEN, 50001),
        ["guilds", guild, "roles"] => json!([
            role(guild, "@everyone", 0, false),
            role(HELPERS, "Helpers", 1, false),
            role(HOSTS, "Hosts", 2, false),
            role("702", "Some bot", 3, true),
        ]),
        ["guilds", guild, "members", who] => {
            *world.asked.entry((*who).to_owned()).or_default() += 1;
            match world.people.get(who) {
                Some(roles) if *guild == OWLS => json!({ "roles": roles }),
                _ if *who == ANA => json!({ "roles": [] }),
                _ => return no(StatusCode::NOT_FOUND, 10007),
            }
        }
        ["guilds", guild] => json!({ "id": guild, "owner_id": ANA, "roles": [] }),
        _ => return no(StatusCode::NOT_FOUND, 0),
    };
    Json(said).into_response()
}

/// The club, on an instance with a bot. Ana, Bo and Cai sign in with Discord too.
struct Linked {
    club: Club,
    world: Shared,
}

impl Linked {
    async fn new() -> Self {
        let world = Shared::default();
        let theirs = world.clone();
        let app = axum::Router::new().fallback(move |method: Method, uri: Uri| async move {
            answer(&theirs, &method, &uri)
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        let discord = DiscordConfig {
            client_id: "12".to_owned(),
            client_secret: Secret::new("secret"),
            bot: Some(Secret::new("bot-token")),
            commands: false,
            site: format!("http://{address}").parse().unwrap(),
        };
        let server = Box::pin(Server::start_with(|config| {
            config.tenant = team::own_tenant();
            config.discord = Some(discord);
            config.public.accounts.methods.push(SignInMethod::Discord);
        }))
        .await;
        let club = Box::pin(Club::on(server)).await;
        club.server
            .sql(
                "INSERT INTO account_methods (tenant, id, account, kind, subject)
                 SELECT m.tenant, gen_random_uuid(), m.account, 'discord', d.id FROM account_methods AS m
                 JOIN (VALUES ('ana@example.org', '100'), ('bo@example.org', '103'), ('cai@example.org', '104'))
                     AS d (mail, id) ON m.subject = d.mail",
            )
            .await;
        Self { club, world }
    }

    /// One where "Hosts" gives the Narrator's role, and Bo and Cai have theirs follow.
    async fn set_up() -> Self {
        let linked = Self::new().await;
        linked.choose(OWLS, &[(json!("narrator"), HOSTS)]).await;
        linked.mine(&linked.club.bo, true).await;
        linked.mine(&linked.club.cai, true).await;
        linked
    }

    fn at(&self) -> String {
        format!("/api/spaces/{}/discord-roles", self.club.space)
    }

    async fn choose(&self, server: &str, pairs: &[(Value, &str)]) {
        let body = choosing(server, pairs);
        self.club
            .server
            .done(&self.at(), &self.club.ana, body)
            .await;
    }

    async fn stop(&self) {
        let path = format!("{}/stop", self.at());
        self.club
            .server
            .done(&path, &self.club.ana, json!({}))
            .await;
    }

    async fn mine(&self, who: &SignedIn, on: bool) {
        let path = format!("{}/mine", self.at());
        self.club.server.done(&path, who, json!({ "on": on })).await;
    }

    async fn view(&self, who: &SignedIn) -> Value {
        let (status, view) = self.club.server.get(&self.at(), who).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        view
    }

    /// Someone's roles on "Owls" from now on, or that they aren't on it.
    fn on_discord(&self, who: &'static str, roles: Option<&[&'static str]>) {
        let mut world = self.world.lock().unwrap();
        match roles {
            Some(roles) => world.people.insert(who, roles.to_vec()),
            None => world.people.remove(who),
        };
    }

    /// An hour passes, and Discord is asked.
    async fn later(&self) {
        let server = &self.club.server;
        server
            .sql(
                "UPDATE discord_role_followers SET checked_at = checked_at - interval '61 minutes'",
            )
            .await;
        follow_all(&server.state).await;
    }

    /// What someone has in the space: their built-in roles, and the ones it made.
    async fn has(&self, name: &str) -> (Value, Value) {
        let view = self
            .club
            .server
            .space(&self.club.ana, &self.club.space)
            .await;
        let members = view["members"].as_array().unwrap();
        let found = members.iter().find(|m| m["name"] == name).unwrap();
        (found["roles"].clone(), found["custom"].clone())
    }

    async fn runs_games(&self, name: &str) -> bool {
        self.has(name).await.0 == json!(["narrator"])
    }

    /// Makes a role of the space's own, and returns its id.
    async fn makes(&self, name: &str, can: Value) -> String {
        let (server, ana) = (&self.club.server, &self.club.ana);
        let body = json!({ "name": name, "can": can });
        server
            .change(ana, &self.club.space, "custom-roles", body)
            .await;
        let view = server.space(ana, &self.club.space).await;
        let made = view["roles"]["custom"].as_array().unwrap();
        let role = made.iter().find(|role| role["name"] == name).unwrap();
        role["id"].as_str().unwrap().to_owned()
    }
}

fn choosing(server: &str, pairs: &[(Value, &str)]) -> Value {
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(role, from)| json!({ "role": role, "from": from }))
        .collect();
    json!({ "server": server, "pairs": pairs })
}

#[tokio::test]
async fn only_an_owner_sets_it_up_and_only_with_harmless_roles() {
    let linked = Linked::new().await;
    let (club, server) = (&linked.club, &linked.club.server);
    let at = linked.at();
    let hosts = || choosing(OWLS, &[(json!("narrator"), HOSTS)]);
    // An admin runs the space, and still can't choose what its roles are.
    club.role("Mo", "admin", true).await;
    for who in [&club.mo, &club.nia, &club.bo] {
        assert_eq!(server.refused(&at, who, hosts()).await, "not-allowed");
        let servers = server.get(&format!("{at}/servers"), who).await;
        assert_eq!(servers.0, StatusCode::FORBIDDEN);
    }

    let servers = server.get(&format!("{at}/servers"), &club.ana).await.1;
    let both = json!([{ "id": OWLS, "name": "Owls" }, { "id": BATS, "name": "Bats" }]);
    assert_eq!(servers, both);
    let roles = server
        .get(&format!("{at}/servers/{OWLS}"), &club.ana)
        .await
        .1;
    let given = json!([{ "id": HOSTS, "name": "Hosts" }, { "id": HELPERS, "name": "Helpers" }]);
    assert_eq!(roles, given, "not everyone's, or another bot's");

    let reads = linked.makes("Watch", json!(["moderate"])).await;
    let learns = linked.makes("Learner", json!(["run-beside"])).await;
    let label = linked.makes("Regular", json!([])).await;
    let (reads, learns) = (json!({ "custom": reads }), json!({ "custom": learns }));
    let set_up = linked.view(&club.ana).await["set_up"].clone();
    assert_eq!(
        set_up["can"],
        json!(["narrator", learns, { "custom": label }])
    );
    let refused = async |body| server.refused(&at, &club.ana, body).await;
    for role in [&reads, &json!({ "custom": club.space })] {
        let body = choosing(OWLS, &[(role.clone(), HOSTS)]);
        assert_eq!(refused(body).await, "no-such-role", "{role}");
    }
    let twice = [(json!("narrator"), HOSTS), (json!("narrator"), HELPERS)];
    assert_eq!(refused(choosing(OWLS, &twice)).await, "no-such-role");
    assert_eq!(refused(choosing(OWLS, &[])).await, "no-such-role");
    let everyone = choosing(OWLS, &[(json!("narrator"), OWLS)]);
    assert_eq!(refused(everyone).await, "no-such-role");
    assert_eq!(refused(choosing("502", &[])).await, "not-found");
    // Nobody can name a role that takes more than running games, even by asking for it.
    for role in ["owner", "admin", "moderator", "trusted-narrator"] {
        let body = choosing(OWLS, &[(json!(role), HOSTS)]);
        let (status, _) = server.post(&at, &club.ana, body).await;
        assert!(status.is_client_error(), "{role}");
    }
    assert_eq!(linked.view(&club.ana).await["on"], Value::Null);

    linked
        .choose(
            OWLS,
            &[(json!("narrator"), HOSTS), (learns.clone(), HELPERS)],
        )
        .await;
    // While it follows, it can't come to do more.
    let edit = format!(
        "/api/spaces/{}/custom-roles/{}",
        club.space,
        learns["custom"].as_str().unwrap()
    );
    let more = |can: Value| json!({ "name": "Learner", "can": can });
    let why = server.refused(&edit, &club.ana, more(json!(["moderate"])));
    assert_eq!(why.await, "follows-discord");
    server
        .done(&edit, &club.ana, more(json!(["run-games"])))
        .await;
    let log = server.log().await;
    assert!(
        log.iter().any(|e| e.contains("discord-roles-changed")),
        "{log:?}"
    );
}

#[tokio::test]
async fn whose_roles_follow_is_their_own_choice_and_nobody_elses_to_see() {
    let linked = Linked::new().await;
    let (club, server) = (&linked.club, &linked.club.server);
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.on_discord(CAI, Some(&[HOSTS]));
    let mine = format!("{}/mine", linked.at());
    let on = || json!({ "on": true });
    assert_eq!(server.refused(&mine, &club.bo, on()).await, "not-found");
    linked.choose(OWLS, &[(json!("narrator"), HOSTS)]).await;

    // Nothing is asked, or given, until they say so.
    linked.later().await;
    assert!(!linked.world.lock().unwrap().asked.contains_key(BO));
    assert!(!linked.runs_games("Bo").await);
    linked.mine(&club.bo, true).await;
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    assert!(!linked.runs_games("Cai").await);
    assert!(!linked.world.lock().unwrap().asked.contains_key(CAI));

    // Everyone sees which server and which roles here. Only an owner sees how, and nobody who.
    let from = json!({ "server": "Owls", "roles": ["narrator"] });
    let bo = linked.view(&club.bo).await;
    assert_eq!(
        bo,
        json!({ "on": from, "mine": true, "signs_in": true, "set_up": null })
    );
    let cai = linked.view(&club.cai).await;
    assert_eq!(
        cai,
        json!({ "on": from, "mine": false, "signs_in": true, "set_up": null })
    );
    let nia = linked.view(&club.nia).await;
    assert_eq!(nia["signs_in"], false);
    let ana = linked.view(&club.ana).await;
    let pairs = json!([{ "role": "narrator", "from": { "id": HOSTS, "name": "Hosts" } }]);
    assert_eq!(ana["set_up"]["pairs"], pairs);
    assert!(!ana.to_string().contains(BO), "{ana}");
    let space = server.space(&club.ana, &club.space).await;
    assert_eq!(space["discord_roles"], true);

    // Someone who doesn't sign in with Discord can't, and a stranger sees nothing.
    assert_eq!(server.refused(&mine, &club.nia, on()).await, "not-found");
    let sol = server.sign_up("sol").await;
    assert_eq!(
        server.get(&linked.at(), &sol).await.0,
        StatusCode::NOT_FOUND
    );

    // Turning it off gives back what it gave, and says so to nobody but the log.
    linked.mine(&club.bo, false).await;
    assert!(!linked.runs_games("Bo").await);
}

#[tokio::test]
async fn it_follows_discord_within_the_hour() {
    let linked = Linked::set_up().await;
    let server = &linked.club.server;
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.on_discord(CAI, Some(&[HELPERS]));
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    assert!(!linked.runs_games("Cai").await);
    // They aren't asked about again until an hour has passed.
    let asked = || linked.world.lock().unwrap().asked[BO];
    let before = asked();
    follow_all(&server.state).await;
    assert_eq!(asked(), before);

    // Cai gets it, and Bo loses it, then leaves the server and comes back.
    linked.on_discord(CAI, Some(&[HOSTS]));
    linked.on_discord(BO, Some(&[]));
    linked.later().await;
    assert!(linked.runs_games("Cai").await);
    assert!(!linked.runs_games("Bo").await);
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    linked.on_discord(BO, None);
    linked.later().await;
    assert!(!linked.runs_games("Bo").await);

    // Someone who takes Discord off their account keeps nothing that came from it.
    server
        .sql("DELETE FROM account_methods WHERE subject = '104'")
        .await;
    linked.later().await;
    assert!(!linked.runs_games("Cai").await);

    let log = server.log().await;
    let changes = log.iter().filter(|e| e.contains("role-changed"));
    assert!(changes.count() >= 6, "{log:?}");
}

#[tokio::test]
async fn what_is_done_by_hand_wins() {
    let linked = Linked::set_up().await;
    let club = &linked.club;
    // Bo was already given it by hand, so losing it on Discord changes nothing.
    club.role("Bo", "narrator", true).await;
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.on_discord(CAI, Some(&[HOSTS]));
    linked.later().await;
    linked.on_discord(BO, Some(&[]));
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    linked.mine(&club.bo, false).await;
    assert!(linked.runs_games("Bo").await);

    // Cai's came from Discord. Taken away by hand, it isn't given again.
    assert!(linked.runs_games("Cai").await);
    club.role("Cai", "narrator", false).await;
    linked.later().await;
    linked.later().await;
    assert!(!linked.runs_games("Cai").await);
    // Given by hand, it's no longer Discord's to take.
    club.role("Cai", "narrator", true).await;
    linked.on_discord(CAI, Some(&[]));
    linked.later().await;
    assert!(linked.runs_games("Cai").await);
    linked.stop().await;
    assert!(linked.runs_games("Cai").await);
}

#[tokio::test]
async fn a_role_the_space_made_follows_too() {
    let linked = Linked::new().await;
    let (club, server) = (&linked.club, &linked.club.server);
    let id = linked.makes("Learner", json!(["run-beside"])).await;
    let learner = json!({ "custom": id });
    linked.choose(OWLS, &[(learner.clone(), HELPERS)]).await;
    linked.mine(&club.bo, true).await;
    linked.mine(&club.cai, true).await;
    linked.on_discord(BO, Some(&[HELPERS]));
    linked.on_discord(CAI, Some(&[HELPERS]));
    linked.later().await;
    assert_eq!(linked.has("Bo").await, (json!([]), json!([id])));
    // By hand, the same as a built-in one.
    let cai = spaces::id_of(&server.space(&club.ana, &club.space).await, "Cai");
    for has in [false, true] {
        let body = json!({ "member": cai, "role": id, "has": has });
        server
            .change(&club.ana, &club.space, "give-custom", body)
            .await;
    }

    // What gives it changes, and they're asked about again at once.
    linked.choose(OWLS, &[(learner, HOSTS)]).await;
    follow_all(&server.state).await;
    assert_eq!(linked.has("Bo").await.1, json!([]));
    assert_eq!(linked.has("Cai").await.1, json!([id]));
    // Deleting it leaves nothing to follow.
    let delete = format!("/api/spaces/{}/custom-roles/{id}/delete", club.space);
    server.done(&delete, &club.ana, json!({})).await;
    linked.later().await;
    assert_eq!(linked.view(&club.bo).await["on"]["roles"], json!([]));
}

#[tokio::test]
async fn stopping_or_changing_server_takes_back_what_it_gave() {
    let linked = Linked::set_up().await;
    let club = &linked.club;
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    // They said yes to "Owls", and not to anywhere else.
    linked.choose(BATS, &[(json!("narrator"), HOSTS)]).await;
    assert!(!linked.runs_games("Bo").await);
    assert_eq!(linked.view(&club.bo).await["mine"], false);

    linked.choose(OWLS, &[(json!("narrator"), HOSTS)]).await;
    linked.mine(&club.bo, true).await;
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    linked.stop().await;
    assert!(!linked.runs_games("Bo").await);
    assert!(linked.runs_games("Nia").await, "hers was given by hand");
    assert_eq!(linked.view(&club.bo).await["on"], Value::Null);
}

#[tokio::test]
async fn everyone_keeps_what_they_have_while_the_bot_is_shut_out() {
    let linked = Linked::set_up().await;
    let club = &linked.club;
    linked.on_discord(BO, Some(&[HOSTS]));
    linked.later().await;
    linked.world.lock().unwrap().shut = true;
    linked.later().await;
    assert!(linked.runs_games("Bo").await);
    let shut_out = async || linked.view(&club.ana).await["set_up"]["shut_out"].clone();
    assert_eq!(shut_out().await, true);
    linked.world.lock().unwrap().shut = false;
    linked.on_discord(BO, Some(&[]));
    linked.later().await;
    assert_eq!(shut_out().await, false);
    assert!(!linked.runs_games("Bo").await);
}

#[tokio::test]
async fn a_teens_only_space_cant_use_it() {
    let linked = Linked::new().await;
    let (club, server) = (&linked.club, &linked.club.server);
    server
        .sql("UPDATE scopes SET teens_only = true WHERE name = 'Night Owls'")
        .await;
    server
        .sql("INSERT INTO vetted (tenant, account, checked_on) SELECT tenant, id, now() FROM accounts")
        .await;
    let space = server.space(&club.ana, &club.space).await;
    assert_eq!(space["discord_roles"], Value::Null);
    let body = choosing(OWLS, &[(json!("narrator"), HOSTS)]);
    let why = server.refused(&linked.at(), &club.ana, body).await;
    assert_eq!(why, "bad-audience");
}
