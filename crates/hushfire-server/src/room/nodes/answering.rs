//! The end of a link at the server that runs the room. It listens on an address of its own, which only the instance's
//! other servers should reach, and lets in only those that show the instance's key.

use std::time::Duration;

use axum::Router;
use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use axum::routing::get;
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use super::super::identity::RoomId;
use super::super::socket::OUTBOX;
use super::super::table::ToTable;
use super::super::{Found, QUEUE, Rooms};
use super::wire::{Answer, FromRoom, LINK_FORMAT, MAX_BYTES, Question, ToRoom, frame};

/// How long the last words of a room that has stopped have to go out.
const LAST_WORDS: Duration = Duration::from_secs(5);

/// Answers the instance's other servers on `listener`, for as long as this one runs.
pub(crate) async fn serve_forever(listener: TcpListener, rooms: Rooms) {
    let app = Router::new()
        .route("/link/{format}/{room}", get(link))
        .with_state(rooms);
    if let Err(error) = axum::serve(listener, app).await {
        tracing::error!(%error, "other servers can't reach this one's rooms any more");
    }
}

async fn link(
    Path((format, room)): Path<(u32, String)>,
    State(rooms): State<Rooms>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let shown = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "));
    let nodes = rooms.nodes();
    if !shown.is_some_and(|key| nodes.is_some_and(|nodes| nodes.lets_in(key))) {
        tracing::warn!("refused a server that didn't show this instance's key");
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if format != LINK_FORMAT {
        tracing::warn!(
            format,
            "refused a server of another version: update them all"
        );
        return StatusCode::NOT_IMPLEMENTED.into_response();
    }
    let Ok(id) = room.parse::<RoomId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Links are never chained: whoever asks looks again for where the room is.
    match rooms.look_for(&id).await {
        Ok(Some(Found::Here(table))) => upgrade
            .max_message_size(MAX_BYTES)
            .max_frame_size(MAX_BYTES)
            .on_upgrade(move |socket| carry(socket, rooms, table)),
        Ok(Some(Found::At(_))) => StatusCode::MISDIRECTED_REQUEST.into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(%error, "a room can't be opened for another server");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

/// Carries messages both ways until the link breaks or the room stops.
async fn carry(socket: WebSocket, rooms: Rooms, table: mpsc::Sender<ToTable>) {
    let patience = rooms.timing().lease;
    let (mut sink, mut stream) = socket.split();
    let (out, mut answers) = mpsc::channel::<Message>(QUEUE);
    let mut writer = tokio::spawn(async move {
        while let Some(message) = answers.recv().await {
            if !matches!(timeout(patience, sink.send(message)).await, Ok(Ok(()))) {
                return;
            }
        }
        // The other side may already have gone.
        let _ = sink.close().await;
    });
    let side = Side { rooms, table, out };
    loop {
        tokio::select! {
            frame = timeout(patience, stream.next()) => match frame {
                Ok(Some(Ok(Message::Text(text)))) => {
                    if !side.hear(&text).await {
                        break;
                    }
                }
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_)))) => {}
                Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) | Err(_) => break,
            },
            () = side.table.closed() => break,
            _ = &mut writer => return,
        }
    }
    if !side.table.is_closed() {
        // Everyone who came by the link is gone with it: their tasks see that, and tell the room.
        writer.abort();
        return;
    }
    // The room has stopped, and each connection still has its last message to come. Closing with something unread could
    // lose what's been written, so the rest is read too.
    drop(side);
    let finished = async { while let Some(Ok(_)) = stream.next().await {} };
    if timeout(LAST_WORDS, finished).await.is_err() {
        writer.abort();
    }
}

struct Side {
    rooms: Rooms,
    table: mpsc::Sender<ToTable>,
    out: mpsc::Sender<Message>,
}

impl Side {
    /// Takes in a message. Returns whether the link carries on.
    async fn hear(&self, text: &str) -> bool {
        let message = match serde_json::from_str(text) {
            Ok(ToRoom::Ask { number, question }) => return self.ask(number, question).await,
            Ok(ToRoom::Said {
                connection,
                message,
            }) => ToTable::Said {
                connection,
                message,
            },
            Ok(ToRoom::Gone { connection }) => ToTable::Gone { connection },
            Ok(ToRoom::Refresh) => ToTable::Refresh,
            Ok(ToRoom::Deleted) => ToTable::Deleted,
            Err(error) => {
                tracing::error!(%error, "another server said something that can't be read");
                return false;
            }
        };
        self.table.send(message).await.is_ok()
    }

    async fn ask(&self, number: u64, question: Question) -> bool {
        // A room goes by what this server last read, and the other may have read something newer.
        if let Err(error) = self.rooms.rules.read().await {
            tracing::error!(%error, "the rules can't be read for another server");
            return say(&self.out, number, Answer::Stopped).await;
        }
        let out = self.out.clone();
        match question {
            Question::Join {
                intro,
                key,
                who,
                account,
                watches,
            } => {
                let Ok(who) = who.read() else {
                    return false;
                };
                let (reply, answer) = oneshot::channel();
                let join = ToTable::Join {
                    intro,
                    key,
                    who,
                    account,
                    watches,
                    reply,
                };
                self.put(join, out, number, answer, Answer::Joined).await
            }
            Question::GiveAccount { key, account, age } => {
                let Ok(age) = age.read() else {
                    return false;
                };
                let (reply, answer) = oneshot::channel();
                let give = ToTable::GiveAccount {
                    key,
                    account,
                    age,
                    reply,
                };
                self.put(give, out, number, answer, Answer::Given).await
            }
            Question::Restore { proof, key } => {
                let (reply, answer) = oneshot::channel();
                let restore = ToTable::Restore { proof, key, reply };
                self.put(restore, out, number, answer, Answer::Restored)
                    .await
            }
            Question::Connect { who, watches, have } => {
                let (outbox, inbox) = mpsc::channel(OUTBOX);
                let (reply, answer) = oneshot::channel();
                let connect = ToTable::Connect {
                    who,
                    watches,
                    have,
                    outbox,
                    reply,
                };
                let sent = self.table.send(connect).await.is_ok();
                let table = self.table.clone();
                tokio::spawn(async move {
                    let connected = answer.await;
                    let connection = match &connected {
                        Ok(Ok((connection, _))) => Some(*connection),
                        _ => None,
                    };
                    let answer = connected.map_or(Answer::Stopped, Answer::Connected);
                    let answered = say(&out, number, answer).await;
                    if let Some(connection) = connection {
                        if answered {
                            pass_on(connection, inbox, &out).await;
                        }
                        // Fails only if the room has stopped, and then it has forgotten this connection.
                        let _ = table.send(ToTable::Gone { connection }).await;
                    }
                });
                sent
            }
        }
    }

    /// Asks the room, and has its answer sent when it comes.
    async fn put<T: Send + 'static>(
        &self,
        asked: ToTable,
        out: mpsc::Sender<Message>,
        number: u64,
        answer: oneshot::Receiver<T>,
        read: fn(T) -> Answer,
    ) -> bool {
        let sent = self.table.send(asked).await.is_ok();
        tokio::spawn(async move {
            say(&out, number, answer.await.map_or(Answer::Stopped, read)).await;
        });
        sent
    }
}

/// Sends an answer. Returns whether the link is still up.
async fn say(out: &mpsc::Sender<Message>, number: u64, answer: Answer) -> bool {
    write(out, &FromRoom::Answer { number, answer }).await
}

async fn write(out: &mpsc::Sender<Message>, message: &FromRoom) -> bool {
    match serde_json::to_string(message) {
        Ok(text) => out.send(Message::Text(text.into())).await.is_ok(),
        Err(error) => {
            tracing::error!(%error, "an answer for another server can't be written");
            false
        }
    }
}

/// Passes on what the room sends a connection, until either is done with it.
async fn pass_on(
    connection: u64,
    mut inbox: mpsc::Receiver<Utf8Bytes>,
    out: &mpsc::Sender<Message>,
) {
    loop {
        tokio::select! {
            text = inbox.recv() => {
                let Some(text) = text else {
                    write(out, &FromRoom::Ended { connection }).await;
                    return;
                };
                let bytes = frame(connection, &text);
                if out.send(Message::Binary(bytes.into())).await.is_err() {
                    return;
                }
            }
            () = out.closed() => return,
        }
    }
}
