//! Item parsing and comparison rules. Pure functions: no UI, OS or file access.

mod character;
mod compare;
mod item;
mod pob;

pub use character::{Resistance, Resistances};
pub use compare::{report, Baseline, Kind, Line, Report, Verdict};
pub use item::{parse_item, Item, SLOTS};
pub use pob::{parse_build, Build};
