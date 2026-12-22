//! Imports a build from an import code, or a link to one on pobb.in or poe.ninja.

use crate::settings::Settings;
use crate::App;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use workbench_core::{decode_code, link_address, parse_build, Build};

/// Real import codes are well under this.
const MAX_CODE: usize = 2 * 1024 * 1024;

impl App {
    /// Where the imported build is kept.
    pub fn imported_build(&self) -> PathBuf {
        self.settings_file.with_file_name("imported-build.xml")
    }
}

/// Versions up to 0.1.3 could follow a PoB2 save file. Keeps a copy of it as the imported
/// build. The copy has the same date, so items added with "Set as" still count.
pub fn adopt_save_file(settings: &mut Settings, imported: &Path) -> bool {
    match &settings.pob_build {
        Some(file) if file != imported && fs::copy(file, imported).is_ok() => {
            settings.pob_build = Some(imported.into());
            true
        }
        _ => false,
    }
}

/// A server for tests to use instead of the real sites. Released builds never have one.
fn stand_in() -> Option<String> {
    let given = std::env::var("EXILE_WORKBENCH_SITES").ok();
    given.filter(|_| cfg!(debug_assertions))
}

/// The address of a page, such as "pobb.in/abc", for `web_client`.
pub fn address(page: &str) -> String {
    match stand_in() {
        Some(server) => format!("{server}/{page}"),
        None => format!("https://{page}"),
    }
}

/// For everything the app gets from the web, apart from updates.
pub fn web_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("ExileWorkbench/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .https_only(stand_in().is_none())
        .build()
}

/// Gets one import code. Only ever called for a link the user has just pasted.
async fn download(site: &str, link: &str) -> Result<String, String> {
    let problem = |e: reqwest::Error| format!("Unable to get the build from {site}: {e}");
    let mut response = web_client()
        .map_err(problem)?
        .get(address(link.trim_start_matches("https://")))
        .send()
        .await
        .map_err(problem)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("Build not found. Check the link.".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "{site} couldn't send that build ({}). Try an import code instead.",
            response.status()
        ));
    }
    let mut code = vec![];
    while let Some(chunk) = response.chunk().await.map_err(problem)? {
        code.extend_from_slice(&chunk);
        if code.len() > MAX_CODE {
            return Err("Build is too large.".into());
        }
    }
    String::from_utf8(code).map_err(|_| format!("{site} sent something that isn't a build."))
}

/// What was pasted: a link to fetch, or a build already unpacked from its code.
enum Pasted {
    Link(&'static str, String),
    Build(String, Build),
}

fn read_pasted(text: &str) -> Result<Pasted, String> {
    match link_address(text) {
        Some((site, address)) => Ok(Pasted::Link(site, address)),
        None if text.contains("maxroll.gg") => {
            Err("Maxroll links are not supported. Import the link in Path of Building 2 and paste its code.".into())
        }
        // Import codes never have a dot in them.
        None if text.contains('.') => {
            Err("Only pobb.in and poe.ninja links work. For other sites, copy the build's Path of Building code and paste that.".into())
        }
        None => unpack(text),
    }
}

fn unpack(code: &str) -> Result<Pasted, String> {
    let xml = decode_code(code)?;
    let build = parse_build(&xml)?;
    Ok(Pasted::Build(xml, build))
}

/// Says what was pasted, or why it won't work. Never goes online, so a link is only checked
/// for being the right kind.
#[tauri::command]
pub async fn check_import(text: String) -> Result<String, String> {
    Ok(match read_pasted(&text)? {
        Pasted::Link(site, _) => format!("{site} link"),
        Pasted::Build(_, build) => format!("Level {} {}", build.level, build.class),
    })
}

/// For right-clicking the Import Code box. Only ever called for that click.
#[tauri::command]
pub async fn read_clipboard() -> Result<String, String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .map_err(|_| "There's no text to paste.".into())
}

#[tauri::command]
pub async fn import_build(app: AppHandle, text: String) -> Result<(), String> {
    let mut pasted = read_pasted(&text)?;
    if let Pasted::Link(site, address) = &pasted {
        pasted = unpack(&download(site, address).await?)?;
    }
    let Pasted::Build(xml, _) = pasted else {
        return Err("Invalid build link.".into());
    };

    let state = app.state::<App>();
    let file = state.imported_build();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    fs::write(&file, xml).map_err(|e| format!("Unable to save the build: {e}"))?;

    let mut settings = state.settings();
    settings.pob_build = Some(file);
    crate::apply_settings(&app, settings)?;
    crate::sync_build(&app);
    crate::changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_build_from_a_save_file() {
        let folder = std::env::temp_dir().join(format!("exile-workbench-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (saved, imported) = (
            folder.join("My Build.xml"),
            folder.join("imported-build.xml"),
        );
        fs::write(&saved, "build").unwrap();
        let mut settings = Settings {
            pob_build: Some(saved.clone()),
            ..Settings::default()
        };

        assert!(adopt_save_file(&mut settings, &imported));
        assert_eq!(settings.pob_build.as_ref(), Some(&imported));
        assert_eq!(fs::read_to_string(&imported).unwrap(), "build");
        let date = |file: &Path| fs::metadata(file).unwrap().modified().unwrap();
        assert_eq!(date(&saved), date(&imported));
        assert!(!adopt_save_file(&mut settings, &imported), "already done");

        settings.pob_build = Some(folder.join("missing.xml"));
        assert!(!adopt_save_file(&mut settings, &imported));
        assert_eq!(fs::read_to_string(&imported).unwrap(), "build");
        fs::remove_dir_all(&folder).unwrap();
    }
}
