//! Per-PC settings, stored in the user's app config folder (never in either repo).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Window with two or more monitors, popup with one.
    #[default]
    Auto,
    Popup,
    Window,
}

/// Slots changed since the build was made, by clicking "Equipped in". Their items are in
/// `notes/gear/`. They only count for the version of the build they were added to.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Swapped {
    pub build_saved: u64,
    pub slots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where gear is saved. The app's own folder if this isn't set.
    pub data_folder: Option<PathBuf>,
    /// The build file to take gear and resistances from, imported or saved by PoB2.
    pub pob_build: Option<PathBuf>,
    pub swapped: Swapped,
    pub mode: Mode,
    pub popup_seconds: u64,
    /// Look for new versions automatically.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            data_folder: None,
            pob_build: None,
            swapped: Swapped::default(),
            mode: Mode::Auto,
            popup_seconds: 7,
            check_updates: true,
        }
    }
}

impl Settings {
    /// A missing or damaged file falls back to the defaults.
    pub fn load(file: &Path) -> Self {
        fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(file, text).map_err(|e| format!("Couldn't save settings: {e}"))
    }
}
