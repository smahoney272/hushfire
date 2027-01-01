//! What a screen needs to word and lay out a pack's games, without its rules
//! ([ADR 0099](../../../docs/adr/0099-storing-packs.md)). It's all public: a role sheet says as much.

use std::collections::BTreeMap;

use hushfire_engine::id::Name;
use hushfire_schema::compile::Compiled;
use hushfire_schema::narrator::NarratorUse;
use hushfire_schema::pack::{ContentTag, PackId, Rating, RoleId, TableShape, TeamId};
use serde::Serialize;

use crate::catalog::{self, Catalog, Entry, InstallError};

/// A game, for a screen that offers or shows it. `BuiltInGame` in `packages/engine/src/generated/games.ts`
/// is this in TypeScript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameFacts {
    /// Its id in the catalog.
    pub id: String,
    /// Its pack.
    pub pack: PackId,
    /// The message in the pack that names it.
    pub title: String,
    /// Whether it has a Narrator.
    pub narrator: NarratorUse,
    /// The modifiers it can be started with.
    pub modifiers: Vec<ModifierFacts>,
    /// The states a player can be in.
    pub states: Vec<Name>,
    /// The teams it deals.
    pub teams: Vec<TeamId>,
    /// Whether it has roles that ask more of whoever plays them.
    pub complex: bool,
    /// How its table is laid out.
    pub table: TableShape,
    /// Who it's suitable for.
    pub rating: Rating,
    /// What it contains that people may want to know about before they play.
    pub contains: Vec<ContentTag>,
}

/// A modifier, and the ones it can't be played with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModifierFacts {
    /// Its identifier.
    pub id: Name,
    /// The others' identifiers.
    pub excludes: Vec<Name>,
}

/// A pack's games and all its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackWords {
    /// Its games, by id.
    pub games: Vec<GameFacts>,
    /// Its Fluent text, by language.
    pub text: BTreeMap<String, String>,
    /// The picture of each role that has one, by its name in the pack's `art/`
    /// ([ADR 0109](../../../docs/adr/0109-pack-pictures.md)).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<RoleId, String>,
}

impl PackWords {
    /// The words of a stored pack, if its document is what `fingerprint` is of.
    ///
    /// # Errors
    ///
    /// Returns an [`InstallError`] if it's another document or can't be played here.
    pub fn read(fingerprint: &str, document: &str) -> Result<Self, InstallError> {
        let mut alone = Catalog::default();
        let compiled = alone.add_stored(fingerprint, document)?;
        let languages = compiled.pack.text.iter();
        let pictures = compiled.pack.roles.iter();
        Ok(Self {
            pictures: pictures
                .filter_map(|(id, role)| Some((id.clone(), role.icon.as_ref()?.to_string())))
                .collect(),
            games: alone.games().map(Entry::facts).collect(),
            text: languages
                .map(|(language, messages)| {
                    let messages: Vec<&str> = messages.values().map(String::as_str).collect();
                    (language.to_string(), messages.join("\n"))
                })
                .collect(),
        })
    }
}

impl Entry {
    /// What a screen needs to offer or show it.
    #[must_use]
    pub fn facts(&self) -> GameFacts {
        let known: Vec<_> = self.modifiers().collect();
        let modifiers = known.iter().map(|(own, modifier)| {
            let others = known.iter().filter(|(o, m)| modifier.excludes(own, o, m));
            ModifierFacts {
                id: (*own).clone(),
                excludes: others.map(|(other, _)| (*other).clone()).collect(),
            }
        });
        GameFacts {
            id: self.id().to_owned(),
            pack: self.pack().id.clone(),
            title: self.title(),
            narrator: self.narrator(),
            modifiers: modifiers.collect(),
            states: self.states(),
            teams: self.teams(),
            complex: self.has_complex_roles(),
            table: self.table(),
            rating: self.pack().rating,
            contains: self.pack().content_tags.iter().copied().collect(),
        }
    }
}

/// The fingerprint an app fetches a pack by, or nothing for one that comes with the app, in any version:
/// the app words those itself.
#[must_use]
pub fn fetched_by(compiled: &Compiled) -> Option<String> {
    let id = &compiled.pack.id;
    let ours = catalog::built_in().is_ok_and(|c| c.games().any(|game| game.pack().id == *id));
    (!ours).then(|| compiled.fingerprint.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packs_words_have_its_games_and_text_and_none_of_its_rules() {
        let game = catalog::built_in().unwrap().find("werewolf").unwrap();
        let compiled = game.compiled();
        let words = PackWords::read(&compiled.fingerprint.to_string(), &compiled.json).unwrap();
        let ids: Vec<&str> = words.games.iter().map(|game| game.id.as_str()).collect();
        assert_eq!(ids, ["werewolf", "werewolf-wise-woman"]);
        assert_eq!(words.games[0], game.facts());
        let english = &words.text["en"];
        assert!(english.contains("pack-name = Folk Werewolf"), "{english}");
        assert!(english.contains("\nrole-seer = "));
        let json = serde_json::to_value(&words).unwrap();
        let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["games", "text"]);
    }

    #[test]
    fn a_pack_that_comes_with_the_app_isnt_fetched() {
        for game in catalog::built_in().unwrap().games() {
            assert_eq!(fetched_by(game.compiled()), None);
        }
        let mut other = catalog::built_in()
            .unwrap()
            .find("werewolf")
            .unwrap()
            .pack()
            .clone();
        // Another version of a built-in pack, as a game saved before an update has.
        other.version.major += 1;
        assert_eq!(fetched_by(&Compiled::new(other.clone()).unwrap()), None);
        other.id = PackId::new("lantern").unwrap();
        let lantern = Compiled::new(other).unwrap();
        assert_eq!(fetched_by(&lantern), Some(lantern.fingerprint.to_string()));
    }
}
