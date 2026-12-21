//! Reads and writes the user's data folder (the poe2-helper repo), and combines it with
//! the PoB2 build. This is the whole contract between the two repos:
//! `notes/character.md`, `notes/gear/` and `notes/current-build.md`.

use serde::Serialize;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use workbench_core::{
    parse_item, report, Baseline, Build, Item, Report, Resistance, Resistances, SLOTS,
};

pub fn is_valid(folder: &Path) -> bool {
    folder.join("notes").is_dir()
}

fn gear_file(folder: &Path, slot: &str) -> PathBuf {
    folder
        .join("notes")
        .join("gear")
        .join(format!("{slot}.txt"))
}

fn saved_item(folder: &Path, slot: &str) -> Option<Item> {
    parse_item(&fs::read_to_string(gear_file(folder, slot)).ok()?)
}

fn title(item: &Item) -> &str {
    item.name.split(", ").next().unwrap_or(&item.name)
}

/// What is worn in a slot. A synced build wins over items saved by hand.
fn baseline(folder: &Path, build: Option<&Build>, slot: &str) -> Baseline {
    let Some(build) = build else {
        return saved_item(folder, slot).map_or(Baseline::Empty, Baseline::Item);
    };
    let Some(item) = build.item(slot) else {
        return Baseline::Empty;
    };
    // PoB2 builds don't include weapon damage, so weapons need a copy from the game.
    // Shields and foci have defences instead, and are fine as they are.
    let has_defences = ["Armour", "Evasion", "Energy Shield"]
        .iter()
        .any(|s| item.stat(s).is_some());
    if !slot.starts_with("weapon") || has_defences {
        return Baseline::Item(item.clone());
    }
    match saved_item(folder, slot) {
        Some(saved) if title(&saved) == title(item) => Baseline::Item(saved),
        _ => Baseline::Unavailable(format!(
            "To compare damage, copy your {} in game once and click \"Equipped in {}\".",
            title(item),
            slot.replace('-', " ")
        )),
    }
}

pub fn check_item(folder: &Path, build: Option<&Build>, text: &str) -> Option<Report> {
    let resistances = match build {
        Some(build) => build.resistances,
        // A missing sheet just means the resistances are unknown.
        None => Resistances::from_markdown(
            &fs::read_to_string(folder.join("notes").join("character.md")).unwrap_or_default(),
        ),
    };
    report(text, &resistances, |slot| baseline(folder, build, slot))
}

pub fn equip(folder: &Path, slot: &str, text: &str) -> Result<(), String> {
    // The slot becomes a file name, so only accept slots the item can really go in.
    let item = parse_item(text).ok_or("That isn't an item.")?;
    if !item.slots.contains(&slot) {
        return Err(format!("{} can't go in {slot}.", item.name));
    }
    if !is_valid(folder) {
        return Err("Choose your data folder in Settings first.".into());
    }
    let file = gear_file(folder, slot);
    fs::create_dir_all(file.parent().unwrap())
        .and_then(|_| fs::write(&file, text))
        .map_err(|e| format!("Couldn't save {}: {e}", file.display()))
}

#[derive(Serialize)]
pub struct GearSlot {
    slot: &'static str,
    name: Option<String>,
    stats: Vec<(String, f64)>,
    other: Vec<String>,
    /// Something the user needs to do before this slot can be compared.
    note: Option<String>,
}

pub fn gear(folder: &Path, build: Option<&Build>) -> Vec<GearSlot> {
    SLOTS
        .iter()
        .map(|&slot| {
            let (item, note) = match baseline(folder, build, slot) {
                Baseline::Item(item) => (Some(item), None),
                Baseline::Unavailable(note) => {
                    (build.and_then(|b| b.item(slot)).cloned(), Some(note))
                }
                Baseline::Empty => (None, None),
            };
            let (name, stats, other) = match item {
                Some(i) => (Some(i.name), i.stats, i.other),
                None => (None, vec![], vec![]),
            };
            GearSlot {
                slot,
                name,
                stats,
                other,
                note,
            }
        })
        .collect()
}

/// Writes the synced build as Markdown, so AI assistants see the current character too.
/// Only touches the file when something changed, to keep Git quiet.
pub fn write_summary(folder: &Path, build: &Build, source: &str) -> Result<(), String> {
    let total = |r: Resistance| match r {
        Resistance::Total(t) => format!("{t}%"),
        _ => "Unknown".into(),
    };
    let r = &build.resistances;
    let mut text = format!(
        "# Current Build\n\n\
         Written by Exile Workbench from the Path of Building 2 build `{source}`. Don't edit: changes are overwritten.\n\n\
         | | |\n|---|---|\n| Level | {} |\n| Class | {} |\n\n\
         Resistances are totals before the cap.\n\n\
         | Fire | Cold | Lightning | Chaos |\n|---|---|---|---|\n| {} | {} | {} | {} |\n\n## Gear\n",
        build.level,
        build.class,
        total(r.fire),
        total(r.cold),
        total(r.lightning),
        total(r.chaos)
    );
    for (slot, item) in &build.gear {
        let _ = write!(text, "\n### {slot}: {}\n\n", item.name);
        for (name, value) in &item.stats {
            let _ = writeln!(text, "- {name}: {value}");
        }
        for text_line in &item.other {
            let _ = writeln!(text, "- {text_line}");
        }
    }
    let file = folder.join("notes").join("current-build.md");
    let old = fs::read_to_string(&file).unwrap_or_default();
    if old.replace("\r\n", "\n") == text {
        return Ok(());
    }
    fs::write(&file, text).map_err(|e| format!("Couldn't save {}: {e}", file.display()))
}
