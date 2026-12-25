use rainydive_core::{CancelToken, WindowCommand};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WindowError {
    #[error("Яаралтай зогсоолт идэвхжсэн тул цонхны үйлдлийг цуцаллаа")]
    Cancelled,
    #[error("Идэвхтэй цонх олдсонгүй")]
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: usize,
    pub title: String,
    pub is_foreground: bool,
}

/// Enumerate visible top-level desktop windows.
pub fn list_windows(token: &CancelToken) -> Result<Vec<WindowInfo>, WindowError> {
    if token.is_cancelled() {
        return Err(WindowError::Cancelled);
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowTextW, IsWindowVisible,
        };

        struct Collector {
            fg: HWND,
            items: Vec<WindowInfo>,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let collector = &mut *(lparam as *mut Collector);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                collector.items.push(WindowInfo {
                    id: hwnd as usize,
                    title,
                    is_foreground: hwnd == collector.fg,
                });
            }
            1
        }

        let fg = unsafe { GetForegroundWindow() };
        let mut collector = Collector {
            fg,
            items: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(enum_cb), &mut collector as *mut Collector as LPARAM);
        }
        Ok(collector.items)
    }

    #[cfg(not(windows))]
    {
        Ok(vec![WindowInfo {
            id: 1,
            title: "Rainydive v2".into(),
            is_foreground: true,
        }])
    }
}

/// Apply a deterministic window command with CancelToken check.
#[cfg_attr(windows, allow(clippy::needless_return))]
pub fn apply_window_command(
    command: &WindowCommand,
    dry_run: bool,
    token: &CancelToken,
) -> Result<String, WindowError> {
    if token.is_cancelled() {
        return Err(WindowError::Cancelled);
    }
    if dry_run {
        return Ok(format!("[Dry-Run] Цонхны команд: {:?}", command));
    }

    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, SetForegroundWindow, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE,
            SW_RESTORE,
        };

        let fg = GetForegroundWindow();
        if fg.is_null() {
            return Err(WindowError::NotFound);
        }
        match command {
            WindowCommand::Minimize => {
                ShowWindow(fg, SW_MINIMIZE);
                return Ok("Идэвхтэй цонхыг жижигрүүллээ".into());
            }
            WindowCommand::Maximize => {
                ShowWindow(fg, SW_MAXIMIZE);
                return Ok("Идэвхтэй цонхыг томрууллаа".into());
            }
            WindowCommand::Restore => {
                ShowWindow(fg, SW_RESTORE);
                return Ok("Идэвхтэй цонхыг сэргээлээ".into());
            }
            WindowCommand::Focus { target } => {
                let windows = list_windows(token)?;
                if let Some(found) = windows
                    .iter()
                    .find(|w| w.title.to_lowercase().contains(&target.to_lowercase()))
                {
                    let hwnd = found.id as windows_sys::Win32::Foundation::HWND;
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                    return Ok(format!("«{}» цонхыг урд гаргалаа", found.title));
                }
                return Err(WindowError::NotFound);
            }
            WindowCommand::List => {
                let count = list_windows(token)?.len();
                return Ok(format!("Нээлттэй {} цонх олдлоо", count));
            }
            WindowCommand::SnapLeft => {
                return snap_foreground_window(SnapSide::Left, token)
                    .map_err(|_| WindowError::NotFound);
            }
            WindowCommand::SnapRight => {
                return snap_foreground_window(SnapSide::Right, token)
                    .map_err(|_| WindowError::NotFound);
            }
        }
    }

    #[cfg(not(windows))]
    {
        Ok(format!("Цонхны команд гүйцэтгэлээ: {:?}", command))
    }
}

use crate::uia::UiRect;

/// Where to place the foreground window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapSide {
    Left,
    Right,
    Maximize,
    Minimize,
    Restore,
}

impl SnapSide {
    /// Parse a Mongolian / Latin side label (defaults to Left).
    pub fn from_label(label: &str) -> Self {
        let l = label.to_lowercase();
        if l.contains("баруун") || l.contains("baruun") || l.contains("right") {
            SnapSide::Right
        } else if l.contains("томруул") || l.contains("maximize") {
            SnapSide::Maximize
        } else if l.contains("жижигрүүл") || l.contains("minimize") {
            SnapSide::Minimize
        } else if l.contains("сэргээ") || l.contains("restore") {
            SnapSide::Restore
        } else {
            SnapSide::Left
        }
    }
}

/// Pure geometry: left half / right half of the monitor work area (taskbar excluded).
/// Maximize / Minimize / Restore are state changes handled by ShowWindow, so they return None.
pub fn compute_snap_rect(work_area: UiRect, side: SnapSide) -> Option<UiRect> {
    let half = work_area.width / 2;
    match side {
        SnapSide::Left => Some(UiRect {
            x: work_area.x,
            y: work_area.y,
            width: half,
            height: work_area.height,
        }),
        SnapSide::Right => Some(UiRect {
            x: work_area.x + half,
            y: work_area.y,
            width: work_area.width - half,
            height: work_area.height,
        }),
        SnapSide::Maximize | SnapSide::Minimize | SnapSide::Restore => None,
    }
}

fn snap_status_mn(side: SnapSide) -> String {
    match side {
        SnapSide::Left => "Идэвхтэй цонхыг зүүн тал руу наалаа".into(),
        SnapSide::Right => "Идэвхтэй цонхыг баруун тал руу наалаа".into(),
        SnapSide::Maximize => "Идэвхтэй цонхыг томрууллаа".into(),
        SnapSide::Minimize => "Идэвхтэй цонхыг жижигрүүллээ".into(),
        SnapSide::Restore => "Идэвхтэй цонхыг сэргээлээ".into(),
    }
}

const SNAP_CANCELLED_MN: &str = "Яаралтай зогсоолт идэвхжсэн тул цонхны үйлдлийг цуцаллаа";

/// Snap the foreground window to the monitor work area, honouring the CancelToken.
pub fn snap_foreground_window(side: SnapSide, cancel: &CancelToken) -> Result<String, String> {
    if cancel.is_cancelled() {
        return Err(SNAP_CANCELLED_MN.into());
    }

    #[cfg(windows)]
    {
        snap_foreground_window_win32(side, cancel)
    }

    #[cfg(not(windows))]
    {
        Ok(format!(
            "{} (Windows бус орчинд симуляци)",
            snap_status_mn(side)
        ))
    }
}

#[cfg(windows)]
fn snap_foreground_window_win32(side: SnapSide, cancel: &CancelToken) -> Result<String, String> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, MoveWindow, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return Err("Идэвхтэй цонх олдсонгүй".into());
        }
        match side {
            SnapSide::Maximize => {
                ShowWindow(hwnd, SW_MAXIMIZE);
            }
            SnapSide::Minimize => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            SnapSide::Restore => {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SnapSide::Left | SnapSide::Right => {
                // Un-maximize first so MoveWindow takes effect.
                ShowWindow(hwnd, SW_RESTORE);
                if cancel.is_cancelled() {
                    return Err(SNAP_CANCELLED_MN.into());
                }
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info: MONITORINFO = zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(monitor, &mut info) == 0 {
                    return Err("Дэлгэцийн ажлын талбайг тодорхойлж чадсангүй".into());
                }
                let work = UiRect {
                    x: info.rcWork.left,
                    y: info.rcWork.top,
                    width: info.rcWork.right - info.rcWork.left,
                    height: info.rcWork.bottom - info.rcWork.top,
                };
                let rect = compute_snap_rect(work, side)
                    .ok_or_else(|| "Цонх наах байрлал тодорхойгүй".to_string())?;
                if cancel.is_cancelled() {
                    return Err(SNAP_CANCELLED_MN.into());
                }
                if MoveWindow(hwnd, rect.x, rect.y, rect.width, rect.height, 1) == 0 {
                    return Err("Цонхыг зөөж чадсангүй".into());
                }
            }
        }
    }
    Ok(snap_status_mn(side))
}

#[cfg(test)]
mod snap_tests {
    use super::*;
    use rainydive_core::EmergencyStop;

    #[test]
    fn snap_rect_halves_work_area_including_offsets() {
        let work = UiRect { x: 0, y: 0, width: 1920, height: 1040 };
        assert_eq!(
            compute_snap_rect(work, SnapSide::Left),
            Some(UiRect { x: 0, y: 0, width: 960, height: 1040 })
        );
        assert_eq!(
            compute_snap_rect(work, SnapSide::Right),
            Some(UiRect { x: 960, y: 0, width: 960, height: 1040 })
        );

        // Secondary monitor with negative origin and odd width: halves cover the full area.
        let odd = UiRect { x: -1365, y: 40, width: 1365, height: 728 };
        let left = compute_snap_rect(odd, SnapSide::Left).unwrap();
        let right = compute_snap_rect(odd, SnapSide::Right).unwrap();
        assert_eq!(left, UiRect { x: -1365, y: 40, width: 682, height: 728 });
        assert_eq!(right.x, left.x + left.width);
        assert_eq!(left.width + right.width, odd.width);
        assert_eq!(right.x + right.width, odd.x + odd.width);

        for side in [SnapSide::Maximize, SnapSide::Minimize, SnapSide::Restore] {
            assert_eq!(compute_snap_rect(work, side), None);
        }
    }

    #[test]
    fn snap_side_parses_mongolian_labels() {
        assert_eq!(SnapSide::from_label("баруун"), SnapSide::Right);
        assert_eq!(SnapSide::from_label("зүүн"), SnapSide::Left);
        assert_eq!(SnapSide::from_label("right"), SnapSide::Right);
    }

    #[test]
    fn snap_respects_cancel_token() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        #[cfg(not(windows))]
        assert!(snap_foreground_window(SnapSide::Left, &token).unwrap().contains("зүүн"));
        stop.trigger();
        assert!(snap_foreground_window(SnapSide::Right, &token).is_err());
        // A token issued before a reset is also cancelled.
        stop.reset();
        assert!(snap_foreground_window(SnapSide::Left, &token).is_err());
    }
}
