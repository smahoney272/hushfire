//! How long each step of the server's work took, sent to an operator's own monitoring in the format OpenTelemetry
//! defines ([ADR 0112](../../../docs/adr/0112-traces.md)).
//!
//! Only the steps made here are ever sent, with only the fields [`Step`] has. What libraries trace isn't: a request's
//! address, which some of them note, can hold a room's link. Nothing here says who someone is or which room they're
//! in, and reports and moderation leave no trace.

use std::fmt::Write as _;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::redirect;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use tracing::field::{Empty, Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Span, Subscriber};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;
use url::Url;
use uuid::Uuid;

use crate::VERSION;

/// What the steps made here are known by, so nothing else is taken for one.
pub(crate) const TARGET: &str = "hushfire_server::traces";
const REQUEST: &str = "request";
const DATABASE: &str = "wait for the database";
const ROOM: &str = "room update";

/// The most steps that wait to be sent. While there are that many, new ones are let go.
const WAITING: usize = 4096;
/// The most sent at once.
const AT_ONCE: usize = 512;
/// How often they're sent.
const EVERY: Duration = Duration::from_secs(5);
/// How long the monitoring has to take them.
const PATIENCE: Duration = Duration::from_secs(10);

/// Why traces can't be sent.
#[derive(Debug, thiserror::Error)]
pub enum TracesError {
    /// There's no way to make HTTPS connections.
    #[error("no connections can be made for the traces: {0}")]
    Client(#[from] reqwest::Error),
}

/// A request being answered. Its route is as it's written in the code, never the address asked for.
pub(crate) fn request(method: &'static str, route: &str) -> Span {
    tracing::info_span!(target: TARGET, REQUEST, method, route, status = Empty)
}

/// Says how a request was answered.
pub(crate) fn answered(request: &Span, status: u16) {
    request.record("status", status);
}

/// Getting a connection to the database, as part of a request.
pub(crate) fn database() -> Span {
    tracing::info_span!(target: TARGET, DATABASE)
}

/// A room doing something and telling everyone in it.
pub(crate) fn room() -> Span {
    // Each stands alone, so nothing shows that two are the same room's.
    tracing::info_span!(target: TARGET, parent: None, ROOM)
}

/// Where the server's steps go: nowhere, until it's told where to [send](Self::send) them. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct Traces(Arc<OnceLock<mpsc::Sender<Step>>>);

impl Traces {
    /// Sends every step from now on to a collector at `to`, such as `http://collector:4318`.
    ///
    /// # Errors
    ///
    /// Returns an error if there's no way to make HTTPS connections.
    pub fn send(&self, to: &Url) -> Result<(), TracesError> {
        let mut to = to.clone();
        let path = format!("{}/v1/traces", to.path().trim_end_matches('/'));
        to.set_path(&path);
        let client = reqwest::Client::builder()
            .redirect(redirect::Policy::none())
            .timeout(PATIENCE)
            .build()?;
        let (sender, waiting) = mpsc::channel(WAITING);
        if self.0.set(sender).is_ok() {
            tokio::spawn(send_forever(client, to, waiting));
        }
        Ok(())
    }
}

/// Sends what's waiting, a batch at a time.
async fn send_forever(client: reqwest::Client, to: Url, mut waiting: mpsc::Receiver<Step>) {
    let mut tick = tokio::time::interval(EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut working = true;
    loop {
        tick.tick().await;
        loop {
            let mut steps = Vec::new();
            while steps.len() < AT_ONCE
                && let Ok(step) = waiting.try_recv()
            {
                steps.push(step);
            }
            if steps.is_empty() {
                break;
            }
            let sent = client.post(to.clone()).json(&message(&steps)).send().await;
            let sent = sent.and_then(reqwest::Response::error_for_status);
            // Said once, and not again until it's worked since.
            match sent {
                Ok(_) => working = true,
                Err(error) if working => {
                    working = false;
                    let error = error.without_url();
                    tracing::warn!(%error, "traces can't be sent, so they're let go until they can");
                }
                Err(_) => {}
            }
        }
    }
}

/// A step of the server's work, once it's over: all that's ever sent of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    /// Made up for each, so they stand for nothing else.
    trace: [u8; 16],
    id: [u8; 8],
    within: Option<[u8; 8]>,
    name: &'static str,
    began: SystemTime,
    took: Duration,
    said: Said,
}

/// What a step says of itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Said {
    method: Option<String>,
    route: Option<String>,
    status: Option<u64>,
}

impl Visit for Said {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "method" => self.method = Some(value.to_owned()),
            "route" => self.route = Some(value.to_owned()),
            _ => {}
        }
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == "status" {
            self.status = Some(value);
        }
    }

    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
}

/// A step that isn't over.
struct Going {
    step: Step,
    since: Instant,
}

/// Fills `id` with something made up. A random UUID has a few fixed bits, but is never all noughts.
fn made_up<const N: usize>() -> [u8; N] {
    let mut id = [0; N];
    for (to, from) in id.iter_mut().zip(Uuid::new_v4().into_bytes()) {
        *to = from;
    }
    id
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Traces {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let name = attributes.metadata().name();
        if self.0.get().is_none() || attributes.metadata().target() != TARGET {
            return;
        }
        let Some(span) = context.span(id) else {
            return;
        };
        let within = span.parent().and_then(|parent| {
            let parent = parent.extensions();
            let Going { step, .. } = parent.get::<Going>()?;
            // How often a room asks the database could tell a report from anything else.
            (step.name == REQUEST).then_some((step.trace, step.id))
        });
        // On its own it could show that something was done which isn't traced, such as a report.
        if name == DATABASE && within.is_none() {
            return;
        }
        let mut said = Said::default();
        attributes.record(&mut said);
        let step = Step {
            trace: within.map_or_else(made_up, |(trace, _)| trace),
            id: made_up(),
            within: within.map(|(_, id)| id),
            name,
            began: SystemTime::now(),
            took: Duration::ZERO,
            said,
        };
        let since = Instant::now();
        span.extensions_mut().insert(Going { step, since });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, context: Context<'_, S>) {
        if let Some(span) = context.span(id)
            && let Some(going) = span.extensions_mut().get_mut::<Going>()
        {
            values.record(&mut going.step.said);
        }
    }

    fn on_close(&self, id: Id, context: Context<'_, S>) {
        let Some(sender) = self.0.get() else {
            return;
        };
        if let Some(span) = context.span(&id)
            && let Some(Going { mut step, since }) = span.extensions_mut().remove::<Going>()
        {
            step.took = since.elapsed();
            // With too many waiting it's let go, since nothing people do should wait for this.
            let _ = sender.try_send(step);
        }
    }
}

/// Steps as OpenTelemetry writes them in JSON
/// (<https://opentelemetry.io/docs/specs/otlp/#json-protobuf-encoding>).
fn message(steps: &[Step]) -> Value {
    let text = |key: &str, value: &str| json!({ "key": key, "value": { "stringValue": value } });
    let spans: Vec<Value> = steps.iter().map(span).collect();
    json!({ "resourceSpans": [{
        "resource": { "attributes": [
            text("service.name", "hushfire-server"),
            text("service.version", VERSION),
        ] },
        "scopeSpans": [{ "scope": { "name": TARGET }, "spans": spans }],
    }] })
}

fn span(step: &Step) -> Value {
    let Said {
        method,
        route,
        status,
    } = &step.said;
    let nanos = |at: SystemTime| {
        let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
        since.as_nanos().to_string()
    };
    // The names OpenTelemetry gives them, which monitoring looks for.
    let text = |key: &str, value: &Option<String>| {
        let value = value.as_ref()?;
        Some(json!({ "key": key, "value": { "stringValue": value } }))
    };
    let status_said = status.map(|status| {
        // It writes whole numbers as text.
        let value = json!({ "intValue": status.to_string() });
        json!({ "key": "http.response.status_code", "value": value })
    });
    let attributes: Vec<Value> = [
        text("http.request.method", method),
        text("http.route", route),
        status_said,
    ]
    .into_iter()
    .flatten()
    .collect();
    let name = match (method, route) {
        (Some(method), Some(route)) => format!("{method} {route}"),
        _ => step.name.to_owned(),
    };
    // 2 is a server answering someone and 1 is work of its own.
    let kind = if step.name == REQUEST { 2 } else { 1 };
    let mut span = json!({
        "traceId": hex(&step.trace),
        "spanId": hex(&step.id),
        "name": name,
        "kind": kind,
        "startTimeUnixNano": nanos(step.began),
        "endTimeUnixNano": nanos(step.began + step.took),
        "attributes": attributes,
    });
    if let Some(within) = &step.within {
        span["parentSpanId"] = json!(hex(within));
    }
    if status.is_some_and(|status| status >= 500) {
        // 2 is an error.
        span["status"] = json!({ "code": 2 });
    }
    span
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing to a string can't fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_written_as_opentelemetry_says() {
        let step = Step {
            trace: [0xab; 16],
            id: [1; 8],
            within: Some([2; 8]),
            name: REQUEST,
            began: UNIX_EPOCH + Duration::from_secs(5),
            took: Duration::from_millis(20),
            said: Said {
                method: Some("GET".to_owned()),
                route: Some("/api/rooms/{room}".to_owned()),
                status: Some(503),
            },
        };
        let written = message(std::slice::from_ref(&step));
        assert_eq!(
            written["resourceSpans"][0]["scopeSpans"][0]["spans"],
            json!([{
                "traceId": "abababababababababababababababab",
                "spanId": "0101010101010101",
                "parentSpanId": "0202020202020202",
                "name": "GET /api/rooms/{room}",
                "kind": 2,
                "startTimeUnixNano": "5000000000",
                "endTimeUnixNano": "5020000000",
                "attributes": [
                    { "key": "http.request.method", "value": { "stringValue": "GET" } },
                    { "key": "http.route", "value": { "stringValue": "/api/rooms/{room}" } },
                    { "key": "http.response.status_code", "value": { "intValue": "503" } },
                ],
                "status": { "code": 2 },
            }])
        );
        let said = Said::default();
        let plain = span(&Step {
            within: None,
            name: ROOM,
            said,
            ..step
        });
        assert_eq!(plain["name"], ROOM);
        assert_eq!(plain["attributes"], json!([]));
        assert!(plain.get("parentSpanId").is_none() && plain.get("status").is_none());
    }

    #[test]
    fn ids_are_made_up_for_each() {
        assert_ne!(made_up::<8>(), made_up::<8>());
        assert_ne!(made_up::<16>(), [0; 16]);
    }
}
