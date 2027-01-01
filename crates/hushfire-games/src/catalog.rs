//! The games that can be started, by id, from the packs installed
//! ([ADR 0043](../../../docs/adr/0043-the-games-come-from-the-packs.md)).
//!
//! A game is a pack and one of its setups. Its id is what an instance's `content.enabled_games`
//! names, what a room is opened for, and what a saved game records, so it never changes once
//! released: `<pack>-<setup>`, except for the few in [`NAMED`].
//!
//! [`built_in`] is the catalog of the packs that come with the app, which the board and the server
//! play from. Any other pack's files, read from a folder or a zip by `hushfire-packs`, are added to
//! a [`Catalog`] the same way, with [`Catalog::install`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

use hushfire_engine::engine::Game;
use hushfire_engine::id::Name;
use hushfire_schema::canonical::Fingerprint;
use hushfire_schema::changes::SetupChanges;
use hushfire_schema::compile::Compiled;
use hushfire_schema::diagnostic::Diagnostics;
use hushfire_schema::modifier::{Modifier, Played, Wish};
use hushfire_schema::narrator::{NarratorUse, RunBy};
use hushfire_schema::pack::{CompiledPack, PackId, SetupId, TableShape, TeamId};
use hushfire_stdlib::states;
use thiserror::Error;

use crate::pack::{self, BuildError};

/// The game played where nothing else is chosen: Folk Werewolf.
pub const DEFAULT: &str = "werewolf";

/// Games released before ids came from the pack and the setup, as pack, setup and id. Saved games
/// and rooms hold these ids, so they're kept for good. No new game is added here.
const NAMED: [(&str, &str, &str); 4] = [
    ("werewolf", "village-green", DEFAULT),
    ("fenlight", "low-tide", "low-tide"),
    ("fenlight", "long-night", "long-night"),
    ("fenlight", "mistfall", "mistfall"),
];

/// Every file of a pack, by path within it.
type Files = [(&'static str, &'static [u8])];

/// The packs that come with the app, as `build.rs` found them.
const BUILT_IN: &[&Files] = include!(concat!(env!("OUT_DIR"), "/packs.rs"));

/// The files of a pack that comes with the app, as its authors wrote them, by path within the pack.
#[must_use]
pub fn source(pack: &str) -> Option<impl Iterator<Item = (&'static str, &'static [u8])>> {
    // Every pack's manifest starts with its id, and nothing else in it is called `id` at that level.
    let line = format!("id: {pack}");
    let is_it = |files: &&&Files| {
        let manifest = files.iter().find(|(path, _)| *path == "pack.yaml");
        let text = manifest.and_then(|(_, bytes)| std::str::from_utf8(bytes).ok());
        text.is_some_and(|text| text.lines().any(|found| found == line))
    };
    BUILT_IN
        .iter()
        .find(is_it)
        .map(|files| files.iter().copied())
}

/// Why a pack can't be installed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InstallError {
    /// The pack doesn't compile.
    #[error("the pack doesn't compile:\n{0}")]
    Pack(Diagnostics),
    /// A stored document isn't the one its fingerprint is of.
    #[error("what's stored as {0} isn't what was compiled")]
    Altered(String),
    /// A stored document isn't a pack this version can play.
    #[error("the stored pack can't be played here: {0}")]
    Unreadable(String),
    /// A pack with this identifier is installed already.
    #[error("the pack {0} is installed already")]
    Installed(PackId),
    /// Another pack's game has the id one of its setups would get.
    #[error("setup {setup} would be the game {id}, which is another pack's")]
    Taken {
        /// The setup.
        setup: SetupId,
        /// The id.
        id: String,
    },
    /// The pack's and the setup's names are too long together.
    #[error("setup {0} has too long a name: with the pack's, it can be at most 63 letters")]
    LongId(SetupId),
}

/// A game that can be started.
#[derive(Debug, Clone)]
pub struct Entry {
    id: String,
    setup: SetupId,
    pack: Arc<Compiled>,
}

impl Entry {
    /// Its id, such as `werewolf`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The setup it's played with.
    #[must_use]
    pub fn setup(&self) -> &str {
        self.setup.as_str()
    }

    /// Its pack, compiled.
    #[must_use]
    pub fn compiled(&self) -> &Compiled {
        &self.pack
    }

    /// Its pack.
    #[must_use]
    pub fn pack(&self) -> &CompiledPack {
        &self.pack.pack
    }

    /// The message in the pack's text that names the game: the pack's name for a game called what
    /// its pack is, and otherwise the setup's.
    #[must_use]
    pub fn title(&self) -> String {
        if self.id == self.pack().id.as_str() {
            "pack-name".to_owned()
        } else {
            format!("setup-{}", self.setup)
        }
    }

    /// Builds the game for a number of seats.
    ///
    /// # Errors
    ///
    /// Returns a [`BuildError`] if the engine refuses the game.
    pub fn build(&self, seats: u16) -> Result<Game, BuildError> {
        self.build_played(seats, &Played::default())
    }

    /// Builds the game for a number of seats, run by a Narrator or by the rules, and with its
    /// modifiers.
    ///
    /// # Errors
    ///
    /// Returns a [`BuildError`] if it isn't played that way, or the engine refuses the game.
    pub fn build_played(&self, seats: u16, played: &Played) -> Result<Game, BuildError> {
        pack::build_played(self.pack(), self.setup(), seats, played)
    }

    /// Whether it can be started with all of these modifiers together.
    #[must_use]
    pub fn takes(&self, modifiers: &BTreeSet<Name>) -> bool {
        self.pack().takes(&self.setup, modifiers)
    }

    /// The modifiers it can be started with, by identifier.
    pub fn modifiers(&self) -> impl Iterator<Item = (&Name, &Modifier)> {
        self.pack().modifiers_for(&self.setup)
    }

    /// The states a player can be in, by identifier. None if the pack's rules don't build, which the
    /// compiler finds first.
    #[must_use]
    pub fn states(&self) -> Vec<Name> {
        let rules = self.pack().rules();
        rules.map_or_default(|rules| states::declared(Some(&rules)).into_keys().collect())
    }

    /// The teams it deals, in the pack's order.
    #[must_use]
    pub fn teams(&self) -> Vec<TeamId> {
        self.pack().teams_in(&self.setup)
    }

    /// How screens lay out its table.
    #[must_use]
    pub fn table(&self) -> TableShape {
        let setup = self.pack().setups.get(&self.setup);
        setup.map_or_default(|setup| setup.table)
    }

    /// Whether any of its roles asks more of whoever plays it.
    #[must_use]
    pub fn has_complex_roles(&self) -> bool {
        self.asks(&SetupChanges::default()).complex > 0
    }

    /// How many roles it draws from with these changes to its setup, and how many of them ask more of whoever plays them.
    #[must_use]
    pub fn asks(&self, changes: &SetupChanges) -> Asks {
        let simple = Wish {
            simple: true,
            ..Wish::default()
        };
        let complex = self.pack().unwished(&self.setup, &simple);
        let setup = self.pack().setups.get(&self.setup);
        let roles = setup.map(|setup| setup.roles.as_slice());
        let dealt = roles.unwrap_or_default().iter();
        let mut asks = Asks::default();
        for role in dealt.filter(|role| !changes.without.contains(*role)) {
            asks.roles = asks.roles.saturating_add(1);
            asks.complex = asks.complex.saturating_add(complex.contains(role).into());
        }
        asks
    }

    /// Whether the game has a Narrator.
    #[must_use]
    pub fn narrator(&self) -> NarratorUse {
        self.pack().narrator_for(&self.setup).unwrap_or_default()
    }
}

/// What a game's roles ask of whoever plays them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asks {
    /// How many roles it draws from.
    pub roles: u16,
    /// How many of those ask more, as their pack says.
    pub complex: u16,
}

/// The games of the packs installed.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    games: BTreeMap<String, Entry>,
}

impl Catalog {
    /// Installs a pack from its files, by path within the pack: compiles it, and adds a game for
    /// each of its setups. It's all added or nothing is. Returns the pack, compiled.
    ///
    /// # Errors
    ///
    /// Returns an [`InstallError`] if the pack doesn't compile, is installed already or has a game
    /// whose id is taken.
    pub fn install(
        &mut self,
        files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Arc<Compiled>, InstallError> {
        let output = pack::compile_files(files).map_err(InstallError::Pack)?;
        self.add(Arc::new(output.compiled))
    }

    /// Adds a stored pack from the document it was compiled to, if that's what `fingerprint` is of. Nothing is
    /// compiled ([ADR 0099](../../../docs/adr/0099-storing-packs.md)). Returns the pack.
    ///
    /// # Errors
    ///
    /// Returns an [`InstallError`] if it's another document or can't be played here, or as
    /// [`install`](Self::install) does.
    pub fn add_stored(
        &mut self,
        fingerprint: &str,
        document: &str,
    ) -> Result<Arc<Compiled>, InstallError> {
        if Fingerprint::of(document).to_string() != fingerprint {
            return Err(InstallError::Altered(fingerprint.to_owned()));
        }
        let compiled = Compiled::from_json(document)
            .map_err(|error| InstallError::Unreadable(error.to_string()))?;
        // Compiled by another version, for modules this one may not have.
        for setup in compiled.pack.setups.keys() {
            smallest(&compiled.pack, setup).map_err(InstallError::Unreadable)?;
        }
        self.add(Arc::new(compiled))
    }

    pub(crate) fn add(&mut self, pack: Arc<Compiled>) -> Result<Arc<Compiled>, InstallError> {
        let id = &pack.pack.id;
        if self.games.values().any(|game| game.pack().id == *id) {
            return Err(InstallError::Installed(id.clone()));
        }
        let mut games = Vec::new();
        for setup in pack.pack.setups.keys() {
            let game = game_id(id, setup)?;
            if self.games.contains_key(&game) {
                return Err(InstallError::Taken {
                    setup: setup.clone(),
                    id: game,
                });
            }
            games.push(Entry {
                id: game,
                setup: setup.clone(),
                pack: Arc::clone(&pack),
            });
        }
        let games = games.into_iter().map(|game| (game.id.clone(), game));
        self.games.extend(games);
        Ok(pack)
    }

    /// Adds a stored pack as [`add_stored`](Self::add_stored) does, in place of any other version of it that
    /// was added. A pack that comes with the app can't be replaced. If it fails, nothing has changed.
    ///
    /// # Errors
    ///
    /// Returns an [`InstallError`] as [`add_stored`](Self::add_stored) does.
    pub fn replace_stored(
        &mut self,
        fingerprint: &str,
        document: &str,
    ) -> Result<Arc<Compiled>, InstallError> {
        let mut alone = Self::default();
        let id = alone.add_stored(fingerprint, document)?.pack.id.clone();
        if built_in()?.games.values().any(|game| game.pack().id == id) {
            return Err(InstallError::Installed(id));
        }
        let mut next = self.clone();
        next.games.retain(|_, game| game.pack().id != id);
        let added = next.add_stored(fingerprint, document)?;
        *self = next;
        Ok(added)
    }

    /// The version of a pack that's here, by its id.
    #[must_use]
    pub fn pack(&self, id: &PackId) -> Option<&Arc<Compiled>> {
        let game = self.games.values().find(|game| game.pack().id == *id)?;
        Some(&game.pack)
    }

    /// Every game, by id.
    pub fn games(&self) -> impl Iterator<Item = &Entry> {
        self.games.values()
    }

    /// The game with this id.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.games.get(id)
    }

    /// The games an instance offers: those it enables that exist here, in its order, or the
    /// default if it enables none of them.
    #[must_use]
    pub fn offered<S: AsRef<str>>(&self, enabled: &[S]) -> Vec<&Entry> {
        let mut games: Vec<&Entry> = Vec::new();
        for id in enabled {
            if let Some(game) = self.find(id.as_ref())
                && !games.iter().any(|g| g.id == game.id)
            {
                games.push(game);
            }
        }
        if games.is_empty() {
            games.extend(self.find(DEFAULT));
        }
        games
    }
}

/// Builds the smallest game of a setup, or says why it can't be.
fn smallest(pack: &CompiledPack, setup: &SetupId) -> Result<Game, String> {
    let config = pack::setup_config(pack, setup.as_str())?;
    let least = config.counts.0.keys().next().copied().unwrap_or(0);
    let use_of = pack.narrator_for(setup).unwrap_or_default();
    let by = if use_of.allows(RunBy::Narrator) {
        RunBy::Narrator
    } else {
        RunBy::Rules
    };
    let played = Played {
        by,
        ..Played::default()
    };
    pack::build_played(pack, setup.as_str(), least, &played).map_err(|error| error.to_string())
}

/// The id of the game a pack's setup makes.
fn game_id(pack: &PackId, setup: &SetupId) -> Result<String, InstallError> {
    let named = |(p, s, _): &&(&str, &str, &str)| *p == pack.as_str() && *s == setup.as_str();
    if let Some((_, _, id)) = NAMED.iter().find(named) {
        return Ok((*id).to_owned());
    }
    let id = format!("{pack}-{setup}");
    if Name::new(id.clone()).is_err() {
        return Err(InstallError::LongId(setup.clone()));
    }
    // Kept for its game even in a catalog that doesn't have it.
    if NAMED.iter().any(|(_, _, named)| *named == id) {
        return Err(InstallError::Taken {
            setup: setup.clone(),
            id,
        });
    }
    Ok(id)
}

/// Compiled once, when first asked for. It never changes, so everything that uses it stays a pure
/// function of what it's given.
static BUILT_IN_CATALOG: LazyLock<Result<Catalog, InstallError>> = LazyLock::new(|| {
    let mut catalog = Catalog::default();
    for files in BUILT_IN {
        let files = files
            .iter()
            .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec()))
            .collect();
        catalog.install(&files)?;
    }
    Ok(catalog)
});

/// The games of the packs that come with the app: those in `content/official`, and those in
/// `content/conformance`, for trying the Narrator's tools. Instances offer only the games they
/// enable.
///
/// # Errors
///
/// Returns an [`InstallError`] if a pack in the repository is broken, which a test catches first.
pub fn built_in() -> Result<&'static Catalog, InstallError> {
    BUILT_IN_CATALOG.as_ref().map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small pack with one setup.
    fn pack(id: &str, setup: &str) -> BTreeMap<String, Vec<u8>> {
        let manifest = format!(
            "id: {id}\nversion: 1.0.0\nlicence: CC-BY-4.0\nprovenance: original\nrating: everyone\n\
             base-language: en\nteams: [keepers, shades]\nplan:\n  start: day\n  phases:\n    \
             - id: day\n      exits:\n        - when: advance\n          then: end\n"
        );
        let setup_file = "players: { min: 2, max: 2 }\nroles: [watcher, shade]\nsettings:\n  \
                          counts: [{ players: 2, keepers: 1, shades: 1 }]\n";
        let text = format!(
            "pack-name = A pack\nteam-keepers = Keepers\nteam-shades = Shades\n\
             role-watcher = Watcher\nrole-shade = Shade\nsetup-{setup} = A setup\n"
        );
        [
            ("pack.yaml".to_owned(), manifest),
            ("roles/watcher.yaml".to_owned(), "team: keepers".to_owned()),
            ("roles/shade.yaml".to_owned(), "team: shades".to_owned()),
            (format!("setups/{setup}.yaml"), setup_file.to_owned()),
            ("i18n/en.ftl".to_owned(), text),
        ]
        .into_iter()
        .map(|(path, text)| (path, text.into_bytes()))
        .collect()
    }

    fn ids(catalog: &Catalog) -> Vec<&str> {
        catalog.games().map(Entry::id).collect()
    }

    #[test]
    fn every_built_in_game_keeps_its_id_and_builds_at_its_smallest() {
        let catalog = built_in().unwrap_or_else(|error| panic!("{error}"));
        let ids = ids(catalog);
        for id in [
            "werewolf",
            "werewolf-wise-woman",
            "low-tide",
            "long-night",
            "mistfall",
        ] {
            assert!(ids.contains(&id), "{id}: {ids:?}");
        }
        for game in catalog.games() {
            let config = pack::setup_config(game.pack(), game.setup()).unwrap();
            let least = *config.counts.0.keys().next().unwrap();
            game.build(least).unwrap();
        }
    }

    #[test]
    fn a_game_is_titled_by_its_setup_unless_its_called_what_its_pack_is() {
        let title = |id| built_in().unwrap().find(id).unwrap().title();
        assert_eq!(title("werewolf"), "pack-name");
        assert_eq!(title("werewolf-wise-woman"), "setup-wise-woman");
        assert_eq!(title("low-tide"), "setup-low-tide");
    }

    #[test]
    fn a_pack_installs_beside_the_built_in_ones() {
        let mut catalog = built_in().unwrap().clone();
        let compiled = catalog.install(&pack("lantern", "vigil")).unwrap();
        let game = catalog.find("lantern-vigil").unwrap();
        assert_eq!(game.compiled(), &*compiled);
        assert_eq!(game.setup(), "vigil");
        game.build(2).unwrap();
        assert!(catalog.find("werewolf").is_some());
        assert!(built_in().unwrap().find("lantern-vigil").is_none());
    }

    #[test]
    fn a_pack_that_would_take_anothers_place_is_refused_whole() {
        let mut catalog = Catalog::default();
        catalog.install(&pack("lantern", "night-watch")).unwrap();
        let before = ids(&catalog).join(" ");
        let again = catalog.install(&pack("lantern", "vigil")).unwrap_err();
        assert!(matches!(again, InstallError::Installed(_)), "{again}");
        let taken = catalog
            .install(&pack("lantern-night", "watch"))
            .unwrap_err();
        assert!(
            matches!(taken, InstallError::Taken { ref id, .. } if id == "lantern-night-watch"),
            "{taken}"
        );
        // Kept for Fenlight, installed or not.
        let kept = catalog.install(&pack("low", "tide")).unwrap_err();
        assert!(matches!(kept, InstallError::Taken { .. }), "{kept}");
        let long = catalog
            .install(&pack(&"a".repeat(40), &"b".repeat(40)))
            .unwrap_err();
        assert!(matches!(long, InstallError::LongId(_)), "{long}");
        let broken = catalog.install(&BTreeMap::new()).unwrap_err();
        assert!(matches!(broken, InstallError::Pack(_)), "{broken}");
        assert_eq!(ids(&catalog).join(" "), before);
    }

    #[test]
    fn a_stored_pack_plays_as_it_did_when_it_was_compiled() {
        let mut first = Catalog::default();
        let compiled = first.install(&pack("lantern", "vigil")).unwrap();
        let mut catalog = built_in().unwrap().clone();
        let fingerprint = compiled.fingerprint.to_string();
        let stored = catalog.add_stored(&fingerprint, &compiled.json).unwrap();
        assert_eq!(stored, compiled);
        catalog.find("lantern-vigil").unwrap().build(2).unwrap();
        // Every built-in pack could be stored too, modules and all.
        for game in built_in().unwrap().games() {
            let Compiled {
                json, fingerprint, ..
            } = game.compiled();
            let mut alone = Catalog::default();
            alone.add_stored(&fingerprint.to_string(), json).unwrap();
            assert!(alone.find(game.id()).is_some());
        }
    }

    #[test]
    fn a_stored_pack_that_isnt_what_was_compiled_is_refused() {
        let mut catalog = Catalog::default();
        let compiled = Catalog::default()
            .install(&pack("lantern", "vigil"))
            .unwrap();
        let altered = compiled.json.replace("Keepers", "Sleepers");
        let kept = compiled.fingerprint.to_string();
        let error = catalog.add_stored(&kept, &altered).unwrap_err();
        assert!(matches!(error, InstallError::Altered(_)), "{error}");
        // Its own fingerprint, but no pack, or one written another way.
        for document in ["{}".to_owned(), format!(" {}", compiled.json)] {
            let own = Fingerprint::of(&document).to_string();
            let error = catalog.add_stored(&own, &document).unwrap_err();
            assert!(matches!(error, InstallError::Unreadable(_)), "{error}");
        }
        assert_eq!(catalog.games().count(), 0);
    }

    #[test]
    fn a_stored_pack_cant_take_a_built_in_ones_name() {
        let mut catalog = built_in().unwrap().clone();
        let compiled = Catalog::default()
            .install(&pack("werewolf", "vigil"))
            .unwrap();
        let error = catalog
            .add_stored(&compiled.fingerprint.to_string(), &compiled.json)
            .unwrap_err();
        assert!(matches!(error, InstallError::Installed(_)), "{error}");
    }

    #[test]
    fn another_version_of_a_stored_pack_takes_the_firsts_place() {
        let compiled = |setup| Catalog::default().install(&pack("lantern", setup)).unwrap();
        let mut catalog = built_in().unwrap().clone();
        let count = catalog.games().count();
        for setup in ["vigil", "watch"] {
            let next = compiled(setup);
            catalog
                .replace_stored(&next.fingerprint.to_string(), &next.json)
                .unwrap();
            assert!(catalog.find(&format!("lantern-{setup}")).is_some());
            assert_eq!(catalog.games().count(), count + 1);
        }
        // One that comes with the app stays as it came.
        let ours = Catalog::default()
            .install(&pack("werewolf", "vigil"))
            .unwrap();
        let error = catalog
            .replace_stored(&ours.fingerprint.to_string(), &ours.json)
            .unwrap_err();
        assert!(matches!(error, InstallError::Installed(_)), "{error}");
        assert!(catalog.find("werewolf").is_some());
        // Its setup would take another pack's id, so the version there is stays.
        let taken = compiled("vigil");
        catalog.install(&pack("lantern-vigil", "x")).unwrap();
        let before = ids(&catalog).join(" ");
        assert!(catalog.replace_stored("sha256:other", &taken.json).is_err());
        assert_eq!(ids(&catalog).join(" "), before);
    }

    #[test]
    fn an_instance_offers_the_games_it_enables_or_else_werewolf() {
        let catalog = built_in().unwrap();
        let offered = |enabled: &[&str]| -> Vec<&str> {
            catalog
                .offered(enabled)
                .into_iter()
                .map(Entry::id)
                .collect()
        };
        assert_eq!(offered(&[]), ["werewolf"]);
        assert_eq!(offered(&["low-tide"]), ["low-tide"]);
        assert_eq!(
            offered(&["low-tide", "nonesuch", "werewolf", "low-tide"]),
            ["low-tide", "werewolf"]
        );
        assert_eq!(offered(&["nonesuch"]), ["werewolf"]);
        assert!(catalog.find("nonesuch").is_none());
    }
}
