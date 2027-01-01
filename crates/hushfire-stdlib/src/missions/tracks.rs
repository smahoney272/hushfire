//! Tracks: public counts of what has happened, such as missions passed, that mean something when they
//! reach a step.
//!
//! When its phase starts the module counts what the settings name over the whole game so far, tells
//! the table which tracks moved, and publishes [`TRACK_REACHED`] for each step a track got to. Then it
//! publishes [`TRACKS_COUNTED`], so a plan can put it in a short phase of its own with an exit on
//! that, or put the [end check](crate::day::end_check) after it in the same phase, whose rule
//! `track-reaches` ends the game.
//!
//! Counting from the game's history means that going back a step undoes what it counted, and that a
//! track is right however often its phase comes round.
//!
//! # Settings
//!
//! `tracks` (needed): a list.
//!
//! ```yaml
//! tracks:
//!   - track: passed # its name; the pack words it as `track-passed`
//!     counts: [{ module: contributions, event: contributions-passed }]
//!     steps: [3]
//!   - track: unrest
//!     counts: [{ module: proposals, event: team-rejected }]
//!     resets: [{ module: proposals, event: team-approved }]
//! ```
//!
//! - `counts`: events that move it up by one. `where` counts an event only when it says so, such as
//!   `{ module: cards, event: card-played, where: { card: rope } }`.
//! - `resets` (optional): events that put it back to nothing.
//! - `steps` (optional): the numbers that mean something, from 1. The table is told the last of
//!   them as the track's end.
//!
//! Tracks are public, so count only events everyone sees: how a track moves tells the table that the
//! event happened.
//!
//! # Abilities
//!
//! With a pack's rules ([`Tracks::with_rules`]), abilities hear `track-reached`, so a pack can give
//! a power, or do something at once, when a track gets somewhere. A choice they leave to the
//! Narrator takes its default.
//!
//! ```yaml
//! trigger: { event: { event: track-reached, filter: { cmp: [{ field: { of: event, field: track } }, eq, { name: unrest }] } } }
//! ```
//!
//! # Events
//!
//! | Event            | Who sees it | Data               |
//! | ---------------- | ----------- | ------------------ |
//! | `track-moved`    | everyone    | `{track, at, end}` |
//! | `track-reached`  | everyone    | `{track, at}`      |
//! | `tracks-counted` | everyone    | nothing            |

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::Command;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{TableParts, of_module, story};
use hushfire_engine::screen::text::Text;
use hushfire_engine::screen::view;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::TRACKS;
use crate::abilities::{answer_correction, raise};
use crate::data::{event, map, set_game};
use crate::day::game_fact;
use crate::day::settings::{Fields, SettingsError, wrong};

/// The module's identifier.
pub const TRACKS_MODULE: ModuleId = ModuleId(name!("tracks"));

/// A track moved. Public. Data: `{track, at, end}`.
pub const TRACK_MOVED: Name = name!("track-moved");
/// A track got to one of its steps. Public. Data: `{track, at}`.
pub const TRACK_REACHED: Name = name!("track-reached");
/// Every track has been counted. Public.
pub const TRACKS_COUNTED: Name = name!("tracks-counted");

const TRACK: Name = name!("track");
const LIST: Name = name!("tracks");
const COUNTS: Name = name!("counts");
const RESETS: Name = name!("resets");
const STEPS: Name = name!("steps");
const MODULE: Name = name!("module");
const EVENT: Name = name!("event");
const WHERE: Name = name!("where");
const AT: Name = name!("at");
const END: Name = name!("end");

/// An event a track or a score waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct On {
    /// The module that publishes it.
    pub module: ModuleId,
    /// Its name.
    pub event: Name,
    /// What its data has to say, for it to count.
    pub only: BTreeMap<Name, Value>,
}

impl On {
    /// The data of this event, if it's the one waited for and says what it has to.
    pub(crate) fn heard<'e>(&self, event: &'e Event) -> Option<&'e Value> {
        let Event::Module {
            module, name, data, ..
        } = event
        else {
            return None;
        };
        let says = |(key, value): (&Name, &Value)| data.get(key) == Some(value);
        let is = self.module == *module && self.event == *name && self.only.iter().all(says);
        is.then_some(data)
    }
}

/// One track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Its name.
    pub name: Name,
    /// What moves it up by one.
    pub counts: Vec<On>,
    /// What puts it back to nothing.
    pub resets: Vec<On>,
    /// The numbers that mean something, lowest first.
    pub steps: Vec<u32>,
}

impl Track {
    /// Where the track stands after this much of the game.
    fn count(&self, history: &[Event]) -> i64 {
        let mut at = 0_i64;
        for event in history {
            let is = |on: &On| on.heard(event).is_some();
            if self.counts.iter().any(is) {
                at = at.saturating_add(1);
            }
            if self.resets.iter().any(is) {
                at = 0;
            }
        }
        at
    }
}

/// The tracks module's settings in one phase.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TracksSettings {
    /// The tracks, in the order they're counted.
    pub tracks: Vec<Track>,
}

impl TracksSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting or track is unknown or wrong.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[LIST])?;
        let list = fields.get(&LIST).ok_or(SettingsError::Missing(LIST))?;
        let list = list
            .as_list()
            .filter(|list| !list.is_empty())
            .ok_or_else(|| wrong(&LIST, "a list of tracks"))?;
        let mut tracks: Vec<Track> = Vec::new();
        for entry in list {
            let track = track(entry)?;
            if tracks.iter().any(|t| t.name == track.name) {
                return Err(wrong(&TRACK, "a different name for each track"));
            }
            tracks.push(track);
        }
        Ok(Self { tracks })
    }
}

fn track(entry: &Value) -> Result<Track, SettingsError> {
    let fields = Fields::new(entry, &[TRACK, COUNTS, RESETS, STEPS])?;
    let steps = fields.get(&STEPS).map(|steps| {
        let steps = steps.as_list().unwrap_or_default();
        let mut steps: Vec<u32> = steps
            .iter()
            .map(|n| u32::try_from(n.as_int()?).ok().filter(|n| *n > 0))
            .collect::<Option<_>>()
            .filter(|steps: &Vec<u32>| !steps.is_empty())
            .ok_or_else(|| wrong(&STEPS, "a list of whole numbers from 1"))?;
        steps.sort_unstable();
        steps.dedup();
        Ok(steps)
    });
    Ok(Track {
        name: fields
            .name(&TRACK)?
            .ok_or(SettingsError::Needs(LIST, TRACK))?,
        counts: events(&fields, &COUNTS)?.ok_or(SettingsError::Needs(TRACK, COUNTS))?,
        resets: events(&fields, &RESETS)?.unwrap_or_default(),
        steps: steps.transpose()?.unwrap_or_default(),
    })
}

/// A setting that's a list of events.
pub(crate) fn events(fields: &Fields<'_>, key: &Name) -> Result<Option<Vec<On>>, SettingsError> {
    let Some(list) = fields.get(key) else {
        return Ok(None);
    };
    let list = list
        .as_list()
        .filter(|list| !list.is_empty())
        .ok_or_else(|| wrong(key, "a list of events, each with a module and an event"))?;
    let event = |entry| {
        let fields = Fields::new(entry, &[MODULE, EVENT, WHERE])?;
        let module = fields.name(&MODULE)?;
        let only = fields.get(&WHERE).map(|only| {
            let only = only.as_map().filter(|only| !only.is_empty());
            only.cloned()
                .ok_or_else(|| wrong(&WHERE, "what the event has to say, such as { card: rope }"))
        });
        Ok(On {
            module: ModuleId(module.ok_or(SettingsError::Needs(key.clone(), MODULE))?),
            event: fields
                .name(&EVENT)?
                .ok_or(SettingsError::Needs(key.clone(), EVENT))?,
            only: only.transpose()?.unwrap_or_default(),
        })
    };
    list.iter().map(event).collect::<Result<_, _>>().map(Some)
}

/// Where a track stands, as it was last counted.
pub(crate) fn standing(state: &GameState, track: &Name) -> i64 {
    let tracks = game_fact(state, &TRACKS);
    tracks.get(track).and_then(Value::as_int).unwrap_or(0)
}

/// Counts tracks. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Tracks {
    rules: Option<Arc<Rules>>,
}

fn public(name: Name, data: Value) -> Event {
    event(TRACKS_MODULE, name, data, Visibility::Public)
}

impl Tracks {
    /// Tracks whose steps a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

impl Module for Tracks {
    fn id(&self) -> ModuleId {
        TRACKS_MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(TRACK_MOVED, VisibilityClass::Public),
            EventDecl::new(TRACK_REACHED, VisibilityClass::Public),
            EventDecl::new(TRACKS_COUNTED, VisibilityClass::Public),
        ]
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = TracksSettings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn unattended(&self, _: &Value) -> Unattended {
        Unattended::Ends(vec![TRACKS_COUNTED])
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let settings = TracksSettings::parse(ctx.settings).unwrap_or_default();
        let (mut moved, mut reached) = (Vec::new(), Vec::new());
        // Tracks another phase counts stay as they are.
        let mut stand: BTreeMap<Name, Value> = game_fact(ctx.state, &TRACKS)
            .as_map()
            .cloned()
            .unwrap_or_default();
        for track in &settings.tracks {
            let (was, at) = (standing(ctx.state, &track.name), track.count(ctx.history));
            stand.insert(track.name.clone(), Value::Int(at));
            if was == at {
                continue;
            }
            let name = (TRACK, Value::Name(track.name.clone()));
            let end = track
                .steps
                .last()
                .map_or(Value::Unit, |n| Value::Int((*n).into()));
            let data = [name.clone(), (AT, Value::Int(at)), (END, end)];
            moved.push(public(TRACK_MOVED, map(data)));
            let steps = track.steps.iter().map(|step| i64::from(*step));
            for step in steps.filter(|step| (was + 1..=at).contains(step)) {
                let data = [name.clone(), (AT, Value::Int(step))];
                reached.push(public(TRACK_REACHED, map(data)));
            }
        }
        let mut events = vec![set_game(TRACKS, Value::Map(stand))];
        events.extend(moved);
        let reached = raise(self.rules.as_deref(), ctx, &events, reached, rng);
        events.extend(reached);
        events.push(public(TRACKS_COUNTED, Value::Unit));
        events
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }

    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        answer_correction(self.rules.as_deref(), ctx, from, events, rng)
    }

    fn table(&self, view: &PublicView, settings: &Value) -> TableParts {
        // How the game is set up is public, so its tracks are drawn from the start.
        let settings = TracksSettings::parse(settings).unwrap_or_default();
        let whole = |n: &Value| u32::try_from(n.as_int()?).ok();
        let mut tracks: Vec<view::Track> = settings
            .tracks
            .into_iter()
            .map(|Track { name, steps, .. }| view::Track { name, at: 0, steps })
            .collect();
        for (event, data) in of_module(&view.events, &TRACKS_MODULE) {
            if *event != TRACK_MOVED {
                continue;
            }
            let Some(name) = data.get(&TRACK).and_then(Value::as_name) else {
                continue;
            };
            let at = data.get(&AT).and_then(whole).unwrap_or(0);
            if let Some(track) = tracks.iter_mut().find(|track| track.name == *name) {
                track.at = at;
                continue;
            }
            // Another phase counts this one, so only its end is known here.
            tracks.push(view::Track {
                name: name.clone(),
                at,
                steps: data.get(&END).and_then(whole).into_iter().collect(),
            });
        }
        TableParts {
            tracks,
            ..TableParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        if *name != TRACK_MOVED {
            return None;
        }
        let mut text = story(name, data);
        if data.get(&END) == Some(&Value::Unit) {
            text.key.push_str("-endless");
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        let language = WORKING.into_iter().map(Fact);
        std::iter::once(TRACKS).chain(language).collect()
    }
}
