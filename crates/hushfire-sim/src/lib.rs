//! Simulated players: programs that play a room's seats through the same connection a real
//! player's screen uses ([testing.md](../../../docs/design/testing.md#simulated-players)).
//!
//! A simulated player sees only what its own screen is sent, so it can't cheat, and every game it
//! plays is also a test of what the server sends. It talks to the server over the network, like
//! the web app, and uses only the engine's types, so it never links the server.
//!
//! # How the pieces fit
//!
//! - [`client`] opens and joins rooms over HTTP, and holds a room's WebSocket.
//! - [`wire`] has the room's messages around the game, written out as the server sends them.
//! - [`screen`] keeps what one screen has been sent, and checks every message as it arrives.
//! - [`random`] makes seeded random choices, so a failing game can be played again.
//! - [`pace`] and [`trouble`] make players answer at human speed and lose connections on purpose.
//! - [`player`] is one simulated person on their connection.
//! - [`game`] plays a whole random game: a Narrator, players, and the checks across screens.
//! - [`load`] plays many games at once, for the load check.
//! - [`timing`] is how long an answer took to reach everyone's screens.
//! - [`script`] plays a scenario file against the server, and checks every screen against the
//!   engine playing the same scenario.

pub mod client;
pub mod game;
pub mod load;
pub mod pace;
pub mod player;
pub mod random;
pub mod screen;
pub mod script;
pub mod timing;
pub mod traffic;
pub mod trouble;
pub mod wire;

use thiserror::Error;

use crate::screen::Problem;
use crate::wire::Closed;

/// Why a simulated game failed.
#[derive(Debug, Error)]
pub enum SimError {
    /// The server couldn't be reached.
    #[error("the server can't be reached: {0}")]
    Io(#[from] std::io::Error),
    /// An HTTP request failed.
    #[error("a request failed: {0}")]
    Http(#[from] hyper::Error),
    /// An HTTP request couldn't be made.
    #[error("a request can't be made: {0}")]
    Request(#[from] hyper::http::Error),
    /// The room's connection failed.
    #[error("the connection failed: {0}")]
    WebSocket(Box<tokio_tungstenite::tungstenite::Error>),
    /// A message couldn't be written or read.
    #[error("a message can't be written or read: {0}")]
    Json(#[from] serde_json::Error),
    /// The server refused to open or join a room, for the reason it gave.
    #[error("the server refused: {0}")]
    Refused(String),
    /// The server sent a binary frame, which rooms never send.
    #[error("the server sent a binary message")]
    Binary,
    /// Something a screen was sent is wrong.
    #[error("{who}: {problem}")]
    Problem {
        /// Whose screen.
        who: String,
        /// What's wrong.
        problem: Problem,
    },
    /// A player was closed out of the room.
    #[error("{0} was closed out of the room: {1:?}")]
    Closed(String, Closed),
    /// A connection ended while something was still expected on it.
    #[error("{0}'s connection ended")]
    Ended(String),
    /// A player tried to send with no connection.
    #[error("not connected")]
    NotConnected,
    /// Something took too long.
    #[error("{0} took too long")]
    Timeout(String),
    /// An older app was let into the game instead of being told to update.
    #[error("{0}'s old app wasn't told to update")]
    OldVersionPlayed(String),
    /// A player's task failed.
    #[error("a player stopped: {0}")]
    Task(String),
    /// A scenario can't be played against a server.
    #[error(transparent)]
    Script(#[from] script::ScriptError),
}

impl SimError {
    /// Whether this is a connection that dropped or couldn't be made for now, as when the
    /// network goes or the server is restarting or can't reach its database: someone would try
    /// again. Anything else is a fault.
    #[must_use]
    pub fn is_dropped(&self) -> bool {
        use tokio_tungstenite::tungstenite::Error;
        use tokio_tungstenite::tungstenite::error::ProtocolError;
        match self {
            Self::Io(_) => true,
            Self::WebSocket(error) => match error.as_ref() {
                Error::Io(_)
                | Error::ConnectionClosed
                | Error::AlreadyClosed
                | Error::Protocol(ProtocolError::ResetWithoutClosingHandshake) => true,
                Error::Http(response) => response.status().is_server_error(),
                _ => false,
            },
            _ => false,
        }
    }
}

impl From<tokio_tungstenite::tungstenite::Error> for SimError {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::WebSocket(Box::new(error))
    }
}

#[cfg(test)]
mod tests {
    use tokio_tungstenite::tungstenite::{Error, http};

    use super::*;

    fn answered(status: u16) -> SimError {
        let response = http::Response::builder().status(status).body(None).unwrap();
        SimError::from(Error::Http(Box::new(response)))
    }

    #[test]
    fn a_dropped_connection_is_tried_again_but_a_fault_is_not() {
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert!(SimError::Io(refused).is_dropped());
        assert!(SimError::from(Error::ConnectionClosed).is_dropped());
        assert!(
            answered(503).is_dropped(),
            "the server can't open the room for now"
        );
        assert!(!answered(404).is_dropped(), "there's no such room");
        assert!(!SimError::Binary.is_dropped());
        assert!(!SimError::Refused("full".to_owned()).is_dropped());
    }
}
