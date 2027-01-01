//! Plays a few games of everything in the catalog at random, and writes what happened as lines of
//! JSON. `packages/engine/same.mjs` plays them again in the WebAssembly the app ships, and checks
//! that it all comes out the same:
//!
//! ```sh
//! pnpm test:same
//! ```

#![allow(
    clippy::disallowed_methods,
    reason = "this writes to another program; it isn't part of the pure crate"
)]

use std::error::Error;
use std::io::{self, BufWriter, Write};

use hushfire_board::relay::Relay;
use hushfire_board::{Action, Board, Played, catalog};
use hushfire_engine::id::SeatId;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::{Outcome, PromptAnswer, ViewUpdate};
use hushfire_engine::screen::phone::PhoneUse;
use hushfire_engine::screen::prompt::Standing;
use hushfire_engine::screen::view::Status;
use hushfire_engine::visibility::Viewer;
use serde::Serialize;

const NOON: u32 = 1_800_000_000;
const MOST_STEPS: u32 = 150;

/// The Narrator's buttons that move a game on.
const ONWARDS: [&str; 8] = [
    "reveal",
    "redeal",
    "begin-waking",
    "close-slot",
    "end-night",
    "close-vote",
    "end-voting",
    "advance",
];

/// A line of what's written. What screens and phones are sent is text, so that it's compared to the
/// letter.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Line<'a> {
    Start {
        game: &'a str,
        seats: u16,
        seed: [u8; 32],
        now: u32,
        show: String,
        sent: String,
    },
    Step {
        /// The seat whose phone answers, or the Narrator's device when it's left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        seat: Option<SeatId>,
        /// What's done, or a phone's answer.
        does: String,
        now: u32,
        outcome: String,
        show: String,
        sent: String,
    },
    End {
        save: String,
        over: bool,
    },
}

/// The same as `web::Relayed`, which is only built for WebAssembly.
#[derive(Serialize)]
struct Relayed {
    #[serde(skip_serializing_if = "Option::is_none")]
    seat: Option<SeatId>,
    update: ViewUpdate,
}

/// What to try next, picked by a small generator (`SplitMix64`) so that each run plays the same games.
struct Picks(u64);

impl Picks {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let most = u64::try_from(most).unwrap_or(1).max(1);
        usize::try_from(z % most).unwrap_or_default()
    }

    fn of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.below(all.len())).cloned()
    }
}

/// Something to try, and who does it.
enum Try {
    Answer(Viewer, PromptAnswer),
    Do(Action),
}

fn choose(board: &Board, seats: u16, picks: &mut Picks) -> Result<Option<Try>, Box<dyn Error>> {
    let mut seat = || SeatId(u16::try_from(picks.below(seats.into())).unwrap_or_default());
    let (one, another) = (seat(), seat());
    match picks.below(40) {
        0 => return Ok(Some(Try::Do(Action::Undo))),
        1 => {
            let alive = picks.below(2) == 0;
            return Ok(Some(Try::Do(Action::SetAlive { seat: one, alive })));
        }
        2 => {
            let after = Some(another);
            return Ok(Some(Try::Do(Action::Move { seat: one, after })));
        }
        _ => {}
    }
    let authority = board.authority()?;
    let open = check::open_answers(&authority);
    let narrator = authority
        .view(Viewer::Truth)
        .narrator
        .ok_or("no Narrator")?;
    // Mostly what the game is waiting for, then what moves it on, so that games get somewhere.
    let waiting: Vec<_> = narrator
        .seats
        .iter()
        .flat_map(|seat| {
            seat.you
                .prompts
                .iter()
                .map(move |prompt| (seat.seat, prompt))
        })
        .filter(|(_, prompt)| prompt.standing == Standing::Asked && prompt.current.is_none())
        .map(|(seat, prompt)| (Viewer::Seat(seat), &prompt.id))
        .collect();
    let onwards: Vec<_> = narrator
        .prompts
        .iter()
        .filter(|prompt| ONWARDS.contains(&prompt.label.as_str()))
        .map(|prompt| (Viewer::Truth, &prompt.id))
        .collect();
    let wanted = if waiting.is_empty() { onwards } else { waiting };
    let useful: Vec<_> = open
        .iter()
        .filter(|(by, answer)| wanted.contains(&(*by, &answer.prompt)))
        .cloned()
        .collect();
    let from = if useful.is_empty() || picks.below(8) == 0 {
        &open
    } else {
        &useful
    };
    Ok(picks.of(from).map(|(by, answer)| Try::Answer(by, answer)))
}

fn show(board: &Board) -> Result<String, Box<dyn Error>> {
    Ok(serde_json::to_string(&board.show()?)?)
}

fn sent(relay: &mut Relay, board: &Board) -> Result<String, Box<dyn Error>> {
    let sent: Vec<_> = relay
        .update(board)?
        .into_iter()
        .filter_map(|(viewer, update)| match viewer {
            Viewer::Seat(seat) => Some(Relayed {
                seat: Some(seat),
                update,
            }),
            Viewer::Public => Some(Relayed { seat: None, update }),
            Viewer::Truth => None,
        })
        .collect();
    Ok(serde_json::to_string(&sent)?)
}

fn play(
    entry: &catalog::Entry,
    seats: u16,
    number: u8,
    write: &mut impl FnMut(&Line<'_>) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let seed = [number; 32];
    let mut picks = Picks(number.into());
    let mut now = NOON;
    let mut board = Board::start_from(entry, seats, seed, now, Played::default())?;
    let mut relay = Relay::new(seed, PhoneUse::ALL.into());
    write(&Line::Start {
        game: entry.id(),
        seats,
        seed,
        now,
        show: show(&board)?,
        sent: sent(&mut relay, &board)?,
    })?;
    let over = |board: &Board| -> Result<bool, Box<dyn Error>> {
        Ok(board.authority()?.view(Viewer::Public).table.status == Status::Ended)
    };
    for _ in 0..MOST_STEPS {
        if over(&board)? {
            break;
        }
        let Some(tried) = choose(&board, seats, &mut picks)? else {
            break;
        };
        now += u32::try_from(picks.below(20))?;
        let (seat, does, outcome): (_, _, Outcome) = match tried {
            Try::Answer(Viewer::Seat(seat), answer) => {
                let does = serde_json::to_string(&answer)?;
                (
                    Some(seat),
                    does,
                    board.answer(Viewer::Seat(seat), &answer, now)?,
                )
            }
            Try::Answer(_, answer) => {
                let action = Action::Answer(answer);
                (
                    None,
                    serde_json::to_string(&action)?,
                    board.act(action, now)?,
                )
            }
            Try::Do(action) => (
                None,
                serde_json::to_string(&action)?,
                board.act(action, now)?,
            ),
        };
        write(&Line::Step {
            seat,
            does,
            now,
            outcome: serde_json::to_string(&outcome)?,
            show: show(&board)?,
            sent: sent(&mut relay, &board)?,
        })?;
    }
    write(&Line::End {
        save: board.save()?,
        over: over(&board)?,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut out = BufWriter::new(io::stdout().lock());
    let mut write = |line: &Line<'_>| -> Result<(), Box<dyn Error>> {
        serde_json::to_writer(&mut out, line)?;
        out.write_all(b"\n")?;
        Ok(())
    };
    let mut number = 0;
    for entry in catalog::built_in()?.games() {
        let limits = hushfire_board::board::player_limits(entry)?;
        for seats in [limits.least, u16::midpoint(limits.least, limits.most)] {
            number += 1;
            play(entry, seats, number, &mut write)?;
        }
    }
    out.flush()?;
    Ok(())
}
