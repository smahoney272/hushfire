//! Simulated players in empty seats, so one person can try an online game alone. Only a
//! development build has this (the `simulated-players` feature).
//!
//! The table makes each one a member, as if they had joined, and gives their key to a task that
//! plays through the room's WebSocket like a browser (`hushfire-sim`). So they see only what their
//! own seat is sent, and every message they get is checked as it arrives. They answer at random.
//!
//! They belong to the table that seated them. Their connections don't keep the room open, and
//! when the table stops they stop with it. If the room opens again later, their seats stay empty
//! until the Narrator takes them out or answers for them.

use std::collections::BTreeSet;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use hushfire_sim::client::Server;
use hushfire_sim::game::NAMES;
use hushfire_sim::player::{Player, Style};
use hushfire_sim::random::Dice;
use hushfire_sim::screen::Role;
use hushfire_sim::wire::Admission;
use tokio::task::JoinSet;

use super::identity::{Key, RoomId, random};
use super::protocol::PersonId;
use crate::names::fold::same;

/// How every room on a server seats simulated players.
#[derive(Debug, Clone)]
pub(super) struct Setup {
    /// Where the server listens, once it does.
    address: Arc<OnceLock<SocketAddr>>,
    /// How they play.
    style: Arc<Style>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            address: Arc::default(),
            style: Arc::new(Style::quick()),
        }
    }
}

impl Setup {
    /// Plays in `style` instead.
    pub(super) fn with_style(self, style: Style) -> Self {
        Self {
            style: Arc::new(style),
            ..self
        }
    }

    /// Notes where the server listens, which is where they connect. A server listening on every
    /// address is reached on this machine's own.
    pub(super) fn listening(&self, mut address: SocketAddr) {
        if address.ip().is_unspecified() {
            address.set_ip(match address {
                SocketAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
                SocketAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
            });
        }
        // A server listens once. A second call changes nothing.
        let _ = self.address.set(address);
    }
}

/// The simulated players one table has seated.
#[derive(Debug)]
pub(super) struct Seats {
    setup: Setup,
    room: RoomId,
    people: BTreeSet<PersonId>,
    playing: JoinSet<()>,
}

impl Seats {
    pub(super) fn new(setup: Setup, room: RoomId) -> Self {
        Self {
            setup,
            room,
            people: BTreeSet::new(),
            playing: JoinSet::new(),
        }
    }

    /// Whether the server can seat anyone: it needs to know where it listens.
    pub(super) fn ready(&self) -> bool {
        self.setup.address.get().is_some()
    }

    /// Whether someone is one of these.
    pub(super) fn has(&self, person: PersonId) -> bool {
        self.people.contains(&person)
    }

    /// A name nobody in the room has, which says what they are.
    pub(super) fn name(taken: &[&str]) -> String {
        let free = |name: &String| !taken.iter().any(|t| same(t, name));
        let named = NAMES.iter().map(|n| format!("{n} (sim)"));
        let numbered = (1_u32..).map(|n| format!("Sim {n}"));
        named.chain(numbered).find(free).unwrap_or_default()
    }

    /// Starts someone who has just been made a member playing, with their key.
    pub(super) fn seat(
        &mut self,
        person: PersonId,
        name: String,
        key: Key,
    ) -> Result<(), getrandom::Error> {
        let Some(address) = self.setup.address.get() else {
            return Ok(());
        };
        let server = Server::new(address.to_string());
        let admission = Admission {
            room: self.room.as_str().to_owned(),
            key: key.expose(),
        };
        let dice = Dice::new(u64::from_le_bytes(random()?), 0);
        let style = Style::clone(&self.setup.style);
        self.people.insert(person);
        self.playing.spawn(async move {
            let role = Role::Player(name);
            let stayed = match Player::connect(&server, admission, role, dice, style).await {
                Ok(mut player) => player.stay().await.map(drop),
                Err(error) => Err(error),
            };
            if let Err(error) = stayed {
                tracing::warn!(%error, "a simulated player stopped");
            }
        });
        Ok(())
    }

    /// Notes that someone has been taken out. Their task ends by itself, when it's told.
    pub(super) fn gone(&mut self, person: PersonId) {
        self.people.remove(&person);
    }

    /// Stops them all, and waits until they have, so none connects again.
    pub(super) async fn stop(&mut self) {
        self.playing.abort_all();
        while self.playing.join_next().await.is_some() {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_what_they_are_and_are_never_taken() {
        assert_eq!(Seats::name(&[]), format!("{} (sim)", NAMES[0]));
        let first = format!("{} (sim)", NAMES[0]);
        assert_eq!(Seats::name(&[&first]), format!("{} (sim)", NAMES[1]));
        let all: Vec<String> = NAMES.iter().map(|n| format!("{n} (sim)")).collect();
        let taken: Vec<&str> = all.iter().map(String::as_str).collect();
        assert_eq!(Seats::name(&taken), "Sim 1");
        assert!(
            taken
                .iter()
                .all(|n| n.chars().count() <= super::super::identity::MAX_NAME)
        );
    }

    #[test]
    fn a_server_on_every_address_is_reached_on_this_machines_own() {
        let setup = Setup::default();
        setup.listening("0.0.0.0:8080".parse().unwrap());
        assert_eq!(
            setup.address.get(),
            Some(&"127.0.0.1:8080".parse().unwrap())
        );
        setup.listening("127.0.0.1:9000".parse().unwrap());
        assert_eq!(
            setup.address.get(),
            Some(&"127.0.0.1:8080".parse().unwrap())
        );
    }
}
