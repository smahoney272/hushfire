//! Writes the screen format's TypeScript types, sample screens from a whole game of Folk
//! Werewolf, the games built in, and JSON Schemas of packs' files, to `packages/engine/src/generated`. Run it after changing
//! what screens receive, or adding a pack or a setup:
//!
//! ```sh
//! cargo run -p hushfire-games --features ts --example typescript
//! ```
//!
//! CI runs it and fails if the committed files differ.

#![allow(
    clippy::disallowed_methods,
    reason = "this writes files for people to commit; it isn't part of the pure crate"
)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use common::{ANA, CAI, DEE, ELI, FAY, Play, table};
use hushfire_engine::id::{DeadlineId, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{
    DeadlineEnd, FromScreen, Outcome, Person, PromptAnswer, Room, ToScreen,
};
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::typescript;
use hushfire_engine::visibility::Viewer;
use hushfire_games::catalog;
use hushfire_schema::describe;
use serde::Serialize;

const HEADER: &str = "\
// Generated from the Rust types by crates/hushfire-games/examples/typescript.rs. Don't edit.
";

fn main() -> Result<(), Box<dyn Error>> {
    let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine/src/generated");
    fs::write(
        to.join("screen.ts"),
        format!("{HEADER}\n{}", typescript::types()),
    )?;
    fs::write(to.join("samples.ts"), format!("{HEADER}{}", samples()?))?;
    fs::write(to.join("games.ts"), format!("{HEADER}{}", games()?))?;
    let schemas = to.join("schema");
    fs::create_dir_all(&schemas)?;
    for (file, schema) in describe::schemas() {
        let schema = serde_json::to_string_pretty(&schema)?;
        fs::write(schemas.join(format!("{file}.schema.json")), schema + "\n")?;
    }
    Ok(())
}

/// The games built in, for the app to word without starting the engine.
fn games() -> Result<String, Box<dyn Error>> {
    let mut out = String::from(
        "\
/** Whether a game takes a Narrator: it needs one, can be run by the rules instead, or always is. */
export type NarratorUse = \"needed\" | \"optional\" | \"never\";

/** A game: its id, its pack, and the message in the pack that names it. */
export interface BuiltInGame {
  readonly id: string;
  readonly pack: string;
  readonly title: string;
  readonly narrator: NarratorUse;
  /** The modifiers a game can be started with, each named by the pack's `modifier-<id>` message. */
  readonly modifiers: readonly GameModifier[];
  /** The states a player can be in, each named by a `state-<id>` message. */
  readonly states: readonly string[];
  /** The teams it deals, each named by the pack's `team-<id>` message. */
  readonly teams: readonly string[];
  /** Whether it has roles that ask more of whoever plays them. */
  readonly complex: boolean;
  /** How its table is laid out. */
  readonly table: TableShape;
  /** Who it's suitable for. */
  readonly rating: Rating;
  /** What it contains that people may want to know about before they play. */
  readonly contains: readonly ContentTag[];
}

/** Who a pack is suitable for. */
export type Rating = \"everyone\" | \"teen\" | \"adult\";

/** Something a pack contains that people may want to know about before they play. */
export type ContentTag =
  | \"death\"
  | \"violence\"
  | \"horror\"
  | \"alcohol-and-drugs\"
  | \"strong-language\"
  | \"romance\"
  | \"religion\";

/** How a table is laid out on screen. */
export type TableShape = \"circle\" | \"row\" | \"cards\" | \"sides\";

/** A rule change for a whole game, and the ones it can't be played with. */
export interface GameModifier {
  readonly id: string;
  readonly excludes: readonly string[];
}

/** The games of a pack that doesn't come with the app, and its Fluent text by language. */
export interface PackWords {
  /** The picture of each role that has one, by its name in the pack's `art/`. */
  readonly pictures?: Readonly<Partial<Record<string, string>>>;
  readonly games: readonly BuiltInGame[];
  readonly text: Readonly<Partial<Record<string, string>>>;
}

/** The game played where nothing else is chosen. */
",
    );
    writeln!(out, "export const defaultGame = {:?};\n", catalog::DEFAULT)?;
    writeln!(
        out,
        "/** Every game of the packs that come with the app, by id. */"
    )?;
    writeln!(out, "export const builtInGames: readonly BuiltInGame[] = [")?;
    for game in catalog::built_in()?.games() {
        writeln!(out, "  {},", json(&game.facts())?)?;
    }
    writeln!(out, "];")?;
    Ok(out)
}

/// The sample file, and what one player's screen receives as the game goes on.
struct Samples {
    moments: String,
    feeds: Feeds,
    messages: Vec<ToScreen>,
}

impl Samples {
    /// Records everyone's view.
    fn moment(&mut self, play: &Play<'_>, name: &str, about: &str) -> Result<(), Box<dyn Error>> {
        let view = |viewer| json(&play.0.view(viewer));
        writeln!(self.moments, "  /** {about} */\n  {name}: {{")?;
        writeln!(self.moments, "    narrator: {},", view(Viewer::Truth)?)?;
        writeln!(self.moments, "    public: {},", view(Viewer::Public)?)?;
        writeln!(self.moments, "    seats: [")?;
        for seat in &play.0.state().seats {
            writeln!(self.moments, "      {},", view(Viewer::Seat(*seat))?)?;
        }
        writeln!(self.moments, "    ],\n  }},")?;
        Ok(())
    }

    /// Sends the player following along whatever is new for them.
    fn sync(&mut self, play: &Play<'_>) {
        let sent = self.feeds.update(&play.0, || 2);
        self.messages
            .extend(sent.into_iter().map(|(_, u)| ToScreen::View(Box::new(u))));
    }
}

/// The seat whose messages are recorded.
const FOLLOWED: Viewer = Viewer::Seat(SeatId(DEE));

fn samples() -> Result<String, Box<dyn Error>> {
    let game = catalog::built_in()?
        .find(catalog::DEFAULT)
        .ok_or("Folk Werewolf isn't built in")?
        .build(5)?;
    let mut play = Play(table(&game, 1));
    let mut feeds = Feeds::new();
    let first = feeds.join(&play.0, FOLLOWED, None, 1);
    let mut out = Samples {
        moments: String::new(),
        feeds,
        messages: vec![
            ToScreen::View(Box::new(first)),
            ToScreen::Room(room(&[], 1_800_000_000)),
        ],
    };

    setup(&mut out, &mut play)?;
    let choice = night(&mut out, &mut play)?;
    day(&mut out, &mut play)?;

    // The night choice again, long after its prompt closed.
    let Err(refused) = play.0.answer(FOLLOWED, &choice).map(|_| ()) else {
        return Err("a late answer was accepted".into());
    };
    out.messages.push(ToScreen::Reply {
        reference: 2,
        outcome: Outcome::Refused {
            reason: refused.reason(),
        },
    });
    write(&play, &out, &choice)
}

fn setup(out: &mut Samples, play: &mut Play<'_>) -> Result<(), Box<dyn Error>> {
    out.moment(play, "notStarted", "Before the game starts.")?;
    play.narrator("start");
    out.sync(play);
    out.moment(play, "dealing", "The Narrator gives out roles.")?;
    play.deal();
    out.sync(play);
    out.moment(play, "dealt", "Every seat has a role, and nobody knows.")?;
    play.narrator("reveal");
    out.sync(play);
    out.moment(play, "rolesRevealed", "Players confirm their roles.")?;
    for seat in [ANA, CAI, DEE, ELI, FAY] {
        play.confirms(seat);
        out.sync(play);
    }
    Ok(())
}

/// The first night. Returns the protector's choice.
fn night(out: &mut Samples, play: &mut Play<'_>) -> Result<PromptAnswer, Box<dyn Error>> {
    out.moment(
        play,
        "nightOpens",
        "The protector is choosing. Everyone else has a decoy.",
    )?;
    let choice = PromptAnswer {
        prompt: play.prompt(FOLLOWED, "night-choice").id,
        for_seat: None,
        answer: Answer::Seats(vec![SeatId(CAI)]),
    };
    play.0.answer(FOLLOWED, &choice)?;
    out.messages.push(ToScreen::Reply {
        reference: 1,
        outcome: Outcome::Accepted,
    });
    out.sync(play);
    play.picks(FAY, "night-choice", CAI);
    out.sync(play);
    play.narrator("close-slot");
    out.sync(play);
    play.picks(ANA, "night-choice", ELI);
    out.sync(play);
    out.moment(play, "werewolfChose", "The werewolf has chosen Eli's seat.")?;
    play.narrator("close-slot");
    out.sync(play);
    play.picks(CAI, "night-choice", ANA);
    out.moment(
        play,
        "deathWaiting",
        "Eli's seat is dead, which only the Narrator knows until morning.",
    )?;
    play.narrator("close-slot");
    out.sync(play);
    Ok(choice)
}

fn day(out: &mut Samples, play: &mut Play<'_>) -> Result<(), Box<dyn Error>> {
    out.moment(
        play,
        "lastShot",
        "Morning. Eli's seat was the hunter, and may take a shot.",
    )?;
    play.picks(ELI, "last-shot", FAY);
    out.sync(play);
    let ends = [DeadlineEnd {
        id: DeadlineId(name!("day-timer")),
        ends_at: 1_800_000_900,
    }];
    out.messages
        .push(ToScreen::Room(room(&ends, 1_800_000_600)));
    out.moment(play, "discussion", "The day, with its timer running.")?;
    play.narrator("advance");
    out.sync(play);
    play.picks(ANA, "vote", CAI);
    out.sync(play);
    out.moment(play, "voting", "One of three votes is in.")?;
    play.picks(CAI, "vote", ANA);
    play.picks(DEE, "vote", ANA);
    out.sync(play);
    out.moment(play, "ended", "The werewolf was voted out.")?;

    Ok(())
}

fn write(play: &Play<'_>, out: &Samples, choice: &PromptAnswer) -> Result<String, Box<dyn Error>> {
    let sent = [
        FromScreen::Hello {
            format: SCREEN_FORMAT,
            have: None,
        },
        FromScreen::Answer {
            reference: 1,
            answer: choice.clone(),
        },
        FromScreen::Answer {
            reference: 2,
            answer: choice.clone(),
        },
    ];

    let mut file = String::from(
        "//\n// A five-seat game: seat 0 is the werewolf, 1 the seer, 2 the protector, 3 the hunter and 4 a\n\
         // villager. It doubles as a snapshot: a change here is a change to what screens receive.\n\n\
         import type { FromScreen, Line, ToScreen, View } from \"./screen\";\n\n\
         /** Everyone's view at one moment. `seats` is in seat order. */\n\
         export type Moment = { narrator: View; public: View; seats: View[] };\n\n\
         /** Moments through the game, in order. */\nexport const moments = {\n",
    );
    file.push_str(&out.moments);
    file.push_str("} satisfies Record<string, Moment>;\n\n");
    for (about, name, viewer) in [
        (
            "The Narrator's whole story log.",
            "narratorStory",
            Viewer::Truth,
        ),
        (
            "The story log everyone can see.",
            "publicStory",
            Viewer::Public,
        ),
    ] {
        let lines = play.0.story(viewer);
        list(&mut file, about, name, "Line", &lines)?;
        file.push('\n');
    }
    let about = "What seat 2's screen receives through the whole game.";
    list(&mut file, about, "received", "ToScreen", &out.messages)?;
    file.push('\n');
    let about = "What seat 2's screen sends: hello, an answer, and one that comes too late.";
    list(&mut file, about, "sent", "FromScreen", &sent)?;
    Ok(file)
}

fn room(deadlines: &[DeadlineEnd], now: u32) -> Room {
    let names = ["Ana", "Cai", "Dee", "Eli", "Fay"];
    let people = (0..).zip(names).map(|(seat, name)| Person {
        seat: SeatId(seat),
        name: name.to_owned(),
        pronouns: (name == "Dee").then(|| "they/them".to_owned()),
        picture: None,
        photo: None,
        connected: name != "Fay",
    });
    Room {
        people: people.collect(),
        deadlines: deadlines.to_vec(),
        now,
        game: Some("werewolf".to_owned()),
        pack: None,
        number: None,
        modifiers: Vec::new(),
        left_out: Vec::new(),
        without: Vec::new(),
    }
}

/// Writes an exported list, one item to a line.
fn list<T: Serialize>(
    file: &mut String,
    about: &str,
    name: &str,
    kind: &str,
    items: &[T],
) -> Result<(), Box<dyn Error>> {
    writeln!(file, "/** {about} */\nexport const {name}: {kind}[] = [")?;
    for item in items {
        writeln!(file, "  {},", json(item)?)?;
    }
    file.push_str("];\n");
    Ok(())
}

fn json<T: Serialize>(value: &T) -> Result<String, Box<dyn Error>> {
    Ok(serde_json::to_string(value)?)
}
