//! Showing windows without taking focus from the game.
//! Tauri's own show() can activate a window, so visibility goes through Win32 here.
//! Don't mix these with WebviewWindow::show/hide: Tauri would lose track of the state.

use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, SetWindowPos,
    ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
};

const CURSOR_GAP: f64 = 24.0;

fn handle(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| h.0 as HWND)
}

pub fn show_quietly(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window) {
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    }
}

pub fn hide(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window) {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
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

/// Shows the popup next to `cursor`, kept inside that monitor. Size is in CSS pixels.
pub fn show_popup(app: &AppHandle, cursor: (i32, i32), width: f64, height: f64) {
    let Some(popup) = app.get_webview_window("popup") else {
        return;
    };
    let (cx, cy) = (cursor.0 as f64, cursor.1 as f64);
    let monitor = app
        .monitor_from_point(cx, cy)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };

    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (area.position.x as f64, area.position.y as f64);
    let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);
    let w = (width * scale).ceil();
    let h = (height * scale).ceil().min(bottom - top);

    let mut x = cx + CURSOR_GAP;
    if x + w > right {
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
