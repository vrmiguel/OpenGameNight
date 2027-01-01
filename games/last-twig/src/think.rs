//! What a row of cards is worth, and whether the computer takes another one.
//!
//! Only numbers in and out, so it can be tried without a table.

use opengamenight_sdk::{Name, Random};

/// The numbers go from 0 to 12.
pub const NUMBERS: usize = 13;
/// This many different numbers in a row end the round.
pub const FULL: u32 = 7;
/// What that adds to the row.
pub const FULL_BONUS: u32 = 15;

/// How many cards there are of each number: as many as it says, and one 0.
pub const COPIES: [u32; NUMBERS] = {
    let mut copies = [1; NUMBERS];
    let mut n = 1;
    while n < NUMBERS {
        copies[n] = n as u32;
        n += 1;
    }
    copies
};

#[derive(Clone, Copy, PartialEq, Eq, Name)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

/// The cards in front of a player, as far as they count.
#[derive(Clone, Copy, Default)]
pub struct Row {
    /// A bit for each number that's there.
    pub numbers: u16,
    pub plus: u32,
    pub twice: bool,
    pub spare: bool,
}

impl Row {
    pub fn has(&self, number: usize) -> bool {
        self.numbers >> number & 1 == 1
    }

    pub fn with(self, number: usize) -> Row {
        let numbers = self.numbers | 1 << number;
        Row { numbers, ..self }
    }

    pub fn is_full(&self) -> bool {
        self.numbers.count_ones() >= FULL
    }

    /// The numbers, twice if there's a card for that; then the rest.
    pub fn points(&self) -> u32 {
        let sum: usize = (0..NUMBERS).filter(|&n| self.has(n)).sum();
        let times = if self.twice { 2 } else { 1 };
        let full = if self.is_full() { FULL_BONUS } else { 0 };
        sum as u32 * times + self.plus + full
    }

    /// How likely the next number is to be one that's there already, if `left` are to come.
    pub fn risk(&self, left: &[u32; NUMBERS]) -> f64 {
        let total: u32 = left.iter().sum();
        let same: u32 = (0..NUMBERS).filter(|&n| self.has(n)).map(|n| left[n]).sum();
        f64::from(same) / f64::from(total.max(1))
    }
}

/// How the others are doing, for a player who knows it.
pub struct Race {
    pub total: u32,
    pub target: u32,
    /// The most that anyone who's done for this round will have.
    pub to_beat: u32,
}

/// Whether to take another card, given how many of each number are still to come.
pub fn takes(level: Level, row: Row, left: &[u32; NUMBERS], race: &Race, random: &Random) -> bool {
    if row.spare {
        return true;
    }
    match level {
        // Goes by a feeling for how much is enough.
        Level::Easy => i64::from(row.points()) < random.int(10, 34),
        // Weighs what the next card may bring against what it may cost, as if from a new deck.
        Level::Medium => {
            let mut left = COPIES;
            (0..NUMBERS)
                .filter(|&n| row.has(n))
                .for_each(|n| left[n] -= 1);
            let total = f64::from(left.iter().sum::<u32>());
            let next = |n: usize| match row.has(n) {
                true => 0.0,
                false => f64::from(left[n]) / total * f64::from(row.with(n).points()),
            };
            (0..NUMBERS).map(next).sum::<f64>() > f64::from(row.points())
        }
        Level::Hard => {
            let have = race.total + row.points();
            // Someone who's done wins as it stands: there's nothing to lose.
            if race.to_beat >= race.target && have <= race.to_beat {
                return true;
            }
            Ahead::new(left).best(row) > f64::from(row.points()) + 1e-9
        }
    }
}

/// Plays a round to its end in its head, taking a card as long as that's worth it.
struct Ahead {
    /// How likely the next number is to be each of them.
    chance: [f64; NUMBERS],
    /// The answers so far, by the numbers in the row.
    known: Vec<f64>,
}

impl Ahead {
    fn new(left: &[u32; NUMBERS]) -> Ahead {
        let total: u32 = left.iter().sum();
        Ahead {
            chance: left.map(|n| f64::from(n) / f64::from(total.max(1))),
            known: vec![f64::NAN; 1 << NUMBERS],
        }
    }

    /// The most a row can be expected to end up with.
    fn best(&mut self, row: Row) -> f64 {
        let known = self.known[usize::from(row.numbers)];
        if !known.is_nan() {
            return known;
        }
        let stay = f64::from(row.points());
        let mut best = stay;
        if !row.is_full() {
            let mut take = 0.0;
            for n in (0..NUMBERS).filter(|&n| !row.has(n)) {
                take += self.chance[n] * self.best(row.with(n));
            }
            best = stay.max(take);
        }
        self.known[usize::from(row.numbers)] = best;
        best
    }
}
