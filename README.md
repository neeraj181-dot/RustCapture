# RustCapture

**RustCapture** is a modern, lightweight, open-source alternative to [ShareX](https://github.com/ShareX/ShareX) written in **Rust**, **Tauri v2**, **React**, **TypeScript**, and **Tailwind CSS** — with **zero C# or .NET runtime dependency**.

> **License & Attribution:** RustCapture is licensed under the **GNU General Public License v3.0** (`LICENSE`), matching ShareX. File-naming token semantics (`NameParser`), scrolling row-stitching logic, and `.sxcu` custom uploader compatibility are adapted from ShareX (`Copyright (c) 2007-2026 ShareX Team`). The original ShareX source is preserved untouched outside this directory.

---

## Implemented Features

### Screen Capture & Scrolling
- **Fullscreen** (`BitBlt` virtual desktop capture across monitors)
- **Active Monitor** (display under cursor)
- **Region Capture Overlay** (frozen virtual-desktop backdrop, window-hover auto-snap via `EnumWindows` + `DwmGetWindowAttribute`, live pixel crosshair & `W × H` readout)
- **Active Window & Specific Window Picker** (`DWMWA_EXTENDED_FRAME_BOUNDS` + optional cursor inclusion)
- **Scrolling Capture** (`SendInput` / `WM_VSCROLL` automation + row-matching vertical stitcher ignoring scrollbar margins and fixed footers)

### Image Editing & Redaction
- **Interactive Annotation Editor**: Arrow, Rectangle, Ellipse, Line, Freehand, Text, Step Counter (`1, 2, 3...`), Highlighter, Gaussian Blur redaction, Block Pixelate redaction, Drag-to-Crop, and Aspect-Aware Resize
- **Undo / Redo** (`Ctrl+Z` / `Ctrl+Y`), zoom/fit controls, and direct clipboard/disk export
- **Pure-Rust Image Engine** (`crates/rustcapture-image`): Crop, Lanczos3 resize, edge-padded Gaussian blur, block pixelate, spotlight, shapes, and PNG/JPEG/WebP/BMP encoding

### Offline OCR & Screen/GIF Recording
- **Offline OCR** (`crates/rustcapture-ocr`): Native `Windows.Media.Ocr` engine with zero bundled multi-MB models and language pack selection
- **Screen & GIF Recording** (`crates/rustcapture-recording`): FFmpeg-backed MP4 (`libx264`/`libx265`/`h264_nvenc`), WebM (`libvpx-vp9`), DirectShow audio input enumeration, and ShareX-style two-pass `palettegen` + `paletteuse` GIF pipeline

### Workflows, Uploaders, History & Shell
- **SQLite History** (`crates/rustcapture-storage`): WAL-mode `history.db`, full-text search across filenames, window titles, OCR text, and URLs, favorites, and Explorer reveal
- **Uploaders & `.sxcu`** (`crates/rustcapture-uploaders`): Built-in **Imgur**, **GitHub Gist**, **Pastebin**, **S3-compatible (AWS S3 / Cloudflare R2 / MinIO SigV4)**, and **ShareX `.sxcu` custom uploaders** (`{json:...}`, `{regex:...}`, `{header:...}`, `{response}`)
- **DPAPI Secret Protection**: Credentials encrypted at rest using Win32 `CryptProtectData`
- **Custom File Naming**: ShareX-compatible `%y`, `%mo`, `%d`, `%h`, `%mi`, `%s`, `%t`, `%pn`, `%width`, `%height`, `%i`, `%rn{n}`, `%ra{n}`, `%rx{n}`, `%guid` tokens
- **System Tray & Global Shortcuts**: Minimize-to-tray, tray capture menu, and configurable global shortcuts
- **Dual Themes**: Obsidian Dark (`dark`) and Drafting Vellum (`light`)

---

## Architecture

```text
RustCapture/
├── crates/
│   ├── rustcapture-core        # Models, errors, NameParser, settings & workflow types
│   ├── rustcapture-capture     # CaptureBackend trait, Win32 GDI/DWM, clipboard, scrolling stitcher
│   ├── rustcapture-image       # Crop, Lanczos3 resize, blur, pixelate, annotations, encoding
│   ├── rustcapture-ocr         # Windows.Media.Ocr offline text recognition
│   ├── rustcapture-recording   # FFmpeg discovery, DirectShow audio devices, MP4/WebM/GIF
│   ├── rustcapture-storage     # SQLite history store, atomic JSON settings, Win32 DPAPI
│   ├── rustcapture-uploaders   # Imgur, Gist, Pastebin, S3 SigV4, ShareX .sxcu engine
│   └── rustcapture-workflows   # Post-capture pipeline orchestrator
├── src-tauri/                  # Tauri v2 host, IPC commands, tray, shortcuts, overlay window
└── src/                        # React 19 + TypeScript + Tailwind CSS v4 frontend
```

---

## Measured Performance (Windows x64 Release Build)

Measured locally on Windows (`1536×864` display, `rustcapture-app.exe` compiled with `lto = "thin"`, `strip = true`, `x86_64-pc-windows-gnu`):

| Metric | Measured Result | Notes |
| --- | --- | --- |
| Release Executable Size | `15.40 MB` (`15,398,400` bytes) | Plus `WebView2Loader.dll` (`160,880` bytes) |
| Rust Host RAM (3s idle) | `41.37 MB` Working Set / `6.04 MB` Private | `0.203 s` CPU time during startup |
| WebView2 Renderer Child | `106.62 MB` Working Set | `msedgewebview2.exe` while main window open |
| Fullscreen Capture (`1536×864`) | `32.57 ms` | Win32 GDI `BitBlt` + BGRA→RGBA |
| PNG / JPEG Encode (`1536×864`) | `4.36 ms` (PNG) / `34.33 ms` (JPEG) | Pure-Rust `image` crate |
| Offline OCR (`Windows.Media.Ocr`) | `91.85 ms` | `en-US`, 56 lines / 457 chars recognized |

> *Note:* Direct side-by-side runtime numbers for ShareX v22 (.NET 11) were not measured because neither the .NET 11 SDK nor a compiled ShareX binary was installed on this machine.

---

## Building from Source

### Prerequisites
- **Rust** (stable, edition 2021): `winget install Rustlang.Rustup`
- **C/C++ Toolchain (Windows)**: Visual Studio Build Tools (`x86_64-pc-windows-msvc`) or WinLibs MinGW-w64 UCRT (`x86_64-pc-windows-gnu`)
- **Node.js 20+** and `npm`
- **FFmpeg** (optional, required for video/GIF recording): `winget install Gyan.FFmpeg`

### Commands

```powershell
# Install frontend dependencies
npm install

# Run unit and integration tests across all 9 crates
cargo test --workspace

# Run interactive capture/encode/OCR benchmark on desktop
cargo test -p rustcapture-workflows --release -- --ignored --nocapture

# Build production UI & release binary
npm run build
cargo build --release --bin rustcapture-app

# Create portable Windows distribution zip
.\scripts\package-portable.ps1

# Build NSIS/MSI installer (requires network access for NSIS download or pre-cached NSIS)
npx tauri build --bundles nsis,msi
```

---

## Known Limitations & Unfinished Items

1. **Cross-Platform Backends**: Linux (`X11` / `Wayland` portals) and macOS (`ScreenCaptureKit` / `Vision`) capture, OCR, and recording backends are currently stubbed behind trait boundaries (`CaptureError::Unsupported`) — Windows is implemented first.
2. **System Audio Loopback**: FFmpeg DirectShow microphone/audio device selection is implemented; WASAPI system loopback capture (`recording_system_audio`) is not yet wired.
3. **DXGI HDR Tone Mapping & Transparent Window Alpha**: Still capture currently uses Win32 `BitBlt` + `DWMWA_EXTENDED_FRAME_BOUNDS`; DXGI Desktop Duplication HDR tone mapping and 3-pass transparent shadow alpha extraction are planned on the [Roadmap](ROADMAP.md).
4. **Local NSIS Bundle**: Local `npx tauri build --bundles nsis` timed out downloading `nsis-3.13.zip` from GitHub in this environment; GitHub Actions CI handles NSIS/MSI packaging, while `scripts/package-portable.ps1` produces the portable Windows distribution locally.
