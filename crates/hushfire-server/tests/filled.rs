//! Seats filled with simulated players, so one person can try an online game alone. Only a
//! development build can do it (the `simulated-players` feature, which these tests turn on).
//! Against a real Postgres and Valkey started in containers (Docker must be running).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::time::Duration;

use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_server::AppState;
use hushfire_server::config::OnlineRooms;
use hushfire_server::room::{Rooms, Timing};
use hushfire_sim::client::Server;
use hushfire_sim::player::{Player, Style};
use hushfire_sim::random::Dice;
use hushfire_sim::screen::{Role, Screen};
use hushfire_sim::wire::{RoomRequest, Sent};
use tokio::net::TcpListener;
use tokio::time::{sleep, timeout};

use common::{Database, database};

/// The longest anything here should take.
const LIMIT: Duration = Duration::from_secs(60);

/// Starts a server with rooms on, whose simulated players answer at once, and returns its address
/// and state.
async fn serve(db: &Database, adjust: impl FnOnce(&mut Timing)) -> (Server, AppState) {
    let mut config = db.config.clone();
    config.public.rooms.online = OnlineRooms::InviteOnly;
    let mut state = hushfire_server::prepare(&config).await.unwrap();
    let mut timing = Timing::default();
    adjust(&mut timing);
    let tenant = config.tenant.clone();
    state.rooms = Rooms::new(state.db.clone(), tenant, timing, state.rules.clone())
        .with_simulated(Style::instant());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(hushfire_server::serve(
        listener,
        state.clone(),
        std::future::pending(),
    ));
    (Server::new(address.to_string()), state)
}

/// Opens a room, and connects to it as its Narrator. Returns the room too.
async fn open(server: &Server) -> (Player, String) {
    let opened = server.open("Narrator").await.unwrap();
    let room = opened.room.clone();
    let dice = Dice::new(7, 0);
    let narrator = Player::connect(server, opened, Role::Narrator, dice, Style::instant());
    let mut narrator = narrator.await.unwrap();
    narrator.wait_until(in_lobby, LIMIT).await.unwrap();
    (narrator, room)
}

fn in_lobby(screen: &Screen) -> bool {
    screen.lobby().is_some()
}

fn fill(players: u16) -> Sent {
    Sent::Room(RoomRequest::Fill { players })
}

/// Whether the lobby has `count` players, all of them connected.
fn seated(count: usize) -> impl Fn(&Screen) -> bool {
    move |screen| {
        screen.lobby().is_some_and(|lobby| {
            lobby.players.len() == count && lobby.players.iter().all(|p| p.connected)
        })
    }
}

fn players(screen: &Screen) -> usize {
    screen.lobby().map_or(0, |lobby| lobby.players.len())
}

#[tokio::test]
async fn a_narrator_alone_fills_the_seats_and_plays_one_game_after_another() {
    let db = database().await;
    let (server, _) = serve(&db, |_| {}).await;
    let (mut narrator, _) = open(&server).await;
    let least = narrator.screen().lobby().unwrap().least;
    narrator.send(&fill(least)).await.unwrap();
    narrator
        .wait_until(seated(usize::from(least)), LIMIT)
        .await
        .unwrap();
    let lobby = narrator.screen().lobby().unwrap();
    assert!(
        lobby.players.iter().all(|p| p.name.ends_with("(sim)")),
        "simulated players say what they are: {:?}",
        lobby.players
    );
    // They stay for the next game.
    for game in 1..=2 {
        narrator
            .send(&Sent::Room(RoomRequest::Start))
            .await
            .unwrap();
        narrator
            .wait_until(|s| s.view().is_some(), LIMIT)
            .await
            .unwrap();
        timeout(LIMIT, narrator.play())
            .await
            .unwrap_or_else(|_| panic!("game {game} didn't end"))
            .unwrap();
        let view = narrator.screen().view().unwrap();
        assert!(view.table.winner.is_some(), "game {game} has a winner");
        narrator
            .send(&Sent::Room(RoomRequest::Lobby))
            .await
            .unwrap();
        narrator
            .wait_until(seated(usize::from(least)), LIMIT)
            .await
            .unwrap();
    }
    narrator
        .send(&Sent::Room(RoomRequest::Close))
        .await
        .unwrap();
}

/// _Low Tide_, the Narrator-led conformance script, plays to the end through the server: the
/// Narrator deals by hand and makes every choice the night and the day leave to them, and the
/// players answer what they're asked, by night and by day.
#[tokio::test]
async fn a_whole_game_of_low_tide_plays_through_the_server() {
    let mut db = database().await;
    db.config.public.content.enabled_games = vec!["low-tide".to_owned()];
    let (server, _) = serve(&db, |_| {}).await;
    let opened = server.open_for("Narrator", "low-tide").await.unwrap();
    let dice = Dice::new(11, 0);
    let mut narrator = Player::connect(&server, opened, Role::Narrator, dice, Style::instant())
        .await
        .unwrap();
    narrator.wait_until(in_lobby, LIMIT).await.unwrap();
    let lobby = narrator.screen().lobby().unwrap();
    assert_eq!(
        (lobby.game.as_str(), lobby.least, lobby.most),
        ("low-tide", 5, 10)
    );
    narrator.send(&fill(7)).await.unwrap();
    narrator.wait_until(seated(7), LIMIT).await.unwrap();
    narrator
        .send(&Sent::Room(RoomRequest::Start))
        .await
        .unwrap();
    narrator
        .wait_until(|s| s.view().is_some(), LIMIT)
        .await
        .unwrap();
    // Dealt seat by seat at random, the table could have no wisp and end at once, so the
    // Narrator deals from the setup's counts first.
    narrator
        .answer(PromptAnswer {
            prompt: PromptId("deal-roles".to_owned()),
            for_seat: None,
            answer: Answer::Acknowledge,
        })
        .await
        .unwrap();
    narrator
        .wait_until(
            |s| {
                let assigns = s
                    .prompts()
                    .iter()
                    .filter(|p| p.label.as_str() == "assign-role");
                assigns.clone().count() == 7 && assigns.into_iter().all(|p| p.current.is_some())
            },
            LIMIT,
        )
        .await
        .unwrap();
    // The Narrator plays at random, and could give out other roles before the reveal, leaving no
    // wisp, so that the game ends at the first dawn. It reveals the deal as dealt instead.
    narrator
        .answer(PromptAnswer {
            prompt: PromptId("reveal-roles".to_owned()),
            for_seat: None,
            answer: Answer::Acknowledge,
        })
        .await
        .unwrap();
    narrator
        .wait_until(
            |s| {
                !s.prompts()
                    .iter()
                    .any(|p| p.label.as_str() == "assign-role")
            },
            LIMIT,
        )
        .await
        .unwrap();
    timeout(LIMIT, narrator.play())
        .await
        .unwrap_or_else(|_| panic!("the game didn't end"))
        .unwrap();
    let view = narrator.screen().view().unwrap();
    assert!(view.table.winner.is_some(), "the game has a winner");
    let story: Vec<&str> = narrator
        .screen()
        .story()
        .iter()
        .map(|line| line.text.key.as_str())
        .collect();
    // Whether anyone throws the harpoon depends on the dice, so day actions aren't asked for here.
    // The scenarios and the stdlib's day-action tests cover them.
    for part in ["phase-began-night", "phase-began-day", "told-bluffs"] {
        assert!(story.contains(&part), "no {part} in {story:?}");
    }
}

#[tokio::test]
async fn only_the_narrator_can_fill_seats_and_only_as_far_as_the_room_has_them() {
    let db = database().await;
    let (server, _) = serve(&db, |_| {}).await;
    let (mut narrator, room) = open(&server).await;
    let admission = server.join(&room, "Ana").await.unwrap();
    let role = Role::Player("Ana".to_owned());
    let dice = Dice::new(7, 1);
    let mut ana = Player::connect(&server, admission, role, dice, Style::instant())
        .await
        .unwrap();
    ana.wait_until(in_lobby, LIMIT).await.unwrap();
    narrator.wait_until(seated(1), LIMIT).await.unwrap();
    assert!(
        narrator.screen().lobby().unwrap().fill,
        "the Narrator is told"
    );
    assert!(!ana.screen().lobby().unwrap().fill, "a player isn't told");

    // A player asking is ignored.
    ana.send(&fill(3)).await.unwrap();
    narrator.drain(Duration::from_millis(500)).await.unwrap();
    assert_eq!(players(narrator.screen()), 1);

    // Asking for more than there are seats fills the rest.
    let most = narrator.screen().lobby().unwrap().most;
    narrator.send(&fill(most)).await.unwrap();
    narrator
        .wait_until(seated(usize::from(most)), LIMIT)
        .await
        .unwrap();
    narrator.drain(Duration::from_millis(500)).await.unwrap();
    assert_eq!(players(narrator.screen()), usize::from(most));
    assert!(ana.screen().lobby().unwrap().players.len() <= usize::from(most));

    // Taken out, a simulated player stays out.
    let last = narrator
        .screen()
        .lobby()
        .unwrap()
        .players
        .last()
        .unwrap()
        .id;
    let remove = RoomRequest::Remove { person: last };
    narrator.send(&Sent::Room(remove)).await.unwrap();
    narrator
        .wait_until(seated(usize::from(most) - 1), LIMIT)
        .await
        .unwrap();
    narrator.drain(Duration::from_secs(1)).await.unwrap();
    assert_eq!(players(narrator.screen()), usize::from(most) - 1);
    narrator
        .send(&Sent::Room(RoomRequest::Close))
        .await
        .unwrap();
}

#[tokio::test]
async fn simulated_players_dont_keep_a_room_open_once_everyone_else_has_gone() {
    let db = database().await;
    let (server, state) = serve(&db, |timing| timing.idle = Duration::from_secs(1)).await;
    let (mut narrator, _) = open(&server).await;
    narrator.send(&fill(5)).await.unwrap();
    narrator.wait_until(seated(5), LIMIT).await.unwrap();
    assert_eq!(state.rooms.open_rooms(), 1);
    narrator.leave().await;
    let closed = async {
        while state.rooms.open_rooms() > 0 {
            sleep(Duration::from_millis(100)).await;
        }
    };
    timeout(LIMIT, closed).await.expect("the room stops");
    // Nor do they open it again.
    sleep(Duration::from_secs(2)).await;
    assert_eq!(state.rooms.open_rooms(), 0);
}
