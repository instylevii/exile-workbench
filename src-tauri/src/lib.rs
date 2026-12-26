mod assistant;
mod characters;
mod data;
mod history;
mod import;
mod ninja;
mod prices;
mod settings;
mod titlebar;
mod updates;
mod windows;

use characters::Character;
use serde::Serialize;
use settings::{Mode, Settings, Theme};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use workbench_core::{Build, Report};

const POLL: Duration = Duration::from_millis(150);
/// The same text again this soon is still the same copy.
const SAME_COPY: Duration = Duration::from_secs(1);
const GAME_POLL: Duration = Duration::from_secs(1);
const INPUT_POLL: Duration = Duration::from_millis(15);

/// The build of the character being played.
#[derive(Default)]
struct Synced {
    build: Option<Arc<Build>>,
    saved: Option<SystemTime>,
    error: Option<String>,
}

impl Synced {
    /// When the build was saved, in milliseconds since 1970.
    fn saved(&self) -> u64 {
        self.saved
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64)
    }
}

struct App {
    settings: Mutex<Settings>,
    settings_file: PathBuf,
    history: history::History,
    default_folder: PathBuf,
    synced: Mutex<Synced>,
    /// Where the cursor was when the last item was copied.
    cursor: Mutex<(i32, i32)>,
    /// Goes up when a popup opens or closes, so an old one can't close a newer one.
    popup_id: AtomicU64,
    /// Where the tray menu was asked for.
    menu_at: Mutex<(i32, i32)>,
    /// The window that had the keyboard before the player typed in the overlay.
    keyboard_from: Mutex<isize>,
    /// The newer version that can be installed, if any.
    update: Mutex<Option<String>>,
}

impl App {
    /// A copy of the settings. Always read them this way: holding the lock while
    /// calling anything else can freeze the app.
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// The build with any items equipped since it was made.
    fn build(&self) -> Option<Build> {
        let build = self.synced.lock().unwrap().build.clone()?;
        let build = Build::clone(&build);
        let Ok(folder) = character_folder(self) else {
            return Some(build);
        };
        let slots = data::changed_slots(&folder);
        Some(data::with_saved_gear(build, &folder, &slots))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    settings: Settings,
    data_folder: PathBuf,
    data_folder_ok: bool,
    /// Items are only read while this is true.
    game_active: bool,
    /// For example "Level 82 Master at Arms".
    build_summary: Option<String>,
    build_error: Option<String>,
    build_saved: u64,
    /// Slots changed in the app since the build was imported.
    changed_slots: Vec<String>,
    characters: Vec<Character>,
    /// The id of the one being played.
    character: Option<String>,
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
            Err("Data folder not found.".into())
        };
    }
    // Also puts it back if it was deleted.
    if !data::is_set_up(&state.default_folder) {
        data::set_up(&state.default_folder)?;
    }
    Ok(state.default_folder.clone())
}

/// The data folder until the player chooses another, somewhere easy to find.
fn default_folder(settings_file: &Path) -> PathBuf {
    let documents = match std::env::var_os("EXILE_WORKBENCH_CONFIG") {
        // Tests get a folder of their own, next to their settings.
        Some(folder) => Some(PathBuf::from(folder).join("Documents")),
        None => windows::documents(),
    };
    match documents {
        Some(folder) => folder.join("Exile Workbench"),
        None => own_folder(settings_file),
    }
}

/// Where versions up to 0.3.0 kept gear if no folder was chosen.
fn own_folder(settings_file: &Path) -> PathBuf {
    settings_file.with_file_name("data")
}

/// Where the character being played is.
fn character_folder(state: &App) -> Result<PathBuf, String> {
    Ok(characters::active_folder(&data_folder(state)?))
}

/// Tells the window to load everything again.
fn changed(app: &AppHandle) {
    let _ = app.emit("settings-changed", ());
}

/// Keeps `notes/current-build.md` in step with the build and equipped items.
fn update_summary(state: &App) -> Result<(), String> {
    match state.build() {
        Some(build) => data::write_summary(&character_folder(state)?, &build),
        None => Ok(()),
    }
}

fn read_build(file: &Path) -> Result<(Build, String, SystemTime), String> {
    let problem = |e: std::io::Error| format!("Unable to read {}: {e}", file.display());
    let saved = std::fs::metadata(file)
        .and_then(|m| m.modified())
        .map_err(problem)?;
    let xml = std::fs::read_to_string(file).map_err(problem)?;
    Ok((workbench_core::parse_build(&xml)?, xml, saved))
}

/// Brings what versions up to 0.3.0 saved to where it is kept now. The old files stay.
fn upgrade(state: &App) -> Result<(), String> {
    let own = own_folder(&state.settings_file);
    let chosen = state.settings().data_folder;
    // Only the first time, or characters the player deleted would come back.
    let is_first = chosen.is_none() && !data::is_set_up(&state.default_folder);
    move_build(state, &chosen.unwrap_or_else(|| own.clone()))?;
    if is_first {
        // Before the folder counts as set up, so that it is tried again if this fails.
        characters::copy_all(&own, &state.default_folder)?;
        data::set_up(&state.default_folder)?;
    }
    Ok(())
}

/// Versions up to 0.3.0 kept the build next to the settings, or followed a PoB2 save file. Puts a
/// copy in the data folder. It keeps the file's date, which Settings shows.
fn move_build(state: &App, root: &Path) -> Result<(), String> {
    let mut settings = state.settings();
    let Some(old) = settings.pob_build.take() else {
        return Ok(());
    };
    if state.settings().data_folder.is_some() && !data::is_valid(root) {
        return Err("Data folder not found.".into()); // tried again next time
    }
    if let Ok((build, _, saved)) = read_build(&old) {
        let folder = characters::active_or_new(root, &build.class)?;
        data::adopt_build(&folder, &old)?;
        let saved = saved
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        if u128::from(settings.swapped.build_saved) == saved {
            data::set_changed_slots(&folder, &settings.swapped.slots)?;
        }
    }
    settings.swapped = Default::default();
    settings.save(&state.settings_file)?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

/// Loads the build of the character being played.
fn reload_build(state: &App) {
    let file = character_folder(state).map(|folder| data::build_file(&folder));
    let new = match file {
        Ok(file) if file.is_file() => match read_build(&file) {
            Ok((build, _, saved)) => Synced {
                build: Some(Arc::new(build)),
                saved: Some(saved),
                error: None,
            },
            Err(error) => Synced {
                error: Some(error),
                ..Synced::default()
            },
        },
        _ => Synced::default(),
    };
    *state.synced.lock().unwrap() = new;
    // Only AI assistants use the summary, so a problem with it isn't fatal.
    if let Err(e) = update_summary(state) {
        eprintln!("{e}");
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
        windows::open(&main);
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
    if new.mode == Mode::Window {
        hide_popup(app);
    }
    apply_theme(app, new.theme);
    *state.settings.lock().unwrap() = new;
    changed(app);
    Ok(())
}

/// Everything there is to say about an item, with the player's settings.
fn check(state: &App, text: &str) -> Option<Report> {
    let settings = state.settings();
    // Without a data folder there is still a report, just nothing to compare with.
    let folder = character_folder(state).unwrap_or_default();
    let mut report = data::check_item(&folder, state.build().as_ref(), text)?;
    if let Some(search) = &mut report.search {
        search.accept(&settings.lowest_roll);
        search.listings = settings.listings;
    }
    Some(report)
}

fn on_copied(app: &AppHandle, text: &str) {
    let state = app.state::<App>();
    let settings = state.settings();
    let Some(report) = check(&state, text) else {
        return;
    };
    // The main window always gets it for the history. The popup answers with place_popup.
    let shown = history::Shown {
        id: state.history.add(&report.text),
        report,
        prices: vec![],
    };
    let _ = app.emit_to("main", "report", &shown);
    let report = shown.report;
    if !settings.compare && !settings.price_check {
        return; // nothing else to show
    }
    *state.cursor.lock().unwrap() = windows::cursor();
    let mode = settings.mode;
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
        let mut last: Option<(String, Instant)> = None;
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
                Ok(text) => {
                    // Windows can report one copy as several changes.
                    let same = |(old, when): &(String, Instant)| {
                        *old == text && when.elapsed() < SAME_COPY
                    };
                    if !last.as_ref().is_some_and(same) {
                        on_copied(&app, &text);
                        last = Some((text, Instant::now()));
                    }
                }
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
    let characters = folder.as_ref().map(|f| characters::list(f));
    let characters = characters.unwrap_or_default();
    let chosen = settings.data_folder.clone();
    Status {
        build_summary: build.map(|b| format!("Level {} {}", b.level, b.class)),
        build_error,
        build_saved,
        changed_slots: character_folder(&state)
            .map(|f| data::changed_slots(&f))
            .unwrap_or_default(),
        is_new: folder.is_ok() && characters.is_empty(),
        character: folder.as_ref().ok().and_then(|f| characters::active(f)),
        characters,
        version: app.package_info().version.to_string(),
        update: state.update.lock().unwrap().clone(),
        settings,
        data_folder_ok: folder.is_ok(),
        data_folder: chosen.unwrap_or_else(|| state.default_folder.clone()),
        game_active: can_read_items(),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<App>, mut settings: Settings) -> Result<(), String> {
    // These have their own ways to change.
    let old = state.settings();
    settings.data_folder = old.data_folder;
    settings.pob_build = old.pob_build;
    settings.swapped = old.swapped;
    apply_settings(&app, settings)
}

/// Moves to another data folder and gets it ready. Choosing the same one again adds what an AI
/// assistant needs, if it isn't there.
#[tauri::command]
fn choose_folder(app: AppHandle, state: State<App>, folder: PathBuf) -> Result<(), String> {
    if !folder.is_dir() {
        return Err("Data folder not found.".into());
    }
    std::fs::create_dir_all(folder.join("characters"))
        .map_err(|e| format!("Unable to save {}: {e}", folder.display()))?;
    if let Ok(current) = data_folder(&state) {
        characters::copy_all(&current, &folder)?;
    }
    data::set_up(&folder)?;
    let mut settings = state.settings();
    settings.data_folder = Some(folder).filter(|f| *f != state.default_folder);
    apply_settings(&app, settings)?;
    reload_build(&state);
    changed(&app);
    Ok(())
}

#[tauri::command]
fn add_character(app: AppHandle, state: State<App>, name: String) -> Result<(), String> {
    characters::add(&data_folder(&state)?, &name)?;
    reload_build(&state);
    changed(&app);
    Ok(())
}

#[tauri::command]
fn choose_character(app: AppHandle, state: State<App>, id: String) -> Result<(), String> {
    characters::choose(&data_folder(&state)?, &id)?;
    reload_build(&state);
    changed(&app);
    Ok(())
}

#[tauri::command]
fn open_data_folder(state: State<App>) -> Result<(), String> {
    if windows::open_folder(&data_folder(&state)?) {
        Ok(())
    } else {
        Err("Data folder not found.".into())
    }
}

#[tauri::command]
fn get_gear(state: State<App>) -> Result<Vec<data::GearSlot>, String> {
    let original = state.synced.lock().unwrap().build.clone();
    let folder = character_folder(&state)?;
    Ok(data::gear(
        &folder,
        state.build().as_ref(),
        original.as_deref(),
    ))
}

/// Notes which slots changed since the build was made. Does nothing without a build.
fn change_slots(app: &AppHandle, change: impl Fn(&mut Vec<String>)) -> Result<(), String> {
    let state = app.state::<App>();
    let folder = character_folder(&state)?;
    if data::build_file(&folder).is_file() {
        let mut slots = data::changed_slots(&folder);
        change(&mut slots);
        data::set_changed_slots(&folder, &slots)?;
        update_summary(&state)?;
    }
    changed(app);
    Ok(())
}

fn slot_changed(app: &AppHandle, slot: &str) -> Result<(), String> {
    change_slots(app, |slots| {
        if !slots.iter().any(|s| s == slot) {
            slots.push(slot.into());
        }
    })
}

#[tauri::command]
fn equip(app: AppHandle, state: State<App>, slot: String, text: String) -> Result<(), String> {
    data::equip(
        &characters::active_or_unnamed(&data_folder(&state)?)?,
        &slot,
        &text,
    )?;
    slot_changed(&app, &slot)
}

/// Empties a slot. Returns the text of the item that was saved for it, if any.
#[tauri::command]
fn unequip(app: AppHandle, state: State<App>, slot: String) -> Result<Option<String>, String> {
    let text = data::unequip(&character_folder(&state)?, &slot)?;
    slot_changed(&app, &slot)?;
    Ok(text)
}

/// Goes back to the item the build has in a slot.
#[tauri::command]
fn use_build_item(app: AppHandle, slot: String) -> Result<(), String> {
    change_slots(&app, |slots| slots.retain(|s| *s != slot))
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
fn place_popup(
    app: AppHandle,
    state: State<App>,
    width: f64,
    height: f64,
    clickable: bool,
) -> (u64, bool) {
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.set_ignore_cursor_events(!clickable);
        windows::let_clicks_activate(&popup, false);
    }
    let cursor = *state.cursor.lock().unwrap();
    let flipped = windows::show_popup(&app, cursor, width, height);
    let id = state.popup_id.fetch_add(1, Ordering::SeqCst) + 1;
    thread::spawn(move || {
        close_on_input(&app, || {
            app.state::<App>().popup_id.load(Ordering::SeqCst) == id
        })
    });
    (id, flipped)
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

/// Its menu is a page of its own, because Windows' classic menus look out of place in Windows 11.
fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = app.default_window_icon().expect("the app has an icon");
    TrayIconBuilder::with_id("tray")
        .icon(icon.clone())
        .tooltip("Exile Workbench")
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                ..
            } = event
            else {
                return;
            };
            match button {
                MouseButton::Left => open_main(app),
                MouseButton::Right => {
                    *app.state::<App>().menu_at.lock().unwrap() = windows::cursor();
                    // The page answers with place_menu once it is up to date.
                    let _ = app.emit_to("menu", "open-menu", ());
                }
                MouseButton::Middle => {}
            }
        })
        .build(app)?;
    Ok(())
}

#[tauri::command]
fn place_menu(app: AppHandle, state: State<App>, width: f64, height: f64, edge: f64) {
    windows::show_menu(&app, *state.menu_at.lock().unwrap(), width, height, edge);
}

#[tauri::command]
fn close_menu(app: AppHandle) {
    if let Some(menu) = app.get_webview_window("menu") {
        windows::hide(&menu);
    }
}

#[tauri::command]
fn choose_in_menu(app: AppHandle, choice: String) {
    // Opens the window first: this app can only do that while its menu is active.
    match choice.as_str() {
        "open" => open_main(&app),
        "update" => {
            open_main(&app);
            // The window checks and shows the answer.
            let _ = app.emit_to("main", "check-updates", ());
        }
        "exit" => app.exit(0),
        _ => {}
    }
    close_menu(app);
}

#[tauri::command]
fn choose_mode(app: AppHandle, state: State<App>, mode: Mode) -> Result<(), String> {
    close_menu(app.clone());
    let settings = state.settings();
    apply_settings(&app, Settings { mode, ..settings })
}

/// EXILE_WORKBENCH_CONFIG lets tests run without touching the real settings.
fn settings_file(identifier: &str) -> PathBuf {
    let folder = match std::env::var_os("EXILE_WORKBENCH_CONFIG") {
        Some(folder) => PathBuf::from(folder),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(identifier),
    };
    folder.join("settings.json")
}

/// Lets tests reach the app's pages at EXILE_WORKBENCH_TEST_PORT. WebView2 has its own setting
/// for this, but ignores it when run as administrator, as GitHub does.
#[cfg(debug_assertions)]
fn open_to_tests(config: &mut tauri::Config) {
    if let Ok(port) = std::env::var("EXILE_WORKBENCH_TEST_PORT") {
        // Tauri leaves out its usual arguments if there are any others.
        let arguments = format!(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
        );
        for window in &mut config.app.windows {
            window.additional_browser_args = Some(arguments.clone());
        }
    }
}

pub fn run() {
    #[allow(unused_mut)] // only debug builds change it
    let mut context = tauri::generate_context!();
    #[cfg(debug_assertions)]
    open_to_tests(context.config_mut());
    let settings_file = settings_file(&context.config().identifier);

    // Must be ready before the pages load, because they ask for it straight away.
    let state = App {
        settings: Mutex::new(Settings::load(&settings_file)),
        default_folder: default_folder(&settings_file),
        history: history::History::load(settings_file.with_file_name("history.json")),
        settings_file,
        synced: Mutex::default(),
        cursor: Mutex::new((0, 0)),
        popup_id: AtomicU64::new(0),
        menu_at: Mutex::default(),
        keyboard_from: Mutex::new(0),
        update: Mutex::default(),
    };
    if let Err(e) = upgrade(&state) {
        eprintln!("{e}");
    }
    reload_build(&state);

    tauri::Builder::default()
        .manage(state)
        .manage(titlebar::SnapArea::default())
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
            choose_folder,
            open_data_folder,
            add_character,
            choose_character,
            get_gear,
            history::get_history,
            history::clear_history,
            equip,
            unequip,
            use_build_item,
            place_menu,
            close_menu,
            choose_in_menu,
            choose_mode,
            titlebar::title_button,
            titlebar::place_maximize_button,
            place_popup,
            resize_popup,
            allow_typing,
            start_typing,
            stop_typing,
            close_popup,
            prices::get_leagues,
            ninja::going_price,
            ninja::price_time,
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
            watch_clipboard(handle.clone());
            watch_game(handle.clone());
            assistant::watch(handle.clone());
            updates::watch(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window keeps the app in the tray.
            if window.label() == "menu" && matches!(event, WindowEvent::Focused(false)) {
                close_menu(window.app_handle().clone());
            }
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
