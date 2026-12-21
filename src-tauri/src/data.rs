//! Reads and writes the user's data folder (the poe2-helper repo).
//! This is the whole contract between the two repos: `notes/character.md` and `notes/gear/`.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use workbench_core::{parse_item, report, Report, Resistances, SLOTS};

pub fn is_valid(folder: &Path) -> bool {
    folder.join("notes").is_dir()
}

fn gear_file(folder: &Path, slot: &str) -> PathBuf {
    folder
        .join("notes")
        .join("gear")
        .join(format!("{slot}.txt"))
}

pub fn check_item(folder: &Path, text: &str) -> Option<Report> {
    // A missing sheet just means the resistances are unknown.
    let sheet = fs::read_to_string(folder.join("notes").join("character.md")).unwrap_or_default();
    report(text, &Resistances::from_markdown(&sheet), |slot| {
        fs::read_to_string(gear_file(folder, slot)).ok()
    })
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
}

pub fn gear(folder: &Path) -> Vec<GearSlot> {
    SLOTS
        .iter()
        .map(|&slot| {
            let item = fs::read_to_string(gear_file(folder, slot))
                .ok()
                .and_then(|t| parse_item(&t));
            match item {
                Some(i) => GearSlot {
                    slot,
                    name: Some(i.name),
                    stats: i.stats,
                    other: i.other,
                },
                None => GearSlot {
                    slot,
                    name: None,
                    stats: vec![],
                    other: vec![],
                },
            }
        })
        .collect()
}
