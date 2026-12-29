//! Packs compiled to WebAssembly: the same limits as a script's (see
//! `limits.rs`), nothing from outside but the host function, and the same games.

mod common;

use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use opentabletop_engine::{
    Action, Error, Location, ObjectId, Rng, Room, RoomConfig, Rules, Seed, Verdict, rng::Stream,
};
use opentabletop_script::{Limits, LoadError, Program};
use serde_json::{Map, Value, json};

fn limits() -> Limits {
    Limits {
        memory: 16 << 20,
        load: Duration::from_millis(500),
        hook: Duration::from_millis(100),
        view: Duration::from_millis(80),
        bot: Duration::from_millis(50),
    }
}

fn start(program: &Program, limits: Limits, seed: u32, options: Value) -> Result<Room, Error> {
    let pack = program.start(limits).unwrap();
    let rules = pack.rules.map(|r| Box::new(r) as Box<dyn Rules>);
    let config = RoomConfig {
        seed: Seed::for_tests(seed),
        options: options.as_object().unwrap().clone(),
        ..RoomConfig::default()
    };
    Room::new(pack.manifest, rules, config)
}

fn message<T: std::fmt::Debug>(out: Result<T, Error>) -> String {
    match out.unwrap_err() {
        Error::Hook { message, .. } => message,
        e => panic!("not a hook error: {e}"),
    }
}

// ---------------------------------------------------------------- packs made with the SDK

static MISBEHAVING: LazyLock<Program> =
    LazyLock::new(|| Program::compile(common::misbehaving()).unwrap());

fn misbehaving(options: Value) -> Room {
    start(&MISBEHAVING, limits(), 1, options).unwrap()
}

fn press(room: &mut Room, button: &str) -> Result<Verdict, Error> {
    let button = button.into();
    room.act("a", Action::Button { button })
}

/// All that the players can tell of the game.
fn seen(room: &Room) -> Value {
    json!([
        room.state(),
        room.view(Some("a")),
        room.log_for(Some("a")),
        room.active()
    ])
}

#[test]
fn whatever_goes_wrong_in_a_hook_is_undone_and_the_room_carries_on() {
    let mut room = misbehaving(json!({}));
    let mut n = 0;
    for (button, says) in [
        ("spin", "took longer than 100 ms"),
        ("eat", "out of memory"),
        ("recurse", ""),
        ("panic", "it broke at"),
        ("stranger", "o99"),
        ("clock", "time not implemented"),
        ("thread", "failed to spawn thread"),
    ] {
        let before = seen(&room);
        let t = Instant::now();
        let message = message(press(&mut room, button));
        assert!(message.contains(says), "{button}: {message}");
        assert!(t.elapsed() < Duration::from_secs(1), "{button}");
        assert_eq!(seen(&room), before, "{button} is undone");

        assert_eq!(press(&mut room, "count").unwrap(), Verdict::Accepted);
        n += 1;
        assert_eq!(room.state()["n"], n, "after {button}");
    }
}

#[test]
fn a_panic_says_where_in_the_pack_it_happened() {
    let mut room = misbehaving(json!({}));
    for button in ["panic", "stranger"] {
        let message = message(press(&mut room, button));
        assert!(message.contains("misbehaving.rs:"), "{message}");
    }
}

#[test]
fn a_refusal_is_a_verdict_and_undoes_everything() {
    let mut room = misbehaving(json!({}));
    let before = seen(&room);
    let refused = Verdict::Rejected("Not now.".into());
    assert_eq!(press(&mut room, "refuse").unwrap(), refused);
    assert_eq!(seen(&room), before);
}

#[test]
fn hooks_that_describe_the_game_are_stopped_too() {
    let room = misbehaving(json!({ "status": "spin" }));
    let late = message(room.status(Some("a")));
    assert!(late.contains("took longer than 80 ms"), "{late}");
    let room = misbehaving(json!({ "status": "panic" }));
    let panicked = message(room.status(Some("a")));
    assert!(panicked.contains("no status"), "{panicked}");
}

#[test]
fn a_computer_player_is_stopped_and_draws_its_own_numbers() {
    let mut room = misbehaving(json!({ "bot": "spin" }));
    let t = Instant::now();
    let late = message(room.bot("a"));
    assert!(late.contains("took longer than 50 ms"), "{late}");
    assert!(t.elapsed() < Duration::from_millis(500));
    assert_eq!(
        misbehaving(json!({ "bot": "wait" })).bot("a").unwrap(),
        None
    );

    // Drawing numbers leaves the game's own as they were.
    let (mut asked, mut left) = (misbehaving(json!({})), misbehaving(json!({})));
    let first = asked.bot("a").unwrap();
    assert!(first.is_some());
    assert_ne!(first, asked.bot("a").unwrap(), "its numbers go on");
    for room in [&mut asked, &mut left] {
        assert_eq!(press(room, "draw").unwrap(), Verdict::Accepted);
    }
    assert_eq!(asked.state(), left.state());
}

#[test]
fn random_numbers_are_drawn_as_the_other_sdk_draws_them() {
    // The engine's own `shuffle` and `pick` are checked against the harness's.
    let mut room = start(&MISBEHAVING, limits(), 7, json!({})).unwrap();
    press(&mut room, "draw").unwrap();
    let mut rng = Rng::new(&Seed::for_tests(7), Stream::Game);
    let ten: Vec<i64> = (0..10).collect();
    let mut drawn = rng.shuffle(&ten);
    drawn.push(*rng.pick(&ten));
    assert_eq!(room.state()["drawn"], json!(drawn));
}

#[test]
fn rooms_share_nothing() {
    // Each has a memory of its own, even for what a pack mustn't keep there.
    let (mut one, mut other) = (misbehaving(json!({})), misbehaving(json!({})));
    for n in 1..=3 {
        press(&mut one, "remember").unwrap();
        assert_eq!(one.state()["n"], n);
    }
    press(&mut other, "remember").unwrap();
    assert_eq!(other.state()["n"], 1);
}

#[test]
fn a_compiled_pack_starts_in_any_thread() {
    let program = MISBEHAVING.clone();
    let rooms: Vec<_> = (0..4)
        .map(|_| {
            let program = program.clone();
            std::thread::spawn(move || {
                let mut room = start(&program, limits(), 1, json!({})).unwrap();
                press(&mut room, "count").unwrap();
                room.state()["n"].clone()
            })
        })
        .collect();
    for room in rooms {
        assert_eq!(room.join().unwrap(), 1);
    }
}

// ---------------------------------------------------------------- modules nobody's SDK made

const INIT: &str = r##"{"hooks":{"rules":true,"handle":true,"hints":true,"status":true,"ui":true,"bot":true},"manifest":{
  "id": "org.tabletop.hostile", "name": "Hostile", "version": "0.0.0", "sdk": 0,
  "seats": [{"id": "a", "name": "A", "color": "#f00", "side": 0}],
  "assets": {}, "prototypes": {}, "zones": {}}}"##;

/// A module that starts well, and answers every hook with `run`, an expression
/// for a text (`address << 32 | length`). `more` goes beside its functions.
fn hostile(more: &str, run: &str) -> String {
    let quoted = |text: &str| {
        text.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    };
    let ok = r#"{"ok":{}}"#;
    format!(
        r#"(module
          (import "opentabletop" "call" (func $call (param i32 i32 i32 i32) (result i64)))
          (import "opentabletop" "take" (func $take (param i32)))
          (import "opentabletop" "fault" (func $fault (param i32 i32)))
          (memory (export "memory") 2)
          (data (i32.const 0) "{init}")
          (data (i32.const 4096) "{ok}")
          (global $ok i64 (i64.const {ok_at}))
          {more}
          (func (export "ot_alloc") (param i32) (result i32) (i32.const 65536))
          (func (export "ot_init") (result i64) (i64.const {length}))
          (func (export "ot_run") (param i32 i32 i32 i32) (result i64) {run}))"#,
        init = quoted(INIT),
        ok = quoted(ok),
        ok_at = 4096u64 << 32 | ok.len() as u64,
        length = INIT.len(),
    )
}

fn compile(wat: &str) -> Result<Program, LoadError> {
    Program::compile(&wat::parse_str(wat).unwrap())
}

/// Why a module's `setup` fails.
fn setup_fails(wat: &str) -> String {
    let started = start(&compile(wat).unwrap(), limits(), 1, json!({}));
    message(started.map(|_| ()))
}

fn load_fails(wat: &str) -> String {
    match compile(wat).and_then(|p| p.start(limits())) {
        Err(LoadError::Script(message)) => message,
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("loaded"),
    }
}

#[test]
fn a_module_can_import_the_host_function_and_nothing_else() {
    start(
        &compile(&hostile("", "global.get $ok")).unwrap(),
        limits(),
        1,
        json!({}),
    )
    .unwrap();
    for (module, name) in [
        ("wasi_snapshot_preview1", "clock_time_get"),
        ("wasi_snapshot_preview1", "random_get"),
        ("wasi_snapshot_preview1", "path_open"),
        ("wasi_snapshot_preview1", "sock_send"),
        ("env", "getenv"),
        ("opentabletop", "exec"),
    ] {
        let import = format!(r#"(module (import "{module}" "{name}" (func)))"#);
        let message = load_fails(&import);
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn loading_is_held_to_its_limits() {
    let forever = "(func $f (loop (br 0))) (start $f)";
    let late = load_fails(&hostile(forever, "global.get $ok"));
    assert!(late.contains("took longer than 500 ms"), "{late}");

    let greedy = hostile("", "global.get $ok").replace(r#""memory") 2"#, r#""memory") 257"#);
    let message = load_fails(&greedy);
    assert!(message.contains("out of memory"), "{message}");

    let wide = hostile("(table 1000000 funcref)", "global.get $ok");
    load_fails(&wide);

    // The host has nothing to lend yet, nor any memory to read from.
    let early = "(func $f (call $take (i32.const 0))) (start $f)";
    let message = load_fails(&hostile(early, "global.get $ok"));
    assert!(message.contains("while the module starts"), "{message}");
}

#[test]
fn what_isnt_a_pack_is_refused() {
    assert!(matches!(
        Program::compile(b"var pack = {};"),
        Err(LoadError::Script(_))
    ));
    load_fails("(module)");
    load_fails(r#"(module (memory (export "memory") 1))"#);
}

#[test]
fn a_module_that_misuses_the_boundary_only_hurts_itself() {
    let far = "(i64.shl (i64.const 0xfffffff0) (i64.const 32))";
    for (what, run) in [
        (
            "answers from outside its memory",
            format!("(i64.or {far} (i64.const 100))"),
        ),
        (
            "answers with half the world",
            "(i64.const 0xffffffff)".into(),
        ),
        ("answers with nothing", "(i64.const 0)".into()),
        (
            "asks from outside its memory",
            "(call $call (i32.const -16) (i32.const 100) (i32.const 0) (i32.const 0))".into(),
        ),
        (
            "takes the answer outside its memory",
            "(drop (call $call (i32.const 0) (i32.const 1) (i32.const 0) (i32.const 1)))
             (call $take (i32.const -1)) (global.get $ok)"
                .into(),
        ),
        ("traps", "unreachable".into()),
    ] {
        let message = setup_fails(&hostile("", &run));
        assert!(!message.is_empty(), "{what}");
        println!("{what}: {message}");
    }
    // An allocator that lies.
    let lying = hostile("", "global.get $ok").replace("(i32.const 65536)", "(i32.const -8)");
    setup_fails(&lying);
}

#[test]
fn a_view_hook_cannot_change_the_game_behind_the_sdks_back() {
    // `status` asks the host to move something, and hands on what it's told.
    let ask = r#"(data (i32.const 5000) "remove") (data (i32.const 5010) "[\"o1\"]")
      (data (i32.const 6000) "{\"fault\":\"")
      (global $setup (mut i32) (i32.const 1))"#;
    let run = r#"(local $n i32)
      (if (global.get $setup) (then (global.set $setup (i32.const 0)) (return (global.get $ok))))
      (local.set $n (i32.wrap_i64
        (call $call (i32.const 5000) (i32.const 6) (i32.const 5010) (i32.const 6))))
      (call $take (i32.const 6010))
      (i32.store16 (i32.add (i32.const 6010) (local.get $n)) (i32.const 0x7d22))
      (i64.or (i64.shl (i64.const 6000) (i64.const 32))
              (i64.extend_i32_u (i32.add (i32.const 12) (local.get $n))))"#;
    let room = start(
        &compile(&hostile(ask, run)).unwrap(),
        limits(),
        1,
        json!({}),
    )
    .unwrap();
    let message = message(room.status(Some("a")));
    assert_eq!(message, "only setup and handle can change the game");
}

// ---------------------------------------------------------------- Four in a Row, twice

const SCRIPT: &str = include_str!("packs/four-in-a-row.js");

#[test]
fn both_versions_have_the_same_manifest() {
    let rust = Program::compile(common::four_in_a_row()).unwrap();
    let [script, rust] =
        [Program::Script(SCRIPT.into()), rust].map(|p| p.start(Limits::default()).unwrap());
    // Its parts can come in any order, but what's in them is compared as text: there
    // the order counts too.
    let parts = |manifest: &Value| -> BTreeMap<String, String> {
        let parts = manifest.as_object().unwrap().iter();
        parts.map(|(k, v)| (k.clone(), v.to_string())).collect()
    };
    assert_eq!(parts(&rust.manifest_json), parts(&script.manifest_json));
    assert_eq!(rust.bots, script.bots);
}

/// Plays whole games in both at once, with the computer in both seats but for
/// now and then a disc dropped anywhere, or a move that isn't allowed.
fn play_both(level: &str) {
    let programs = [
        Program::Script(SCRIPT.into()),
        Program::compile(common::four_in_a_row()).unwrap(),
    ];
    // An unoptimised QuickJS needs more time than the server gives it.
    let patient = Limits {
        bot: Duration::from_secs(10),
        ..Limits::default()
    };
    let mut choices = 0;
    for seed in 0..4 {
        let mut anywhere = Rng::new(&Seed::for_tests(1000 + seed), Stream::Game);
        let mut rooms = programs
            .each_ref()
            .map(|p| start(p, patient, seed, json!({ "level": level })).unwrap());
        for turn in 0.. {
            let seat = rooms[0].active()[0].clone();
            let at = format!("{level}, seed {seed}, turn {turn}");
            let mut both = |what: &str, f: &mut dyn FnMut(&mut Room) -> Value| {
                let [script, rust] = rooms.each_mut().map(f);
                assert_eq!(rust, script, "{at}: {what}");
                script
            };
            let choice = both("the choice", &mut |r| json!(r.bot(&seat).unwrap()));
            choices += 1;
            let mut action: Action = serde_json::from_value(choice).unwrap();
            let Action::Move { object, to } = &mut action else {
                panic!("{action:?}")
            };
            let object: ObjectId = *object;
            let hints = both("hints", &mut |r| json!(r.hints(&seat, object).unwrap()));
            match anywhere.int(0, 9) {
                0..3 => {
                    let hints: Vec<Location> = serde_json::from_value(hints).unwrap();
                    *to = anywhere.pick(&hints).clone();
                }
                3 => *to = Location::cell("frame", anywhere.int(0, 6) as i32, 5),
                4 => *to = Location::free([1.0, 0.0, 20.0]),
                _ => {}
            }
            both("the verdict", &mut |r| {
                let verdict = r.act(&seat, action.clone()).unwrap();
                json!([
                    format!("{verdict:?}"),
                    r.state(),
                    r.active(),
                    r.result(),
                    r.log_for(None),
                ])
            });
            for viewer in [Some("red"), Some("yellow"), None] {
                both("what they see", &mut |r| {
                    json!([
                        r.view(viewer),
                        r.status(viewer).unwrap(),
                        r.ui(viewer).unwrap()
                    ])
                });
            }
            if rooms[0].result().is_some() {
                break;
            }
        }
    }
    println!("{level}: {choices} choices");
}

#[test]
fn both_versions_play_the_same_easy_games() {
    play_both("easy");
}

#[test]
fn both_versions_play_the_same_medium_games() {
    play_both("medium");
}

#[test]
fn both_versions_play_the_same_hard_games() {
    play_both("hard");
}

#[test]
fn options_reach_the_pack() {
    let bad: Map<String, Value> = Map::from_iter([("level".into(), json!("unheard of"))]);
    let pack = Program::compile(common::four_in_a_row()).unwrap();
    let pack = pack.start(Limits::default()).unwrap();
    assert!(pack.manifest.options_with_defaults(&bad).is_err());
}
