//! Changing who decides what abilities tell players
//! ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)), in whole games.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;
mod packs;

use common::table;
use hushfire_engine::deciding::{Decider, Decision};
use hushfire_engine::engine::{Authority, Game, Rejection, replay};
use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::timing::Layer;
use hushfire_engine::visibility::{Viewer, Visibility};
use hushfire_games::catalog;
use hushfire_games::pack;
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::CompiledPack;

const LOW_TIDE: &str = "low-tide";

fn fenlight(information: &str) -> CompiledPack {
    let mut files = packs::files("conformance/fenlight");
    let setup = files.get_mut("setups/low-tide.yaml").unwrap();
    setup.extend_from_slice(information.as_bytes());
    pack::compile_files(&files).unwrap().compiled.pack
}

fn low_tide(information: &str) -> Game {
    pack::build(&fenlight(information), LOW_TIDE, 7).unwrap()
}

fn started(game: &Game) -> Authority<'_> {
    let mut table = table(game, 1);
    table.submit(Input::Start).unwrap();
    table
}

fn decisions(authority: &Authority<'_>) -> Vec<Decision> {
    authority.view(Viewer::Truth).narrator.unwrap().decisions
}

fn decision(authority: &Authority<'_>, ability: &Name) -> Decision {
    let mut all = decisions(authority).into_iter();
    all.find(|d| d.ability == *ability).unwrap()
}

fn set(
    authority: &mut Authority<'_>,
    by: Actor,
    ability: &Name,
    to: Decider,
) -> Result<(), Rejection> {
    let edit = Edit::Deciders([(ability.clone(), to)].into());
    let input = Input::Edit {
        by,
        edit,
        reason: None,
    };
    authority.submit(input).map(|_| ())
}

#[test]
fn a_game_where_nothing_can_be_false_has_nothing_to_decide() {
    for entry in catalog::built_in().unwrap().games() {
        if entry.pack().id.as_str() == "fenlight" || !entry.narrator().allows(RunBy::Narrator) {
            continue;
        }
        let seats = entry
            .pack()
            .setups
            .iter()
            .find(|(id, _)| id.as_str() == entry.setup())
            .unwrap()
            .1
            .players
            .min;
        let game = entry.build(seats).unwrap();
        assert_eq!(decisions(&table(&game, 1)), [], "{}", entry.id());
    }
}

#[test]
fn the_narrator_decides_until_they_hand_an_ability_over() {
    let game = low_tide("");
    let mut table = started(&game);
    let all = decisions(&table);
    assert!(all.len() > 1);
    for decision in &all {
        assert_eq!(decision.by, Decider::Narrator, "{}", decision.ability);
        assert_eq!(decision.from, Layer::Pack);
        assert_eq!(decision.choices[0], Decider::Narrator);
        assert_eq!(decision.roles.len(), 1);
    }
    let mut roles: Vec<_> = all.iter().map(|d| &d.roles).collect();
    let with_repeats = roles.len();
    roles.dedup();
    let together = roles.len();
    roles.sort();
    roles.dedup();
    assert_eq!(roles.len(), together, "one role's abilities are together");
    assert!(together < with_repeats);
    let ability = &all[0].ability;
    set(&mut table, Actor::Facilitator, ability, Decider::Random).unwrap();
    let changed = decision(&table, ability);
    assert_eq!((changed.by, changed.from), (Decider::Random, Layer::Game));
    assert_eq!(decisions(&table)[1..], all[1..]);
    assert_eq!(replay(table.log()).unwrap(), *table.state());
    // Taking it back is a change made in this game too.
    set(&mut table, Actor::Facilitator, ability, Decider::Narrator).unwrap();
    assert_eq!(decision(&table, ability).by, Decider::Narrator);
}

#[test]
fn only_the_narrator_changes_it_and_only_to_what_suits() {
    let game = low_tide("");
    let mut table = started(&game);
    let ability = decisions(&table)[0].ability.clone();
    for by in [Actor::Host, Actor::Seat(SeatId(0))] {
        let refused = set(&mut table, by, &ability, Decider::Random);
        assert!(matches!(refused, Err(Rejection::NotAllowed)), "{refused:?}");
    }
    let refused = set(
        &mut table,
        Actor::Facilitator,
        &name!("nothing"),
        Decider::Random,
    );
    let bad = Rejection::Refused(Refusal(name!("bad-decider")));
    assert_eq!(refused.unwrap_err().to_string(), bad.to_string());
    assert!(table.state().deciders.is_empty());
}

#[test]
fn setting_what_is_so_already_says_nothing() {
    let game = low_tide("");
    let mut table = started(&game);
    let ability = decisions(&table)[0].ability.clone();
    set(&mut table, Actor::Facilitator, &ability, Decider::Narrator).unwrap();
    assert!(table.state().deciders.is_empty());
}

#[test]
fn no_player_can_tell_that_it_changed() {
    let game = low_tide("");
    let mut table = started(&game);
    let ability = decisions(&table)[0].ability.clone();
    let everyone: Vec<Viewer> = (0..7)
        .map(|seat| Viewer::Seat(SeatId(seat)))
        .chain([Viewer::Public])
        .collect();
    let seen = |table: &Authority<'_>| -> Vec<_> {
        let see = |viewer: &Viewer| (table.view(*viewer), table.story(*viewer));
        everyone.iter().map(see).collect()
    };
    let before = seen(&table);
    let told = table.story(Viewer::Truth).len();
    set(
        &mut table,
        Actor::Facilitator,
        &ability,
        Decider::MostMisleading,
    )
    .unwrap();
    assert_eq!(seen(&table), before);
    assert_eq!(table.story(Viewer::Truth).len(), told + 1);
    let event = Event::DeciderSet {
        ability,
        by: Decider::MostMisleading,
    };
    assert_eq!(event.visibility(), Visibility::TruthOnly);
    for viewer in everyone {
        assert_eq!(event.project(viewer), None);
    }
}

/// A small pack whose one role can be told something each day, chosen by the policies rather than
/// a Narrator.
struct Small {
    /// How true what it's told is.
    truth: &'static str,
    /// What else the ability does.
    also: &'static str,
    /// Settings for the day's modules besides its actions.
    modules: &'static str,
    /// Whether its games have a Narrator.
    narrator: &'static str,
    /// The pack's declarations.
    decls: &'static str,
    /// The setup's own policies.
    information: &'static str,
}

const SMALL: Small = Small {
    truth: "arbitrary",
    also: "",
    modules: "",
    narrator: "optional",
    decls: "{}",
    information: "{}",
};

impl Small {
    fn game(&self, by: RunBy) -> Game {
        let Self {
            truth,
            also,
            modules,
            narrator,
            decls,
            information,
        } = self;
        let files = [
            (
                "pack.yaml",
                format!(
                    "id: small\nversion: 1.0.0\nlicence: CC-BY-4.0\nprovenance: original\n\
                     rating: everyone\nbase-language: en\nteams: [keepers, shades]\n\
                     narrator: {narrator}\nplan:\n  start: day\n  phases:\n    - id: day\n      \
                     modules:\n        - module: day-actions\n          settings: {{ actions: \
                     [{{ ability: watch, public: false }}] }}\n{modules}        - module: \
                     day-clock\n          settings: {{ deadline: dusk, seconds: 60 }}\n      \
                     exits:\n        - when: advance\n          then: end\n        \
                     - when: {{ deadline: dusk }}\n          then: end\n"
                ),
            ),
            (
                "roles/watcher.yaml",
                format!(
                    "team: keepers\nabilities:\n  - ability:\n      id: watch\n      trigger: \
                     {{ act: {{ window: day }} }}\n      body:\n        - tell: {{ to: {{ of: \
                     [me] }}, fact: shades, value: {{ lit: {{ int: 1 }} }}, truth: {truth} }}\n{also}"
                ),
            ),
            ("roles/shade.yaml", "team: shades".to_owned()),
            ("rules/told.yaml", format!("decls: {decls}")),
            (
                "setups/pair.yaml",
                format!(
                    "players: {{ min: 2, max: 2 }}\nroles: [watcher, shade]\nsettings:\n  counts: \
                     [{{ players: 2, keepers: 1, shades: 1 }}]\ninformation: {information}\n"
                ),
            ),
            (
                "i18n/en.ftl",
                "pack-name = A pack\nteam-keepers = Keepers\nteam-shades = Shades\n\
                 role-watcher = Watcher\nrole-shade = Shade\nsetup-pair = A pair\n"
                    .to_owned(),
            ),
        ];
        let files = files.map(|(path, text)| (path.to_owned(), text.into_bytes()));
        let compiled = pack::compile_files(&files.into()).unwrap_or_else(|e| panic!("{e}"));
        pack::build_played(&compiled.compiled.pack, "pair", 2, &by.into()).unwrap()
    }

    fn decisions(&self, by: RunBy) -> Vec<Decision> {
        decisions(&table(&self.game(by), 1))
    }

    fn only(&self) -> Decision {
        let [only] = <[Decision; 1]>::try_from(self.decisions(RunBy::Narrator)).unwrap();
        only
    }
}

#[test]
fn a_pack_that_never_asks_leaves_it_to_the_policies() {
    let pack_says = SMALL.only();
    assert_eq!(
        (pack_says.by, pack_says.from),
        (Decider::Random, Layer::Pack)
    );
    assert!(!pack_says.choices.contains(&Decider::Narrator));
    assert_eq!(pack_says.choices.len(), 3);

    let information = "{ policy: most-misleading }";
    let setup_says = Small {
        information,
        ..SMALL
    }
    .only();
    assert_eq!(
        (setup_says.by, setup_says.from),
        (Decider::MostMisleading, Layer::Setup)
    );

    // The setup's policy doesn't suit the ability, so it's the pack's usual one.
    let suited = Small {
        information,
        decls: "{ policies: { watch: [true-when-allowed, random] } }",
        ..SMALL
    }
    .only();
    assert_eq!(
        (suited.by, suited.from),
        (Decider::TrueWhenAllowed, Layer::Pack)
    );
    let choices = [Decider::TrueWhenAllowed, Decider::Random];
    assert_eq!(suited.choices, choices);
}

#[test]
fn a_choice_that_isnt_offered_is_refused() {
    let game = SMALL.game(RunBy::Narrator);
    let mut table = started(&game);
    let refused = set(
        &mut table,
        Actor::Facilitator,
        &name!("watch"),
        Decider::Narrator,
    );
    assert!(matches!(refused, Err(Rejection::Refused(_))), "{refused:?}");
    assert!(table.state().deciders.is_empty());
}

#[test]
fn a_game_without_a_narrator_has_nobody_to_show_it_to() {
    assert_eq!(SMALL.decisions(RunBy::Rules), []);
}

#[test]
fn what_is_only_false_when_an_ability_fails_counts_only_where_one_can() {
    let auto = Small {
        truth: "auto",
        narrator: "needed",
        ..SMALL
    };
    assert_eq!(auto.decisions(RunBy::Narrator), []);
    let off = "        - module: narrators\n          settings: { in-play: false }\n";
    let on = "        - module: narrators\n          settings: { truthful: narrator-1 }\n";
    let with = |modules| Small { modules, ..auto };
    assert_eq!(with(off).decisions(RunBy::Narrator), []);
    assert_eq!(with(on).decisions(RunBy::Narrator).len(), 1);
    let poisons = Small {
        also: "        - mark: { on: me, kind: malfunction, until: dusk }\n",
        ..auto
    };
    assert_eq!(poisons.decisions(RunBy::Narrator).len(), 1);
}
