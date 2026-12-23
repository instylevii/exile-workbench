//! Showing windows without taking focus from the game.
//! Tauri's own show() can activate a window, so visibility goes through Win32 here.
//! Don't mix these with WebviewWindow::show/hide: Tauri would lose track of the state.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_ESCAPE, VK_LBUTTON,
    VK_RBUTTON,
};
use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, PeekMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, MSG, PM_REMOVE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNA, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, WM_HOTKEY,
    WS_EX_NOACTIVATE,
};

const CURSOR_GAP: f64 = 24.0;
const CLOSE_HOTKEY: i32 = 1;

pub fn handle(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| h.0 as HWND)
}

pub fn show_quietly(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window) {
        // SW_SHOWNOACTIVATE restores a minimized window, but would also shrink a maximized one.
        unsafe {
            let minimized = IsIconic(hwnd) != 0;
            ShowWindow(
                hwnd,
                if minimized {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_SHOWNA
                },
            );
        }
    }
}

/// Shows a window in front of the others and gives it the keyboard. Only for when the player
/// asks for it: Windows allows it after a click on the tray icon, but not at just any time.
/// Tauri's set_focus() does nothing for a window it thinks is hidden, and it thinks ours are.
pub fn open(window: &WebviewWindow) {
    show_quietly(window);
    if let Some(hwnd) = handle(window) {
        activate(hwnd as isize);
    }
}

pub fn hide(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window) {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

pub fn is_active(window: &WebviewWindow) -> bool {
    handle(window).is_some_and(|hwnd| hwnd == unsafe { GetForegroundWindow() })
}

pub fn active_window() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

/// Whether a click can make a window active, like any other window. It normally can't, so the
/// game keeps the keyboard.
pub fn let_clicks_activate(window: &WebviewWindow, allowed: bool) {
    let Some(hwnd) = handle(window) else { return };
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let never = WS_EX_NOACTIVATE as isize;
        let new = if allowed {
            style & !never
        } else {
            style | never
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
    }
}

/// Makes a window active. Not Tauri's set_focus(): when Windows refuses, that presses Alt to
/// get around it, which the game would receive.
pub fn activate(window: isize) {
    unsafe { SetForegroundWindow(window as HWND) };
}

/// Makes this window active, if a click didn't already.
pub fn take_keyboard(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window).filter(|_| !is_active(window)) {
        activate(hwnd as isize);
    }
}

/// Opens a web address in the default browser. Never pass it anything but a full https address:
/// Windows would run a file or program instead.
pub fn open_in_browser(address: &str) -> bool {
    address.starts_with("https://") && shell("open", address.as_ref())
}

/// Shows a folder in File Explorer. "explore" fails for anything else, so it can't run a file.
pub fn open_folder(folder: &Path) -> bool {
    folder.is_dir() && shell("explore", folder.as_os_str())
}

/// The player's Documents folder, which may be in OneDrive.
pub fn documents() -> Option<PathBuf> {
    let mut found = std::ptr::null_mut();
    unsafe {
        let result = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut found);
        let path = (result == 0).then(|| {
            let length = (0..).take_while(|&i| *found.add(i) != 0).count();
            OsString::from_wide(std::slice::from_raw_parts(found, length)).into()
        });
        CoTaskMemFree(found.cast());
        path
    }
}

fn shell(action: &str, target: &OsStr) -> bool {
    let wide = |text: &OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (action, target) = (wide(action.as_ref()), wide(target));
    let none = std::ptr::null();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            action.as_ptr(),
            target.as_ptr(),
            none,
            none,
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32 // anything lower is an error
}

/// Whether PoE 2 is the active window. The title alone isn't enough: a browser tab or a
/// document about the game has the same one. The program alone would also match PoE 1.
pub fn game_is_active() -> bool {
    let mut title = [0u16; 256];
    let mut path = [0u16; 1024];
    let mut path_length = path.len() as u32;
    let title_length = unsafe {
        let window = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let found = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut path_length);
        CloseHandle(process);
        if found == 0 {
            return false;
        }
        GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32)
    };
    let path = String::from_utf16_lossy(&path[..path_length as usize]).to_lowercase();
    let program = path.rsplit('\\').next().unwrap_or_default();
    let title = String::from_utf16_lossy(&title[..title_length.max(0) as usize]);
    program.starts_with("pathofexile") && title.starts_with("Path of Exile 2")
}

pub fn cursor() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

/// Keeps Esc for this app until dropped, so the game doesn't act on it. The game stays the
/// active window. Belongs to the thread that made it.
pub struct ClaimedEsc;

impl ClaimedEsc {
    /// `None` if another program, or our last popup, still has the key.
    pub fn new() -> Option<Self> {
        let window = std::ptr::null_mut();
        let claimed =
            unsafe { RegisterHotKey(window, CLOSE_HOTKEY, MOD_NOREPEAT, VK_ESCAPE as u32) };
        (claimed != 0).then_some(Self)
    }

    /// Whether it was pressed since the last call.
    pub fn pressed(&self) -> bool {
        let mut message = MSG::default();
        let window = std::ptr::null_mut();
        unsafe { PeekMessageW(&mut message, window, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 }
    }
}

impl Drop for ClaimedEsc {
    fn drop(&mut self) {
        unsafe { UnregisterHotKey(std::ptr::null_mut(), CLOSE_HOTKEY) };
    }
}

/// Notices presses of one key or mouse button, without blocking them.
pub struct Button {
    code: u16,
    was_down: bool,
}

impl Button {
    fn new(code: u16) -> Self {
        // Also clears any press from before now. One already held down doesn't count.
        let was_down = unsafe { GetAsyncKeyState(code as i32) } < 0;
        Self { code, was_down }
    }

    pub fn esc() -> Self {
        Self::new(VK_ESCAPE)
    }

    pub fn is_down(&self) -> bool {
        unsafe { GetAsyncKeyState(self.code as i32) < 0 }
    }

    pub fn mouse() -> [Self; 2] {
        [VK_LBUTTON, VK_RBUTTON].map(Self::new)
    }

    /// Whether it was pressed since the last call.
    pub fn pressed(&mut self) -> bool {
        let state = unsafe { GetAsyncKeyState(self.code as i32) };
        let down = state < 0;
        let tapped = state & 1 != 0; // pressed and let go between two calls
        let pressed = !self.was_down && (down || tapped);
        self.was_down = down;
        pressed
    }
}

pub fn cursor_on(window: &WebviewWindow) -> bool {
    let mut area = RECT::default();
    let found = handle(window).is_some_and(|h| unsafe { GetWindowRect(h, &mut area) } != 0);
    let (x, y) = cursor();
    found && (area.left..area.right).contains(&x) && (area.top..area.bottom).contains(&y)
}

/// Shows the popup next to `cursor`, kept inside that monitor. Size is in CSS pixels.
pub fn show_popup(app: &AppHandle, cursor: (i32, i32), width: f64, height: f64) -> bool {
    let Some(popup) = app.get_webview_window("popup") else {
        return false;
    };
    let (cx, cy) = (cursor.0 as f64, cursor.1 as f64);
    let monitor = app
        .monitor_from_point(cx, cy)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return false;
    };

    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (area.position.x as f64, area.position.y as f64);
    let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);
    let w = (width * scale).ceil();
    let h = (height * scale).ceil().min(bottom - top);

    let mut x = cx + CURSOR_GAP;
    let flipped = x + w > right;
    if flipped {
        x = cx - CURSOR_GAP - w;
    }
    let x = x.max(left);
    let y = (cy + CURSOR_GAP).min(bottom - h).max(top);

    if let Some(hwnd) = handle(&popup) {
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x as i32,
                y as i32,
                w as i32,
                h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
    }
    flipped
}

/// Shows the tray menu above the pointer, or below it if the taskbar is at the top. Its page
/// draws the shadow too, which is `edge` wide on every side.
pub fn show_menu(app: &AppHandle, at: (i32, i32), width: f64, height: f64, edge: f64) {
    let Some(menu) = app.get_webview_window("menu") else {
        return;
    };
    let monitor = app.monitor_from_point(at.0 as f64, at.1 as f64);
    let (Ok(Some(monitor)), Some(hwnd)) = (monitor, handle(&menu)) else {
        return;
    };
    let area = monitor.work_area();
    let (left, top) = (area.position.x, area.position.y);
    let right = left + area.size.width as i32;
    let bottom = top + area.size.height as i32;
    let scale = |size: f64| (size * monitor.scale_factor()).round() as i32;
    let (w, h, edge) = (scale(width), scale(height), scale(edge));
    // Where the menu itself goes, then its window with the shadow around it.
    let (menu_w, menu_h) = (w - 2 * edge, h - 2 * edge);
    let x = at.0.min(right - menu_w).max(left) - edge;
    let above = at.1 - menu_h;
    let y = if above >= top { above } else { at.1 };
    let y = y.min(bottom - menu_h).max(top) - edge;
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW) };
    activate(hwnd as isize);
}

/// Starts the main window on a second monitor when there is one.
pub fn move_to_second_monitor(window: &WebviewWindow) {
    let (Ok(monitors), Ok(Some(primary))) = (window.available_monitors(), window.primary_monitor())
    else {
        return;
    };
    if let Some(second) = monitors.iter().find(|m| m.position() != primary.position()) {
        let origin = second.work_area().position;
        let _ = window.set_position(PhysicalPosition::new(origin.x + 40, origin.y + 40));
    }
}
