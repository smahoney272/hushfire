//! The bot that lets a room talk on Discord ([ADR 0111](../../../../docs/adr/0111-discord-voice-bot.md)).
//!
//! Visibility: everything the bot does shows on Discord, to people who may not be playing. So it's told only what
//! everyone at the table knows: who has said they talk on Discord, and whether the square is closed. It's never
//! told who's awake, on which team or in a hidden room, and nothing here can ask.

pub mod api;
pub mod caller;
pub mod commands;
pub mod posts;
pub mod roles;
pub mod store;

pub use api::{Bot, BotError, Snowflake};

/// Words that Discord shows as they are, with nothing in them made into a link, a mention or a style.
pub(crate) fn plain(words: &str) -> String {
    let mut plain = String::with_capacity(words.len());
    for letter in words.chars() {
        if letter.is_control() {
            plain.push(' ');
            continue;
        }
        if letter.is_ascii_punctuation() {
            plain.push('\\');
        }
        plain.push(letter);
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_cant_be_a_link_or_a_mention() {
        assert_eq!(
            plain("**Hi** [x](y) <@1>\n# Big"),
            "\\*\\*Hi\\*\\* \\[x\\]\\(y\\) \\<\\@1\\> \\# Big"
        );
    }
}
