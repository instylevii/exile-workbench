//! Reads the items in the trade site's listings, to show them like a copied one.

use crate::item::{Kind, Modifier, Rarity};
use regex::{Captures, Regex};
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

/// "[ItemRarity|Rarity of Items]" shows as "Rarity of Items", and "[Cold]" as "Cold".
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[(?:[^\[\]|]*\|)?([^\[\]|]*)\]").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").unwrap());

#[derive(Debug, Clone, Default, Serialize)]
pub struct Listed {
    /// Its own name if it has one, then its type.
    pub name: String,
    pub rarity: Rarity,
    pub properties: Vec<(String, String)>,
    pub mods: Vec<Modifier>,
    /// What was done to it, such as "Corrupted".
    pub marks: Vec<&'static str>,
}

fn plain(text: &str) -> String {
    LINK.replace_all(text, "$1").replace('\n', " ")
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

fn modifier(entry: &Value, kind: Kind) -> Modifier {
    let written = entry.as_str().unwrap_or_else(|| text(entry, "description"));
    let written = plain(written);
    let mut modifier = Modifier {
        kind,
        fractured: text(entry, "domain") == "fractured",
        ..Modifier::default()
    };
    // Several modifiers added together have no tier of their own.
    if let [only] = list(&entry["mods"]) {
        let tier = text(only, "tier");
        if kind == Kind::Other {
            modifier.kind = match tier.chars().next() {
                Some('P') => Kind::Prefix,
                Some('S') => Kind::Suffix,
                _ => kind,
            };
            modifier.tier = tier.get(1..).and_then(|t| t.parse().ok());
        }
        let ranges = list(&only["magnitudes"]);
        if !ranges.is_empty() && NUMBER.find_iter(&written).count() == ranges.len() {
            let mut ranges = ranges.iter();
            let ranged = NUMBER.replace_all(&written, |c: &Captures| {
                let range = ranges.next().unwrap();
                let (min, max) = (text(range, "min"), text(range, "max"));
                format!("{}({min}-{max})", &c[0])
            });
            modifier.ranged = Some(ranged.into_owned());
        }
    }
    modifier.text = written;
    modifier
}

/// Anything missing or unknown is left out.
pub fn listed_item(item: &Value) -> Listed {
    let rarity = Rarity::read(text(item, "rarity"));
    let mut properties = vec![];
    if let Some(level) = item["ilvl"].as_u64().filter(|level| *level > 0) {
        properties.push(("Item Level".to_string(), level.to_string()));
    }
    for property in list(&item["properties"]) {
        let name = plain(text(property, "name")).replace(" Rating", "");
        let known = ["Quality", "Armour", "Evasion", "Energy Shield"];
        if let Some(value) = property["values"][0][0].as_str() {
            if known.iter().any(|k| name.starts_with(k)) {
                properties.push((name, value.to_string()));
            }
        }
    }
    if let Some(dps) = item["extended"]["dps"].as_f64().filter(|dps| *dps > 0.0) {
        // The site shows what it would be with 20% quality.
        properties.push(("DPS".to_string(), dps.round().to_string()));
    }
    let sockets = list(&item["sockets"]).len();
    if sockets > 0 {
        properties.push(("Sockets".to_string(), sockets.to_string()));
    }

    let explicit = if rarity == Rarity::Unique {
        Kind::Unique
    } else {
        Kind::Other
    };
    let mut mods = vec![];
    for (group, kind) in [
        ("runeMods", Kind::Rune),
        ("enchantMods", Kind::Enchant),
        ("implicitMods", Kind::Implicit),
        ("fracturedMods", explicit),
        ("explicitMods", explicit),
        ("desecratedMods", explicit),
        ("craftedMods", explicit),
    ] {
        let found = list(&item[group]).iter().map(|entry| {
            let mut found = modifier(entry, kind);
            found.fractured |= group == "fracturedMods";
            found
        });
        mods.extend(found);
    }
    mods.sort_by_key(|m| (m.kind, !m.fractured));

    let marks = [
        ("corrupted", "Corrupted"),
        ("duplicated", "Mirrored"),
        ("mirrored", "Mirrored"),
        ("sanctified", "Sanctified"),
        ("desecrated", "Desecrated"),
    ];
    let marks = marks.iter().filter(|(field, _)| item[*field] == true);
    let names = [text(item, "name"), text(item, "typeLine")];
    let names: Vec<_> = names.iter().filter(|n| !n.is_empty()).copied().collect();
    Listed {
        name: names.join(", "),
        rarity,
        properties,
        mods,
        marks: marks.map(|(_, mark)| *mark).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_listed_item() {
        let item = json!({
            "name": "Storm Gyre", "typeLine": "Prismatic Ring", "rarity": "Rare", "ilvl": 53,
            "corrupted": true,
            "properties": [{ "name": "Ring", "values": [] }],
            "implicitMods": [{ "description": "+7% to all [ElementalDamage|Elemental] [Resistances]",
                "mods": [{ "magnitudes": [{ "min": "7", "max": "10" }] }] }],
            "explicitMods": [
                { "description": "13% increased [ItemRarity|Rarity of Items] found",
                  "mods": [{ "tier": "S2", "magnitudes": [{ "min": "11", "max": "14" }] }] },
                { "description": "Adds 3 to 6 [Cold] damage to [Attack|Attacks]",
                  "mods": [{ "tier": "P8", "magnitudes": [{ "min": "3", "max": "4" }, { "min": "5", "max": "8" }] }] },
            ],
        });
        let item = listed_item(&item);
        assert_eq!(item.name, "Storm Gyre, Prismatic Ring");
        assert_eq!(item.marks, ["Corrupted"]);
        assert_eq!(item.properties, [("Item Level".into(), "53".into())]);
        let mods: Vec<_> = item
            .mods
            .iter()
            .map(|m| (m.text.as_str(), m.tier))
            .collect();
        assert_eq!(
            mods,
            [
                ("+7% to all Elemental Resistances", None),
                ("Adds 3 to 6 Cold damage to Attacks", Some(8)),
                ("13% increased Rarity of Items found", Some(2)),
            ]
        );
        let ranged = item.mods[1].ranged.as_deref();
        assert_eq!(ranged, Some("Adds 3(3-4) to 6(5-8) Cold damage to Attacks"));
    }
}
