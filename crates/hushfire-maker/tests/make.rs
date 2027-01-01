//! Packs made from recipes compile, play to their end and give nothing away.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use hushfire_board::{Action, Board, Played, RunBy};
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::screen::check as screens;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::catalog::{self, Entry};
use hushfire_maker::{MakeError, NewRole, Pattern, Recipe, RecipeProblem, Rule, bases, make};
use hushfire_schema::diagnostic::Problem;
use hushfire_schema::pack::Rating;
use proptest::prelude::*;
use serde_json::json;

const NOON: u32 = 43_200;

/// Every pattern, with every choice of its settings, for a game with these teams.
fn patterns(teams: &[String]) -> Vec<Pattern> {
    let mut all = vec![Pattern::Missed];
    for once in [false, true] {
        all.extend([
            Pattern::LearnTeam { once },
            Pattern::LearnRole { once },
            Pattern::Kill { once },
            Pattern::Protect { once },
            Pattern::Judged { once },
            Pattern::Tough { once },
        ]);
    }
    for team in teams {
        let team = || team.clone();
        all.push(Pattern::CountNeighbours { team: team() });
        all.push(Pattern::Seems { team: team() });
    }
    for count in ["none", "two", "three"] {
        let votes = serde_json::json!({ "is": "votes", "count": count });
        all.push(serde_json::from_value(votes).unwrap());
    }
    all.extend(rules(teams).into_iter().map(Pattern::Rule));
    all
}

fn rule(
    when: &serde_json::Value,
    only: &[serde_json::Value],
    then: &serde_json::Value,
    once: bool,
) -> Rule {
    let rule = serde_json::json!({ "when": when, "only": only, "then": then, "once": once });
    serde_json::from_value(rule).unwrap()
}

/// Every rule whose parts go together, with each condition on its own.
fn rules(teams: &[String]) -> Vec<Rule> {
    static MADE: Mutex<BTreeMap<Vec<String>, Vec<Rule>>> = Mutex::new(BTreeMap::new());
    let mut made = MADE.lock().unwrap();
    made.entry(teams.to_vec())
        .or_insert_with(|| all_rules(teams))
        .clone()
}

fn all_rules(teams: &[String]) -> Vec<Rule> {
    let mut whens = vec![
        json!({ "is": "night" }),
        json!({ "is": "left", "living": 5 }),
    ];
    for who in ["me", "neighbour", "other"] {
        for how in ["any", "voted-out", "killed"] {
            whens.push(json!({ "is": "dies", "who": who, "how": how }));
        }
    }
    let mut onlys = vec![
        vec![],
        vec![json!({ "is": "at-most", "living": 6 })],
        vec![json!({ "is": "at-least", "living": 4 })],
    ];
    let plain = [
        "learn-role",
        "vision",
        "kill-neighbours",
        "guard",
        "win",
        "lose",
    ];
    let mut thens: Vec<_> = plain.iter().map(|is| json!({ "is": is })).collect();
    for team in teams {
        onlys.push(vec![json!({ "is": "side", "team": team })]);
        thens.push(json!({ "is": "count", "team": team }));
        thens.push(json!({ "is": "join", "team": team }));
    }
    let mut all = Vec::new();
    for when in &whens {
        for only in &onlys {
            for then in &thens {
                all.push(rule(when, only, then, false));
            }
        }
    }
    let sound = |rule: &Rule| {
        let made = role("ferryman", &teams[0], vec![Pattern::Rule(rule.clone())]);
        let base = bases()
            .into_iter()
            .find(|base| base.teams == teams)
            .unwrap();
        !matches!(
            make(&recipe(&base.game, vec![made])),
            Err(MakeError::Recipe(RecipeProblem::BadRule { .. }))
        )
    };
    all.retain(sound);
    all
}

fn role(id: &str, team: &str, abilities: Vec<Pattern>) -> NewRole {
    NewRole {
        id: Name::new(id).unwrap(),
        name: "The Ferryman".to_owned(),
        card: "Knows the river, and who crosses it.".to_owned(),
        team: team.to_owned(),
        always: true,
        asks: Some("Who crosses tonight?".to_owned()),
        abilities,
    }
}

fn recipe(base: &str, roles: Vec<NewRole>) -> Recipe {
    Recipe {
        id: Name::new("river-night").unwrap(),
        name: "River Night".to_owned(),
        base: base.to_owned(),
        release: 1,
        rating: Rating::Everyone,
        roles,
    }
}

fn install(recipe: &Recipe) -> Entry {
    let files = make(recipe).unwrap();
    let mut catalog = catalog::built_in().unwrap().clone();
    if let Err(error) = catalog.install(&files) {
        panic!("{recipe:#?}\n{error}");
    }
    let id = format!("{0}-{0}", recipe.id);
    catalog.find(&id).unwrap().clone()
}

#[test]
fn every_pattern_makes_a_pack_that_compiles_with_nothing_to_warn_of() {
    for base in bases() {
        for pattern in patterns(&base.teams) {
            for team in &base.teams {
                let recipe = recipe(
                    &base.game,
                    vec![role("ferryman", team, vec![pattern.clone()])],
                );
                let files = make(&recipe).unwrap();
                let output = hushfire_games::pack::compile_files(&files);
                let output = output.unwrap_or_else(|error| panic!("{recipe:#?}\n{error}"));
                // Whoever writes the card chooses its words, and is only warned about them.
                let mut warnings = output.warnings.0;
                warnings
                    .retain(|warning| !matches!(warning.problem, Problem::CardLacksNumber { .. }));
                assert!(warnings.is_empty(), "{recipe:#?}\n{warnings:#?}");
            }
        }
    }
}

#[test]
fn the_new_pack_says_what_it_was_made_from_and_keeps_only_the_game_it_is_of() {
    let ferryman = role("ferryman", "town", vec![Pattern::Kill { once: true }]);
    let recipe = recipe("mafia-small-town", vec![ferryman]);
    let files = make(&recipe).unwrap();
    let made = install(&recipe);
    let pack = made.pack();
    assert_eq!(pack.version.to_string(), "1.0.0");
    let from = serde_json::to_value(&pack.provenance).unwrap();
    let title = from["adapted"]["title"].as_str().unwrap();
    assert!(title.starts_with("Folk Mafia "), "{title}");
    assert_eq!(pack.setups.len(), 1);
    // The big city's vigilante and drifter aren't in the small town.
    let roles: Vec<_> = pack.roles.keys().map(ToString::to_string).collect();
    assert_eq!(
        roles,
        ["citizen", "detective", "doctor", "ferryman", "mobster"]
    );
    // It comes after the mafia, so whoever they kill still has their turn.
    let setup: serde_json::Value =
        serde_json::from_slice(&files["setups/river-night.json"]).unwrap();
    let steps = &setup["plan"]["settings"]["night"]["night-order"]["steps"];
    let order: Vec<_> = steps
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["role"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["doctor", "mobster", "ferryman", "detective"]);
}

#[test]
fn what_people_write_is_only_ever_text() {
    let mut ferryman = role("ferryman", "village", vec![Pattern::Judged { once: false }]);
    ferryman.name = "{ $seat }".to_owned();
    ferryman.card = "One\nrole-seer = Fooled\n    .help = { -brand } \"}\"".to_owned();
    ferryman.asks = Some("[one] *[other] .x = 1".to_owned());
    let made = install(&recipe("werewolf", vec![ferryman]));
    let english = made.pack().text.values().next().unwrap();
    assert!(english["role-seer"].starts_with("role-seer = Seer\n"));
    assert!(english["role-ferryman"].contains("$seat"));
}

#[test]
fn a_recipe_that_cant_be_made_says_which_role_and_why() {
    let good = || role("ferryman", "village", vec![]);
    let problem = |change: &dyn Fn(&mut Recipe)| {
        let mut recipe = recipe("werewolf", vec![good()]);
        change(&mut recipe);
        match make(&recipe) {
            Err(MakeError::Recipe(problem)) => problem,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        problem(&|r| r.base = "low-tide".into()),
        RecipeProblem::UnknownGame
    );
    assert_eq!(problem(&|r| r.name = " ".into()), RecipeProblem::BadName);
    assert_eq!(problem(&|r| r.roles.clear()), RecipeProblem::RoleCount);
    let same = RecipeProblem::SameRole { role: 1 };
    assert_eq!(problem(&|r| r.roles.push(good())), same);
    // One of the game's own.
    let seer = |r: &mut Recipe| r.roles[0].id = Name::new("seer").unwrap();
    assert_eq!(problem(&seer), RecipeProblem::SameRole { role: 0 });
    let long = |r: &mut Recipe| r.roles[0].name = "n".repeat(41);
    assert_eq!(problem(&long), RecipeProblem::BadRoleName { role: 0 });
    let unasked = |r: &mut Recipe| {
        r.roles[0].asks = None;
        r.roles[0].abilities = vec![Pattern::Kill { once: false }];
    };
    assert_eq!(problem(&unasked), RecipeProblem::BadWords { role: 0 });
    let team = |r: &mut Recipe| {
        let team = "mafia".into();
        r.roles[0].abilities = vec![Pattern::Seems { team }];
    };
    assert_eq!(problem(&team), RecipeProblem::UnknownTeam { role: 0 });
    let twice = |r: &mut Recipe| r.roles[0].abilities = vec![Pattern::Missed; 2];
    assert_eq!(problem(&twice), RecipeProblem::TooManyAbilities { role: 0 });
    let busy = |r: &mut Recipe| {
        r.roles[0].abilities = vec![
            Pattern::Kill { once: false },
            Pattern::Protect { once: true },
        ];
    };
    assert_eq!(problem(&busy), RecipeProblem::TwoAtNight { role: 0 });
}

/// Plays a game to its end or until the picks run out, checking every screen as it goes. Whoever's asked mostly answers.
fn play_out(mut board: Board, picks: Vec<(usize, u8)>) -> Result<(), TestCaseError> {
    for (pick, luck) in picks {
        let authority = board.authority().unwrap();
        if authority.state().phase == PhaseStatus::Ended {
            break;
        }
        prop_assert_eq!(screens::problems(&authority), Vec::<String>::new());
        let mut open = screens::open_answers(&authority);
        open.retain(|(by, _)| *by != Viewer::Truth);
        if let Some(at) = pick.checked_rem(open.len()).filter(|_| luck > 50) {
            let (by, answer) = &open[at];
            prop_assert_eq!(board.answer(*by, answer, NOON).unwrap(), Outcome::Accepted);
        } else {
            let timer = board.timers().first().map(|timer| timer.id.clone());
            let deadline = timer.ok_or_else(|| TestCaseError::fail("nothing moves it on"))?;
            let up = board.act(Action::TimeUp { deadline }, NOON).unwrap();
            prop_assert_eq!(up, Outcome::Accepted);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    /// Whatever a new role can do, a game with two of them runs by the rules without getting stuck or showing
    /// anyone what they shouldn't see.
    #[test]
    fn a_game_with_new_roles_plays_by_the_rules(
        seed in any::<u8>(),
        mafia in any::<bool>(),
        (one, two, team) in any::<(usize, usize, usize)>(),
        picks in prop::collection::vec(any::<(usize, u8)>(), 80),
    ) {
        let base = bases().into_iter().find(|b| b.game == if mafia { "mafia-small-town" } else { "werewolf" });
        let base = base.unwrap();
        let mut all = patterns(&base.teams);
        all.retain(|pattern| !matches!(pattern, Pattern::Judged { .. }));
        let team = &base.teams[team % base.teams.len()];
        let one = role("ferryman", team, vec![all[one % all.len()].clone()]);
        let two = role("eel-seller", &base.teams[0], vec![all[two % all.len()].clone()]);
        let made = install(&recipe(&base.game, vec![one, two]));
        let played = Played::from(RunBy::Rules);
        let board = Board::start_from(&made, 9, [seed; 32], NOON, played).unwrap();
        play_out(board, picks)?;
    }
}

/// A game of Folk Werewolf for seven with a ferryman in the village, run by the rules.
struct Game {
    board: Board,
    roles: Vec<String>,
}

impl Game {
    /// Dealt, and at its first night.
    fn with(ability: Pattern) -> Self {
        let ferryman = role("ferryman", "village", vec![ability]);
        let made = install(&recipe("werewolf", vec![ferryman]));
        // Not every deal has a seer and a protector, and a hunter would shoot someone.
        let changes = serde_json::json!({ "without": ["hunter", "protector"] });
        let played = Played {
            changes: serde_json::from_value(changes).unwrap(),
            ..Played::from(RunBy::Rules)
        };
        let seeds = 0..50;
        let dealt = seeds.map(|seed| {
            let mut game = Self {
                board: Board::start_from(&made, 7, [seed; 32], NOON, played.clone()).unwrap(),
                roles: Vec::new(),
            };
            game.time_up();
            let truth = |game: &Self, seat| {
                let role = game.truth(seat, name!("role"));
                role.unwrap().as_name().unwrap().to_string()
            };
            game.roles = (0..7).map(|seat| truth(&game, seat)).collect();
            game
        });
        let mut dealt = dealt;
        dealt
            .find(|game| game.roles.iter().any(|role| role == "seer"))
            .unwrap()
    }

    /// What's true of a seat, if anything has said.
    fn truth(&self, seat: u16, facet: Name) -> Option<Value> {
        let authority = self.board.authority().unwrap();
        let truth = &authority.state().truth;
        truth
            .get(Subject::Seat(SeatId(seat)), &Fact(facet))
            .cloned()
    }

    fn is_alive(&self, seat: u16) -> bool {
        // Nothing says so until someone dies.
        self.truth(seat, name!("alive")) != Some(Value::Bool(false))
    }

    /// The first seat with a role.
    fn seat(&self, role: &str) -> u16 {
        let at = self.roles.iter().position(|has| has == role).unwrap();
        u16::try_from(at).unwrap()
    }

    fn phase(&self) -> Option<String> {
        let authority = self.board.authority().unwrap();
        authority.state().phase.current().map(ToString::to_string)
    }

    fn time_up(&mut self) {
        let deadline = self.board.timers()[0].id.clone();
        self.board.act(Action::TimeUp { deadline }, NOON).unwrap();
    }

    /// Has seats choose others, and lets time run out until the phase is over.
    fn choose(&mut self, choices: &[(u16, u16)]) {
        let phase = self.phase();
        for (by, target) in choices {
            let wanted = (
                Viewer::Seat(SeatId(*by)),
                Answer::Seats(vec![SeatId(*target)]),
            );
            let open = screens::open_answers(&self.board.authority().unwrap());
            let found = open
                .into_iter()
                .find(|(by, open)| *by == wanted.0 && open.answer == wanted.1);
            let (by, answer) =
                found.unwrap_or_else(|| panic!("{by} can't choose {target} in {phase:?}"));
            assert_eq!(
                self.board.answer(by, &answer, NOON).unwrap(),
                Outcome::Accepted
            );
        }
        while self.phase() == phase {
            self.time_up();
        }
    }

    /// Everyone of a role chooses someone.
    fn all(&self, role: &str, target: u16) -> Vec<(u16, u16)> {
        let seats =
            (0..7).filter(|seat| self.roles[usize::from(*seat)] == role && self.is_alive(*seat));
        seats.map(|seat| (seat, target)).collect()
    }

    /// Lets time run out until a phase begins.
    fn wait_for(&mut self, phase: &str) {
        while self.phase().as_deref() != Some(phase) {
            self.time_up();
        }
    }

    /// Everything a seat has been shown.
    fn shown(&self, viewer: Viewer) -> String {
        format!("{:?}", self.board.authority().unwrap().project(viewer))
    }
}

#[test]
fn a_new_killer_kills_and_a_new_protector_saves() {
    let mut game = Game::with(Pattern::Kill { once: true });
    let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
    game.choose(&[(ferryman, seer)]);
    assert!(!game.is_alive(seer));

    let mut game = Game::with(Pattern::Protect { once: false });
    let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
    let mut choices = game.all("werewolf", seer);
    choices.push((ferryman, seer));
    game.choose(&choices);
    assert!(game.is_alive(seer));
}

#[test]
fn a_tough_role_survives_an_attack_or_all_of_them() {
    for once in [true, false] {
        let mut game = Game::with(Pattern::Tough { once });
        let ferryman = game.seat("ferryman");
        for night in 1..=2 {
            game.wait_for("night");
            game.choose(&game.all("werewolf", ferryman));
            assert_eq!(
                game.is_alive(ferryman),
                !once || night == 1,
                "{once} {night}"
            );
        }
    }
}

#[test]
fn a_role_that_seems_to_be_on_a_side_fools_only_whoever_looks() {
    let mut game = Game::with(Pattern::Seems {
        team: "werewolves".to_owned(),
    });
    let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
    game.choose(&[(seer, ferryman)]);
    for seat in 0..7 {
        let told = game
            .shown(Viewer::Seat(SeatId(seat)))
            .contains("werewolves");
        let knows = seat == seer || game.roles[usize::from(seat)] == "werewolf";
        assert_eq!(told, knows, "{seat} {:?}", game.roles);
    }
}

#[test]
fn a_new_vote_counts_for_what_it_says() {
    for (count, out) in [("none", 1), ("two", 0)] {
        let votes = serde_json::json!({ "is": "votes", "count": count });
        let mut game = Game::with(serde_json::from_value(votes).unwrap());
        game.wait_for("voting");
        let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
        let targets: Vec<u16> = (0..7)
            .filter(|seat| *seat != ferryman && *seat != seer)
            .collect();
        game.choose(&[(ferryman, targets[0]), (seer, targets[1])]);
        assert!(!game.is_alive(targets[out]), "{count}");
        assert!(game.is_alive(targets[1 - out]), "{count}");
    }
}

#[test]
fn voting_out_a_role_that_would_be_missed_loses_the_game() {
    let mut game = Game::with(Pattern::Missed);
    game.wait_for("voting");
    let ferryman = game.seat("ferryman");
    game.choose(&[(game.seat("seer"), ferryman)]);
    let authority = game.board.authority().unwrap();
    assert_eq!(authority.state().phase, PhaseStatus::Ended);
    let over = game.shown(Viewer::Public);
    assert!(over.contains("werewolves"), "{over}");
}

#[test]
fn only_whoever_counts_their_neighbours_is_told_the_number() {
    let mut game = Game::with(Pattern::CountNeighbours {
        team: "werewolves".to_owned(),
    });
    let ferryman = game.seat("ferryman");
    game.choose(&[]);
    for seat in 0..7 {
        let told = game.shown(Viewer::Seat(SeatId(seat)));
        assert_eq!(told.contains("near-werewolves"), seat == ferryman, "{seat}");
    }
    assert!(!game.shown(Viewer::Public).contains("near-werewolves"));
}

/// The game with a ferryman who has one rule, and no conditions but these.
fn ruled(when: &serde_json::Value, only: &[serde_json::Value], then: &serde_json::Value) -> Game {
    Game::with(Pattern::Rule(rule(when, only, then, false)))
}

fn dies(who: &str, how: &str) -> serde_json::Value {
    json!({ "is": "dies", "who": who, "how": how })
}

/// The seats next to the ferryman, clockwise first.
fn beside(game: &Game) -> [u16; 2] {
    let ferryman = game.seat("ferryman");
    [(ferryman + 1) % 7, (ferryman + 6) % 7]
}

#[test]
fn a_rule_tells_only_its_holder_what_the_dead_were() {
    let mut game = ruled(
        &dies("other", "killed"),
        &[],
        &json!({ "is": "learn-role" }),
    );
    let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
    let before = game.shown(Viewer::Seat(SeatId(ferryman)));
    game.choose(&game.all("werewolf", seer));
    assert!(!game.is_alive(seer));
    let after = game.shown(Viewer::Seat(SeatId(ferryman)));
    // Once from the game, which shows everyone, and once from the rule.
    let learned = |shown: &str| shown.matches("Name(\"seer\")), step").count();
    assert_eq!((learned(&before), learned(&after)), (0, 2));
    assert_eq!(learned(&game.shown(Viewer::Public)), 1);
    let other = (0..7)
        .find(|seat| *seat != ferryman && *seat != seer)
        .unwrap();
    assert_eq!(learned(&game.shown(Viewer::Seat(SeatId(other)))), 1);
}

#[test]
fn a_rule_takes_the_nearest_living_with_its_holder() {
    let mut game = ruled(&dies("me", "any"), &[], &json!({ "is": "kill-neighbours" }));
    let ferryman = game.seat("ferryman");
    game.choose(&game.all("werewolf", ferryman));
    let living: Vec<_> = (0..7).filter(|seat| !game.is_alive(*seat)).collect();
    let mut gone = beside(&game).to_vec();
    gone.push(ferryman);
    gone.sort_unstable();
    assert_eq!(living, gone);
}

#[test]
fn a_rule_can_end_the_game_either_way() {
    for (then, side) in [("win", "village"), ("lose", "werewolves")] {
        let mut game = ruled(&dies("me", "voted-out"), &[], &json!({ "is": then }));
        game.wait_for("voting");
        let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
        game.choose(&[(seer, ferryman)]);
        let authority = game.board.authority().unwrap();
        assert_eq!(authority.state().phase, PhaseStatus::Ended, "{then}");
        let over = game.shown(Viewer::Public);
        assert!(over.contains(side), "{then} {over}");
    }
}

#[test]
fn a_rule_only_runs_if_its_conditions_hold() {
    // Seven are living, so the ferryman isn't guarded while it takes six.
    for (living, survives) in [(7, true), (6, false)] {
        let only = json!({ "is": "at-most", "living": living });
        let mut game = ruled(
            &json!({ "is": "night" }),
            &[only],
            &json!({ "is": "guard" }),
        );
        let ferryman = game.seat("ferryman");
        game.choose(&game.all("werewolf", ferryman));
        assert_eq!(game.is_alive(ferryman), survives, "{living}");
    }
}

#[test]
fn a_rule_can_change_its_holders_side() {
    let join = json!({ "is": "join", "team": "werewolves" });
    let mut game = ruled(&dies("other", "killed"), &[], &join);
    let (ferryman, seer) = (game.seat("ferryman"), game.seat("seer"));
    game.choose(&game.all("werewolf", seer));
    let side = game.truth(ferryman, name!("team")).unwrap();
    assert_eq!(side.as_name().unwrap().as_str(), "werewolves");
    // Only they're told, and not the werewolves.
    let new = format!(
        "about: Seat(SeatId({ferryman})), fact: Fact(Name(\"team\")), value: Name(Name(\"werewolves\"))"
    );
    for seat in 0..7 {
        let shown = game.shown(Viewer::Seat(SeatId(seat)));
        assert_eq!(shown.contains(&new), seat == ferryman, "{seat}");
    }
}

#[test]
fn a_rule_counts_the_living_and_tells_nobody_else() {
    let count = json!({ "is": "count", "team": "werewolves" });
    let mut game = ruled(&json!({ "is": "left", "living": 6 }), &[], &count);
    let ferryman = game.seat("ferryman");
    let fact = "living-werewolves";
    assert!(!game.shown(Viewer::Seat(SeatId(ferryman))).contains(fact));
    game.choose(&game.all("werewolf", game.seat("seer")));
    for seat in 0..7 {
        let told = game.shown(Viewer::Seat(SeatId(seat))).contains(fact);
        assert_eq!(told, seat == ferryman, "{seat}");
    }
    assert!(!game.shown(Viewer::Public).contains(fact));
}

#[test]
fn a_vision_shows_one_living_player_to_its_holder_alone() {
    let mut game = ruled(&json!({ "is": "night" }), &[], &json!({ "is": "vision" }));
    let ferryman = game.seat("ferryman");
    let sides = |game: &Game, seat: u16| {
        let shown = game.shown(Viewer::Seat(SeatId(seat)));
        shown.matches("fact: Fact(Name(\"team\"))").count()
    };
    let before: Vec<_> = (0..7).map(|seat| sides(&game, seat)).collect();
    game.choose(&[]);
    for (seat, before) in (0..7).zip(before) {
        assert_eq!(sides(&game, seat) > before, seat == ferryman, "{seat}");
    }
}

#[test]
fn a_rule_whose_parts_dont_go_together_isnt_made() {
    let night = json!({ "is": "night" });
    let i_die = dies("me", "any");
    let village = json!({ "is": "side", "team": "village" });
    let too_many = json!({ "is": "at-most", "living": 21 });
    let win = json!({ "is": "win" });
    let wrong = [
        rule(&night, &[], &json!({ "is": "learn-role" }), false),
        rule(&night, std::slice::from_ref(&village), &win, false),
        rule(&i_die, &[], &json!({ "is": "vision" }), false),
        rule(&i_die, &[], &json!({ "is": "guard" }), false),
        rule(&night, &[too_many], &win, false),
        rule(&json!({ "is": "left", "living": 1 }), &[], &win, false),
    ];
    for wrong in wrong {
        let made = make(&recipe(
            "werewolf",
            vec![role("ferryman", "village", vec![Pattern::Rule(wrong)])],
        ));
        assert_eq!(
            made,
            Err(MakeError::Recipe(RecipeProblem::BadRule { role: 0 }))
        );
    }
    // A side the game doesn't have is found in a rule's parts too.
    let mafia = json!({ "is": "side", "team": "mafia" });
    let rule = rule(&dies("other", "any"), &[mafia], &win, false);
    let made = make(&recipe(
        "werewolf",
        vec![role(
            "ferryman",
            "village",
            vec![Pattern::Rule(rule.clone())],
        )],
    ));
    assert_eq!(
        made,
        Err(MakeError::Recipe(RecipeProblem::UnknownTeam { role: 0 }))
    );
}
