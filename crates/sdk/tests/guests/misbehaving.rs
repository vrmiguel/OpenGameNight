//! A pack that does what the buttons and options say, most of it wrong, for
//! `crates/script/tests/wasm.rs`.

use opentabletop_sdk::{
    Action, BotCtx, Filter, Game, HandleCtx, Intent, Location, Panel, PanelPlace, Rejection,
    SetupCtx, UiNode, Value, ViewCtx, export_game, json,
};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::hint::black_box;

const BUTTONS: [&str; 11] = [
    "count", "spin", "eat", "recurse", "panic", "refuse", "stranger", "clock", "thread", "draw",
    "remember",
];

#[derive(Serialize, Deserialize)]
struct State {
    n: i64,
    drawn: Vec<i64>,
}

struct Misbehaving;

export_game!(Misbehaving);

fn spin() -> ! {
    let mut n = 0u64;
    loop {
        n = black_box(n.wrapping_add(1));
    }
}

fn eat() {
    let mut eaten = Vec::new();
    loop {
        eaten.push(black_box(vec![1u8; 1 << 20]));
    }
}

#[allow(unconditional_recursion)] // on purpose
fn recurse(n: u64) -> u64 {
    let kept = black_box([n; 64]);
    recurse(n + 1) + kept[(n % 64) as usize]
}

thread_local! {
    /// What a pack mustn't do: keep something outside the state.
    static KEPT: Cell<i64> = const { Cell::new(0) };
}

impl Game for Misbehaving {
    type State = State;
    const COMPUTERS: bool = true;

    fn manifest() -> Value {
        let does = |choices: &[&str]| json!({ "label": "Does", "choices": choices, "default": choices[0] });
        json!({
            "id": "org.tabletop.misbehaving", "name": "Misbehaving", "version": "0.0.0", "sdk": 0,
            "seats": [{ "id": "a", "name": "A", "color": "#f00", "side": 0 }],
            "assets": {},
            "prototypes": { "token": { "appearance": { "shape": "token", "diameter": 2, "height": 0.5 } } },
            "zones": { "table": { "kind": "area", "at": [0, 0], "size": [20, 10] } },
            "objects": [{ "proto": "token", "at": { "zone": "table" } }],
            "options": {
                "status": does(&["count", "spin", "panic"]),
                "bot": does(&["draw", "spin", "wait"]),
            },
        })
    }

    fn setup(ctx: &SetupCtx) -> State {
        ctx.set_active(&["a"]);
        State {
            n: 0,
            drawn: vec![],
        }
    }

    fn handle(intent: &Intent, ctx: &mut HandleCtx<State>) -> Result<(), Rejection> {
        let Intent::Button { button, .. } = intent else {
            return ctx.reject("Press something.");
        };
        // Whatever goes wrong below, none of this may be seen.
        ctx.state.n += 1;
        ctx.log("Pressed");
        let token = ctx.table.objects(&Filter::proto("token"))[0].id;
        ctx.table.move_to(token, &Location::free([1.0, 0.0, 1.0]));
        match button.as_str() {
            "spin" => spin(),
            "eat" => eat(),
            "recurse" => ctx.state.n = recurse(0) as i64,
            "panic" => panic!("it broke at {}", ctx.state.n),
            "refuse" => return ctx.reject("Not now."),
            "stranger" => {
                let nobody = "o99".parse().unwrap();
                ctx.table.move_to(nobody, &Location::zone_of("table"));
            }
            "clock" => {
                black_box(std::time::Instant::now());
            }
            "thread" => {
                std::thread::spawn(|| ()).join().unwrap();
            }
            "draw" => {
                let ten: Vec<i64> = (0..10).collect();
                ctx.state.drawn = ctx.random.shuffle(&ten);
                ctx.state.drawn.push(*ctx.random.pick(&ten));
            }
            "remember" => {
                KEPT.set(KEPT.get() + 1);
                ctx.state.n = KEPT.get();
            }
            _ => {}
        }
        Ok(())
    }

    fn status(_seat: Option<&str>, ctx: &ViewCtx<State>) -> String {
        match ctx.option::<String>("status").as_str() {
            "spin" => spin(),
            "panic" => panic!("no status"),
            _ => ctx.state.n.to_string(),
        }
    }

    fn ui(_seat: Option<&str>, _ctx: &ViewCtx<State>) -> Vec<Panel> {
        vec![Panel {
            id: "buttons".into(),
            title: None,
            place: PanelPlace::Bottom,
            body: BUTTONS
                .map(|id| UiNode::Button {
                    id: id.into(),
                    label: id.into(),
                    disabled: false,
                    primary: false,
                })
                .into(),
        }]
    }

    fn bot(_seat: &str, ctx: &BotCtx<State>) -> Option<Action> {
        match ctx.option::<String>("bot").as_str() {
            "spin" => spin(),
            "wait" => None,
            _ => Some(Action::Button {
                button: ctx.random.int(1, 1_000_000_000).to_string(),
            }),
        }
    }
}
