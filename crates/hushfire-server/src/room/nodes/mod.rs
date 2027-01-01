//! Which server runs each room, when an instance has several
//! ([ADR 0170](../../../../../docs/adr/0170-rooms-on-several-servers.md)).
//!
//! A room runs on one server at a time: the one that holds its lease in Valkey. Someone whose browser reaches another
//! is carried over a private [`link`] to the one that has it, so they're sent exactly what they'd have been sent there.
//! A server that stops gives its leases up. One that dies stops renewing them, and the room opens somewhere else from
//! Postgres.
//!
//! The lease only decides where a room runs. Postgres is what keeps a game whole: a server that has lost a room without
//! knowing it can't write another step ([`StoreError::Replaced`](super::store::StoreError::Replaced)).

pub(crate) mod answering;
mod link;
mod wire;

use std::collections::{BTreeSet, HashMap};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::mpsc;
use url::Url;
use uuid::Uuid;

use super::identity::RoomId;
use super::table::ToTable;
use super::{Rooms, Usage};
use crate::config::{NodesConfig, Secret};
use crate::tenant::TenantId;
use crate::valkey::{Valkey, ValkeyError};

/// How many leases are renewed in one command.
const AT_ONCE: usize = 500;

/// How many rooms are told something at once.
const TOLD_AT_ONCE: usize = 16;

/// Takes a lease nobody has, or takes it again. Returns who has it.
const CLAIM: &str = "\
local at = redis.call('HGET', KEYS[1], 'at') \
if at and at ~= ARGV[1] then return at end \
redis.call('HSET', KEYS[1], 'at', ARGV[1], 'opening', ARGV[2]) \
redis.call('PEXPIRE', KEYS[1], ARGV[3]) \
return ARGV[1]";

/// Keeps leases that are still ours, and takes back any that Valkey has forgotten. Returns which are someone else's.
const RENEW: &str = "\
local lost = {} \
for i, key in ipairs(KEYS) do \
  local at = redis.call('HGET', key, 'at') \
  if at and at ~= ARGV[1] then \
    lost[#lost + 1] = i \
  else \
    redis.call('HSET', key, 'at', ARGV[1], 'opening', ARGV[1 + 2 * i], 'people', ARGV[2 + 2 * i]) \
    redis.call('PEXPIRE', key, ARGV[2]) \
  end \
end \
return lost";

/// Gives a lease up, unless the room has been opened again since.
const RELEASE: &str = "\
if redis.call('HGET', KEYS[1], 'at') == ARGV[1] and redis.call('HGET', KEYS[1], 'opening') == ARGV[2] then \
  redis.call('DEL', KEYS[1]) \
end";

/// Notes how much a server is being used, by Valkey's clock.
const NOTE: &str = "\
local now = redis.call('TIME') \
redis.call('HSET', KEYS[1], ARGV[1], ARGV[2] .. ' ' .. ARGV[3] .. ' ' .. (now[1] * 1000 + ARGV[4])) \
redis.call('PEXPIRE', KEYS[1], ARGV[4])";

/// Adds up what every server but this one noted lately, and forgets the others.
const TOTAL: &str = "\
local now = redis.call('TIME')[1] * 1000 \
local people, games = 0, 0 \
local all = redis.call('HGETALL', KEYS[1]) \
for i = 1, #all, 2 do \
  local p, g, ends = string.match(all[i + 1], '(%d+) (%d+) (%d+)') \
  if tonumber(ends) < now then \
    redis.call('HDEL', KEYS[1], all[i]) \
  elseif all[i] ~= ARGV[1] then \
    people = people + p \
    games = games + g \
  end \
end \
return {people, games}";

/// Why a room on another server can't be reached.
#[derive(Debug, thiserror::Error)]
pub enum NodesError {
    /// Valkey can't say where the room is.
    #[error(transparent)]
    Valkey(#[from] ValkeyError),
    /// The server that has the room doesn't answer. It may have just stopped.
    #[error("the server that runs this room, at {address}, doesn't answer: {reason}")]
    Away {
        /// Where it is.
        address: String,
        /// What went wrong.
        reason: String,
    },
}

/// The servers an instance runs on, as one of them sees them.
#[derive(Debug, Clone)]
pub struct Nodes {
    valkey: Valkey,
    tenant: TenantId,
    /// Where the others reach this one, which is also its name.
    address: String,
    listen: SocketAddr,
    /// What the servers show each other.
    key: Secret,
    /// How long a lease lasts without being renewed.
    lease: Duration,
    leads: Arc<AtomicBool>,
    links: Arc<Mutex<HashMap<RoomId, mpsc::Sender<ToTable>>>>,
}

impl Nodes {
    pub(super) fn new(
        valkey: Valkey,
        tenant: TenantId,
        config: &NodesConfig,
        lease: Duration,
    ) -> Self {
        Self {
            valkey,
            tenant,
            address: config.address.as_str().trim_end_matches('/').to_owned(),
            listen: config.listen,
            key: config.key.clone(),
            lease,
            leads: Arc::default(),
            links: Arc::default(),
        }
    }

    /// Where this server listens for the others.
    pub(crate) const fn listen(&self) -> SocketAddr {
        self.listen
    }

    /// Whether this is the server that does what an instance does once.
    pub(crate) fn leads(&self) -> bool {
        self.leads.load(Ordering::Relaxed)
    }

    fn key_of(&self, room: &str) -> String {
        self.tenant.key(&format!("room-at:{room}"))
    }

    fn leader(&self) -> String {
        self.tenant.key("leads")
    }

    fn noted(&self) -> String {
        self.tenant.key("nodes")
    }

    fn millis(&self) -> String {
        self.lease.as_millis().to_string()
    }

    /// Takes a room's lease. Returns where the room is, if that's another server.
    pub(super) async fn claim(
        &self,
        room: &RoomId,
        opening: Uuid,
    ) -> Result<Option<String>, ValkeyError> {
        self.take(&self.key_of(room.as_str()), opening).await
    }

    async fn take(&self, key: &str, opening: Uuid) -> Result<Option<String>, ValkeyError> {
        let args = [self.address.clone(), opening.to_string(), self.millis()];
        let at: String = self.valkey.script(CLAIM, &[key.to_owned()], &args).await?;
        Ok((at != self.address).then_some(at))
    }

    /// Where a room is running, if it's on another server.
    async fn elsewhere(&self, room: &str) -> Result<Option<String>, ValkeyError> {
        const AT: &str = "return redis.call('HGET', KEYS[1], 'at')";
        let at: Option<String> = self.valkey.script(AT, &[self.key_of(room)], &[]).await?;
        Ok(at.filter(|at| *at != self.address))
    }

    /// Gives up a room's lease, if it's still from `opening`.
    pub(super) async fn release(&self, room: &RoomId, opening: Uuid) {
        self.give_up(&self.key_of(room.as_str()), opening).await;
    }

    async fn give_up(&self, key: &str, opening: Uuid) {
        let args = [self.address.clone(), opening.to_string()];
        let given: Result<(), _> = self.valkey.script(RELEASE, &[key.to_owned()], &args).await;
        if let Err(error) = given {
            tracing::warn!(%error, "a room's lease is left to run out");
        }
    }

    /// Renews the leases of `held` rooms. Returns those that another server has taken.
    async fn renew(&self, held: &[Held]) -> Result<Vec<RoomId>, ValkeyError> {
        let mut lost = Vec::new();
        for some in held.chunks(AT_ONCE) {
            let keys: Vec<_> = some.iter().map(|h| self.key_of(h.room.as_str())).collect();
            let mut args = vec![self.address.clone(), self.millis()];
            for one in some {
                args.push(one.opening.to_string());
                args.push(u8::from(one.people).to_string());
            }
            let gone: Vec<usize> = self.valkey.script(RENEW, &keys, &args).await?;
            lost.extend(
                gone.iter()
                    .filter_map(|i| Some(some.get(i - 1)?.room.clone())),
            );
        }
        Ok(lost)
    }

    async fn note(&self, usage: Usage) -> Result<(), ValkeyError> {
        let args = [
            self.address.clone(),
            usage.people.to_string(),
            usage.games.to_string(),
            self.millis(),
        ];
        self.valkey.script(NOTE, &[self.noted()], &args).await
    }

    /// How much the other servers are being used, as each last said.
    pub(super) async fn others(&self) -> Result<Usage, ValkeyError> {
        let args = [self.address.clone()];
        let (people, games) = self.valkey.script(TOTAL, &[self.noted()], &args).await?;
        Ok(Usage { people, games })
    }

    /// Which of `rooms` have someone in them on another server, as it last said.
    pub(super) async fn with_people(
        &self,
        rooms: &[String],
    ) -> Result<BTreeSet<String>, ValkeyError> {
        const PEOPLE: &str = "\
local found = {} \
for i, key in ipairs(KEYS) do \
  local here = redis.call('HMGET', key, 'at', 'people') \
  if here[1] and here[1] ~= ARGV[1] and here[2] == '1' then found[#found + 1] = i end \
end \
return found";
        if rooms.is_empty() {
            return Ok(BTreeSet::new());
        }
        let keys: Vec<_> = rooms.iter().map(|room| self.key_of(room)).collect();
        let args = [self.address.clone()];
        let found: Vec<usize> = self.valkey.script(PEOPLE, &keys, &args).await?;
        Ok(found
            .iter()
            .filter_map(|i| rooms.get(i - 1).cloned())
            .collect())
    }

    /// The link there already is to a room.
    pub(super) fn linked(&self, room: &RoomId) -> Option<mpsc::Sender<ToTable>> {
        let links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        links.get(room).filter(|link| !link.is_closed()).cloned()
    }

    /// A link to a room that runs `at` another server.
    pub(super) async fn link(
        &self,
        room: &RoomId,
        at: &str,
    ) -> Result<mpsc::Sender<ToTable>, NodesError> {
        if let Some(link) = self.linked(room) {
            return Ok(link);
        }
        let socket = link::dial(at, room, &self.key).await?;
        let (sender, inbox) = mpsc::channel(super::QUEUE);
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        // Whoever else was dialling got here first.
        if let Some(link) = links.get(room).filter(|link| !link.is_closed()) {
            return Ok(link.clone());
        }
        links.retain(|_, link| !link.is_closed());
        links.insert(room.clone(), sender.clone());
        drop(links);
        tokio::spawn(link::carry(socket, inbox, self.lease));
        Ok(sender)
    }

    /// Whether `shown` is the servers' key.
    pub(super) fn lets_in(&self, shown: &str) -> bool {
        // Two digests are compared, so how long it takes says nothing of the key.
        super::identity::KeyHash::of(shown) == super::identity::KeyHash::of(self.key.expose())
    }
}

/// A room this server has the lease of.
#[derive(Debug)]
struct Held {
    room: RoomId,
    opening: Uuid,
    people: bool,
}

impl Rooms {
    /// The same rooms, on one of several servers.
    #[must_use]
    pub fn with_nodes(self, valkey: Valkey, config: &NodesConfig) -> Self {
        let nodes = Nodes::new(valkey, self.tenant.clone(), config, self.timing.lease);
        Self {
            nodes: Some(nodes),
            ..self
        }
    }

    /// The servers the instance runs on, if there can be more than one.
    pub(crate) const fn nodes(&self) -> Option<&Nodes> {
        self.nodes.as_ref()
    }

    /// Whether this server does what an instance does once, such as sending people their news. One server always does.
    #[must_use]
    pub fn leads(&self) -> bool {
        self.nodes.as_ref().is_none_or(Nodes::leads)
    }

    fn held(&self) -> Vec<Held> {
        let open = self.lock();
        open.iter()
            .map(|(room, open)| Held {
                room: room.clone(),
                opening: open.opening,
                people: open.usage.borrow().people > 0,
            })
            .collect()
    }

    /// Renews the leases of the rooms open here, for as long as the server runs, and stops any that another server has
    /// taken.
    pub(crate) async fn keep_leases(self) {
        let Some(nodes) = self.nodes.clone() else {
            return;
        };
        let leading = Uuid::new_v4();
        let mut every = tokio::time::interval(nodes.lease / 3);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            if let Err(error) = self.keep(&nodes, leading).await {
                // Nobody else can take a room either while Valkey is away, so games go on.
                nodes.leads.store(false, Ordering::Relaxed);
                tracing::warn!(%error, "the rooms' leases can't be renewed");
            }
        }
    }

    async fn keep(&self, nodes: &Nodes, leading: Uuid) -> Result<(), ValkeyError> {
        for room in nodes.renew(&self.held()).await? {
            tracing::warn!("another server has taken a room, so it stops here");
            let table = self.lock().get(&room).map(|open| open.table.clone());
            if let Some(table) = table {
                // A room too busy to hear it now is told the next time.
                let _ = table.try_send(ToTable::Elsewhere);
            }
        }
        nodes.note(self.usage()).await?;
        let leads = nodes.take(&nodes.leader(), leading).await?.is_none();
        if leads != nodes.leads.swap(leads, Ordering::Relaxed) {
            tracing::info!(leads, "which server does what's done once has changed");
        }
        Ok(())
    }

    /// Gives every lease up, so that other servers can open the rooms at once. Call it as the server stops.
    pub async fn leave(&self) {
        let Some(nodes) = &self.nodes else { return };
        each(self.held(), |held| async move {
            let table = self.lock().get(&held.room).map(|open| open.table.clone());
            if let Some(table) = table {
                // One too busy to hear it goes with the server.
                let _ = table.try_send(ToTable::Elsewhere);
            }
            nodes.release(&held.room, held.opening).await;
        })
        .await;
        if nodes.leads.swap(false, Ordering::Relaxed) {
            const RESIGN: &str = "\
if redis.call('HGET', KEYS[1], 'at') == ARGV[1] then redis.call('DEL', KEYS[1]) end \
redis.call('HDEL', KEYS[2], ARGV[1])";
            let names = [nodes.leader(), nodes.noted()];
            let args = [nodes.address.clone()];
            if let Err(error) = nodes.valkey.script::<()>(RESIGN, &names, &args).await {
                tracing::warn!(%error, "another server waits before it leads");
            }
        }
    }

    /// How much every server's rooms are being used.
    pub async fn usage_everywhere(&self) -> Usage {
        let here = self.usage();
        let Some(nodes) = &self.nodes else {
            return here;
        };
        match nodes.others().await {
            Ok(others) => Usage {
                people: here.people + others.people,
                games: here.games + others.games,
            },
            Err(error) => {
                tracing::warn!(%error, "how much the other servers are used isn't known");
                here
            }
        }
    }

    /// Whether a room is open on any server. If that can't be told, it's taken to be.
    pub(super) async fn is_open_anywhere(&self, room: String) -> bool {
        if self.lock().keys().any(|id| id.as_str() == room) {
            return true;
        }
        match &self.nodes {
            Some(nodes) => !matches!(nodes.elsewhere(&room).await, Ok(None)),
            None => false,
        }
    }

    /// Tells rooms something, wherever they're open.
    pub(super) async fn tell_each(&self, rooms: &[String], what: fn() -> ToTable) {
        each(rooms.to_vec(), |room| async move {
            self.tell(&room, what).await;
        })
        .await;
    }

    /// Tells a room something, if it's open on another server.
    pub(super) async fn tell_elsewhere(&self, room: &RoomId, what: fn() -> ToTable) {
        let Some(nodes) = &self.nodes else { return };
        // The link can end, or the room move, between finding it and telling it.
        for _ in 0..2 {
            let link = match nodes.linked(room) {
                Some(link) => Ok(Some(link)),
                None => {
                    async {
                        match nodes.elsewhere(room.as_str()).await? {
                            Some(at) => nodes.link(room, &at).await.map(Some),
                            None => Ok(None),
                        }
                    }
                    .await
                }
            };
            match link {
                Ok(None) => return,
                Ok(Some(link)) => {
                    if link.send(what()).await.is_ok() {
                        return;
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "a room on another server wasn't told of a change");
                }
            }
        }
    }
}

/// Does something with each of these, a few at a time.
async fn each<T, F: Future<Output = ()>>(all: Vec<T>, done: impl Fn(T) -> F) {
    use futures_util::StreamExt as _;
    futures_util::stream::iter(all)
        .for_each_concurrent(TOLD_AT_ONCE, done)
        .await;
}

/// The address a link to a room is made at.
fn link_url(at: &str, room: &RoomId) -> Result<Url, url::ParseError> {
    let at = at.replacen("http", "ws", 1);
    format!("{at}/link/{}/{}", wire::LINK_FORMAT, room.as_str()).parse()
}
