//! Finds items with one going price, such as currency and uniques, in poe.ninja's lists.

use crate::item::{number, Item, Rarity};
use crate::trade::Search;
use serde::Serialize;

const UNIQUES: [&str; 6] = [
    "UniqueWeapons",
    "UniqueArmours",
    "UniqueAccessories",
    "UniqueJewels",
    "UniqueFlasks",
    "UniqueCharms",
];
const CURRENCY: [&str; 14] = [
    "Currency",
    "Fragments",
    "Essences",
    "Runes",
    "SoulCores",
    "Idols",
    "Ritual",
    "Expedition",
    "Abyss",
    "Breach",
    "Delirium",
    "Verisium",
    "UncutGems",
    "LineageSupportGems",
];
/// Words in a name that say which list it is in.
const HINTS: [(&str, &str); 9] = [
    ("Essence of", "Essences"),
    ("Soul Core", "SoulCores"),
    ("Idol", "Idols"),
    ("Omen of", "Ritual"),
    ("Catalyst", "Breach"),
    ("Liquid", "Delirium"),
    ("Alloy", "Verisium"),
    ("Uncut", "UncutGems"),
    ("Rune", "Runes"),
];

/// How to find an item's going price.
#[derive(Debug, Clone, Serialize)]
pub struct Market {
    pub unique: bool,
    /// How many there are in the stack.
    pub count: u32,
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    pub base: Option<String>,
    /// The lists it could be in, the most likely first.
    #[serde(skip)]
    pub lists: Vec<&'static str>,
}

fn starting_with(first: Option<&'static str>, all: &[&'static str]) -> Vec<&'static str> {
    let rest = all.iter().copied().filter(|l| Some(*l) != first);
    first.into_iter().chain(rest).collect()
}

impl Market {
    /// `searchable` is whether the trade site can be searched for items like it.
    pub(crate) fn new(item: &Item, searchable: bool) -> Option<Self> {
        if item.rarity == Rarity::Unique {
            let (name, base) = item.name.split_once(", ")?; // unidentified ones have no name
            let class = item.class.as_str();
            let list = match class {
                "Rings" | "Amulets" | "Belts" => "UniqueAccessories",
                "Jewels" => "UniqueJewels",
                _ if class.contains("Flask") => "UniqueFlasks",
                _ if class.contains("Charm") => "UniqueCharms",
                _ if item.slots.contains(&"weapon-1") => "UniqueWeapons",
                _ => "UniqueArmours",
            };
            return Some(Self {
                unique: true,
                count: 1,
                name: name.into(),
                base: Some(base.into()),
                lists: starting_with(Some(list), &UNIQUES),
            });
        }
        if searchable || !item.slots.is_empty() || item.name.is_empty() {
            return None;
        }
        // Uncut gems have a price for each level.
        let name = match item.extras.gem_level {
            Some(level) if !item.name.contains("(Level") && item.name.starts_with("Uncut") => {
                format!("{} (Level {level})", item.name)
            }
            _ => item.name.clone(),
        };
        let hint = HINTS.iter().find(|(word, _)| name.contains(word));
        Some(Self {
            unique: false,
            count: item.extras.stack.max(1),
            name,
            base: None,
            lists: starting_with(hint.map(|(_, list)| *list), &CURRENCY),
        })
    }

    pub fn of(item: &Item) -> Option<Self> {
        Self::new(item, Search::new(item).is_some())
    }

    /// Whether a listed name, and type for a unique, is this item.
    pub fn is(&self, name: &str, base: Option<&str>) -> bool {
        name.eq_ignore_ascii_case(&self.name) && (!self.unique || base == self.base.as_deref())
    }
}

/// "5/20" or "1,234/5,000".
pub(crate) fn stack(text: &str) -> u32 {
    number(text.split('/').next().unwrap_or_default().trim()) as u32
}

#[cfg(test)]
mod tests {
    use crate::item::parse_item;

    fn market(text: &str) -> Option<super::Market> {
        let item = parse_item(text).unwrap();
        super::Market::of(&item)
    }

    #[test]
    fn finds_currency_and_its_stack() {
        let orb = market("Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 1,205/20\n--------\nAugments a Rare item with a new random modifier").unwrap();
        assert_eq!(
            (orb.count, orb.lists[0], orb.lists.len()),
            (1205, "Currency", 14)
        );
        assert!(orb.is("Exalted Orb", None) && !orb.is("Greater Exalted Orb", None));
        let essence = market("Item Class: Stackable Currency\nRarity: Currency\nPerfect Essence of Sorcery\n--------\nStack Size: 1/10").unwrap();
        assert_eq!((essence.lists[0], essence.lists.len()), ("Essences", 14));
    }

    #[test]
    fn currency_named_like_gear_is_not_searched_for() {
        let named = "Item Class: Stackable Currency\nRarity: Currency\nTest Sapphire Ring Orb\n--------\nStack Size: 1/10";
        assert!(!market(named).unwrap().unique);
    }

    #[test]
    fn finds_uniques_by_name_and_type() {
        let bow = market("Item Class: Bows\nRarity: Unique\nDoomfletch\nRuneforged Composite Bow\n--------\nItem Level: 80").unwrap();
        assert_eq!(bow.lists[0], "UniqueWeapons");
        assert!(bow.is("Doomfletch", Some("Runeforged Composite Bow")));
        assert!(!bow.is("Doomfletch", Some("Composite Bow")));
        let ring = "Item Class: Rings\nRarity: Rare\nTest Loop\nSapphire Ring\n--------\nItem Level: 80\n--------\n+80 to maximum Life";
        assert!(market(ring).is_none(), "rares have no going price");
    }
}
