use crate::{market, mods};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

/// Every slot that can be compared and saved. Each is stored as `notes/gear/<slot>.txt` in the data folder.
pub const SLOTS: [&str; 10] = [
    "weapon-1",
    "weapon-2",
    "helmet",
    "body-armour",
    "gloves",
    "boots",
    "belt",
    "amulet",
    "ring-1",
    "ring-2",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    #[default]
    Normal,
    Magic,
    Rare,
    Unique,
}

impl Rarity {
    /// From the word after "Rarity:", which builds write in capitals.
    pub(crate) fn read(word: &str) -> Self {
        match word.to_lowercase().as_str() {
            "magic" => Self::Magic,
            "rare" => Self::Rare,
            "unique" => Self::Unique,
            _ => Self::Normal,
        }
    }
}

/// Where a modifier comes from, in the order the game lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Rune,
    Enchant,
    Implicit,
    Prefix,
    Suffix,
    /// On a unique item. These have no tiers.
    Unique,
    /// Plain copies from the game don't say.
    #[default]
    Other,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Modifier {
    pub text: String,
    /// The text with what each number could have rolled, like the game shows it:
    /// "+43(40-59) to maximum Life". Only there when that is known.
    pub ranged: Option<String>,
    pub kind: Kind,
    pub fractured: bool,
    /// Lines with the same number here are one modifier.
    pub part: Option<usize>,
    /// 1 is the best.
    pub tier: Option<usize>,
    /// How many tiers there are for this type of item, when known.
    pub tiers: Option<usize>,
}

/// What only a price check uses.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub level: f64,
    pub quality: f64,
    pub sockets: usize,
    /// The part of the DPS that quality improves.
    pub physical_dps: f64,
    /// Lines such as "Corrupted".
    pub marks: Vec<&'static str>,
    /// The game calls its rarity "Currency".
    pub currency: bool,
    pub stack: u32,
    pub gem_level: Option<u32>,
}

/// Lines the game adds for what was done to an item.
pub(crate) const MARKS: [&str; 4] = ["Corrupted", "Twice Corrupted", "Mirrored", "Sanctified"];

#[derive(Debug, Clone)]
pub struct Item {
    /// What the game calls this kind of item, such as "Rings". Empty in builds.
    pub class: String,
    /// Its own name if it has one, then its type: "Brood Loop, Ruby Ring".
    pub name: String,
    pub rarity: Rarity,
    /// Slots this item can go in. Empty for waystones, trial keys, currency and so on.
    pub slots: Vec<&'static str>,
    /// Scored stats, in the order they were found.
    pub stats: Vec<(String, f64)>,
    /// What belongs to the item itself, such as its quality, armour or DPS. Only for showing.
    pub properties: Vec<(String, String)>,
    pub mods: Vec<Modifier>,
    /// Modifiers that are shown but not scored.
    pub other: Vec<String>,
    pub unidentified: bool,
    /// The DPS wasn't read from the game: it is worked out, or missing if that wasn't possible.
    pub estimated: bool,
    pub extras: Extras,
}

impl Item {
    /// Lists its sockets after its other properties. They must all be there already.
    pub(crate) fn show_sockets(&mut self) {
        if self.extras.sockets > 0 {
            let sockets = self.extras.sockets.to_string();
            self.properties.push(("Sockets".into(), sockets));
        }
    }

    /// Fills in missing tiers from another copy of the same item.
    pub fn copy_tiers(&mut self, from: &Item) {
        for m in self.mods.iter_mut().filter(|m| m.tier.is_none()) {
            let same = |o: &&Modifier| o.text.eq_ignore_ascii_case(&m.text);
            if let Some(other) = from.mods.iter().find(same) {
                *m = Modifier {
                    text: std::mem::take(&mut m.text),
                    ..other.clone()
                };
            }
        }
        self.sort_mods();
    }

    /// Puts the modifiers in the game's order: by kind, fractured ones first, and the lines
    /// of each one together.
    pub(crate) fn sort_mods(&mut self) {
        let parts: Vec<_> = self.mods.iter().map(|m| m.part).collect();
        let mut keyed: Vec<_> = std::mem::take(&mut self.mods)
            .into_iter()
            .enumerate()
            .map(|(i, m)| {
                let first = m.part.and_then(|_| parts.iter().position(|p| *p == m.part));
                ((m.kind, !m.fractured, first.unwrap_or(i)), m)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        self.mods = keyed.into_iter().map(|(_, m)| m).collect();
    }

    pub fn stat(&self, name: &str) -> Option<f64> {
        self.stats.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    pub(crate) fn add(&mut self, name: &str, value: f64) {
        match self.stats.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v += value,
            None => self.stats.push((name.to_string(), value)),
        }
    }
}

macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
    };
}

re!(SEPARATOR, r"^-{4,}$");
re!(
    DEFENCE,
    r"^(Armour|Evasion Rating|Evasion|Energy Shield):\s*([\d,]+)"
);
re!(ATTACK_SPEED, r"^Attacks per Second:\s*([\d.]+)");
re!(
    DAMAGE,
    r"^(Physical|Fire|Cold|Lightning|Chaos|Elemental) Damage:"
);
re!(RANGE, r"(\d+)-(\d+)");
// Advanced copy shows roll ranges: "+38(30-40) to maximum Life".
re!(ROLL_RANGE, r"(\d)\([\d.,\s-]+\)");
// Advanced copy starts each modifier with a line like: { Prefix Modifier "Hale" (Tier: 3) }
re!(TIER, r"\(Tier: (\d+)\)");
// Trailing markers such as "(implicit)" or "(rune)".
re!(MARKER, r"(\s*\([a-z ]+\))+$");
re!(RESISTANCE, r"^([+-]\d+)% to (.+?) Resistances?$");
re!(
    ATTRIBUTE,
    r"^([+-]\d+) to (Strength|Dexterity|Intelligence|all Attributes)(?: and (Strength|Dexterity|Intelligence))?$"
);
re!(
    FLAT,
    r"^([+-]\d+) to (maximum Life|maximum Energy Shield|maximum Mana|Spirit|Armour|Evasion Rating)$"
);
re!(MOVE_SPEED, r"^(\d+)% (increased|reduced) Movement Speed$");
re!(
    WEAPON,
    r"Sword|Axe|Mace|Spear|Flail|Dagger|Claw|Staff|Stave|Staves|Quartersta|Bow|Wand|Sceptre|Talisman"
);

fn slots_for(class: &str) -> Vec<&'static str> {
    match class {
        "Ring" | "Rings" => vec!["ring-1", "ring-2"],
        "Amulet" | "Amulets" => vec!["amulet"],
        "Belt" | "Belts" => vec!["belt"],
        "Helmet" | "Helmets" => vec!["helmet"],
        "Gloves" => vec!["gloves"],
        "Boots" => vec!["boots"],
        "Body Armour" | "Body Armours" => vec!["body-armour"],
        "Shield" | "Shields" | "Tower Shields" | "Crest Shields" | "Targes" | "Buckler"
        | "Bucklers" | "Foci" | "Focus" | "Quiver" | "Quivers" => vec!["weapon-2"],
        c if WEAPON.is_match(c) => vec!["weapon-1", "weapon-2"],
        _ => vec![],
    }
}

pub(crate) fn number(text: &str) -> f64 {
    text.replace(',', "").parse().unwrap_or(0.0)
}

/// Parses text copied from the game with Ctrl+C. Returns `None` if it isn't an item.
pub fn parse_item(text: &str) -> Option<Item> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if !text.starts_with("Item Class:") {
        return None;
    }

    let mut sections: Vec<Vec<&str>> = vec![vec![]];
    for line in text.lines().map(str::trim) {
        if SEPARATOR.is_match(line) {
            sections.push(vec![]);
        } else if !line.is_empty() {
            sections.last_mut().unwrap().push(line);
        }
    }

    let field = |name: &str| {
        sections[0]
            .iter()
            .find_map(|l| l.strip_prefix(name))
            .unwrap_or("")
            .trim()
    };
    let class = field("Item Class:");
    let rarity = Rarity::read(field("Rarity:"));
    let unique = rarity == Rarity::Unique;
    let names: Vec<&str> = sections[0]
        .iter()
        .filter(|l| !l.starts_with("Item Class:") && !l.starts_with("Rarity:"))
        .copied()
        .collect();

    let mut item = Item {
        class: class.to_string(),
        name: names.join(", "),
        rarity,
        slots: slots_for(class),
        stats: vec![],
        properties: vec![],
        mods: vec![],
        other: vec![],
        unidentified: text.lines().any(|l| l.trim().starts_with("Unidentified")),
        estimated: false,
        extras: Extras {
            currency: field("Rarity:") == "Currency",
            ..Extras::default()
        },
    };

    let mut local_defences: Vec<String> = vec![];
    let (mut speed, mut hit, mut physical) = (0.0, 0.0, 0.0);
    let mut past_item_level = false;

    for (i, section) in sections.iter().enumerate().skip(1) {
        for line in section {
            item.extras
                .marks
                .extend(MARKS.iter().filter(|mark| *mark == line));
            if let Some((name, value)) = line.split_once(": ") {
                let value = value.replace(" (augmented)", "");
                match name {
                    "Item Level" => item.extras.level = number(&value),
                    "Stack Size" => item.extras.stack = market::stack(&value),
                    "Level" if !past_item_level => {
                        item.extras.gem_level = item.extras.gem_level.or(value.parse().ok());
                    }
                    "Sockets" => item.extras.sockets = value.matches('S').count(),
                    n if n.starts_with("Quality") && !past_item_level => {
                        item.extras.quality = number(value.trim_matches(['+', '%']));
                    }
                    _ => {}
                }
                if name == "Item Level" {
                    item.properties.insert(0, (name.to_string(), value));
                } else if name.starts_with("Quality") && !past_item_level {
                    item.properties.push((name.to_string(), value));
                }
            }
        }
        if section.iter().any(|l| l.starts_with("Item Level:")) {
            past_item_level = true;
            continue;
        }
        if !past_item_level {
            for line in section {
                if let Some(c) = DEFENCE.captures(line) {
                    let name = c[1].replace(" Rating", "");
                    item.add(&name, number(&c[2]));
                    local_defences.push(name);
                } else if let Some(c) = ATTACK_SPEED.captures(line) {
                    speed = number(&c[1]);
                } else if DAMAGE.is_match(line) {
                    for c in RANGE.captures_iter(&line.replace(',', "")) {
                        let average = (number(&c[1]) + number(&c[2])) / 2.0;
                        hit += average;
                        if line.starts_with("Physical") {
                            physical += average;
                        }
                    }
                }
            }
            continue;
        }
        // The last section of a unique is usually flavour text.
        let has_digit = section
            .iter()
            .any(|l| l.chars().any(|c| c.is_ascii_digit()));
        if unique && i == sections.len() - 1 && !has_digit {
            continue;
        }
        let mut header = Modifier::default();
        for line in section {
            if line.starts_with('{') {
                header = read_header(line);
                header.part = Some(HEADER_PART + item.mods.len());
                continue;
            }
            // Which modifiers are fractured is said on each one.
            let skipped = ["Note:", "Unidentified", "Fractured Item"];
            if skipped.iter().any(|start| line.starts_with(start)) || MARKS.contains(line) {
                continue;
            }
            let line = line.trim_end_matches(" — Unscalable Value");
            let full = MARKER.replace(line, "").into_owned();
            let line = ROLL_RANGE.replace_all(line, "$1");
            let text = MARKER.replace(&line, "").into_owned();
            let kind = match header.kind {
                Kind::Other => marked_kind(&line[text.len()..]),
                kind => kind,
            };
            let fractured = header.fractured || line[text.len()..].contains("(fractured)");
            item.mods.push(Modifier {
                ranged: (full != text).then_some(full),
                text,
                fractured,
                kind: if unique && kind > Kind::Implicit {
                    Kind::Unique
                } else {
                    kind
                },
                ..header.clone()
            });
        }
    }

    if speed > 0.0 && hit > 0.0 {
        item.add("DPS", (hit * speed * 10.0).round() / 10.0);
        item.extras.physical_dps = physical * speed;
    }
    // Catalysts change what a modifier shows, so its number wouldn't give its tier.
    let catalyst = text.lines().any(|l| l.starts_with("Quality ("));
    if matches!(rarity, Rarity::Rare | Rarity::Magic) && !catalyst {
        mods::add_rolled_tiers(&item.name, &mut item.mods);
    }
    score_mods(&mut item, &local_defences);
    item.show_sockets();
    item.sort_mods();
    Some(item)
}

/// Keeps `Modifier::part` from headers apart from the ones `mods.rs` gives.
const HEADER_PART: usize = 1 << 20;

fn read_header(line: &str) -> Modifier {
    let kinds = [
        ("Prefix", Kind::Prefix),
        ("Suffix", Kind::Suffix),
        ("Implicit", Kind::Implicit),
    ];
    // Leaves out the modifier's own name, which could contain anything.
    let start = line.split('"').next().unwrap_or(line);
    Modifier {
        kind: kinds
            .iter()
            .find(|(name, _)| start.contains(name))
            .map_or(Kind::Other, |(_, kind)| *kind),
        fractured: start.contains("Fractured"),
        tier: TIER.captures(line).and_then(|c| c[1].parse().ok()),
        ..Modifier::default()
    }
}

/// What the markers at the end of a line say about it.
fn marked_kind(markers: &str) -> Kind {
    if markers.contains("(rune)") {
        Kind::Rune
    } else if markers.contains("(enchant)") {
        Kind::Enchant
    } else if markers.contains("(implicit)") {
        Kind::Implicit
    } else {
        Kind::Other
    }
}

/// Adds each modifier to the scored stats, or to `other` if it isn't one we score.
/// The item's own stats must be there already.
pub(crate) fn score_mods(item: &mut Item, local_defences: &[String]) {
    let own = item.stats.iter().map(|(n, v)| (n.clone(), v.to_string()));
    item.properties.extend(own);
    let texts: Vec<String> = item.mods.iter().map(|m| m.text.clone()).collect();
    for text in texts {
        if !score_mod(item, &text, local_defences) {
            item.other.push(text);
        }
    }
}

/// Adds a modifier to the scored stats. Returns false if it isn't one we score.
fn score_mod(item: &mut Item, text: &str, local_defences: &[String]) -> bool {
    if let Some(c) = RESISTANCE.captures(text) {
        let kinds = &c[2];
        if kinds.to_lowercase().contains("maximum") {
            return false;
        }
        let all = kinds.contains("all Elemental");
        let mut found = false;
        for kind in ["Fire", "Cold", "Lightning", "Chaos"] {
            if kinds.contains(kind) || (all && kind != "Chaos") {
                item.add(&format!("{kind} res"), number(&c[1]));
                found = true;
            }
        }
        return found;
    }
    if let Some(c) = ATTRIBUTE.captures(text) {
        let value = number(&c[1]);
        if &c[2] == "all Attributes" {
            for name in ["Strength", "Dexterity", "Intelligence"] {
                item.add(name, value);
            }
        } else {
            item.add(&c[2], value);
            if let Some(second) = c.get(3) {
                item.add(second.as_str(), value);
            }
        }
        return true;
    }
    if let Some(c) = FLAT.captures(text) {
        let name = c[2].replace("maximum ", "").replace(" Rating", "");
        // On armour pieces this is already part of the item's own total.
        if !local_defences.contains(&name) {
            item.add(&name, number(&c[1]));
        }
        return true;
    }
    if let Some(c) = MOVE_SPEED.captures(text) {
        let sign = if &c[2] == "reduced" { -1.0 } else { 1.0 };
        item.add("Movement speed", sign * number(&c[1]));
        return true;
    }
    false
}
