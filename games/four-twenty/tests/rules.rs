use std::sync::LazyLock;
use std::time::{Duration, Instant};

use opengamenight_testing::{
    Action, Filter, Harness, Location, ObjectId, ObjectView, Program, RoomConfig, Seed, Value,
    json, random, this_pack,
};

static PACK: LazyLock<Program> = LazyLock::new(|| this_pack!());

const SEATS: [&str; 6] = ["p1", "p2", "p3", "p4", "p5", "p6"];
const LEVELS: [&str; 3] = ["easy", "medium", "hard"];
/// Longer than thrown dice are left in the tray, and shorter than the wait for a new round.
const A_WHILE: u64 = 1000;
/// Longer than that, too.
const LONG: u64 = 5000;

fn table_for(seats: &[&str], seed: u32, options: Value) -> Harness {
    let config = RoomConfig {
        seats: Some(seats.iter().map(|s| s.to_string()).collect()),
        seed: Seed::for_tests(seed),
        options: options.as_object().unwrap().clone(),
        ..RoomConfig::default()
    };
    Harness::new(&PACK, config)
}

/// A table where `first` begins.
fn game(players: usize, first: &str) -> Harness {
    let mut tables = (1..).map(|seed| table_for(&SEATS[..players], seed, json!({})));
    tables.find(|h| h.state()["first"] == first).unwrap()
}

fn dice(h: &Harness, seat: &str) -> Vec<ObjectView> {
    let filter = Filter {
        proto: Some(format!("die-{seat}")),
        ..Filter::default()
    };
    h.room.table().objects(&filter)
}

fn hand(h: &Harness, seat: &str) -> Vec<u32> {
    dice(h, seat).iter().map(|d| d.value.unwrap()).collect()
}

/// The first die of a hand that shows this.
fn showing(h: &Harness, seat: &str, value: u32) -> ObjectId {
    let dice = dice(h, seat);
    dice.iter().find(|d| d.value == Some(value)).unwrap().id
}

fn mat(h: &Harness, seat: &str) -> String {
    let filter = Filter {
        proto: Some(format!("mat-{seat}")),
        ..Filter::default()
    };
    h.room.table().objects(&filter)[0].state.clone().unwrap()
}

/// `seat` presses Roll, and that's how the dice land. Then the next one may go.
fn roll(h: &mut Harness, seat: &str, values: &[u32]) {
    h.press(seat, "roll").unwrap();
    h.land(values);
    h.wait(A_WHILE);
}

/// Takes the first die that shows this to the tray.
fn pick(h: &mut Harness, seat: &str, value: u32) {
    let die = showing(h, seat, value);
    h.move_to(seat, die, Location::zone_of("tray")).unwrap();
}

/// Two players, `p1` with this hand and about to go on.
fn with_hand(values: [u32; 4]) -> Harness {
    let mut h = game(2, "p1");
    roll(&mut h, "p1", &values);
    roll(&mut h, "p2", &[1, 1, 1, 1]);
    h
}

/// Whether Roll can be pressed.
fn can_roll(h: &Harness, seat: &str) -> bool {
    h.buttons(seat).contains(&"roll".into())
}

// ---------------------------------------------------------------- a turn

#[test]
fn the_table_starts_empty_and_everyone_first_rolls_four_dice() {
    let mut h = game(2, "p1");
    assert!(dice(&h, "p1").is_empty() && dice(&h, "p2").is_empty());
    assert_eq!(h.status("p1"), "Your turn: roll your dice");
    assert_eq!(h.status("p2"), "Player 1's turn");
    assert_eq!(
        (mat(&h, "p1"), mat(&h, "p2")),
        ("turn".into(), "waiting".into())
    );
    assert!(h.press("p2", "roll").is_err());

    h.press("p1", "roll").unwrap();
    assert_eq!(h.status("p2"), "Rolling…");
    assert!(h.room.active().is_empty());
    h.land(&[6, 2, 3, 3]);
    // They're left in the tray for a moment, and then go to the mat.
    assert_eq!(h.objects("tray").len(), 4);
    assert_eq!(h.status("p2"), "Player 1 has 14");
    h.wait(A_WHILE);
    assert!(h.objects("tray").is_empty());
    assert_eq!(hand(&h, "p1"), [6, 2, 3, 3]);

    assert_eq!(h.room.active(), ["p2"]);
    roll(&mut h, "p2", &[1, 1, 1, 1]);
    assert_eq!(h.room.active(), ["p1"]);
    assert_eq!(h.status("p1"), "You have 14: pick the dice to roll again");
}

#[test]
fn picked_dice_are_rolled_again_and_the_others_stay() {
    let mut h = with_hand([6, 1, 3, 4]);
    pick(&mut h, "p1", 1);
    assert!(!can_roll(&h, "p1"));
    assert_eq!(
        h.status("p1"),
        "6 + 3 + 4 is 13: to stay, those have to be at least 15."
    );
    pick(&mut h, "p1", 3);
    assert_eq!(h.status("p1"), "You keep 10 and need 10");
    // One that was picked can be put back.
    pick(&mut h, "p1", 4);
    let four = showing(&h, "p1", 4);
    let back = h.hints("p1", four);
    h.move_to("p1", four, back[0].clone()).unwrap();
    roll(&mut h, "p1", &[2, 5]);
    assert_eq!(hand(&h, "p1"), [6, 2, 5, 4]);
    // Each one has a place of its own on the mat again.
    let mut at: Vec<_> = dice(&h, "p1")
        .iter()
        .map(|d| format!("{:?}", d.location))
        .collect();
    at.sort();
    at.dedup();
    assert_eq!(at.len(), 4);
}

#[test]
fn with_nothing_picked_all_four_are_rolled() {
    let mut h = with_hand([6, 6, 3, 1]);
    roll(&mut h, "p1", &[2, 2, 2, 2]);
    assert_eq!(hand(&h, "p1"), [2, 2, 2, 2]);
}

#[test]
fn one_die_stays_from_five_up_two_from_ten_and_three_from_fifteen() {
    // The hand, which dice are rolled again, and whether that's allowed.
    let cases: [([u32; 4], &[u32], bool); 14] = [
        ([1, 1, 1, 5], &[1, 1, 1], true),
        ([1, 1, 1, 6], &[1, 1, 1], true),
        ([1, 1, 5, 4], &[1, 1, 5], false),
        ([1, 1, 5, 5], &[1, 1], true),
        ([1, 1, 6, 4], &[1, 1], true),
        ([1, 1, 5, 4], &[1, 1], false),
        ([1, 1, 6, 3], &[1, 1], false),
        ([1, 5, 5, 5], &[1], true),
        ([1, 6, 6, 3], &[1], true),
        ([1, 5, 5, 4], &[1], false),
        ([1, 6, 6, 2], &[1], false),
        ([6, 6, 6, 1], &[1], true),
        ([6, 6, 6, 1], &[6, 6], false),
        ([6, 6, 6, 1], &[6, 6, 6, 1], true),
    ];
    for (values, again, allowed) in cases {
        let mut h = with_hand(values);
        for &value in again {
            let on_mat = h.room.table().objects(&Filter::zone("hand-p1"));
            let die = on_mat.iter().find(|d| d.value == Some(value)).unwrap().id;
            h.move_to("p1", die, Location::zone_of("tray")).unwrap();
        }
        assert_eq!(can_roll(&h, "p1"), allowed, "{values:?}, rolling {again:?}");
        assert_eq!(h.press("p1", "roll").is_ok(), allowed);
    }
}

#[test]
fn after_going_over_all_four_are_rolled_again() {
    let mut h = with_hand([6, 6, 6, 3]);
    assert_eq!(h.status("p1"), "21 is too much: roll all four again");
    let three = showing(&h, "p1", 3);
    assert_eq!(h.hints("p1", three), []);
    assert!(h.move_to("p1", three, Location::zone_of("tray")).is_err());
    let refused = h.act("p1", Action::Roll { dice: vec![three] });
    assert_eq!(refused.unwrap_err(), "21 is too much: roll all four again.");
    roll(&mut h, "p1", &[1, 2, 3, 4]);
    assert_eq!(hand(&h, "p1"), [1, 2, 3, 4]);
}

#[test]
fn a_hand_without_anything_that_can_stay_cant_be_picked_from() {
    let mut h = with_hand([4, 4, 4, 4]);
    assert_eq!(h.status("p1"), "You have 16, and nothing that can stay");
    let four = showing(&h, "p1", 4);
    assert!(h.hints("p1", four).is_empty());
    assert!(h.move_to("p1", four, Location::zone_of("tray")).is_err());
    assert!(can_roll(&h, "p1"));
}

#[test]
fn nobody_touches_what_isnt_theirs_or_moves_out_of_turn() {
    let mut h = with_hand([6, 6, 1, 1]);
    let (mine, theirs) = (showing(&h, "p1", 6), showing(&h, "p2", 1));
    let tray = || Location::zone_of("tray");
    assert!(h.move_to("p1", theirs, tray()).is_err());
    assert!(h.move_to("p2", theirs, tray()).is_err());
    assert!(
        h.move_to("p1", mine, Location::cell("hand-p2", 0, 0))
            .is_err()
    );
    assert!(h.act("p1", Action::Roll { dice: vec![theirs] }).is_err());
    assert!(h.act("p1", Action::Flip { object: mine }).is_err());
    assert!(h.hints("p1", theirs).is_empty());
    // Nor does anyone go on while the dice are seen.
    let back = || Location::cell("hand-p1", 0, 0);
    h.press("p1", "roll").unwrap();
    assert!(h.move_to("p1", mine, back()).is_err());
    h.land(&[1, 1, 1, 1]);
    assert!(h.move_to("p1", mine, back()).is_err());
    assert!(h.buttons("p1").is_empty() && h.buttons("p2").is_empty());
}

// ---------------------------------------------------------------- the end

#[test]
fn of_two_players_the_first_begins_and_twenty_wins_at_once() {
    for seed in 1..10 {
        let h = table_for(&["p2", "p5"], seed, json!({}));
        assert_eq!(h.room.active(), ["p2"]);
    }
    // On the first turn even. The other one doesn't get another.
    let mut h = game(2, "p1");
    roll(&mut h, "p1", &[6, 5, 5, 4]);
    assert_eq!(h.winners().unwrap(), ["p1"]);
    assert_eq!(h.room.result().unwrap().reason, "Player 2 buys the drinks.");
    assert_eq!(mat(&h, "p1"), "done");
}

#[test]
fn twenty_counts_with_dice_that_stayed() {
    let mut h = with_hand([6, 6, 3, 1]);
    pick(&mut h, "p1", 1);
    assert_eq!(h.status("p1"), "You keep 15 and need 5");
    roll(&mut h, "p1", &[5]);
    assert_eq!(h.winners().unwrap(), ["p1"]);
}

#[test]
fn of_more_players_anyone_may_begin() {
    let first = |seed| table_for(&SEATS[..3], seed, json!({})).state()["first"].clone();
    for seat in &SEATS[..3] {
        assert!((1..30).any(|seed| first(seed) == *seat), "{seat}");
    }
}

#[test]
fn round_winners_drop_out_until_one_is_left() {
    let mut h = game(4, "p2");
    roll(&mut h, "p2", &[1, 1, 1, 1]);
    roll(&mut h, "p3", &[5, 5, 5, 5]);
    assert!(h.winners().is_none());
    assert_eq!(h.status("p1"), "Player 3 has 20!");
    assert_eq!(
        (mat(&h, "p3"), mat(&h, "p2")),
        ("done".into(), "waiting".into())
    );
    h.wait(LONG);
    // The next one begins is after who began, and that would be p3, but they're done.
    assert_eq!(h.state()["round"], 2);
    assert_eq!(h.room.active(), ["p4"]);
    // The others start over, and the winner's dice stay for everyone to see.
    assert!(["p1", "p2", "p4"].iter().all(|s| dice(&h, s).is_empty()));
    assert_eq!(hand(&h, "p3"), [5, 5, 5, 5]);

    // They're left out from now on.
    roll(&mut h, "p4", &[1, 1, 1, 1]);
    roll(&mut h, "p1", &[1, 1, 1, 1]);
    roll(&mut h, "p2", &[1, 1, 1, 1]);
    assert_eq!(h.room.active(), ["p4"]);
    roll(&mut h, "p4", &[6, 6, 6, 2]);
    h.wait(LONG);
    assert_eq!(h.room.active(), ["p1"]);
    roll(&mut h, "p1", &[6, 6, 6, 2]);
    // No more rounds: there's only one left.
    assert_eq!(h.winners().unwrap(), ["p3", "p4", "p1"]);
    assert_eq!(h.room.result().unwrap().reason, "Player 2 buys the drinks.");
}

#[test]
fn the_next_to_begin_is_after_the_one_who_began_even_if_they_won() {
    let mut h = game(3, "p3");
    roll(&mut h, "p3", &[5, 5, 5, 5]);
    h.wait(LONG);
    assert_eq!(h.room.active(), ["p1"]);
}

#[test]
fn mark_steere_is_named() {
    let h = game(2, "p1");
    assert!(
        h.room
            .manifest()
            .about
            .as_deref()
            .unwrap()
            .contains("Mark Steere")
    );
    let panels = json!(h.ui("p1")).to_string();
    assert!(panels.contains("420 is a game by Mark Steere"));
}

// ---------------------------------------------------------------- the computer

/// Plays on by itself until the game is over, and says how long it thought at most.
fn play_out(h: &mut Harness, seed: u32) -> Duration {
    let mut random = random(seed);
    let mut slowest = Duration::ZERO;
    let mut throws = 0;
    while h.winners().is_none() {
        let Some(seat) = h.room.active().first().cloned() else {
            h.wait(LONG);
            continue;
        };
        let asked = Instant::now();
        let action = h.bot(&seat).expect("it's their turn");
        slowest = slowest.max(asked.elapsed());
        h.act(&seat, action).unwrap();
        let number = h.room.in_flight()[0].dice.len();
        let landed: Vec<_> = (0..number).map(|_| random.int(1, 6) as u32).collect();
        h.land(&landed);
        h.wait(A_WHILE);
        throws += 1;
        assert!(throws < 2000, "it never ends");
    }
    slowest
}

#[test]
fn the_computer_plays_whole_games_at_every_level_and_with_any_number() {
    for (seed, level) in (1..).zip(LEVELS) {
        for players in 2..=6 {
            let mut h = table_for(&SEATS[..players], seed, json!({ "level": level }));
            let slowest = play_out(&mut h, seed * 10 + players as u32);
            println!("{level}, {players} players: {slowest:?} for a move at most");
            assert_eq!(h.winners().unwrap().len(), players - 1);
        }
    }
}

#[test]
fn the_computer_goes_on_from_dice_that_someone_picked() {
    let mut h = table_for(&SEATS[..2], 1, json!({ "level": "hard" }));
    roll(&mut h, "p1", &[6, 6, 3, 1]);
    roll(&mut h, "p2", &[1, 1, 1, 1]);
    pick(&mut h, "p1", 6);
    pick(&mut h, "p1", 3);
    let action = h.bot("p1").expect("it's their turn");
    h.act("p1", action).unwrap();
    // It holds on to 6, 6 and 3, two of which were in the tray.
    assert_eq!(h.objects("tray").len(), 1);
    h.land(&[5]);
    h.wait(A_WHILE);
    assert_eq!(h.winners().unwrap(), ["p1"]);
}
