use rainydive_core::{AppTarget, CancelToken};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ControlError {
    #[error("Яаралтай зогсоолт идэвхжсэн тул оролтыг цуцаллаа")]
    Cancelled,
    #[error("Нууц үгийн талбар илэрсэн тул диктовка хориглогдлоо")]
    PasswordFieldBlocked,
    #[error("Апп ажиллуулахад алдаа гарлаа: {0}")]
    LaunchFailed(String),
    #[error("Оролт илгээхэд алдаа гарлаа: {0}")]
    InputFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlOutcome {
    pub action: String,
    pub dry_run: bool,
    pub detail_mn: String,
}

/// Launch a deterministic Windows app (Calculator, Notepad, Paint, etc.) with CancelToken check.
pub fn launch_app(
    app: &AppTarget,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "launch_app".into(),
            dry_run: true,
            detail_mn: format!("[Dry-Run] {} нээх байсан", app.display_mn()),
        });
    }

    #[cfg(windows)]
    {
        let (exe, args) = app.windows_command();
        std::process::Command::new(exe)
            .args(args)
            .spawn()
            .map_err(|e| ControlError::LaunchFailed(e.to_string()))?;
    }

    Ok(ControlOutcome {
        action: "launch_app".into(),
        dry_run: false,
        detail_mn: format!("{} амжилттай нээлээ", app.display_mn()),
    })
}

/// Safely type Mongolian Unicode text via Win32 SendInput (KEYEVENTF_UNICODE),
/// checking CancelToken before every UTF-16 code unit.
pub fn dictate_unicode(
    text: &str,
    dry_run: bool,
    is_password_field: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if is_password_field {
        return Err(ControlError::PasswordFieldBlocked);
    }
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "dictate_unicode".into(),
            dry_run: true,
            detail_mn: format!("[Dry-Run] {} тэмдэгт бичих байсан", text.chars().count()),
        });
    }

    for unit in text.encode_utf16() {
        if token.is_cancelled() {
            return Err(ControlError::Cancelled);
        }
        #[cfg(windows)]
        {
            send_unicode_unit(unit)?;
        }
        #[cfg(not(windows))]
        {
            let _ = unit;
        }
    }

    Ok(ControlOutcome {
        action: "dictate_unicode".into(),
        dry_run: false,
        detail_mn: format!("{} тэмдэгт диктовка бичлээ", text.chars().count()),
    })
}

/// Move pointer and click at screen coordinates, checking CancelToken before every step.
pub fn click_at(
    x: i32,
    y: i32,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "click_at".into(),
            dry_run: true,
            detail_mn: format!("[Dry-Run] ({}, {}) цэг дээр дарах байсан", x, y),
        });
    }

    #[cfg(windows)]
    unsafe {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;

        SetCursorPos(x, y);
        if token.is_cancelled() {
            return Err(ControlError::Cancelled);
        }
        let mut down: INPUT = zeroed();
        down.r#type = INPUT_MOUSE;
        down.Anonymous.mi.dwFlags = MOUSEEVENTF_LEFTDOWN;

        let mut up: INPUT = zeroed();
        up.r#type = INPUT_MOUSE;
        up.Anonymous.mi.dwFlags = MOUSEEVENTF_LEFTUP;

        let inputs = [down, up];
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent != 2 {
            return Err(ControlError::InputFailed("SendInput mouse click incomplete".into()));
        }
    }

    Ok(ControlOutcome {
        action: "click_at".into(),
        dry_run: false,
        detail_mn: format!("({}, {}) цэг дээр дарлаа", x, y),
    })
}

#[cfg(windows)]
fn send_unicode_unit(unit: u16) -> Result<(), ControlError> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    };

    unsafe {
        let mut down: INPUT = zeroed();
        down.r#type = INPUT_KEYBOARD;
        down.Anonymous.ki.wScan = unit;
        down.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE;

        let mut up: INPUT = zeroed();
        up.r#type = INPUT_KEYBOARD;
        up.Anonymous.ki.wScan = unit;
        up.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;

        let inputs = [down, up];
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent != 2 {
            return Err(ControlError::InputFailed("SendInput unicode incomplete".into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rainydive_core::EmergencyStop;

    #[test]
    fn respects_cancel_token_and_password_block() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        assert!(matches!(
            dictate_unicode("нууц", false, true, &token),
            Err(ControlError::PasswordFieldBlocked)
        ));

        stop.trigger();
        assert!(matches!(
            dictate_unicode("Сайн байна уу", false, false, &token),
            Err(ControlError::Cancelled)
        ));
    }
}
