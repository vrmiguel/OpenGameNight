//! The rules, and the computer playing by them. Its thinking alone is tested in
//! `../src/think.rs`.

use std::sync::LazyLock;

use opengamenight_testing::{
    Action, Cell, Filter, Harness, Location, ObjectId, ObjectView, Program, RoomConfig, Seed, json,
    random, this_pack,
};

static PACK: LazyLock<Program> = LazyLock::new(|| this_pack!());

const LEVELS: [&str; 3] = ["easy", "medium", "hard"];

fn game(swap: &str, level: &str, seed: u32) -> Harness {
    let options = json!({ "swap": swap, "level": level });
    let config = RoomConfig {
        seed: Seed::for_tests(seed),
        options: options.as_object().unwrap().clone(),
        ..RoomConfig::default()
    };
    Harness::new(&PACK, config)
}

fn with_swap() -> Harness {
    game("on", "medium", 1)
}

fn without_swap() -> Harness {
    game("off", "medium", 1)
}

// ---------------------------------------------------------------- the board

/// A cell by its name, as on the board: letters along, numbers from the far edge.
fn cell(name: &str) -> Cell {
    let x = i32::from(name.as_bytes()[0] - b'a');
    let y = name[1..].parse::<i32>().unwrap() - 1;
    Cell::new(x + y / 2, 10 - y)
}

fn on(name: &str) -> Location {
    let Cell { col, row } = cell(name);
    Location::cell("board", col, row)
}

fn top(h: &Harness, name: &str) -> Option<ObjectView> {
    h.room.table().grid_top("board", cell(name)).unwrap()
}

/// Whose stone is there.
fn who(h: &Harness, name: &str) -> Option<String> {
    top(h, name)?.owner
}

/// The stones that look like this: "last" or "won".
fn that_look(h: &Harness, state: &str) -> Vec<ObjectView> {
    let mut stones = h.room.table().objects(&Filter::zone("board"));
    stones.retain(|stone| stone.state.as_deref() == Some(state));
    stones
}

// ---------------------------------------------------------------- playing

fn turn(h: &Harness) -> String {
    h.state()["turn"].as_str().unwrap().into()
}

/// A stone `seat` has yet to put down.
fn spare(h: &Harness, seat: &str) -> ObjectId {
    h.top(&format!("{seat}-stones")).unwrap().id
}

fn put(h: &mut Harness, seat: &str, name: &str) -> Result<(), String> {
    h.move_to(seat, spare(h, seat), on(name))
}

/// Puts down stones on these cells, whoever's turn it is.
fn play(h: &mut Harness, names: &str) {
    for name in names.split(' ') {
        let seat = turn(h);
        assert_eq!(put(h, &seat, name), Ok(()), "{name}");
    }
}

fn reason(h: &Harness) -> &str {
    &h.room.result().expect("the game is over").reason
}

#[test]
fn the_board_is_a_rhombus_of_121_cells() {
    let h = without_swap();
    let table = h.room.table();
    let mut all = vec![];
    for row in 0..11 {
        all.extend((0..16).map(|col| Cell::new(col, row)));
    }
    all.retain(|&cell| table.usable("board", cell));
    assert_eq!(all.len(), 121);
    for corner in ["a1", "k1", "a11", "k11"] {
        assert!(all.contains(&cell(corner)), "{corner}");
    }
    assert!(!all.contains(&Cell::new(11, 10)), "right of k1");
    assert!(!all.contains(&Cell::new(4, 0)), "left of a11");
}

#[test]
fn red_goes_first_and_stones_go_on_any_empty_cell_and_stay_there() {
    let mut h = without_swap();
    assert_eq!(h.objects("red-stones").len(), 61);
    let refused = put(&mut h, "blue", "f6");
    assert_eq!(refused.unwrap_err(), "It isn't your turn.");
    assert_eq!(h.hints("red", spare(&h, "red")).len(), 121);
    assert_eq!(h.hints("blue", spare(&h, "blue")), []);
    assert_eq!(put(&mut h, "red", "f6"), Ok(()));
    assert_eq!(h.hints("blue", spare(&h, "blue")).len(), 120);
    assert!(put(&mut h, "blue", "f6").is_err());
    assert_eq!(who(&h, "f6").as_deref(), Some("red"));
    play(&mut h, "g5");

    let mine = top(&h, "f6").unwrap().id;
    let refused = h.move_to("red", mine, on("a1"));
    assert_eq!(refused.unwrap_err(), "A stone stays where it was put.");
    let theirs = top(&h, "g5").unwrap().id;
    let refused = h.move_to("red", theirs, on("a1"));
    assert_eq!(refused.unwrap_err(), "That isn't one of your stones.");
    let beside = Location::Free {
        free: [40.0, 0.0, 0.0],
        turn: None,
    };
    let refused = h.move_to("red", spare(&h, "red"), beside);
    assert_eq!(refused.unwrap_err(), "Put it on one of the board's cells.");
    assert_eq!(h.room.log_for(None), ["Red plays f6", "Blue plays g5"]);
}

#[test]
fn the_last_stone_put_down_is_marked_and_only_that_one() {
    let mut h = without_swap();
    play(&mut h, "f6 g5 c3");
    let marked = that_look(&h, "last");
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].location, on("c3"));
}

#[test]
fn red_wins_from_the_far_edge_to_the_near_one_and_only_the_chain_lights_up() {
    let mut h = without_swap();
    // Down column f, with a stone off to one side; blue is on a, b and k.
    play(
        &mut h,
        "f1 a1 f2 a2 f3 a3 f4 a4 f5 a5 h3 b1 f6 b2 f7 b3 f8 b4 f9 b5 f10 k1",
    );
    assert_eq!(h.winners(), None);
    play(&mut h, "f11");
    assert_eq!(h.winners().unwrap(), ["red"]);
    assert_eq!(reason(&h), "Red joins the near and far edges.");
    assert_eq!(h.status("blue"), "Red wins");
    assert_eq!(that_look(&h, "won").len(), 11);
    assert_eq!(top(&h, "h3").unwrap().state.as_deref(), Some("stone"));
    let after = put(&mut h, "blue", "k5");
    assert!(after.is_err(), "nothing moves after the end");
}

#[test]
fn blue_wins_from_left_to_right_round_a_bend() {
    let mut h = without_swap();
    play(
        &mut h,
        "a1 a6 b1 b6 c1 c5 d1 d5 e1 e4 f1 f4 g1 g4 h1 h3 i1 i3 j1 j2 a11",
    );
    assert_eq!(h.winners(), None, "j2 isn't on the edge yet");
    play(&mut h, "k2");
    assert_eq!(h.winners().unwrap(), ["blue"]);
    assert_eq!(reason(&h), "Blue joins the left and right edges.");
    assert_eq!(that_look(&h, "won").len(), 11);
}

#[test]
fn side_by_side_along_the_wrong_diagonal_isnt_joined() {
    let mut h = without_swap();
    // f6 and g7 are a bridge apart.
    play(
        &mut h,
        "f1 a1 f2 a2 f3 a3 f4 a4 f5 a5 f6 a6 g7 a7 g8 a8 g9 a9 g10 a10 g11",
    );
    assert_eq!(h.winners(), None);
    play(&mut h, "k1 g6");
    assert_eq!(h.winners().unwrap(), ["red"]);
}

#[test]
fn blue_may_swap_for_reds_first_stone_mirrored_and_then_its_reds_turn() {
    let mut h = with_swap();
    assert!(h.press("red", "swap").is_err(), "nothing to swap");
    play(&mut h, "c5");
    assert_eq!(h.status("blue"), "Your move, or swap");
    assert_eq!(h.buttons("blue"), ["resign", "swap"]);
    assert!(h.press("red", "swap").is_err(), "it's blue's to do");
    assert_eq!(h.press("blue", "swap"), Ok(()));
    assert_eq!(who(&h, "c5"), None);
    assert_eq!(who(&h, "e3").as_deref(), Some("blue"));
    assert_eq!(h.objects("red-stones").len(), 61);
    assert_eq!(h.objects("blue-stones").len(), 60);
    assert_eq!(turn(&h), "red");
    let log = h.room.log_for(None);
    let last = log.last().unwrap();
    assert_eq!(*last, "Blue swaps: Red's c5 is now Blue's e3");
    assert_eq!(h.status("red"), "Your move");
    play(&mut h, "f6");
    let late = h.press("blue", "swap");
    assert!(late.is_err(), "only straight after the first stone");
}

#[test]
fn blue_neednt_swap_and_cant_when_its_off() {
    let mut h = with_swap();
    play(&mut h, "f6 g5");
    assert!(h.press("blue", "swap").is_err());
    let mut off = without_swap();
    play(&mut off, "f6");
    assert_eq!(off.status("blue"), "Your move");
    assert!(off.press("blue", "swap").is_err());
}

#[test]
fn either_may_resign_in_anyones_turn_and_the_other_side_wins() {
    for (seat, winner, name) in [("red", "blue", "Red"), ("blue", "red", "Blue")] {
        let mut h = without_swap();
        play(&mut h, "f6");
        assert_eq!(h.press(seat, "resign"), Ok(()));
        assert_eq!(h.winners().unwrap(), [winner]);
        assert_eq!(reason(&h), format!("{name} resigned."));
    }
}

#[test]
fn a_stone_can_be_taken_back_until_the_other_side_answers() {
    let mut h = with_swap();
    play(&mut h, "f6");
    assert_eq!(h.undo("red"), Ok(()));
    assert_eq!(who(&h, "f6"), None);
    assert_eq!(turn(&h), "red");
    play(&mut h, "c3 g5");
    assert!(h.undo("red").is_err());
    // Nor can a swap.
    let mut h = with_swap();
    play(&mut h, "f6");
    h.press("blue", "swap").unwrap();
    assert!(h.undo("blue").is_err());
}

#[test]
fn a_full_board_always_has_one_winner_however_its_filled() {
    for seed in 1..=12 {
        let mut h = game("off", "medium", seed);
        let mut random = random(seed);
        while h.winners().is_none() {
            let seat = turn(&h);
            let stone = spare(&h, &seat);
            let to = random.pick(&h.hints(&seat, stone)).clone();
            assert_eq!(h.move_to(&seat, stone, to), Ok(()));
        }
        assert_eq!(h.winners().unwrap().len(), 1);
    }
}

// ---------------------------------------------------------------- the computer

#[test]
fn a_computer_playing_blue_swaps_for_a_stone_in_the_middle_not_for_one_at_the_edge() {
    let swaps = |h: &mut Harness| matches!(h.bot("blue"), Some(Action::Button { .. }));
    for (first, expected) in [
        ("f6", true),
        ("c3", true),
        ("b6", false),
        ("a11", false),
        ("f1", false),
    ] {
        let mut h = with_swap();
        play(&mut h, first);
        assert_eq!(swaps(&mut h), expected, "{first}");
    }
    let mut off = without_swap();
    play(&mut off, "f6");
    assert!(!swaps(&mut off));
}

/// Plays a whole game: red and blue are each the computer at a level, or put their
/// stones down anywhere (`None`). Who won.
fn whole_game(seed: u32, red: Option<&str>, blue: Option<&str>) -> String {
    let mut random = random(seed);
    // The level is the table's, so each player's computer has a table of its own to
    // think at. The same moves are made on both.
    let mut tables = [red, blue].map(|level| game("off", level.unwrap_or("easy"), seed));
    while tables[0].winners().is_none() {
        let seat = turn(&tables[0]);
        let (level, h) = match &seat[..] {
            "red" => (red, &mut tables[0]),
            _ => (blue, &mut tables[1]),
        };
        let action = match level {
            Some(_) => h.bot(&seat).unwrap(),
            None => {
                let object = spare(h, &seat);
                let to = random.pick(&h.hints(&seat, object)).clone();
                Action::Move { object, to }
            }
        };
        for h in &mut tables {
            assert_eq!(h.act(&seat, action.clone()), Ok(()));
        }
    }
    tables[0].winners().unwrap()[0].clone()
}

#[test]
fn every_level_always_beats_stones_put_down_anywhere_on_either_side() {
    for level in LEVELS {
        for seed in 1..=3 {
            assert_eq!(whole_game(seed, Some(level), None), "red", "{level}");
            assert_eq!(whole_game(seed, None, Some(level)), "blue", "{level}");
        }
    }
}

#[test]
fn each_level_mostly_beats_the_one_below_it() {
    for (better, worse) in [("medium", "easy"), ("hard", "medium")] {
        let mut won = 0;
        for seed in 1..=5 {
            if whole_game(seed, Some(better), Some(worse)) == "red" {
                won += 1;
            }
            if whole_game(seed, Some(worse), Some(better)) == "blue" {
                won += 1;
            }
        }
        assert!(won >= 7, "{better} won {won} of 10 against {worse}");
    }
}
