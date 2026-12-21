//! Reads and writes the data folder, and combines it with the PoB2 build.
//! These files are a contract with the folders people already have:
//! `notes/character.md`, `notes/gear/` and `notes/current-build.md`.

use serde::Serialize;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use workbench_core::{
    parse_item, report, Build, Item, Modifier, Rarity, Report, Resistance, Resistances, SLOTS,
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

/// Applies the items equipped since the build was made. Weapon damage in a build is an
/// estimate, so a saved copy of the same weapon is used instead when there is one.
pub fn with_saved_gear(mut build: Build, folder: &Path, swapped: &[String]) -> Build {
    for slot in SLOTS {
        let Some(mut saved) = saved_item(folder, slot) else {
            continue;
        };
        let same_weapon = slot.starts_with("weapon")
            && build
                .item(slot)
                .is_some_and(|i| i.estimated && title(i) == title(&saved));
        if let (true, Some(old)) = (same_weapon, build.item(slot)) {
            saved.copy_tiers(old);
        }
        if same_weapon || swapped.iter().any(|s| s == slot) {
            build.equip(slot, saved);
        }
    }
    build
}

/// What is worn in a slot. A build wins over items saved by hand.
fn equipped(folder: &Path, build: Option<&Build>, slot: &str) -> Option<Item> {
    match build {
        Some(build) => build.item(slot).cloned(),
        None => saved_item(folder, slot),
    }
}

/// Whether anything has been saved, to tell a new user from an existing one.
pub fn has_gear(folder: &Path) -> bool {
    SLOTS.iter().any(|slot| gear_file(folder, slot).is_file())
}

pub fn check_item(folder: &Path, build: Option<&Build>, text: &str) -> Option<Report> {
    let resistances = match build {
        Some(build) => build.resistances,
        // A missing sheet just means the resistances are unknown.
        None => Resistances::from_markdown(
            &fs::read_to_string(folder.join("notes").join("character.md")).unwrap_or_default(),
        ),
    };
    report(text, &resistances, |slot| equipped(folder, build, slot))
}

pub fn equip(folder: &Path, slot: &str, text: &str) -> Result<(), String> {
    // The slot becomes a file name, so only accept slots the item can really go in.
    let item = parse_item(text).ok_or("That isn't an item.")?;
    if !item.slots.contains(&slot) {
        return Err(format!("{} can't go in {slot}.", item.name));
    }
    if !is_valid(folder) {
        return Err("Your data folder is missing. Choose it again in Settings.".into());
    }
    let file = gear_file(folder, slot);
    fs::create_dir_all(file.parent().unwrap())
        .and_then(|_| fs::write(&file, text))
        .map_err(|e| format!("Couldn't save {}: {e}", file.display()))
}

#[derive(Default, Serialize)]
pub struct GearSlot {
    slot: &'static str,
    /// Its own name if it has one, then its type.
    name: Option<String>,
    rarity: Rarity,
    properties: Vec<(String, String)>,
    mods: Vec<Modifier>,
    /// The weapon damage was worked out, not read from the game.
    estimated: bool,
}

pub fn gear(folder: &Path, build: Option<&Build>) -> Vec<GearSlot> {
    // Flasks and charms only come from a build, so there is no empty card for them.
    let worn = build
        .into_iter()
        .flat_map(|b| &b.gear)
        .map(|(slot, _)| *slot);
    let extra = worn.filter(|slot| !SLOTS.contains(slot));
    SLOTS
        .into_iter()
        .chain(extra)
        .map(|slot| {
            let item = equipped(folder, build, slot);

            match item {
                Some(item) => GearSlot {
                    slot,
                    name: Some(item.name),
                    rarity: item.rarity,
                    properties: item.properties,
                    mods: item.mods,
                    estimated: item.estimated,
                },
                None => GearSlot {
                    slot,
                    ..GearSlot::default()
                },
            }
        })
        .collect()
}

/// Writes the synced build as Markdown, so AI assistants see the current character too.
/// Only touches the file when something changed, to keep Git quiet.
pub fn write_summary(folder: &Path, build: &Build) -> Result<(), String> {
    let total = |r: Resistance| match r {
        Resistance::Total(t) => format!("{t}%"),
        _ => "Unknown".into(),
    };
    let r = &build.resistances;
    let mut text = format!(
        "# Current Build\n\n\
         Written by Exile Workbench from your imported Path of Building 2 build. Don't edit: changes are overwritten.\n\n\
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
            let note = if name == "DPS" && item.estimated {
                " (estimated)"
            } else {
                ""
            };
            let _ = writeln!(text, "- {name}: {value}{note}");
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
