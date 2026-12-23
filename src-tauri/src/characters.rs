//! The player's characters. Each has a folder in `characters/` with its own notes, gear, build and
//! guides, and `characters/active.txt` names the one being played. The list is whatever is in the
//! folder, so a character can be renamed or deleted there, and synced folders just work.
//!
//! Folders from 0.3.0 and earlier have one character, straight in the data folder. It stays
//! there, with an empty id.

use crate::data;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use workbench_core::{parse_build, SLOTS};

const UNNAMED: &str = "My Character";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Character {
    /// The name of its folder, or empty for one straight in the data folder.
    pub id: String,
    pub name: String,
}

fn all(root: &Path) -> PathBuf {
    root.join("characters")
}

fn active_file(root: &Path) -> PathBuf {
    all(root).join("active.txt")
}

fn folder(root: &Path, id: &str) -> PathBuf {
    if id.is_empty() {
        root.into()
    } else {
        all(root).join(id)
    }
}

/// Whether Windows allows it as a folder name. This also keeps it inside `characters/`.
fn is_name(name: &str) -> bool {
    let device = name.split('.').next().unwrap_or_default().trim();
    let device = device.to_ascii_uppercase();
    let numbered = |kind| {
        device
            .strip_prefix(kind)
            .is_some_and(|n: &str| n.chars().count() == 1 && n != "0")
    };
    !name.is_empty()
        && name.chars().count() <= 40
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !["CON", "PRN", "AUX", "NUL"].contains(&device.as_str())
        && !numbered("COM")
        && !numbered("LPT")
}

/// Whether there is a character straight in the data folder.
fn in_root(root: &Path) -> bool {
    let notes = root.join("notes");
    data::has_gear(root) || data::build_file(root).is_file() || notes.join("character.md").is_file()
}

/// What to call the one straight in the data folder.
fn root_name(root: &Path) -> String {
    let build = fs::read_to_string(data::build_file(root)).ok();
    let class = build
        .and_then(|xml| parse_build(&xml).ok())
        .map(|b| b.class);
    class.filter(|c| is_name(c)).unwrap_or(UNNAMED.into())
}

pub fn list(root: &Path) -> Vec<Character> {
    let mut names: Vec<String> = fs::read_dir(all(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_name(name))
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    let first = in_root(root).then(|| Character {
        id: String::new(),
        name: root_name(root),
    });
    let others = names.into_iter().map(|name| Character {
        id: name.clone(),
        name,
    });
    first.into_iter().chain(others).collect()
}

/// The character being played. If its folder is gone, the first one there is.
pub fn active(root: &Path) -> Option<String> {
    let id = fs::read_to_string(active_file(root)).unwrap_or_default();
    let id = id.trim();
    if is_name(id) && folder(root, id).is_dir() {
        return Some(id.into());
    }
    list(root).into_iter().next().map(|c| c.id)
}

/// Its folder. Without a character this is the data folder, where nothing is found.
pub fn active_folder(root: &Path) -> PathBuf {
    folder(root, &active(root).unwrap_or_default())
}

pub fn choose(root: &Path, id: &str) -> Result<(), String> {
    if !list(root).iter().any(|c| c.id == id) {
        return Err("Character not found.".into());
    }
    let file = active_file(root);
    fs::create_dir_all(all(root))
        .and_then(|_| fs::write(&file, id))
        .map_err(|e| format!("Unable to save {}: {e}", file.display()))
}

fn create(root: &Path, name: &str) -> Result<PathBuf, String> {
    let folder = folder(root, name);
    for inside in ["notes", "guides"] {
        fs::create_dir_all(folder.join(inside))
            .map_err(|e| format!("Unable to save {}: {e}", folder.display()))?;
    }
    Ok(folder)
}

/// Adds a character and switches to it.
pub fn add(root: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if !is_name(name) {
        return Err("Invalid character name.".into());
    }
    // Windows ignores case in names, and so does this.
    if folder(root, name).exists() {
        return Err("A character with that name already exists.".into());
    }
    create(root, name)?;
    choose(root, name)
}

/// The folder to save something in. The first build or item makes a character to put it in.
pub fn active_or_new(root: &Path, name: &str) -> Result<PathBuf, String> {
    if active(root).is_none() {
        add(root, if is_name(name) { name } else { UNNAMED })?;
    }
    Ok(active_folder(root))
}

/// For items saved before any build is imported.
pub fn active_or_unnamed(root: &Path) -> Result<PathBuf, String> {
    active_or_new(root, UNNAMED)
}

/// Copies every character to a data folder that has none.
pub fn copy_all(from: &Path, to: &Path) -> Result<(), String> {
    if from == to || !list(to).is_empty() {
        return Ok(());
    }
    let active = active(from);
    let mut chosen = None;
    // Named ones first, so that one without a name can't take theirs.
    let mut characters = list(from);
    characters.sort_by_key(|c| c.id.is_empty());
    for character in characters {
        let mut name = character.name.clone();
        let mut number = 2;
        while folder(to, &name).exists() {
            name = format!("{} {number}", character.name);
            number += 1;
        }
        copy(&folder(from, &character.id), &create(to, &name)?)?;
        if active.as_ref() == Some(&character.id) {
            chosen = Some(name);
        }
    }
    chosen.map_or(Ok(()), |name| choose(to, &name))
}

/// Copies what the app saves for a character, and its notes.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let gear = SLOTS.into_iter().map(|slot| format!("gear/{slot}.txt"));
    let others = [
        "gear/changed.txt",
        "current-build.xml",
        "current-build.md",
        "character.md",
    ];
    for name in gear.chain(others.map(String::from)) {
        let (old, new) = (from.join("notes").join(&name), to.join("notes").join(&name));
        if old.is_file() {
            fs::create_dir_all(new.parent().unwrap())
                .and_then(|_| fs::copy(&old, &new))
                .map_err(|e| format!("Unable to save {}: {e}", new.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILD: &str = "<PathOfBuilding2><Build level=\"82\" className=\"Duelist\" ascendClassName=\"Master at Arms\"/><Items/></PathOfBuilding2>";
    const RING: &str = "Item Class: Rings\nRarity: Rare\nTest Loop\nSapphire Ring\n--------\nItem Level: 75\n--------\n+20% to Fire Resistance";

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("workbench-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn names(root: &Path) -> Vec<String> {
        list(root).into_iter().map(|c| c.name).collect()
    }

    #[test]
    fn only_accepts_folder_names() {
        for good in [
            "Cyclone",
            "Master at Arms",
            "Bow 2.0",
            "Ünï",
            "Console",
            "COM",
        ] {
            assert!(is_name(good), "{good}");
        }
        let long = "x".repeat(41);
        for bad in [
            "", ".", "..", " a", "a ", "a.", "../a", "a/b", r"a\b", "C:", "a?", "a\nb", "con",
            "NUL.txt", "com1", "LPT9", &long,
        ] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn switches_between_characters() {
        let root = scratch("switch");
        assert_eq!(active(&root), None);

        let first = active_or_new(&root, "Master at Arms").unwrap();
        assert_eq!(first, root.join("characters/Master at Arms"));
        data::equip(&first, "ring-1", RING).unwrap();
        // The next build goes to the same character, whatever its class.
        assert_eq!(active_or_new(&root, "Witch").unwrap(), first);

        add(&root, " Bow ").unwrap();
        assert_eq!(active(&root).as_deref(), Some("Bow"));
        assert!(!data::has_gear(&active_folder(&root)));
        assert!(add(&root, "bow").is_err(), "already there");
        assert!(add(&root, "../Bow").is_err());
        assert!(choose(&root, "../..").is_err());
        assert!(choose(&root, "Nobody").is_err());

        choose(&root, "Master at Arms").unwrap();
        assert!(data::has_gear(&active_folder(&root)));
        assert_eq!(names(&root), ["Bow", "Master at Arms"]);

        // Renamed or deleted in File Explorer.
        fs::rename(&first, root.join("characters/Cyclone")).unwrap();
        assert_eq!(active(&root).as_deref(), Some("Bow"));
        // Edited by hand to point outside.
        fs::write(active_file(&root), "../..").unwrap();
        assert_eq!(active(&root).as_deref(), Some("Bow"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn keeps_a_character_from_an_older_folder_in_place() {
        let root = scratch("older");
        fs::create_dir_all(root.join("notes")).unwrap();
        assert_eq!(active(&root), None, "nothing saved yet");
        fs::write(data::build_file(&root), BUILD).unwrap();
        data::equip(&root, "ring-1", RING).unwrap();
        assert_eq!(names(&root), ["Master at Arms"]);
        assert_eq!(active_folder(&root), root);
        assert_eq!(active_or_new(&root, "Witch").unwrap(), root);

        add(&root, "Bow").unwrap();
        assert_ne!(active_folder(&root), root);
        choose(&root, "").unwrap();
        assert_eq!(active_folder(&root), root);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn copies_characters_only_to_a_folder_without_any() {
        let (from, to) = (scratch("from"), scratch("to"));
        fs::create_dir_all(from.join("notes")).unwrap();
        fs::write(data::build_file(&from), BUILD).unwrap();
        fs::write(from.join("notes/character.md"), "my goals").unwrap();
        data::equip(&from, "ring-1", RING).unwrap();
        data::set_changed_slots(&from, &["ring-1".into()]).unwrap();
        add(&from, "Master at Arms").unwrap();
        choose(&from, "").unwrap();

        copy_all(&from, &to).unwrap();
        assert_eq!(names(&to), ["Master at Arms", "Master at Arms 2"]);
        let copied = active_folder(&to);
        assert_eq!(copied, to.join("characters/Master at Arms 2"));
        let read = |file: PathBuf| fs::read_to_string(file).unwrap();
        assert_eq!(read(data::build_file(&copied)), BUILD);
        assert_eq!(read(copied.join("notes/character.md")), "my goals");
        assert_eq!(read(copied.join("notes/gear/ring-1.txt")), RING);
        assert_eq!(data::changed_slots(&copied), ["ring-1"]);
        assert!(from.join("notes/gear/ring-1.txt").is_file());

        add(&from, "New").unwrap();
        copy_all(&from, &to).unwrap();
        assert_eq!(list(&to).len(), 2, "it has characters of its own now");
        fs::remove_dir_all(&from).unwrap();
        fs::remove_dir_all(&to).unwrap();
    }
}
