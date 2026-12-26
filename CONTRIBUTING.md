# Contributing to RustCapture

Thank you for contributing to **RustCapture**!

## Development Prerequisites

- **Rust**: Stable toolchain (`rustup`, 2021 edition). On Windows, either MSVC (`x86_64-pc-windows-msvc` via Visual Studio Build Tools) or MinGW-w64 UCRT (`x86_64-pc-windows-gnu` via WinLibs).
- **Node.js**: 20+ and `npm`.
- **FFmpeg**: Available on `PATH` for screen/GIF recording (`winget install Gyan.FFmpeg` on Windows).
- **WebView2 Runtime**: Pre-installed on Windows 10/11.

## Project Structure

- `crates/rustcapture-core` — Shared domain models, errors, `NameParser`, workflow config types.
- `crates/rustcapture-capture` — Platform capture traits, Win32 GDI/DWM capture, clipboard, scrolling capture stitcher.
- `crates/rustcapture-image` — Pure-Rust crop, resize, blur, pixelate, annotation flattening, encoding.
- `crates/rustcapture-ocr` — Offline OCR via `Windows.Media.Ocr`.
- `crates/rustcapture-recording` — FFmpeg discovery, DirectShow audio detection, MP4/WebM/2-pass GIF recording.
- `crates/rustcapture-storage` — SQLite history (`rusqlite`), atomic JSON settings, Win32 DPAPI secret protection.
- `crates/rustcapture-uploaders` — Imgur, GitHub Gist, Pastebin, S3-compatible SigV4, and ShareX `.sxcu` custom uploaders.
- `crates/rustcapture-workflows` — Post-capture task orchestrator.
- `src-tauri/` — Tauri v2 desktop shell, IPC commands, tray icon, global shortcuts, region overlay window.
- `src/` — React + TypeScript + Tailwind CSS UI.

## Verification Checklist

Before opening a pull request, run:

```powershell
npm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Licensing

RustCapture is licensed under the **GNU General Public License v3.0** (`LICENSE`).
Portions of architecture, file-naming tokens (`NameParser`), scrolling stitcher logic, and `.sxcu` custom uploader compatibility are adapted from [ShareX](https://github.com/ShareX/ShareX) (`Copyright (c) 2007-2026 ShareX Team`, GPL-3.0). All contributions must be compatible with GPL-3.0.
