#![windows_subsystem = "windows"]

mod config;
mod desktop;
mod player;
mod tray;
mod ui;

use std::env;
use std::path::Path;
use ui::{AppState, TIMER_AUTO_PAUSE, TIMER_RENDER};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Media::MediaFoundation::{MFShutdown, MFStartup, MFSTARTUP_FULL, MF_VERSION};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, KillTimer, SetTimer,
    ShowWindow, TranslateMessage, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
};

fn is_shell_or_own_window(hwnd: HWND, ui_hwnd: HWND, wallpaper_hwnd: HWND) -> bool {
    if hwnd.0.is_null() || hwnd == ui_hwnd || hwnd == wallpaper_hwnd {
        return true;
    }
    unsafe {
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class_buf) as usize;
        if len == 0 {
            return true;
        }
        let name = String::from_utf16_lossy(&class_buf[..len]);
        matches!(
            name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }
}

fn should_auto_pause(ui_hwnd: HWND, wallpaper_hwnd: HWND) -> bool {
    unsafe {
        let mut power = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut power).is_ok() && power.ACLineStatus == 0 {
            return true;
        }

        let fg = GetForegroundWindow();
        if is_shell_or_own_window(fg, ui_hwnd, wallpaper_hwnd) {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        if IsZoomed(fg).as_bool() {
            return true;
        }

        let mut rect = RECT::default();
        if GetWindowRect(fg, &mut rect).is_ok() {
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let covers_screen =
                rect.left <= 0 && rect.top <= 0 && rect.right >= screen_w && rect.bottom >= screen_h;
            if covers_screen {
                return true;
            }
        }

        false
    }
}

fn on_auto_pause_tick(ui_hwnd: HWND, state: &mut AppState) {
    let pause = should_auto_pause(ui_hwnd, state.wallpaper_hwnd);
    state.player.set_auto_paused(pause);
}

fn main() {
    let start_in_background = env::args().any(|arg| arg == "--background");

    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() {
            CoUninitialize();
            return;
        }
    }

    let wallpaper_hwnd = match desktop::create_wallpaper_window() {
        Ok(h) => h,
        Err(_) => {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
            return;
        }
    };

    let mut player = match player::VideoPlayer::new(wallpaper_hwnd) {
        Ok(p) => p,
        Err(_) => {
            desktop::destroy_wallpaper_window(wallpaper_hwnd);
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
            return;
        }
    };

    let saved_path = config::load_video_path();
    if let Some(ref path) = saved_path {
        if Path::new(path).exists() {
            let _ = player.load_and_play(path);
        }
    }

    let mut state = Box::new(AppState {
        wallpaper_hwnd,
        path_label: HWND::default(),
        startup_checkbox: HWND::default(),
        selected_path: saved_path,
        player,
        on_auto_pause_tick,
    });

    let ui_hwnd = match ui::create_control_window(&mut state) {
        Ok(h) => h,
        Err(_) => {
            drop(state);
            desktop::destroy_wallpaper_window(wallpaper_hwnd);
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
            return;
        }
    };

    tray::add_tray_icon(ui_hwnd);

    unsafe {
        let _ = SetTimer(ui_hwnd, TIMER_AUTO_PAUSE, 250, None);
        let _ = SetTimer(ui_hwnd, TIMER_RENDER, 16, None);

        if !start_in_background {
            let _ = ShowWindow(ui_hwnd, SW_SHOW);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = KillTimer(ui_hwnd, TIMER_AUTO_PAUSE);
        let _ = KillTimer(ui_hwnd, TIMER_RENDER);
        tray::remove_tray_icon(ui_hwnd);
        let _ = DestroyWindow(ui_hwnd);
    }

    drop(state);
    desktop::destroy_wallpaper_window(wallpaper_hwnd);

    unsafe {
        let _ = MFShutdown();
        CoUninitialize();
    }
}
