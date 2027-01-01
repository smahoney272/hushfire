//! The board for JavaScript. Everything but the seed and the time goes in and out as JSON, in the
//! shapes `packages/engine/src/board.ts` types.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::screen::message::{Place, ViewUpdate};
use hushfire_engine::visibility::Viewer;
use hushfire_schema::changes::SetupChanges;
use hushfire_schema::modifier::{Played, Wish};
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::TeamId;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use hushfire_games::catalog::{self, Catalog, Entry};
use hushfire_games::changes::{Dealing, change};
use hushfire_games::pack::setup_config;
use hushfire_games::sheet::sheet;
use hushfire_games::words::PackWords;

use hushfire_stdlib::setup::SetupConfig;

use crate::board::{self, Board, BoardError};
use crate::relay::Relay;

/// An update for one phone: a seat's, or the public view's when `seat` is left out.
#[derive(Serialize)]
struct Relayed {
    #[serde(skip_serializing_if = "Option::is_none")]
    seat: Option<SeatId>,
    update: ViewUpdate,
}

const fn viewer(seat: Option<u16>) -> Viewer {
    match seat {
        Some(seat) => Viewer::Seat(SeatId(seat)),
        None => Viewer::Public,
    }
}

fn json(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

/// The games this device can play: those that come with the app, and those of packs it has fetched
/// ([ADR 0099](../../../docs/adr/0099-storing-packs.md)).
#[wasm_bindgen(js_name = Catalog)]
#[derive(Debug)]
pub struct WebCatalog(Catalog);

#[wasm_bindgen(js_class = Catalog)]
impl WebCatalog {
    /// Those that come with the app.
    ///
    /// # Errors
    ///
    /// Throws if a built-in pack is broken.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<WebCatalog, JsError> {
        Ok(Self(catalog::built_in()?.clone()))
    }

    /// Adds a fetched pack, in place of any other version of it, and returns its words as `PackWords` in
    /// `packages/engine/src/generated/games.ts` has them.
    ///
    /// # Errors
    ///
    /// Throws if the document isn't what the fingerprint is of, or this version can't play it.
    pub fn add(&mut self, fingerprint: &str, document: &str) -> Result<String, JsError> {
        self.0.replace_stored(fingerprint, document)?;
        json(&PackWords::read(fingerprint, document)?)
    }

    /// The games an instance enabling these offers, as `[{"id", "least", "most"}]`: those it enables
    /// that this device can play, or Folk Werewolf if none.
    ///
    /// # Errors
    ///
    /// Throws if a pack is broken.
    pub fn offered(&self, enabled: Vec<String>) -> Result<String, JsError> {
        json(&board::offered_games(&self.0, &enabled)?)
    }

    /// A game's role sheet, as `RoleSheet` in `packages/engine/src/board.ts` has it: every role its
    /// setup lists, grouped, and the night order. Public facts only.
    ///
    /// # Errors
    ///
    /// Throws if there's no such game or its pack is broken.
    #[wasm_bindgen(js_name = roleSheet)]
    pub fn role_sheet(&self, game: &str) -> Result<String, JsError> {
        let entry = self.find(game)?;
        json(&sheet(game, entry.pack(), entry.setup())?)
    }

    fn find(&self, game: &str) -> Result<&Entry, JsError> {
        let found = self.0.find(game);
        found.ok_or_else(|| BoardError::UnknownGame(game.to_owned()).into())
    }
}

#[wasm_bindgen(js_class = Catalog)]
impl WebCatalog {
    /// A game's setup as its pack has it, for someone to change, as JSON
    /// ([ADR 0102](../../../docs/adr/0102-setups-of-your-own.md)).
    ///
    /// # Errors
    ///
    /// Throws if there's no such game.
    pub fn dealing(&self, game: &str) -> Result<String, JsError> {
        let entry = self.find(game)?;
        json(&Dealing::from(config(entry)?))
    }

    /// Everything that stops a game being played with these changes, as a JSON list.
    ///
    /// # Errors
    ///
    /// Throws if there's no such game or the changes can't be read.
    #[wasm_bindgen(js_name = changeProblems)]
    pub fn change_problems(&self, game: &str, changes: &str) -> Result<String, JsError> {
        let changes: SetupChanges = serde_json::from_str(changes)?;
        let changed = change(config(self.find(game)?)?, &changes);
        json(&changed.err().unwrap_or_default())
    }
}

fn config(entry: &Entry) -> Result<SetupConfig, JsError> {
    setup_config(entry.pack(), entry.setup()).map_err(|error| JsError::new(&error))
}

/// What the Narrator chose for a game about to start.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Chosen {
    modifiers: BTreeSet<Name>,
    /// What players would rather be dealt, by seat.
    wishes: BTreeMap<SeatId, Wish>,
    /// The team each was last on, to make less likely.
    last_teams: BTreeMap<SeatId, TeamId>,
    /// What's changed of the game's setup.
    changes: SetupChanges,
}

/// The words of a game's pack, and the fingerprint it's known by.
#[derive(Serialize)]
struct Worded {
    fingerprint: String,
    words: PackWords,
}

/// A game on this device.
#[wasm_bindgen(js_name = Board)]
#[derive(Debug)]
pub struct WebBoard(Board);

#[wasm_bindgen(js_class = Board)]
impl WebBoard {
    /// Starts a game from the catalog with a Narrator, such as `werewolf`. `seed` is 32 bytes of real randomness and
    /// `now` is in seconds since 1970. `chosen` is JSON: its modifiers, what players would rather be dealt, the team
    /// each was last on and what's changed of its setup.
    ///
    /// # Errors
    ///
    /// Throws if the seed has another length, there's no such game, or it can't be played with
    /// this many or with those modifiers.
    pub fn start(
        catalog: &WebCatalog,
        game: &str,
        seats: u16,
        seed: &[u8],
        now: u32,
        chosen: &str,
    ) -> Result<WebBoard, JsError> {
        let seed = seed
            .try_into()
            .map_err(|_| JsError::new("a seed has 32 bytes"))?;
        let chosen: Chosen = serde_json::from_str(chosen)?;
        let played = Played {
            by: RunBy::Narrator,
            modifiers: chosen.modifiers,
            wishes: chosen.wishes,
            last_teams: chosen.last_teams,
            changes: chosen.changes,
        };
        let entry = catalog.find(game)?;
        Ok(Self(Board::start_from(entry, seats, seed, now, played)?))
    }

    /// Opens a saved game.
    ///
    /// # Errors
    ///
    /// Throws if it can't be read.
    pub fn open(saved: &str) -> Result<WebBoard, JsError> {
        Ok(Self(Board::open(saved)?))
    }

    /// The whole game, secrets included, to keep on this device.
    ///
    /// # Errors
    ///
    /// Throws if it can't be written.
    pub fn save(&self) -> Result<String, JsError> {
        Ok(self.0.save()?)
    }

    /// Takes a game over from the device that ran it until now.
    #[wasm_bindgen(js_name = takeOver)]
    pub fn take_over(&mut self) {
        self.0.take_over();
    }

    /// The words of a fetched pack's game, as `{"fingerprint", "words"}`, or `null` for one that comes with the
    /// app.
    ///
    /// # Errors
    ///
    /// Throws if its pack is broken.
    pub fn words(&self) -> Result<String, JsError> {
        let found = self.0.words()?;
        json(&found.map(|(fingerprint, words)| Worded { fingerprint, words }))
    }

    /// The team each seat is on, for those dealt a role.
    ///
    /// # Errors
    ///
    /// Throws if the log doesn't replay.
    pub fn teams(&self) -> Result<String, JsError> {
        json(&self.0.teams()?)
    }

    /// What the Narrator's screen draws now.
    ///
    /// # Errors
    ///
    /// Throws if the log doesn't replay.
    pub fn show(&self) -> Result<String, JsError> {
        json(&self.0.show()?)
    }

    /// Does something, and says what became of it.
    ///
    /// # Errors
    ///
    /// Throws if the action isn't one the board knows.
    pub fn act(&mut self, action: &str, now: u32) -> Result<String, JsError> {
        json(&self.0.act(serde_json::from_str(action)?, now)?)
    }

    /// Takes an answer given on a player's phone, for their seat, and says what became of it.
    ///
    /// # Errors
    ///
    /// Throws if the answer can't be read.
    #[wasm_bindgen(js_name = answerFor)]
    pub fn answer_for(&mut self, seat: u16, answer: &str, now: u32) -> Result<String, JsError> {
        let given = serde_json::from_str(answer)?;
        json(&self.0.answer(viewer(Some(seat)), &given, now)?)
    }

    /// Forgets written words kept for 30 days by `now`, in seconds since 1970. Says whether any
    /// were forgotten, and so whether to save the game again.
    pub fn forget(&mut self, now: u32) -> bool {
        self.0.forget(now)
    }
}

/// What the board sends players' phones through the server.
#[wasm_bindgen(js_name = Relay)]
#[derive(Debug)]
pub struct WebRelay(Relay);

#[wasm_bindgen(js_class = Relay)]
impl WebRelay {
    /// Starts relaying. `seed` is 32 bytes of real randomness, and `uses` what phones are for, as a
    /// JSON list.
    ///
    /// # Errors
    ///
    /// Throws if the seed has another length or `uses` can't be read.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: &[u8], uses: &str) -> Result<WebRelay, JsError> {
        let seed = seed
            .try_into()
            .map_err(|_| JsError::new("a seed has 32 bytes"))?;
        Ok(Self(Relay::new(seed, serde_json::from_str(uses)?)))
    }

    /// Which of the things a seat has been told its phone shows, as a JSON list of positions.
    ///
    /// # Errors
    ///
    /// Throws if the log doesn't replay.
    pub fn told(&self, board: &WebBoard, seat: u16) -> Result<String, JsError> {
        json(&self.0.told(&board.0, SeatId(seat))?)
    }

    /// What to send to whom now, as `[{"seat"?, "update"}]`.
    ///
    /// # Errors
    ///
    /// Throws if the log doesn't replay.
    pub fn update(&mut self, board: &WebBoard) -> Result<String, JsError> {
        let sent: Vec<Relayed> = self
            .0
            .update(&board.0)?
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
        json(&sent)
    }

    /// What a seat's phone, or the public view when `seat` is left out, needs to catch up from
    /// `have`, a JSON place or `null`.
    ///
    /// # Errors
    ///
    /// Throws if `have` can't be read or the log doesn't replay.
    #[wasm_bindgen(js_name = catchUp)]
    pub fn catch_up(
        &mut self,
        board: &WebBoard,
        seat: Option<u16>,
        have: &str,
    ) -> Result<String, JsError> {
        let have: Option<Place> = serde_json::from_str(have)?;
        json(&self.0.catch_up(&board.0, viewer(seat), have)?)
    }
}
