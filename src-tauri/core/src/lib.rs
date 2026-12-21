//! Item parsing and comparison rules. Pure functions: no UI, OS or file access.

mod character;
mod compare;
mod item;

pub use character::{Resistance, Resistances};
pub use compare::{report, Kind, Line, Report, Verdict};
pub use item::{parse_item, Item, SLOTS};
