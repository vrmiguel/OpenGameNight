//! What hooks are given, on top of the one host function. The Rust side of
//! `crates/script/src/prelude.js`.

use std::collections::BTreeMap;
use std::ops::Deref;

use opentabletop_engine::{
    Cell, Filter, GameRecord, GameResult, Intent, Location, ObjectId, ObjectView, SpawnOptions,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Game, Rejection, abi};

/// One host call. The engine's objections are the pack's mistakes, so they panic,
/// where the pack made the call.
#[track_caller]
fn call<T: DeserializeOwned>(op: &str, args: impl Serialize) -> T {
    let args = serde_json::to_string(&args).expect("arguments are plain data");
    match abi::host(op, &args) {
        Ok(answer) => serde_json::from_str(&answer).expect("the host answers as agreed"),
        Err(message) => panic!("{message}"),
    }
}

/// What every hook can read; contexts deref to it.
#[derive(Clone, Debug, Deserialize)]
pub struct Info {
    /// Seats with a player in them, in manifest order.
    pub seats: Vec<String>,
    /// A stable id for the player in each seat.
    pub players: BTreeMap<String, String>,
    /// The table's options, as chosen when it was made; see [`Info::option`].
    pub options: Map<String, Value>,
    pub r#match: Match,
    /// Milliseconds since the game started.
    pub now: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Match {
    /// 1 for the first game of a match.
    pub game: u32,
    /// What the previous game passed on; null in the first.
    pub carry: Value,
    pub history: Vec<GameRecord>,
}

impl Info {
    /// One of the table's options, as a type of the pack's.
    #[track_caller]
    pub fn option<T: DeserializeOwned>(&self, name: &str) -> T {
        let Some(value) = self.options.get(name) else {
            panic!("the pack has no option {name:?}");
        };
        T::deserialize(value).unwrap_or_else(|e| panic!("option {name}: {e}"))
    }
}

/// The table, to read. In the hooks that describe the game to one seat, it's as
/// that seat sees it.
#[derive(Debug)]
pub struct SeenTable(());

impl SeenTable {
    #[track_caller]
    pub fn object(&self, id: ObjectId) -> Option<ObjectView> {
        call("object", (id,))
    }

    #[track_caller]
    pub fn objects(&self, filter: &Filter) -> Vec<ObjectView> {
        call("objects", (filter,))
    }

    #[track_caller]
    pub fn grid(&self, zone: &str) -> Grid {
        #[derive(Deserialize)]
        struct Size {
            cols: i32,
            rows: i32,
        }
        let Size { cols, rows } = call("grid", (zone,));
        Grid {
            zone: zone.to_owned(),
            cols,
            rows,
        }
    }
}

/// A grid zone. What's on it is read from the table each time.
#[derive(Clone, Debug)]
pub struct Grid {
    zone: String,
    pub cols: i32,
    pub rows: i32,
}

impl Grid {
    /// The topmost object in the cell, if any.
    #[track_caller]
    pub fn top(&self, cell: Cell) -> Option<ObjectView> {
        call("gridTop", (&self.zone, cell))
    }

    /// Inside the grid and not masked out.
    #[track_caller]
    pub fn usable(&self, cell: Cell) -> bool {
        call("usable", (&self.zone, cell))
    }

    /// If `location` is a cell of this grid, that cell.
    #[track_caller]
    pub fn cell_of(&self, location: &Location) -> Option<Cell> {
        match location {
            Location::Cell { zone, cell } if *zone == self.zone && self.usable(*cell) => {
                Some(*cell)
            }
            _ => None,
        }
    }
}

/// The whole table, to read and to change. Commands apply at once: reads after
/// one see what it did.
#[derive(Debug)]
pub struct Table(SeenTable);

impl Deref for Table {
    type Target = SeenTable;
    fn deref(&self) -> &SeenTable {
        &self.0
    }
}

impl Table {
    #[track_caller]
    pub fn spawn(&self, proto: &str, at: &Location, options: &SpawnOptions) -> ObjectView {
        call("spawn", (proto, at, options))
    }

    /// Moves without physics. (`move` is a word of Rust's.)
    #[track_caller]
    pub fn move_to(&self, id: ObjectId, to: &Location) -> ObjectView {
        call("move", (id, to))
    }

    #[track_caller]
    pub fn set_state(&self, id: ObjectId, state: &str) -> ObjectView {
        call("setState", (id, state))
    }
}

/// The room's random numbers; for [`Game::bot`], the computer players' own.
#[derive(Debug)]
pub struct Random(());

impl Random {
    /// An integer in [min, max].
    #[track_caller]
    pub fn int(&self, min: i64, max: i64) -> i64 {
        call("int", (min, max))
    }

    /// One of `items`, which must not be empty.
    #[track_caller]
    pub fn pick<'a, T>(&self, items: &'a [T]) -> &'a T {
        &items[self.int(0, items.len() as i64 - 1) as usize]
    }

    /// A shuffled copy: the same one the TypeScript SDK gives.
    #[track_caller]
    pub fn shuffle<T: Clone>(&self, items: &[T]) -> Vec<T> {
        let mut out = items.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.int(0, i as i64) as usize;
            out.swap(i, j);
        }
        out
    }
}

pub struct SetupCtx {
    info: Info,
    pub table: Table,
    pub random: Random,
}

impl SetupCtx {
    fn new(info: Info) -> Self {
        SetupCtx {
            info,
            table: Table(SeenTable(())),
            random: Random(()),
        }
    }

    /// Whose move it is.
    #[track_caller]
    pub fn set_active(&self, seats: &[&str]) {
        call("setActive", (seats,))
    }
}

impl Deref for SetupCtx {
    type Target = Info;
    fn deref(&self) -> &Info {
        &self.info
    }
}

/// [`SetupCtx`], with what only `handle` can do.
pub struct HandleCtx<S> {
    setup: SetupCtx,
    /// Change it freely: it's saved when the hook returns.
    pub state: S,
}

impl<S> Deref for HandleCtx<S> {
    type Target = SetupCtx;
    fn deref(&self) -> &SetupCtx {
        &self.setup
    }
}

impl<S> HandleCtx<S> {
    /// Carries out the player's own action. Until then the table is as they found it.
    #[track_caller]
    pub fn perform(&self) {
        call("perform", ())
    }

    /// Refuses the intent: `return ctx.reject("...")`. Everything the hook did is undone.
    pub fn reject<T>(&self, reason: impl Into<String>) -> Result<T, Rejection> {
        Err(Rejection(reason.into()))
    }

    /// A line in the game log.
    #[track_caller]
    pub fn log(&self, text: impl AsRef<str>) {
        call("log", (text.as_ref(), ()))
    }

    /// Ends the game, or with `next` this game of the match.
    #[track_caller]
    pub fn end(&self, result: &GameResult) {
        call("end", (result,))
    }
}

/// For the hooks that describe the game to one seat: only what it can see.
#[derive(Deserialize)]
pub struct ViewCtx<S> {
    info: Info,
    #[serde(skip, default = "seen")]
    pub table: SeenTable,
    pub state: S,
    pub active: Vec<String>,
    pub result: Option<GameResult>,
}

fn seen() -> SeenTable {
    SeenTable(())
}

impl<S> Deref for ViewCtx<S> {
    type Target = Info;
    fn deref(&self) -> &Info {
        &self.info
    }
}

pub struct BotCtx<S> {
    view: ViewCtx<S>,
    /// The computer players' own numbers: drawing them changes nothing in the game.
    pub random: Random,
}

impl<S> Deref for BotCtx<S> {
    type Target = ViewCtx<S>;
    fn deref(&self) -> &ViewCtx<S> {
        &self.view
    }
}

// ---- what the host calls

pub(crate) fn init<G: Game>() -> String {
    json!({
        "manifest": G::manifest(),
        "hooks": {
            "rules": true, "handle": true, "hints": true, "status": true, "ui": true,
            "bot": G::COMPUTERS,
        },
    })
    .to_string()
}

fn read<'a, T: Deserialize<'a>>(hook: &str, payload: &'a str) -> T {
    serde_json::from_str(payload).unwrap_or_else(|e| panic!("{hook} was called with {e}"))
}

fn ok(answer: impl Serialize) -> String {
    #[derive(Serialize)]
    struct Ok<T> {
        ok: T,
    }
    serde_json::to_string(&Ok { ok: answer })
        .unwrap_or_else(|e| panic!("what the hook returned can't be written as JSON: {e}"))
}

pub(crate) fn run<G: Game>(hook: &str, payload: &str) -> String {
    #[derive(Deserialize)]
    struct Setup {
        info: Info,
    }
    #[derive(Deserialize)]
    struct Handle<S> {
        info: Info,
        intent: Intent,
        state: S,
    }
    /// Beside the context's own fields.
    #[derive(Deserialize)]
    struct Asked {
        seat: Option<String>,
        object: Option<ObjectId>,
    }

    let view = || -> (Asked, ViewCtx<G::State>) { (read(hook, payload), read(hook, payload)) };
    match hook {
        "setup" => {
            let Setup { info } = read(hook, payload);
            ok(G::setup(&SetupCtx::new(info)))
        }
        "handle" => {
            let Handle {
                info,
                intent,
                state,
            } = read(hook, payload);
            let mut ctx = HandleCtx {
                setup: SetupCtx::new(info),
                state,
            };
            match G::handle(&intent, &mut ctx) {
                Ok(()) => ok(ctx.state),
                Err(Rejection(reason)) => json!({ "reject": reason }).to_string(),
            }
        }
        "hints" => {
            let (asked, ctx) = view();
            let (Some(seat), Some(object)) = (asked.seat, asked.object) else {
                panic!("hints was called without a seat and an object");
            };
            ok(G::hints(&seat, object, &ctx))
        }
        "status" => {
            let (asked, ctx) = view();
            ok(G::status(asked.seat.as_deref(), &ctx))
        }
        "ui" => {
            let (asked, ctx) = view();
            ok(G::ui(asked.seat.as_deref(), &ctx))
        }
        "bot" => {
            let (asked, view) = view();
            let Some(seat) = asked.seat else {
                panic!("bot was called without a seat");
            };
            let random = Random(());
            ok(G::bot(&seat, &BotCtx { view, random }))
        }
        _ => panic!("no such hook: {hook}"),
    }
}
