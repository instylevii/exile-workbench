//! Reads a build saved by Path of Building 2: equipped gear and resistance totals.

use crate::character::{Resistance, Resistances};
use crate::item::{number, score_mods, Extras, Item, Kind, Modifier, Rarity, MARKS};
use crate::{mods, weapon};
use regex::{Captures, Regex};
use roxmltree::{Document, Node};
use std::sync::LazyLock;

#[derive(Debug, Clone)]
pub struct Build {
    pub level: String,
    /// The ascendancy, or the class when there isn't one yet.
    pub class: String,
    pub resistances: Resistances,
    /// Equipped items by slot. Weapon DPS is estimated, because builds don't include it.
    pub gear: Vec<(&'static str, Item)>,
}

impl Build {
    pub fn item(&self, slot: &str) -> Option<&Item> {
        self.gear.iter().find(|(s, _)| *s == slot).map(|(_, i)| i)
    }

    /// Swaps in an item equipped since the build was made, and updates the resistances.
    pub fn equip(&mut self, slot: &'static str, item: Item) {
        self.change_resistances(slot, Some(&item));
        match self.gear.iter_mut().find(|(s, _)| *s == slot) {
            Some((_, old)) => *old = item,
            None => self.gear.push((slot, item)),
        }
    }

    /// Takes off the item in a slot, and updates the resistances.
    pub fn remove(&mut self, slot: &str) {
        self.change_resistances(slot, None);
        self.gear.retain(|(s, _)| *s != slot);
    }

    fn change_resistances(&mut self, slot: &str, new: Option<&Item>) {
        for kind in ["Fire", "Cold", "Lightning", "Chaos"] {
            let stat = format!("{kind} res");
            let of = |item: Option<&Item>| item.and_then(|i| i.stat(&stat)).unwrap_or(0.0);
            let change = of(new) - of(self.item(slot));
            self.resistances.change(kind, change);
        }
    }
}

/// PoB2's slot names and ours. Weapon swaps and jewels are left out. Flasks and charms are
/// only for showing: they aren't in `SLOTS`.
const POB_SLOTS: [(&str, &str); 18] = [
    ("Weapon 1", "weapon-1"),
    ("Weapon 2", "weapon-2"),
    ("Helmet", "helmet"),
    ("Body Armour", "body-armour"),
    ("Gloves", "gloves"),
    ("Boots", "boots"),
    ("Belt", "belt"),
    ("Amulet", "amulet"),
    ("Ring 1", "ring-1"),
    ("Ring 2", "ring-2"),
    ("Flask 1", "flask-1"),
    ("Flask 2", "flask-2"),
    ("Charm 1", "charm-1"),
    ("Charm 2", "charm-2"),
    ("Charm 3", "charm-3"),
    ("Charm 4", "charm-4"),
    ("Charm 5", "charm-5"),
    ("Charm 6", "charm-6"),
];

/// Each catalyst strengthens modifiers with these tags. From PoB2's Item.lua.
const CATALYSTS: [(&str, &[&str]); 13] = [
    ("Flesh", &["life"]),
    ("Neural", &["mana"]),
    (
        "Carapace",
        &["defences", "armour", "evasion", "energy_shield"],
    ),
    ("Uul-Netol's", &["physical"]),
    ("Xoph's", &["fire"]),
    ("Tul's", &["cold"]),
    ("Esh's", &["lightning"]),
    ("Chayula's", &["chaos"]),
    ("Reaver", &["attack"]),
    ("Sibilant", &["caster"]),
    ("Skittering", &["speed"]),
    ("Adaptive", &["attribute"]),
    ("Necrotic", &["minion"]),
];

static FLAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{([^}]*)\}").unwrap());
static ROLL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)").unwrap());
static LEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([+-]?)(\d+)").unwrap());

pub fn parse_build(xml: &str) -> Result<Build, String> {
    let doc = Document::parse(xml.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("That build file couldn't be read: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() == "PathOfBuilding" {
        return Err("That build is for Path of Exile 1.".into());
    }
    if root.tag_name().name() != "PathOfBuilding2" {
        return Err("That isn't a Path of Building 2 build.".into());
    }
    let build = child(root, "Build").ok_or("The build file has no Build section.")?;
    let items = child(root, "Items").ok_or("The build file has no Items section.")?;

    let class = match build.attribute("ascendClassName") {
        Some(name) if !name.is_empty() && name != "None" => name,
        _ => build.attribute("className").unwrap_or("Unknown class"),
    };

    let active = items.attribute("activeItemSet").unwrap_or("1");
    let sets = || items.children().filter(|n| n.has_tag_name("ItemSet"));
    let set = sets()
        .find(|s| s.attribute("id") == Some(active))
        .or_else(|| sets().next())
        .unwrap_or(items);

    let mut gear = vec![];
    for (pob_slot, slot) in POB_SLOTS {
        let id = set
            .children()
            .find(|n| n.has_tag_name("Slot") && n.attribute("name") == Some(pob_slot))
            .and_then(|n| n.attribute("itemId"))
            .filter(|id| *id != "0");
        let item = items
            .children()
            .find(|n| n.has_tag_name("Item") && id.is_some() && n.attribute("id") == id);
        if let Some(node) = item {
            let text: String = node
                .children()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect();
            gear.push((slot, parse_pob_item(&text, slot)));
        }
    }

    Ok(Build {
        level: build.attribute("level").unwrap_or("?").to_string(),
        class: class.to_string(),
        resistances: Resistances {
            fire: total(build, "Fire"),
            cold: total(build, "Cold"),
            lightning: total(build, "Lightning"),
            chaos: total(build, "Chaos"),
        },
        gear,
    })
}

fn child<'a, 'd>(node: Node<'a, 'd>, name: &str) -> Option<Node<'a, 'd>> {
    node.children().find(|n| n.has_tag_name(name))
}

/// The resistance before the cap: what is shown plus what is over the cap.
fn total(build: Node, element: &str) -> Resistance {
    let stat = |name: String| {
        build
            .children()
            .find(|n| n.has_tag_name("PlayerStat") && n.attribute("stat") == Some(name.as_str()))
            .and_then(|n| n.attribute("value"))
            .and_then(|v| v.parse::<f64>().ok())
    };
    match stat(format!("{element}Resist")) {
        Some(shown) => {
            Resistance::Total(shown + stat(format!("{element}ResistOverCap")).unwrap_or(0.0))
        }
        None => Resistance::Unknown,
    }
}

fn parse_pob_item(text: &str, slot: &'static str) -> Item {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let field = |name: &str| {
        lines
            .iter()
            .find_map(|l| l.strip_prefix(name))
            .map(str::trim)
    };
    let rarity = Rarity::read(field("Rarity:").unwrap_or_default());
    let titled = matches!(rarity, Rarity::Rare | Rarity::Unique);
    let mods_start = lines
        .iter()
        .position(|l| l.starts_with("Implicits:"))
        .map_or(lines.len(), |i| i + 1);

    let mut item = Item {
        class: String::new(),
        name: lines
            .iter()
            .skip(1)
            .take(if titled { 2 } else { 1 })
            .copied()
            .collect::<Vec<_>>()
            .join(", "),
        rarity,
        slots: vec![slot],
        stats: vec![],
        properties: vec![],
        mods: vec![],
        other: vec![],
        unidentified: false,
        estimated: false,
        extras: Extras {
            sockets: field("Sockets:").map_or(0, |s| s.matches('S').count()),
            ..Extras::default()
        },
    };

    let mut show = |name: String, value: Option<&str>, unit: (&str, &str)| {
        if let Some(value) = value.filter(|v| *v != "0") {
            let value = format!("{}{value}{}", unit.0, unit.1);
            item.properties.push((name, value));
        }
    };
    show("Item Level".into(), field("Item Level:"), ("", ""));
    show("Quality".into(), field("Quality:"), ("+", "%"));
    if let Some(catalyst) = field("Catalyst:") {
        let name = format!("Quality ({catalyst} Catalyst)");
        show(name, field("CatalystQuality:"), ("+", "%"));
    }

    let mut local_defences = vec![];
    for line in &lines[..mods_start] {
        for name in ["Armour", "Evasion", "Energy Shield"] {
            if let Some(value) = line.strip_prefix(name).and_then(|l| l.strip_prefix(": ")) {
                item.add(name, number(value));
                local_defences.push(name.to_string());
            }
        }
    }

    let catalyst = field("Catalyst:").and_then(|name| {
        let (_, tags) = CATALYSTS.iter().find(|(n, _)| *n == name)?;
        Some((*tags, field("CatalystQuality:").map_or(20.0, number)))
    });
    let variant = field("Selected Variant:");
    let implicits = field("Implicits:").map_or(0.0, number) as usize;
    let mut raw = vec![];
    for (i, line) in lines[mods_start..].iter().enumerate() {
        if let Some(mark) = MARKS.iter().find(|mark| *mark == line) {
            item.extras.marks.push(mark);
            continue;
        }
        if let Some((mut modifier, text)) = resolve(line, variant, catalyst) {
            if modifier.kind == Kind::Other && i < implicits {
                modifier.kind = Kind::Implicit;
            }
            if rarity == Rarity::Unique && modifier.kind > Kind::Implicit {
                modifier.kind = Kind::Unique;
            }
            item.mods.push(modifier);
            raw.push(text);
        }
    }
    let ids: Vec<&str> = lines[..mods_start]
        .iter()
        .filter_map(|l| l.strip_prefix("Prefix:").or(l.strip_prefix("Suffix:")))
        .map(|l| l.rsplit('}').next().unwrap_or(l).trim())
        .collect();
    if rarity != Rarity::Unique {
        mods::add_named_tiers(&item.name, &ids, &mut item.mods, &raw);
    }
    // Catalysts change what a modifier shows, so its number wouldn't give its tier.
    if matches!(rarity, Rarity::Rare | Rarity::Magic) && catalyst.is_none() {
        mods::add_rolled_tiers(&item.name, &mut item.mods);
    }
    if slot.starts_with("weapon") {
        let quality = field("Quality:").map_or(0.0, number);
        let texts: Vec<String> = item.mods.iter().map(|m| m.text.clone()).collect();
        if let Some(dps) = weapon::dps(&item.name, quality, &texts) {
            item.add("DPS", dps);
        }
        item.estimated = local_defences.is_empty(); // shields and foci have no damage
    }
    score_mods(&mut item, &local_defences);
    item.show_sockets();
    item.sort_mods();
    item
}

/// Turns "{tags:life}{range:0.5}+(60-80) to maximum Life" into "+70 to maximum Life".
/// Also gives the text without its flags. Returns `None` for lines that don't apply to the item.
fn resolve(
    line: &str,
    variant: Option<&str>,
    catalyst: Option<(&[&str], f64)>,
) -> Option<(Modifier, String)> {
    let mut rest = line;
    let mut rolls: Vec<f64> = vec![];
    let mut tags: Vec<&str> = vec![];
    let mut scalable = true;
    let mut kind = Kind::Other;
    let mut fractured = false;
    while let Some(c) = FLAG.captures(rest) {
        let whole = c.get(0).unwrap().end();
        let flag = c.get(1).unwrap().as_str();
        match flag.split_once(':') {
            Some(("range", v)) => rolls = v.split(',').filter_map(|r| r.parse().ok()).collect(),
            Some(("tags", v)) => tags = v.split(',').collect(),
            Some(("variant", v)) if !v.split(',').any(|v| Some(v) == variant) => return None,
            None if flag == "disabled" => return None,
            None if flag == "unscalable" => scalable = false,
            None if flag == "prefix" => kind = Kind::Prefix,
            None if flag == "suffix" => kind = Kind::Suffix,
            None if flag == "fractured" => fractured = true,
            None if flag == "rune" => kind = Kind::Rune,
            None if flag == "enchant" && kind != Kind::Rune => kind = Kind::Enchant,
            _ => {}
        }
        rest = &rest[whole..];
    }

    let mut index = 0;
    let text = ROLL.replace_all(rest, |c: &Captures| {
        let (min, max) = (number(&c[1]), number(&c[2]));
        let roll = rolls.get(index).or(rolls.first()).copied().unwrap_or(0.5);
        index += 1;
        // Keep as many decimals as the range itself shows.
        let decimals = [&c[1], &c[2]].map(|n| n.split_once('.').map_or(0, |(_, d)| d.len()));
        let scale = 10f64.powi(decimals[0].max(decimals[1]) as i32);
        (((min + roll * (max - min)) * scale).round() / scale).to_string()
    });
    let text = text.replace("+-", "-");

    let mut ranges = rest.to_string();
    let text = match catalyst {
        Some((wanted, quality)) if scalable && tags.iter().any(|t| wanted.contains(t)) => {
            // The small nudge stops 110 / 100 style rounding errors from losing a point.
            let scale = |n: &str| (number(n) * (100.0 + quality) / 100.0 + 1e-9).floor();
            let scaled =
                LEADING.replace(&text, |c: &Captures| format!("{}{}", &c[1], scale(&c[2])));
            if ranges.trim_start_matches(['+', '-']).starts_with('(') {
                let scaled = |c: &Captures| format!("({}-{})", scale(&c[1]), scale(&c[2]));
                ranges = ROLL.replace(&ranges, scaled).into_owned();
            }
            scaled.into_owned()
        }
        _ => text,
    };
    let modifier = Modifier {
        ranged: mods::with_ranges(&text, &ranges),
        text,
        kind,
        fractured,
        ..Modifier::default()
    };
    Some((modifier, rest.to_string()))
}
