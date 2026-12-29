/*
 * Windows screen & window capture backend using Win32 GDI/DWM
 * (inspired by ShareX.Platform.Windows, Copyright (c) 2007-2026 ShareX Team, GPL-3.0).
 */

use crate::scrolling::ScrollMethod;
use crate::{CaptureBackend, CaptureFrame};
use rustcapture_core::{CaptureError, MonitorInfo, Rect, Result, WindowInfo};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use windows::core::PWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GdiFlush, GetDC, GetMonitorInfoW, MonitorFromPoint, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HDC,
    HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY, VK_DOWN, VK_HOME, VK_NEXT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, EnumWindows, GetClassNameW, GetClientRect, GetCursorInfo, GetCursorPos,
    GetForegroundWindow, GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    SetForegroundWindow, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, GWL_EXSTYLE, ICONINFO, SB_LINEDOWN,
    SB_TOP, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WHEEL_DELTA, WM_VSCROLL, WS_EX_TOOLWINDOW,
};

pub struct WindowsCaptureBackend;

impl WindowsCaptureBackend {
    pub fn new() -> Self {
        Self
    }

    pub fn focus_and_bounds(&self, handle: isize) -> Result<Rect> {
        let hwnd = HWND(handle as *mut c_void);
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            Ok(window_bounds(hwnd))
        }
    }
}

impl Default for WindowsCaptureBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl CaptureBackend for WindowsCaptureBackend {
    fn monitors(&self) -> Result<Vec<MonitorInfo>> {
        let mut list: Vec<MonitorInfo> = Vec::new();
        unsafe extern "system" fn enum_proc(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
            let mut info: MONITORINFOEXW = zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
                let r = info.monitorInfo.rcMonitor;
                let w = info.monitorInfo.rcWork;
                let name_len = info
                    .szDevice
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDevice.len());
                let name = String::from_utf16_lossy(&info.szDevice[..name_len]);
                let is_primary = (info.monitorInfo.dwFlags & 1) != 0;
                list.push(MonitorInfo {
                    id: format!("mon-{}", list.len() + 1),
                    name,
                    bounds: Rect::new(
                        r.left,
                        r.top,
                        (r.right - r.left).max(0) as u32,
                        (r.bottom - r.top).max(0) as u32,
                    ),
                    work_area: Rect::new(
                        w.left,
                        w.top,
                        (w.right - w.left).max(0) as u32,
                        (w.bottom - w.top).max(0) as u32,
                    ),
                    scale_factor: 1.0,
                    is_primary,
                });
            }
            BOOL(1)
        }

        unsafe {
            let ptr = &mut list as *mut Vec<MonitorInfo> as isize;
            let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_proc), LPARAM(ptr));
        }

        if list.is_empty() {
            return Err(CaptureError::CaptureFailed("No monitors detected".into()));
        }
        Ok(list)
    }

    fn virtual_screen_bounds(&self) -> Result<Rect> {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w <= 0 || h <= 0 {
                return Err(CaptureError::CaptureFailed(
                    "Invalid virtual screen dimensions".into(),
                ));
            }
            Ok(Rect::new(x, y, w as u32, h as u32))
        }
    }

    fn active_window(&self) -> Result<WindowInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return Err(CaptureError::CaptureFailed(
                    "No active foreground window".into(),
                ));
            }
            Ok(read_window_info(hwnd))
        }
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>> {
        let mut windows: Vec<WindowInfo> = Vec::new();
        unsafe extern "system" fn enum_win(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                return BOOL(1);
            }
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as u32,
            );
            if cloaked != 0 {
                return BOOL(1);
            }

            let info = read_window_info(hwnd);
            if !info.title.is_empty() && info.bounds.width >= 20 && info.bounds.height >= 20 {
                let list = &mut *(lparam.0 as *mut Vec<WindowInfo>);
                list.push(info);
            }
            BOOL(1)
        }

        unsafe {
            let ptr = &mut windows as *mut Vec<WindowInfo> as isize;
            let _ = EnumWindows(Some(enum_win), LPARAM(ptr));
        }
        Ok(windows)
    }

    fn capture_rect(&self, rect: Rect, include_cursor: bool) -> Result<CaptureFrame> {
        if !rect.is_valid() {
            return Err(CaptureError::CaptureFailed(
                "Capture rectangle must have positive size".into(),
            ));
        }
        bitblt_capture(rect, include_cursor, None, None)
    }

    fn capture_fullscreen(&self, include_cursor: bool) -> Result<CaptureFrame> {
        let bounds = self.virtual_screen_bounds()?;
        bitblt_capture(bounds, include_cursor, Some("Fullscreen".into()), None)
    }

    fn capture_active_monitor(&self, include_cursor: bool) -> Result<CaptureFrame> {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFOEXW = zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
                let r = info.monitorInfo.rcMonitor;
                let rect = Rect::new(
                    r.left,
                    r.top,
                    (r.right - r.left).max(1) as u32,
                    (r.bottom - r.top).max(1) as u32,
                );
                return bitblt_capture(rect, include_cursor, Some("Active Monitor".into()), None);
            }
        }
        self.capture_fullscreen(include_cursor)
    }

    fn capture_window(&self, handle: isize, include_cursor: bool) -> Result<CaptureFrame> {
        let hwnd = HWND(handle as *mut c_void);
        if hwnd.0.is_null() {
            return Err(CaptureError::CaptureFailed("Invalid window handle".into()));
        }
        let info = unsafe { read_window_info(hwnd) };
        if !info.bounds.is_valid() {
            return Err(CaptureError::CaptureFailed(
                "Target window has zero-area bounds".into(),
            ));
        }
        bitblt_capture(
            info.bounds,
            include_cursor,
            Some(info.title),
            Some(info.process_name),
        )
    }
}

fn bitblt_capture(
    rect: Rect,
    include_cursor: bool,
    window_title: Option<String>,
    process_name: Option<String>,
) -> Result<CaptureFrame> {
    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.0.is_null() {
            return Err(CaptureError::CaptureFailed("GetDC(NULL) failed".into()));
        }

        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            ReleaseDC(HWND::default(), screen_dc);
            return Err(CaptureError::CaptureFailed(
                "CreateCompatibleDC failed".into(),
            ));
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: rect.width as i32,
                biHeight: -(rect.height as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..zeroed()
            },
            ..zeroed()
        };

        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let hbitmap: HBITMAP =
            CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).map_err(
                |e| {
                    let _ = DeleteDC(mem_dc);
                    ReleaseDC(HWND::default(), screen_dc);
                    CaptureError::CaptureFailed(format!("CreateDIBSection failed: {e}"))
                },
            )?;

        let old_obj = SelectObject(mem_dc, hbitmap);
        let blt_res = BitBlt(
            mem_dc,
            0,
            0,
            rect.width as i32,
            rect.height as i32,
            screen_dc,
            rect.x,
            rect.y,
            SRCCOPY | CAPTUREBLT,
        );

        if blt_res.is_ok() && include_cursor {
            draw_cursor_onto_dc(mem_dc, rect);
        }

        let _ = GdiFlush();

        let pixel_count = (rect.width as usize) * (rect.height as usize);
        let byte_len = pixel_count * 4;
        let mut rgba = vec![0u8; byte_len];

        if blt_res.is_ok() && !bits_ptr.is_null() {
            let src = std::slice::from_raw_parts(bits_ptr as *const u8, byte_len);
            // Convert BGRA -> RGBA and force opaque alpha (matches ShareX PixelBuffer.FromBgra)
            let (dst_pixels, _) = rgba.as_chunks_mut::<4>();
            let (src_pixels, _) = src.as_chunks::<4>();
            for (dst_chunk, src_chunk) in dst_pixels.iter_mut().zip(src_pixels) {
                dst_chunk[0] = src_chunk[2];
                dst_chunk[1] = src_chunk[1];
                dst_chunk[2] = src_chunk[0];
                dst_chunk[3] = 255;
            }
        }

        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(HWND::default(), screen_dc);

        if let Err(e) = blt_res {
            return Err(CaptureError::CaptureFailed(format!("BitBlt failed: {e}")));
        }

        Ok(CaptureFrame {
            width: rect.width,
            height: rect.height,
            rgba,
            bounds: rect,
            window_title,
            process_name,
        })
    }
}

unsafe fn draw_cursor_onto_dc(mem_dc: HDC, capture_rect: Rect) {
    use windows::Win32::UI::WindowsAndMessaging::GetIconInfo;

    let mut ci = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..zeroed()
    };
    if GetCursorInfo(&mut ci).is_err() || (ci.flags.0 & CURSOR_SHOWING.0) == 0 {
        return;
    }

    let mut icon_info = ICONINFO::default();
    let (hx, hy) = if GetIconInfo(ci.hCursor, &mut icon_info).is_ok() {
        if !icon_info.hbmMask.0.is_null() {
            let _ = DeleteObject(icon_info.hbmMask);
        }
        if !icon_info.hbmColor.0.is_null() {
            let _ = DeleteObject(icon_info.hbmColor);
        }
        (icon_info.xHotspot as i32, icon_info.yHotspot as i32)
    } else {
        (0, 0)
    };

    let cx = ci.ptScreenPos.x - capture_rect.x - hx;
    let cy = ci.ptScreenPos.y - capture_rect.y - hy;
    let _ = DrawIconEx(mem_dc, cx, cy, ci.hCursor, 0, 0, 0, None, DI_NORMAL);
}

unsafe fn window_bounds(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    let dwm_res = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut RECT as *mut c_void,
        size_of::<RECT>() as u32,
    );
    if dwm_res.is_err() {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    Rect::new(
        r.left,
        r.top,
        (r.right - r.left).max(0) as u32,
        (r.bottom - r.top).max(0) as u32,
    )
}

unsafe fn read_window_info(hwnd: HWND) -> WindowInfo {
    let bounds = window_bounds(hwnd);

    let mut cr = RECT::default();
    let mut tl = POINT { x: 0, y: 0 };
    let client_bounds =
        if GetClientRect(hwnd, &mut cr).is_ok() && ClientToScreen(hwnd, &mut tl).as_bool() {
            Rect::new(
                tl.x,
                tl.y,
                (cr.right - cr.left).max(0) as u32,
                (cr.bottom - cr.top).max(0) as u32,
            )
        } else {
            bounds
        };

    let title_len = GetWindowTextLengthW(hwnd);
    let mut title_buf = vec![0u16; (title_len.max(0) as usize) + 1];
    let copied = GetWindowTextW(hwnd, &mut title_buf);
    let title = String::from_utf16_lossy(&title_buf[..copied.max(0) as usize]);

    let mut class_buf = [0u16; 256];
    let class_len = GetClassNameW(hwnd, &mut class_buf);
    let class_name = String::from_utf16_lossy(&class_buf[..class_len.max(0) as usize]);

    let process_name = get_process_name(hwnd).unwrap_or_else(|| "unknown".into());

    WindowInfo {
        handle: hwnd.0 as isize,
        title,
        class_name,
        process_name,
        bounds,
        client_bounds,
        is_minimized: IsIconic(hwnd).as_bool(),
    }
}

unsafe fn get_process_name(hwnd: HWND) -> Option<String> {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let res = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    );
    let _ = windows::Win32::Foundation::CloseHandle(handle);
    if res.is_err() {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    std::path::Path::new(&full)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

pub fn send_scroll_step(
    window_handle: Option<isize>,
    method: ScrollMethod,
    amount: i32,
    scroll_top: bool,
) {
    unsafe {
        if scroll_top {
            if let Some(hwnd_val) = window_handle {
                let hwnd = HWND(hwnd_val as *mut c_void);
                let _ = PostMessageW(hwnd, WM_VSCROLL, WPARAM(SB_TOP.0 as usize), LPARAM(0));
            }
            send_key_press(VK_HOME);
            return;
        }

        match method {
            ScrollMethod::MouseWheel => {
                let delta = -(amount.max(1)) * (WHEEL_DELTA as i32);
                let input = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            mouseData: delta as u32,
                            dwFlags: MOUSEEVENTF_WHEEL,
                            ..zeroed()
                        },
                    },
                };
                let _ = SendInput(&[input], size_of::<INPUT>() as i32);
            }
            ScrollMethod::DownArrow => {
                for _ in 0..amount.max(1) {
                    send_key_press(VK_DOWN);
                }
            }
            ScrollMethod::PageDown => {
                send_key_press(VK_NEXT);
            }
            ScrollMethod::ScrollMessage => {
                if let Some(hwnd_val) = window_handle {
                    let hwnd = HWND(hwnd_val as *mut c_void);
                    for _ in 0..amount.max(1) {
                        let _ = PostMessageW(
                            hwnd,
                            WM_VSCROLL,
                            WPARAM(SB_LINEDOWN.0 as usize),
                            LPARAM(0),
                        );
                    }
                }
            }
        }
    }
}

unsafe fn send_key_press(vk: VIRTUAL_KEY) {
    let down = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                ..zeroed()
            },
        },
    };
    let up = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: KEYEVENTF_KEYUP,
                ..zeroed()
            },
        },
    };
    let _ = SendInput(&[down, up], size_of::<INPUT>() as i32);
}
