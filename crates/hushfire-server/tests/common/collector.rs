//! A stand-in for an operator's monitoring: it keeps the traces it's sent.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use tokio::net::TcpListener;
use url::Url;

/// What's been sent, one message to a line.
#[derive(Clone, Default)]
pub(crate) struct Sent(Arc<Mutex<Vec<String>>>);

impl Sent {
    /// Everything sent, once a while has gone by with nothing more. Steps go every five seconds.
    pub(crate) async fn settled(&self) -> String {
        let mut before = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(6)).await;
            let sent = self.0.lock().unwrap().clone();
            if !sent.is_empty() && sent.len() == before {
                return sent.join("\n");
            }
            before = sent.len();
        }
    }
}

/// Starts one, and returns its address and what it's sent.
pub(crate) async fn start() -> (Url, Sent) {
    let sent = Sent::default();
    let keep = |State(sent): State<Sent>, body: String| async move {
        sent.0.lock().unwrap().push(body);
    };
    let routes = Router::new()
        .route("/v1/traces", post(keep))
        .with_state(sent.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    (format!("http://{address}").parse().unwrap(), sent)
}
