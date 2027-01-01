//! This server's end of a link to a room that runs on another.
//!
//! To the rest of the server it looks like the room itself: it takes everything a table takes. When the link breaks,
//! everyone on it is dropped, and their browsers come back and are sent on to wherever the room is by then.

use std::collections::HashMap;
use std::time::Duration;

use axum::extract::ws::Utf8Bytes;
use futures_util::stream::SplitSink;
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{MissedTickBehavior, interval, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::{HeaderValue, header};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::super::SeatRefused;
use super::super::identity::RoomId;
use super::super::protocol::{JoinError, RoomMessage};
use super::super::table::ToTable;
use super::wire::{Answer, FromRoom, MAX_BYTES, Question, ToRoom, read_frame};
use super::{NodesError, link_url};
use crate::config::Secret;

/// How long the other server has to answer.
const DIAL: Duration = Duration::from_secs(3);

/// How long to wait for more of what a room said last.
const LAST_WORDS: Duration = Duration::from_secs(1);

pub(super) type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Opens a link to a room on the server `at` an address.
pub(super) async fn dial(at: &str, room: &RoomId, key: &Secret) -> Result<Socket, NodesError> {
    let away = |reason: String| NodesError::Away {
        address: at.to_owned(),
        reason,
    };
    let url = link_url(at, room).map_err(|error| away(error.to_string()))?;
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|error| away(error.to_string()))?;
    let mut shown = HeaderValue::from_str(&format!("Bearer {}", key.expose()))
        .map_err(|error| away(error.to_string()))?;
    shown.set_sensitive(true);
    request.headers_mut().insert(header::AUTHORIZATION, shown);
    let settings = WebSocketConfig::default()
        .max_message_size(Some(MAX_BYTES))
        .max_frame_size(Some(MAX_BYTES));
    let dialled = tokio_tungstenite::connect_async_with_config(request, Some(settings), true);
    match timeout(DIAL, dialled).await {
        Ok(Ok((socket, _))) => Ok(socket),
        Ok(Err(error)) => Err(away(error.to_string())),
        Err(_) => Err(away(format!("nothing came within {DIAL:?}"))),
    }
}

/// Whoever is waiting for an answer.
enum Waiting {
    Joined(oneshot::Sender<Result<(), JoinError>>),
    Connected {
        outbox: mpsc::Sender<Utf8Bytes>,
        reply: oneshot::Sender<Result<(u64, usize), Box<RoomMessage>>>,
    },
    Given(oneshot::Sender<Result<(), SeatRefused>>),
    Restored(oneshot::Sender<bool>),
}

/// What this end keeps while a link is up.
struct Link {
    sink: SplitSink<Socket, Message>,
    /// How long the other server can say nothing before it's taken as gone.
    patience: Duration,
    asked: u64,
    waiting: HashMap<u64, Waiting>,
    outboxes: HashMap<u64, mpsc::Sender<Utf8Bytes>>,
}

/// Carries messages both ways until the link breaks or the room stops. Whoever is still waiting then asks again.
pub(super) async fn carry(socket: Socket, mut inbox: mpsc::Receiver<ToTable>, patience: Duration) {
    let (sink, mut stream) = socket.split();
    let mut link = Link {
        sink,
        patience,
        asked: 0,
        waiting: HashMap::new(),
        outboxes: HashMap::new(),
    };
    let mut beat = interval(patience / 3);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut heard = tokio::time::Instant::now();
    loop {
        let carried = tokio::select! {
            // Everyone who could say something has gone.
            message = inbox.recv() => match message {
                Some(message) => link.ask(message).await,
                None => None,
            },
            frame = stream.next() => {
                heard = tokio::time::Instant::now();
                match frame {
                    Some(Ok(frame)) => link.hear(frame).await,
                    Some(Err(_)) | None => None,
                }
            }
            _ = beat.tick() => {
                if heard.elapsed() > patience {
                    tracing::warn!("another server has stopped answering");
                    None
                } else {
                    link.send(Message::Ping(Vec::new().into())).await
                }
            }
        };
        if carried.is_none() {
            break;
        }
    }
    // A room that has stopped may not take in any more, and what it said last is still on its way.
    while let Ok(Some(Ok(frame))) = timeout(LAST_WORDS, stream.next()).await {
        if matches!(frame, Message::Binary(_)) {
            link.hear(frame).await;
        }
    }
}

impl Link {
    /// Sends a frame. `None` if the link is broken.
    async fn send(&mut self, message: Message) -> Option<()> {
        timeout(self.patience, self.sink.send(message))
            .await
            .ok()?
            .ok()
    }

    async fn say(&mut self, message: &ToRoom) -> Option<()> {
        match serde_json::to_string(message) {
            Ok(text) => self.send(Message::text(text)).await,
            Err(error) => {
                tracing::error!(%error, "a message for another server can't be written");
                Some(())
            }
        }
    }

    async fn question(&mut self, question: Question, waiting: Waiting) -> Option<()> {
        self.asked += 1;
        let number = self.asked;
        self.waiting.insert(number, waiting);
        self.say(&ToRoom::Ask { number, question }).await
    }

    /// Passes on something for the room.
    async fn ask(&mut self, message: ToTable) -> Option<()> {
        let (question, waiting) = match message {
            ToTable::Join {
                intro,
                key,
                who,
                account,
                watches,
                reply,
            } => {
                let question = Question::Join {
                    intro,
                    key,
                    who: who.into(),
                    account,
                    watches,
                };
                (question, Waiting::Joined(reply))
            }
            ToTable::Connect {
                who,
                watches,
                have,
                outbox,
                reply,
            } => {
                let question = Question::Connect { who, watches, have };
                (question, Waiting::Connected { outbox, reply })
            }
            ToTable::GiveAccount {
                key,
                account,
                age,
                reply,
            } => {
                let age = age.into();
                let question = Question::GiveAccount { key, account, age };
                (question, Waiting::Given(reply))
            }
            ToTable::Restore { proof, key, reply } => {
                (Question::Restore { proof, key }, Waiting::Restored(reply))
            }
            ToTable::Said {
                connection,
                message,
            } => {
                let said = ToRoom::Said {
                    connection,
                    message,
                };
                return self.say(&said).await;
            }
            ToTable::Gone { connection } => {
                self.outboxes.remove(&connection);
                return self.say(&ToRoom::Gone { connection }).await;
            }
            ToTable::Refresh => return self.say(&ToRoom::Refresh).await,
            ToTable::Deleted => return self.say(&ToRoom::Deleted).await,
            // Only a server's own rooms are told this.
            ToTable::Elsewhere => return Some(()),
        };
        self.question(question, waiting).await
    }

    /// Takes in what the room says.
    async fn hear(&mut self, frame: Message) -> Option<()> {
        match frame {
            Message::Binary(bytes) => {
                let (connection, text) = read_frame(&bytes)?;
                let outbox = self.outboxes.get(&connection);
                // As at a table, a browser too slow to keep up is dropped, and catches up when it's back.
                if outbox.is_some_and(|outbox| outbox.try_send(text).is_err()) {
                    self.outboxes.remove(&connection);
                    return self.say(&ToRoom::Gone { connection }).await;
                }
                Some(())
            }
            Message::Text(text) => match serde_json::from_str(&text) {
                Ok(FromRoom::Answer { number, answer }) => self.answer(number, answer).await,
                Ok(FromRoom::Ended { connection }) => {
                    self.outboxes.remove(&connection);
                    Some(())
                }
                Err(error) => {
                    tracing::error!(%error, "another server said something that can't be read");
                    None
                }
            },
            Message::Close(_) => None,
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => Some(()),
        }
    }

    async fn answer(&mut self, number: u64, answer: Answer) -> Option<()> {
        // Whoever asked may have given up waiting.
        match (self.waiting.remove(&number)?, answer) {
            (Waiting::Joined(reply), Answer::Joined(joined)) => {
                let _ = reply.send(joined);
            }
            (Waiting::Connected { outbox, reply }, Answer::Connected(connected)) => {
                let connection = connected.as_ref().ok().map(|(connection, _)| *connection);
                if let Some(connection) = connection {
                    self.outboxes.insert(connection, outbox);
                }
                if let (Err(_), Some(connection)) = (reply.send(connected), connection) {
                    self.outboxes.remove(&connection);
                    return self.say(&ToRoom::Gone { connection }).await;
                }
            }
            (Waiting::Given(reply), Answer::Given(given)) => {
                let _ = reply.send(given);
            }
            (Waiting::Restored(reply), Answer::Restored(right)) => {
                let _ = reply.send(right);
            }
            (_, Answer::Stopped) => {}
            _ => {
                tracing::error!("another server answered a question nobody asked");
                return None;
            }
        }
        Some(())
    }
}
