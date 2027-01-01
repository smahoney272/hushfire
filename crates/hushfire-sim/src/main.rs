//! Runs simulated players against a server, by hand.
//!
//! ```text
//! hushfire-sim game <address> [--players N] [--seed N] [--games N] [--human] [--trouble N]
//! hushfire-sim load <address> [--players N] [--seed N] [--games N] [--human] [--trouble N]
//! hushfire-sim scenario <address> <file>...
//! ```
//!
//! `game` plays whole games at random: `--human` answers at human speed, and `--trouble N` makes
//! something go wrong before one answer in N. `load` plays them all at once instead of one after
//! another, and says how quickly answers reached everyone and what the players were sent. `scenario` plays scenario files and checks every
//! screen against the engine, skipping those a scripted run can't play yet. The server needs
//! rooms turned on. Exits with 1 if anything fails, and 2 if the arguments are wrong.

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Duration;
use std::{env, fs};

use hushfire_sim::SimError;
use hushfire_sim::client::Server;
use hushfire_sim::game::{self, Options};
use hushfire_sim::load::{self, Load};
use hushfire_sim::player::{Style, Tally};
use hushfire_sim::script::{self, ScriptError};
use hushfire_sim::trouble::Trouble;

const USAGE: &str = "usage: hushfire-sim game <address> [--players N] [--seed N] [--games N] \
                     [--human] [--trouble N]\n       hushfire-sim load <address> (the same)\n       \
                     hushfire-sim scenario <address> <file>...";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut out = io::stdout().lock();
    let ran = match args.split_first() {
        Some((mode, rest)) if mode == "game" => Box::pin(games(rest, &mut out)).await,
        Some((mode, rest)) if mode == "load" => at_once(rest, &mut out).await,
        Some((mode, rest)) if mode == "scenario" => scenarios(rest, &mut out).await,
        _ => Err(USAGE.into()),
    };
    match ran {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::from(2)
        }
    }
}

type Outcome = Result<bool, Box<dyn Error>>;

/// The server to play on, how each game is played, and how many to play.
fn asked(args: &[String]) -> Result<(Server, Options, u16), Box<dyn Error>> {
    let (address, flags) = args.split_first().ok_or(USAGE)?;
    let mut options = Options {
        players: 8,
        seed: 1,
        style: Style::instant(),
        limit: Duration::from_hours(2),
    };
    let mut count = 1;
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let mut value = || flags.next().ok_or(USAGE);
        match flag.as_str() {
            "--players" => options.players = value()?.parse()?,
            "--seed" => options.seed = value()?.parse()?,
            "--games" => count = value()?.parse()?,
            "--human" => {
                options.style = Style {
                    trouble: options.style.trouble.clone(),
                    ..Style::human()
                };
            }
            "--trouble" => options.style.trouble = Trouble::often(value()?.parse()?),
            _ => return Err(USAGE.into()),
        }
    }
    Ok((Server::new(address.clone()), options, count))
}

/// Plays every game at once.
async fn at_once(args: &[String], out: &mut impl Write) -> Outcome {
    let (server, options, games) = asked(args)?;
    let load = Load {
        games,
        players: options.players,
        seed: options.seed,
        style: options.style,
        limit: options.limit,
    };
    let measured = load::run(&server, &load, |_| {}).await?;
    writeln!(
        out,
        "ok    {} games of {} players took {:.1?}: {} answers accepted, and each player was sent \
         {:.0} bytes an hour over {:.2} player-hours",
        measured.games,
        measured.players,
        measured.took,
        measured.accepted(),
        measured.bytes_per_player_hour(),
        measured.player_hours,
    )?;
    write!(out, "{}{}", measured.waits, measured.seats.traffic)?;
    Ok(true)
}

/// Plays games one after another.
async fn games(args: &[String], out: &mut impl Write) -> Outcome {
    let (server, options, count) = asked(args)?;
    let mut passed = true;
    let mut seats = Tally::default();
    let mut hours = 0.0;
    for game in 0..count {
        let options = Options {
            seed: options.seed + u64::from(game),
            ..options.clone()
        };
        match Box::pin(game::play(&server, &options)).await {
            Ok(report) => {
                seats.add(&report.seats);
                hours += report.played.as_secs_f64() / 3600.0 * f64::from(options.players);
                writeln!(
                    out,
                    "ok    seed {}: {} won after {:.1?}, {} answers, {} messages, {} bytes received",
                    options.seed,
                    report
                        .winner
                        .map_or_else(|| "nobody".to_owned(), |w| w.to_string()),
                    report.took,
                    report.tally.answers,
                    report.tally.messages,
                    report.tally.received_bytes,
                )?;
            }
            Err(error) => {
                passed = false;
                writeln!(out, "FAIL  seed {}: {error}", options.seed)?;
            }
        }
    }
    writeln!(
        out,
        "What the players were sent in {hours:.2} player-hours, without the Narrator:"
    )?;
    write!(out, "{}", seats.traffic)?;
    Ok(passed)
}

async fn scenarios(args: &[String], out: &mut impl Write) -> Outcome {
    let (address, files) = args.split_first().ok_or(USAGE)?;
    if files.is_empty() {
        return Err(USAGE.into());
    }
    let server = Server::new(address.clone());
    let mut passed = true;
    for file in files {
        let text = fs::read_to_string(file)?;
        match script::play(&server, &text).await {
            Ok(report) => writeln!(
                out,
                "ok    {file}: {} ({} steps sent, {} screens compared)",
                report.name, report.sent, report.compared
            )?,
            Err(SimError::Script(ScriptError::Unsupported(why))) => {
                writeln!(out, "skip  {file}: {why}")?;
            }
            Err(error) => {
                passed = false;
                writeln!(out, "FAIL  {file}: {error}")?;
            }
        }
    }
    Ok(passed)
}
