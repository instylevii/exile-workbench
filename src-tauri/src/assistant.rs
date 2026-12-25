//! Keeps prices and a guide to the trade site in the data folder, for AI assistants. `ninja.rs`
//! gets the prices.

use crate::ninja::{self, Missing, FILES};
use crate::{data, data_folder, App};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use workbench_core::{TRADE_FILTERS, TRADE_MODIFIERS};

const GUIDES: [(&str, &str); 4] = [
    (
        "prices/README.md",
        include_str!("../template/prices/README.md"),
    ),
    (
        "trade/README.md",
        include_str!("../template/trade/README.md"),
    ),
    ("trade/modifiers.tsv", TRADE_MODIFIERS),
    ("trade/filters.tsv", TRADE_FILTERS),
];

/// How often to see whether the league or the folder changed.
const LOOK: Duration = Duration::from_secs(30);
fn save(folder: &Path, texts: Option<&[String; 2]>) -> Result<(), String> {
    let folder = folder.join("prices");
    for (i, name) in FILES.iter().enumerate() {
        let file = folder.join(name);
        match texts {
            Some(texts) => data::write_own(&file, &texts[i])?,
            // Another league's prices would only mislead.
            None => {
                let _ = fs::remove_file(file);
            }
        }
    }
    Ok(())
}

pub fn watch(app: AppHandle) {
    thread::spawn(move || {
        let mut guided = PathBuf::new();
        loop {
            let state = app.state::<App>();
            let settings = state.settings();
            let folder = data_folder(&state).ok().filter(|f| data::is_set_up(f));
            if let Some(folder) = folder {
                if guided != folder {
                    // Only AI assistants use these, so a problem isn't fatal.
                    let mut guides = GUIDES.iter();
                    let written = data::update_template(&folder).and_then(|()| {
                        guides
                            .try_for_each(|(name, text)| data::write_own(&folder.join(name), text))
                    });
                    if let Err(e) = written {
                        eprintln!("{e}");
                    }
                    guided.clone_from(&folder);
                }
                if settings.price_check && !settings.league.is_empty() {
                    let prices = tauri::async_runtime::block_on(ninja::prices(&settings.league));
                    let saved = match prices {
                        Ok(prices) => save(&folder, Some(&prices.texts)),
                        Err(Missing::League) => save(&folder, None),
                        Err(Missing::Now) => Ok(()), // the old ones say how old they are
                    };
                    if let Err(e) = saved {
                        eprintln!("{e}");
                    }
                }
            }
            thread::sleep(LOOK);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example search must be one the site knows.
    #[test]
    fn the_trade_guide_uses_real_ids() {
        let guide = GUIDES[1].1;
        let json = guide.split("```json").nth(1).unwrap();
        let json = json.split("```").next().unwrap();
        let search: serde_json::Value = serde_json::from_str(json).unwrap();
        let filters = search["query"]["stats"][0]["filters"].as_array().unwrap();
        for filter in filters {
            let id = format!("\n{}\t", filter["id"].as_str().unwrap());
            assert!(TRADE_MODIFIERS.contains(&id), "{id}");
        }
        for known in [
            "type_filters\tcategory\taccessory.ring\t",
            "type_filters\trarity\tnonunique\t",
            "trade_filters\tprice\tdivine\t",
            "status_filters\tstatus\tsecurable\t",
            "status_filters\tstatus\tavailable\t",
        ] {
            assert!(TRADE_FILTERS.contains(known), "{known}");
        }
    }
}
