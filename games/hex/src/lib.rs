//! Hex: a game with next to no rules. Piet Hein invented it in 1942, and John Nash
//! again a few years later.
//!
//! Rules: a rhombus of 11 by 11 hexagons. Two of its edges, across from each other,
//! are Red's and the other two Blue's. Take turns putting a stone of yours on any
//! empty cell; there it stays (but for a slip, taken back before the other side
//! answers). Whoever joins their two edges with an unbroken chain of stones wins. The
//! corners belong to both edges they're on.
//!
//! There are no draws: a full board always has exactly one such chain on it. And to
//! block the other's every way across is to have joined your own edges.
//!
//! Going first is a great advantage, so there's the swap rule (which can be turned
//! off): once Red has put down the first stone, Blue may take it over instead of
//! playing. Red's stone goes back, Blue puts one on the cell that is to Blue's edges
//! what that one was to Red's, and it's Red's turn. Whoever sat down as Red is still
//! Red.
//!
//! The computer can play either side, at three levels: see `think.rs`.

mod think;

use opengamenight_sdk::{
    Action, BotCtx, ButtonIcon, ButtonOptions, Cell, Filter, Game, GameResult, HandleCtx, Intent,
    Location, Name, NoNames, ObjectId, Panel, PanelPlace, Part, Rejection, SetupCtx, SpawnOptions,
    Tone, UiNode, Value, ViewCtx, button_with, export_game, hex_neighbours, json, primary_button,
    text_in,
};
use serde::{Deserialize, Serialize};
use think::{Level, SIZE};

/// Between the centres of neighbouring cells, in cm.
const CELL: f64 = 3.0;
/// How many stones each player has: enough to fill the board between them, with a swap.
const STONES: usize = (SIZE * SIZE).div_ceil(2);
const ABOUT: &str = "Invented by Piet Hein in 1942, and again by John Nash a few years later.";

// ---------------------------------------------------------------- names

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Seat {
    Red,
    Blue,
}

impl Seat {
    fn name(self) -> &'static str {
        match self {
            Seat::Red => "Red",
            Seat::Blue => "Blue",
        }
    }

    fn color(self) -> &'static str {
        match self {
            Seat::Red => "#d23a32",
            Seat::Blue => "#2f6fd0",
        }
    }

    fn edges(self) -> &'static str {
        match self {
            Seat::Red => "the near and far edges",
            Seat::Blue => "the left and right edges",
        }
    }

    fn other(self) -> Seat {
        match self {
            Seat::Red => Seat::Blue,
            Seat::Blue => Seat::Red,
        }
    }
}

impl Part for Seat {
    fn describe(self) -> Value {
        let side = match self {
            Seat::Red => 0,
            Seat::Blue => 180,
        };
        json!({ "name": self.name(), "color": self.color(), "side": side })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Grid {
    Board,
}

impl Part for Grid {
    fn describe(self) -> Value {
        // The table's grid is a rectangle, so the cells beside the rhombus are masked out.
        let cols = SIZE + (SIZE - 1) / 2;
        let mark = |col, row| {
            let (x, _) = from_cell(Cell::new(col as i32, row as i32));
            if (0..SIZE as i32).contains(&x) {
                'x'
            } else {
                '.'
            }
        };
        let rows = (0..SIZE).map(|row| (0..cols).map(|col| mark(col, row)).collect::<String>());
        json!({
            "shape": "hex",
            // A quarter of a cell to the right, which puts the rhombus in the middle.
            "at": [CELL / 4.0, 0],
            "cols": cols,
            "rows": SIZE,
            "cell": CELL as u32,
            "mask": Value::from_iter(rows),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Area {
    /// The stones a seat has yet to put down.
    #[name("{0}-stones")]
    Stones(Seat),
}

impl Part for Area {
    fn describe(self) -> Value {
        match self {
            Area::Stones(Seat::Red) => json!({ "at": [0, 22], "size": [42, 5] }),
            Area::Stones(Seat::Blue) => json!({ "at": [0, -22], "size": [42, 5], "rotation": 180 }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Proto {
    Board,
    #[name("{0}-stone")]
    Stone(Seat),
}

/// The last stone put down has a dot, and the winning chain is lit up.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Look {
    Stone,
    Last,
    Won,
}

impl Part for Proto {
    fn describe(self) -> Value {
        match self {
            Proto::Board => json!({
                "appearance": { "shape": "board", "size": [56, 36], "thickness": 1, "image": "board" },
                "fixed": true,
            }),
            Proto::Stone(seat) => {
                // From corner to corner. It nearly fills its cell, so that a chain looks like one.
                let diameter = CELL * 0.92 * 2.0 / 3_f64.sqrt();
                let id = seat.id();
                json!({
                    "appearance": {
                        "shape": "token",
                        "diameter": (diameter * 100.0).round() / 100.0,
                        "height": 0.8,
                        "sides": 6,
                        "color": seat.color(),
                        "image": id,
                    },
                    "states": {
                        (Look::Stone.id()): {},
                        (Look::Last.id()): { "image": format!("{id}-last") },
                        (Look::Won.id()): { "image": format!("{id}-won") },
                    },
                    "ready": true,
                    "physics": false,
                })
            }
        }
    }
}

fn image(path: &str) -> Value {
    json!({ "kind": "image", "path": path })
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Swap {
    On,
    Off,
}

#[derive(Deserialize)]
struct Options {
    swap: Swap,
    level: Level,
}

#[derive(Serialize, Deserialize)]
struct State {
    turn: Seat,
    /// Turns taken so far, a swap included.
    turns: u32,
}

impl State {
    /// Whether Blue may take over Red's first stone now.
    fn may_swap(&self, options: &Options) -> bool {
        options.swap == Swap::On && self.turns == 1
    }
}

type Ctx = HandleCtx<Hex>;
type SeenTable = opengamenight_sdk::SeenTable<Hex>;

// ---------------------------------------------------------------- cells
//
// A cell has a column x, a to k from Red's left, and a line y, 1 to 11 from the far edge,
// each line half a cell further right than the one before. The table's grid counts its
// rows from the near edge.

fn to_cell(x: i32, y: i32) -> Cell {
    Cell::new(x + y.div_euclid(2), SIZE as i32 - 1 - y)
}

fn from_cell(cell: Cell) -> (i32, i32) {
    let y = SIZE as i32 - 1 - cell.row;
    (cell.col - y.div_euclid(2), y)
}

/// As players say it: "f6".
fn name_of(cell: Cell) -> String {
    let (x, y) = from_cell(cell);
    format!("{}{}", (b'a' + x as u8) as char, y + 1)
}

/// The cell that is to one player's edges what this one is to the other's.
fn mirrored(cell: Cell) -> Cell {
    let (x, y) = from_cell(cell);
    to_cell(y, x)
}

/// How many lines a cell is from the first of a seat's edges.
fn lines_across(seat: Seat, cell: Cell) -> i32 {
    let (x, y) = from_cell(cell);
    match seat {
        Seat::Red => y,
        Seat::Blue => x,
    }
}

/// The shortest chain of `seat`'s stones that joins their edges, if there is one.
fn chain(table: &SeenTable, seat: Seat) -> Option<Vec<Cell>> {
    let mut left = stones(table, Filter::new().owner(seat));
    /// A stone that's joined to the first edge, and which of those before it did that.
    struct Joined {
        cell: Cell,
        by: Option<usize>,
    }
    let first = left.extract_if(.., |cell| lines_across(seat, *cell) == 0);
    let mut joined: Vec<_> = first.map(|cell| Joined { cell, by: None }).collect();
    // `joined` grows as it's gone through, the nearest first.
    let mut next = 0;
    while next < joined.len() {
        let cell = joined[next].cell;
        if lines_across(seat, cell) == SIZE as i32 - 1 {
            let back = |at: &usize| joined[*at].by;
            let way = std::iter::successors(Some(next), back);
            return Some(way.map(|at| joined[at].cell).collect());
        }
        for neighbour in hex_neighbours(cell) {
            if let Some(at) = left.iter().position(|&c| c == neighbour) {
                let cell = left.swap_remove(at);
                joined.push(Joined {
                    cell,
                    by: Some(next),
                });
            }
        }
        next += 1;
    }
    None
}

/// Where on the board there are such stones.
fn stones(table: &SeenTable, filter: Filter<Hex>) -> Vec<Cell> {
    let board = table.grid(Grid::Board);
    let stones = table.objects(&filter.grid(Grid::Board)).into_iter();
    stones.filter_map(|o| board.cell_of(&o.location)).collect()
}

/// Marks the stone just put down, and no other.
fn mark_last(ctx: &Ctx, cell: Cell) {
    let last = Filter::new().grid(Grid::Board).state(Look::Last);
    for stone in ctx.table.objects(&last) {
        ctx.table.set_state(stone.id, Look::Stone);
    }
    set_look(ctx, cell, Look::Last);
}

/// Changes how the stone on a cell looks.
fn set_look(ctx: &Ctx, cell: Cell, look: Look) {
    let stone = ctx.table.grid(Grid::Board).top(cell);
    ctx.table.set_state(stone.expect("a stone").id, look);
}

fn pass_turn(ctx: &mut Ctx) {
    ctx.state.turns += 1;
    ctx.state.turn = ctx.state.turn.other();
    ctx.set_active(&[ctx.state.turn]);
}

/// Blue takes over Red's first stone.
fn swap(ctx: &mut Ctx) {
    let was = stones(&ctx.table, Filter::new())[0];
    let is = mirrored(was);
    set_look(ctx, was, Look::Stone);
    let reds = ctx.table.grid(Grid::Board).top(was).expect("a stone");
    ctx.table
        .move_to(reds.id, Location::area(Area::Stones(Seat::Red)));
    let blues = next_stone(&ctx.table, Seat::Blue).expect("Blue has them all");
    ctx.table.move_to(blues, Location::cell(Grid::Board, is));
    mark_last(ctx, is);
    ctx.log(format!(
        "Blue swaps: Red's {} is now Blue's {}",
        name_of(was),
        name_of(is)
    ));
    pass_turn(ctx);
}

/// One of the stones a seat has yet to put down.
fn next_stone(table: &SeenTable, seat: Seat) -> Option<ObjectId> {
    Some(table.area(Area::Stones(seat)).last()?.id)
}

fn win(seat: Seat, reason: String) -> GameResult<Hex> {
    GameResult {
        winners: vec![seat],
        reason,
        points: vec![(seat, 1.0)],
        next: None,
    }
}

// ---------------------------------------------------------------- the game

struct Hex;

export_game!(Hex);

impl Game for Hex {
    type Seat = Seat;
    type Grid = Grid;
    type Area = Area;
    type Pile = NoNames;
    type Hand = NoNames;
    type Proto = Proto;
    type Look = Look;
    type Options = Options;
    type State = State;
    const COMPUTERS: bool = true;

    fn manifest() -> Value {
        json!({
            "id": "org.tabletop.hex",
            "name": "Hex",
            "about": ABOUT,
            "version": "0.1.0",
            "sdk": 0,
            // Wider than the board, so that its corners are in sight on a phone, and beside the panels.
            "table": { "size": [66, 50] },
            "assets": {
                "cover": image("cover.webp"),
                "board": image("board.svg"),
                "red": image("red.svg"),
                "red-last": image("red-last.svg"),
                "red-won": image("red-won.svg"),
                "blue": image("blue.svg"),
                "blue-last": image("blue-last.svg"),
                "blue-won": image("blue-won.svg"),
            },
            "objects": [{ "proto": Proto::Board, "at": { "free": [0, 0, 0] } }],
            "options": {
                "swap": { "label": "Swap rule", "choices": Swap::ALL, "default": Swap::On },
                "level": {
                    "label": "Difficulty",
                    "choices": Level::ALL,
                    "default": Level::Medium,
                    "perComputer": true,
                },
            },
        })
    }

    fn setup(ctx: &SetupCtx<Self>) -> State {
        for &seat in Seat::ALL {
            let options = SpawnOptions {
                owner: Some(seat),
                state: Some(Look::Stone),
                ..Default::default()
            };
            for _ in 0..STONES {
                let at = Location::area(Area::Stones(seat));
                ctx.table.spawn(Proto::Stone(seat), at, &options);
            }
        }
        ctx.set_active(&[Seat::Red]);
        State {
            turn: Seat::Red,
            turns: 0,
        }
    }

    fn handle(intent: &Intent<Self>, ctx: &mut Ctx) -> Result<(), Rejection> {
        let (mover, object, from, to) = match intent {
            Intent::Move {
                seat,
                object,
                from,
                to,
            } => (*seat, *object, from, to),
            Intent::Button { button, .. } if button == "swap" => {
                swap(ctx);
                return Ok(());
            }
            Intent::Button { seat, .. } => {
                let reason = format!("{} resigned.", seat.name());
                ctx.end(win(seat.other(), reason));
                return Ok(());
            }
            _ => return ctx.reject("Put your stones on the board."),
        };
        let seat = ctx.state.turn;
        if mover != seat {
            return ctx.reject("It isn't your turn.");
        }
        let stone = ctx.table.object(object);
        if stone.is_none_or(|stone| stone.owner != Some(seat)) {
            return ctx.reject("That isn't one of your stones.");
        }
        let board = ctx.table.grid(Grid::Board);
        if board.cell_of(from).is_some() {
            return ctx.reject("A stone stays where it was put.");
        }
        let Some(to) = board.cell_of(to) else {
            return ctx.reject("Put it on one of the board's cells.");
        };
        if board.top(to).is_some() {
            return ctx.reject("There's a stone there already.");
        }

        ctx.perform();
        mark_last(ctx, to);
        ctx.log(format!("{} plays {}", seat.name(), name_of(to)));

        if let Some(won) = chain(&ctx.table, seat) {
            for cell in won {
                set_look(ctx, cell, Look::Won);
            }
            let reason = format!("{} joins {}.", seat.name(), seat.edges());
            ctx.end(win(seat, reason));
            return Ok(());
        }
        pass_turn(ctx);
        // In case of a slip: until the other side answers.
        ctx.provisional();
        Ok(())
    }

    fn hints(seat: Seat, object: ObjectId, ctx: &ViewCtx<Self>) -> Vec<Location<Self>> {
        if ctx.result.is_some() || seat != ctx.state.turn {
            return vec![];
        }
        let board = ctx.table.grid(Grid::Board);
        match ctx.table.object(object) {
            Some(stone)
                if stone.owner == Some(seat) && board.cell_of(&stone.location).is_none() =>
            {
                let taken = stones(&ctx.table, Filter::new());
                let empty = board.cells().into_iter().filter(|c| !taken.contains(c));
                empty.map(|c| Location::cell(Grid::Board, c)).collect()
            }
            _ => vec![],
        }
    }

    fn bot(seat: Seat, ctx: &BotCtx<Self>) -> Option<Action<Self>> {
        // It thinks of its own edges as the top and bottom ones: Blue's board is turned over.
        let turned = |cell| match seat {
            Seat::Red => cell,
            Seat::Blue => mirrored(cell),
        };
        let mut board = [0; SIZE * SIZE];
        for (owner, stone) in [(seat, 1), (seat.other(), -1)] {
            for cell in stones(&ctx.table, Filter::new().owner(owner)) {
                let (x, y) = from_cell(turned(cell));
                board[x as usize + y as usize * SIZE] = stone;
            }
        }
        if ctx.state.may_swap(&ctx.options) {
            let first = board.iter().position(|&stone| stone == -1);
            if first.is_some_and(think::swaps) {
                let button = "swap".into();
                return Some(Action::Button { button });
            }
        }
        let at = if ctx.state.turns == 0 && ctx.options.swap == Swap::On {
            think::opening(&ctx.random)
        } else {
            think::choose(&board, ctx.options.level, &ctx.random)
        };
        let cell = turned(to_cell((at % SIZE) as i32, (at / SIZE) as i32));
        Some(Action::Move {
            object: next_stone(&ctx.table, seat)?,
            to: Location::cell(Grid::Board, cell),
        })
    }

    fn status(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> String {
        if let Some(result) = &ctx.result {
            return format!("{} wins", result.winners[0].name());
        }
        let turn = ctx.state.turn;
        if seat != Some(turn) {
            return format!("{} to move", turn.name());
        }
        match ctx.state.may_swap(&ctx.options) {
            true => "Your move, or swap".into(),
            false => "Your move".into(),
        }
    }

    fn ui(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> Vec<Panel> {
        let mut rules = vec![
            text_in(
                Tone::Muted,
                "Take turns putting a stone on any empty cell. Stones never move.",
            ),
            text_in(
                Tone::Strong,
                "Join your two edges with an unbroken chain to win. They're the ones in your colour.",
            ),
            text_in(
                Tone::Muted,
                "There are no draws: the only way to stop the other chain is to finish yours.",
            ),
        ];
        if ctx.options.swap == Swap::On {
            rules.push(text_in(
                Tone::Muted,
                "Going first is a big advantage, so after Red's first stone, Blue may swap: it becomes Blue's, mirrored to suit Blue's edges, and Red plays again.",
            ));
        }
        rules.push(text_in(Tone::Muted, ABOUT));

        let mut panels = vec![Panel {
            title: Some("How to play".into()),
            ..panel("rules", PanelPlace::Right, rules)
        }];
        let Some(seat) = seat.filter(|_| ctx.result.is_none()) else {
            return panels;
        };
        let confirm = ButtonOptions {
            confirm: Some("Yes, resign".into()),
            icon: Some(ButtonIcon::Flag),
            ..Default::default()
        };
        let resign = button_with("resign", "Resign", confirm);
        panels.push(panel("resign", PanelPlace::Top, vec![resign]));
        if seat == ctx.state.turn && ctx.state.may_swap(&ctx.options) {
            let swap = primary_button("swap", "Swap: take Red's stone");
            panels.push(panel("actions", PanelPlace::Bottom, vec![swap]));
        }
        panels
    }
}

fn panel(id: &str, place: PanelPlace, body: Vec<UiNode>) -> Panel {
    Panel {
        id: id.into(),
        title: None,
        place,
        pinned: false,
        body,
    }
}
