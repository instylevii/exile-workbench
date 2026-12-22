//! Works out modifier tiers. Builds and plain copies from the game don't include them.

use crate::item::{number, Kind, Modifier};
use regex::{Captures, Regex};
use std::sync::LazyLock;

struct Known {
    id: &'static str,
    kind: Kind,
    group: &'static str,
    level: u32,
    /// The first of these that an item type has decides whether the modifier can appear on it.
    tags: Vec<(&'static str, bool)>,
    /// The text, and its `shape`.
    lines: Vec<(&'static str, String)>,
}

static MODS: LazyLock<Vec<Known>> = LazyLock::new(|| {
    include_str!("../data/mods.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some(Known {
                id: fields.next()?,
                kind: match fields.next()? {
                    "Prefix" => Kind::Prefix,
                    _ => Kind::Suffix,
                },
                group: fields.next()?,
                level: fields.next()?.parse().ok()?,
                tags: fields
                    .next()?
                    .split(',')
                    .map(|t| t.strip_prefix('!').map_or((t, true), |t| (t, false)))
                    .collect(),
                lines: fields.map(|l| (l, shape(l))).collect(),
            })
        })
        .collect()
});

/// Item types and their tags. "?" marks a name shared by types with different tags.
static BASES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    include_str!("../data/bases.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect()
});

static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(-?[\d.]+-[\d.]+\)|\d+(?:\.\d+)?").unwrap());

/// The text with its numbers taken out, to compare modifiers whatever they rolled.
fn shape(text: &str) -> String {
    NUMBER.replace_all(text, "#").to_lowercase()
}

fn spawns(known: &Known, tags: &[&str]) -> bool {
    known
        .tags
        .iter()
        .find(|(tag, _)| tags.contains(tag))
        .is_some_and(|(_, spawns)| *spawns)
}

/// The tier of a modifier and how many there are, counted like the game: 1 is the best one
/// that type of item can have. `None` if it can't normally appear there.
fn tier(known: &Known, tags: &[&str]) -> Option<(usize, usize)> {
    if !spawns(known, tags) {
        return None;
    }
    let levels: Vec<u32> = MODS
        .iter()
        .filter(|m| m.group == known.group && m.kind == known.kind && spawns(m, tags))
        .map(|m| m.level)
        .collect();
    let better = levels.iter().filter(|level| **level > known.level).count();
    Some((better + 1, levels.len()))
}

/// The item type in a name, and its tags.
fn base_of(name: &str) -> Option<&'static (&'static str, &'static str)> {
    // Magic items have extra words around the type, and some types contain others.
    BASES
        .iter()
        .filter(|(base, _)| name.contains(base))
        .max_by_key(|(base, _)| base.len())
}

pub(crate) fn base_name(name: &str) -> Option<&'static str> {
    base_of(name).map(|(base, _)| *base)
}

fn tags_of(name: &str) -> Vec<&'static str> {
    base_of(name).map_or(vec![], |(_, tags)| tags.split(',').collect())
}

/// Adds the range each number could roll: "+43 to..." and "+(40-59) to..." make
/// "+43(40-59) to...". `None` if nothing in it rolls.
pub(crate) fn with_ranges(text: &str, ranges: &str) -> Option<String> {
    let mut each = NUMBER.find_iter(ranges);
    let mut any = false;
    let ranged = NUMBER.replace_all(text, |c: &Captures| {
        match each.next().filter(|r| r.as_str().starts_with('(')) {
            Some(range) => {
                any = true;
                format!("{}{}", &c[0], range.as_str())
            }
            None => c[0].to_string(),
        }
    });
    any.then(|| ranged.into_owned())
}

fn set_tier(modifier: &mut Modifier, known: &Known, tags: &[&str]) {
    modifier.part = MODS.iter().position(|m| m.id == known.id);
    if modifier.ranged.is_none() {
        let wanted = shape(&modifier.text);
        let line = known.lines.iter().find(|(_, shape)| *shape == wanted);
        modifier.ranged = line.and_then(|(text, _)| with_ranges(&modifier.text, text));
    }
    if let Some((tier, tiers)) = tier(known, tags) {
        modifier.kind = known.kind;
        modifier.tier = Some(tier);
        modifier.tiers = Some(tiers);
    }
}

fn could_be(modifier: &Modifier, known: &Known) -> bool {
    modifier.kind == known.kind || modifier.kind == Kind::Other
}

/// Fills in tiers for an item in a build. `ids` are its modifiers' names, and `raw` is the
/// text of each one before its roll was worked out, such as "+(60-79) to maximum Life".
pub(crate) fn add_named_tiers(name: &str, ids: &[&str], mods: &mut [Modifier], raw: &[String]) {
    let tags = tags_of(name);
    let known: Vec<&Known> = MODS.iter().filter(|m| ids.contains(&m.id)).collect();
    for (modifier, raw) in mods.iter_mut().zip(raw) {
        let wanted = shape(raw);
        let of_kind = known.iter().filter(|k| could_be(modifier, k));
        let exact = of_kind
            .clone()
            .find(|k| k.lines.iter().any(|(text, _)| text == raw));
        let found = exact.or_else(|| {
            let mut same = of_kind.filter(|k| k.lines.iter().any(|(_, shape)| *shape == wanted));
            // Two of them would be a guess.
            same.next().filter(|_| same.next().is_none())
        });
        if let Some(known) = found {
            set_tier(modifier, known, &tags);
        }
    }
}

/// Fills in the remaining tiers of a magic or rare item from what its modifiers rolled.
/// Leaves out any that could be something else, or several modifiers added together.
pub(crate) fn add_rolled_tiers(name: &str, mods: &mut [Modifier]) {
    let tags = tags_of(name);
    let shapes: Vec<String> = mods.iter().map(|m| shape(&m.text)).collect();
    for (i, modifier) in mods.iter_mut().enumerate() {
        if modifier.tier.is_some()
            || !matches!(modifier.kind, Kind::Other | Kind::Prefix | Kind::Suffix)
        {
            continue;
        }
        let possible: Vec<(&Known, &str)> = MODS
            .iter()
            .filter(|k| could_be(modifier, k) && k.lines.iter().all(|(_, s)| shapes.contains(s)))
            .filter(|k| spawns(k, &tags))
            .filter_map(|k| {
                let (text, _) = k.lines.iter().find(|(_, s)| *s == shapes[i])?;
                Some((k, *text))
            })
            .collect();
        // The kind can be certain when the tier isn't.
        if let Some((first, _)) = possible.first() {
            if possible.iter().all(|(k, _)| k.kind == first.kind) {
                modifier.kind = first.kind;
            }
        }
        let family = |k: &Known| (k.group, k.kind);
        if possible
            .iter()
            .any(|(k, _)| family(k) != family(possible[0].0))
        {
            continue;
        }
        let mut fits = possible
            .iter()
            .filter(|(_, text)| in_range(&modifier.text, text));
        if let (Some((known, _)), None) = (fits.next(), fits.next()) {
            set_tier(modifier, known, &tags);
        }
    }
}

/// Whether every number in `text` is within the roll `ranges` give in the same place.
fn in_range(text: &str, ranges: &str) -> bool {
    let rolled = NUMBER.find_iter(text).map(|n| number(n.as_str()));
    rolled.zip(NUMBER.find_iter(ranges)).all(|(roll, range)| {
        match range.as_str().strip_prefix('(') {
            Some(range) => range
                .trim_end_matches(')')
                .split_once('-')
                .is_some_and(|(min, max)| (number(min)..=number(max)).contains(&roll)),
            None => roll == number(range.as_str()),
        }
    })
}
