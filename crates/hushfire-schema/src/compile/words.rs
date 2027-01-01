//! Compiling what a pack says and shows: its text and its art.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::Name;

use crate::canonical::sha256_hex;
use crate::diagnostic::{Diagnostic, Problem};
use crate::modifier::Modifier;
use crate::pack::{ArtFile, ArtName, CategoryId, Language, Role, RoleId, Setup, SetupId, TeamId};
use crate::source::ManifestSource;
use crate::text;

use super::{Compiler, Completeness, Read};

impl Compiler<'_, '_> {
    pub(super) fn art(&mut self, roles: &BTreeMap<RoleId, Role>) -> BTreeMap<ArtName, ArtFile> {
        let used: BTreeSet<&ArtName> = roles.values().filter_map(|r| r.icon.as_ref()).collect();
        let mut art = BTreeMap::new();
        for (name, (path, bytes)) in &self.files.art {
            if !used.contains(name) {
                self.out.push(Diagnostic::warning(
                    path,
                    None,
                    Problem::UnusedArt(name.clone()),
                ));
            }
            art.insert(
                name.clone(),
                ArtFile {
                    media_type: name.media_type(),
                    size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                    sha256: sha256_hex(bytes),
                },
            );
        }
        art
    }

    pub(super) fn text(
        &mut self,
        manifest: &Read<'_, ManifestSource>,
        (teams, categories): (&[TeamId], &[CategoryId]),
        roles: &BTreeMap<RoleId, Role>,
        (setups, modifiers): (&BTreeMap<SetupId, Setup>, &BTreeMap<Name, Modifier>),
    ) -> (
        BTreeMap<Language, BTreeMap<String, String>>,
        BTreeMap<Language, Completeness>,
    ) {
        let mut text = BTreeMap::new();
        for file in &self.files.translations {
            text.insert(file.id.clone(), text::read(file.path, file.text, self.out));
        }

        let base_language = &manifest.value.base_language;
        let Some(base) = text.get(base_language) else {
            self.out.push(Diagnostic::error(
                self.manifest_path(),
                manifest.node.get("base-language").map(|n| n.location),
                Problem::MissingBaseLanguage(base_language.clone()),
            ));
            return (text, BTreeMap::new());
        };
        let base_path = format!("i18n/{base_language}.ftl");

        let mut needed = vec![("pack-name".to_owned(), "to name the pack".to_owned())];
        needed.extend(
            teams
                .iter()
                .map(|t| (format!("team-{t}"), format!("to name team `{t}`"))),
        );
        needed.extend(
            categories
                .iter()
                .map(|c| (format!("category-{c}"), format!("to name category `{c}`"))),
        );
        needed.extend(
            roles
                .keys()
                .map(|r| (format!("role-{r}"), format!("to name role `{r}`"))),
        );
        needed.extend(
            setups
                .keys()
                .map(|s| (format!("setup-{s}"), format!("to name setup `{s}`"))),
        );
        needed.extend(
            modifiers
                .keys()
                .map(|m| (format!("modifier-{m}"), format!("to name modifier `{m}`"))),
        );
        let shown: BTreeSet<&Name> = setups.values().flat_map(|s| &s.rules).collect();
        needed.extend(
            shown
                .into_iter()
                .map(|r| (format!("rule-{r}"), format!("to show rule `{r}`"))),
        );
        needed.extend(self.files.art.keys().map(|a| {
            (
                format!("art-{}", a.stem()),
                format!("to describe art/{a} for people who can't see it"),
            )
        }));
        for id in modifiers.keys().map(|m| format!("modifier-{m}")) {
            // Nobody could choose one without knowing what it does.
            if base
                .get(&id)
                .is_some_and(|text| !text.contains("\n    .help ="))
            {
                self.out.push(Diagnostic::error(
                    &base_path,
                    None,
                    Problem::MissingMessage {
                        id: format!("{id}.help"),
                        why: "to say what the modifier does".to_owned(),
                    },
                ));
            }
        }
        for (id, why) in needed {
            if !base.contains_key(&id) {
                self.out.push(Diagnostic::error(
                    &base_path,
                    None,
                    Problem::MissingMessage { id, why },
                ));
            }
        }

        let mut languages = BTreeMap::new();
        for file in &self.files.translations {
            let Some(messages) = text.get(&file.id) else {
                continue;
            };
            for id in messages.keys().filter(|id| !base.contains_key(*id)) {
                self.out.push(Diagnostic::warning(
                    file.path,
                    None,
                    Problem::ExtraMessage(id.clone()),
                ));
            }
            languages.insert(
                file.id.clone(),
                Completeness {
                    translated: messages.keys().filter(|id| base.contains_key(*id)).count(),
                    total: base.len(),
                },
            );
        }
        (text, languages)
    }
}
