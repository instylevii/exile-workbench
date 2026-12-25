//! Finds items with one going price, such as currency and uniques, in poe.ninja's prices.

use crate::item::{number, Item, Rarity};
use crate::trade::Search;
use serde::Serialize;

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
}

impl Market {
    /// `searchable` is whether the trade site can be searched for items like it.
    pub(crate) fn new(item: &Item, searchable: bool) -> Option<Self> {
        if item.rarity == Rarity::Unique {
            let (name, base) = item.name.split_once(", ")?; // unidentified ones have no name
            return Some(Self {
                unique: true,
                count: 1,
                name: name.into(),
                base: Some(base.into()),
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
        Some(Self {
            unique: false,
            count: item.extras.stack.max(1),
            name,
            base: None,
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
        assert_eq!(orb.count, 1205);
        assert!(orb.is("Exalted Orb", None) && !orb.is("Greater Exalted Orb", None));
    }

    #[test]
    fn currency_named_like_gear_is_not_searched_for() {
        let named = "Item Class: Stackable Currency\nRarity: Currency\nTest Sapphire Ring Orb\n--------\nStack Size: 1/10";
        assert!(!market(named).unwrap().unique);
    }

    #[test]
    fn finds_uniques_by_name_and_type() {
        let bow = market("Item Class: Bows\nRarity: Unique\nDoomfletch\nRuneforged Composite Bow\n--------\nItem Level: 80").unwrap();
        assert!(bow.is("Doomfletch", Some("Runeforged Composite Bow")));
        assert!(!bow.is("Doomfletch", Some("Composite Bow")));
        let ring = "Item Class: Rings\nRarity: Rare\nTest Loop\nSapphire Ring\n--------\nItem Level: 80\n--------\n+80 to maximum Life";
        assert!(market(ring).is_none(), "rares have no going price");
    }
}
