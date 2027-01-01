//! What servers say to each other over a link ([ADR 0170](../../../../../docs/adr/0170-rooms-on-several-servers.md)).
//!
//! It's what a room is asked and answers on one server, written as JSON, but for what a room sends a browser: that's
//! already text, so it goes as it is in a binary frame after the connection's number.

use axum::extract::ws::Utf8Bytes;
use hushfire_engine::screen::message::Place;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::super::SeatRefused;
use super::super::identity::{Credential, KeyHash};
use super::super::protocol::{Incoming, Introduction, JoinError, RoomMessage};
use crate::safety::{Age, AgeBand, AgeGiven, Country, Person, UnknownValue};

/// The version of these messages. Raise it whenever they change, or a room's do in a way that an older server would
/// misread: servers whose versions differ don't link.
pub(super) const LINK_FORMAT: u32 = 1;

/// The longest message either side sends. The board of an in-person game relays whole stories of up to 1 MiB, which
/// quoting makes longer.
pub(super) const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Someone's age, written down as it's stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct WireAge {
    band: String,
    given: String,
}

impl From<Age> for WireAge {
    fn from(age: Age) -> Self {
        Self {
            band: age.band.as_str().to_owned(),
            given: age.given.as_str().to_owned(),
        }
    }
}

impl WireAge {
    pub(super) fn read(&self) -> Result<Age, UnknownValue> {
        Ok(Age {
            band: AgeBand::parse(&self.band)?,
            given: AgeGiven::parse(&self.given)?,
        })
    }
}

/// Someone who's joining, as the policy sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct WirePerson {
    age: WireAge,
    account_hours: Option<u32>,
    banned: bool,
    held: bool,
    country: Option<Country>,
}

impl From<Person> for WirePerson {
    fn from(who: Person) -> Self {
        let Person {
            age,
            account_hours,
            banned,
            held,
            country,
        } = who;
        Self {
            age: age.into(),
            account_hours,
            banned,
            held,
            country,
        }
    }
}

impl WirePerson {
    pub(super) fn read(&self) -> Result<Person, UnknownValue> {
        Ok(Person {
            age: self.age.read()?,
            account_hours: self.account_hours,
            banned: self.banned,
            held: self.held,
            country: self.country,
        })
    }
}

/// Something asked of a room, which the other side answers with the same number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Question {
    Join {
        intro: Introduction,
        key: KeyHash,
        who: WirePerson,
        account: Option<Uuid>,
        watches: bool,
    },
    Connect {
        who: Credential,
        watches: bool,
        have: Option<Place>,
    },
    GiveAccount {
        key: KeyHash,
        account: Uuid,
        age: WireAge,
    },
    Restore {
        proof: KeyHash,
        key: KeyHash,
    },
}

/// What a server says to the one that runs a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum ToRoom {
    Ask { number: u64, question: Question },
    Said { connection: u64, message: Incoming },
    Gone { connection: u64 },
    Refresh,
    Deleted,
}

/// How a room answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Answer {
    Joined(Result<(), JoinError>),
    /// A connection's number, and the longest message it may send.
    Connected(Result<(u64, usize), Box<RoomMessage>>),
    Given(Result<(), SeatRefused>),
    Restored(bool),
    /// The room stopped first, so it's asked again.
    Stopped,
}

/// What the server that runs a room says back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum FromRoom {
    Answer {
        number: u64,
        answer: Answer,
    },
    /// The room is done with a connection.
    Ended {
        connection: u64,
    },
}

/// Text for a connection, as a frame's bytes.
pub(super) fn frame(connection: u64, text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + text.len());
    bytes.extend_from_slice(&connection.to_be_bytes());
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

/// Which connection a frame is for, and the text.
pub(super) fn read_frame(bytes: &[u8]) -> Option<(u64, Utf8Bytes)> {
    let (connection, text) = bytes.split_first_chunk()?;
    let text = std::str::from_utf8(text).ok()?;
    Some((u64::from_be_bytes(*connection), Utf8Bytes::from(text)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn there_and_back(message: &ToRoom) {
        let text = serde_json::to_string(message).unwrap();
        assert_eq!(serde_json::from_str::<ToRoom>(&text).unwrap(), *message);
    }

    #[test]
    fn what_a_browser_says_arrives_as_it_was_said() {
        for said in [
            json!({ "hello": { "format": 7, "have": null } }),
            json!({ "act": { "reference": 3, "action": { "time-up": { "deadline": "day" } } } }),
            json!({ "enter": { "key": "k" } }),
            json!("start"),
        ] {
            let message: Incoming = serde_json::from_value(said).unwrap();
            there_and_back(&ToRoom::Said {
                connection: 4,
                message,
            });
        }
    }

    #[test]
    fn someone_joining_arrives_as_the_policy_saw_them() {
        for band in AgeBand::ALL {
            let given = AgeGiven::Declared;
            let who = Person {
                account_hours: Some(30),
                held: true,
                country: Country::parse("GB").ok(),
                ..Person::guest(Age { band, given })
            };
            let text = serde_json::to_string(&WirePerson::from(who)).unwrap();
            let read: WirePerson = serde_json::from_str(&text).unwrap();
            assert_eq!(read.read().unwrap(), who);
        }
    }

    #[test]
    fn a_frame_says_whose_it_is() {
        let bytes = frame(258, "héllo");
        let (connection, text) = read_frame(&bytes).unwrap();
        assert_eq!((connection, text.as_str()), (258, "héllo"));
        assert!(read_frame(&bytes[..7]).is_none());
        assert!(read_frame(&[0, 0, 0, 0, 0, 0, 0, 1, 0xff]).is_none());
    }
}
