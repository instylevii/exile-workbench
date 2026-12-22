//! The main window's title bar is part of its page, to be taller than a classic one. This does
//! what Windows' own buttons do. See Microsoft's guidance for custom title bars:
//! https://learn.microsoft.com/windows/apps/design/basics/titlebar-design

use crate::windows::handle;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetParent, IsZoomed, PostMessageW, RegisterClassW,
    SetWindowPos, HTMAXBUTTON, HWND_TOP, SC_CLOSE, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE,
    SC_RESTORE, SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_ERASEBKGND, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
    WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SYSCOMMAND, WNDCLASSW,
    WS_CHILD, WS_CLIPSIBLINGS,
};

/// An invisible window over the page's maximize button. Windows only shows its snap layouts
/// over something that says it is a maximize button, which a page can't do.
#[derive(Default)]
pub struct SnapArea(OnceLock<isize>);

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The mouse button went down on the area, so letting go there is a click.
static PRESSED: AtomicBool = AtomicBool::new(false);

/// The page can't see the pointer under the invisible window, so it is told.
fn show_state(state: &str) {
    if let Some(app) = APP.get() {
        let _ = app.emit_to("main", "maximize-state", state);
    }
}

fn send(hwnd: HWND, command: u32, detail: LPARAM) {
    unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, detail) };
}

fn toggle_maximized(hwnd: HWND) {
    let maximized = unsafe { IsZoomed(hwnd) } != 0;
    send(hwnd, if maximized { SC_RESTORE } else { SC_MAXIMIZE }, 0);
}

unsafe extern "system" fn snap_area(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => return HTMAXBUTTON as LRESULT,
        WM_NCMOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            show_state("hover");
        }
        WM_NCMOUSELEAVE => {
            PRESSED.store(false, Relaxed);
            show_state("");
        }
        // Never painted, so the page's button shows through.
        WM_ERASEBKGND => return 1,
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            PRESSED.store(true, Relaxed);
            show_state("pressed");
            return 0; // Windows would draw its own old button
        }
        WM_NCLBUTTONUP => {
            if PRESSED.swap(false, Relaxed) {
                show_state("");
                toggle_maximized(GetParent(hwnd));
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

fn create_snap_area(parent: HWND) -> isize {
    let class: Vec<u16> = "ExileWorkbenchSnapArea\0".encode_utf16().collect();
    unsafe {
        let details = WNDCLASSW {
            lpfnWndProc: Some(snap_area),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&details);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            parent,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        hwnd as isize
    }
}

/// Called when the page has drawn its maximize button, and whenever that moves. Returns
/// whether the window is maximized.
#[tauri::command]
pub fn place_maximize_button(
    window: WebviewWindow,
    area: State<SnapArea>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> bool {
    let Some(parent) = handle(&window) else {
        return false;
    };
    let _ = APP.set(window.app_handle().clone());
    let hwnd = *area.0.get_or_init(|| create_snap_area(parent)) as HWND;
    let scale = window.scale_factor().unwrap_or(1.0);
    let [x, y, w, h] = [x, y, width, height].map(|v| (v * scale).round() as i32);
    let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    unsafe {
        SetWindowPos(hwnd, HWND_TOP, x, y, w, h, flags);
        IsZoomed(parent) != 0
    }
}

#[tauri::command]
pub fn title_button(window: WebviewWindow, button: String) {
    let Some(hwnd) = handle(&window) else { return };
    match button.as_str() {
        "minimize" => send(hwnd, SC_MINIMIZE, 0),
        "maximize" => toggle_maximized(hwnd),
        "close" => send(hwnd, SC_CLOSE, 0),
        // The same as Alt+Space.
        "menu" => send(hwnd, SC_KEYMENU, ' ' as LPARAM),
        _ => {}
    }
}
