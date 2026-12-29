use windows::core::{w, Result};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowExW, FindWindowW,
    GetSystemMetrics, RegisterClassW, SendMessageTimeoutW, SetParent, SetWindowPos, ShowWindow,
    SMTO_NORMAL, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SW_SHOW, WM_ERASEBKGND, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

const WALLPAPER_CLASS_NAME: windows::core::PCWSTR = w!("RustLiveWallpaperSurface");

struct EnumState {
    workerw: HWND,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let shell_view = FindWindowExW(hwnd, None, w!("SHELLDLL_DefView"), None);
    if let Ok(view) = shell_view {
        if !view.0.is_null() {
            if let Ok(next_worker) = FindWindowExW(None, hwnd, w!("WorkerW"), None) {
                if !next_worker.0.is_null() {
                    let state = &mut *(lparam.0 as *mut EnumState);
                    state.workerw = next_worker;
                    return BOOL(0);
                }
            }
        }
    }
    BOOL(1)
}

pub fn find_workerw() -> Option<HWND> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        if progman.0.is_null() {
            return None;
        }

        let mut _result: usize = 0;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0x0D),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            Some(&mut _result),
        );
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0x0D),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            Some(&mut _result),
        );

        let mut state = EnumState {
            workerw: HWND::default(),
        };
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut state as *mut EnumState as isize),
        );

        if !state.workerw.0.is_null() {
            return Some(state.workerw);
        }

        if let Ok(child_worker) = FindWindowExW(progman, None, w!("WorkerW"), None) {
            if !child_worker.0.is_null() {
                return Some(child_worker);
            }
        }

        Some(progman)
    }
}

unsafe extern "system" fn wallpaper_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn create_wallpaper_window() -> Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wallpaper_wndproc),
            hInstance: hinstance.into(),
            lpszClassName: WALLPAPER_CLASS_NAME,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            WALLPAPER_CLASS_NAME,
            w!("RustLiveWallpaper"),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            width,
            height,
            None,
            None,
            hinstance,
            None,
        )?;

        if let Some(workerw) = find_workerw() {
            let _ = SetParent(hwnd, workerw);
        }

        let _ = SetWindowPos(hwnd, None, 0, 0, width, height, SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        Ok(hwnd)
    }
}

pub fn destroy_wallpaper_window(hwnd: HWND) {
    unsafe {
        if !hwnd.0.is_null() {
            let _ = DestroyWindow(hwnd);
        }
    }
}
