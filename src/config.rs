use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const APP_DIR_NAME: &str = "RustLiveWallpaper";
const CONFIG_FILE_NAME: &str = "config.txt";
const RUN_KEY_PATH: windows::core::PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: windows::core::PCWSTR = w!("RustLiveWallpaper");

pub fn config_path() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(APP_DIR_NAME).join(CONFIG_FILE_NAME))
}

pub fn load_video_path() -> Option<String> {
    let path = config_path()?;
    let contents = fs::read_to_string(path).ok()?;
    let trimmed = contents.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn save_video_path(video_path: &str) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "APPDATA environment variable not set.".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config folder: {e}"))?;
    }
    fs::write(&path, video_path.trim()).map_err(|e| format!("Failed to write config file: {e}"))
}

pub fn is_supported_video(path: &str) -> bool {
    match Path::new(path).extension().and_then(|e| e.to_str()) {
        Some(ext) => matches!(ext.to_ascii_lowercase().as_str(), "mp4" | "mkv" | "mov"),
        None => false,
    }
}

pub fn is_startup_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return false;
        }
        let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, None) == ERROR_SUCCESS;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_startup_enabled(enable: bool) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_WRITE, &mut hkey);
        if status != ERROR_SUCCESS {
            return Err(format!("Failed to open Run registry key: {status:?}"));
        }

        let result = if enable {
            let exe_path = env::current_exe()
                .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
            let command = format!("\"{}\" --background", exe_path.display());
            let wide: Vec<u16> = HSTRING::from(command).as_wide().iter().copied().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);

            let res = RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes));
            if res == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("Failed to write Run registry value: {res:?}"))
            }
        } else {
            let res = RegDeleteValueW(hkey, RUN_VALUE_NAME);
            if res == ERROR_SUCCESS || res == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("Failed to delete Run registry value: {res:?}"))
            }
        };

        let _ = RegCloseKey(hkey);
        result
    }
}
