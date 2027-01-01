//! Adds new roles to a game that comes with the app, by changing a copy of its pack's files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use hushfire_games::catalog;
use hushfire_schema::yaml::{self, Node, NodeKind, Style};
use serde_json::{Map, Value, json};

use crate::pattern::{GUARDED, Turn, near};
use crate::recipe::{NewRole, Recipe, RecipeProblem};
use crate::rule::{Rule, Then, living};
use crate::{MakeError, PackFiles, Pattern};

/// The folder and extension of a role, a setup and a modifier.
const ROLES: &str = "roles/";
const SETUPS: &str = "setups/";
const MODIFIERS: &str = "modifiers/";
const YAML: &str = ".yaml";
const ENGLISH: &str = "i18n/en.ftl";

/// The game's pack, with only the recipe's setup in it, and the new roles added.
pub(crate) fn add_roles(recipe: &Recipe) -> Result<PackFiles, MakeError> {
    let unread = |what: &str| MakeError::Base(what.to_owned());
    let games = catalog::built_in().map_err(|error| MakeError::Base(error.to_string()))?;
    let game = games.find(&recipe.base).ok_or(RecipeProblem::UnknownGame)?;
    let from = game.pack().id.as_str();
    let source = catalog::source(from).ok_or_else(|| unread(from))?;
    let mut source: BTreeMap<&str, &str> = source
        .filter_map(|(path, bytes)| Some((path, std::str::from_utf8(bytes).ok()?)))
        .collect();
    let mut take = |path: &str| {
        let text = source.remove(path).ok_or_else(|| unread(path))?;
        read(path, text)
    };
    let mut manifest = take("pack.yaml")?;
    let mut setup = take(&format!("{SETUPS}{}{YAML}", game.setup()))?;

    let own = names(&setup["roles"]);
    if let Some(role) = recipe
        .roles
        .iter()
        .position(|new| own.contains(new.id.as_str()))
    {
        return Err(RecipeProblem::SameRole { role }.into());
    }
    let title = message(
        source.get(ENGLISH).copied().unwrap_or_default(),
        "pack-name",
    );
    describe(&mut manifest, recipe, title.as_deref().unwrap_or(from));
    add_to_setup(&mut setup, recipe);
    let steps = steps(&mut manifest, &mut setup).ok_or_else(|| unread("the night"))?;
    add_to_night(steps, recipe);

    let mut files = PackFiles::new();
    let mut texts = Vec::new();
    let mut modifiers = BTreeMap::new();
    for (path, text) in source {
        let id = |folder: &str| path.strip_prefix(folder)?.strip_suffix(YAML);
        if path == "README.md" || path.starts_with(SETUPS) {
            continue;
        }
        if path.starts_with("i18n/") {
            texts.push((path, text));
        } else if let Some(modifier) = id(MODIFIERS) {
            modifiers.insert(modifier.to_owned(), read(path, text)?);
        } else if id(ROLES).is_none_or(|role| own.contains(role)) {
            files.insert(path.to_owned(), text.as_bytes().to_vec());
        }
    }
    let modifiers = fit_modifiers(modifiers, game.setup());
    let keeps = |id: &str| {
        let role = |id: &str| own.contains(id);
        id != "pack-name"
            && !id.starts_with("setup-")
            && id.strip_prefix("role-").is_none_or(role)
            && id
                .strip_prefix("modifier-")
                .is_none_or(|id| modifiers.contains_key(id))
    };
    for (path, text) in texts {
        let mut text = without(text, keeps);
        if path == ENGLISH {
            text.push_str(&words(recipe));
        }
        files.insert(path.to_owned(), text.into_bytes());
    }
    for (id, modifier) in &modifiers {
        write(&mut files, &format!("{MODIFIERS}{id}"), modifier);
    }
    for role in &recipe.roles {
        write(&mut files, &format!("{ROLES}{}", role.id), &role_file(role));
    }
    if recipe.abilities().any(|a| {
        matches!(
            a,
            Pattern::Protect { .. }
                | Pattern::Rule(Rule {
                    then: Then::Guard,
                    ..
                })
        )
    }) {
        write(&mut files, &format!("rules/{GUARDED}"), &guarding());
    }
    write(&mut files, "pack", &manifest);
    write(&mut files, &format!("{SETUPS}{}", recipe.id), &setup);
    Ok(files)
}

/// Says what the pack is, and what it was made from.
fn describe(manifest: &mut Value, recipe: &Recipe, title: &str) {
    let version = &manifest["version"];
    let title = format!("{title} {}", version.as_str().unwrap_or_default());
    let licence = manifest["licence"].clone();
    manifest["provenance"] = json!({ "adapted": {
        "title": title,
        "author": env!("CARGO_PKG_AUTHORS"),
        "url": env!("CARGO_PKG_REPOSITORY"),
        "licence": licence,
    } });
    manifest["id"] = json!(recipe.id);
    manifest["version"] = json!(format!("{}.0.0", recipe.release));
    manifest["rating"] = json!(recipe.rating);
    if recipe.needs_narrator() {
        manifest["narrator"] = json!("needed");
        if let Some(manifest) = manifest.as_object_mut() {
            manifest.remove("without-narrator");
        }
    }
}

/// Has the setup deal the new roles.
fn add_to_setup(setup: &mut Value, recipe: &Recipe) {
    if let Some(roles) = setup["roles"].as_array_mut() {
        roles.extend(recipe.roles.iter().map(|role| json!(role.id)));
    }
    let always = recipe.roles.iter().filter(|role| role.always);
    let required: Vec<_> = always.map(|role| json!({ "required": role.id })).collect();
    if !required.is_empty() {
        let constraints = &mut setup["settings"]["constraints"];
        match constraints.as_array_mut() {
            Some(constraints) => constraints.extend(required),
            None => *constraints = Value::Array(required),
        }
    }
    if recipe.needs_narrator()
        && let Some(setup) = setup.as_object_mut()
    {
        setup.insert("narrator".to_owned(), json!("needed"));
        setup.remove("without-narrator");
    }
}

/// The settings of the night's order: the setup's own steps if it has some, and otherwise the pack's.
fn steps<'v>(manifest: &'v mut Value, setup: &'v mut Value) -> Option<&'v mut Value> {
    let own = "/plan/settings/night/night-order";
    if setup
        .pointer(own)
        .is_some_and(|night| night.get("steps").is_some())
    {
        return setup.pointer_mut(own);
    }
    let phases = manifest["plan"]["phases"].as_array_mut()?;
    let night = phases.iter_mut().find(|phase| phase["id"] == "night")?;
    let modules = night["modules"].as_array_mut()?;
    let order = modules
        .iter_mut()
        .find(|used| used["module"] == "night-order")?;
    Some(&mut order["settings"])
}

/// Gives each new role that acts at night its turn.
fn add_to_night(settings: &mut Value, recipe: &Recipe) {
    if recipe.needs_narrator() {
        settings["narrator-choices"] = json!("ask");
    }
    let Some(steps) = settings["steps"].as_array_mut() else {
        return;
    };
    for role in &recipe.roles {
        let step = json!({ "role": role.id });
        match role.abilities.iter().find_map(Pattern::turn) {
            Some(Turn::First) => steps.insert(0, step),
            Some(Turn::WithAttacks) => {
                let last = steps.iter().rposition(|step| step.get("release").is_some());
                let at = last.map_or(steps.len(), |last| last.saturating_add(1));
                steps.insert(at, json!({ "role": role.id, "release": "dawn" }));
            }
            Some(Turn::Last) => steps.push(step),
            None => {}
        }
    }
}

/// The modifiers that are for this setup, now that it's the only one.
fn fit_modifiers(all: BTreeMap<String, Value>, setup: &str) -> BTreeMap<String, Value> {
    let is_for = |modifier: &Value| {
        let setups = modifier.get("setups");
        setups.is_none_or(|setups| names(setups).contains(setup))
    };
    let mut kept: BTreeMap<_, _> = all.into_iter().filter(|(_, m)| is_for(m)).collect();
    let ids: BTreeSet<String> = kept.keys().cloned().collect();
    for modifier in kept.values_mut().filter_map(Value::as_object_mut) {
        modifier.remove("setups");
        if let Some(excludes) = modifier.get_mut("excludes").and_then(Value::as_array_mut) {
            excludes.retain(|other| other.as_str().is_some_and(|other| ids.contains(other)));
        }
    }
    kept
}

fn role_file(role: &NewRole) -> Value {
    let id = role.id.as_str();
    let abilities = role.abilities.iter().enumerate();
    let abilities: Vec<_> = abilities.map(|(at, a)| a.ability(id, at)).collect();
    json!({ "team": role.team, "complex": role.is_complex(), "abilities": abilities })
}

/// A player a new role protects survives an attack.
fn guarding() -> Value {
    let player = json!({ "field": { "of": "arg", "field": "0" } });
    let filter = json!({ "has": { "on": player, "kind": GUARDED } });
    let trigger =
        json!({ "static": { "query": "defence", "filter": filter, "value": { "int": 1 } } });
    json!({ "game-abilities": [{ "ability": { "id": GUARDED, "trigger": trigger } }] })
}

/// The new pack's text: what someone wrote, and what players are told by the abilities that need their own words.
fn words(recipe: &Recipe) -> String {
    let mut text = String::from("\n");
    let mut add = |id: &str, says: &str| {
        // Writing to a string never fails.
        let _ = writeln!(text, "{id} = {says}");
    };
    let name = plain(&recipe.name);
    add("pack-name", &name);
    add(&format!("setup-{}", recipe.id), &name);
    for role in &recipe.roles {
        let id = role.id.as_str();
        let (name, card) = (plain(&role.name), plain(&role.card));
        add(
            &format!("role-{id}"),
            &format!("{name}\n    .help = {card}"),
        );
        if let Some(asks) = &role.asks {
            add(&format!("night-choice-{id}"), &plain(asks));
        }
        for ability in &role.abilities {
            if let Pattern::Judged { .. } = ability {
                let ability = format!("ability-{}", ability.id_for(id));
                add(&ability, &format!("{name}\n    .help = {card}"));
            }
        }
    }
    let counted: BTreeSet<_> = recipe.abilities().filter_map(counted).collect();
    for team in counted {
        let fact = near(team);
        let near = "Of the living players nearest you, one each side, this many are with";
        add(
            &format!("told-{fact}"),
            &format!("{near} {{ team-{team} }}: {{ ${fact} }}."),
        );
        add(
            &format!("gesture-{fact}"),
            &format!("Hold up this many fingers: {{ ${fact} }}."),
        );
    }
    let living_on: BTreeSet<_> = recipe.abilities().filter_map(living_counted).collect();
    for team in living_on {
        let fact = living(team);
        add(
            &format!("told-{fact}"),
            &format!("This many living players are with {{ team-{team} }}: {{ ${fact} }}."),
        );
        add(
            &format!("gesture-{fact}"),
            &format!("Hold up this many fingers: {{ ${fact} }}."),
        );
    }
    text
}

fn living_counted(ability: &Pattern) -> Option<&String> {
    match ability {
        Pattern::Rule(rule) => rule.counts(),
        _ => None,
    }
}

fn counted(ability: &Pattern) -> Option<&String> {
    match ability {
        Pattern::CountNeighbours { team } => Some(team),
        _ => None,
    }
}

/// Text someone wrote, on one line and with nothing in it that Fluent would read as more than text.
fn plain(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut plain = String::with_capacity(line.len());
    for letter in line.chars() {
        match letter {
            '{' => plain.push_str("{\"{\"}"),
            '}' => plain.push_str("{\"}\"}"),
            letter => plain.push(letter),
        }
    }
    plain
}

/// A Fluent file without the messages that aren't kept. A message runs until the next line that starts at the edge.
fn without(text: &str, keeps: impl Fn(&str) -> bool) -> String {
    let mut kept = true;
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if !line.is_empty() && !line.starts_with([' ', '}']) {
            kept = line.split_once(" =").is_none_or(|(id, _)| keeps(id));
        }
        if kept {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// What a one-line message in a Fluent file says.
fn message(text: &str, id: &str) -> Option<String> {
    let says = |line: &str| Some(line.strip_prefix(id)?.strip_prefix(" = ")?.to_owned());
    text.lines().find_map(says)
}

/// The texts in a list.
fn names(list: &Value) -> BTreeSet<String> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(|name| Some(name.as_str()?.to_owned()))
        .collect()
}

fn write(files: &mut PackFiles, path: &str, value: &Value) {
    // JSON is YAML too, and a pack's files can be either.
    files.insert(format!("{path}.json"), format!("{value:#}\n").into_bytes());
}

fn read(path: &str, text: &str) -> Result<Value, MakeError> {
    let node = yaml::parse(text).map_err(|error| MakeError::Base(format!("{path}: {error}")))?;
    Ok(value(&node))
}

/// A YAML value in JSON, reading what's written bare as the pack format does.
fn value(node: &Node) -> Value {
    match &node.kind {
        NodeKind::Scalar { text, style } => match (style, text.as_str()) {
            (Style::Plain, "true") => Value::Bool(true),
            (Style::Plain, "false") => Value::Bool(false),
            (Style::Plain, "~") => Value::Null,
            (Style::Plain, bare) => bare
                .parse::<i64>()
                .map_or_else(|_| json!(bare), |number| json!(number)),
            (Style::Quoted, quoted) => json!(quoted),
        },
        NodeKind::List(items) => items.iter().map(value).collect(),
        NodeKind::Map(entries) => {
            let entries = entries
                .iter()
                .map(|(key, held)| (key.scalar().unwrap_or_default().to_owned(), value(held)));
            Value::Object(entries.collect::<Map<_, _>>())
        }
    }
}
