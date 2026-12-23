//! Per-PC settings, stored in the user's app config folder (never in either repo).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use workbench_core::Listings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Settings saved by 0.1.3 and earlier may say "auto", which is gone.
    #[default]
    #[serde(alias = "auto")]
    Popup,
    Both,
    Window,
}

/// Colours of the main window. The popup is always dark, to suit the game behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Whatever Windows uses.
    #[default]
    System,
    Light,
    Dark,
}

/// Text in both the main window and the popup. The sizes are in style.css.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// Slots changed since the build was made, as versions up to 0.3.0 kept them. They only count for
/// the version of the build they were added to. Now `data::changed_slots`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Swapped {
    pub build_saved: u64,
    pub slots: Vec<String>,
}

impl Swapped {
    fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where gear is saved. The app's own folder if this isn't set.
    pub data_folder: Option<PathBuf>,
    /// The build imported by 0.3.0 or earlier, until `move_build` puts it in the data folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pob_build: Option<PathBuf>,
    #[serde(skip_serializing_if = "Swapped::is_empty")]
    pub swapped: Swapped,
    pub mode: Mode,
    /// Compare copied items with the player's gear.
    pub compare: bool,
    /// Look up what copied items sell for. Needs a league too.
    pub price_check: bool,
    pub text_size: TextSize,
    pub theme: Theme,
    /// The league to check prices in, as the trade site writes it. Empty until one is chosen.
    pub league: String,
    /// The listings a price check starts with.
    pub listings: Listings,
    /// The lowest rolls a price check starts with: "tier", "any" or a percentage. See
    /// `Search::accept`.
    pub lowest_roll: String,
    /// The player's account name on the trade site, to point out their own listings.
    pub account: String,
    /// Look for new versions automatically.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            data_folder: None,
            pob_build: None,
            swapped: Swapped::default(),
            mode: Mode::Popup,
            compare: true,
            price_check: true,
            text_size: TextSize::Medium,
            theme: Theme::System,
            league: String::new(),
            listings: Listings::default(),
            lowest_roll: "tier".into(),
            account: String::new(),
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
        fs::write(file, text).map_err(|e| format!("Unable to save settings: {e}"))
    }
}
