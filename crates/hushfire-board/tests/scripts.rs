//! A game whose rules have a script (`docs/adr/0105-scripts-calculate.md`).
#![allow(clippy::unwrap_used, reason = "tests may panic")]

use hushfire_board::catalog::{self, Catalog};
use hushfire_board::{Action, Board, Played, RunBy};
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::visibility::Viewer;
use hushfire_games::check::check;

const NOON: u32 = 43_200;

/// The guide's example, so what it shows is what works.
const GUIDE: &str = include_str!("../../../docs/pack-authors/scripts.md");

/// The guide's code for a file.
fn example(file: &str) -> String {
    let start = format!("<!-- {file} -->\n\n```");
    let (_, after) = GUIDE.split_once(&start).unwrap();
    let (_, code) = after.split_once('\n').unwrap();
    code.split_once("```").unwrap().0.to_owned()
}

/// Folk Werewolf under another name, whose seer has the guide's ability too, with this script.
fn installed(script: &str) -> (Catalog, String) {
    let files = catalog::source("werewolf").unwrap();
    let mut files: std::collections::BTreeMap<_, _> = files
        .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
        .collect();
    let ability = example("roles/reckoner.yaml");
    let ability = ability.trim_end().replace('\n', "\n  ");
    let mut change = |path: &str, change: &dyn Fn(String) -> String| {
        let text = files
            .remove(path)
            .map_or_else(String::new, |b| String::from_utf8(b).unwrap());
        files.insert(path.to_owned(), change(text).into_bytes());
    };
    change("pack.yaml", &|text| {
        text.replacen("id: werewolf", "id: row-night", 1)
    });
    change("roles/seer.yaml", &|text| format!("{text}  {ability}\n"));
    change("scripts/longest-row.rhai", &|_| script.to_owned());
    let mut catalog = catalog::built_in().unwrap().clone();
    let checked = check(
        &files,
        &catalog,
        &["CC-BY-4.0".to_owned(), "CC0-1.0".to_owned()].into(),
    );
    assert!(checked.pack.is_some(), "{:#?}", checked.problems);
    catalog.install(&files).unwrap();
    let id = checked.games[0].id().to_owned();
    (catalog, id)
}

/// The deal, then the first night, with nobody choosing.
fn after_a_night(board: &mut Board) {
    for _ in 0..2 {
        let deadline = board.timers()[0].id.clone();
        let up = board.act(Action::TimeUp { deadline }, NOON).unwrap();
        assert_eq!(up, Outcome::Accepted);
    }
}

#[test]
fn the_guides_script_tells_only_its_holder() {
    let (catalog, game) = installed(&example("scripts/longest-row.rhai"));
    let entry = catalog.find(&game).unwrap();
    let played = Played::from(RunBy::Rules);
    let mut told = 0;
    for seed in 0..20 {
        let mut board = Board::start_from(entry, 8, [seed; 32], NOON, played.clone()).unwrap();
        after_a_night(&mut board);
        let authority = board.authority().unwrap();
        let fact = |seat: u16, fact: Name| {
            let truth = &authority.state().truth;
            truth.get(Subject::Seat(SeatId(seat)), &Fact(fact)).cloned()
        };
        let teams: Vec<_> = (0..8)
            .map(|seat| fact(seat, name!("team")).unwrap())
            .collect();
        let is_village = |at: usize| teams[at % 8].as_name().unwrap().as_str() == "village";
        let longest = (0..8).map(|from| (from..from + 8).take_while(|at| is_village(*at)).count());
        let longest = longest.max().unwrap();
        for seat in 0..8 {
            let is_seer = fact(seat, name!("role"))
                .unwrap()
                .as_name()
                .unwrap()
                .as_str()
                == "seer";
            let Projection::Seat(view) = authority.project(Viewer::Seat(SeatId(seat))) else {
                panic!("a seat has its own view")
            };
            let view = format!("{view:?}");
            assert_eq!(view.contains("longest-row"), is_seer);
            if is_seer {
                let said = format!("Int({longest})");
                assert!(view.contains(&said), "{seed} {teams:?} {view}");
                told += 1;
            }
        }
    }
    assert!(told > 5, "some of the deals have a seer");
}

#[test]
fn only_the_narrators_story_says_a_script_failed() {
    let (catalog, game) = installed("teams[99]");
    let entry = catalog.find(&game).unwrap();
    let mut failed = 0;
    for seed in 0..10 {
        let played = Played::from(RunBy::Rules);
        let mut board = Board::start_from(entry, 8, [seed; 32], NOON, played).unwrap();
        after_a_night(&mut board);
        let authority = board.authority().unwrap();
        let says = |viewer| format!("{:?}", authority.story(viewer)).contains("script-failed");
        failed += usize::from(says(Viewer::Truth));
        assert!(!says(Viewer::Public));
        for seat in 0..8 {
            assert!(!says(Viewer::Seat(SeatId(seat))));
        }
    }
    assert!(failed > 2, "some of the deals have a seer");
}
