//! What the server writes to its log, and what it never does.
//!
//! Its own lines never hold free text, names, account details or anything a projection would hide
//! (`docs/coding-standards.md`, Logging). This keeps the libraries it uses to the same, whatever
//! the operator turns on: `tests/logs.rs` checks both.

use tracing::{Level, Metadata, Subscriber};
use tracing_subscriber::filter::FilterExt as _;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::{EnvFilter, Layer as _, filter, fmt};

use crate::traces::{self, Traces};

/// Libraries that write out what they carry at `trace`: axum says what was wrong with a request by
/// repeating it, and tungstenite logs every message to and from a room, with its key.
const TELL_ALL: [&str; 2] = ["axum", "tungstenite"];

/// Whether a line can go in the log, at whatever level the operator asked for.
fn fit(line: &Metadata<'_>) -> bool {
    let library = line.target().split("::").next().unwrap_or_default();
    // The steps traced for the operator's monitoring are for that alone.
    let traced = line.target() == traces::TARGET;
    !traced && (*line.level() < Level::TRACE || !TELL_ALL.contains(&library))
}

/// The server's log, written to `writer`, with the lines `levels` asks for, such as `info` or
/// `hushfire_server=debug`. With none, or one that can't be read, it's `info`. What's traced goes to `traces`, whatever
/// the log leaves out.
pub fn subscriber<W>(
    levels: Option<&str>,
    writer: W,
    traces: &Traces,
) -> impl Subscriber + Send + Sync + use<W>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let levels = levels
        .and_then(|levels| EnvFilter::try_new(levels).ok())
        .unwrap_or_else(|| EnvFilter::new("info"));
    let lines = fmt::layer()
        .with_writer(writer)
        .with_filter(levels.and(filter::filter_fn(fit)));
    let steps = traces
        .clone()
        .with_filter(filter::filter_fn(|step| step.target() == traces::TARGET));
    tracing_subscriber::registry().with(lines).with(steps)
}
