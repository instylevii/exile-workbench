use crate::character::{Resistance, Resistances};
use crate::item::{parse_item, Item};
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
    Head,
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

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub verdict: Verdict,
    pub name: String,
    pub slots: Vec<&'static str>,
    pub lines: Vec<Line>,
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

fn compare(new: &Item, old: &Item, resistances: &Resistances) -> (Verdict, Vec<Line>) {
    let mut lines = vec![];
    let (mut gains, mut losses, mut risks) = (0, 0, 0);
    let mut unknown_damage = false;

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
        let mut label = format!("{stat}: {diff:+}{}", suffix(stat));
        let mut note = "";
        let mut kind = if diff > 0.0 { Kind::Good } else { Kind::Bad };

        if stat == "DPS" && old.estimated {
            note = " (estimated)";
            match old.stat(stat) {
                Some(dps) if diff.abs() <= dps * ESTIMATE_MARGIN => {
                    (kind, note) = (Kind::Muted, " (estimated, too close to call)");
                }
                None => {
                    label = format!("DPS: {diff}");
                    (kind, note) = (Kind::Muted, ", but your weapon's isn't known. Copy it in game and click \"Equipped in\".");
                    unknown_damage = true;
                }
                _ => {}
            }
        }
        if let Some(element) = stat.strip_suffix(" res") {
            let total = resistances.get(element);
            if let Resistance::Total(t) = total {
                label = format!("{stat}: {t}% → {}%", t + diff);
            }
            if element == "Chaos" {
                if diff < 0.0 {
                    kind = Kind::Warn;
                }
            } else {
                match total {
                    Resistance::Capped if diff < 0.0 => (kind, note) = (Kind::Warn, " (may uncap)"),
                    Resistance::Capped => (kind, note) = (Kind::Muted, " (already capped)"),
                    Resistance::Total(t) if diff < 0.0 && t + diff >= ELEMENTAL_CAP => {
                        (kind, note) = (Kind::Muted, " (still capped)")
                    }
                    Resistance::Total(_) if diff < 0.0 => {
                        (kind, note) = (Kind::Warn, " (below 75% cap)")
                    }
                    Resistance::Total(t) if t >= ELEMENTAL_CAP => {
                        (kind, note) = (Kind::Muted, " (already capped)")
                    }
                    _ => {}
                }
            }
        }

        match kind {
            Kind::Good => gains += 1,
            Kind::Bad => losses += 1,
            Kind::Warn => risks += 1,
            _ => {}
        }
        let mark = if kind == Kind::Warn { "⚠ " } else { "" };
        lines.push(line(format!("{mark}{label}{note}"), kind));
    }

    for text in new.other.iter().filter(|m| !old.other.contains(m)) {
        lines.push(line(format!("Not scored, gains: {text}"), Kind::Muted));
    }
    for text in old.other.iter().filter(|m| !new.other.contains(m)) {
        lines.push(line(format!("Not scored, loses: {text}"), Kind::Muted));
    }

    let verdict = match (risks, gains, losses) {
        (1.., _, _) => Verdict::Risky,
        _ if unknown_damage => Verdict::NothingToCompare,
        (0, 1.., 1..) => Verdict::Sidegrade,
        (0, 1.., 0) => Verdict::Upgrade,
        (0, 0, 1..) => Verdict::Skip,
        _ => Verdict::NoChange,
    };
    (verdict, lines)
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
    let mut verdict = Verdict::NotScored;

    if item.unidentified {
        verdict = Verdict::Unidentified;
        lines.push(line("Identify it first to compare its stats.", Kind::Info));
    } else if item.slots.is_empty() {
        // Waystones, trial keys and similar: dangerous modifiers go first.
        let (danger, safe): (Vec<_>, Vec<_>) = item.other.iter().partition(|m| DANGER.is_match(m));
        if !danger.is_empty() {
            verdict = Verdict::Risky;
        }
        lines.extend(danger.iter().map(|m| line(format!("⚠ {m}"), Kind::Warn)));
        lines.extend(safe.iter().map(|m| line(m.as_str(), Kind::Info)));
    } else {
        let mut best = None;
        for slot in &item.slots {
            let Some(old) = equipped(slot) else {
                continue;
            };
            let (result, details) = compare(&item, &old, resistances);
            lines.push(line(format!("vs {slot}: {}", old.name), Kind::Head));
            lines.extend(details);
            best = best.max(Some(result));
        }
        verdict = best.unwrap_or(Verdict::NothingToCompare);
        if best.is_none() {
            for (name, value) in &item.stats {
                lines.push(line(format!("{name}: {value}{}", suffix(name)), Kind::Info));
            }
            lines.extend(item.other.iter().map(|m| line(m.as_str(), Kind::Muted)));
            lines.push(line("No equipped item known for this slot.", Kind::Muted));
        }
        if item.stat("Chaos res").is_none() && !item.slots[0].starts_with("weapon") {
            lines.push(line("⚠ No chaos resistance on this item", Kind::Warn));
        }
    }

    Some(Report {
        verdict,
        name: item.name,
        slots: item.slots,
        lines,
        text: text.to_string(),
    })
}
