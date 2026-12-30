# Rust Live Wallpaper (v1)

An ultra-lightweight (~155 KB binary, ~40 MB RAM), zero-external-DLL live video wallpaper application for Windows 10/11 written in Rust using native Win32, Direct3D 11, DXGI, and Windows Media Foundation APIs (`windows` v0.58).

## Features
- **Zero external dependencies:** No `libmpv`, `ffmpeg`, or WebView/Chromium.
- **Hardware-accelerated playback:** Uses `IMFMediaEngine` + `ID3D11Device` + `IDXGISwapChain1` + `IMFDXGIDeviceManager` in frame-server mode, muted and looping seamlessly.
- **Desktop integration:** Attaches behind desktop icons via `Progman` (`0x052C`) / `WorkerW` with a Windows 11 24H2+ fallback.
- **Control window:** Drag-and-drop or browse for `.mp4`, `.mkv`, or `.mov` files, save config to `%APPDATA%\RustLiveWallpaper\config.txt`, and toggle Windows startup.
- **Smart auto-pause:** Pauses automatically when covered by a maximized/fullscreen window. See **Releases** below to choose between battery-pause (`v0.1.0`) or always-play on battery (`v0.1.1`).
- **System tray:** Closing the window hides it to the tray; double-click to reopen, or right-click for *Open Settings*, *Pause / Resume*, and *Exit*.

## Which Release Should I Download?

Pick whichever build fits your setup from the **Releases** section on the right:

| Release | Battery Behavior | Fullscreen / Maximized Auto-Pause | Best For |
| :--- | :--- | :--- | :--- |
| **`v0.1.1`** *(Latest)* | **Keeps playing** on battery | Yes | Users who want the wallpaper running even when unplugged |
| **`v0.1.0`** | **Auto-pauses** on battery | Yes | Laptop users who want maximum battery savings |

## Measured Footprint (Idle / Backgrounded)
- **Binary size:** ~155 KB (`cargo build --release` with `lto = true`, `opt-level = "z"`, `strip = true`)
- **Memory:** ~46 MB working set (~39 MB private memory)
- **CPU:** ~0.04%–0.08% (8 logical cores)

## Build & Run

```powershell
cargo build --release
.\target\release\rust-live-wallpaper.exe
```

Launch silently to the system tray:

```powershell
.\target\release\rust-live-wallpaper.exe --background
```

## Project Structure

```text
├── Cargo.toml
└── src/
    ├── main.rs      # Entry point, CLI (--background), COM/MF init, message loop & auto-pause
    ├── config.rs    # %APPDATA%\RustLiveWallpaper\config.txt & HKCU Run registry toggle
    ├── desktop.rs   # Progman (0x052C) / WorkerW discovery (with Win11 24H2 fallback)
    ├── player.rs    # IMFMediaEngine + D3D11 + DXGI swap chain playback
    ├── tray.rs      # Shell_NotifyIconW system tray icon & context menu
    └── ui.rs        # 420x240 native Win32 control window
```

## Windows 11 24H2+ Note
Windows 11 24H2 refactored the desktop hierarchy so `SHELLDLL_DefView` and `WorkerW` can sit as children inside `Progman` instead of top-level siblings. `src/desktop.rs` checks the classic top-level sibling `WorkerW` first and falls back to `FindWindowExW(progman, None, w!("WorkerW"), None)` and then `progman`.

For `.mkv` / HEVC playback, install Microsoft's free HEVC / Web Media Extensions from the Microsoft Store, since Media Foundation uses OS-installed codecs.

## Credits
Built with assistance from **Google Gemini**.
