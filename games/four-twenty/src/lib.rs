//! 420, a dice game by Mark Steere (2025).
//!
//! Rules: everyone has four dice, and wins with a hand of exactly 20. On your first turn
//! you roll all four; on every other, you roll one to four of them again, once. Dice that
//! stay must be worth it: one is a 5 at least, two are 10 together and three are 15. A hand
//! of 21 or more has gone over, and all of it is rolled again.
//!
//! With more than two players, whoever gets to 20 is out of it, and the others start a new
//! round with no dice on the table. The player after the one who began the last round
//! begins it. The last one left buys the drinks. Of two players the first one begins, and
//! otherwise it's drawn.
//!
//! Everyone sits round a tray, with a mat of their own for their hand. A click takes a die
//! from there to the tray, to be rolled again, and another puts it back. Thrown dice go
//! back to the mat once everyone has seen them.
//!
//! The computer can play any seat, at three levels: see `think.rs`.

mod think;

use opengamenight_sdk::{
    Action, BotCtx, ButtonOptions, Cell, Filter, Game, GameResult, HandleCtx, Intent, Location,
    Name, NoNames, Object, ObjectId, Panel, PanelPlace, Part, Rejection, SetupCtx, SpawnOptions,
    TableCell, Tone, UiNode, Value, ViewCtx, button_with, export_game, json, row, text_in,
};
use serde::{Deserialize, Serialize};
use think::{DICE, EACH, GOAL, Level, can_keep, choices};

const ABOUT: &str = "A dice game by Mark Steere.";

// Sizes in cm.
const DIE: f64 = 2.4;
/// A die's place on a mat.
const CELL: f64 = 2.75;
/// Where dice are thrown: a square that just fits in the round tray.
const TRAY: f64 = 12.8;
const MAT: [f64; 2] = [11.8, 5.4];
const LABEL: [f64; 2] = [5.6, 1.2];
/// A label's place. It's as wide as the tray, for a small table's camera to show all of that.
const NAME: [f64; 2] = [18.0, 1.2];
// How far from the middle of the table they are. Six mats only just fit round the tray.
const MAT_OUT: f64 = 13.05;
const HAND_OUT: f64 = 12.2;
const LABEL_OUT: f64 = 14.8;

/// How long thrown dice are left to be seen, in ms.
const SEEN: u64 = 900;
/// And how long a hand of 20 is, before the next round.
const ADMIRED: u64 = 2600;

// ---------------------------------------------------------------- names

/// Round the table, clockwise. With fewer players, they spread out evenly.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Seat {
    P1,
    P2,
    P3,
    P4,
    P5,
    P6,
}

impl Seat {
    fn name(self) -> String {
        format!("Player {}", self as usize + 1)
    }

    fn color(self) -> &'static str {
        [
            "#c5302b", "#2760c4", "#e5a91c", "#23814a", "#7a45b5", "#3a404c",
        ][self as usize]
    }

    /// Which way it's turned, in degrees clockwise.
    fn side(self) -> u32 {
        self as u32 * 60
    }

    /// The point this far from the middle of the table, toward the seat.
    fn out(self, far: f64) -> [f64; 2] {
        let (sin, cos) = f64::from(self.side()).to_radians().sin_cos();
        // To a tenth of a millimetre, for the manifest to read well.
        [-sin, cos].map(|along| (along * far * 100.0).round() / 100.0)
    }
}

impl Part for Seat {
    fn describe(self) -> Value {
        json!({ "name": self.name(), "color": self.color(), "side": self.side() })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Grid {
    #[name("hand-{0}")]
    Hand(Seat),
}

impl Part for Grid {
    fn describe(self) -> Value {
        let Grid::Hand(seat) = self;
        json!({
            "at": seat.out(HAND_OUT),
            "rotation": seat.side(),
            "cols": DICE,
            "rows": 1,
            "cell": CELL,
            "unmarked": true,
            "seat": seat,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Area {
    Tray,
    #[name("name-{0}")]
    Name(Seat),
}

impl Part for Area {
    fn describe(self) -> Value {
        match self {
            Area::Tray => json!({ "at": [0, 0], "size": [TRAY, TRAY], "unmarked": true }),
            Area::Name(seat) => json!({
                "at": seat.out(LABEL_OUT),
                "rotation": seat.side(),
                "size": NAME,
                "unmarked": true,
                "seat": seat,
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Proto {
    #[name("die-{0}")]
    Die(Seat),
    #[name("mat-{0}")]
    Mat(Seat),
    /// With a player's name.
    Label,
    /// What dice are thrown in.
    Tray,
}

/// How a mat looks, in the order they are on their sheet.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Look {
    Waiting,
    Turn,
    /// Its player got to 20.
    Done,
}

impl Part for Proto {
    fn describe(self) -> Value {
        match self {
            Proto::Die(seat) => json!({
                "appearance": { "shape": "die", "sides": 6, "size": DIE, "color": seat.color() },
                "quick": true,
            }),
            Proto::Mat(seat) => {
                let index = |look: &Look| seat as usize * Look::ALL.len() + *look as usize;
                let looks = Look::ALL.iter();
                json!({
                    "appearance": { "shape": "card", "size": MAT, "sheet": "mats", "index": index(&Look::Waiting) },
                    "states": Value::from_iter(looks.map(|look| (look.id(), json!({ "index": index(look) })))),
                    "fixed": true,
                })
            }
            Proto::Label => json!({
                "appearance": { "shape": "card", "size": LABEL, "thickness": 0.12, "sheet": "labels", "index": 0, "ink": "#33291f" },
                "fixed": true,
            }),
            Proto::Tray => json!({
                "appearance": { "shape": "model", "model": "tray" },
                "fixed": true,
            }),
        }
    }
}

#[derive(Deserialize)]
struct Options {
    level: Level,
}

// ---------------------------------------------------------------- the state

/// What the game waits for.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    /// `turn` picks dice and rolls them.
    Pick,
    /// The dice are in the air.
    Rolling,
    /// They've landed, and are left in the tray to be seen.
    Landed,
    /// `turn` has 20.
    Won,
}

#[derive(Serialize, Deserialize)]
struct State {
    round: u32,
    /// Who began this round.
    first: Seat,
    /// Who got to 20, in that order.
    done: Vec<Seat>,
    turn: Seat,
    phase: Phase,
}

type Ctx = HandleCtx<FourTwenty>;
type SeenTable = opengamenight_sdk::SeenTable<FourTwenty>;
type Die = Object<FourTwenty>;

/// The next player who isn't done yet, clockwise.
fn next(seats: &[Seat], done: &[Seat], from: Seat) -> Seat {
    let at = seats.iter().position(|s| *s == from).expect("they play");
    let after = seats.iter().cycle().skip(at + 1).take(seats.len());
    let mut left = after.filter(|s| !done.contains(s));
    *left.next().expect("the game ends before everyone's done")
}

/// All of a player's dice, whether they're on their mat or in the tray.
fn dice(table: &SeenTable, seat: Seat) -> Vec<Die> {
    table.objects(&Filter::new().proto(Proto::Die(seat)))
}

fn on_mat(die: &Die) -> bool {
    matches!(die.location, Location::Cell { .. })
}

/// What dice show. Those in the air show nothing.
fn values<'a>(dice: impl IntoIterator<Item = &'a Die>) -> Vec<u32> {
    dice.into_iter().filter_map(|d| d.value).collect()
}

/// A player's hand as it is now, and what of it is staying on the mat.
struct Hand {
    all: Vec<u32>,
    kept: Vec<u32>,
}

impl Hand {
    fn of(table: &SeenTable, seat: Seat) -> Hand {
        let dice = dice(table, seat);
        Hand {
            all: values(&dice),
            kept: values(dice.iter().filter(|d| on_mat(d))),
        }
    }

    /// Whether there's anything in it that could be kept. A good pair or three has a good
    /// die in it, so that's all there is to look for.
    fn has_keepers(&self) -> bool {
        self.all.iter().any(|&die| can_keep(&self.all, &[die]))
    }

    /// The ones that stay if the player rolls now. Nothing picked is everything picked.
    fn stay(&self) -> &[u32] {
        match self.kept.len() < self.all.len() {
            true => &self.kept,
            false => &[],
        }
    }
}

fn sum(values: &[u32]) -> u32 {
    values.iter().sum()
}

/// Puts a die in the first free place on its player's mat.
fn put_back(ctx: &Ctx, seat: Seat, die: ObjectId) {
    let mat = ctx.table.grid(Grid::Hand(seat));
    let mut cells = mat.cells().into_iter();
    let free = cells.find(|cell| mat.top(*cell).is_none());
    let free = free.expect("a mat has room for a hand");
    ctx.table
        .move_to(die, Location::cell(Grid::Hand(seat), free));
}

/// Gets ready to throw `picked`: those dice go to the tray, and the others to the mat.
fn to_tray(ctx: &mut Ctx, picked: &[ObjectId]) -> Result<(), Rejection> {
    let seat = ctx.state.turn;
    let hand = dice(&ctx.table, seat);
    if picked.iter().any(|id| hand.iter().all(|d| d.id != *id)) {
        return ctx.reject("Those dice aren't yours.");
    }
    let (rolled, kept): (Vec<_>, Vec<_>) = hand.iter().partition(|d| picked.contains(&d.id));
    if let Some(why) = why_not(&values(&hand), &values(kept.iter().copied())) {
        return ctx.reject(why);
    }
    for die in rolled.iter().filter(|d| on_mat(d)) {
        ctx.table.move_to(die.id, Location::area(Area::Tray));
    }
    for die in kept.iter().filter(|d| !on_mat(d)) {
        put_back(ctx, seat, die.id);
    }
    ctx.state.phase = Phase::Rolling;
    Ok(())
}

/// The button: throws what's in the tray, or everything if that's nothing.
fn roll(ctx: &mut Ctx) -> Result<(), Rejection> {
    let seat = ctx.state.turn;
    let mut hand = dice(&ctx.table, seat);
    if hand.is_empty() {
        // Their first turn of the round.
        let die = |_| {
            let tray = Location::area(Area::Tray);
            let options = SpawnOptions::default();
            ctx.table.spawn(Proto::Die(seat), tray, &options)
        };
        hand = (0..DICE).map(die).collect();
    }
    let all: Vec<_> = hand.iter().map(|d| d.id).collect();
    let picked: Vec<_> = hand.iter().filter(|d| !on_mat(d)).map(|d| d.id).collect();
    let picked = if picked.is_empty() { all } else { picked };
    to_tray(ctx, &picked)?;
    ctx.table.roll(&picked);
    Ok(())
}

/// Why `kept` can't stay on the mat; `None` if it can.
fn why_not(hand: &[u32], kept: &[u32]) -> Option<String> {
    if can_keep(hand, kept) {
        return None;
    }
    let (have, least) = (sum(hand), EACH * kept.len() as u32);
    let list: Vec<_> = kept.iter().map(u32::to_string).collect();
    Some(match kept {
        _ if have > GOAL => format!("{have} is too much: roll all four again."),
        [one] => format!("A {one} can't stay: one die has to be at least {least}."),
        _ if kept.len() == hand.len() => "Pick the dice you want to roll again.".into(),
        _ => {
            let (list, kept) = (list.join(" + "), sum(kept));
            format!("{list} is {kept}: to stay, those have to be at least {least}.")
        }
    })
}

/// The dice have been seen: they go to the mat, and the game goes on.
fn go_on(ctx: &mut Ctx) {
    let seat = ctx.state.turn;
    for die in ctx.table.area(Area::Tray) {
        put_back(ctx, seat, die.id);
    }
    if sum(&Hand::of(&ctx.table, seat).all) != GOAL {
        ctx.state.turn = next(&ctx.seats, &ctx.state.done, seat);
        ctx.state.phase = Phase::Pick;
        return;
    }
    ctx.state.done.push(seat);
    ctx.state.phase = Phase::Won;
    if ctx.state.done.len() + 1 < ctx.seats.len() {
        ctx.timer("round", ADMIRED);
        return;
    }
    let last = next(&ctx.seats, &ctx.state.done, seat);
    ctx.end(GameResult {
        winners: ctx.state.done.clone(),
        reason: format!("{} buys the drinks.", last.name()),
        ..Default::default()
    });
}

/// Everyone who's left starts over, with no dice on the table.
fn next_round(ctx: &mut Ctx) {
    let seats = ctx.seats.iter();
    for &seat in seats.filter(|s| !ctx.state.done.contains(s)) {
        for die in dice(&ctx.table, seat) {
            ctx.table.remove(die.id);
        }
    }
    let first = next(&ctx.seats, &ctx.state.done, ctx.state.first);
    ctx.state.round += 1;
    ctx.state.first = first;
    ctx.state.turn = first;
    ctx.state.phase = Phase::Pick;
    ctx.log(format!(
        "Round {}: {} begins",
        ctx.state.round,
        first.name()
    ));
}

/// Says whose move it is, and shows it on the mats.
fn show(ctx: &Ctx) {
    let state = &ctx.state;
    let asked = [state.turn];
    ctx.set_active(if state.phase == Phase::Pick {
        &asked
    } else {
        &[]
    });
    for &seat in &ctx.seats {
        let look = match seat {
            _ if state.done.contains(&seat) => Look::Done,
            _ if seat == state.turn => Look::Turn,
            _ => Look::Waiting,
        };
        for mat in ctx.table.objects(&Filter::new().proto(Proto::Mat(seat))) {
            if mat.state != Some(look) {
                ctx.table.set_state(mat.id, look);
            }
        }
    }
}

// ---------------------------------------------------------------- the game

struct FourTwenty;

export_game!(FourTwenty);

impl Game for FourTwenty {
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
        let image = |path: &str| json!({ "kind": "image", "path": path });
        let sheet = |path: &str, cols: usize, rows: usize| json!({ "kind": "cardSheet", "path": path, "cols": cols, "rows": rows, "back": "label" });
        let mat = |seat: &Seat| {
            let [x, z] = seat.out(MAT_OUT);
            json!({ "proto": Proto::Mat(*seat), "at": { "free": [x, 0, z], "turn": seat.side() }, "seat": seat })
        };
        let tray = json!({ "proto": Proto::Tray, "at": { "free": [0, 0, 0] } });
        let objects: Vec<_> = Seat::ALL.iter().map(mat).chain([tray]).collect();
        json!({
            "id": "org.tabletop.four-twenty",
            "name": "420",
            "about": ABOUT,
            "version": "0.1.0",
            "sdk": 0,
            "minPlayers": 2,
            "spread": true,
            "table": { "size": [96, 96], "fit": true },
            "assets": {
                "cover": image("cover.webp"),
                "tray": { "kind": "model", "path": "tray.glb" },
                "mats": sheet("mats.svg", Look::ALL.len(), Seat::ALL.len()),
                "label": image("label.svg"),
                "labels": sheet("label.svg", 1, 1),
            },
            "objects": objects,
            "options": {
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
        for &seat in &ctx.seats {
            let text = Some(seat.name());
            let options = SpawnOptions {
                text,
                ..Default::default()
            };
            let at = Location::area(Area::Name(seat));
            ctx.table.spawn(Proto::Label, at, &options);
        }
        let first = match ctx.seats[..] {
            [first, _] => first,
            _ => *ctx.random.pick(&ctx.seats),
        };
        for mat in ctx.table.objects(&Filter::new().proto(Proto::Mat(first))) {
            ctx.table.set_state(mat.id, Look::Turn);
        }
        ctx.set_active(&[first]);
        State {
            round: 1,
            first,
            done: vec![],
            turn: first,
            phase: Phase::Pick,
        }
    }

    fn handle(intent: &Intent<Self>, ctx: &mut Ctx) -> Result<(), Rejection> {
        let turn = ctx.state.turn;
        match intent {
            Intent::Settled { dice, .. } => {
                let rolled: Vec<_> = dice.iter().map(|d| d.value.to_string()).collect();
                let have = sum(&Hand::of(&ctx.table, turn).all);
                let over = if have > GOAL { ": too much" } else { "" };
                ctx.log(format!(
                    "{} rolls {} and has {have}{over}",
                    turn.name(),
                    rolled.join(" ")
                ));
                ctx.state.phase = Phase::Landed;
                ctx.timer("go-on", SEEN);
            }
            Intent::Timeout { timer } if timer == "round" => next_round(ctx),
            Intent::Timeout { .. } => go_on(ctx),
            _ if intent.seat() != Some(turn) => return ctx.reject("It isn't your turn."),
            _ if ctx.state.phase != Phase::Pick => return ctx.reject("Wait for the dice."),
            Intent::Button { .. } => roll(ctx)?,
            // The engine throws them, once they're in the tray.
            Intent::Roll { dice, .. } => to_tray(ctx, dice)?,
            Intent::Move { object, to, .. } => {
                let die = ctx.table.object(*object).expect("it was just moved");
                if die.proto != Some(Proto::Die(turn)) {
                    return ctx.reject("Those dice aren't yours.");
                }
                let hand = Hand::of(&ctx.table, turn);
                match *to {
                    Location::Area {
                        area: Area::Tray, ..
                    } if hand.has_keepers() => {}
                    Location::Area {
                        area: Area::Tray, ..
                    } => return ctx.reject("Nothing in this hand can stay: roll all four."),
                    Location::Cell {
                        grid: Grid::Hand(mat),
                        ..
                    } if mat == turn => {}
                    _ => return ctx.reject("Dice go to the tray, or back to your mat."),
                }
            }
            _ => return ctx.reject("Dice can't be turned by hand."),
        }
        show(ctx);
        Ok(())
    }

    fn hints(seat: Seat, object: ObjectId, ctx: &ViewCtx<Self>) -> Vec<Location<Self>> {
        let state = &ctx.state;
        let hand = Hand::of(&ctx.table, seat);
        let can_pick = seat == state.turn && state.phase == Phase::Pick && hand.has_keepers();
        let Some(die) = ctx.table.object(object).filter(|_| can_pick) else {
            return vec![];
        };
        if die.proto != Some(Proto::Die(seat)) {
            return vec![];
        }
        if on_mat(&die) {
            return vec![Location::area(Area::Tray)];
        }
        let mat = ctx.table.grid(Grid::Hand(seat));
        let free = (0..mat.cols).map(|col| Cell::new(col, 0));
        let first = free.into_iter().find(|cell| mat.top(*cell).is_none());
        let first = first.map(|cell| Location::cell(Grid::Hand(seat), cell));
        first.into_iter().collect()
    }

    fn status(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> String {
        let (state, turn) = (&ctx.state, ctx.state.turn);
        if let Some(result) = &ctx.result {
            return result.reason.clone();
        }
        let hand = Hand::of(&ctx.table, turn);
        let have = sum(&hand.all);
        match state.phase {
            Phase::Rolling => "Rolling…".into(),
            Phase::Won => format!("{} has {GOAL}!", turn.name()),
            Phase::Landed if have == GOAL => format!("{} has {GOAL}!", turn.name()),
            Phase::Landed if have > GOAL => format!("{} has {have}: too much", turn.name()),
            Phase::Landed => format!("{} has {have}", turn.name()),
            Phase::Pick if seat != Some(turn) => format!("{}'s turn", turn.name()),
            Phase::Pick if hand.all.is_empty() => "Your turn: roll your dice".into(),
            Phase::Pick if have > GOAL => format!("{have} is too much: roll all four again"),
            Phase::Pick if !hand.has_keepers() => {
                format!("You have {have}, and nothing that can stay")
            }
            Phase::Pick => match hand.stay() {
                [] => format!("You have {have}: pick the dice to roll again"),
                stay => why_not(&hand.all, stay).unwrap_or_else(|| {
                    let stay = sum(stay);
                    format!("You keep {stay} and need {}", GOAL - stay)
                }),
            },
        }
    }

    fn ui(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> Vec<Panel> {
        let (state, turn) = (&ctx.state, ctx.state.turn);
        let mut panels = vec![hands(ctx), rules(ctx.seats.len())];
        if seat == Some(turn) && state.phase == Phase::Pick && ctx.result.is_none() {
            let hand = Hand::of(&ctx.table, turn);
            let stay = hand.stay();
            let label = match hand.all.len() - stay.len() {
                0 => "Roll".into(),
                DICE => "Roll all four".into(),
                1 => "Roll 1 die".into(),
                n => format!("Roll {n} dice"),
            };
            let options = ButtonOptions {
                primary: true,
                disabled: !can_keep(&hand.all, stay),
                ..Default::default()
            };
            panels.push(Panel {
                id: "roll".into(),
                title: None,
                place: PanelPlace::Bottom,
                pinned: false,
                body: vec![row(vec![button_with("roll", label, options)])],
            });
        }
        panels
    }

    fn bot(seat: Seat, ctx: &BotCtx<Self>) -> Option<Action<Self>> {
        if ctx.state.turn != seat || ctx.state.phase != Phase::Pick {
            return None;
        }
        let mut hand = dice(&ctx.table, seat);
        let choices = choices(ctx.options.level, &values(&hand));
        for &value in *ctx.random.pick(&choices) {
            let kept = hand.iter().position(|d| d.value == Some(value));
            hand.remove(kept.expect("it keeps what there is"));
        }
        Some(match hand[..] {
            // They have no dice yet.
            [] => Action::Button {
                button: "roll".into(),
            },
            _ => Action::Roll {
                dice: hand.iter().map(|d| d.id).collect(),
            },
        })
    }
}

// ---------------------------------------------------------------- panels

/// What everyone's dice add up to.
fn hands(ctx: &ViewCtx<FourTwenty>) -> Panel {
    let player = |seat: &Seat| {
        TableCell::Node(UiNode::Player {
            seat: seat.id().into(),
            note: None,
        })
    };
    let total = |&seat: &Seat| {
        let hand = values(&dice(&ctx.table, seat));
        let have = sum(&hand);
        // While some are in the air, the rest isn't a hand.
        TableCell::Node(match have {
            _ if hand.len() < DICE => text_in(Tone::Muted, "–"),
            GOAL => text_in(Tone::Good, have.to_string()),
            _ if have > GOAL => text_in(Tone::Bad, have.to_string()),
            _ => text_in(Tone::Strong, have.to_string()),
        })
    };
    let round = match ctx.seats.len() {
        2 => String::new(),
        _ => format!("Round {}", ctx.state.round),
    };
    let first = |says: String| [TableCell::Node(text_in(Tone::Muted, says))].into_iter();
    Panel {
        id: "hands".into(),
        title: None,
        place: PanelPlace::Right,
        pinned: true,
        body: vec![UiNode::Table {
            head: first(round).chain(ctx.seats.iter().map(player)).collect(),
            rows: vec![
                first("Total".into())
                    .chain(ctx.seats.iter().map(total))
                    .collect(),
            ],
        }],
    }
}

fn rules(players: usize) -> Panel {
    let muted = |says: &str| text_in(Tone::Muted, says);
    let mut body = vec![
        text_in(
            Tone::Strong,
            "Get your four dice to add up to exactly 20. No more, no less.",
        ),
        muted(
            "On your first turn, roll all four. After that, roll one to four of them again, once a turn: click the ones you want to roll.",
        ),
        muted(
            "The dice you keep must be good enough. One: at least 5. Two: at least 10 together. Three: at least 15.",
        ),
        muted("With 21 or more you've gone over, and have to roll all four again."),
    ];
    if players > 2 {
        body.push(muted("Whoever gets to 20 is out of it. The others clear their dice and start a new round, and the last one left buys the drinks."));
    }
    body.push(muted(
        "420 is a game by Mark Steere. He has more at marksteeregames.com.",
    ));
    Panel {
        id: "rules".into(),
        title: Some("How to play".into()),
        place: PanelPlace::Left,
        pinned: false,
        body,
    }
}
