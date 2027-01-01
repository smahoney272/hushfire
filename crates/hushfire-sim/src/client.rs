//! The network: opening and joining rooms over HTTP, and a room's WebSocket.
//!
//! It speaks plain HTTP and WebSocket only, without TLS. Simulated players run against a server on
//! the same machine or network: in tests, in development, and in load runs.

use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hushfire_engine::screen::message::{FromScreen, Place};
use hyper::Request;
use hyper::header::{CONTENT_TYPE, HOST};
use hyper_util::rt::TokioIo;
use serde::Serialize;
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use crate::SimError;
use crate::wire::{Admission, Born, Introduction, Joining, Refusal, RoomRequest, Sent};

/// The age simulated players give. Every audience lets them in.
const AGE: u16 = 30;

/// A server to play on, by its address, such as `127.0.0.1:8080`, or an instance on several of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// The one this person comes in by, then the others in the order they'd try them.
    addresses: Vec<String>,
}

impl Server {
    /// The server at `address`, a host and port.
    #[must_use]
    pub fn new(address: impl Into<String>) -> Self {
        Self {
            addresses: vec![address.into()],
        }
    }

    /// The same instance, on another server too.
    #[must_use]
    pub fn and(mut self, address: impl Into<String>) -> Self {
        self.addresses.push(address.into());
        self
    }

    /// The same instance for the `who`th person, so that people come in by each of its servers in turn, as a load
    /// balancer has them. If one can't be reached, they come in by the next.
    #[must_use]
    pub fn turn(&self, who: usize) -> Self {
        let mut addresses = self.addresses.clone();
        let first = who % addresses.len().max(1);
        addresses.rotate_left(first);
        Self { addresses }
    }

    /// Connects to the first of its servers that answers, and says which it was.
    async fn reach(&self) -> Result<(TcpStream, &str), SimError> {
        let mut failed = SimError::NotConnected;
        for address in &self.addresses {
            match TcpStream::connect(address).await {
                Ok(stream) => return Ok((stream, address)),
                Err(error) => failed = error.into(),
            }
        }
        Err(failed)
    }

    /// Opens a room. Whoever opens it is its Narrator.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the server can't be reached or refuses.
    pub async fn open(&self, name: &str) -> Result<Admission, SimError> {
        self.post("/api/rooms", &joining(name)).await
    }

    /// Opens a room that plays `game`, such as `low-tide`.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the server can't be reached or refuses.
    pub async fn open_for(&self, name: &str, game: &str) -> Result<Admission, SimError> {
        let opening = Joining {
            game: Some(game.to_owned()),
            ..joining(name)
        };
        self.post("/api/rooms", &opening).await
    }

    /// Joins a room's lobby as a player.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the server can't be reached or refuses.
    pub async fn join(&self, room: &str, name: &str) -> Result<Admission, SimError> {
        let path = format!("/api/rooms/{room}/people");
        self.post(&path, &joining(name)).await
    }

    async fn post(&self, path: &str, body: &impl Serialize) -> Result<Admission, SimError> {
        let (stream, address) = self.reach().await?;
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
        // It ends when the response has been read, or with the error the request also gets.
        tokio::spawn(async move { connection.await.ok() });
        let request = Request::post(path)
            .header(HOST, address)
            .header(CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(serde_json::to_vec(body)?)))?;
        let response = sender.send_request(request).await?;
        let status = response.status();
        let bytes = response.into_body().collect().await?.to_bytes();
        if status.is_success() {
            return Ok(serde_json::from_slice(&bytes)?);
        }
        let reason = serde_json::from_slice::<Refusal>(&bytes)
            .map_or_else(|_| status.to_string(), |refusal| refusal.reason);
        Err(SimError::Refused(reason))
    }
}

fn joining(name: &str) -> Joining {
    Joining {
        who: Introduction {
            name: name.to_owned(),
        },
        born: born(AGE, SystemTime::now()),
        game: None,
    }
}

/// The month and year of birth of someone who is `age` at `now`. Their birthday is this month,
/// which counts as still to come, since only the month is given.
fn born(age: u16, now: SystemTime) -> Born {
    let days = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / 86_400);
    let (year, month) = civil(days);
    Born {
        year: year.saturating_sub(age).saturating_sub(1),
        month,
    }
}

/// The year and month of a day counted from 1970, in the Gregorian calendar.
fn civil(days: u64) -> (u16, u8) {
    // Howard Hinnant's `civil_from_days`, for days on or after 1970.
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (
        u16::try_from(year).unwrap_or(u16::MAX),
        u8::try_from(month).unwrap_or(1),
    )
}

type Socket = WebSocketStream<TcpStream>;

/// One connection to a room, as a screen has it.
#[derive(Debug)]
pub struct Connection {
    socket: Socket,
    sent_bytes: u64,
    received_bytes: u64,
}

impl Connection {
    /// Connects to a room and says who this is. `format` is the screen format version it claims,
    /// and `have` the last update it has, if it's coming back.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the server can't be reached.
    pub async fn open(
        server: &Server,
        who: &Admission,
        format: u32,
        have: Option<Place>,
    ) -> Result<Self, SimError> {
        let (stream, address) = server.reach().await?;
        let url = format!("ws://{address}/rooms/{}/ws", who.room);
        let (socket, _) = tokio_tungstenite::client_async(url, stream).await?;
        let mut connection = Self {
            socket,
            sent_bytes: 0,
            received_bytes: 0,
        };
        let key = who.key.clone();
        connection
            .send(&Sent::Room(RoomRequest::Enter { key }))
            .await?;
        let hello = FromScreen::Hello { format, have };
        connection.send(&Sent::Screen(hello)).await?;
        Ok(connection)
    }

    /// Sends a message.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the connection has gone.
    pub async fn send(&mut self, message: &Sent) -> Result<(), SimError> {
        let text = serde_json::to_string(message)?;
        self.sent_bytes = self.sent_bytes.saturating_add(text.len() as u64);
        self.socket.send(Message::text(text)).await?;
        Ok(())
    }

    /// The next message's text, or `None` once the connection has ended.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the connection fails, or the server sends something that isn't
    /// text.
    pub async fn receive(&mut self) -> Result<Option<String>, SimError> {
        loop {
            let Some(frame) = self.socket.next().await else {
                return Ok(None);
            };
            match frame? {
                Message::Text(text) => {
                    self.received_bytes = self.received_bytes.saturating_add(text.len() as u64);
                    return Ok(Some(text.as_str().to_owned()));
                }
                Message::Close(_) => return Ok(None),
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
                Message::Binary(_) => return Err(SimError::Binary),
            }
        }
    }

    /// Ends the connection, as closing a tab does.
    pub async fn close(mut self) {
        // The server may already have gone.
        self.socket.close(None).await.ok();
    }

    /// Bytes of message text sent and received.
    #[must_use]
    pub fn traffic(&self) -> (u64, u64) {
        (self.sent_bytes, self.received_bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn days_become_the_right_month() {
        assert_eq!(civil(0), (1970, 1));
        // 2024-02-29, a leap day.
        assert_eq!(civil(19_782), (2024, 2));
        // 2026-12-17.
        assert_eq!(civil(20_804), (2026, 12));
    }

    #[tokio::test]
    async fn people_come_in_by_each_server_in_turn_and_by_another_if_theirs_is_gone() {
        let listen = async || tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (one, two) = (listen().await, listen().await);
        let address = |of: &tokio::net::TcpListener| of.local_addr().unwrap().to_string();
        let (first, second) = (address(&one), address(&two));
        let server = Server::new(first.clone()).and(second.clone());
        for (who, by) in [(0, &first), (1, &second), (2, &first)] {
            assert_eq!(server.turn(who).reach().await.unwrap().1, by);
        }
        drop(one);
        assert_eq!(server.reach().await.unwrap().1, second);
        drop(two);
        assert!(server.reach().await.is_err());
    }

    #[test]
    fn simulated_players_are_old_enough_for_any_room() {
        let now = UNIX_EPOCH + Duration::from_hours(20_804 * 24);
        assert_eq!(
            born(30, now),
            Born {
                year: 1995,
                month: 12
            }
        );
    }
}
