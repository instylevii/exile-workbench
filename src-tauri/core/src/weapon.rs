//! Works out weapon DPS the way Path of Building 2 does, because its builds don't include it.

use crate::item::number;
use regex::Regex;
use std::sync::LazyLock;

const TYPES: [&str; 5] = ["Physical", "Fire", "Cold", "Lightning", "Chaos"];

struct Base {
    attack_rate: f64,
    /// Lowest and highest hit for each of `TYPES`.
    damage: [(f64, f64); 5],
}

/// `None` marks a name shared by weapons with different numbers.
static BASES: LazyLock<Vec<(&'static str, Option<Base>)>> = LazyLock::new(|| {
    include_str!("../data/weapons.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next()?;
            let rate = fields.next()?;
            if rate == "?" {
                return Some((name, None));
            }
            let mut damage = [(0.0, 0.0); 5];
            for (hit, field) in damage.iter_mut().zip(fields) {
                if let Some((min, max)) = field.split_once('-') {
                    *hit = (number(min), number(max));
                }
            }
            let attack_rate = number(rate);
            Some((
                name,
                Some(Base {
                    attack_rate,
                    damage,
                }),
            ))
        })
        .collect()
});

static ADDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Adds (\d+) to (\d+) (Physical|Fire|Cold|Lightning|Chaos) Damage$").unwrap()
});
static INCREASED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+)% (increased|reduced) (Physical Damage|Attack Speed)$").unwrap()
});

/// The weapon type in an item's name. Magic items have extra words around it, and some
/// types contain others ("Shortbow" in "Runeforged Shortbow"), so the longest match wins.
fn find_base(name: &str) -> Option<&'static Base> {
    BASES
        .iter()
        .filter(|(base, _)| name.contains(base))
        .max_by_key(|(base, _)| base.len())
        .and_then(|(_, base)| base.as_ref())
}

/// DPS from the weapon's type, quality and modifiers, or `None` if it isn't a known weapon.
pub(crate) fn dps(name: &str, quality: f64, mods: &[String]) -> Option<f64> {
    let base = find_base(name)?;
    let mut damage = base.damage;
    let (mut physical, mut speed) = (0.0, 0.0);
    for text in mods {
        if let Some(c) = ADDED.captures(text) {
            let i = TYPES.iter().position(|t| *t == &c[3])?;
            damage[i].0 += number(&c[1]);
            damage[i].1 += number(&c[2]);
        } else if let Some(c) = INCREASED.captures(text) {
            let sign = if &c[2] == "reduced" { -1.0 } else { 1.0 };
            if &c[3] == "Physical Damage" {
                physical += sign * number(&c[1]);
            } else {
                speed += sign * number(&c[1]);
            }
        }
    }
    let scale = (1.0 + physical / 100.0) * (1.0 + quality / 100.0);
    damage[0] = ((damage[0].0 * scale).round(), (damage[0].1 * scale).round());

    let rate = (base.attack_rate * (1.0 + speed / 100.0) * 100.0).round() / 100.0;
    let hit: f64 = damage
        .iter()
        .filter(|(min, max)| *min > 0.0 && *max > 0.0)
        .map(|(min, max)| (min + max) / 2.0)
        .sum();
    (hit > 0.0).then(|| (hit * rate * 10.0).round() / 10.0)
}
