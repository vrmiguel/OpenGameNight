//! For writing a pack's rules in Rust instead of TypeScript. A pack is a
//! `cdylib` compiled for `wasm32-unknown-unknown`, with a type that implements
//! [`Game`] and is named in [`export_game!`].
//!
//! The hooks and their contexts are those of the TypeScript SDK; see
//! `sdk/src/rules.ts` for what each is for. What differs:
//!
//! - **A refusal is a value.** `return ctx.reject("...")` gives `handle` its
//!   `Err`; from inside a helper, pass it on with `?`.
//! - **A fault is a panic.** So is any mistake the engine objects to, such as
//!   moving an object that isn't there: the player's action is undone, and the
//!   message says where in the pack it happened.
//! - **Names are strings.** Seats, zones and prototypes aren't checked against the
//!   manifest when the pack is compiled.
//! - A hidden object has no `proto`, in `handle` too as far as the types know,
//!   although there it always has one.
//!
//! Hooks must be deterministic. There is no clock, no files and no network to
//! use, and randomness comes from `ctx.random`. Nothing may be kept between hooks
//! but the state: each room has its own copy of the pack, which starts afresh
//! after a fault.
//!
//! This is an experiment, with what Four in a Row needs and little more. Missing:
//! private log lines, take-backs, timers, piles, rolling, flipping and shuffling
//! on the table, reading back `active` in `handle`, and packs without rules.

#[doc(hidden)]
pub mod abi;
mod context;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub use context::{
    BotCtx, Grid, HandleCtx, Info, Match, Random, SeenTable, SetupCtx, Table, ViewCtx,
};
pub use opentabletop_engine::ui::{PanelPlace, Tone, UiNode, button, text};
pub use opentabletop_engine::{
    Action, Cell, Filter, GameRecord, GameResult, Intent, Location, ObjectId, ObjectView, Panel,
    SpawnOptions,
};
pub use serde_json::{Value, json};

/// Why an action is refused; made by [`HandleCtx::reject`].
#[derive(Debug)]
pub struct Rejection(pub(crate) String);

/// A pack: its manifest and its rules. Its hooks are functions and not methods,
/// since there is nothing to keep but the state.
pub trait Game {
    /// What the rules keep between hooks: something that is an object in JSON.
    type State: Serialize + DeserializeOwned;

    /// Whether the computer can play: whether there is a [`Game::bot`].
    const COMPUTERS: bool;

    /// The plain-data half of the pack, as `sdk/src/manifest.ts` describes it.
    /// [`json!`] can write it.
    fn manifest() -> Value;

    /// Lays out the table and returns the first state. Runs at the start of every game.
    fn setup(ctx: &SetupCtx) -> Self::State;

    /// Every intent goes through here.
    fn handle(_intent: &Intent, _ctx: &mut HandleCtx<Self::State>) -> Result<(), Rejection> {
        Ok(())
    }

    /// Where `seat` could put `object`, which it just picked up.
    fn hints(_seat: &str, _object: ObjectId, _ctx: &ViewCtx<Self::State>) -> Vec<Location> {
        Vec::new()
    }

    /// One line for the top of the screen. `None` is a spectator.
    fn status(_seat: Option<&str>, _ctx: &ViewCtx<Self::State>) -> String {
        String::new()
    }

    /// The panels `seat` sees. `None` is a spectator.
    fn ui(_seat: Option<&str>, _ctx: &ViewCtx<Self::State>) -> Vec<Panel> {
        Vec::new()
    }

    /// What a computer player in `seat` does next, or `None` to wait.
    fn bot(_seat: &str, _ctx: &BotCtx<Self::State>) -> Option<Action> {
        None
    }
}

/// Makes a type that implements [`Game`] the pack this crate is.
#[macro_export]
macro_rules! export_game {
    ($game:ty) => {
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            #[unsafe(no_mangle)]
            extern "C" fn ot_alloc(length: usize) -> *mut u8 {
                $crate::abi::alloc(length)
            }
            #[unsafe(no_mangle)]
            extern "C" fn ot_init() -> u64 {
                $crate::abi::init::<$game>()
            }
            #[unsafe(no_mangle)]
            unsafe extern "C" fn ot_run(
                hook: *mut u8,
                hook_length: usize,
                payload: *mut u8,
                payload_length: usize,
            ) -> u64 {
                unsafe { $crate::abi::run::<$game>((hook, hook_length), (payload, payload_length)) }
            }
        };
        // Elsewhere there's nobody to call it, but it's still checked, and used.
        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() -> u64 = $crate::abi::check::<$game>;
    };
}
