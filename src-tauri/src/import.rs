//! Imports a build from a pobb.in link or a Path of Building 2 export code.

use crate::App;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use workbench_core::{decode_code, parse_build, pobbin_address};

/// Real build codes are well under this.
const MAX_CODE: usize = 2 * 1024 * 1024;

impl App {
    /// Where the imported build is kept. Once imported it works like any other build file.
    pub fn imported_build(&self) -> PathBuf {
        self.settings_file.with_file_name("imported-build.xml")
    }
}

/// Gets one build code. Only ever called for a link the user has just pasted.
async fn download(address: &str) -> Result<String, String> {
    let problem = |e: reqwest::Error| format!("Couldn't get the build from pobb.in: {e}");
    let client = reqwest::Client::builder()
        .user_agent(concat!("ExileWorkbench/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .https_only(true)
        .build()
        .map_err(problem)?;
    let mut response = client.get(address).send().await.map_err(problem)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("pobb.in doesn't have that build. Check the link.".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "pobb.in couldn't send that build ({}). Try PoB2's export code instead.",
            response.status()
        ));
    }
    let mut code = vec![];
    while let Some(chunk) = response.chunk().await.map_err(problem)? {
        code.extend_from_slice(&chunk);
        if code.len() > MAX_CODE {
            return Err("That build is too big to import.".into());
        }
    }
    String::from_utf8(code).map_err(|_| "pobb.in sent something that isn't a build.".into())
}

#[tauri::command]
pub async fn import_build(app: AppHandle, text: String) -> Result<(), String> {
    let code = match pobbin_address(&text) {
        Some(address) => download(&address).await?,
        None if text.contains("://") => {
            return Err("Only pobb.in links work. For other sites, paste the build code.".into())
        }
        None => text,
    };
    let xml = decode_code(&code)?;
    parse_build(&xml)?;

    let state = app.state::<App>();
    let file = state.imported_build();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    fs::write(&file, xml).map_err(|e| format!("Couldn't save the build: {e}"))?;

    let mut settings = state.settings();
    settings.pob_build = Some(file);
    crate::apply_settings(&app, settings)?;
    crate::sync_build(&app);
    crate::changed(&app);
    Ok(())
}
