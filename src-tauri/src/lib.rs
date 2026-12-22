mod data;
mod import;
mod ninja;
mod prices;
mod settings;
mod updates;
mod windows;

use serde::Serialize;
use settings::{Mode, Settings, Theme};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use workbench_core::Build;

const POLL: Duration = Duration::from_millis(150);
const GAME_POLL: Duration = Duration::from_secs(1);
const INPUT_POLL: Duration = Duration::from_millis(15);

/// The imported build. Keeps the last good copy if the file can't be read.
#[derive(Default)]
struct Synced {
    build: Option<Arc<Build>>,
    /// The file and time it was read from, to notice a new import.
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
    /// Goes up when a popup opens or closes, so an old one can't close a newer one.
    popup_id: AtomicU64,
    mode_items: Mutex<Vec<(Mode, CheckMenuItem<Wry>)>>,
    /// The window that had the keyboard before the player typed in the overlay.
    keyboard_from: Mutex<isize>,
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
    data_folder_ok: bool,
    /// Items are only read while this is true.
    game_active: bool,
    /// For example "Level 82 Master at Arms".
    build_summary: Option<String>,
    build_error: Option<String>,
    build_saved: u64,
    /// Nothing is set up yet.
    is_new: bool,
    version: String,
    update: Option<String>,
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
    match state.build() {
        Some(build) => data::write_summary(&data_folder(state)?, &build),
        None => Ok(()),
    }
}

fn read_build(file: &Path) -> Result<(Build, SystemTime), String> {
    let problem = |e: std::io::Error| format!("Couldn't read {}: {e}", file.display());
    let saved = std::fs::metadata(file)
        .and_then(|m| m.modified())
        .map_err(problem)?;
    let build = workbench_core::parse_build(&std::fs::read_to_string(file).map_err(problem)?)?;
    Ok((build, saved))
}

/// Loads the imported build if it is new.
fn sync_build(app: &AppHandle) {
    let state = app.state::<App>();
    let Some(file) = state.settings().pob_build else {
        *state.synced.lock().unwrap() = Synced::default();
        return;
    };
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    {
        let mut synced = state.synced.lock().unwrap();
        if saved.is_some() && synced.version == saved.map(|s| (file.clone(), s)) {
            synced.error = None;
            return;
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
        }
        Err(error) => state.synced.lock().unwrap().error = Some(error),
    }
}

fn hide_popup(app: &AppHandle) {
    app.state::<App>().popup_id.fetch_add(1, Ordering::SeqCst);
    stop_typing(app.clone());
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

/// Matches the title bar to the theme. The page sets its own colours.
fn apply_theme(app: &AppHandle, theme: Theme) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_theme(match theme {
            Theme::System => None,
            Theme::Light => Some(tauri::Theme::Light),
            Theme::Dark => Some(tauri::Theme::Dark),
        });
    }
}

fn apply_settings(app: &AppHandle, new: Settings) -> Result<(), String> {
    let state = app.state::<App>();
    new.save(&state.settings_file)?;
    for (mode, item) in state.mode_items.lock().unwrap().iter() {
        let _ = item.set_checked(*mode == new.mode);
    }
    if new.mode == Mode::Window {
        hide_popup(app);
    }
    apply_theme(app, new.theme);
    *state.settings.lock().unwrap() = new;
    changed(app);
    Ok(())
}

fn on_copied(app: &AppHandle, text: &str) {
    let state = app.state::<App>();
    // Without a data folder there is still a report, just nothing to compare with.
    let folder = data_folder(&state).unwrap_or_default();
    let Some(mut report) = data::check_item(&folder, state.build().as_ref(), text) else {
        return;
    };
    if let Some(search) = &mut report.search {
        search.accept(&state.settings().lowest_roll);
    }
    *state.cursor.lock().unwrap() = windows::cursor();
    // The main window always gets it for the history. The popup answers with place_popup.
    let _ = app.emit_to("main", "report", &report);
    let mode = state.settings().mode;
    if mode != Mode::Popup {
        if let Some(main) = app.get_webview_window("main") {
            windows::show_quietly(&main);
        }
    }
    if mode != Mode::Window {
        let _ = app.emit_to("popup", "report", &report);
    }
}

/// Whether a copy made now would be read. Tests can't start the game, so
/// EXILE_WORKBENCH_ANY_WINDOW lets them copy from any window.
fn can_read_items() -> bool {
    std::env::var_os("EXILE_WORKBENCH_ANY_WINDOW").is_some() || windows::game_is_active()
}

/// Tells the main window when the game becomes the active window, or stops being it.
fn watch_game(app: AppHandle) {
    thread::spawn(move || {
        let mut last = None;
        loop {
            let active = can_read_items();
            if last != Some(active) {
                let _ = app.emit_to("main", "game-active", active);
                last = Some(active);
            }
            thread::sleep(GAME_POLL);
        }
    });
}

/// GGG only allows reading the clipboard once per key press by the player. So it is read
/// only after a copy made while the game is the active window, and ignored otherwise.
fn watch_clipboard(app: AppHandle) {
    thread::spawn(move || {
        let mut seen = unsafe { GetClipboardSequenceNumber() };
        loop {
            thread::sleep(POLL);
            let now = unsafe { GetClipboardSequenceNumber() };
            if now == seen {
                continue;
            }
            if !can_read_items() {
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
    Status {
        build_summary: build.map(|b| format!("Level {} {}", b.level, b.class)),
        build_error,
        build_saved,
        is_new: settings.pob_build.is_none() && folder.as_ref().is_ok_and(|f| !data::has_gear(f)),
        version: app.package_info().version.to_string(),
        update: state.update.lock().unwrap().clone(),
        settings,
        data_folder_ok: folder.is_ok(),
        game_active: can_read_items(),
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

/// Closes the popup on Esc, or on a click that isn't on it. Leaving the game counts too,
/// so the popup and its claim on Esc don't get in the way of other programs.
fn close_on_input(app: &AppHandle, is_open: impl Fn() -> bool) {
    let mut claimed = None;
    let mut esc = windows::Button::esc();
    let mut mouse = windows::Button::mouse();
    let mut last_check = Instant::now();
    while is_open() {
        // If Esc can't be claimed it still closes the popup, but the game gets it too.
        claimed = claimed.or_else(windows::ClaimedEsc::new);
        thread::sleep(INPUT_POLL);
        // Everything is asked each time, so nothing is left with an old press.
        let clicked = mouse.iter_mut().fold(false, |any, b| b.pressed() | any);
        let esc_pressed = esc.pressed() | claimed.as_ref().is_some_and(|c| c.pressed());
        let on_popup = || {
            app.get_webview_window("popup")
                .is_some_and(|p| windows::cursor_on(&p))
        };
        let mut left_game = false;
        if last_check.elapsed() >= POLL {
            let typing = app
                .get_webview_window("popup")
                .is_some_and(|p| windows::is_active(&p));
            left_game = !typing && !can_read_items();
            last_check = Instant::now();
        }
        if is_open() && (esc_pressed || left_game || (clicked && !on_popup())) {
            hide_popup(app);
        }
    }
    // Holding Esc would otherwise repeat it into the game.
    while claimed.is_some() && esc.is_down() {
        thread::sleep(INPUT_POLL);
    }
}

/// Called by the popup page once it has drawn the report and knows its size. Returns a
/// number for this popup. If it isn't `clickable`, clicks go through to the game.
#[tauri::command]
fn place_popup(app: AppHandle, state: State<App>, width: f64, height: f64, clickable: bool) -> u64 {
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.set_ignore_cursor_events(!clickable);
        windows::let_clicks_activate(&popup, false);
    }
    let cursor = *state.cursor.lock().unwrap();
    windows::show_popup(&app, cursor, width, height);
    let id = state.popup_id.fetch_add(1, Ordering::SeqCst) + 1;
    thread::spawn(move || {
        close_on_input(&app, || {
            app.state::<App>().popup_id.load(Ordering::SeqCst) == id
        })
    });
    id
}

/// Whether the player is pointing at a box in the overlay that needs typing. Clicking one is the
/// only way the overlay takes the keyboard from the game.
#[tauri::command]
fn allow_typing(app: AppHandle, state: State<App>, allowed: bool) {
    let Some(popup) = app.get_webview_window("popup") else {
        return;
    };
    if allowed && !windows::is_active(&popup) {
        *state.keyboard_from.lock().unwrap() = windows::active_window();
    }
    windows::let_clicks_activate(&popup, allowed);
}

/// The player clicked one.
#[tauri::command]
fn start_typing(app: AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        windows::take_keyboard(&popup);
        let _ = popup.as_ref().set_focus(); // the page inside it
    }
}

/// Gives the keyboard back, unless the player already went to another window.
#[tauri::command]
fn stop_typing(app: AppHandle) {
    let popup = app.get_webview_window("popup");
    if popup.is_some_and(|p| windows::is_active(&p)) {
        windows::activate(*app.state::<App>().keyboard_from.lock().unwrap());
    }
}

/// For clicks on the empty part of the overlay's window.
#[tauri::command]
fn close_popup(app: AppHandle) {
    hide_popup(&app);
}

/// For when prices arrive. Does nothing if that popup is already closed.
#[tauri::command]
fn resize_popup(app: AppHandle, state: State<App>, id: u64, width: f64, height: f64) {
    let cursor = *state.cursor.lock().unwrap();
    if state.popup_id.load(Ordering::SeqCst) == id {
        windows::show_popup(&app, cursor, width, height);
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<App>();
    let current = state.settings().mode;
    let modes = [
        (Mode::Popup, "popup", "Overlay"),
        (Mode::Both, "both", "Overlay and App"),
        (Mode::Window, "window", "App"),
    ];
    let mut items = vec![];
    for (mode, id, label) in modes {
        items.push((
            mode,
            CheckMenuItem::with_id(app, id, label, true, mode == current, None::<&str>)?,
        ));
    }
    let open = MenuItem::with_id(app, "open", "Open Exile Workbench", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "Check for Updates", true, None::<&str>)?;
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
                "popup" => Mode::Popup,
                "both" => Mode::Both,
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
            keyboard_from: Mutex::new(0),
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
            resize_popup,
            allow_typing,
            start_typing,
            stop_typing,
            close_popup,
            prices::get_leagues,
            ninja::going_price,
            prices::check_price,
            prices::open_trade_site,
            import::check_import,
            import::import_build,
            import::read_clipboard,
            updates::check_for_update,
            updates::install_update
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            build_tray(&handle)?;
            apply_theme(&handle, handle.state::<App>().settings().theme);

            let popup = app.get_webview_window("popup").expect("popup window");
            popup.set_ignore_cursor_events(true)?; // until place_popup says otherwise
            let main = app.get_webview_window("main").expect("main window");
            windows::move_to_second_monitor(&main);
            if !std::env::args().any(|a| a == "--minimized") {
                open_main(&handle);
            }
            let state = handle.state::<App>();
            let mut settings = state.settings();
            if import::adopt_save_file(&mut settings, &state.imported_build()) {
                let _ = apply_settings(&handle, settings);
            }
            sync_build(&handle);
            changed(&handle); // the page may have asked before the build was loaded
            watch_clipboard(handle.clone());
            watch_game(handle.clone());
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
