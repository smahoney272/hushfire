//! Scripted players: a scenario file played against the real server.
//!
//! The scenario is first run by the scenario runner, which checks its expectations against the
//! engine three ways. Then simulated people open a room, sit in the scenario's seats and play its
//! steps through their own screens, while the engine plays the same steps beside them. After
//! every step each screen must have been sent exactly the updates the engine's feeds would send
//! it, and must show exactly the view and story the engine gives that viewer. So what the
//! scenario expects of the engine holds for what the server sends, and nothing reaches a screen
//! that its viewer couldn't see.
//!
//! Each step is sent as an answer to a prompt on the actor's own screen. A scripted player can
//! only do what its screen offers: the engine only works out which answer a step stands for.

use std::time::Duration;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check::answers;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::Prompt;
use hushfire_engine::visibility::Viewer;
use hushfire_games::catalog;
use hushfire_scenario::format::{Act, Scenario};
use hushfire_scenario::game::{self, GameDef};
use hushfire_scenario::phrase::{self, Action, SeatTable};
use hushfire_scenario::run::{self, RunError};
use thiserror::Error;

use crate::SimError;
use crate::client::Server;
use crate::player::{Player, Style};
use crate::random::Dice;
use crate::screen::{Role, Screen};
use crate::wire::{RoomRequest, Sent};

/// The game the server's rooms play.
const ROOM_GAME: &str = "werewolf";

/// How long a screen may take to be sent what's expected. It only ends a run that's stuck: a busy computer
/// can be ten times slower than a quiet one.
const WAIT: Duration = Duration::from_mins(1);

/// How long nothing must arrive, at the end, for the screens to be taken as up to date.
const QUIET: Duration = Duration::from_millis(200);

/// Why a scenario can't be played against a server, or didn't play the same there.
#[derive(Debug, Error)]
pub enum ScriptError {
    /// The scenario fails against the engine alone.
    #[error("the scenario fails against the engine: {0}")]
    Run(#[from] RunError),
    /// The scenario does something a server can't be asked to.
    #[error("the scenario can't be played on a server: {0}")]
    Unsupported(String),
    /// The game can't be built.
    #[error("the game can't be built: {0}")]
    Game(String),
    /// A step isn't offered by the actor's screen, though the engine accepts it.
    #[error("\"{0}\" isn't offered on the actor's screen")]
    NotOffered(String),
    /// The server and the engine disagree about whether a step counts.
    #[error("\"{action}\": the server said {server:?}, the engine {engine:?}")]
    Outcome {
        /// The step.
        action: String,
        /// What the server said.
        server: Outcome,
        /// What the engine said.
        engine: Outcome,
    },
    /// A screen was sent something other than what the engine would send it.
    #[error("after \"{after}\", {who}'s screen {what}")]
    Differs {
        /// The last step played.
        after: String,
        /// Whose screen.
        who: String,
        /// How it differs.
        what: String,
    },
}

/// What a scenario did on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The scenario's name.
    pub name: String,
    /// Steps sent to the server.
    pub sent: usize,
    /// Steps that must be refused and that no screen offers, so they can't be sent at all.
    pub unsendable: usize,
    /// Screens compared with the engine, counted once per screen per step.
    pub compared: usize,
}

/// One step, understood.
struct Step {
    text: String,
    input: Input,
    refused: bool,
}

/// Plays the scenario in `text` against `server`, and checks every screen against the engine.
///
/// # Errors
///
/// Returns a [`ScriptError`], inside a [`SimError`], if the scenario fails against the engine,
/// can't be played on a server, or plays differently there; or another [`SimError`] if a message
/// has a problem or the server can't be reached.
pub async fn play(server: &Server, text: &str) -> Result<Report, SimError> {
    let scenario = Scenario::from_yaml(text).map_err(|e| ScriptError::Run(e.into()))?;
    let games = game::builtin().map_err(|e| ScriptError::Game(e.to_string()))?;
    run::run(&scenario, &games).map_err(ScriptError::from)?;
    let (names, steps) = understand(&scenario, &games)?;
    let seats = u16::try_from(names.len()).map_err(|_| unsupported("too many seats"))?;
    let game = catalog::built_in()
        .map_err(|e| ScriptError::Game(e.to_string()))?
        .find(ROOM_GAME)
        .ok_or_else(|| unsupported("its game isn't built in"))?
        .build(seats)
        .map_err(|e| ScriptError::Game(e.to_string()))?;
    let mut table = Table::open(server, &game, &names).await?;
    let mut report = Report {
        name: scenario.name.clone(),
        sent: 0,
        unsendable: 0,
        compared: 0,
    };
    report.compared += table.compare("the game starts").await?;
    for step in &steps {
        let Some((viewer, answer)) = table.translate(step) else {
            if step.refused {
                report.unsendable += 1;
                continue;
            }
            return Err(ScriptError::NotOffered(step.text.clone()).into());
        };
        table.send(step, viewer, answer).await?;
        report.sent += 1;
        report.compared += table.compare(&step.text).await?;
    }
    table.close().await?;
    Ok(report)
}

fn unsupported(why: &str) -> ScriptError {
    ScriptError::Unsupported(why.to_owned())
}

/// The seat names, and every step as an input.
fn understand(
    scenario: &Scenario,
    games: &[GameDef],
) -> Result<(Vec<String>, Vec<Step>), ScriptError> {
    if scenario.game != ROOM_GAME {
        return Err(unsupported("rooms play only Folk Werewolf"));
    }
    if scenario.seats.0.iter().any(|s| !s.setup.is_empty()) {
        return Err(unsupported(
            "its setup needs a seed, and a server deals with its own",
        ));
    }
    let names: Vec<String> = scenario.seats.0.iter().map(|s| s.name.clone()).collect();
    let def = games
        .iter()
        .find(|g| g.name == scenario.game)
        .ok_or_else(|| unsupported("its game isn't built in"))?;
    let seats = SeatTable::new(names.iter().map(String::as_str))
        .map_err(|e| ScriptError::Unsupported(e.to_string()))?;
    let mut steps = Vec::new();
    for act in scenario.steps.iter().flat_map(|s| &s.acts) {
        let text = act.text().to_owned();
        let action = phrase::action(&text, &def.vocabulary, &seats)
            .map_err(|e| ScriptError::Unsupported(e.to_string()))?;
        let input = match action {
            Action::RewindTo(_) => return Err(unsupported("the Narrator goes back")),
            Action::Seat { .. } => return Err(unsupported("someone is seated mid-game")),
            Action::Inputs(_) => return Err(unsupported("the Narrator gives a drop-in role")),
            Action::Input(Input::TimerFired { .. }) => {
                return Err(unsupported("a timer runs out, and the server keeps time"));
            }
            Action::Input(
                Input::Advance { by: Actor::Host }
                | Input::Command(Command {
                    actor: Actor::Host, ..
                }),
            ) => return Err(unsupported("rooms have no host")),
            Action::Input(input) => input,
        };
        let refused = matches!(act, Act::Refused { .. });
        steps.push(Step {
            text,
            input,
            refused,
        });
    }
    Ok((names, steps))
}

/// The people at the table, and the engine playing beside them.
struct Table<'g> {
    narrator: Player,
    players: Vec<Player>,
    names: Vec<String>,
    game: &'g Game,
    engine: Authority<'g>,
    feeds: Feeds,
    /// How many views each viewer should have been sent: the Narrator, then each seat.
    expected: Vec<u64>,
}

impl<'g> Table<'g> {
    /// Opens a room, seats everyone in the scenario's order, and starts the game on the server
    /// and in the engine.
    async fn open(server: &Server, game: &'g Game, names: &[String]) -> Result<Self, SimError> {
        let style = Style::instant();
        let opened = server.open("Narrator").await?;
        let room = opened.room.clone();
        let dice = || Dice::new(0, 0);
        let narrator = Player::connect(server, opened, Role::Narrator, dice(), style.clone());
        let mut narrator = narrator.await?;
        let mut players = Vec::new();
        for name in names {
            let admission = server.join(&room, name).await?;
            let role = Role::Player(name.clone());
            players.push(Player::connect(server, admission, role, dice(), style.clone()).await?);
        }
        let ready = |screen: &Screen| {
            screen.lobby().is_some_and(|lobby| {
                lobby.players.len() == names.len() && lobby.players.iter().all(|p| p.connected)
            })
        };
        narrator.wait_until(ready, WAIT).await?;
        let size = narrator.screen().lobby().map(|l| l.least..=l.most);
        if !size.is_some_and(|size| size.contains(&u16::try_from(names.len()).unwrap_or(0))) {
            return Err(unsupported("rooms can't seat that many").into());
        }
        narrator.send(&Sent::Room(RoomRequest::Start)).await?;

        let mut engine = Authority::new(game, Seed::from_u64(0), AuthorityEpoch(0), None);
        engine
            .submit(Input::Start)
            .map_err(|e| ScriptError::Game(e.to_string()))?;
        let mut feeds = Feeds::new();
        let mut table = Self {
            narrator,
            players,
            names: names.to_vec(),
            game,
            engine,
            feeds: Feeds::new(),
            expected: vec![1; names.len() + 1],
        };
        for viewer in table.viewers() {
            feeds.join(&table.engine, viewer, None, 0);
        }
        table.feeds = feeds;
        Ok(table)
    }

    /// The Narrator, then each seat.
    fn viewers(&self) -> Vec<Viewer> {
        let seats = (0..self.names.len()).filter_map(|n| u16::try_from(n).ok());
        let seats = seats.map(|n| Viewer::Seat(SeatId(n)));
        std::iter::once(Viewer::Truth).chain(seats).collect()
    }

    fn person(&mut self, viewer: Viewer) -> Option<&mut Player> {
        match viewer {
            Viewer::Truth => Some(&mut self.narrator),
            Viewer::Seat(seat) => self.players.get_mut(usize::from(seat.0)),
            Viewer::Public => None,
        }
    }

    fn name(&self, viewer: Viewer) -> String {
        match viewer {
            Viewer::Seat(seat) => self
                .names
                .get(usize::from(seat.0))
                .cloned()
                .unwrap_or_default(),
            Viewer::Truth => "the Narrator".to_owned(),
            Viewer::Public => "the public".to_owned(),
        }
    }

    /// The answer on the actor's own screen that stands for a step, if their screen offers one.
    fn translate(&mut self, step: &Step) -> Option<(Viewer, PromptAnswer)> {
        let actor = match &step.input {
            Input::Advance { by } => by,
            Input::Command(command) => &command.actor,
            _ => return None,
        };
        let (viewer, screen) = match actor {
            Actor::Facilitator => (Viewer::Truth, self.narrator.screen()),
            Actor::Seat(seat) => (
                Viewer::Seat(*seat),
                self.players.get(usize::from(seat.0))?.screen(),
            ),
            Actor::Host | Actor::Policy(_) => return None,
        };
        let candidates = offered(screen);
        candidates
            .into_iter()
            .find(|answer| {
                let input =
                    self.game
                        .respond(self.engine.log(), self.engine.state(), viewer, answer);
                input.as_ref() == Ok(&step.input)
            })
            .map(|answer| (viewer, answer))
    }

    /// Sends a step from the actor's screen and plays it in the engine, which must agree on
    /// whether it counts.
    async fn send(
        &mut self,
        step: &Step,
        viewer: Viewer,
        answer: PromptAnswer,
    ) -> Result<(), SimError> {
        let engine = match self.engine.answer(viewer, &answer) {
            Ok(_) => Outcome::Accepted,
            Err(error) => Outcome::Refused {
                reason: error.reason(),
            },
        };
        let person = self.person(viewer).ok_or(SimError::NotConnected)?;
        let before = person.screen().replies().len();
        person.answer(answer).await?;
        let replied = |screen: &Screen| screen.replies().len() > before;
        person.wait_until(replied, WAIT).await?;
        let server = person.screen().replies().last().cloned();
        let server = server.ok_or(SimError::NotConnected)?;
        if server != engine {
            let action = step.text.clone();
            return Err(ScriptError::Outcome {
                action,
                server,
                engine,
            }
            .into());
        }
        let mut edition = 0;
        let updates = self.feeds.update(&self.engine, || {
            edition += 1;
            edition
        });
        for (viewer, _) in updates {
            let index = match viewer {
                Viewer::Truth => Some(0),
                Viewer::Seat(seat) => Some(usize::from(seat.0) + 1),
                Viewer::Public => None,
            };
            if let Some(count) = index.and_then(|i| self.expected.get_mut(i)) {
                *count += 1;
            }
        }
        Ok(())
    }

    /// Waits until every screen has been sent as many views as the engine's feeds sent, and
    /// checks that each shows what the engine gives that viewer. Returns how many it compared.
    async fn compare(&mut self, after: &str) -> Result<usize, SimError> {
        let viewers = self.viewers();
        for (viewer, expected) in viewers.iter().zip(self.expected.clone()) {
            let who = self.name(*viewer);
            let differs = |what: String| ScriptError::Differs {
                after: after.to_owned(),
                who: who.clone(),
                what,
            };
            let (view, story) = (self.engine.view(*viewer), self.engine.story(*viewer));
            let person = self.person(*viewer).ok_or(SimError::NotConnected)?;
            let sent = |screen: &Screen| screen.views() >= expected;
            person.wait_until(sent, WAIT).await?;
            let screen = person.screen();
            if screen.views() != expected {
                let what = format!("was sent {} views, not {expected}", screen.views());
                return Err(differs(what).into());
            }
            if let Viewer::Seat(seat) = viewer
                && screen.seat() != Some(*seat)
            {
                return Err(differs(format!("is for seat {:?}", screen.seat())).into());
            }
            if screen.view() != Some(&view) {
                return Err(differs("shows another view".to_owned()).into());
            }
            if screen.story() != story.as_slice() {
                return Err(differs("has another story".to_owned()).into());
            }
        }
        Ok(viewers.len())
    }

    /// Checks that nobody is sent anything more, then closes the room.
    async fn close(mut self) -> Result<(), SimError> {
        for viewer in self.viewers() {
            let person = self.person(viewer).ok_or(SimError::NotConnected)?;
            person.drain(QUIET).await?;
        }
        self.compare("the last step").await?;
        self.narrator.send(&Sent::Room(RoomRequest::Close)).await?;
        for player in self.players {
            player.leave().await;
        }
        self.narrator.leave().await;
        Ok(())
    }
}

/// Every answer a screen offers: to its own prompts and, for the Narrator, for each seat.
fn offered(screen: &Screen) -> Vec<PromptAnswer> {
    let each = |prompts: &[Prompt], for_seat: Option<SeatId>| {
        prompts
            .iter()
            .flat_map(|prompt| {
                answers(prompt).into_iter().map(move |answer| PromptAnswer {
                    prompt: prompt.id.clone(),
                    for_seat,
                    answer,
                })
            })
            .collect::<Vec<_>>()
    };
    let mut all = each(screen.prompts(), None);
    if let Some(narrator) = screen.view().and_then(|v| v.narrator.as_ref()) {
        for seat in &narrator.seats {
            all.extend(each(&seat.you.prompts, Some(seat.seat)));
        }
    }
    all
}
