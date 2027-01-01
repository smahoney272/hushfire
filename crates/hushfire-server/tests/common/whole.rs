//! A whole game, played to its end.

use serde_json::{Value, json};

use crate::team::{Screen, Table};

/// Which screen is the Narrator's.
const NARRATOR: usize = 0;
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

impl Screen {
    pub(crate) async fn does(&mut self, message: &Value, reference: u32) {
        self.say(message).await;
        loop {
            let read = self.read().await.unwrap();
            if read["reply"]["reference"] == reference {
                assert_eq!(read["reply"]["outcome"], "accepted", "{message}");
                return;
            }
        }
    }

    pub(crate) async fn answers(&mut self, prompt: &Value, answer: Value) {
        let answer = json!({ "prompt": prompt, "answer": answer });
        let message = json!({ "answer": { "reference": 7, "answer": answer } });
        self.does(&message, 7).await;
    }
}

pub(crate) async fn settle(table: &mut Table) {
    for screen in &mut table.screens {
        screen.settle().await;
    }
}

/// What the Narrator is asked now.
fn prompts(table: &Table) -> Vec<Value> {
    let view = table.screens[NARRATOR].last("view").unwrap()["view"].clone();
    view["narrator"]["prompts"].as_array().unwrap().clone()
}

/// The prompt with one of these names.
fn named(prompts: &[Value], names: &[&str]) -> Value {
    let asked = |p: &&Value| names.iter().any(|on| p["id"] == *on || p["label"] == *on);
    let found = prompts.iter().find(asked).cloned();
    found.unwrap_or_else(|| panic!("none of {names:?} in {prompts:?}"))["id"].clone()
}

/// Plays a game until the town wins on the first night.
pub(crate) async fn play(table: &mut Table) {
    settle(table).await;
    for (at, role) in ROLES.iter().enumerate() {
        let dealt = json!({ "options": [role] });
        let prompt = named(&prompts(table), &[&format!("assign-{at}")]);
        table.screens[NARRATOR].answers(&prompt, dealt).await;
        settle(table).await;
    }
    let reveal = named(&prompts(table), &["reveal"]);
    let done = json!("acknowledge");
    table.screens[NARRATOR].answers(&reveal, done.clone()).await;
    settle(table).await;
    for screen in &mut table.screens[1..] {
        let view = screen.last("view").unwrap()["view"].clone();
        let seen = view["you"]["prompts"].as_array().unwrap().clone();
        let seen = named(&seen, &["see-role"]);
        screen.answers(&seen, done.clone()).await;
    }
    settle(table).await;
    let dies = json!({ "set-alive": { "seat": 0, "alive": false } });
    let act = json!({ "act": { "reference": 8, "action": dies } });
    table.screens[NARRATOR].does(&act, 8).await;
    ends(table).await;
}

/// Moves a game that's been won on to its end.
pub(crate) async fn ends(table: &mut Table) {
    loop {
        settle(table).await;
        let view = table.screens[NARRATOR].last("view").unwrap();
        if view["view"]["table"]["status"] == "ended" {
            return;
        }
        let next = named(&prompts(table), &["close-slot", "end-night", "advance"]);
        table.screens[NARRATOR]
            .answers(&next, json!("acknowledge"))
            .await;
    }
}

/// Shows everyone who was who.
pub(crate) async fn reveal(table: &mut Table) {
    let done = json!("acknowledge");
    table.screens[NARRATOR]
        .answers(&json!("reveal-game"), done)
        .await;
}
