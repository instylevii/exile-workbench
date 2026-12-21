//! Item parsing and comparison rules. Pure functions: no UI, OS or file access.

mod character;
mod code;
mod compare;
mod item;
mod pob;
mod weapon;

pub use character::{Resistance, Resistances};
pub use code::{decode_code, pobbin_address};
pub use compare::{report, Kind, Line, Report, Verdict};
pub use item::{parse_item, Item, SLOTS};
pub use pob::{parse_build, Build};
