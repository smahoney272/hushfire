//! One browser's connection to a room.

use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use hushfire_engine::screen::message::{FromScreen, Place, ToScreen, check_format};
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior, interval, interval_at, timeout};

use super::identity::{Credential, KeyHash, RoomId};
use super::protocol::{Closed, Incoming, Outgoing, RoomMessage, RoomRequest};
use super::table::ToTable;
use crate::AppState;
use crate::account::{redeem_ticket, session};

/// The largest message a browser may send, in bytes. The longest are reports: 1,000 characters can
/// take 4,000 bytes.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024;

/// The largest message the board of an in-person game may send, in bytes: it relays whole stories
/// ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)). Anyone else is held to
/// [`MAX_MESSAGE_BYTES`] once the room knows who they are, and before that too.
pub const MAX_BOARD_MESSAGE_BYTES: usize = 1024 * 1024;

/// How much each connection reads at a time, in bytes: enough for nearly every message a browser
/// sends. The WebSocket library's default is 128 KiB, which it fills with zeros on the first read,
/// so every connection held all of it, about 1.5 MiB for a game of 12 (`PERF3` in the build
/// plan). A bigger message, such as a report or a board's, still arrives: room is made for each message's
/// whole length as it comes in.
const READ_BUFFER_BYTES: usize = 4 * 1024;

/// How many messages a slow connection may fall behind before it's dropped. It gets everything
/// it missed when it comes back.
pub(super) const OUTBOX: usize = 64;

/// How long a new connection has to say who it is.
const INTRODUCTION: Duration = Duration::from_secs(10);

/// A connection can send this many messages at once, and then one each [`PACE`]. More wait.
const BURST: u32 = 20;
const PACE: Duration = Duration::from_millis(100);

/// How many checks a connection may leave unanswered before it's taken as gone.
const MISSED_CHECKS: u8 = 2;

/// `GET /rooms/{room}/ws`: upgrades to a room's WebSocket. Who it is comes in the first message
/// and not in the address, because addresses end up in logs.
pub async fn connect(
    Path(room): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgraded(room, false, state, &headers, upgrade)
}

/// `GET /rooms/watch/{link}/ws`: the same, for someone who watches a room from its watch link.
pub async fn watch(
    Path(link): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgraded(link, true, state, &headers, upgrade)
}

fn upgraded(
    link: String,
    watches: bool,
    state: AppState,
    headers: &HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    // Another site can't get a ticket, and couldn't use one if it did (ADR 0026).
    let ours = session::is_ours(&state, headers);
    upgrade
        .max_message_size(MAX_BOARD_MESSAGE_BYTES)
        .read_buffer_size(READ_BUFFER_BYTES)
        .on_upgrade(move |socket| serve(socket, link, watches, state, ours))
}

/// Turns a message into a WebSocket frame's text.
pub(super) fn text(message: &Outgoing) -> Result<Utf8Bytes, serde_json::Error> {
    serde_json::to_string(message).map(Utf8Bytes::from)
}

type Sink = SplitSink<WebSocket, Message>;
type Stream = SplitStream<WebSocket>;

async fn serve(socket: WebSocket, link: String, watches: bool, state: AppState, ours: bool) {
    let rooms = &state.rooms;
    let (mut sink, mut stream) = socket.split();
    let introduced = timeout(INTRODUCTION, introduction(&mut stream)).await;
    let Ok(Some((shown, format, have))) = introduced else {
        return finish(&mut sink, close_code::PROTOCOL).await;
    };
    if let Some(who) = check_format(format) {
        return last_words(&mut sink, &Outgoing::Screen(ToScreen::Update { who })).await;
    }
    let who = match shown {
        Shown::Key(key) => Some(Credential::Key(key)),
        Shown::Ticket(ticket) if ours => {
            match redeem_ticket(&state.valkey, &state.tenant.id, &ticket).await {
                Ok(account) => account.map(Credential::Account),
                Err(error) => {
                    tracing::error!(%error, "a ticket can't be checked");
                    return finish(&mut sink, close_code::AGAIN).await;
                }
            }
        }
        Shown::Ticket(_) => None,
    };
    let (outbox, inbox) = mpsc::channel(OUTBOX);
    let room = if watches {
        rooms.watched(&link).await
    } else {
        Ok(link.parse::<RoomId>().ok())
    };
    let entered = match (room, who) {
        (Err(error), _) => Err(error),
        (Ok(Some(id)), Some(who)) => {
            let enter = |reply| ToTable::Connect {
                who: who.clone(),
                watches,
                have,
                outbox: outbox.clone(),
                reply,
            };
            rooms.ask(&id, enter).await
        }
        _ => Ok(None),
    };
    // Only the room holds it now, so the channel ends when the room is done with this connection.
    drop(outbox);
    match entered {
        Ok(Some((Ok((connection, longest)), table))) => {
            let heartbeat = rooms.timing().heartbeat;
            let limits = Limits { heartbeat, longest };
            talk(&mut sink, &mut stream, inbox, connection, &table, limits).await;
            // Fails only if the room has stopped, and then it has forgotten this connection.
            let _ = table.send(ToTable::Gone { connection }).await;
        }
        Ok(Some((Err(closed), _))) => {
            last_words(&mut sink, &Outgoing::Room(*closed)).await;
        }
        Ok(None) => {
            let reason = Closed::NotFound;
            last_words(&mut sink, &Outgoing::Room(RoomMessage::closed(reason))).await;
        }
        Err(error) => {
            tracing::error!(%error, "a room can't be opened");
            finish(&mut sink, close_code::AGAIN).await;
        }
    }
}

/// What a connection shows to say who it is.
enum Shown {
    /// The key its device was given, hashed.
    Key(KeyHash),
    /// A ticket from a signed-in browser.
    Ticket(String),
}

/// Reads who this is, and what their screen has. `None` if it says anything else first.
async fn introduction(stream: &mut Stream) -> Option<(Shown, u32, Option<Place>)> {
    let shown = match next(stream).await? {
        Incoming::Room(RoomRequest::Enter { key }) => Shown::Key(KeyHash::of(&key)),
        Incoming::Room(RoomRequest::EnterSignedIn { ticket }) => Shown::Ticket(ticket),
        _ => return None,
    };
    let Incoming::Screen(FromScreen::Hello { format, have }) = next(stream).await? else {
        return None;
    };
    Some((shown, format, have))
}

async fn next(stream: &mut Stream) -> Option<Incoming> {
    loop {
        match stream.next().await?.ok()? {
            Message::Text(text) if text.len() > MAX_MESSAGE_BYTES => return None,
            Message::Text(text) => return serde_json::from_str(&text).ok(),
            Message::Ping(_) | Message::Pong(_) => {}
            Message::Binary(_) | Message::Close(_) => return None,
        }
    }
}

/// How often a connection is checked, and the longest message it may send.
#[derive(Debug, Clone, Copy)]
struct Limits {
    heartbeat: Duration,
    longest: usize,
}

/// Passes messages both ways until either side ends.
async fn talk(
    sink: &mut Sink,
    stream: &mut Stream,
    mut inbox: mpsc::Receiver<Utf8Bytes>,
    connection: u64,
    table: &mpsc::Sender<ToTable>,
    limits: Limits,
) {
    // Wait a full heartbeat before the first ping so a client leaving or being removed right after
    // connecting doesn't reply with a pong into a closing socket and lose its closing reason.
    let mut beat = interval_at(Instant::now() + limits.heartbeat, limits.heartbeat);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut unanswered = 0;
    let mut refill = interval(PACE);
    refill.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut allowance = BURST;
    loop {
        tokio::select! {
            message = inbox.recv() => match message {
                Some(message) => {
                    if sink.send(Message::Text(message)).await.is_err() {
                        return;
                    }
                }
                // The room is done with this connection, and has sent its last message.
                None => return finish(sink, close_code::NORMAL).await,
            },
            frame = stream.next(), if allowance > 0 => {
                unanswered = 0;
                match frame {
                    Some(Ok(Message::Text(text))) if text.len() > limits.longest => {
                        return finish(sink, close_code::SIZE).await;
                    }
                    Some(Ok(Message::Text(text))) => {
                        allowance -= 1;
                        if let Ok(message) = serde_json::from_str(&text) {
                            let said = ToTable::Said { connection, message };
                            if table.send(said).await.is_err() {
                                return finish(sink, close_code::AGAIN).await;
                            }
                        } else {
                            tracing::debug!("ignored a message that can't be read");
                        }
                    }
                    Some(Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                }
            },
            _ = refill.tick(), if allowance < BURST => allowance += 1,
            _ = beat.tick() => {
                let check = Message::Ping(Vec::new().into());
                if unanswered > MISSED_CHECKS || sink.send(check).await.is_err() {
                    return;
                }
                unanswered += 1;
            },
        }
    }
}

async fn last_words(sink: &mut Sink, message: &Outgoing) {
    if let Ok(text) = text(message) {
        // If it can't be sent, neither can the close.
        let _ = sink.send(Message::Text(text)).await;
    }
    finish(sink, close_code::NORMAL).await;
}

async fn finish(sink: &mut Sink, code: u16) {
    let reason = Utf8Bytes::from_static("");
    // The other side may already have gone.
    let _ = sink
        .send(Message::Close(Some(CloseFrame { code, reason })))
        .await;
}
