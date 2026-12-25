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
        }
    }

    #[cfg(not(windows))]
    {
        Ok(format!("Цонхны команд гүйцэтгэлээ: {:?}", command))
    }
}
