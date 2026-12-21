use regex::Regex;
use std::sync::LazyLock;

/// Every gear slot. Each is stored as `notes/gear/<slot>.txt` in the data folder.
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

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    /// Slots this item can go in. Empty for waystones, trial keys, currency and so on.
    pub slots: Vec<&'static str>,
    /// Scored stats, in the order they were found.
    pub stats: Vec<(String, f64)>,
    /// Modifiers that are shown but not scored.
    pub other: Vec<String>,
    pub unidentified: bool,
    /// The DPS wasn't read from the game: it is worked out, or missing if that wasn't possible.
    pub estimated: bool,
}

impl Item {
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
        "Shield" | "Shields" | "Buckler" | "Bucklers" | "Foci" | "Focus" | "Quiver" | "Quivers" => {
            vec!["weapon-2"]
        }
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
    let unique = field("Rarity:") == "Unique";
    let names: Vec<&str> = sections[0]
        .iter()
        .filter(|l| !l.starts_with("Item Class:") && !l.starts_with("Rarity:"))
        .copied()
        .collect();

    let mut item = Item {
        name: names.join(", "),
        slots: slots_for(class),
        stats: vec![],
        other: vec![],
        unidentified: text.lines().any(|l| l.trim() == "Unidentified"),
        estimated: false,
    };

    let mut local_defences: Vec<String> = vec![];
    let (mut speed, mut hit) = (0.0, 0.0);
    let mut mods: Vec<String> = vec![];
    let mut past_item_level = false;

    for (i, section) in sections.iter().enumerate().skip(1) {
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
                        hit += (number(&c[1]) + number(&c[2])) / 2.0;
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
        for line in section {
            if line.starts_with('{')
                || line.starts_with("Note:")
                || matches!(*line, "Corrupted" | "Mirrored" | "Unidentified")
            {
                continue;
            }
            let line = ROLL_RANGE.replace_all(line, "$1");
            mods.push(MARKER.replace(&line, "").into_owned());
        }
    }

    if speed > 0.0 && hit > 0.0 {
        item.add("DPS", (hit * speed * 10.0).round() / 10.0);
    }
    score_mods(&mut item, mods, &local_defences);
    Some(item)
}

/// Adds each modifier to the scored stats, or to `other` if it isn't one we score.
pub(crate) fn score_mods(item: &mut Item, mods: Vec<String>, local_defences: &[String]) {
    for text in mods {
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
