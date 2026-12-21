mod data;
mod import;
mod settings;
mod updates;
mod windows;

use serde::Serialize;
use settings::{Mode, Settings};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use workbench_core::Build;

const POLL: Duration = Duration::from_millis(150);
const BUILD_POLL: Duration = Duration::from_secs(2);

/// The synced PoB2 build. Keeps the last good copy if the file can't be read for a moment.
#[derive(Default)]
struct Synced {
    build: Option<Arc<Build>>,
    /// The file and time it was read from, to notice when PoB2 saves again.
    version: Option<(PathBuf, SystemTime)>,
    error: Option<String>,
}

impl Synced {
    /// When the build was saved, in milliseconds since 1970.
    fn saved(&self) -> u64 {
        self.version
            .as_ref()
            .and_then(|(_, t)| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64)
    }
}

struct App {
    settings: Mutex<Settings>,
    settings_file: PathBuf,
    synced: Mutex<Synced>,
    /// Where the cursor was when the last item was copied.
    cursor: Mutex<(i32, i32)>,
    /// Goes up with each popup, so an old hide timer can't close a newer one.
    popup_id: AtomicU64,
    mode_items: Mutex<Vec<(Mode, CheckMenuItem<Wry>)>>,
    /// The newer version that can be installed, if any.
    update: Mutex<Option<String>>,
    update_item: Mutex<Option<MenuItem<Wry>>>,
}

impl App {
    /// A copy of the settings. Always read them this way: holding the lock while
    /// calling anything else can freeze the app.
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// The build with any items equipped since it was made.
    fn build(&self) -> Option<Build> {
        let (build, saved) = {
            let synced = self.synced.lock().unwrap();
            (synced.build.clone()?, synced.saved())
        };
        let build = Build::clone(&build);
        let Ok(folder) = data_folder(self) else {
            return Some(build);
        };
        let swapped = self.settings().swapped;
        let slots = if swapped.build_saved == saved {
            swapped.slots
        } else {
            vec![]
        };
        Some(data::with_saved_gear(build, &folder, &slots))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    settings: Settings,
    /// What Automatic currently resolves to.
    effective_mode: Mode,
    data_folder_ok: bool,
    /// Where PoB2 keeps its builds, to open the file picker there.
    builds_folder: Option<PathBuf>,
    /// For example "level 82 Master at Arms".
    build_summary: Option<String>,
    build_error: Option<String>,
    /// The build came from a link or code, not a file PoB2 keeps up to date.
    build_imported: bool,
    build_saved: u64,
    /// Nothing is set up yet.
    is_new: bool,
    version: String,
    update: Option<String>,
}

fn effective_mode(app: &AppHandle) -> Mode {
    match app.state::<App>().settings().mode {
        Mode::Auto => match app.available_monitors() {
            Ok(m) if m.len() > 1 => Mode::Window,
            _ => Mode::Popup,
        },
        mode => mode,
    }
}

fn data_folder(state: &App) -> Result<PathBuf, String> {
    if let Some(folder) = state.settings().data_folder {
        // Don't quietly save somewhere else if, say, a drive is unplugged.
        return if data::is_valid(&folder) {
            Ok(folder)
        } else {
            Err("Your data folder is missing. Choose it again in Settings.".into())
        };
    }
    let own = state.settings_file.with_file_name("data");
    std::fs::create_dir_all(own.join("notes")).map_err(|e| format!("Couldn't save gear: {e}"))?;
    Ok(own)
}

/// Tells the window to load everything again.
fn changed(app: &AppHandle) {
    let _ = app.emit("settings-changed", ());
}

/// Keeps `notes/current-build.md` in step with the build and equipped items.
fn update_summary(state: &App) -> Result<(), String> {
    let (Some(build), Some(file)) = (state.build(), state.settings().pob_build) else {
        return Ok(());
    };
    let name = if file == state.imported_build() {
        "imported".into()
    } else {
        file.file_name().unwrap_or_default().to_string_lossy()
    };
    data::write_summary(&data_folder(state)?, &build, &name)
}

fn read_build(file: &Path) -> Result<(Build, SystemTime), String> {
    let problem = |e: std::io::Error| format!("Couldn't read {}: {e}", file.display());
    let saved = std::fs::metadata(file)
        .and_then(|m| m.modified())
        .map_err(problem)?;
    let build = workbench_core::parse_build(&std::fs::read_to_string(file).map_err(problem)?)?;
    Ok((build, saved))
}

/// Loads the chosen build if it is new or has been saved since. Returns whether anything changed.
fn sync_build(app: &AppHandle) -> bool {
    let state = app.state::<App>();
    let Some(file) = state.settings().pob_build else {
        let old = std::mem::take(&mut *state.synced.lock().unwrap());
        return old.version.is_some() || old.error.is_some();
    };
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    {
        let mut synced = state.synced.lock().unwrap();
        if synced.version.as_ref().map(|(f, _)| f) != Some(&file) {
            synced.build = None; // a different build was chosen
        }
        if saved.is_some() && synced.version == saved.map(|s| (file.clone(), s)) {
            return synced.error.take().is_some();
        }
    }
    match read_build(&file) {
        Ok((build, saved)) => {
            *state.synced.lock().unwrap() = Synced {
                build: Some(Arc::new(build)),
                version: Some((file, saved)),
                error: None,
            };
            // Only the AI assistants use the summary, so a problem with it isn't fatal.
            if let Err(e) = update_summary(&state) {
                eprintln!("{e}");
            }
            true
        }
        // PoB2 may be half way through saving, so this is tried again shortly.
        Err(error) => {
            let old = state.synced.lock().unwrap().error.replace(error.clone());
            old != Some(error)
        }
    }
}

fn watch_build(app: AppHandle) {
    thread::spawn(move || loop {
        if sync_build(&app) {
            changed(&app);
        }
        thread::sleep(BUILD_POLL);
    });
}

fn hide_popup(app: &AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        windows::hide(&popup);
    }
}

fn open_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        windows::show_quietly(&main);
        let _ = main.set_focus();
    }
}

fn apply_settings(app: &AppHandle, new: Settings) -> Result<(), String> {
    let state = app.state::<App>();
    new.save(&state.settings_file)?;
    for (mode, item) in state.mode_items.lock().unwrap().iter() {
        let _ = item.set_checked(*mode == new.mode);
    }
    *state.settings.lock().unwrap() = new;
    if effective_mode(app) == Mode::Window {
        hide_popup(app);
    }
    changed(app);
    Ok(())
}

fn on_copied(app: &AppHandle, text: &str) {
    let state = app.state::<App>();
    // Without a data folder there is still a report, just nothing to compare with.
    let folder = data_folder(&state).unwrap_or_default();
    let Some(report) = data::check_item(&folder, state.build().as_ref(), text) else {
        return;
    };
    *state.cursor.lock().unwrap() = windows::cursor();
    // The main window always gets it for the history. The popup answers with place_popup.
    let _ = app.emit_to("main", "report", &report);
    if effective_mode(app) == Mode::Window {
        if let Some(main) = app.get_webview_window("main") {
            windows::show_quietly(&main);
        }
    } else {
        let _ = app.emit_to("popup", "report", &report);
    }
}

/// GGG only allows reading the clipboard once per key press by the player. So it is read
/// only after a copy made while the game is the active window, and ignored otherwise.
fn watch_clipboard(app: AppHandle) {
    // Tests can't start the game, so this lets them copy from any window.
    let any_window = std::env::var_os("EXILE_WORKBENCH_ANY_WINDOW").is_some();
    thread::spawn(move || {
        let mut seen = unsafe { GetClipboardSequenceNumber() };
        loop {
            thread::sleep(POLL);
            let now = unsafe { GetClipboardSequenceNumber() };
            if now == seen {
                continue;
            }
            if !any_window && !windows::game_is_active() {
                seen = now;
                continue;
            }
            match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(text) => on_copied(&app, &text),
                Err(arboard::Error::ContentNotAvailable) => {} // an image or files
                Err(_) => continue,                            // another program has it open: retry
            }
            seen = now;
        }
    });
}

#[tauri::command]
fn get_status(app: AppHandle, state: State<App>) -> Status {
    let build = state.build();
    let (build_error, build_saved) = {
        let synced = state.synced.lock().unwrap();
        (synced.error.clone(), synced.saved())
    };
    let settings = state.settings();
    let folder = data_folder(&state);
    let documents = app.path().document_dir().unwrap_or_default();
    Status {
        builds_folder: Some(documents.join("Path of Building (PoE2)").join("Builds"))
            .filter(|f| f.is_dir()),
        build_summary: build.map(|b| format!("level {} {}", b.level, b.class)),
        build_error,
        build_imported: settings.pob_build.as_ref() == Some(&state.imported_build()),
        build_saved,
        is_new: settings.pob_build.is_none() && folder.as_ref().is_ok_and(|f| !data::has_gear(f)),
        version: app.package_info().version.to_string(),
        update: state.update.lock().unwrap().clone(),
        settings,
        effective_mode: effective_mode(&app),
        data_folder_ok: folder.is_ok(),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<App>, mut settings: Settings) -> Result<(), String> {
    if let Some(folder) = &settings.data_folder {
        if !data::is_valid(folder) {
            return Err(
                "That folder has no \"notes\" folder inside. Create one, or choose another folder."
                    .into(),
            );
        }
    }
    if let Some(file) = &settings.pob_build {
        read_build(file)?;
    }
    settings.popup_seconds = settings.popup_seconds.clamp(2, 60);
    settings.swapped = state.settings().swapped; // only equip() changes this
    let folder_changed = settings.data_folder != state.settings().data_folder;
    apply_settings(&app, settings)?;
    if folder_changed {
        state.synced.lock().unwrap().version = None; // write the summary there too
    }
    sync_build(&app);
    Ok(())
}

#[tauri::command]
fn get_gear(state: State<App>) -> Result<Vec<data::GearSlot>, String> {
    Ok(data::gear(&data_folder(&state)?, state.build().as_ref()))
}

#[tauri::command]
fn equip(app: AppHandle, state: State<App>, slot: String, text: String) -> Result<(), String> {
    data::equip(&data_folder(&state)?, &slot, &text)?;
    let mut settings = state.settings();
    if settings.pob_build.is_some() {
        let saved = state.synced.lock().unwrap().saved();
        let swapped = &mut settings.swapped;
        if swapped.build_saved != saved {
            swapped.build_saved = saved;
            swapped.slots.clear();
        }
        if !swapped.slots.contains(&slot) {
            swapped.slots.push(slot);
        }
        apply_settings(&app, settings)?;
        update_summary(&state)?;
    }
    Ok(())
}

/// Called by the popup page once it has drawn the report and knows its size.
#[tauri::command]
fn place_popup(app: AppHandle, state: State<App>, width: f64, height: f64) {
    let cursor = *state.cursor.lock().unwrap();
    windows::show_popup(&app, cursor, width, height);
    let id = state.popup_id.fetch_add(1, Ordering::SeqCst) + 1;
    let seconds = state.settings().popup_seconds;
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(seconds));
        if app.state::<App>().popup_id.load(Ordering::SeqCst) == id {
            hide_popup(&app);
        }
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<App>();
    let current = state.settings().mode;
    let modes = [
        (Mode::Auto, "auto", "Automatic (window if 2+ monitors)"),
        (Mode::Popup, "popup", "Popup over the game"),
        (Mode::Window, "window", "Separate window"),
    ];
    let mut items = vec![];
    for (mode, id, label) in modes {
        items.push((
            mode,
            CheckMenuItem::with_id(app, id, label, true, mode == current, None::<&str>)?,
        ));
    }
    let open = MenuItem::with_id(app, "open", "Open Exile Workbench", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &items[0].1,
            &items[1].1,
            &items[2].1,
            &PredefinedMenuItem::separator(app)?,
            &update,
            &exit,
        ],
    )?;
    *state.mode_items.lock().unwrap() = items;
    *state.update_item.lock().unwrap() = Some(update);

    TrayIconBuilder::with_id("tray")
        .icon(
            app.default_window_icon()
                .expect("the app has an icon")
                .clone(),
        )
        .tooltip("Exile Workbench")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let mode = match event.id().as_ref() {
                "open" => return open_main(app),
                "exit" => return app.exit(0),
                "update" => {
                    open_main(app);
                    // The window checks and shows the answer.
                    let _ = app.emit_to("main", "check-updates", ());
                    return;
                }
                "auto" => Mode::Auto,
                "popup" => Mode::Popup,
                "window" => Mode::Window,
                _ => return,
            };
            let settings = app.state::<App>().settings();
            let _ = apply_settings(app, Settings { mode, ..settings });
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// EXILE_WORKBENCH_CONFIG lets tests run without touching the real settings.
fn settings_file(identifier: &str) -> PathBuf {
    let folder = match std::env::var_os("EXILE_WORKBENCH_CONFIG") {
        Some(folder) => PathBuf::from(folder),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(identifier),
    };
    folder.join("settings.json")
}

pub fn run() {
    let context = tauri::generate_context!();
    let settings_file = settings_file(&context.config().identifier);

    tauri::Builder::default()
        // Must be ready before the pages load, because they ask for it straight away.
        .manage(App {
            settings: Mutex::new(Settings::load(&settings_file)),
            settings_file,
            synced: Mutex::default(),
            cursor: Mutex::new((0, 0)),
            popup_id: AtomicU64::new(0),
            mode_items: Mutex::new(vec![]),
            update: Mutex::default(),
            update_item: Mutex::default(),
        })
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            open_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .invoke_handler(tauri::generate_handler![
            get_status,
            save_settings,
            get_gear,
            equip,
            place_popup,
            import::import_build,
            updates::check_for_update,
            updates::install_update
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            build_tray(&handle)?;

            let popup = app.get_webview_window("popup").expect("popup window");
            popup.set_ignore_cursor_events(true)?; // clicks go through to the game
            let main = app.get_webview_window("main").expect("main window");
            windows::move_to_second_monitor(&main);
            if !std::env::args().any(|a| a == "--minimized") {
                open_main(&handle);
            }
            watch_build(handle.clone());
            watch_clipboard(handle.clone());
            updates::watch(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window keeps the app in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    windows::hide(&w);
                }
            }
        })
        .run(context)
        .expect("error while running Exile Workbench");
}
