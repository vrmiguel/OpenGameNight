//! The names a pack gives things, as enums of its own.

use std::borrow::Cow;

use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer, Serialize};

/// What a pack calls its seats, or its grids, or its prototypes: an enum without
/// fields, with one variant for each. Derive it:
///
/// ```
/// use opentabletop_sdk::Name;
///
/// #[derive(Clone, Copy, PartialEq, Eq, Name)]
/// enum Proto {
///     RedDisc,
///     #[name("d6")]
///     SixSided,
/// }
///
/// assert_eq!(Proto::RedDisc.id(), "red-disc");
/// assert!(Proto::from_id("d6") == Some(Proto::SixSided));
/// ```
///
/// A name only goes where the pack has such a thing. This compiles:
///
/// ```
/// # use opentabletop_sdk::{Game, SeenTable};
/// fn right<G: Game>(table: &SeenTable<G>, grid: G::Grid) {
///     table.grid(grid);
/// }
/// ```
///
/// and this doesn't:
///
/// ```compile_fail
/// # use opentabletop_sdk::{Game, SeenTable};
/// fn wrong<G: Game>(table: &SeenTable<G>, area: G::Area) {
///     table.grid(area);
/// }
/// ```
///
/// The manifest, the table and the state have a variant as its text, so renaming
/// one also renames it in games that were recorded.
pub trait Name: Copy + Eq + Serialize + DeserializeOwned + 'static {
    /// All of them, in the order they're declared in.
    const ALL: &'static [Self];

    /// Its text in the manifest.
    fn id(self) -> &'static str;

    fn from_id(id: &str) -> Option<Self>;
}

/// For a pack that has no such thing: `type Grid = NoNames;`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, crate::Name)]
pub enum NoNames {}

/// A name the engine gave, which it can only have from the manifest.
pub(crate) fn known<N: Name>(id: &str) -> N {
    N::from_id(id).unwrap_or_else(|| panic!("the pack has nothing called {id:?} there"))
}

/// What a derived `Deserialize` does.
#[doc(hidden)]
pub fn read_name<'de, D: Deserializer<'de>, N: Name>(deserializer: D) -> Result<N, D::Error> {
    let id = Cow::<str>::deserialize(deserializer)?;
    N::from_id(&id).ok_or_else(|| {
        let names: Vec<_> = N::ALL.iter().map(|n| n.id()).collect();
        D::Error::custom(format!("{id:?} is not one of {}", names.join(", ")))
    })
}
