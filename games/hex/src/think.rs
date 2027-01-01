//! How the computer chooses a cell. It imagines the rest of the board filled in at
//! random, many times over. A full board always has exactly one winner, so for each
//! empty cell it can count how often a stone there would have turned a loss into a
//! win. The more often, the better the cell.
//!
//! Two stones a bridge apart, with both cells between them empty, are as good as
//! joined: if one of the two is taken, the other joins them. So whoever has the
//! bridge gets exactly one of its cells in every imagined board. In the same way a
//! stone on the third line is as good as joined to the edge, given room enough.
//!
//! Only numbers in and out, so it can be tried without a table. The computer always
//! joins the top (y = 0) to the bottom here: for the other side, swap x and y.

use std::cmp::Reverse;

use opengamenight_sdk::{Name, Random};

pub const SIZE: usize = 11;

/// Who has a stone on each cell, `x + y * SIZE`: 1 is the computer, -1 its opponent, 0 nobody.
pub type Stones = [i8; SIZE * SIZE];

#[derive(Clone, Copy, PartialEq, Eq, Name)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

/// How a level thinks.
struct Thinking {
    /// How many boards it imagines, in lots of 32.
    lots: u32,
    /// For how many of the best cells it then looks for the other side's best answer,
    /// in as many boards again for each.
    replies: usize,
    /// Whether it knows about bridges and the third line.
    joins: bool,
    /// How often, in 100 moves, it plays any of the better dozen cells.
    slips: i64,
}

impl Level {
    fn thinking(self) -> Thinking {
        let (lots, replies, joins, slips) = match self {
            Level::Easy => (1, 0, false, 25),
            Level::Medium => (2, 0, true, 0),
            Level::Hard => (4, 4, true, 0),
        };
        Thinking {
            lots,
            replies,
            joins,
            slips,
        }
    }
}

// ---------------------------------------------------------------- the board

/// The board has a border one cell wide, which belongs to whoever's edge it is: that
/// saves looking out for the edges, and makes a bridge to an edge like any other.
const WIDE: usize = SIZE + 2;
const CELLS: usize = WIDE * WIDE;

/// The stones with the border round them.
type Board = [i8; CELLS];

/// From -1 to `SIZE`, both ways: those two are the border.
const fn at(x: isize, y: isize) -> usize {
    (y + 1) as usize * WIDE + (x + 1) as usize
}

/// The cells of the board itself, by row.
const INSIDE: [usize; SIZE * SIZE] = {
    let mut cells = [0; SIZE * SIZE];
    let mut i = 0;
    while i < cells.len() {
        cells[i] = at((i % SIZE) as isize, (i / SIZE) as isize);
        i += 1;
    }
    cells
};

fn is_inside(c: usize) -> bool {
    (1..=SIZE).contains(&(c % WIDE)) && (1..=SIZE).contains(&(c / WIDE))
}

/// The step to the next cell down; one along is 1.
const DOWN: isize = WIDE as isize;

/// The steps to the six cells around one.
const AROUND: [isize; 6] = [-1, 1, -DOWN, DOWN, 1 - DOWN, DOWN - 1];

fn bordered(stones: &Stones) -> Board {
    let mut board = [0; CELLS];
    let last = SIZE as isize;
    for i in -1..=last {
        board[at(-1, i)] = -1;
        board[at(last, i)] = -1;
    }
    for i in -1..=last {
        board[at(i, -1)] = 1;
        board[at(i, last)] = 1;
    }
    for (&c, &stone) in INSIDE.iter().zip(stones) {
        board[c] = stone;
    }
    board
}

#[derive(Clone, Copy)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// The border cells that touch the board along this edge.
    fn border(self) -> [usize; SIZE + 1] {
        std::array::from_fn(|i| {
            let (i, last) = (i as isize, SIZE as isize);
            match self {
                Edge::Top => at(i, -1),
                Edge::Bottom => at(i - 1, last),
                Edge::Left => at(-1, i),
                Edge::Right => at(last, i - 1),
            }
        })
    }

    /// The board's own cells along this edge.
    fn cells(self) -> [usize; SIZE] {
        std::array::from_fn(|i| {
            let (i, last) = (i as isize, SIZE as isize - 1);
            match self {
                Edge::Top => at(i, 0),
                Edge::Bottom => at(i, last),
                Edge::Left => at(0, i),
                Edge::Right => at(last, i),
            }
        })
    }
}

// ---------------------------------------------------------------- what's as good as joined

/// From a cell to a stone a bridge away, and to the two cells between them; the other
/// three ways are the same, backwards.
const BRIDGES: [[isize; 3]; 3] = [
    [DOWN + 1, 1, DOWN],
    [2 * DOWN - 1, DOWN, DOWN - 1],
    [DOWN - 2, DOWN - 1, -1],
];

// A stone on the third line, and what it takes to be sure of getting to the edge: these
// eight cells empty, given as steps along the edge and toward it. It gets one of `NEAR`,
// and then whichever of `FAR` that needs.
const NEAR: [(isize, isize); 2] = [(0, 1), (1, 1)];
const FAR: [(isize, isize); 3] = [(1, 2), (0, 2), (2, 2)];
const ROOM: [(isize, isize); 3] = [(1, 0), (2, 1), (3, 2)];

/// The third line from an edge.
struct ThirdLine {
    /// Whose edge it is.
    side: i8,
    first: usize,
    /// The step to the line's next cell.
    step: usize,
    /// Both ways round, the steps along the edge and toward it.
    ways: [(isize, isize); 2],
}

const THIRD_LINES: [ThirdLine; 4] = {
    const fn line(side: i8, first: usize, step: usize, ways: [(isize, isize); 2]) -> ThirdLine {
        ThirdLine {
            side,
            first,
            step,
            ways,
        }
    }
    let far = SIZE as isize - 3;
    [
        line(1, at(0, 2), 1, [(1, -DOWN), (-1, 1 - DOWN)]),
        line(1, at(0, far), 1, [(-1, DOWN), (1, DOWN - 1)]),
        line(-1, at(2, 0), WIDE, [(DOWN, -1), (-DOWN, DOWN - 1)]),
        line(-1, at(far, 0), WIDE, [(-DOWN, 1), (DOWN, 1 - DOWN)]),
    ]
};

/// Pairs of cells of which one is sure to be each side's: the two between stones a bridge
/// apart, and those between the third line and the edge. A cell can only help in one place.
fn sure(board: &Board) -> Vec<(usize, usize)> {
    let mut pairs = vec![];
    let mut taken = [false; CELLS];
    let free = |c: usize, taken: &[bool; CELLS]| board.get(c) == Some(&0) && !taken[c];

    for (c, &stone) in board.iter().enumerate().filter(|(_, stone)| **stone != 0) {
        for steps in BRIDGES {
            let [to, a, b] = steps.map(|step| c.wrapping_add_signed(step));
            if board.get(to) == Some(&stone) && free(a, &taken) && free(b, &taken) {
                taken[a] = true;
                taken[b] = true;
                pairs.push((a, b));
            }
        }
    }

    for line in &THIRD_LINES {
        for c in (0..SIZE).map(|i| line.first + i * line.step) {
            if board[c] != line.side {
                continue;
            }
            for (along, toward) in line.ways {
                let cell = |(a, t): (isize, isize)| c.wrapping_add_signed(a * along + t * toward);
                let (near, far, room) = (NEAR.map(cell), FAR.map(cell), ROOM.map(cell));
                let all = [&near[..], &far, &room].concat();
                if all.iter().all(|&c| free(c, &taken)) {
                    for c in all {
                        taken[c] = true;
                    }
                    pairs.extend([(near[0], near[1]), (far[0], far[1]), (far[0], far[2])]);
                    break;
                }
            }
        }
    }
    pairs
}

// ---------------------------------------------------------------- imagined boards

/// Something about each cell in 32 boards at once: bit `i` is for board `i`.
type Lot = [u32; CELLS];

/// Every bit set: so in all 32 boards.
const ALL: u32 = u32::MAX;

/// Boards filled in: which cells are the computer's. Every other lot is the last one with
/// all that was imagined turned round, which evens luck out. The same `seed` always gives
/// the same boards.
fn filled_in(board: &Board, thinking: &Thinking, mut seed: u32) -> Vec<Lot> {
    let empty = || INSIDE.into_iter().filter(|&c| board[c] == 0);
    let pairs = if thinking.joins { sure(board) } else { vec![] };
    let mut mine = board.map(|stone| if stone == 1 { ALL } else { 0 });
    let mut lots = vec![];
    for lot in 0..thinking.lots {
        if lot % 2 == 1 {
            for c in empty() {
                mine[c] = !mine[c];
            }
        } else {
            for c in empty() {
                // Quick, and good enough to fill boards with (xorshift).
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                mine[c] = seed;
            }
            for &(a, b) in &pairs {
                mine[b] = !mine[a];
            }
        }
        lots.push(mine);
    }
    lots
}

/// In which boards a stone on this cell would be joined to what `reach` is joined to.
fn beside(reach: &Lot, c: usize) -> u32 {
    let around = AROUND.map(|step| reach[c.wrapping_add_signed(step)]);
    around.into_iter().fold(0, |all, one| all | one)
}

/// In which boards each cell is joined to an edge by the stones of whoever `has` it.
fn joined(has: &Lot, edge: Edge) -> Lot {
    let mut reach = [0; CELLS];
    for c in edge.border() {
        reach[c] = ALL;
    }
    // Back and forth over the board until nothing more is joined. Nearly all the time
    // goes here.
    let mut forward = matches!(edge, Edge::Top | Edge::Left);
    loop {
        let mut changed = false;
        for i in 0..INSIDE.len() {
            let c = INSIDE[if forward { i } else { INSIDE.len() - 1 - i }];
            let not_yet = has[c] & !reach[c];
            if not_yet == 0 {
                continue;
            }
            let more = not_yet & beside(&reach, c);
            reach[c] |= more;
            changed |= more != 0;
        }
        if !changed {
            return reach;
        }
        forward = !forward;
    }
}

/// The boards in which what's joined to one edge gets to the `far` one.
fn across(reach: &Lot, far: Edge) -> u32 {
    far.cells().iter().fold(0, |all, &c| all | reach[c])
}

/// In how many of the boards the computer wins with a stone on each cell, for the empty
/// ones, and in how many as it is.
fn wins(board: &Board, thinking: &Thinking, seed: u32) -> ([u32; CELLS], u32) {
    let mut gains = [0; CELLS];
    let mut won = 0;
    for mine in filled_in(board, thinking, seed) {
        let top = joined(&mine, Edge::Top);
        let wins = across(&top, Edge::Bottom);
        won += wins.count_ones();
        if wins == ALL {
            continue;
        }
        let bottom = joined(&mine, Edge::Bottom);
        for c in INSIDE.into_iter().filter(|&c| board[c] == 0) {
            let joins = beside(&top, c) & beside(&bottom, c);
            gains[c] += (joins & !wins).count_ones();
        }
    }
    (gains.map(|gain| won + gain), won)
}

/// In how many boards the computer still wins once the other side has put its best stone down.
fn wins_after_reply(board: &Board, thinking: &Thinking, seed: u32) -> u32 {
    let mut losses = [0; CELLS];
    let mut won = 0;
    for mine in filled_in(board, thinking, seed) {
        let theirs = mine.map(|boards| !boards);
        let left = joined(&theirs, Edge::Left);
        let wins = !across(&left, Edge::Right);
        won += wins.count_ones();
        if wins == 0 {
            continue;
        }
        let right = joined(&theirs, Edge::Right);
        for c in INSIDE.into_iter().filter(|&c| board[c] == 0) {
            let joins = beside(&left, c) & beside(&right, c);
            losses[c] += (joins & wins).count_ones();
        }
    }
    won - losses.into_iter().max().unwrap_or(0)
}

// ---------------------------------------------------------------- when it's settled

/// More stones than any way through could take: there is none.
const NEVER: u32 = 1000;

/// How many more stones `side` needs to join each cell to one of its edges, the one on
/// the cell itself counted. Bridges aren't.
fn stones_to(edge: Edge, board: &Board, side: i8) -> [u32; CELLS] {
    let mut need = [NEVER; CELLS];
    let mut now = edge.border().to_vec();
    for &c in &now {
        need[c] = 0;
    }
    for n in 0.. {
        if now.is_empty() {
            break;
        }
        let mut next = vec![];
        while let Some(c) = now.pop() {
            if need[c] != n {
                continue;
            }
            for to in AROUND.map(|step| c.wrapping_add_signed(step)) {
                if !is_inside(to) || board[to] == -side {
                    continue;
                }
                // A stone that's already there costs nothing.
                let there = board[to] == side;
                let cost = if there { n } else { n + 1 };
                if cost < need[to] {
                    need[to] = cost;
                    if there { &mut now } else { &mut next }.push(to);
                }
            }
        }
        now = next;
    }
    need
}

/// How long `side`'s shortest way from edge to edge through each empty cell is. That
/// cell counts twice, which makes no difference between them.
fn way_through(board: &Board, side: i8) -> [u32; CELLS] {
    let edges = match side {
        1 => [Edge::Top, Edge::Bottom],
        _ => [Edge::Left, Edge::Right],
    };
    let [near, far] = edges.map(|edge| stones_to(edge, board, side));
    std::array::from_fn(|c| (near[c] + far[c]).min(NEVER))
}

// ---------------------------------------------------------------- choosing

/// The empty cells, the best first; those that are as good stay in the order they came in.
fn ranked(board: &Board, mut empty: Vec<usize>, thinking: &Thinking, seed: u32) -> Vec<usize> {
    let (with, won) = wins(board, thinking, seed);
    // Won or lost for certain, as far as it can see: what's left is to get there in as
    // few stones as it takes, or to make that as hard as it can.
    if won == thinking.lots * 32 {
        let way = way_through(board, 1);
        empty.sort_by_key(|&c| way[c]);
    } else if empty.iter().all(|&c| with[c] == 0) {
        let way = way_through(board, -1);
        empty.sort_by_key(|&c| way[c]);
    } else {
        empty.sort_by_key(|&c| Reverse(with[c]));
    }
    empty
}

/// Which of the best cells leaves the most once the other side has answered it.
fn best_of(board: &Board, ranked: &[usize], thinking: &Thinking, seed: u32) -> usize {
    let mut best = ranked[0];
    let mut most = None;
    for &c in ranked.iter().take(thinking.replies) {
        let mut after = *board;
        after[c] = 1;
        let left = Some(wins_after_reply(&after, thinking, seed));
        if left > most {
            (best, most) = (c, left);
        }
    }
    best
}

fn empty_cells(board: &Board) -> Vec<usize> {
    INSIDE.into_iter().filter(|&c| board[c] == 0).collect()
}

/// A cell of the bordered board as `x + y * SIZE`.
fn place(c: usize) -> usize {
    (c % WIDE - 1) + (c / WIDE - 1) * SIZE
}

/// The cell the computer puts its stone on, `x + y * SIZE`; there must be an empty one.
pub fn choose(stones: &Stones, level: Level, random: &Random) -> usize {
    let thinking = level.thinking();
    let board = bordered(stones);
    let seed = random.int(1, 0x7fff_ffff) as u32;
    let empty = random.shuffle(&empty_cells(&board));
    let ranked = ranked(&board, empty, &thinking, seed);
    let slips = random.int(1, 100) <= thinking.slips;
    place(if slips {
        *random.pick(&ranked[..ranked.len().min(12)])
    } else {
        best_of(&board, &ranked, &thinking, seed)
    })
}

/// Whether the computer takes the other side's first stone for its own: one well inside
/// the board is worth more than a turn.
pub fn swaps(first: usize) -> bool {
    let inside = 2..SIZE - 2;
    inside.contains(&(first % SIZE)) && inside.contains(&(first / SIZE))
}

/// Its own first stone, when that might be taken: on the second line, not worth having or
/// giving away.
pub fn opening(random: &Random) -> usize {
    let (x, y) = *random.pick(&[(2, 1), (1, 3), (8, 9), (9, 7)]);
    x + y * SIZE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A position by the names of its cells, "f6 g5": the computer's and the other side's.
    fn position(mine: &str, theirs: &str) -> Board {
        let mut stones = [0; SIZE * SIZE];
        for (names, stone) in [(mine, 1), (theirs, -1)] {
            for name in names.split_whitespace() {
                let x = (name.as_bytes()[0] - b'a') as usize;
                let y = name[1..].parse::<usize>().unwrap() - 1;
                stones[x + y * SIZE] = stone;
            }
        }
        bordered(&stones)
    }

    /// The one cell a level chooses, whatever luck it has.
    fn answer(board: &Board, level: Level) -> String {
        let thinking = level.thinking();
        let mut answers: Vec<_> = (1..=8)
            .map(|seed| {
                let mut empty = empty_cells(board);
                let by = seed as usize * 7 % empty.len();
                empty.rotate_left(by);
                let ranked = ranked(board, empty, &thinking, seed * 0x1234_567);
                place(best_of(board, &ranked, &thinking, seed * 0x1234_567))
            })
            .map(|i| format!("{}{}", (b'a' + (i % SIZE) as u8) as char, i / SIZE + 1))
            .collect();
        answers.sort();
        answers.dedup();
        answers.join(" ")
    }

    #[test]
    fn the_computer_finishes_a_chain_and_otherwise_breaks_one() {
        // One stone short on f6, with both sides of the gap blocked.
        let finish = position(
            "f1 f2 f3 f4 f5 f7 f8 f9 f10 f11",
            "e6 g5 e7 a1 a2 a3 a4 a5 a6",
        );
        // The other side is a stone short of a4 to k4.
        let stop = position(
            "f3 g3 e5 f5 a1 b1 c1 d1 e1",
            "a4 b4 c4 d4 e4 g4 h4 i4 j4 k4",
        );
        for &level in Level::ALL {
            assert_eq!(answer(&finish, level), "f6", "{}", level.id());
            assert_eq!(answer(&stop, level), "f4", "{}", level.id());
        }
    }

    #[test]
    fn when_one_cell_of_a_bridge_is_taken_the_computer_plays_the_other() {
        // f4 to e6 is a bridge, over e5 and f5: the chain is safe unless this is missed.
        let board = position("f1 f2 f3 f4 e6 e7 e8 e9 e10 e11", "f5 a5 b5 c5 d5 g5 h5 g3");
        for level in [Level::Medium, Level::Hard] {
            assert_eq!(answer(&board, level), "e5", "{}", level.id());
        }
    }

    #[test]
    fn a_full_board_has_exactly_one_winner() {
        let thinking = Level::Hard.thinking();
        for seed in 1..=50 {
            for mine in filled_in(&position("", ""), &thinking, seed) {
                let theirs = mine.map(|boards| !boards);
                let won = across(&joined(&mine, Edge::Top), Edge::Bottom);
                let lost = across(&joined(&theirs, Edge::Left), Edge::Right);
                assert_eq!(won, !lost);
            }
        }
    }

    #[test]
    fn one_cell_of_a_bridge_is_the_computers_and_the_other_isnt() {
        // f5 and e7 are a bridge apart, over e6 and f6; the other side's c3 is on its
        // third line.
        let board = position("f5 e7", "c3");
        let pairs = sure(&board);
        assert_eq!(pairs[0], (at(5, 5), at(4, 5)));
        assert_eq!(pairs.len(), 4);
        for mine in filled_in(&board, &Level::Hard.thinking(), 7) {
            for &(a, b) in &pairs[..2] {
                assert_eq!(mine[a], !mine[b]);
            }
        }
    }
}
