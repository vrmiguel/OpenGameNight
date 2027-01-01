use std::sync::LazyLock;

use opengamenight_testing::{
    Action, Filter, Harness, Location, ObjectView, Program, RoomConfig, Seed, Value, json, random,
    this_pack,
};

static PACK: LazyLock<Program> = LazyLock::new(|| this_pack!());

const SEATS: [&str; 6] = ["p1", "p2", "p3", "p4", "p5", "p6"];
const LEVELS: [&str; 3] = ["easy", "medium", "hard"];
/// Longer than any wait between two cards, and shorter than the one after a round.
const A_WHILE: u64 = 2000;

fn table_for(players: usize, seed: u32, options: Value) -> Harness {
    let config = RoomConfig {
        seats: Some(SEATS[..players].iter().map(|s| s.to_string()).collect()),
        seed: Seed::for_tests(seed),
        options: options.as_object().unwrap().clone(),
        ..RoomConfig::default()
    };
    Harness::new(&PACK, config)
}

/// A table where the last player deals, so that `p1` goes first, and these cards come next.
fn game(players: usize, next: &[&str]) -> Harness {
    let last = SEATS[players - 1];
    let mut tables = (1..).map(|seed| table_for(players, seed, json!({})));
    let mut h = tables.find(|h| h.state()["dealer"] == last).unwrap();
    stack(&mut h, next);
    h.press(last, "deal").unwrap();
    settle(&mut h);
    h
}

/// Puts these cards on top of the deck, the first one topmost.
fn stack(h: &mut Harness, next: &[&str]) {
    h.room.edit(|table, _| {
        for name in next.iter().rev() {
            let deck = table.reader().pile("deck").unwrap();
            // Not one that was put on top already, which is why it's looked for from the bottom.
            let card = deck
                .iter()
                .find(|c| c.proto.as_deref() == Some(full_name(name)));
            let id = card.unwrap_or_else(|| panic!("no {name} is left")).id;
            table.move_to(id, &Location::zone_of("deck")).unwrap();
        }
    });
}

/// "7" for a number, and "+4" and "x2" for eggs.
fn full_name(name: &str) -> &'static str {
    let id = match name {
        "x2" => "eggs-twice".into(),
        "frost" | "gust" | "spare-twig" => name.to_owned(),
        _ if name.starts_with('+') => format!("eggs-plus-{}", &name[1..]),
        _ => format!("number-{name}"),
    };
    id.leak()
}

/// Waits until somebody's asked something, or the round is over.
fn settle(h: &mut Harness) {
    while h.room.active().is_empty() && h.state()["scored"].is_null() {
        h.wait(A_WHILE);
    }
}

fn press(h: &mut Harness, seat: &str, button: &str) {
    h.press(seat, button).unwrap();
    settle(h);
}

/// What's in a seat's row, from the left.
fn row(h: &Harness, seat: &str) -> Vec<String> {
    let zone = format!("row-{seat}");
    let mut cards = h.room.table().objects(&Filter::zone(&zone));
    let col = |at: &Location| match at {
        Location::Cell { cell, .. } => cell.col,
        _ => panic!("not in a cell"),
    };
    cards.sort_by_key(|c| col(&c.location));
    let short = |name: String| name.replace("number-", "").replace("eggs-", "");
    cards.into_iter().map(|c| short(c.proto.unwrap())).collect()
}

fn total(h: &Harness, seat: &str) -> u64 {
    let players = h.state()["players"].as_array().unwrap();
    let player = players.iter().find(|p| p["seat"] == seat).unwrap();
    player["total"].as_u64().unwrap()
}

fn stick(h: &Harness, seat: &str) -> String {
    let stick = h.top(&format!("name-{seat}")).unwrap();
    stick.state.unwrap()
}

fn over(h: &Harness) -> bool {
    !h.state()["scored"].is_null()
}

// ---------------------------------------------------------------- a round

#[test]
fn the_deck_has_as_many_of_each_number_as_it_says() {
    let h = table_for(2, 1, json!({}));
    let deck = h.objects("deck");
    let count = |name: &str| {
        let of = |c: &&ObjectView| c.proto.as_deref() == Some(full_name(name));
        deck.iter().filter(of).count()
    };
    assert_eq!(deck.len(), 94);
    assert_eq!(
        (count("0"), count("1"), count("2"), count("12")),
        (1, 1, 2, 12)
    );
    assert_eq!((count("+2"), count("+10"), count("x2")), (1, 1, 1));
    assert_eq!(
        (count("frost"), count("gust"), count("spare-twig")),
        (3, 3, 3)
    );
}

#[test]
fn everyone_gets_a_card_and_then_takes_turns() {
    let mut h = game(3, &["5", "6", "+4", "8", "9"]);
    assert_eq!(
        (row(&h, "p1"), row(&h, "p3")),
        (vec!["5".into()], vec!["plus-4".into()])
    );
    assert_eq!(h.room.active(), ["p1"]);
    assert_eq!(h.status("p1"), "Take a card, or stay");
    assert_eq!(h.status("p2"), "Player 1's turn");
    assert_eq!(
        h.press("p2", "take").unwrap_err(),
        "There is no \"take\" button for you.".to_string()
    );
    press(&mut h, "p1", "take");
    assert_eq!(row(&h, "p1"), ["5", "8"]);
    assert_eq!(
        (stick(&h, "p1"), stick(&h, "p2")),
        ("in".into(), "turn".into())
    );
    press(&mut h, "p2", "stay");
    assert_eq!(stick(&h, "p2"), "stayed");
    press(&mut h, "p3", "take");
    press(&mut h, "p1", "stay");
    // Only one is left, and goes on until they stay.
    assert_eq!(h.room.active(), ["p3"]);
    press(&mut h, "p3", "stay");
    assert!(over(&h));
    assert_eq!(
        [total(&h, "p1"), total(&h, "p2"), total(&h, "p3")],
        [13, 6, 13]
    );
}

#[test]
fn the_decks_top_card_can_be_picked_up_too() {
    let mut h = game(2, &["5", "6", "x2"]);
    let top = h.top("deck").unwrap().id;
    assert_eq!(h.hints("p2", top), []);
    let to = h.hints("p1", top);
    assert_eq!(to, [Location::cell("row-p1", 1, 0)]);
    h.move_to("p1", top, to[0].clone()).unwrap();
    // It goes where such a card goes, wherever it was put.
    assert_eq!(
        h.room.table().object(top).unwrap().location,
        Location::cell("row-p1", 7, 0)
    );
    settle(&mut h);
    let mine = h.room.table().objects(&Filter::zone("row-p2"))[0].id;
    assert!(h.move_to("p2", mine, Location::zone_of("discard")).is_err());
}

#[test]
fn the_same_number_twice_is_a_bust() {
    let mut h = game(2, &["5", "6", "5"]);
    press(&mut h, "p1", "take");
    assert_eq!(stick(&h, "p1"), "bust");
    assert_eq!(h.room.active(), ["p2"]);
    press(&mut h, "p2", "stay");
    assert_eq!((total(&h, "p1"), total(&h, "p2")), (0, 6));
}

#[test]
fn eggs_count_after_doubling() {
    let mut h = game(2, &["5", "6", "+4", "x2", "12"]);
    press(&mut h, "p1", "take");
    press(&mut h, "p2", "take");
    press(&mut h, "p1", "take");
    press(&mut h, "p2", "stay");
    press(&mut h, "p1", "stay");
    assert_eq!((total(&h, "p1"), total(&h, "p2")), (17 + 4, 12));
}

#[test]
fn eggs_alone_count_but_there_is_nothing_to_double() {
    let mut h = game(2, &["+4", "x2"]);
    press(&mut h, "p1", "stay");
    press(&mut h, "p2", "stay");
    assert_eq!((total(&h, "p1"), total(&h, "p2")), (4, 0));
}

#[test]
fn seven_different_numbers_end_the_round_at_once() {
    let mut h = game(
        2,
        &[
            "0", "12", "1", "11", "2", "10", "3", "9", "4", "8", "5", "7", "6",
        ],
    );
    for _ in 0..5 {
        press(&mut h, "p1", "take");
        press(&mut h, "p2", "take");
    }
    press(&mut h, "p1", "take");
    assert!(over(&h));
    assert_eq!(total(&h, "p1"), 21 + 15);
    // The other one hadn't stayed yet, but keeps what they had.
    assert_eq!(total(&h, "p2"), 57);
}

// ---------------------------------------------------------------- what the magpies do

#[test]
fn frost_makes_someone_stay() {
    let mut h = game(3, &["5", "6", "7", "frost"]);
    press(&mut h, "p1", "take");
    assert_eq!(h.status("p1"), "Who gets the Frost?");
    assert_eq!(h.buttons("p1"), ["give-p2", "give-p3", "give-p1"]);
    press(&mut h, "p1", "give-p3");
    assert_eq!(stick(&h, "p3"), "frozen");
    press(&mut h, "p2", "stay");
    press(&mut h, "p1", "stay");
    assert_eq!(total(&h, "p3"), 7);
}

#[test]
fn whoever_is_alone_gets_it_themselves() {
    let mut h = game(2, &["5", "6", "frost"]);
    h.press("p1", "stay").unwrap();
    press(&mut h, "p2", "take");
    assert!(over(&h));
    assert_eq!(total(&h, "p2"), 6);
}

#[test]
fn frost_in_the_deal_goes_at_once_and_whoever_is_frozen_gets_no_card() {
    let mut h = game(3, &["frost", "6", "7"]);
    assert_eq!(h.status("p1"), "Who gets the Frost?");
    press(&mut h, "p1", "give-p2");
    assert_eq!(row(&h, "p2"), ["frost"]);
    assert_eq!(row(&h, "p3"), ["6"]);
    // With no cards, there's nothing to stay with.
    assert_eq!(h.room.active(), ["p1"]);
    assert_eq!(h.buttons("p1"), ["take"]);
}

#[test]
fn gust_makes_someone_take_three_cards() {
    let mut h = game(2, &["5", "6", "gust", "7", "+2", "8", "9"]);
    press(&mut h, "p1", "take");
    press(&mut h, "p1", "give-p2");
    assert_eq!(row(&h, "p2"), ["6", "7", "8", "plus-2", "gust"]);
    assert_eq!(h.room.active(), ["p2"]);
}

#[test]
fn a_gust_stops_at_a_bust_and_what_it_turned_up_goes_nowhere() {
    let mut h = game(3, &["5", "6", "7", "gust", "frost", "6", "9"]);
    press(&mut h, "p1", "take");
    h.press("p1", "give-p2").unwrap();
    assert_eq!(h.status("p1"), "Gust: 3 more cards for Player 2");
    while stick(&h, "p2") != "bust" {
        h.wait(100);
    }
    assert_eq!(h.status("p1"), "Player 2 goes bust");
    settle(&mut h);
    assert_eq!(stick(&h, "p2"), "bust");
    assert_eq!(row(&h, "p2"), ["6", "6", "gust"]);
    assert_eq!(h.objects("discard").len(), 1);
    assert_eq!(h.room.active(), ["p3"]);
}

#[test]
fn what_a_gust_turns_up_is_given_after_it_in_order() {
    let mut h = game(
        3,
        &["5", "6", "7", "gust", "frost", "gust", "9", "1", "2", "3"],
    );
    press(&mut h, "p1", "take");
    press(&mut h, "p1", "give-p2");
    assert_eq!(h.status("p2"), "Who gets the Frost?");
    press(&mut h, "p2", "give-p1");
    assert_eq!(h.status("p2"), "Who gets the Gust?");
    assert_eq!(h.buttons("p2"), ["give-p3", "give-p2"]);
    press(&mut h, "p2", "give-p3");
    assert_eq!(row(&h, "p3"), ["7", "1", "2", "3", "gust"]);
    assert_eq!(h.room.active(), ["p2"]);
}

#[test]
fn a_spare_twig_goes_instead_of_a_bust() {
    let mut h = game(2, &["5", "6", "spare-twig", "7", "5", "8", "7"]);
    press(&mut h, "p1", "take");
    press(&mut h, "p2", "take");
    h.press("p1", "take").unwrap();
    assert_eq!(h.status("p2"), "A Spare Twig saves Player 1");
    settle(&mut h);
    assert_eq!(row(&h, "p1"), ["5"]);
    assert_eq!(h.objects("discard").len(), 2);
    assert_eq!(h.room.active(), ["p2"]);
}

#[test]
fn a_second_spare_twig_goes_to_someone_without_one() {
    let mut h = game(3, &["spare-twig", "6", "spare-twig", "spare-twig"]);
    press(&mut h, "p1", "take");
    // Only the second one hasn't any.
    assert_eq!(row(&h, "p1"), ["spare-twig"]);
    assert_eq!(row(&h, "p2"), ["6", "spare-twig"]);
    let mut h = game(2, &["spare-twig", "spare-twig", "spare-twig"]);
    press(&mut h, "p1", "take");
    assert_eq!(h.objects("discard").len(), 1);
}

#[test]
fn however_many_cards_there_are_in_a_row_there_is_room() {
    let mut h = game(2, &["1", "2"]);
    press(&mut h, "p1", "stay");
    let many = ["3", "4", "5", "6", "7", "+2", "+4", "+6", "+8", "+10"];
    let gust = ["gust", "x2", "spare-twig", "frost"];
    stack(&mut h, &[&many[..], &gust[..]].concat());
    for _ in 0..=many.len() {
        press(&mut h, "p2", "take");
    }
    // The Frost at the end is theirs, too: nobody else is in.
    assert!(over(&h));
    assert_eq!(row(&h, "p2").len(), 15);
    assert_eq!(total(&h, "p2"), 27 * 2 + 30);
}

// ---------------------------------------------------------------- rounds

#[test]
fn the_next_round_starts_by_itself_with_the_next_dealer() {
    let mut h = game(3, &["5", "6", "7"]);
    for seat in ["p1", "p2", "p3"] {
        press(&mut h, seat, "stay");
    }
    assert_eq!(h.status("p1"), "Round 1 is over");
    assert_eq!(h.buttons("p2"), ["next"]);
    stack(&mut h, &["1", "2", "3"]);
    h.wait(9_000);
    settle(&mut h);
    assert_eq!(h.state()["dealer"], "p1");
    assert_eq!(h.objects("discard").len(), 3);
    assert_eq!(
        (row(&h, "p2"), row(&h, "p1")),
        (vec!["1".into()], vec!["3".into()])
    );
    assert_eq!(h.room.active(), ["p2"]);
}

#[test]
fn the_cards_that_were_put_away_are_shuffled_in_once_the_deck_runs_out() {
    let mut h = game(2, &["5", "6", "7"]);
    h.room.edit(|table, _| {
        let deck = table.reader().pile("deck").unwrap();
        for card in &deck[..deck.len() - 1] {
            table
                .move_to(card.id, &Location::zone_of("discard"))
                .unwrap();
        }
    });
    press(&mut h, "p1", "take");
    assert_eq!(h.objects("deck").len(), 0);
    press(&mut h, "p2", "take");
    assert!(h.objects("deck").len() > 80);
    assert!(h.objects("deck").iter().all(|c| !c.face_up));
}

#[test]
fn with_no_card_left_anywhere_the_round_ends() {
    let mut h = game(2, &["5", "6", "7"]);
    h.room.edit(|table, _| {
        let deck = table.reader().pile("deck").unwrap();
        for card in &deck[..deck.len() - 1] {
            table.remove(card.id).unwrap();
        }
    });
    press(&mut h, "p1", "take");
    assert!(over(&h));
    assert_eq!((total(&h, "p1"), total(&h, "p2")), (12, 6));
}

fn set_totals(h: &mut Harness, totals: &[u32]) {
    h.room.edit(|_, state| {
        for (i, total) in totals.iter().enumerate() {
            state["players"][i]["total"] = json!(total);
        }
    });
}

#[test]
fn whoever_has_most_at_the_end_of_a_round_with_someone_at_the_target_wins() {
    let mut h = game(2, &["5", "12"]);
    set_totals(&mut h, &[195, 190]);
    press(&mut h, "p1", "stay");
    assert_eq!(h.winners(), None);
    press(&mut h, "p2", "stay");
    assert_eq!(h.winners().unwrap(), ["p2"]);
    assert_eq!(h.room.result().unwrap().reason, "Player 2 has 202 points.");
    assert_eq!(h.buttons("p1"), [""; 0]);
}

#[test]
fn two_with_as_many_share_the_win() {
    let mut h = game(2, &["5", "12"]);
    set_totals(&mut h, &[199, 192]);
    press(&mut h, "p1", "stay");
    press(&mut h, "p2", "stay");
    assert_eq!(h.winners().unwrap(), ["p1", "p2"]);
    assert_eq!(h.status("p1"), "Player 1 and Player 2 share the win");
}

// ---------------------------------------------------------------- whole games

/// Whatever goes wrong in a game shows here: cards that vanish, or someone with two of a number.
fn check(h: &Harness, players: usize) {
    let table = h.room.table();
    assert_eq!(table.objects(&Filter::default()).len(), 94 + players);
    let left: u64 = h.state()["left"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .sum();
    let numbers = h
        .objects("deck")
        .into_iter()
        .filter(|c| c.proto.as_deref().unwrap().starts_with("number"))
        .count();
    assert_eq!(left, numbers as u64);
}

/// Plays a whole game: every seat is the computer at a level, or presses anything (`None`).
fn whole_game(seed: u32, players: &[Option<&str>]) -> (Harness, u32) {
    let mut dice = random(seed);
    // The level is the table's, so each has a table of their own to think at.
    let level = |l: &Option<&str>| json!({ "level": l.unwrap_or("easy") });
    let mut tables: Vec<_> = players
        .iter()
        .map(|l| table_for(players.len(), seed, level(l)))
        .collect();
    let mut steps = 0;
    while tables[0].winners().is_none() {
        steps += 1;
        assert!(steps < 20_000, "it goes on and on");
        let Some(seat) = tables[0].room.active().first().cloned() else {
            tables.iter_mut().for_each(|h| h.wait(500));
            continue;
        };
        check(&tables[0], players.len());
        let at = SEATS.iter().position(|s| *s == seat).unwrap();
        let action = match players[at] {
            Some(_) => tables[at].bot(&seat).expect("it's asked"),
            None => {
                let button = dice.pick(&tables[at].buttons(&seat)).clone();
                Action::Button { button }
            }
        };
        for h in &mut tables {
            h.act(&seat, action.clone()).unwrap();
        }
    }
    let rounds = tables[0].state()["round"].as_u64().unwrap() as u32;
    (tables.swap_remove(0), rounds)
}

#[test]
fn games_end_however_they_are_played() {
    for players in 2..=6 {
        for seed in 1..=3 {
            let (h, _) = whole_game(seed, &vec![None; players]);
            assert!(!h.winners().unwrap().is_empty());
        }
        let (_, rounds) = whole_game(7, &vec![Some("medium"); players]);
        assert!((3..60).contains(&rounds), "{rounds} rounds");
    }
}

/// How many of `games` the first of two levels wins, sitting in either seat.
fn wins(games: u32, better: Option<&str>, worse: Option<&str>) -> u32 {
    let won = |seed: u32| {
        let first = seed.is_multiple_of(2);
        let players = if first {
            [better, worse]
        } else {
            [worse, better]
        };
        let (h, _) = whole_game(seed, &players);
        h.winners().unwrap()[0] == if first { "p1" } else { "p2" }
    };
    (1..=games).filter(|&seed| won(seed)).count() as u32
}

#[test]
fn every_level_beats_someone_who_presses_anything() {
    for level in LEVELS {
        let won = wins(10, Some(level), None);
        assert!(won >= 8, "{level} won {won} of 10");
    }
}
