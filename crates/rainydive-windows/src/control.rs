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


/// Poll the Win32 foreground window title until one of `title_hints` (case-insensitive)
/// appears or `timeout_ms` elapses. Honors `CancelToken` on every 50ms tick.
/// Once matched, waits a short settle pause (~300ms) so UWP/Win32 input controls initialize.
pub fn wait_for_window_focus(title_hints: &[&str], timeout_ms: u64, token: &CancelToken) -> bool {
    if token.is_cancelled() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::thread;
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

        let hints: Vec<String> = title_hints.iter().map(|h| h.to_lowercase()).collect();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut buf = [0u16; 256];

        while Instant::now() < deadline {
            if token.is_cancelled() {
                return false;
            }
            let matched = unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.is_null() {
                    false
                } else {
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    if len <= 0 {
                        false
                    } else {
                        let title = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                        hints.iter().any(|h| !h.is_empty() && title.contains(h))
                    }
                }
            };
            if matched {
                for _ in 0..6 {
                    if token.is_cancelled() {
                        return false;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = (title_hints, timeout_ms);
        !token.is_cancelled()
    }
}

/// Map a calculator expression character to its Win32 virtual keycode (wVk).
/// Windows 11 UWP Calculator ignores KEYEVENTF_UNICODE for operators and '=', so
/// real virtual keycodes (VK_0..VK_9, VK_ADD, VK_SUBTRACT, VK_MULTIPLY, VK_DIVIDE,
/// VK_DECIMAL, VK_RETURN) must be sent via SendInput.
pub fn map_calc_char_to_vk(ch: char) -> Option<u16> {
    match ch {
        '0'..='9' => Some(0x30 + (ch as u16 - '0' as u16)),
        '+' => Some(0x6B),
        '-' | '−' => Some(0x6D),
        '*' | 'x' | 'X' | '×' => Some(0x6A),
        '/' | '÷' => Some(0x6F),
        '.' | ',' => Some(0x6E),
        '=' | '\n' | '\r' => Some(0x0D),
        _ => None,
    }
}

/// Send a mathematical expression to Windows Calculator using real Win32 virtual keycodes
/// (wVk) with a ~30ms inter-key delay so Windows 11 UWP Calculator reliably evaluates it.
pub fn send_calculator_expression(
    expr: &str,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    let mut vks: Vec<u16> = expr.chars().filter_map(map_calc_char_to_vk).collect();
    if vks.is_empty() {
        return Err(ControlError::InputFailed(
            "Тооцооллын илэрхийлэл хоосон байна".into(),
        ));
    }
    if *vks.last().unwrap_or(&0) != 0x0D {
        vks.push(0x0D);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "send_calculator_expression".into(),
            dry_run: true,
            detail_mn: format!("[Dry-Run] Тооны машинд «{}» бодох байсан", expr.trim()),
        });
    }

    #[cfg(windows)]
    {
        use std::thread;
        use std::time::Duration;

        send_virtual_key(0x1B)?;
        thread::sleep(Duration::from_millis(35));

        for vk in &vks {
            if token.is_cancelled() {
                return Err(ControlError::Cancelled);
            }
            send_virtual_key(*vk)?;
            thread::sleep(Duration::from_millis(30));
        }
    }

    Ok(ControlOutcome {
        action: "send_calculator_expression".into(),
        dry_run: false,
        detail_mn: format!("Тооны машинд «{}» бодлоо", expr.trim()),
    })
}

#[cfg(windows)]
fn send_virtual_key(vk: u16) -> Result<(), ControlError> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP,
    };

    unsafe {
        let mut down: INPUT = zeroed();
        down.r#type = INPUT_KEYBOARD;
        down.Anonymous.ki.wVk = vk;

        let mut up: INPUT = zeroed();
        up.r#type = INPUT_KEYBOARD;
        up.Anonymous.ki.wVk = vk;
        up.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;

        let inputs = [down, up];
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent != 2 {
            return Err(ControlError::InputFailed(
                "SendInput virtual key incomplete".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod calculator_vk_tests {
    use super::*;
    use rainydive_core::EmergencyStop;

    #[test]
    fn maps_calculator_expression_to_win32_virtual_keys() {
        let vks: Vec<u16> = "25+75=".chars().filter_map(map_calc_char_to_vk).collect();
        assert_eq!(vks, vec![0x32, 0x35, 0x6B, 0x37, 0x35, 0x0D]);
        assert_eq!(map_calc_char_to_vk('×'), Some(0x6A));
        assert_eq!(map_calc_char_to_vk('÷'), Some(0x6F));
        assert_eq!(map_calc_char_to_vk('−'), Some(0x6D));
        assert_eq!(map_calc_char_to_vk(','), Some(0x6E));
        assert_eq!(map_calc_char_to_vk(' '), None);
    }

    #[test]
    fn calculator_expression_respects_cancel_and_dry_run() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        let dry = send_calculator_expression("25+75", true, &token).unwrap();
        assert!(dry.dry_run);
        assert!(dry.detail_mn.contains("25+75"));
        #[cfg(not(windows))]
        assert!(wait_for_window_focus(&["calculator", "тооны машин"], 100, &token));

        stop.trigger();
        assert!(matches!(
            send_calculator_expression("25+75", false, &token),
            Err(ControlError::Cancelled)
        ));
        assert!(!wait_for_window_focus(&["calculator"], 100, &token));
    }
}
