//! Item parsing and comparison rules. Pure functions: no UI, OS or file access.

mod character;
mod code;
mod compare;
mod item;
mod mods;
mod pob;
mod weapon;

pub use character::{Resistance, Resistances};
pub use code::{decode_code, link_address};
pub use compare::{report, Change, Comparison, Kind, Line, Report, Verdict};
pub use item::{parse_item, Item, Kind as ModifierKind, Modifier, Rarity, SLOTS};
pub use pob::{parse_build, Build};
