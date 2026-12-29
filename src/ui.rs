use crate::config;
use crate::player::VideoPlayer;
use crate::tray::{self, ID_TRAY_EXIT, ID_TRAY_OPEN, ID_TRAY_PAUSE_RESUME, WM_TRAYICON};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows::core::{w, HSTRING, PWSTR, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, COLOR_BTNFACE, DEFAULT_GUI_FONT, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW, LoadIconW, MessageBoxW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, GWLP_USERDATA, HMENU, IDC_ARROW, IDI_APPLICATION, MB_ICONERROR, MB_OK,
    SW_HIDE, SW_SHOW, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_DROPFILES, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_CAPTION,
    WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU, WS_VISIBLE,
};

const UI_CLASS_NAME: windows::core::PCWSTR = w!("RustLiveWallpaperControlUI");

const SS_LEFT: u32 = 0x0000;
const SS_PATHELLIPSIS: u32 = 0x8000;

pub const ID_BROWSE_BTN: usize = 1001;
pub const ID_APPLY_BTN: usize = 1002;
pub const ID_STARTUP_CHK: usize = 1003;

const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;

pub const TIMER_AUTO_PAUSE: usize = 1;
pub const TIMER_RENDER: usize = 2;

pub struct AppState {
    pub wallpaper_hwnd: HWND,
    pub path_label: HWND,
    pub startup_checkbox: HWND,
    pub selected_path: Option<String>,
    pub player: VideoPlayer,
    pub on_auto_pause_tick: fn(HWND, &mut AppState),
}

fn browse_for_video(owner: HWND) -> Option<String> {
    unsafe {
        let mut buffer = vec![0u16; 1024];
        let filter: Vec<u16> = "Video Files (*.mp4;*.mkv;*.mov)\0*.mp4;*.mkv;*.mov\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: windows::core::PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(buffer.as_mut_ptr()),
            nMaxFile: buffer.len() as u32,
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
            ..Default::default()
        };

        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            Some(OsString::from_wide(&buffer[..len]).to_string_lossy().into_owned())
        } else {
            None
        }
    }
}

fn read_dropped_file(hdrop: HDROP) -> Option<String> {
    unsafe {
        let len = DragQueryFileW(hdrop, 0, None);
        if len == 0 {
            DragFinish(hdrop);
            return None;
        }
        let mut buf = vec![0u16; len as usize + 1];
        DragQueryFileW(hdrop, 0, Some(&mut buf));
        DragFinish(hdrop);
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(OsString::from_wide(&buf[..end]).to_string_lossy().into_owned())
    }
}

fn update_selected_label(state: &mut AppState, path: String) {
    state.selected_path = Some(path.clone());
    unsafe {
        let wide = HSTRING::from(path);
        let _ = SetWindowTextW(state.path_label, &wide);
    }
}

fn show_error(hwnd: HWND, message: &str) {
    unsafe {
        let msg = HSTRING::from(message);
        let _ = MessageBoxW(hwnd, &msg, w!("Rust Live Wallpaper"), MB_OK | MB_ICONERROR);
    }
}

unsafe extern "system" fn ui_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;

    match msg {
        WM_CREATE => {
            DragAcceptFiles(hwnd, true);
            LRESULT(0)
        }
        WM_DROPFILES => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                let hdrop = HDROP(wparam.0 as _);
                if let Some(path) = read_dropped_file(hdrop) {
                    if config::is_supported_video(&path) {
                        update_selected_label(state, path);
                    } else {
                        show_error(hwnd, "Please drop a .mp4, .mkv, or .mov video file.");
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                let id = wparam.0 & 0xFFFF;
                match id {
                    ID_BROWSE_BTN => {
                        if let Some(path) = browse_for_video(hwnd) {
                            update_selected_label(state, path);
                        }
                    }
                    ID_APPLY_BTN => {
                        if let Some(path) = state.selected_path.clone() {
                            if let Err(err) = config::save_video_path(&path) {
                                show_error(hwnd, &err);
                            } else if let Err(err) = state.player.load_and_play(&path) {
                                show_error(hwnd, &format!("Failed to load video: {err}"));
                            }
                        } else {
                            show_error(hwnd, "Select or drop a video file first.");
                        }
                    }
                    ID_STARTUP_CHK => {
                        let checked = SendMessageW(state.startup_checkbox, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;
                        if let Err(err) = config::set_startup_enabled(checked) {
                            show_error(hwnd, &err);
                        }
                    }
                    ID_TRAY_OPEN => {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = SetForegroundWindow(hwnd);
                    }
                    ID_TRAY_PAUSE_RESUME => {
                        state.player.toggle_manual_pause();
                    }
                    ID_TRAY_EXIT => {
                        tray::remove_tray_icon(hwnd);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                match lparam.0 as u32 {
                    WM_LBUTTONDBLCLK => {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = SetForegroundWindow(hwnd);
                    }
                    WM_RBUTTONUP => {
                        tray::show_context_menu(hwnd, state.player.is_manually_paused());
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if !state_ptr.is_null() {
                let state = &mut *state_ptr;
                match wparam.0 {
                    TIMER_AUTO_PAUSE => (state.on_auto_pause_tick)(hwnd, state),
                    TIMER_RENDER => state.player.render_frame(),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn create_control_window(state: &mut AppState) -> Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(ui_wndproc),
            hInstance: hinstance.into(),
            hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as _),
            lpszClassName: UI_CLASS_NAME,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            UI_CLASS_NAME,
            w!("Rust Live Wallpaper"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            120,
            120,
            420,
            240,
            None,
            None,
            hinstance,
            None,
        )?;

        let font = GetStockObject(DEFAULT_GUI_FONT);
        let apply_font = |ctrl: HWND| {
            let _ = SendMessageW(ctrl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        };

        let hint = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Drop a .mp4, .mkv, or .mov file anywhere on this window:"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_LEFT),
            16,
            16,
            372,
            20,
            hwnd,
            None,
            hinstance,
            None,
        )?;
        apply_font(hint);

        let initial_text = state
            .selected_path
            .as_deref()
            .unwrap_or("No video selected");
        let path_label = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            &HSTRING::from(initial_text),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_PATHELLIPSIS),
            16,
            44,
            372,
            24,
            hwnd,
            None,
            hinstance,
            None,
        )?;
        apply_font(path_label);

        let browse_btn = CreateWindowExW(
            Default::default(),
            w!("BUTTON"),
            w!("Browse..."),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            80,
            110,
            30,
            hwnd,
            HMENU(ID_BROWSE_BTN as _),
            hinstance,
            None,
        )?;
        apply_font(browse_btn);

        let apply_btn = CreateWindowExW(
            Default::default(),
            w!("BUTTON"),
            w!("Apply"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            278,
            80,
            110,
            30,
            hwnd,
            HMENU(ID_APPLY_BTN as _),
            hinstance,
            None,
        )?;
        apply_font(apply_btn);

        let startup_chk = CreateWindowExW(
            Default::default(),
            w!("BUTTON"),
            w!("Run at Windows Startup"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            16,
            132,
            240,
            24,
            hwnd,
            HMENU(ID_STARTUP_CHK as _),
            hinstance,
            None,
        )?;
        apply_font(startup_chk);

        let check_state = if config::is_startup_enabled() {
            BST_CHECKED
        } else {
            BST_UNCHECKED
        };
        let _ = SendMessageW(startup_chk, BM_SETCHECK, WPARAM(check_state), LPARAM(0));

        state.path_label = path_label;
        state.startup_checkbox = startup_chk;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as *mut AppState as isize);

        Ok(hwnd)
    }
}
