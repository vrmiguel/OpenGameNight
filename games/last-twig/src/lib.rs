//! Last Twig: magpies lay twigs and eggs in a row, and one too many brings the nest
//! down. It plays like Flip 7, a game by Eric Olsen.
//!
//! Rules: the deck has one 0, one 1, two 2s, three 3s and so on up to twelve 12s; five
//! eggs that add 2, 4, 6, 8 and 10 points, and a pair of eggs that doubles the numbers;
//! and three each of Frost, Gust and Spare Twig. Every round starts with a card for each
//! player. Then they take turns: take another card, or stay with the points they have.
//! A number that's in one's row already is a bust, and the round scores nothing. Seven
//! different numbers end the round for everyone at once, and add 15 points.
//!
//! Frost and Gust go to any player who's still in, whoever drew it included. Frost: they
//! stay with what they have. Gust: they take three cards. Any Frost or Gust among those
//! is given after the third, unless they've gone bust. A Spare Twig is kept: it goes,
//! together with the number, instead of a bust. Nobody has two of them; a second one is
//! given to someone who has none, if there is anyone.
//!
//! A round ends when nobody's in any more. The first round that brings someone to the
//! target is the last, and whoever has most points then wins; two who have as many share
//! it. Cards aren't shuffled back in until the deck runs out.
//!
//! On the table there's a row for each player, numbers from its left and all else from its
//! right, with their name above it on a stick that shows how their round goes. Whatever
//! follows from a card happens step by step, on a timer, so that everyone can see it.
//!
//! The computer can play any seat, at three levels: see `think.rs`.

mod think;

use opengamenight_sdk::{
    Action, BotCtx, Cell, Filter, Game, GameResult, HandleCtx, Intent, Location, Name, NoNames,
    ObjectId, Panel, PanelPlace, Part, Rejection, SetupCtx, SpawnOptions, TableCell, Tone, UiNode,
    Value, ViewCtx, button, export_game, json, primary_button, row, text_in,
};
use serde::{Deserialize, Serialize};
use think::{COPIES, FULL, FULL_BONUS, Level, NUMBERS, Race, Row};

const ABOUT: &str = "Plays like Flip 7, a game by Eric Olsen.";

/// A card's width and height, in cm.
const CARD: [f64; 2] = [5.0, 7.0];
/// How many cards fit in a row: a full one and an egg.
const COLS: i32 = 8;
/// A name's width and height.
const STICK: [f64; 2] = [8.6, 1.9];
/// How far apart the rows are, and how far down the first one's name and cards are from the deck.
const ROW: f64 = 9.6;
const FIRST_NAME: f64 = 7.4;
const FIRST_CARDS: f64 = 12.2;
/// Where the deck is, for six rows to have the table's middle in theirs.
const DECK: f64 = -30.0;

// How long things take, in ms.
const DEALT: u64 = 450;
const DRAWN: u64 = 800;
/// After what one should see: a bust, or a card that was given.
const SEEN: u64 = 1500;
const ROUND_OVER: u64 = 9000;

// ---------------------------------------------------------------- names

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

    /// How far down the table something in this seat's row is, if it's `first` in the first.
    fn down(self, first: f64) -> f64 {
        // To a millimetre, for the manifest to read well.
        ((DECK + first + ROW * self as usize as f64) * 10.0).round() / 10.0
    }
}

impl Part for Seat {
    fn describe(self) -> Value {
        let color = ["#2a6", "#26a", "#a62", "#a26", "#7a4fc0", "#a08a18"][self as usize];
        json!({ "name": self.name(), "color": color, "side": 0 })
    }
}

/// The cards in front of a seat.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Grid {
    #[name("row-{0}")]
    Row(Seat),
}

impl Part for Grid {
    fn describe(self) -> Value {
        let Grid::Row(seat) = self;
        json!({
            "at": [0, seat.down(FIRST_CARDS)],
            // As wide as a card is, so that the nests on two cards join.
            "cell": CARD[0],
            "cols": COLS,
            "rows": 1,
            // Hardly ever, there are more cards than columns: the last one then has
            // room for every card that isn't a number.
            "capacity": 15,
            "share": true,
            "unmarked": true,
            "seat": seat,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Area {
    #[name("name-{0}")]
    Name(Seat),
}

impl Part for Area {
    fn describe(self) -> Value {
        let Area::Name(seat) = self;
        let left = (STICK[0] - CARD[0] * f64::from(COLS)) / 2.0;
        json!({ "at": [left, seat.down(FIRST_NAME)], "size": STICK, "unmarked": true, "seat": seat })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Pile {
    Deck,
    Discard,
}

impl Part for Pile {
    fn describe(self) -> Value {
        match self {
            Pile::Deck => json!({ "at": [-3.5, DECK], "faces": "down" }),
            Pile::Discard => json!({ "at": [3.5, DECK], "faces": "up" }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Number {
    #[name("0")]
    N0,
    #[name("1")]
    N1,
    #[name("2")]
    N2,
    #[name("3")]
    N3,
    #[name("4")]
    N4,
    #[name("5")]
    N5,
    #[name("6")]
    N6,
    #[name("7")]
    N7,
    #[name("8")]
    N8,
    #[name("9")]
    N9,
    #[name("10")]
    N10,
    #[name("11")]
    N11,
    #[name("12")]
    N12,
}

/// The cards with eggs on them.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Eggs {
    #[name("plus-2")]
    Plus2,
    #[name("plus-4")]
    Plus4,
    #[name("plus-6")]
    Plus6,
    #[name("plus-8")]
    Plus8,
    #[name("plus-10")]
    Plus10,
    Twice,
}

/// The cards with a magpie on them: something happens.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Event {
    Frost,
    Gust,
    SpareTwig,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Event::Frost => "Frost",
            Event::Gust => "Gust",
            Event::SpareTwig => "Spare Twig",
        }
    }
}

/// The cards, in the order they are on their sheet, and the names' sticks.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Proto {
    #[name("number-{0}")]
    Number(Number),
    #[name("eggs-{0}")]
    Eggs(Eggs),
    #[name("{0}")]
    Event(Event),
    Stick,
}

impl Proto {
    /// How many of it are in the deck.
    fn copies(self) -> u32 {
        match self {
            Proto::Number(n) => COPIES[n as usize],
            Proto::Eggs(_) => 1,
            Proto::Event(_) => 3,
            Proto::Stick => 0,
        }
    }

    /// As players say it.
    fn called(self) -> String {
        match self {
            Proto::Number(n) => format!("{}", n as usize),
            Proto::Eggs(Eggs::Twice) => "×2".into(),
            Proto::Eggs(eggs) => format!("+{}", eggs as usize * 2 + 2),
            Proto::Event(event) => event.name().into(),
            Proto::Stick => String::new(),
        }
    }
}

/// How a name's stick looks, in the order they are on their sheet.
#[derive(Clone, Copy, PartialEq, Eq, Name)]
enum Look {
    In,
    Turn,
    Stayed,
    Frozen,
    Bust,
}

impl Part for Proto {
    fn describe(self) -> Value {
        if let Proto::Stick = self {
            let looks = Look::ALL.iter().map(|look| {
                let light = matches!(look, Look::Turn | Look::Frozen);
                let ink = if light { "#1c2536" } else { "#f7f3e8" };
                (look.id(), json!({ "index": *look as usize, "ink": ink }))
            });
            return json!({
                "appearance": { "shape": "card", "size": STICK, "sheet": "names", "index": 0 },
                "states": Value::from_iter(looks),
                "fixed": true,
            });
        }
        let index = Proto::ALL.iter().position(|p| *p == self);
        json!({
            "appearance": { "shape": "card", "size": CARD, "sheet": "cards", "index": index },
            "quick": true,
        })
    }
}

fn image(path: &str) -> Value {
    json!({ "kind": "image", "path": path })
}

#[derive(Deserialize)]
struct Options {
    target: u32,
    level: Level,
}

// ---------------------------------------------------------------- the state

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Standing {
    In,
    Stayed,
    Frozen,
    Bust,
}

#[derive(Serialize, Deserialize)]
struct Player {
    seat: Seat,
    /// Points from the rounds before.
    total: u32,
    standing: Standing,
}

/// What's still to happen before the next turn.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Todo {
    /// The first card of the round.
    Deal(Seat),
    /// Cards to take for a Gust, and what turned up that's to be given after them.
    Blow {
        seat: Seat,
        left: u32,
        aside: Vec<ObjectId>,
    },
    /// A number and the Spare Twig that's lost for it.
    Save { seat: Seat, number: ObjectId },
    /// `by` says who gets a card. It's in their own row meanwhile.
    Give { by: Seat, card: ObjectId },
}

/// A round's points.
#[derive(Serialize, Deserialize)]
struct Scored {
    seat: Seat,
    points: u32,
}

#[derive(Serialize, Deserialize)]
struct State {
    round: u32,
    /// Whoever's dealt to last, and goes last.
    dealer: Seat,
    /// Everyone who plays, in turn order.
    players: Vec<Player>,
    /// Whose turn it is, or was last.
    turn: Seat,
    /// Who may do something now; nobody while cards are being turned up.
    asked: Option<Seat>,
    /// The last one comes first.
    todo: Vec<Todo>,
    /// How many of each number are left in the deck.
    left: [u32; NUMBERS],
    /// The round is over, with this score.
    scored: Option<Vec<Scored>>,
}

impl State {
    fn player(&mut self, seat: Seat) -> &mut Player {
        let of = |p: &&mut Player| p.seat == seat;
        self.players.iter_mut().find(of).expect("they play")
    }

    fn standing(&self, seat: Seat) -> Standing {
        let player = self.players.iter().find(|p| p.seat == seat);
        player.expect("they play").standing
    }

    fn is_in(&self, seat: Seat) -> bool {
        self.standing(seat) == Standing::In
    }

    /// Everyone from the one after `seat` on, that one last.
    fn after(&self, seat: Seat) -> Vec<Seat> {
        let at = self.players.iter().position(|p| p.seat == seat);
        let mut seats: Vec<_> = self.players.iter().map(|p| p.seat).collect();
        seats.rotate_left(at.expect("they play") + 1);
        seats
    }

    /// Whether whoever's asked is to take a card or stay, not to give one.
    fn is_turn(&self) -> bool {
        self.asked.is_some() && self.todo.is_empty()
    }
}

type Ctx = HandleCtx<LastTwig>;
type SeenTable = opengamenight_sdk::SeenTable<LastTwig>;

// ---------------------------------------------------------------- rows of cards

type Card = opengamenight_sdk::Object<LastTwig>;

fn cards(table: &SeenTable, seat: Seat) -> Vec<Card> {
    table.objects(&Filter::new().grid(Grid::Row(seat)))
}

fn number_of(card: &Card) -> Option<usize> {
    match card.proto {
        Some(Proto::Number(n)) => Some(n as usize),
        _ => None,
    }
}

fn row_of(table: &SeenTable, seat: Seat) -> Row {
    let mut row = Row::default();
    for card in cards(table, seat) {
        match card.proto {
            Some(Proto::Number(n)) => row = row.with(n as usize),
            Some(Proto::Eggs(Eggs::Twice)) => row.twice = true,
            Some(Proto::Eggs(eggs)) => row.plus += eggs as u32 * 2 + 2,
            Some(Proto::Event(Event::SpareTwig)) => row.spare = true,
            _ => {}
        }
    }
    row
}

fn spare_twig(table: &SeenTable, seat: Seat) -> Option<ObjectId> {
    let is = |c: &Card| c.proto == Some(Proto::Event(Event::SpareTwig));
    cards(table, seat).into_iter().find(is).map(|c| c.id)
}

/// Where the next number goes in a row: right of the others.
fn next_place(cards: &[Card], seat: Seat) -> Location<LastTwig> {
    let numbers = cards.iter().filter(|c| number_of(c).is_some()).count();
    let col = (numbers as i32).min(COLS - 1);
    Location::cell(Grid::Row(seat), Cell::new(col, 0))
}

/// Puts a card in a seat's row: a number after the others, and all else from the right.
fn put(ctx: &Ctx, seat: Seat, card: &Card) {
    let mut there = cards(&ctx.table, seat);
    there.retain(|c| c.id != card.id);
    let to = if number_of(card).is_some() {
        next_place(&there, seat)
    } else {
        let taken = |col: &i32| {
            let cell = Cell::new(*col, 0);
            let at = |c: &Card| matches!(c.location, Location::Cell { cell: on, .. } if on == cell);
            there.iter().any(at)
        };
        let col = (0..COLS).rev().find(|col| !taken(col)).unwrap_or(COLS - 1);
        Location::cell(Grid::Row(seat), Cell::new(col, 0))
    };
    ctx.table.move_to(card.id, to);
    ctx.table.flip(card.id, true);
}

fn discard(ctx: &Ctx, card: ObjectId) {
    ctx.table.move_to(card, Location::pile(Pile::Discard));
}

fn event_of(table: &SeenTable, card: ObjectId) -> Event {
    match table.object(card).and_then(|card| card.proto) {
        Some(Proto::Event(event)) => event,
        _ => panic!("only those are given"),
    }
}

// ---------------------------------------------------------------- taking cards

/// The deck's top card. Once there's none, the cards that were put away are the new deck;
/// `None` if there are none of those either.
fn top_card(ctx: &mut Ctx) -> Option<Card> {
    if ctx.table.pile(Pile::Deck).is_empty() {
        for card in ctx.table.pile(Pile::Discard) {
            ctx.table.move_to(card.id, Location::pile(Pile::Deck));
            if let Some(n) = number_of(&card) {
                ctx.state.left[n] += 1;
            }
        }
        ctx.table.shuffle(Pile::Deck);
        ctx.log("The cards that were put away are shuffled into a new deck");
    }
    ctx.table.pile(Pile::Deck).pop()
}

/// `seat` takes a card, which was the deck's top one, with all that comes of it.
fn take(ctx: &mut Ctx, seat: Seat, card: Card) {
    // If it was dragged there it's in the row already, but face down still, so it isn't counted.
    let before = row_of(&ctx.table, seat);
    let card = ctx.table.flip(card.id, true);
    let proto = card.proto.expect("it's face up");
    put(ctx, seat, &card);
    ctx.log(format!("{}: {}", seat.name(), proto.called()));
    let mut wait = DRAWN;
    match proto {
        Proto::Number(n) => {
            let n = n as usize;
            ctx.state.left[n] -= 1;
            if !before.has(n) {
                // Seven ends the round: see `go_on`.
            } else if before.spare {
                let number = card.id;
                ctx.state.todo.push(Todo::Save { seat, number });
                wait = SEEN;
            } else {
                ctx.state.player(seat).standing = Standing::Bust;
                ctx.log(format!("{} has two {n}s and goes bust", seat.name()));
                wait = SEEN;
            }
        }
        Proto::Event(event) => {
            let give = Todo::Give {
                by: seat,
                card: card.id,
            };
            match (event, ctx.state.todo.last_mut()) {
                (Event::SpareTwig, _) if !before.spare => {}
                (Event::SpareTwig, _) => ctx.state.todo.push(give),
                (_, Some(Todo::Blow { seat: s, aside, .. })) if *s == seat => aside.push(card.id),
                _ => ctx.state.todo.push(give),
            }
        }
        Proto::Eggs(_) | Proto::Stick => {}
    }
    ctx.state.asked = None;
    ctx.timer("go-on", wait);
}

/// Who a card can go to.
fn takers(table: &SeenTable, state: &State, by: Seat, event: Event) -> Vec<Seat> {
    let mut seats = state.after(by);
    seats.retain(|&seat| {
        let has_room = event != Event::SpareTwig || (seat != by && !row_of(table, seat).spare);
        state.is_in(seat) && has_room
    });
    seats
}

/// The card that's to be given next goes to `to`.
fn give(ctx: &mut Ctx, by: Seat, card: ObjectId, to: Seat) {
    let event = event_of(&ctx.table, card);
    let card = ctx.table.object(card).expect("it's in their row");
    put(ctx, to, &card);
    match event {
        Event::Frost => ctx.state.player(to).standing = Standing::Frozen,
        Event::Gust => ctx.state.todo.push(Todo::Blow {
            seat: to,
            left: 3,
            aside: vec![],
        }),
        Event::SpareTwig => {}
    }
    let whom = if to == by {
        "keeps it".into()
    } else {
        format!("gives it to {}", to.name())
    };
    ctx.log(format!("{}: {} {whom}", event.name(), by.name()));
    ctx.state.asked = None;
    ctx.timer("go-on", SEEN);
}

/// Goes on with the round until there's something to see, or somebody to ask.
fn go_on(ctx: &mut Ctx) {
    loop {
        let full = |p: &Player| row_of(&ctx.table, p.seat).is_full();
        let players = &ctx.state.players;
        let nobody_in = players.iter().all(|p| p.standing != Standing::In);
        if nobody_in || players.iter().any(full) {
            return score(ctx);
        }
        let Some(todo) = ctx.state.todo.pop() else {
            let (state, table) = (&ctx.state, &ctx.table);
            let next = state
                .after(state.turn)
                .into_iter()
                .find(|&s| state.is_in(s));
            let next = next.expect("somebody's in");
            if table.pile(Pile::Deck).is_empty() && table.pile(Pile::Discard).is_empty() {
                // Every card there is lies in front of someone: there's nothing left to do but stay.
                ctx.state.player(next).standing = Standing::Stayed;
                continue;
            }
            ctx.state.turn = next;
            ctx.state.asked = Some(next);
            return;
        };
        match todo {
            Todo::Deal(seat) => {
                if !ctx.state.is_in(seat) {
                    continue;
                }
                if let Some(card) = top_card(ctx) {
                    take(ctx, seat, card);
                    if ctx.state.todo.iter().all(|t| matches!(t, Todo::Deal(_))) {
                        ctx.timer("go-on", DEALT);
                    }
                    return;
                }
            }
            Todo::Blow { seat, left, aside } => {
                if !ctx.state.is_in(seat) {
                    aside.into_iter().for_each(|card| discard(ctx, card));
                } else if left > 0
                    && let Some(card) = top_card(ctx)
                {
                    let left = left - 1;
                    ctx.state.todo.push(Todo::Blow { seat, left, aside });
                    take(ctx, seat, card);
                    return;
                } else {
                    let give = |card| Todo::Give { by: seat, card };
                    ctx.state.todo.extend(aside.into_iter().rev().map(give));
                }
            }
            Todo::Save { seat, number } => {
                let twig = spare_twig(&ctx.table, seat).expect("they had one");
                discard(ctx, number);
                discard(ctx, twig);
                ctx.log(format!("{} gives up a Spare Twig instead", seat.name()));
                ctx.timer("go-on", DRAWN);
                return;
            }
            Todo::Give { by, card } => {
                let event = event_of(&ctx.table, card);
                match takers(&ctx.table, &ctx.state, by, event)[..] {
                    [] => discard(ctx, card),
                    [only] => return give(ctx, by, card, only),
                    _ => {
                        ctx.state.todo.push(Todo::Give { by, card });
                        ctx.state.asked = Some(by);
                        return;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- rounds

/// The cards for a round's start, the dealer's last.
fn deal(state: &mut State) {
    let order = state.after(state.dealer);
    state.todo = order.into_iter().rev().map(Todo::Deal).collect();
    state.turn = state.dealer;
    state.asked = None;
}

/// What a player gets for the round.
fn round_points(table: &SeenTable, player: &Player) -> u32 {
    match player.standing {
        Standing::Bust => 0,
        _ => row_of(table, player.seat).points(),
    }
}

/// The round is over: everyone gets their points, and maybe somebody wins.
fn score(ctx: &mut Ctx) {
    let table = &ctx.table;
    let of = |p: &Player| Scored {
        seat: p.seat,
        points: round_points(table, p),
    };
    let scored: Vec<_> = ctx.state.players.iter().map(of).collect();
    let full = |p: &&Player| row_of(table, p.seat).is_full();
    if let Some(full) = ctx.state.players.iter().find(full) {
        ctx.log(format!("{} has seven different numbers", full.seat.name()));
    }
    let list: Vec<_> = scored
        .iter()
        .map(|s| format!("{} {}", s.seat.name(), s.points))
        .collect();
    ctx.log(format!("Round {}: {}", ctx.state.round, list.join(", ")));
    for s in &scored {
        ctx.state.player(s.seat).total += s.points;
    }
    ctx.state.scored = Some(scored);
    ctx.state.todo.clear();
    ctx.state.asked = None;

    let totals = ctx.state.players.iter().map(|p| (p.seat, p.total));
    let totals: Vec<_> = totals.collect();
    let most = totals.iter().map(|(_, total)| *total).max().unwrap_or(0);
    if most < ctx.options.target {
        ctx.timer("round", ROUND_OVER);
        return;
    }
    let first = totals.iter().filter(|(_, total)| *total == most);
    let winners: Vec<_> = first.map(|(seat, _)| *seat).collect();
    let names: Vec<_> = winners.iter().map(|w| w.name()).collect();
    let have = if names.len() > 1 { "have" } else { "has" };
    ctx.end(GameResult {
        reason: format!("{} {have} {most} points.", names.join(" and ")),
        winners,
        points: totals.iter().map(|(s, t)| (*s, f64::from(*t))).collect(),
        next: None,
    });
}

fn next_round(ctx: &mut Ctx) {
    ctx.timer("round", None);
    for player in &mut ctx.state.players {
        player.standing = Standing::In;
    }
    for &seat in &ctx.seats {
        for card in cards(&ctx.table, seat) {
            discard(ctx, card.id);
        }
    }
    ctx.state.scored = None;
    ctx.state.round += 1;
    ctx.state.dealer = ctx.state.after(ctx.state.dealer)[0];
    deal(&mut ctx.state);
    ctx.timer("go-on", DRAWN);
}

/// Says whose move it is, and shows on everyone's stick how their round goes.
fn show(ctx: &Ctx) {
    let state = &ctx.state;
    ctx.set_active(state.asked.as_slice());
    for player in &state.players {
        let look = match player.standing {
            _ if state.asked == Some(player.seat) => Look::Turn,
            Standing::In => Look::In,
            Standing::Stayed => Look::Stayed,
            Standing::Frozen => Look::Frozen,
            Standing::Bust => Look::Bust,
        };
        for stick in ctx.table.area(Area::Name(player.seat)) {
            if stick.state != Some(look) {
                ctx.table.set_state(stick.id, look);
            }
        }
    }
}

/// The button that gives a card to a seat.
fn give_button(to: Seat) -> String {
    format!("give-{}", to.id())
}

// ---------------------------------------------------------------- the game

struct LastTwig;

export_game!(LastTwig);

impl Game for LastTwig {
    type Seat = Seat;
    type Grid = Grid;
    type Area = Area;
    type Pile = Pile;
    type Hand = NoNames;
    type Proto = Proto;
    type Look = Look;
    type Options = Options;
    type State = State;
    const COMPUTERS: bool = true;

    fn manifest() -> Value {
        let sheet = |path: &str, cols: u32, rows: u32, back: &str| json!({ "kind": "cardSheet", "path": path, "cols": cols, "rows": rows, "back": back });
        json!({
            "id": "org.tabletop.last-twig",
            "name": "Last Twig",
            "about": ABOUT,
            "version": "0.1.0",
            "sdk": 0,
            "minPlayers": 2,
            "table": { "size": [66, 66], "fit": true },
            "assets": {
                "cover": image("cover.webp"),
                "cards": sheet("cards.svg", 6, 4, "back"),
                "back": image("back.svg"),
                "names": sheet("names.svg", 1, Look::ALL.len() as u32, "back"),
            },
            "options": {
                "target": { "label": "Points to win", "choices": [100, 200, 300], "default": 200 },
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
        for &proto in Proto::ALL {
            for _ in 0..proto.copies() {
                let deck = Location::pile(Pile::Deck);
                ctx.table.spawn(proto, deck, &SpawnOptions::default());
            }
        }
        ctx.table.shuffle(Pile::Deck);
        for &seat in &ctx.seats {
            let options = SpawnOptions {
                state: Some(Look::In),
                text: Some(seat.name()),
                ..Default::default()
            };
            let at = Location::area(Area::Name(seat));
            ctx.table.spawn(Proto::Stick, at, &options);
        }
        let player = |&seat: &Seat| Player {
            seat,
            total: 0,
            standing: Standing::In,
        };
        let dealer = *ctx.random.pick(&ctx.seats);
        let mut state = State {
            round: 1,
            dealer,
            players: ctx.seats.iter().map(player).collect(),
            turn: dealer,
            asked: None,
            todo: vec![],
            left: COPIES,
            scored: None,
        };
        deal(&mut state);
        // Timers can't start before the game does, so somebody has to say when to deal.
        state.asked = Some(dealer);
        ctx.set_active(&[dealer]);
        state
    }

    fn handle(intent: &Intent<Self>, ctx: &mut Ctx) -> Result<(), Rejection> {
        match intent {
            Intent::Timeout { timer } if timer == "round" => next_round(ctx),
            Intent::Timeout { .. } => go_on(ctx),
            Intent::Button { button, .. } if button == "next" && ctx.state.scored.is_some() => {
                next_round(ctx);
            }
            _ if intent.seat() != ctx.state.asked => return ctx.reject("It isn't your turn."),
            Intent::Move {
                seat, object, from, ..
            } => {
                if !ctx.state.is_turn() || from.in_pile() != Some(Pile::Deck) {
                    return ctx.reject("Only the deck's top card can be taken, on your turn.");
                }
                ctx.perform();
                let card = ctx.table.object(*object).expect("it was just moved");
                take(ctx, *seat, card);
            }
            Intent::Button { seat, button } => press(ctx, *seat, button)?,
            _ => return ctx.reject("Take a card, or stay."),
        }
        show(ctx);
        Ok(())
    }

    fn hints(seat: Seat, object: ObjectId, ctx: &ViewCtx<Self>) -> Vec<Location<Self>> {
        let top = ctx.table.pile(Pile::Deck).pop();
        let is_top = top.is_some_and(|card| card.id == object);
        if ctx.state.asked != Some(seat) || !ctx.state.is_turn() || !is_top {
            return vec![];
        }
        vec![next_place(&cards(&ctx.table, seat), seat)]
    }

    fn status(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> String {
        let state = &ctx.state;
        if let Some(result) = &ctx.result {
            let names: Vec<_> = result.winners.iter().map(|w| w.name()).collect();
            return match names.len() {
                1 => format!("{} wins", names[0]),
                _ => format!("{} share the win", names.join(" and ")),
            };
        }
        if state.scored.is_some() {
            return format!("Round {} is over", state.round);
        }
        let me = |of: Seat| seat == Some(of);
        match (state.asked, state.todo.last()) {
            (Some(by), Some(Todo::Give { card, .. })) => {
                let event = event_of(&ctx.table, *card).name();
                match me(by) {
                    true => format!("Who gets the {event}?"),
                    false => format!("{} chooses who gets the {event}", by.name()),
                }
            }
            (Some(by), Some(_)) if me(by) => "Deal the first cards".into(),
            (Some(by), Some(_)) => format!("{} deals", by.name()),
            (Some(by), None) if !me(by) => format!("{}'s turn", by.name()),
            (Some(by), None) if cards(&ctx.table, by).is_empty() => "Take a card".into(),
            (Some(_), None) => "Take a card, or stay".into(),
            (None, Some(Todo::Deal(_))) => "Dealing…".into(),
            (None, Some(Todo::Blow { seat, .. })) if state.standing(*seat) == Standing::Bust => {
                format!("{} goes bust", seat.name())
            }
            (None, Some(Todo::Blow { seat, left, .. })) => match left {
                0 => format!("The Gust at {} is over", seat.name()),
                1 => format!("Gust: 1 more card for {}", seat.name()),
                _ => format!("Gust: {left} more cards for {}", seat.name()),
            },
            (None, Some(Todo::Save { seat, .. })) => {
                format!("A Spare Twig saves {}", seat.name())
            }
            (None, Some(Todo::Give { card, .. })) => {
                let event = event_of(&ctx.table, *card).name();
                format!("A {event}!")
            }
            (None, None) => match state.standing(state.turn) {
                Standing::Bust => format!("{} goes bust", state.turn.name()),
                _ => format!("{}'s turn", state.turn.name()),
            },
        }
    }

    fn ui(seat: Option<Seat>, ctx: &ViewCtx<Self>) -> Vec<Panel> {
        let mut panels = vec![scores(ctx), rules(ctx.options.target)];
        let buttons = buttons(seat, ctx);
        if !buttons.is_empty() {
            panels.push(Panel {
                id: "actions".into(),
                title: None,
                place: PanelPlace::Bottom,
                pinned: false,
                body: vec![row(buttons)],
            });
        }
        panels
    }

    fn bot(seat: Seat, ctx: &BotCtx<Self>) -> Option<Action<Self>> {
        let state = &ctx.state;
        if state.asked != Some(seat) {
            return None;
        }
        let level = ctx.options.level;
        let button = match state.todo.last() {
            None => {
                let done = |p: &&Player| matches!(p.standing, Standing::Stayed | Standing::Frozen);
                let will_have = |p: &Player| p.total + round_points(&ctx.table, p);
                let race = Race {
                    total: total_of(state, seat),
                    target: ctx.options.target,
                    to_beat: state
                        .players
                        .iter()
                        .filter(done)
                        .map(will_have)
                        .max()
                        .unwrap_or(0),
                };
                let row = row_of(&ctx.table, seat);
                let must = cards(&ctx.table, seat).is_empty();
                match must || think::takes(level, row, &state.left, &race, &ctx.random) {
                    true => "take".into(),
                    false => "stay".into(),
                }
            }
            Some(Todo::Give { by, card }) => {
                let event = event_of(&ctx.table, *card);
                let all = takers(&ctx.table, state, *by, event);
                give_button(choose(ctx, *by, event, &all))
            }
            Some(_) => "deal".into(),
        };
        Some(Action::Button { button })
    }
}

/// What a button does; `seat` is the one who's asked.
fn press(ctx: &mut Ctx, seat: Seat, button: &str) -> Result<(), Rejection> {
    match button {
        "deal" if matches!(ctx.state.todo.last(), Some(Todo::Deal(_))) => {
            ctx.state.asked = None;
            go_on(ctx);
        }
        "take" if ctx.state.is_turn() => {
            let card = top_card(ctx).expect("or it would be nobody's turn");
            take(ctx, seat, card);
        }
        "stay" if ctx.state.is_turn() => {
            if cards(&ctx.table, seat).is_empty() {
                return ctx.reject("You have no cards yet: take one.");
            }
            let points = row_of(&ctx.table, seat).points();
            ctx.state.player(seat).standing = Standing::Stayed;
            ctx.log(format!("{} stays with {points}", seat.name()));
            ctx.state.asked = None;
            go_on(ctx);
        }
        _ => {
            let Some(&Todo::Give { by, card }) = ctx.state.todo.last() else {
                return ctx.reject("That can't be done now.");
            };
            let event = event_of(&ctx.table, card);
            let to = takers(&ctx.table, &ctx.state, by, event);
            let Some(&to) = to.iter().find(|to| give_button(**to) == button) else {
                return ctx.reject("They can't be given that.");
            };
            ctx.state.todo.pop();
            give(ctx, by, card, to);
        }
    }
    Ok(())
}

fn total_of(state: &State, seat: Seat) -> u32 {
    let player = state.players.iter().find(|p| p.seat == seat);
    player.expect("they play").total
}

/// Who the computer gives a card to, of `all` who can have it.
fn choose(ctx: &BotCtx<LastTwig>, by: Seat, event: Event, all: &[Seat]) -> Seat {
    let others: Vec<_> = all.iter().copied().filter(|&s| s != by).collect();
    if others.is_empty() {
        return by;
    }
    if ctx.options.level == Level::Easy {
        return *ctx.random.pick(&others);
    }
    let table = &ctx.table;
    let risk = |seat: Seat| {
        let row = row_of(table, seat);
        if row.spare {
            0.0
        } else {
            row.risk(&ctx.state.left)
        }
    };
    let will_have = |seat: Seat| total_of(&ctx.state, seat) + row_of(table, seat).points();
    match event {
        // Whoever's ahead gets no further.
        Event::Frost => others.into_iter().max_by_key(|&s| will_have(s)),
        // Three cards are a present to someone with hardly any.
        Event::Gust => {
            let shakiest = others
                .into_iter()
                .max_by(|&a, &b| risk(a).total_cmp(&risk(b)));
            shakiest.map(|s| {
                if risk(s) < 0.1 && risk(by) < 0.1 {
                    by
                } else {
                    s
                }
            })
        }
        // It has to go to somebody.
        Event::SpareTwig => others.into_iter().min_by_key(|&s| will_have(s)),
    }
    .expect("there are others")
}

// ---------------------------------------------------------------- panels

fn scores(ctx: &ViewCtx<LastTwig>) -> Panel {
    let state = &ctx.state;
    let this_round = |p: &Player| {
        let points = round_points(&ctx.table, p);
        let (tone, says) = match p.standing {
            Standing::Bust => (Tone::Bad, "bust".into()),
            Standing::In => (Tone::Muted, points.to_string()),
            _ => (Tone::Good, format!("{points} ✓")),
        };
        TableCell::Node(text_in(tone, says))
    };
    let line = |p: &Player| {
        let seat = p.seat.id().into();
        let who = UiNode::Player { seat, note: None };
        vec![
            TableCell::Node(who),
            this_round(p),
            TableCell::Number(p.total.into()),
        ]
    };
    let head = ["Player", "Round", "Total"].map(|h| TableCell::Text(h.into()));
    let table = |players: &[Player]| UiNode::Table {
        head: head.to_vec(),
        rows: players.iter().map(line).collect(),
    };
    Panel {
        id: "scores".into(),
        title: None,
        place: PanelPlace::Right,
        pinned: true,
        // Side by side where there's little room.
        body: state.players.chunks(3).map(table).collect(),
    }
}

fn rules(target: u32) -> Panel {
    let muted = |says: &str| text_in(Tone::Muted, says);
    Panel {
        id: "rules".into(),
        title: Some("How to play".into()),
        place: PanelPlace::Left,
        pinned: false,
        body: vec![
            muted(
                "On your turn, take a card or stay with the points in your row. The numbers count as many points as they say.",
            ),
            text_in(
                Tone::Strong,
                "Take a number you already have, and you're bust: no points this round.",
            ),
            muted(
                "There are as many of each number as it says: twelve 12s, but only one 1, and one 0.",
            ),
            muted(&format!(
                "{FULL} different numbers end the round at once, for {FULL_BONUS} points more."
            )),
            muted("×2 doubles your numbers. The other eggs add what they say."),
            muted(
                "Frost: someone has to stay. Gust: someone takes three cards. You can pick yourself.",
            ),
            muted("Spare Twig: keep it. It saves you from going bust, once. You can't have two."),
            muted(&format!(
                "Once a round ends with someone at {target} or more, whoever has most wins."
            )),
            muted(ABOUT),
        ],
    }
}

fn buttons(seat: Option<Seat>, ctx: &ViewCtx<LastTwig>) -> Vec<UiNode> {
    let state = &ctx.state;
    let Some(seat) = seat.filter(|_| ctx.result.is_none()) else {
        return vec![];
    };
    if state.scored.is_some() {
        return vec![primary_button("next", "Next round")];
    }
    if state.asked != Some(seat) {
        return vec![];
    }
    match state.todo.last() {
        None => {
            let mut buttons = vec![primary_button("take", "Take a card")];
            if !cards(&ctx.table, seat).is_empty() {
                let points = row_of(&ctx.table, seat).points();
                buttons.push(button("stay", format!("Stay with {points}")));
            }
            buttons
        }
        Some(Todo::Give { by, card }) => {
            let event = event_of(&ctx.table, *card);
            let all = takers(&ctx.table, state, *by, event).into_iter();
            all.map(|to| {
                let label = if to == seat { "Me".into() } else { to.name() };
                button(give_button(to), label)
            })
            .collect()
        }
        Some(_) => vec![primary_button("deal", "Deal")],
    }
}
