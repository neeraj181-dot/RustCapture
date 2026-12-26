# RustCapture Feature Roadmap

## Completed (Current Release)
- [x] Modular 9-crate Rust workspace + Tauri v2 + React 19 + TypeScript + Tailwind CSS v4
- [x] Fullscreen, active monitor, active window, and window-list capture (Win32 `BitBlt` + `DWMWA_EXTENDED_FRAME_BOUNDS`)
- [x] Multi-monitor frozen region capture overlay with window snap & live pixel readout
- [x] Scrolling capture (`SendInput` / `WM_VSCROLL`) & row-matching vertical stitcher
- [x] Annotation editor (arrow, rect, ellipse, line, freehand, text, step badges, highlight, blur, pixelate, crop, resize, undo/redo)
- [x] Offline OCR via `Windows.Media.Ocr`
- [x] Screen (MP4/WebM) & two-pass GIF recording via FFmpeg + DirectShow audio detection
- [x] SQLite history (`history.db`), search, favorites, and Explorer reveal
- [x] Custom file naming (`NameParser`) and atomic JSON settings
- [x] Built-in uploaders (Imgur, GitHub Gist, Pastebin, S3 SigV4) + ShareX `.sxcu` custom uploader parser/runner + DPAPI secret storage
- [x] Configurable post-capture workflow presets, global keyboard shortcuts, system tray, and light/dark themes
- [x] GitHub Actions CI workflow (`.github/workflows/ci.yml`) & portable Windows packaging script

## Planned
- [ ] WASAPI system-audio loopback mixing for FFmpeg / native MediaFoundation recording
- [ ] Windows Graphics Capture (WGC) & DXGI Desktop Duplication HDR tone mapping for still capture
- [ ] 3-pass transparent window shadow alpha recovery
- [ ] Linux backend (`grim` / `xdg-desktop-portal` Screenshot & ScreenCast, `wl-clipboard` / `xclip`, `ocrs` / Tesseract)
- [ ] macOS backend (`ScreenCaptureKit`, Apple `Vision` OCR, `NSPasteboard`, Carbon/CGEvent hotkeys)
- [ ] Pin-to-screen floating image windows, color picker, and QR code scanner
