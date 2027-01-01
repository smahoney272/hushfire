//! Numbers for an operator's own monitoring, in the text format Prometheus reads, on an address of
//! their own ([ADR 0110](../../../docs/adr/0110-metrics.md)). They're totals: nothing here says who
//! someone is, or which room they're in.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::{MatchedPath, Request, State};
use axum::http::{Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::time::Instant;
use tracing::Instrument as _;

use crate::{AppState, VERSION, db, traces};

/// The longest time each bucket of a [`Times`] counts, in milliseconds. The last holds the rest.
const BUCKETS_MS: [u64; 10] = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000];

/// What the server counts as it goes. Clones share the counts.
#[derive(Debug, Clone, Default)]
pub struct Metrics(Arc<Counts>);

#[derive(Debug, Default)]
struct Counts {
    requests: Mutex<BTreeMap<Answered, u64>>,
    request_times: Times,
    room_times: Times,
}

/// A kind of request, and how it was answered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Answered {
    /// The route as it's written, such as `/api/rooms/{room}/people`, and never what was asked for:
    /// that holds ids, and anyone could make up a new one for each request.
    route: String,
    method: &'static str,
    status: u16,
}

/// How long something took, each time.
#[derive(Debug, Default)]
struct Times {
    /// How many fell in each bucket, and past the last.
    counts: [AtomicU64; BUCKETS_MS.len() + 1],
    micros: AtomicU64,
}

impl Times {
    fn add(&self, took: Duration) {
        let at = BUCKETS_MS.partition_point(|&most| took > Duration::from_millis(most));
        if let Some(count) = self.counts.get(at) {
            count.fetch_add(1, Ordering::Relaxed);
        }
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.micros.fetch_add(micros, Ordering::Relaxed);
    }

    fn write(&self, into: &mut Page, name: &str, help: &str) {
        into.about(name, "histogram", help);
        let mut so_far = 0;
        for (at, count) in self.counts.iter().enumerate() {
            so_far += count.load(Ordering::Relaxed);
            let most = BUCKETS_MS
                .get(at)
                .map_or_else(|| "+Inf".to_owned(), |&ms| seconds(ms * 1000));
            into.line(&format!("{name}_bucket{{le=\"{most}\"}} {so_far}"));
        }
        let sum = seconds(self.micros.load(Ordering::Relaxed));
        into.line(&format!("{name}_sum {sum}"));
        into.line(&format!("{name}_count {so_far}"));
    }
}

/// Microseconds, written as seconds without rounding.
fn seconds(micros: u64) -> String {
    let text = format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

impl Metrics {
    /// Notes how long a room took to do something and tell everyone in it.
    pub(crate) fn room_updated(&self, took: Duration) {
        self.0.room_times.add(took);
    }

    fn answered(&self, answered: Answered, took: Duration) {
        self.0.request_times.add(took);
        let mut requests = self
            .0
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *requests.entry(answered).or_default() += 1;
    }

    fn write(&self, into: &mut Page) {
        let name = "hushfire_http_requests_total";
        into.about(
            name,
            "counter",
            "Requests answered, but for reports and moderation.",
        );
        let requests = self
            .0
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for (answered, count) in requests.iter() {
            let Answered {
                route,
                method,
                status,
            } = answered;
            into.line(&format!(
                "{name}{{method=\"{method}\",route=\"{route}\",status=\"{status}\"}} {count}"
            ));
        }
        drop(requests);
        self.0.request_times.write(
            into,
            "hushfire_http_request_seconds",
            "How long requests took to answer.",
        );
        self.0.room_times.write(
            into,
            "hushfire_room_update_seconds",
            "How long a room took to do something and tell everyone in it.",
        );
    }
}

/// Whether a route is for reports, or what's done about them. An operator isn't told of a report about them, and a
/// number that moved would tell them, so nothing about these is counted or timed.
fn is_moderation(route: &str) -> bool {
    let kept = ["report", "reports", "actions", "moderation", "bans"];
    route.split('/').any(|part| kept.contains(&part))
}

/// Counts a request once it's answered, and [traces](crate::traces) it.
pub(crate) async fn count(
    State(metrics): State<Metrics>,
    request: Request,
    next: Next,
) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "none".to_owned(), |route| route.as_str().to_owned());
    if is_moderation(&route) {
        return next.run(request).await;
    }
    let started = Instant::now();
    let method = known(request.method());
    let step = traces::request(method, &route);
    let response = next.run(request).instrument(step.clone()).await;
    let status = response.status().as_u16();
    traces::answered(&step, status);
    metrics.answered(
        Answered {
            route,
            method,
            status,
        },
        started.elapsed(),
    );
    response
}

/// A method's name. Anyone can send one they've made up, so those share a name.
fn known(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        _ => "other",
    }
}

/// What's served, as it's written.
#[derive(Default)]
struct Page(String);

impl Page {
    fn line(&mut self, line: &str) {
        // Writing to a string can't fail.
        let _ = writeln!(self.0, "{line}");
    }

    fn about(&mut self, name: &str, kind: &str, help: &str) {
        self.line(&format!("# HELP {name} {help}"));
        self.line(&format!("# TYPE {name} {kind}"));
    }

    fn gauge(&mut self, name: &str, help: &str, value: impl std::fmt::Display) {
        self.about(name, "gauge", help);
        self.line(&format!("{name} {value}"));
    }
}

/// `GET /metrics`: everything, as it is now.
async fn metrics(State(state): State<AppState>) -> Response {
    let (database, valkey) = tokio::join!(db::ping(&state.db), state.valkey.ping());
    let usage = state.rooms.usage();
    let mut page = Page::default();
    page.about("hushfire_info", "gauge", "The version that's running.");
    page.line(&format!("hushfire_info{{version=\"{VERSION}\"}} 1"));
    let up = |answers: bool| u8::from(answers);
    page.gauge(
        "hushfire_database_up",
        "Whether the database answers.",
        up(database.is_ok()),
    );
    page.gauge(
        "hushfire_valkey_up",
        "Whether Valkey answers.",
        up(valkey.is_ok()),
    );
    page.gauge(
        "hushfire_database_connections",
        "Connections to the database.",
        state.db.size(),
    );
    page.gauge(
        "hushfire_database_connections_idle",
        "Connections to the database that nothing is using.",
        state.db.num_idle(),
    );
    page.gauge(
        "hushfire_rooms_open",
        "Rooms this server has in memory.",
        state.rooms.open_rooms(),
    );
    page.gauge(
        "hushfire_people_in_rooms",
        "People connected to a room.",
        usage.people,
    );
    page.gauge("hushfire_games", "Games being played.", usage.games);
    state.metrics.write(&mut page);
    let kind = [(
        header::CONTENT_TYPE,
        "text/plain; version=0.0.4; charset=utf-8",
    )];
    (StatusCode::OK, kind, page.0).into_response()
}

/// Everything served on the metrics' own address.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/metrics", get(metrics))
        .with_state(state)
}

/// Serves the metrics on `listener` for as long as the server runs.
pub async fn serve_forever(listener: TcpListener, state: AppState) {
    if let Err(error) = axum::serve(listener, router(state)).await {
        tracing::error!(%error, "the metrics stopped being served");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_counted_in_every_bucket_they_fit() {
        let times = Times::default();
        for ms in [5, 6, 300, 60_000] {
            times.add(Duration::from_millis(ms));
        }
        let mut page = Page::default();
        times.write(&mut page, "took", "How long.");
        let expected = "\
# HELP took How long.
# TYPE took histogram
took_bucket{le=\"0.005\"} 1
took_bucket{le=\"0.01\"} 2
took_bucket{le=\"0.025\"} 2
took_bucket{le=\"0.05\"} 2
took_bucket{le=\"0.1\"} 2
took_bucket{le=\"0.25\"} 2
took_bucket{le=\"0.5\"} 3
took_bucket{le=\"1\"} 3
took_bucket{le=\"2.5\"} 3
took_bucket{le=\"5\"} 3
took_bucket{le=\"+Inf\"} 4
took_sum 60.311
took_count 4
";
        assert_eq!(page.0, expected);
    }

    #[test]
    fn a_method_someone_made_up_has_no_name_of_its_own() {
        let made_up = Method::from_bytes(b"TAPIOCA").unwrap();
        assert_eq!(known(&made_up), "other");
        assert_eq!(known(&Method::PUT), "PUT");
    }
}
