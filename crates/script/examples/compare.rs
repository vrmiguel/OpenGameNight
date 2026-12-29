//! Compares two builds of one pack: a bundled script and a WebAssembly module.
//!
//!   cargo run --release -p opentabletop-script --example compare -- speed <pack.js> <pack.wasm> <games>
//!   cargo run --release -p opentabletop-script --example compare -- rooms <pack> <how many>
//!   cargo run --release -p opentabletop-script --example compare -- packs <pack> <how many>
//!
//! `speed` plays that many games in both, the computer choosing every move at each
//! choice of the pack's `level` option, and times each hook on each position.
//! `rooms` opens that many rooms, has the computer think once in each, and says
//! what the process's memory was at each step (as `ps` has it). `packs` reads the
//! pack that many times, as if each were another game.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use opentabletop_engine::{Action, Room, RoomConfig, Rules, Seed};
use opentabletop_script::{Limits, Program};
use serde_json::{Map, Value};

/// Times each hook runs on a position; the fastest counts.
const TIMES: usize = 7;

fn read(path: &str) -> Program {
    let bytes = std::fs::read(path).unwrap();
    match Path::new(path).extension().is_some_and(|e| e == "wasm") {
        true => Program::compile(&bytes).unwrap(),
        false => Program::Script(String::from_utf8(bytes).unwrap().into()),
    }
}

fn room(program: &Program, seed: u32, options: Map<String, Value>) -> Room {
    let pack = program.start(Limits::default()).unwrap();
    let rules = pack.rules.map(|r| Box::new(r) as Box<dyn Rules>);
    let config = RoomConfig {
        seed: Seed::for_tests(seed),
        options,
        ..RoomConfig::default()
    };
    Room::new(pack.manifest, rules, config).unwrap()
}

fn level(level: &str) -> Map<String, Value> {
    Map::from_iter([("level".into(), level.into())])
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let t = Instant::now();
    let out = f();
    (out, t.elapsed())
}

/// The fastest of several runs that leave the room as it was.
fn fastest<T>(mut f: impl FnMut() -> T) -> (Vec<T>, Duration) {
    let runs: Vec<_> = (0..TIMES).map(|_| timed(&mut f)).collect();
    let least = runs.iter().map(|(_, t)| *t).min().unwrap();
    (runs.into_iter().map(|(out, _)| out).collect(), least)
}

/// One hook's times on each position: with the script, and with the module.
#[derive(Default)]
struct Times([Vec<Duration>; 2]);

impl Times {
    /// Runs the same thing in both rooms, which must come to the same.
    fn both<T: PartialEq + std::fmt::Debug>(
        &mut self,
        rooms: &mut [Room; 2],
        mut f: impl FnMut(&mut Room) -> (T, Duration),
    ) -> T {
        let [(script, a), (module, b)] = rooms.each_mut().map(&mut f);
        assert_eq!(script, module);
        self.0[0].push(a);
        self.0[1].push(b);
        script
    }

    fn report(&mut self, what: &str) {
        let ms = |t: Duration| t.as_secs_f64() * 1000.0;
        let [script, module] = self.0.each_mut().map(|times| {
            times.sort();
            (ms(times[times.len() / 2]), ms(times[times.len() - 1]))
        });
        println!(
            "{what:<12} {:>4} positions | script {:>8.3} median {:>8.3} worst | module {:>8.3} median {:>8.3} worst | {:>5.1}x {:>5.1}x",
            self.0[0].len(),
            script.0,
            script.1,
            module.0,
            module.1,
            script.0 / module.0,
            script.1 / module.1,
        );
    }
}

fn speed(script: &str, module: &str, games: u32) {
    let (_, first) = timed(|| read(module));
    let (programs, second) = timed(|| [read(script), read(module)]);
    println!("compiling the module: {first:?} the first time, {second:?} the next");

    let mut start = Times::default();
    let mut setup = Times::default();
    for _ in 0..50 {
        for (i, program) in programs.iter().enumerate() {
            let (pack, took) = timed(|| program.start(Limits::default()).unwrap());
            start.0[i].push(took);
            let rules = pack.rules.map(|r| Box::new(r) as Box<dyn Rules>);
            let (_room, took) = timed(|| Room::new(pack.manifest, rules, RoomConfig::default()));
            setup.0[i].push(took);
        }
    }
    println!("milliseconds:");
    start.report("start");
    setup.report("setup");

    let [mut hints, mut act, mut status, mut ui] = [const { Times([vec![], vec![]]) }; 4];
    for chosen in ["easy", "medium", "hard"] {
        let mut bot = Times::default();
        for seed in 0..games {
            let mut rooms = programs.each_ref().map(|p| room(p, seed, level(chosen)));
            while rooms[0].result().is_none() {
                let seat = rooms[0].active()[0].clone();
                let choices = bot.both(&mut rooms, |r| fastest(|| r.bot(&seat).unwrap()));
                let choice = choices[0].clone().unwrap();
                if let Action::Move { object, .. } = choice {
                    hints.both(&mut rooms, |r| fastest(|| r.hints(&seat, object).unwrap()));
                }
                status.both(&mut rooms, |r| fastest(|| r.status(Some(&seat)).unwrap()));
                ui.both(&mut rooms, |r| fastest(|| r.ui(Some(&seat)).unwrap()));
                act.both(&mut rooms, |r| {
                    let (verdict, took) = timed(|| r.act(&seat, choice.clone()).unwrap());
                    ((verdict, r.state().clone()), took)
                });
            }
        }
        bot.report(&format!("bot {chosen}"));
    }
    act.report("act");
    hints.report("hints");
    status.report("status");
    ui.report("ui");
}

fn memory(when: &str) {
    let pid = std::process::id().to_string();
    let out = Command::new("ps").args(["-o", "rss=", "-p", &pid]).output();
    let kilobytes: f64 = String::from_utf8(out.unwrap().stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    println!("{:>8.1} MB {when}", kilobytes / 1024.0);
}

fn rooms(path: &str, count: u32) {
    memory("at first");
    let program = read(path);
    memory("with the pack read, and compiled if it's a module");
    let mut rooms: Vec<Room> = (0..count)
        .map(|seed| room(&program, seed, level("hard")))
        .collect();
    memory(&format!("with {count} rooms"));
    for room in &mut rooms {
        let seat = room.active()[0].clone();
        let choice = room.bot(&seat).unwrap().unwrap();
        room.act(&seat, choice).unwrap();
        for seat in room.seats().to_vec() {
            room.status(Some(&seat)).unwrap();
            room.ui(Some(&seat)).unwrap();
        }
    }
    memory("after a move by the computer in each");
}

fn packs(path: &str, count: usize) {
    memory("at first");
    let mut packs = vec![read(path)];
    memory("with one pack");
    packs.extend((1..count).map(|_| read(path)));
    memory(&format!("with {} packs", packs.len()));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["speed", script, module, games] => speed(script, module, games.parse().unwrap()),
        ["rooms", pack, count] => rooms(pack, count.parse().unwrap()),
        ["packs", pack, count] => packs(pack, count.parse().unwrap()),
        _ => panic!("speed <pack.js> <pack.wasm> <games>, or rooms or packs <pack> <how many>"),
    }
}
