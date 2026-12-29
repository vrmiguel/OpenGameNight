//! Four in a Row, the same game as `../../game.ts`, which has the rules. The
//! computer's thinking is in `think.rs`.

mod think;

use opentabletop_sdk::{
    Action, BotCtx, Cell, Filter, Game, GameResult, HandleCtx, Intent, Location, ObjectId, Panel,
    PanelPlace, Rejection, SeenTable, SetupCtx, SpawnOptions, Tone, UiNode, Value, ViewCtx,
    export_game, json,
};
use serde::{Deserialize, Serialize};
use think::{COLS, Hole, Holes, ROWS};

const CELL: usize = 5;
/// Discs each player has: enough to fill half the frame.
const DISCS: usize = COLS * ROWS / 2;
const ABOUT: &str = "Plays like Connect Four, a game by Howard Wexler and Ned Strongin.";

fn disc(color: &str, image: &str, win: &str) -> Value {
    json!({
        "appearance": { "shape": "token", "diameter": 4.4, "height": 0.9, "color": color, "image": image },
        // Lit up when the disc is part of the winning line.
        "states": { "disc": {}, "won": { "image": win } },
        "physics": false,
    })
}

fn image(path: &str) -> Value {
    json!({ "kind": "image", "path": path })
}

fn manifest() -> Value {
    json!({
        "id": "org.tabletop.four-in-a-row",
        "name": "Four in a Row",
        "about": ABOUT,
        "version": "0.1.0",
        "sdk": 0,
        // Both players sit in front of the frame.
        "seats": [
            { "id": "red", "name": "Red", "color": "#d23a32", "side": 0 },
            { "id": "yellow", "name": "Yellow", "color": "#e8b923", "side": 0 },
        ],
        "assets": {
            "cover": image("cover.webp"),
            "frame": image("frame.svg"),
            "red": image("red.svg"),
            "red-won": image("red-won.svg"),
            "yellow": image("yellow.svg"),
            "yellow-won": image("yellow-won.svg"),
        },
        "prototypes": {
            "frame": {
                // Standing, with a 2 cm border round the holes; thick enough to hold a disc.
                "appearance": {
                    "shape": "board",
                    "size": [COLS * CELL + 4, ROWS * CELL + 4],
                    "thickness": 1.4,
                    "image": "frame",
                    "color": "#2456b0",
                    "upright": true,
                },
                "fixed": true,
            },
            "red-disc": disc("#d23a32", "red", "red-won"),
            "yellow-disc": disc("#f0c23a", "yellow", "yellow-won"),
        },
        "zones": {
            // The holes of the frame, row 0 at the bottom, above its 2 cm border.
            "frame": {
                "kind": "grid",
                "upright": true,
                "elevation": 2,
                "at": [0, -4],
                "cols": COLS,
                "rows": ROWS,
                "cell": CELL,
                // On your turn, point at a column and click: your next disc falls in.
                "drop": { "red": "red-discs", "yellow": "yellow-discs" },
            },
            // In front of the frame, where both players can reach them.
            "red-discs": { "kind": "area", "at": [-10.5, 12], "size": [18, 12] },
            "yellow-discs": { "kind": "area", "at": [10.5, 12], "size": [18, 12] },
        },
        "objects": [{ "proto": "frame", "at": { "free": [0, 0, -4] } }],
        "options": {
            "level": {
                "label": "How well the computer plays",
                "choices": ["easy", "medium", "hard"],
                "default": "medium",
            },
        },
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Seat {
    Red,
    Yellow,
}

impl Seat {
    /// The manifest's id for it.
    fn id(self) -> &'static str {
        match self {
            Seat::Red => "red",
            Seat::Yellow => "yellow",
        }
    }

    fn from_id(id: &str) -> Seat {
        match id {
            "red" => Seat::Red,
            "yellow" => Seat::Yellow,
            _ => panic!("there's no seat {id:?}"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Seat::Red => "Red",
            Seat::Yellow => "Yellow",
        }
    }

    fn other(self) -> Seat {
        match self {
            Seat::Red => Seat::Yellow,
            Seat::Yellow => Seat::Red,
        }
    }

    fn disc(self) -> &'static str {
        match self {
            Seat::Red => "red-disc",
            Seat::Yellow => "yellow-disc",
        }
    }

    fn supply(self) -> &'static str {
        match self {
            Seat::Red => "red-discs",
            Seat::Yellow => "yellow-discs",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct State {
    turn: Seat,
}

fn cell(col: usize, row: usize) -> Cell {
    Cell::new(col as i32, row as i32)
}

/// Who has a disc in each hole, by `[col][row]`.
type Discs = [[Option<Seat>; ROWS]; COLS];

fn discs(table: &SeenTable) -> Discs {
    let frame = table.grid("frame");
    std::array::from_fn(|col| {
        std::array::from_fn(|row| {
            let owner = frame.top(cell(col, row))?.owner?;
            Some(Seat::from_id(&owner))
        })
    })
}

/// Where a disc dropped into `col` comes to rest, or `None` if the column is full.
fn landing(table: &SeenTable, col: usize) -> Option<Cell> {
    let row = discs(table)[col].iter().position(Option::is_none)?;
    Some(cell(col, row))
}

/// Every hole a disc can land in right now: one per column with room.
fn landings(table: &SeenTable) -> Vec<Cell> {
    (0..COLS).filter_map(|col| landing(table, col)).collect()
}

const LINES: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];

/// The longest line of `seat`'s discs through `at`, if it's four or more.
fn line(discs: &Discs, at: Cell, seat: Seat) -> Option<Vec<Cell>> {
    let mine = |c: Cell| {
        let hole = |(col, row): (usize, usize)| discs.get(col)?.get(row).copied()?;
        let on = usize::try_from(c.col).ok().zip(usize::try_from(c.row).ok());
        on.and_then(hole) == Some(seat)
    };
    LINES.iter().find_map(|(dc, dr)| {
        let mut cells = vec![at];
        for sign in [1, -1] {
            let along = (1..).map(|k| Cell::new(at.col + sign * k * dc, at.row + sign * k * dr));
            cells.extend(along.take_while(|&c| mine(c)));
        }
        (cells.len() >= 4).then_some(cells)
    })
}

fn text(text: &str, tone: Tone) -> UiNode {
    UiNode::Text {
        text: text.into(),
        tone: Some(tone),
        short: None,
    }
}

// ---------------------------------------------------------------- the game

struct FourInARow;

export_game!(FourInARow);

impl Game for FourInARow {
    type State = State;
    const COMPUTERS: bool = true;

    fn manifest() -> Value {
        manifest()
    }

    fn setup(ctx: &SetupCtx) -> State {
        for seat in [Seat::Red, Seat::Yellow] {
            for _ in 0..DISCS {
                let options = SpawnOptions {
                    owner: Some(seat.id().into()),
                    state: Some("disc".into()),
                    ..Default::default()
                };
                ctx.table
                    .spawn(seat.disc(), &Location::zone_of(seat.supply()), &options);
            }
        }
        ctx.set_active(&["red"]);
        State { turn: Seat::Red }
    }

    fn handle(intent: &Intent, ctx: &mut HandleCtx<State>) -> Result<(), Rejection> {
        let Intent::Move {
            seat: mover,
            object,
            from,
            to,
        } = intent
        else {
            return ctx.reject("Drop your discs into the frame.");
        };
        let seat = ctx.state.turn;
        if mover != seat.id() {
            return ctx.reject("It isn't your turn.");
        }
        let piece = match ctx.table.object(*object) {
            Some(piece) if piece.owner.as_deref() == Some(seat.id()) => piece,
            _ => return ctx.reject("That isn't one of your discs."),
        };
        let frame = ctx.table.grid("frame");
        if frame.cell_of(from).is_some() {
            return ctx.reject("A disc stays where it fell.");
        }
        let Some(to) = frame.cell_of(to) else {
            return ctx.reject("Drop it into one of the frame's columns.");
        };
        let Some(at) = landing(&ctx.table, to.col as usize) else {
            return ctx.reject("That column is full.");
        };

        ctx.perform();
        // It falls to the bottom of the column.
        if at.row != to.row {
            ctx.table
                .move_to(piece.id, &Location::cell("frame", at.col, at.row));
        }
        ctx.log(format!(
            "{} drops a disc in column {}",
            seat.name(),
            at.col + 1
        ));

        if let Some(won) = line(&discs(&ctx.table), at, seat) {
            for disc in won.into_iter().filter_map(|cell| frame.top(cell)) {
                ctx.table.set_state(disc.id, "won");
            }
            ctx.end(&GameResult {
                winners: vec![seat.id().into()],
                reason: format!("{} connects four.", seat.name()),
                points: Some([(seat.id().into(), 1.0)].into()),
                next: None,
            });
            return Ok(());
        }
        if landings(&ctx.table).is_empty() {
            ctx.end(&GameResult {
                winners: vec![],
                reason: "The frame is full.".into(),
                points: None,
                next: None,
            });
            return Ok(());
        }
        ctx.state.turn = seat.other();
        ctx.set_active(&[ctx.state.turn.id()]);
        Ok(())
    }

    fn hints(seat: &str, object: ObjectId, ctx: &ViewCtx<State>) -> Vec<Location> {
        let table = &ctx.table;
        let playable = ctx.result.is_none()
            && seat == ctx.state.turn.id()
            && table.object(object).is_some_and(|o| {
                o.owner.as_deref() == Some(seat)
                    && table.grid("frame").cell_of(&o.location).is_none()
            });
        if !playable {
            return vec![];
        }
        landings(table)
            .into_iter()
            .map(|c| Location::cell("frame", c.col, c.row))
            .collect()
    }

    fn bot(seat: &str, ctx: &BotCtx<State>) -> Option<Action> {
        let seat = Seat::from_id(seat);
        let holes: Holes = discs(&ctx.table).map(|column| {
            column.map(|who| match who {
                None => Hole::Empty,
                Some(who) if who == seat => Hole::Mine,
                Some(_) => Hole::Theirs,
            })
        });
        let col = think::choose(&holes, ctx.option("level"), &ctx.random);
        let discs = ctx.table.objects(&Filter::zone(seat.supply()));
        let disc = ctx.random.pick(&discs);
        let at = landing(&ctx.table, col)?;
        Some(Action::Move {
            object: disc.id,
            to: Location::cell("frame", at.col, at.row),
        })
    }

    fn status(seat: Option<&str>, ctx: &ViewCtx<State>) -> String {
        if let Some(result) = &ctx.result {
            return match result.winners.first() {
                Some(winner) => format!("{} wins", Seat::from_id(winner).name()),
                None => "Draw".into(),
            };
        }
        let turn = ctx.state.turn;
        match seat == Some(turn.id()) {
            true => "Your move".into(),
            false => format!("{} to move", turn.name()),
        }
    }

    fn ui(_seat: Option<&str>, _ctx: &ViewCtx<State>) -> Vec<Panel> {
        vec![Panel {
            id: "rules".into(),
            title: Some("How to play".into()),
            place: PanelPlace::Right,
            pinned: false,
            body: vec![
                text(
                    "Take turns dropping a disc into a column. It falls to the lowest empty hole.",
                    Tone::Muted,
                ),
                text(
                    "Get four of your discs in a line, across, up or diagonally, to win.",
                    Tone::Strong,
                ),
                text("If the frame fills up first, it's a draw.", Tone::Muted),
                text(ABOUT, Tone::Muted),
            ],
        }]
    }
}
