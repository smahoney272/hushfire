//! What a simulated person is sent, by the kind of message, to see what makes up the traffic
//! ([testing.md](../../../docs/design/testing.md#load-tests)).

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;

/// How much of one kind was sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Amount {
    /// Messages that had any of it.
    pub messages: u64,
    /// Bytes of message text.
    pub bytes: u64,
}

/// Messages received, by kind. A view is most of them, so it's counted by its parts too, such as
/// `view.table`. What's left of a message once its parts are counted is under its own name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traffic(BTreeMap<String, Amount>);

impl Traffic {
    /// Counts one message.
    pub fn count(&mut self, text: &str) {
        let Ok(Value::Object(message)) = serde_json::from_str(text) else {
            return self.add_one("unreadable", text.len());
        };
        let mut rest = text.len();
        for (kind, body) in &message {
            for (part, size) in parts(kind, body) {
                rest = rest.saturating_sub(size);
                self.add_one(&format!("{kind}.{part}"), size);
            }
        }
        let kind = message.keys().next().map_or("empty", String::as_str);
        self.add_one(kind, rest);
    }

    /// Adds other traffic to this.
    pub fn add(&mut self, other: &Self) {
        for (kind, amount) in &other.0 {
            let total = self.0.entry(kind.clone()).or_default();
            total.messages += amount.messages;
            total.bytes += amount.bytes;
        }
    }

    /// Bytes of every kind together.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.0.values().map(|amount| amount.bytes).sum()
    }

    /// How much of one kind was sent.
    #[must_use]
    pub fn of(&self, kind: &str) -> Amount {
        self.0.get(kind).copied().unwrap_or_default()
    }

    fn add_one(&mut self, kind: &str, size: usize) {
        let amount = self.0.entry(kind.to_owned()).or_default();
        amount.messages += 1;
        amount.bytes += size as u64;
    }
}

/// The parts of a view that are worth telling apart, with the size of each.
fn parts(kind: &str, body: &Value) -> Vec<(String, usize)> {
    if kind != "view" {
        return Vec::new();
    }
    let size = |value: &Value| value.to_string().len();
    let table = body.pointer("/view/table");
    let mut parts: Vec<(String, usize)> = Vec::new();
    for (name, value) in table.and_then(Value::as_object).into_iter().flatten() {
        parts.push((format!("table.{name}"), size(value)));
    }
    for part in ["you", "host", "narrator"] {
        if let Some(value) = body.pointer(&format!("/view/{part}")) {
            parts.push((part.to_owned(), size(value)));
        }
    }
    for part in ["lines", "texts"] {
        if let Some(value) = body.get(part) {
            parts.push((part.to_owned(), size(value)));
        }
    }
    parts
}

impl fmt::Display for Traffic {
    /// One line for each kind, the largest first.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let all = self.bytes().max(1);
        let mut kinds: Vec<_> = self.0.iter().collect();
        kinds.sort_by_key(|(_, amount)| std::cmp::Reverse(amount.bytes));
        for (kind, Amount { messages, bytes }) in kinds {
            let share = bytes * 1000 / all;
            let each = bytes / (*messages).max(1);
            writeln!(
                f,
                "{:>3}.{}%  {bytes:>10} bytes  {messages:>7} times  {each:>6} each  {kind}",
                share / 10,
                share % 10
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_is_counted_once_and_a_view_by_its_parts() {
        let lobby = r#"{"lobby":{"you":1}}"#;
        let view = r#"{"view":{"format":2,"view":{"table":{"seats":[1,2],"day":3},"you":{}},"lines":["a"]}}"#;
        let mut traffic = Traffic::default();
        traffic.count(lobby);
        traffic.count(view);
        assert_eq!(traffic.bytes(), (lobby.len() + view.len()) as u64);
        let amount = |messages, bytes| Amount { messages, bytes };
        assert_eq!(traffic.of("lobby"), amount(1, lobby.len() as u64));
        assert_eq!(traffic.of("view.table.seats"), amount(1, 5));
        assert_eq!(traffic.of("view.you"), amount(1, 2));
        assert_eq!(traffic.of("view.lines"), amount(1, 5));
        assert_eq!(traffic.of("view").messages, 1);
        let mut twice = traffic.clone();
        twice.add(&traffic);
        assert_eq!(twice.of("view.lines"), amount(2, 10));
        assert!(traffic.to_string().ends_with("view.table.day\n"));
    }
}
