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

/// System volume adjustment. Steps are clamped to 1..=25 for safety.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeAction {
    Up(u8),
    Down(u8),
    MuteToggle,
}

pub const VOLUME_MIN_STEPS: u8 = 1;
pub const VOLUME_MAX_STEPS: u8 = 25;
/// Default number of volume key presses for a plain "дууг чангал" command.
pub const VOLUME_DEFAULT_STEPS: u8 = 5;

/// Clamp a requested step count into the safe 1..=25 range.
pub fn clamp_volume_steps(steps: u8) -> u8 {
    steps.clamp(VOLUME_MIN_STEPS, VOLUME_MAX_STEPS)
}

impl VolumeAction {
    /// Return the same action with its step count clamped to 1..=25.
    pub fn clamped(self) -> Self {
        match self {
            VolumeAction::Up(n) => VolumeAction::Up(clamp_volume_steps(n)),
            VolumeAction::Down(n) => VolumeAction::Down(clamp_volume_steps(n)),
            VolumeAction::MuteToggle => VolumeAction::MuteToggle,
        }
    }

    fn status_mn(self) -> String {
        match self {
            VolumeAction::Up(n) => format!("Системийн дууг {} шат чангалав", n),
            VolumeAction::Down(n) => format!("Системийн дууг {} шат суллав", n),
            VolumeAction::MuteToggle => "Системийн дууг хаах/нээх төлөвийг сольсон".into(),
        }
    }
}

const VOLUME_CANCELLED_MN: &str = "Яаралтай зогсоолт идэвхжсэн тул дууны үйлдлийг цуцаллаа";

/// Adjust the system volume via the hardware volume keys, checking the
/// CancelToken before every key press.
pub fn adjust_system_volume(
    action: VolumeAction,
    cancel: &CancelToken,
) -> Result<String, String> {
    if cancel.is_cancelled() {
        return Err(VOLUME_CANCELLED_MN.into());
    }
    let action = action.clamped();

    let (vk, presses): (u16, u8) = match action {
        VolumeAction::Up(n) => (0xAF, n),
        VolumeAction::Down(n) => (0xAE, n),
        VolumeAction::MuteToggle => (0xAD, 1),
    };

    for _ in 0..presses {
        if cancel.is_cancelled() {
            return Err(VOLUME_CANCELLED_MN.into());
        }
        #[cfg(windows)]
        {
            send_volume_key(vk)?;
        }
        #[cfg(not(windows))]
        {
            let _ = vk;
        }
    }

    #[cfg(windows)]
    {
        Ok(action.status_mn())
    }
    #[cfg(not(windows))]
    {
        Ok(format!("{} (Windows бус орчинд симуляци)", action.status_mn()))
    }
}

#[cfg(windows)]
fn send_volume_key(vk: u16) -> Result<(), String> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    };

    unsafe {
        let mut down: INPUT = zeroed();
        down.r#type = INPUT_KEYBOARD;
        down.Anonymous.ki.wVk = vk;
        down.Anonymous.ki.dwFlags = KEYEVENTF_EXTENDEDKEY;

        let mut up: INPUT = zeroed();
        up.r#type = INPUT_KEYBOARD;
        up.Anonymous.ki.wVk = vk;
        up.Anonymous.ki.dwFlags = KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP;

        let inputs = [down, up];
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent != inputs.len() as u32 {
            return Err("Дууны товчны дохиог илгээж чадсангүй".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod volume_tests {
    use super::*;
    use rainydive_core::EmergencyStop;

    #[test]
    fn volume_steps_are_clamped() {
        assert_eq!(clamp_volume_steps(0), 1);
        assert_eq!(clamp_volume_steps(1), 1);
        assert_eq!(clamp_volume_steps(25), 25);
        assert_eq!(clamp_volume_steps(26), 25);
        assert_eq!(clamp_volume_steps(255), 25);
        assert_eq!(VolumeAction::Up(0).clamped(), VolumeAction::Up(1));
        assert_eq!(VolumeAction::Down(200).clamped(), VolumeAction::Down(25));
        assert_eq!(VolumeAction::MuteToggle.clamped(), VolumeAction::MuteToggle);
    }

    #[test]
    fn volume_respects_cancel_token() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        #[cfg(not(windows))]
        {
            let msg = adjust_system_volume(VolumeAction::Down(250), &token).unwrap();
            assert!(msg.contains("25 шат"), "{msg}");
            assert!(adjust_system_volume(VolumeAction::MuteToggle, &token)
                .unwrap()
                .contains("дууг"));
        }
        stop.trigger();
        assert!(adjust_system_volume(VolumeAction::Up(3), &token).is_err());
        assert!(adjust_system_volume(VolumeAction::MuteToggle, &token).is_err());
    }
}
