//! Windows: DevTools beside the browser, as close to Chrome as the web view engine allows. The engine only opens
//! DevTools as a window of its own, so when such a window appears, the browser is moved to the left part of the screen
//! and DevTools to the right part. When DevTools is closed the browser gets its old place back, unless it was moved in
//! the meantime. This covers every way of opening it: Inspect, F12 and Ctrl+Shift+I.

/// left, top, width, height
pub type Area = (i32, i32, i32, i32);

/// The screen (without the taskbar) cut in two: the browser on the left, DevTools on the right.
#[allow(dead_code)] // Windows, and the tests
pub fn split(screen: Area) -> (Area, Area) {
    let (x, y, w, h) = screen;
    let tools = (w * 38 / 100).max(420).min(w / 2);
    ((x, y, w - tools, h), (x + w - tools, y, tools, h))
}

#[cfg(windows)]
mod win {
    use super::{split, Area};
    use std::collections::HashSet;
    use std::time::Duration;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowPlacement, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SetWindowPlacement, SetWindowPos,
        ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE, WINDOWPLACEMENT,
    };

    fn handle(raw: isize) -> HWND {
        HWND(raw as *mut core::ffi::c_void)
    }

    fn title(w: HWND) -> String {
        let mut text = [0u16; 256];
        let n = unsafe { GetWindowTextW(w, &mut text) };
        String::from_utf16_lossy(&text[..n.max(0) as usize])
    }

    struct Search {
        engine: u32,
        found: Vec<isize>,
    }

    unsafe extern "system" fn look(w: HWND, out: LPARAM) -> BOOL {
        let search = unsafe { &mut *(out.0 as *mut Search) };
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(w, Some(&mut owner)) };
        if owner == search.engine && unsafe { IsWindowVisible(w) }.as_bool() {
            let mut class = [0u16; 64];
            let n = unsafe { GetClassNameW(w, &mut class) };
            if String::from_utf16_lossy(&class[..n.max(0) as usize]) == "Chrome_WidgetWin_1"
                && title(w).starts_with("DevTools")
            {
                search.found.push(w.0 as isize);
            }
        }
        true.into()
    }

    /// The DevTools windows of the web view engine this browser runs on.
    fn devtools(engine: u32) -> Vec<isize> {
        let mut search = Search { engine, found: Vec::new() };
        let _ = unsafe { EnumWindows(Some(look), LPARAM(&mut search as *mut Search as isize)) };
        search.found
    }

    fn screen_of(w: HWND) -> Option<Area> {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let monitor = unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return None;
        }
        let r = info.rcWork;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    fn rect_of(w: HWND) -> Option<RECT> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(w, &mut r) }.ok().map(|_| r)
    }

    fn place(w: HWND, (x, y, width, height): Area) {
        if unsafe { IsZoomed(w) }.as_bool() || unsafe { IsIconic(w) }.as_bool() {
            let _ = unsafe { ShowWindow(w, SW_RESTORE) };
        }
        // Windows 10 and 11 draw nothing in a few pixels round a window: it is made that much larger
        let (mut left, mut top, mut right, mut bottom) = (0, 0, 0, 0);
        let mut seen = RECT::default();
        let size = std::mem::size_of::<RECT>() as u32;
        let asked = unsafe { DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut seen as *mut RECT).cast(), size) };
        if let (Some(all), Ok(())) = (rect_of(w), asked) {
            left = (seen.left - all.left).clamp(0, 32);
            top = (seen.top - all.top).clamp(0, 32);
            right = (all.right - seen.right).clamp(0, 32);
            bottom = (all.bottom - seen.bottom).clamp(0, 32);
        }
        let _ = unsafe {
            SetWindowPos(
                w,
                None,
                x - left,
                y - top,
                width + left + right,
                height + top + bottom,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    /// Watches, for as long as the browser's window is there, for DevTools windows to put beside it.
    pub fn watch(window: isize, engine: u32) {
        std::thread::spawn(move || {
            let us = handle(window);
            let mut known: HashSet<isize> = devtools(engine).into_iter().collect();
            // DevTools windows that were put beside the browser, and how many more times to place each
            let mut beside: Vec<(isize, u8)> = Vec::new();
            // where the browser was before, and where it was put
            let mut before: Option<(WINDOWPLACEMENT, RECT)> = None;
            // a second RM Browser shares the engine: only the one used last moves
            let mut mine = true;
            loop {
                std::thread::sleep(Duration::from_millis(400));
                if !unsafe { IsWindow(Some(us)) }.as_bool() {
                    break;
                }
                let front = unsafe { GetForegroundWindow() };
                if front == us {
                    mine = true;
                } else if title(front) == "RM Browser" {
                    mine = false;
                }
                let now = devtools(engine);
                known.retain(|w| now.contains(w));
                beside.retain(|(w, _)| now.contains(w));
                for &w in &now {
                    if known.insert(w) && mine {
                        // twice: DevTools may move itself to where it was last time, just after it appears
                        beside.push((w, 2));
                    }
                }
                for (w, times) in beside.iter_mut().filter(|(_, times)| *times > 0) {
                    *times -= 1;
                    let Some(screen) = screen_of(us) else { continue };
                    let (ours, tools) = split(screen);
                    let mut old = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                    let keep = before.map(|b| b.0).or_else(|| unsafe { GetWindowPlacement(us, &mut old) }.ok().map(|_| old));
                    place(us, ours);
                    place(handle(*w), tools);
                    before = keep.zip(rect_of(us));
                }
                if beside.is_empty() {
                    if let Some((old, put)) = before.take() {
                        if rect_of(us) == Some(put) {
                            let _ = unsafe { SetWindowPlacement(us, &old) };
                        }
                    }
                }
            }
        });
    }
}

/// Starts watching. `view` tells which web view engine process is ours.
#[cfg(windows)]
pub fn watch(view: &wry::WebView, window: isize) {
    use wry::WebViewExtWindows;
    let mut engine = 0u32;
    if unsafe { view.webview().BrowserProcessId(&mut engine) }.is_ok() && engine != 0 {
        win::watch(window, engine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devtools_gets_the_right_of_the_screen() {
        let (ours, tools) = split((0, 0, 1920, 1040));
        assert_eq!((ours, tools), ((0, 0, 1191, 1040), (1191, 0, 729, 1040)));
        // a small screen, and a second monitor to the left
        let (ours, tools) = split((-1024, 40, 1024, 700));
        assert_eq!((ours, tools), ((-1024, 40, 604, 700), (-420, 40, 420, 700)));
    }
}
