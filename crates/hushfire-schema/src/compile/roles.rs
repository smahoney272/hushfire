//! Compiling roles and the abilities they hold.

use std::collections::BTreeMap;

use hushfire_engine::id::Name;
use hushfire_engine::language::check::CheckError;
use hushfire_engine::language::rules::{Decls, Rules, RulesDef};
use hushfire_engine::language::script::ScriptError;

use crate::diagnostic::{Diagnostic, Problem, suggest};
use crate::pack::{Adjustment, ArtName, CategoryId, PackRules, Role, RoleId, TeamId, rule_roles};
use crate::source::{RoleSource, RulesSource};
use crate::yaml::{Location, Node};

use super::{Compiler, DataFile, Known, Provided, Read, Written, merge};

impl<'a> Compiler<'a, '_> {
    pub(super) fn roles(
        &mut self,
        sources: Vec<(RoleId, Read<'_, RoleSource>)>,
        known: &Known<'_>,
        provided: &Provided,
    ) -> (BTreeMap<RoleId, Role>, Vec<Written>) {
        let mut roles = BTreeMap::new();
        let mut written = Vec::new();
        for (id, read) in sources {
            if let Some(pack) = provided.roles.get(&id) {
                self.out.push(Diagnostic::error(
                    read.path,
                    None,
                    Problem::RoleClash {
                        role: id.clone(),
                        pack: pack.clone(),
                    },
                ));
            }
            let RoleSource {
                team,
                category,
                adjusts,
                complex,
                icon,
                abilities,
            } = read.value;
            let teams = known.teams;
            if !teams.contains(&team) {
                self.out.push(Diagnostic::error(
                    read.path,
                    read.node.get("team").map(|n| n.location),
                    Problem::UnknownTeam {
                        suggestion: suggest(team.as_str(), teams.iter().map(|t| t.as_str())),
                        team: team.clone(),
                    },
                ));
            }
            if let Some(icon) = &icon
                && !self.files.art.contains_key(icon)
            {
                self.out.push(Diagnostic::error(
                    read.path,
                    read.node.get("icon").map(|n| n.location),
                    Problem::UnknownArt {
                        suggestion: suggest(
                            icon.as_str(),
                            self.files.art.keys().map(ArtName::as_str),
                        ),
                        art: icon.clone(),
                    },
                ));
            }
            let category = self.category((read.path, &read.node), category, &team, known);
            self.adjusts((read.path, &read.node), &adjusts, known);
            let list = read.node.get("abilities");
            roles.insert(
                id,
                Role {
                    team,
                    category,
                    adjusts,
                    complex,
                    icon,
                    abilities: abilities.iter().map(|a| a.id().clone()).collect(),
                },
            );
            written.extend(Written::list(read.path, list, abilities));
        }
        (roles, written)
    }

    /// A role's category: the one it names, which must be known, or its team.
    pub(super) fn category(
        &mut self,
        (path, node): (&str, &Node),
        named: Option<CategoryId>,
        team: &TeamId,
        known: &Known<'_>,
    ) -> CategoryId {
        let Some(category) = named else {
            return CategoryId(team.0.clone());
        };
        if !known.categories.contains(&category) {
            self.out.push(Diagnostic::error(
                path,
                node.get("category").map(|n| n.location),
                Problem::UnknownCategory {
                    suggestion: suggest(
                        category.as_str(),
                        known.categories.iter().map(|c| c.as_str()),
                    ),
                    category: category.clone(),
                },
            ));
        }
        category
    }

    /// Checks a role's count changes: each names known categories, or teams, and adds up to zero.
    fn adjusts(&mut self, (path, node): (&str, &Node), adjusts: &[Adjustment], known: &Known<'_>) {
        for (i, option) in adjusts.iter().enumerate() {
            let at = node
                .get("adjusts")
                .and_then(|n| n.item(i))
                .map(|n| n.location);
            let total: i32 = option.values().map(|n| i32::from(*n)).sum();
            if total != 0 {
                self.out.push(Diagnostic::error(
                    path,
                    at,
                    Problem::UnbalancedAdjustment(total),
                ));
            }
            for category in option.keys() {
                let is_team = known.teams.iter().any(|t| t.0 == category.0);
                if !is_team && !known.categories.contains(category) {
                    self.out.push(Diagnostic::error(
                        path,
                        at,
                        Problem::UnknownCategory {
                            suggestion: suggest(
                                category.as_str(),
                                known.categories.iter().map(|c| c.as_str()),
                            ),
                            category: category.clone(),
                        },
                    ));
                }
            }
        }
    }

    /// Puts the pack's rules together from its roles and `rules/`, and checks them.
    pub(super) fn rules(
        &mut self,
        roles: &BTreeMap<RoleId, Role>,
        mut written: Vec<Written>,
        files: Vec<(Name, Read<'_, RulesSource>)>,
    ) -> PackRules {
        let mut def = RulesDef {
            roles: rule_roles(roles),
            scripts: self.scripts(),
            ..RulesDef::default()
        };
        for (_, read) in files {
            let RulesSource {
                presets,
                game_abilities,
                abilities,
                overrides,
                decls,
            } = read.value;
            def.game_abilities
                .extend(game_abilities.iter().map(|a| a.id().clone()));
            for (key, list) in [("game-abilities", game_abilities), ("abilities", abilities)] {
                written.extend(Written::list(read.path, read.node.get(key), list));
            }
            def.overrides.extend(overrides);
            let mut twice = Vec::new();
            for preset in presets {
                if def.presets.iter().any(|p| p.name == preset.name) {
                    twice.push(("preset", preset.name));
                } else {
                    def.presets.push(preset);
                }
            }
            merge_decls(&mut def.decls, decls, &mut twice);
            for (kind, id) in twice {
                let id = id.to_string();
                let problem = Problem::DuplicateDefinition { kind, id };
                self.out.push(Diagnostic::error(read.path, None, problem));
            }
        }
        def.abilities = written.iter().map(|w| w.def.clone()).collect();
        let checked = Rules::compile(def.clone());
        for error in checked.as_ref().err().into_iter().flatten() {
            // An ability that didn't expand is missing too, which its own error already says.
            let defined = |id: &Name| written.iter().any(|w| w.def.id() == id);
            if matches!(error, CheckError::UnknownAbility(_, id) if defined(id)) {
                continue;
            }
            if let CheckError::Script(id, error) = error {
                self.script_problem(id, error);
                continue;
            }
            if let CheckError::UnusedScript(id) = error {
                let path = self.script_path(id);
                let problem = Problem::Ability(error.clone());
                self.out.push(Diagnostic::error(path, None, problem));
                continue;
            }
            // The last definition is the one at fault when there are two.
            let place = written
                .iter()
                .rfind(|w| error.about() == Some(w.def.id()))
                .map(|w| (w.path.as_str(), w.location));
            let elsewhere = self.files.rules.first().map_or("", |f| f.path);
            let (path, location) = place.unwrap_or((elsewhere, None));
            self.out.push(Diagnostic::error(
                path,
                location,
                Problem::Ability(error.clone()),
            ));
        }
        checked.map_or_default(|rules| PackRules {
            abilities: rules.abilities().cloned().collect(),
            game_abilities: def.game_abilities,
            overrides: def.overrides,
            decls: def.decls,
            scripts: def.scripts,
        })
    }

    fn scripts(&self) -> BTreeMap<Name, String> {
        let scripts = self.files.scripts.iter();
        // The same script has the same fingerprint however its lines end.
        let text = |script: &DataFile<'_, Name>| script.text.replace("\r\n", "\n");
        scripts.map(|s| (s.id.clone(), text(s))).collect()
    }

    /// The file a script is in.
    fn script_path(&self, script: &Name) -> &'a str {
        let file = self.files.scripts.iter().find(|s| s.id == *script);
        file.map_or("", |file| file.path)
    }

    fn script_problem(&mut self, script: &Name, error: &ScriptError) {
        let path = self.script_path(script);
        let place = |at| usize::try_from(at).ok().filter(|at| *at > 0);
        let location = place(error.line).map(|line| Location {
            line,
            column: place(error.column).unwrap_or(1),
        });
        self.out.push(Diagnostic::error(
            path,
            location,
            Problem::Script(error.why.clone()),
        ));
    }
}

/// Adds one file's declarations to the pack's, and lists those there already.
fn merge_decls(all: &mut Decls, decls: Decls, twice: &mut Vec<(&'static str, Name)>) {
    merge("marker", &mut all.markers, decls.markers, twice);
    merge("event", &mut all.events, decls.events, twice);
    merge("query", &mut all.queries, decls.queries, twice);
    merge("falsifier", &mut all.falsifiers, decls.falsifiers, twice);
    merge("table", &mut all.tables, decls.tables, twice);
    merge("relation", &mut all.relations, decls.relations, twice);
    merge("channel", &mut all.channels, decls.channels, twice);
    merge("state", &mut all.states, decls.states, twice);
    if let Some(wills) = decls.wills
        && all.wills.replace(wills).is_some()
    {
        twice.push(("rules for", hushfire_engine::name!("wills")));
    }
    merge(
        "information policy",
        &mut all.policies,
        decls.policies,
        twice,
    );
}
