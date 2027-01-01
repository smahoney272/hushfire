//! Spaces over the server's own routes, for the tests of them and of their groups.

use axum::http::StatusCode;
use hushfire_server::safety::{Born, Month};
use serde_json::{Value, json};

use crate::team::{Server, SignedIn};

/// The birthday of someone who is 16.
pub(crate) fn teen() -> Born {
    let today = Month::now();
    Born {
        year: today.year - 16,
        month: today.month,
    }
}

impl Server {
    /// Makes a space, and returns its id.
    pub(crate) async fn make(&self, who: &SignedIn, name: &str, called: &str) -> String {
        let body = json!({ "name": name, "audience": "mixed", "called": called });
        let (status, made) = self.post("/api/spaces", who, body).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made["space"].as_str().unwrap().to_owned()
    }

    /// What someone in a space is shown.
    pub(crate) async fn space(&self, who: &SignedIn, space: &str) -> Value {
        let (status, view) = self.get(&format!("/api/spaces/{space}"), who).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        view
    }

    /// A new link into the space, as the address the app asks.
    pub(crate) async fn link(&self, who: &SignedIn, space: &str) -> String {
        self.change(who, space, "invite", json!({ "open": true }))
            .await;
        let view = self.space(who, space).await;
        format!("/api/invites/{}", view["invite"].as_str().unwrap())
    }

    /// Changes something about a space.
    pub(crate) async fn change(&self, who: &SignedIn, space: &str, what: &str, body: Value) {
        let path = format!("/api/spaces/{space}/{what}");
        let (status, body) = self.post(&path, who, body).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{what}: {body}");
    }

    /// Why someone can't.
    pub(crate) async fn cant(
        &self,
        who: &SignedIn,
        space: &str,
        what: &str,
        body: Value,
    ) -> String {
        self.refused(&format!("/api/spaces/{space}/{what}"), who, body)
            .await
    }

    /// Joins by a link.
    pub(crate) async fn join(&self, who: &SignedIn, link: &str, called: &str) {
        let (status, body) = self.post(link, who, json!({ "name": called })).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}

/// The id of whoever is called this in a space.
pub(crate) fn id_of(view: &Value, name: &str) -> String {
    let members = view["members"].as_array().unwrap();
    let found = members.iter().find(|m| m["name"] == name).unwrap();
    found["id"].as_str().unwrap().to_owned()
}
