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

/// Applies the items equipped or removed since the build was made. Weapon damage in a build is an
/// estimate, so a saved copy of the same weapon is used instead when there is one.
pub fn with_saved_gear(mut build: Build, folder: &Path, swapped: &[String]) -> Build {
    // Without a saved item, a changed slot is an empty one.
    for slot in swapped {
        if !has_item(folder, slot) {
            build.remove(slot);
        }
    }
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

pub fn has_item(folder: &Path, slot: &str) -> bool {
    SLOTS.contains(&slot) && gear_file(folder, slot).is_file()
}

/// Whether anything has been saved, to tell a new user from an existing one.
pub fn has_gear(folder: &Path) -> bool {
    SLOTS.iter().any(|slot| has_item(folder, slot))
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
    let item = parse_item(text).ok_or("Invalid item.")?;
    if !item.slots.contains(&slot) {
        return Err(match item.slots[..] {
            [] => "Unsupported item type.".into(),
            _ => format!("Wrong slot for {}.", item.name),
        });
    }
    if !is_valid(folder) {
        return Err("Data folder not found.".into());
    }
    let file = gear_file(folder, slot);
    fs::create_dir_all(file.parent().unwrap())
        .and_then(|_| fs::write(&file, text))
        .map_err(|e| format!("Unable to save {}: {e}", file.display()))
}

/// Deletes the item saved for a slot, and returns its text so it can be put back.
pub fn unequip(folder: &Path, slot: &str) -> Result<Option<String>, String> {
    if !SLOTS.contains(&slot) {
        return Ok(None); // flasks and charms are never saved
    }
    let file = gear_file(folder, slot);
    if !file.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&file).ok();
    fs::remove_file(&file).map_err(|e| format!("Unable to remove {}: {e}", file.display()))?;
    Ok(text)
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GearSlot {
    slot: &'static str,
    /// Its own name if it has one, then its type.
    name: Option<String>,
    rarity: Rarity,
    properties: Vec<(String, String)>,
    mods: Vec<Modifier>,
    /// What was done to it, such as "Corrupted".
    marks: Vec<&'static str>,
    /// The weapon damage was worked out, not read from the game.
    estimated: bool,
    /// The build has an item for it, whether or not it is worn now.
    in_build: bool,
    /// Items can be added to it. Flasks and charms only come from a build.
    can_add: bool,
}

/// `original` is the build without the changes made since.
pub fn gear(folder: &Path, build: Option<&Build>, original: Option<&Build>) -> Vec<GearSlot> {
    // There is only a card for a flask or charm if the build has one.
    let worn = original
        .into_iter()
        .flat_map(|b| &b.gear)
        .map(|(slot, _)| *slot);
    let extra = worn.filter(|slot| !SLOTS.contains(slot));
    SLOTS
        .into_iter()
        .chain(extra)
        .map(|slot| {
            let empty = GearSlot {
                slot,
                in_build: original.is_some_and(|b| b.item(slot).is_some()),
                can_add: SLOTS.contains(&slot),
                ..GearSlot::default()
            };
            match equipped(folder, build, slot) {
                Some(item) => GearSlot {
                    name: Some(item.name),
                    rarity: item.rarity,
                    properties: item.properties,
                    mods: item.mods,
                    marks: item.extras.marks,
                    estimated: item.estimated,
                    ..empty
                },
                None => empty,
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
    fs::write(&file, text).map_err(|e| format!("Unable to save {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use workbench_core::parse_build;

    #[test]
    fn removes_and_restores_gear() {
        let folder = std::env::temp_dir().join(format!("workbench-gear-{}", std::process::id()));
        fs::create_dir_all(folder.join("notes")).unwrap();
        let ring = "Item Class: Rings\nRarity: Rare\nTest Loop\nSapphire Ring\n--------\nItem Level: 75\n--------\n+20% to Fire Resistance";
        assert!(equip(&folder, "belt", ring).is_err());
        assert!(equip(&folder, "../ring-1", ring).is_err());
        assert!(unequip(&folder, "../character").unwrap().is_none());
        equip(&folder, "ring-1", ring).unwrap();
        assert!(gear(&folder, None, None).iter().any(|g| g.name.is_some()));

        let xml = "<PathOfBuilding2><Build level=\"1\"><PlayerStat stat=\"FireResist\" value=\"50\"/><PlayerStat stat=\"FireResistTotal\" value=\"50\"/></Build><Items><Item id=\"1\">Rarity: RARE\nOld Loop\nRuby Ring\nImplicits: 0\n+30% to Fire Resistance</Item><Slot name=\"Ring 1\" itemId=\"1\"/></Items></PathOfBuilding2>";
        let build = parse_build(xml).unwrap();
        let swapped = ["ring-1".to_string()];
        let name = |swapped: &[String]| {
            let worn = with_saved_gear(build.clone(), &folder, swapped);
            let slots = gear(&folder, Some(&worn), Some(&build));
            let slot = slots.into_iter().find(|g| g.slot == "ring-1").unwrap();
            assert!(slot.in_build && slot.can_add);
            (slot.name, worn.resistances.fire)
        };
        let old = name(&[]);
        assert_eq!(old.0.as_deref(), Some("Old Loop, Ruby Ring"));
        assert_eq!(
            name(&swapped).0.as_deref(),
            Some("Test Loop, Sapphire Ring")
        );

        assert_eq!(unequip(&folder, "ring-1").unwrap().as_deref(), Some(ring));
        let empty = name(&swapped);
        assert_eq!(empty.0, None);
        if let (Resistance::Total(before), Resistance::Total(after)) = (old.1, empty.1) {
            assert_eq!(before - after, 30.0);
        } else {
            panic!("the build's resistances weren't read");
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
