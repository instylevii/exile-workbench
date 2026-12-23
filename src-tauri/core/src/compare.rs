use crate::character::{Resistance, Resistances};
use crate::item::{parse_item, Item, Modifier, Rarity};
use crate::market::Market;
use crate::trade::Search;
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

const ELEMENTAL_CAP: f64 = 75.0;
/// Estimated weapon damage has to differ by more than this to count.
const ESTIMATE_MARGIN: f64 = 0.03;

/// Ordered from worst to best, so the better of two slots can be picked with `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    NotScored,
    Unidentified,
    NothingToCompare,
    Skip,
    NoChange,
    Risky,
    Sidegrade,
    Upgrade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Good,
    Bad,
    Warn,
    Info,
    Muted,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub text: String,
    pub kind: Kind,
}

fn line(text: impl Into<String>, kind: Kind) -> Line {
    Line {
        text: text.into(),
        kind,
    }
}

/// One stat that would change.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub stat: String,
    /// How much, such as "+12%".
    pub amount: String,
    /// What the character's total would become, or why it doesn't count.
    pub note: String,
    pub kind: Kind,
}

/// The item against what is worn in one slot.
#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub slot: &'static str,
    pub name: String,
    pub rarity: Rarity,
    pub verdict: Verdict,
    /// Why it is risky, such as "Uncaps Fire Resistance".
    pub reasons: Vec<String>,
    pub changes: Vec<Change>,
    /// Modifiers on the worn item only, that have no effect on the verdict.
    pub lost: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub verdict: Verdict,
    pub name: String,
    pub rarity: Rarity,
    pub properties: Vec<(String, String)>,
    pub mods: Vec<Modifier>,
    /// What was done to it, such as "Corrupted".
    pub marks: Vec<&'static str>,
    pub slots: Vec<&'static str>,
    pub comparisons: Vec<Comparison>,
    pub lines: Vec<Line>,
    /// How to look for its price, if it can be searched for.
    pub search: Option<Search>,
    /// How to find its going price, if it is currency or a unique.
    pub market: Option<Market>,
    /// The copied text, so the item can be saved as equipped later.
    pub text: String,
}

static DANGER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)chaos|poison|penetrat|(reduced|less|-\d+%).*resistance").unwrap()
});

fn suffix(stat: &str) -> &'static str {
    if stat.ends_with(" res") || stat.ends_with("speed") {
        "%"
    } else {
        ""
    }
}

/// "Fire", "Fire and Cold" or "Fire, Cold and Lightning".
fn list(names: &[&str]) -> String {
    match names {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => names.concat(),
    }
}

/// What makes an item risky: the resistances it would lower too far.
fn reasons(lost: &[(&str, Resistance, f64)]) -> Vec<String> {
    let mut reasons = vec![];
    if let Some((_, total, diff)) = lost.iter().find(|(element, ..)| *element == "Chaos") {
        reasons.push(match total {
            Resistance::Total(t) => format!("Lowers Chaos Resistance to {}%", t + diff),
            _ => "Lowers Chaos Resistance".to_string(),
        });
    }
    let was_capped = |total: &Resistance| match total {
        Resistance::Total(t) if *t >= ELEMENTAL_CAP => "Uncaps",
        Resistance::Total(_) => "Lowers",
        _ => "May uncap",
    };
    for what in ["Uncaps", "May uncap", "Lowers"] {
        let elements: Vec<_> = lost
            .iter()
            .filter(|(element, total, _)| *element != "Chaos" && was_capped(total) == what)
            .map(|(element, ..)| *element)
            .collect();
        if !elements.is_empty() {
            reasons.push(format!("{what} {} Resistance", list(&elements)));
        }
    }
    reasons
}

fn compare(
    slot: &'static str,
    new: &Item,
    old: &Item,
    resistances: &Resistances,
) -> (Comparison, bool) {
    let mut changes = vec![];
    let (mut gains, mut losses, mut risks) = (0, 0, 0);
    let mut unknown_damage = false;
    let mut lost_resistances = vec![];

    let mut stats: Vec<&str> = vec![];
    for (name, _) in new.stats.iter().chain(&old.stats) {
        if !stats.contains(&name.as_str()) {
            stats.push(name);
        }
    }
    // Resistances first, chaos at the very top: they are what gets you killed.
    stats.sort_by_key(|s| match *s {
        "Chaos res" => 0,
        s if s.ends_with(" res") => 1,
        _ => 2,
    });

    for stat in stats {
        let diff = new.stat(stat).unwrap_or(0.0) - old.stat(stat).unwrap_or(0.0);
        let diff = (diff * 10.0).round() / 10.0;
        if diff == 0.0 {
            continue;
        }
        let mut amount = format!("{diff:+}{}", suffix(stat));
        let mut total_change = String::new();
        let mut note = "";
        let mut kind = if diff > 0.0 { Kind::Good } else { Kind::Bad };

        if stat == "DPS" && old.estimated {
            note = "estimated";
            match old.stat(stat) {
                Some(dps) if diff.abs() <= dps * ESTIMATE_MARGIN => {
                    (kind, note) = (Kind::Muted, "too close to call");
                }
                None => {
                    amount = diff.to_string();
                    (kind, note) = (Kind::Muted, "your weapon's isn't known");
                    unknown_damage = true;
                }
                _ => {}
            }
        }
        if let Some(element) = stat.strip_suffix(" res") {
            let total = resistances.get(element);
            if let Resistance::Total(t) = total {
                total_change = format!("{t}% → {}%", t + diff);
            }
            if element == "Chaos" {
                if diff < 0.0 {
                    kind = Kind::Warn;
                }
            } else {
                match total {
                    Resistance::Capped if diff < 0.0 => (kind, note) = (Kind::Warn, "may uncap"),
                    Resistance::Capped => (kind, note) = (Kind::Muted, "capped"),
                    Resistance::Total(t) if diff < 0.0 && t + diff >= ELEMENTAL_CAP => {
                        (kind, note) = (Kind::Muted, "capped")
                    }
                    Resistance::Total(_) if diff < 0.0 => (kind, note) = (Kind::Warn, "uncapped"),
                    Resistance::Total(t) if t >= ELEMENTAL_CAP => {
                        (kind, note) = (Kind::Muted, "capped")
                    }
                    _ => {}
                }
            }
            if kind == Kind::Warn {
                lost_resistances.push((element, total, diff));
            }
        }

        match kind {
            Kind::Good => gains += 1,
            Kind::Bad => losses += 1,
            Kind::Warn => risks += 1,
            _ => {}
        }
        let join = if total_change.is_empty() || note.is_empty() {
            ""
        } else {
            ", "
        };
        changes.push(Change {
            stat: stat
                .replace(" res", " Resistance")
                .replace(" speed", " Speed"),
            amount,
            note: format!("{total_change}{join}{note}"),
            kind,
        });
    }

    let verdict = match (risks, gains, losses) {
        (1.., _, _) => Verdict::Risky,
        _ if unknown_damage => Verdict::NothingToCompare,
        (0, 1.., 1..) => Verdict::Sidegrade,
        (0, 1.., 0) => Verdict::Upgrade,
        (0, 0, 1..) => Verdict::Skip,
        _ => Verdict::NoChange,
    };
    let lost = old.other.iter().filter(|m| !new.other.contains(m));
    let comparison = Comparison {
        slot,
        name: old.name.clone(),
        rarity: old.rarity,
        verdict,
        reasons: reasons(&lost_resistances),
        changes,
        lost: lost.cloned().collect(),
    };
    (comparison, unknown_damage)
}

/// Builds the report for a copied item, or `None` if the text isn't an item.
/// `equipped` returns the item worn in a slot, if known.
pub fn report(
    text: &str,
    resistances: &Resistances,
    equipped: impl Fn(&str) -> Option<Item>,
) -> Option<Report> {
    let item = parse_item(text)?;
    let mut lines = vec![];
    let mut comparisons = vec![];
    let mut verdict = Verdict::NotScored;

    if item.unidentified {
        verdict = Verdict::Unidentified;
        lines.push(line("Identify the item to compare it.", Kind::Info));
    } else if item.slots.is_empty() {
        // Waystones, trial keys and similar: dangerous modifiers go first.
        let (danger, safe): (Vec<_>, Vec<_>) = item.other.iter().partition(|m| DANGER.is_match(m));
        if !danger.is_empty() {
            verdict = Verdict::Risky;
        }
        lines.extend(danger.iter().map(|m| line(m.as_str(), Kind::Warn)));
        lines.extend(safe.iter().map(|m| line(m.as_str(), Kind::Info)));
    } else {
        let mut unknown_damage = false;
        for slot in &item.slots {
            let Some(old) = equipped(slot) else {
                continue;
            };
            let (comparison, unknown) = compare(slot, &item, &old, resistances);
            comparisons.push(comparison);
            unknown_damage |= unknown;
        }
        let best = comparisons.iter().map(|c| c.verdict).max();
        verdict = best.unwrap_or(Verdict::NothingToCompare);
        if unknown_damage {
            let text = "Copy your weapon and select \"Set as\" to compare damage.";
            lines.push(line(text, Kind::Muted));
        }
        // Losing chaos resistance already has a row of its own.
        let compared = comparisons
            .iter()
            .flat_map(|c| &c.changes)
            .any(|change| change.stat == "Chaos Resistance");
        let weapon = item.slots[0].starts_with("weapon");
        if item.stat("Chaos res").is_none() && !weapon && !compared {
            lines.push(line("No Chaos Resistance on this item", Kind::Warn));
        }
    }

    let search = Search::new(&item);
    Some(Report {
        market: Market::new(&item, search.is_some()),
        search,
        verdict,
        name: item.name,
        rarity: item.rarity,
        properties: item.properties,
        // Without a slot, the modifiers are already in `lines`.
        mods: if item.slots.is_empty() {
            vec![]
        } else {
            item.mods
        },
        marks: item.extras.marks,
        slots: item.slots,
        comparisons,
        lines,
        text: text.to_string(),
    })
}
