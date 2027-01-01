//! Which dice may stay in a hand while the others are rolled again, and which ones the
//! computer keeps.
//!
//! Only numbers in and out, so it can be tried without a table.

use opengamenight_sdk::Name;

/// A hand wins with exactly this much.
pub const GOAL: u32 = 20;
/// How many dice are in a hand.
pub const DICE: usize = 4;
/// Dice that are kept add up to at least this much each.
pub const EACH: u32 = 5;

/// Whether the dice in `kept` may stay while the rest of `hand` is rolled again.
pub fn can_keep(hand: &[u32], kept: &[u32]) -> bool {
    let (sum, number) = (kept.iter().sum::<u32>(), kept.len());
    let over = hand.iter().sum::<u32>() > GOAL;
    number == 0 || number < hand.len() && sum >= EACH * number as u32 && !over
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

/// Everything that can be kept, the best first: the one that takes the fewest turns to
/// get to 20 from, on average, by someone who goes on by this list. It goes from 8 turns
/// to 10. The tests work it out again.
///
/// Any three dice have the same chance to get there at once. What makes the difference is
/// how often the fourth one goes over.
pub const BEST: [&[u32]; 14] = [
    &[3, 6, 6],
    &[4, 5, 6],
    &[5, 5, 5],
    &[4, 6, 6],
    &[5, 5, 6],
    &[6, 6],
    &[5, 6],
    &[5, 6, 6],
    &[4, 6],
    &[5, 5],
    &[6, 6, 6],
    &[6],
    &[5],
    &[],
];

/// What the computer may keep of a hand, for it to pick one at random.
pub fn choices(level: Level, hand: &[u32]) -> Vec<&'static [u32]> {
    let has = |kept: &[u32]| {
        let count = |dice: &[u32], value| dice.iter().filter(|d| **d == value).count();
        kept.iter().all(|&v| count(kept, v) <= count(hand, v))
    };
    let mut all = BEST.to_vec();
    all.retain(|kept| !kept.is_empty() && has(kept) && can_keep(hand, kept));
    match level {
        // Holds on to one die at most, which takes long.
        Level::Easy => all.retain(|kept| kept.len() == 1),
        // Holds on to something, without a thought for what's best.
        Level::Medium => {}
        Level::Hard => all.truncate(1),
    }
    if all.is_empty() {
        all.push(&[]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many turns each level still takes to get to 20 on average, by what it keeps:
    /// for everything in `BEST`, in that order.
    fn turns(level: Level) -> [f64; BEST.len()] {
        let mut turns = [0.0; BEST.len()];
        loop {
            // Each time it's a turn nearer the truth.
            let nearer = BEST.map(|kept| 1.0 + after(level, kept, &turns));
            let change = nearer[BEST.len() - 1] - turns[BEST.len() - 1];
            turns = nearer;
            if change < 1e-4 {
                return turns;
            }
        }
    }

    /// How many more turns it takes once the dice besides `kept` have landed.
    fn after(level: Level, kept: &[u32], turns: &[f64; BEST.len()]) -> f64 {
        let again = DICE - kept.len();
        let ways = 6usize.pow(again as u32);
        let after = (0..ways).map(|way| {
            let mut hand = kept.to_vec();
            hand.extend((0..again).map(|i| way as u32 / 6u32.pow(i as u32) % 6 + 1));
            if hand.iter().sum::<u32>() == GOAL {
                return 0.0;
            }
            let from = |keep| turns[BEST.iter().position(|k| *k == keep).unwrap()];
            let choices = choices(level, &hand);
            let number = choices.len() as f64;
            choices.into_iter().map(from).sum::<f64>() / number
        });
        after.sum::<f64>() / ways as f64
    }

    #[test]
    fn the_best_to_keep_come_first() {
        let turns = turns(Level::Hard);
        assert!(turns.is_sorted_by(|a, b| *a <= b + 1e-3), "{turns:?}");
    }

    #[test]
    fn each_level_gets_there_sooner() {
        let [easy, medium, hard] = [Level::Easy, Level::Medium, Level::Hard].map(|level| {
            let from_nothing = turns(level)[BEST.len() - 1];
            (from_nothing * 10.0).round() / 10.0
        });
        assert_eq!((easy, medium, hard), (18.9, 14.1, 9.9));
    }

    #[test]
    fn everything_that_can_stay_is_in_the_list() {
        for kept in 1..6usize.pow(3) {
            let all = [kept / 36, kept / 6 % 6, kept % 6].map(|v| v as u32 + 1);
            for number in 1..=3 {
                let mut kept = all[..number].to_vec();
                kept.sort();
                let hand = [&kept[..], &[1; DICE][number..]].concat();
                // With a 1 for the rest, no hand that could be kept from goes over.
                assert_eq!(
                    can_keep(&hand, &kept),
                    BEST.contains(&&kept[..]),
                    "{kept:?}"
                );
            }
        }
    }

    /// Of this many games between two, how many out of a hundred `one` wins. Each begins
    /// half of them.
    fn wins(one: Level, other: Level, games: u32) -> f64 {
        let mut random = opengamenight_testing::random(1);
        let won = (0..games).filter(|game| {
            let levels = [one, other];
            let mut hands = [vec![], vec![]];
            let mut turn = (game % 2) as usize;
            loop {
                let choices = choices(levels[turn], &hands[turn]);
                let pick = random.int(0, choices.len() as i64 - 1) as usize;
                let mut hand = choices[pick].to_vec();
                hand.resize_with(DICE, || random.int(1, 6) as u32);
                if hand.iter().sum::<u32>() == GOAL {
                    return turn == 0;
                }
                hands[turn] = hand;
                turn = 1 - turn;
            }
        });
        won.count() as f64 * 100.0 / f64::from(games)
    }

    #[test]
    fn a_better_level_wins_more_often() {
        for (one, other, least) in [
            (Level::Medium, Level::Easy, 55.0),
            (Level::Hard, Level::Medium, 55.0),
            (Level::Hard, Level::Easy, 62.0),
        ] {
            let wins = wins(one, other, 20_000);
            println!("{} against {}: {wins:.1}%", one.id(), other.id());
            assert!(wins > least);
        }
    }
}
