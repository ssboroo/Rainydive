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
            std::thread::sleep(std::time::Duration::from_millis(8));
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


/// Open a URL directly in the user's default browser (e.g. Google/YouTube search results).
pub fn open_url(url: &str, dry_run: bool, token: &CancelToken) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "open_url".into(),
            dry_run: true,
            detail_mn: format!("[Dry-Run] «{}» хаяг нээх байсан", url),
        });
    }
    #[cfg(windows)]
    {
        if !["https://", "http://", "mailto:"].iter().any(|s| url.starts_with(s)) {
            return Err(ControlError::LaunchFailed("Хаягийн төрөл буруу.".into()));
        }
        launch_shell_target(url).map_err(|e| ControlError::LaunchFailed(e.to_string()))?;
    }
    Ok(ControlOutcome {
        action: "open_url".into(),
        dry_run: false,
        detail_mn: format!("Хөтөч дээр нээлээ: {}", url),
    })
}

/// Send a Ctrl+<VK> shortcut (e.g. Ctrl+S = 0x53 to save).
pub fn send_ctrl_shortcut(vk: u16, dry_run: bool, token: &CancelToken) -> Result<(), ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(());
    }
    #[cfg(windows)]
    unsafe {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP,
        };
        let mk = |key: u16, up: bool| -> INPUT {
            let mut inp: INPUT = zeroed();
            inp.r#type = INPUT_KEYBOARD;
            inp.Anonymous.ki.wVk = key;
            if up {
                inp.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
            }
            inp
        };
        let inputs = [mk(0x11, false), mk(vk, false), mk(vk, true), mk(0x11, true)];
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent != 4 {
            return Err(ControlError::InputFailed("SendInput Ctrl shortcut incomplete".into()));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = vk;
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
/// Poll for a window matching `title_hints` (case-insensitive) across ALL top-level windows
/// (including UWP `ApplicationFrameWindow` for Windows 10/11 Calculator), explicitly bring it
/// to the foreground via `AllowSetForegroundWindow` + `AttachThreadInput` + `SetForegroundWindow`,
/// and wait a 350ms settle pause so UWP input controls are ready to accept keystrokes.
pub fn wait_for_window_focus(title_hints: &[&str], timeout_ms: u64, token: &CancelToken) -> bool {
    if token.is_cancelled() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::thread;
        use std::time::{Duration, Instant};
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetClassNameW,
            GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
            SetForegroundWindow, ShowWindow, ASFW_ANY, SW_RESTORE,
        };

        struct SearchCtx {
            hints: Vec<String>,
            found: HWND,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let ctx = &mut *(lparam as *mut SearchCtx);
            let mut title_buf = [0u16; 256];
            let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
            if tlen <= 0 {
                return 1;
            }
            let title = String::from_utf16_lossy(&title_buf[..tlen as usize]).to_lowercase();
            let mut cls_buf = [0u16; 128];
            let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            let cls = if clen > 0 {
                String::from_utf16_lossy(&cls_buf[..clen as usize]).to_lowercase()
            } else {
                String::new()
            };
            let title_match = ctx.hints.iter().any(|h| !h.is_empty() && title.contains(h));
            let is_uwp_calc = cls == "applicationframewindow"
                && (title.contains("calc") || title.contains("тооны машин"));
            if title_match || is_uwp_calc {
                ctx.found = hwnd;
                return 0;
            }
            1
        }

        let hints: Vec<String> = title_hints.iter().map(|h| h.to_lowercase()).collect();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);

        while Instant::now() < deadline {
            if token.is_cancelled() {
                return false;
            }
            let mut ctx = SearchCtx {
                hints: hints.clone(),
                found: std::ptr::null_mut(),
            };
            unsafe {
                EnumWindows(Some(enum_proc), &mut ctx as *mut SearchCtx as LPARAM);
            }
            if !ctx.found.is_null() {
                unsafe {
                    let fg = GetForegroundWindow();
                    if fg != ctx.found {
                        let _ = AllowSetForegroundWindow(ASFW_ANY);
                        let cur_tid = GetCurrentThreadId();
                        let fg_tid = if !fg.is_null() {
                            GetWindowThreadProcessId(fg, std::ptr::null_mut())
                        } else {
                            0
                        };
                        let target_tid = GetWindowThreadProcessId(ctx.found, std::ptr::null_mut());
                        if fg_tid != 0 && fg_tid != cur_tid {
                            AttachThreadInput(cur_tid, fg_tid, 1);
                        }
                        if target_tid != 0 && target_tid != cur_tid {
                            AttachThreadInput(cur_tid, target_tid, 1);
                        }
                        ShowWindow(ctx.found, SW_RESTORE);
                        BringWindowToTop(ctx.found);
                        SetForegroundWindow(ctx.found);
                        if target_tid != 0 && target_tid != cur_tid {
                            AttachThreadInput(cur_tid, target_tid, 0);
                        }
                        if fg_tid != 0 && fg_tid != cur_tid {
                            AttachThreadInput(cur_tid, fg_tid, 0);
                        }
                    }
                }
                // 350ms settle pause so UWP XAML input tree is ready
                for _ in 0..7 {
                    if token.is_cancelled() {
                        return false;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                return true;
            }
            thread::sleep(Duration::from_millis(60));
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
        '0'..='9' => Some(0x60 + (ch as u16 - '0' as u16)), // VK_NUMPAD0..VK_NUMPAD9 for UWP Calculator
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

        send_virtual_key(0x1B)?; // VK_ESCAPE to clear previous value
        thread::sleep(Duration::from_millis(80));

        for vk in &vks {
            if token.is_cancelled() {
                return Err(ControlError::Cancelled);
            }
            send_virtual_key(*vk)?;
            thread::sleep(Duration::from_millis(70));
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
        assert_eq!(vks, vec![0x62, 0x65, 0x6B, 0x67, 0x65, 0x0D]);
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


/// 5-stage Windows launcher for any of the 100 catalog apps:
/// 1) Direct PATH / known exe -> 2) Registry App Paths -> 3) Common Program Files / LocalAppData ->
/// 4) Dynamic Start Menu .lnk scanner -> 5) URI scheme or Web fallback URL.
pub fn launch_catalog_app(
    app: &rainydive_core::CatalogApp,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] {} нээх байсан.", app.name),
        });
    }
    if app.macos_only_note {
        if let Some(url) = app.web_url {
            open_url(url, false, token)?;
            return Ok(ControlOutcome {
                action: "control".into(),
                dry_run: false,
                detail_mn: format!(
                    "{} нь macOS программ тул вэб хуудсыг хөтчөөр нээлээ.",
                    app.name
                ),
            });
        }
    }

    #[cfg(windows)]
    {
        // Stage 1: Direct PATH / known executable
        for exe in app.exe_names {
            if std::process::Command::new(exe).spawn().is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("{} амжилттай нээгдлээ.", app.name),
                });
            }
        }
        // Stage 2: Windows Registry App Paths (HKLM & HKCU)
        for exe in app.exe_names {
            if let Some(path) = lookup_registry_app_path(exe) {
                if std::process::Command::new(&path).spawn().is_ok() {
                    return Ok(ControlOutcome {
                        action: "control".into(),
                        dry_run: false,
                        detail_mn: format!("{} амжилттай нээгдлээ.", app.name),
                    });
                }
            }
        }
        // Stage 3: Common Windows install directories
        if let Some(path) = find_exe_in_common_dirs(app.exe_names) {
            if std::process::Command::new(&path).spawn().is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("{} амжилттай нээгдлээ.", app.name),
                });
            }
        }
        // Stage 4: Dynamic Start Menu .lnk scanner
        if let Some(lnk) = find_start_menu_shortcut(app.name, app.aliases) {
            if launch_shell_target(&lnk).is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("{} (Start Menu) амжилттай нээгдлээ.", app.name),
                });
            }
        }
        // Stage 5a: URI protocol scheme
        if let Some(uri) = app.uri_scheme {
            if launch_shell_target(uri).is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("{} нээгдлээ.", app.name),
                });
            }
        }
        // Stage 5b: Web fallback URL
        if let Some(url) = app.web_url {
            open_url(url, false, token)?;
            return Ok(ControlOutcome {
                action: "control".into(),
                dry_run: false,
                detail_mn: format!("{} компьютер дээр суугаагүй тул вэб хувилбарыг нээлээ.", app.name),
            });
        }
        Err(ControlError::LaunchFailed(format!(
            "{} компьютер дээр суусан эсэхийг шалгана уу.",
            app.name
        )))
    }

    #[cfg(not(windows))]
    {
        Ok(ControlOutcome {
            action: "control".into(),
            dry_run: false,
            detail_mn: format!("{} нээгдлээ (Linux/macOS симуляц).", app.name),
        })
    }
}

/// Launch any installed Windows program beyond the 100-app catalog via Start Menu .lnk scanner + PATH.
pub fn launch_dynamic_app(
    query: &str,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] «{}» программ нээх байсан.", query),
        });
    }
    #[cfg(windows)]
    {
        if let Some(lnk) = find_start_menu_shortcut(query, &[query]) {
            if launch_shell_target(&lnk).is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("«{}» программ амжилттай нээгдлээ.", query),
                });
            }
        }
        let exe_candidate = if query.to_lowercase().ends_with(".exe") {
            query.to_string()
        } else {
            format!("{}.exe", query)
        };
        if std::process::Command::new(&exe_candidate).spawn().is_ok() {
            return Ok(ControlOutcome {
                action: "control".into(),
                dry_run: false,
                detail_mn: format!("«{}» программ амжилттай нээгдлээ.", query),
            });
        }
        if let Some(path) = lookup_registry_app_path(&exe_candidate) {
            if std::process::Command::new(&path).spawn().is_ok() {
                return Ok(ControlOutcome {
                    action: "control".into(),
                    dry_run: false,
                    detail_mn: format!("«{}» программ амжилттай нээгдлээ.", query),
                });
            }
        }
        Err(ControlError::LaunchFailed(format!(
            "«{}» программ Start Menu болон системээс олдсонгүй.",
            query
        )))
    }
    #[cfg(not(windows))]
    {
        Ok(ControlOutcome {
            action: "control".into(),
            dry_run: false,
            detail_mn: format!("«{}» программ нээгдлээ (Linux/macOS симуляц).", query),
        })
    }
}

/// Bring an existing running app window to the foreground.
pub fn switch_to_app(
    title_hints: &[&str],
    label: &str,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] {} цонх руу шилжих байсан.", label),
        });
    }
    if wait_for_window_focus(title_hints, 1200, token) {
        Ok(ControlOutcome {
            action: "control".into(),
            dry_run: false,
            detail_mn: format!("{} цонхыг урд гаргалаа.", label),
        })
    } else {
        Err(ControlError::LaunchFailed(format!(
            "{} нээлттэй цонх олдсонгүй.",
            label
        )))
    }
}

/// Focus a running app window and close it gracefully with Alt+F4.
pub fn close_app_window(
    title_hints: &[&str],
    label: &str,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] {} цонх хаах байсан.", label),
        });
    }
    if !wait_for_window_focus(title_hints, 1200, token) {
        return Err(ControlError::LaunchFailed(format!(
            "{} нээлттэй цонх олдсонгүй.",
            label
        )));
    }
    #[cfg(windows)]
    {
        send_key_combo(&[0x12], 0x73)?; // Alt+F4
    }
    Ok(ControlOutcome {
        action: "control".into(),
        dry_run: false,
        detail_mn: format!("{} цонхыг хаалаа.", label),
    })
}

/// Execute any of RAINYDIVE's universal & app-aware keyboard shortcuts.
pub fn execute_hotkey_action(
    action: rainydive_core::HotkeyAction,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    #[cfg(windows)]
    use rainydive_core::HotkeyAction;
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] {:?} товчны хослол гүйцэтгэх байсан.", action),
        });
    }
    #[cfg(windows)]
    {
        const VK_CTRL: u16 = 0x11;
        const VK_SHIFT: u16 = 0x10;
        const VK_ALT: u16 = 0x12;
        const VK_LWIN: u16 = 0x5B;
        match action {
            HotkeyAction::Copy => send_key_combo(&[VK_CTRL], b'C' as u16)?,
            HotkeyAction::Paste => send_key_combo(&[VK_CTRL], b'V' as u16)?,
            HotkeyAction::Cut => send_key_combo(&[VK_CTRL], b'X' as u16)?,
            HotkeyAction::Undo => send_key_combo(&[VK_CTRL], b'Z' as u16)?,
            HotkeyAction::Redo => send_key_combo(&[VK_CTRL], b'Y' as u16)?,
            HotkeyAction::SelectAll => send_key_combo(&[VK_CTRL], b'A' as u16)?,
            HotkeyAction::Save => send_key_combo(&[VK_CTRL], b'S' as u16)?,
            HotkeyAction::NewFile => send_key_combo(&[VK_CTRL], b'N' as u16)?,
            HotkeyAction::Print => send_key_combo(&[VK_CTRL], b'P' as u16)?,
            HotkeyAction::Find => send_key_combo(&[VK_CTRL], b'F' as u16)?,
            HotkeyAction::ZoomIn => send_key_combo(&[VK_CTRL], 0xBB)?,
            HotkeyAction::ZoomOut => send_key_combo(&[VK_CTRL], 0xBD)?,
            HotkeyAction::NewTab => send_key_combo(&[VK_CTRL], b'T' as u16)?,
            HotkeyAction::CloseTab => send_key_combo(&[VK_CTRL], b'W' as u16)?,
            HotkeyAction::ReopenTab => send_key_combo(&[VK_CTRL, VK_SHIFT], b'T' as u16)?,
            HotkeyAction::NextTab => send_key_combo(&[VK_CTRL], 0x09)?,
            HotkeyAction::PrevTab => send_key_combo(&[VK_CTRL, VK_SHIFT], 0x09)?,
            HotkeyAction::Refresh => send_key_combo(&[], 0x74)?, // F5
            HotkeyAction::Back => send_key_combo(&[VK_ALT], 0x25)?,
            HotkeyAction::Forward => send_key_combo(&[VK_ALT], 0x27)?,
            HotkeyAction::Bookmark => send_key_combo(&[VK_CTRL], b'D' as u16)?,
            HotkeyAction::MediaPlayPause => send_key_combo(&[], 0xB3)?,
            HotkeyAction::MediaNext => send_key_combo(&[], 0xB0)?,
            HotkeyAction::MediaPrev => send_key_combo(&[], 0xB1)?,
            HotkeyAction::Fullscreen => send_key_combo(&[], 0x7A)?, // F11
            HotkeyAction::StartSlideshow => send_key_combo(&[], 0x74)?, // F5
            HotkeyAction::ToggleMic => send_key_combo(&[VK_CTRL, VK_SHIFT], b'M' as u16)?,
            HotkeyAction::ToggleCamera => send_key_combo(&[VK_CTRL, VK_SHIFT], b'O' as u16)?,
            HotkeyAction::OpenTerminal => send_key_combo(&[VK_CTRL], 0xC0)?, // Ctrl+`
            HotkeyAction::CommandPalette => send_key_combo(&[VK_CTRL, VK_SHIFT], b'P' as u16)?,
            HotkeyAction::RunCode => send_key_combo(&[], 0x74)?, // F5
            HotkeyAction::Screenshot => send_key_combo(&[VK_LWIN, VK_SHIFT], b'S' as u16)?,
            HotkeyAction::ShowDesktop => send_key_combo(&[VK_LWIN], b'D' as u16)?,
            HotkeyAction::SwitchWindow => send_key_combo(&[VK_ALT], 0x09)?,
        }
    }
    Ok(ControlOutcome {
        action: "control".into(),
        dry_run: false,
        detail_mn: "Товчны хослол амжилттай гүйцэтгэгдлээ.".to_string(),
    })
}

/// Scroll the active window up or down using MOUSEEVENTF_WHEEL.
pub fn scroll_mouse(
    direction: rainydive_core::ScrollDirection,
    clicks: i32,
    dry_run: bool,
    token: &CancelToken,
) -> Result<ControlOutcome, ControlError> {
    let _ = clicks;
    if token.is_cancelled() {
        return Err(ControlError::Cancelled);
    }
    let label = match direction {
        rainydive_core::ScrollDirection::Up => "Дээш гүйлгэлээ.",
        rainydive_core::ScrollDirection::Down => "Доош гүйлгэлээ.",
    };
    if dry_run {
        return Ok(ControlOutcome {
            action: "control".into(),
            dry_run: true,
            detail_mn: format!("[Туршилт] {}", label),
        });
    }
    #[cfg(windows)]
    {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_WHEEL,
        };
        let delta: i32 = match direction {
            rainydive_core::ScrollDirection::Up => clicks.clamp(1, 20) * 120,
            rainydive_core::ScrollDirection::Down => -clicks.clamp(1, 20) * 120,
        };
        unsafe {
            let mut input: INPUT = zeroed();
            input.r#type = INPUT_MOUSE;
            input.Anonymous.mi.dwFlags = MOUSEEVENTF_WHEEL;
            input.Anonymous.mi.mouseData = delta as u32;
            SendInput(1, &input, size_of::<INPUT>() as i32);
        }
    }
    Ok(ControlOutcome {
        action: "control".into(),
        dry_run: false,
        detail_mn: label.to_string(),
    })
}

#[cfg(windows)]
fn send_key_combo(modifiers: &[u16], key_vk: u16) -> Result<(), ControlError> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP,
    };
    let mut inputs: Vec<INPUT> = Vec::with_capacity(modifiers.len() * 2 + 2);
    unsafe {
        for &m in modifiers {
            let mut down: INPUT = zeroed();
            down.r#type = INPUT_KEYBOARD;
            down.Anonymous.ki.wVk = m;
            inputs.push(down);
        }
        let mut k_down: INPUT = zeroed();
        k_down.r#type = INPUT_KEYBOARD;
        k_down.Anonymous.ki.wVk = key_vk;
        inputs.push(k_down);

        let mut k_up: INPUT = zeroed();
        k_up.r#type = INPUT_KEYBOARD;
        k_up.Anonymous.ki.wVk = key_vk;
        k_up.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
        inputs.push(k_up);

        for &m in modifiers.iter().rev() {
            let mut up: INPUT = zeroed();
            up.r#type = INPUT_KEYBOARD;
            up.Anonymous.ki.wVk = m;
            up.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
            inputs.push(up);
        }
        let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        if sent as usize != inputs.len() {
            return Err(ControlError::InputFailed("SendInput combo incomplete".into()));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn launch_shell_target(target: &str) -> Result<(), std::io::Error> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(hwnd: isize, operation: *const u16, file: *const u16,
            parameters: *const u16, dir: *const u16, show: i32) -> isize;
    }
    if target.chars().any(char::is_control) {
        return Err(std::io::Error::other("Хаяг буруу байна."));
    }
    let file: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let null = std::ptr::null();
    // A single UTF-16 shell target, never a command interpreter string.
    let status = unsafe { ShellExecuteW(0, null, file.as_ptr(), null, null, 1) };
    if status <= 32 { return Err(std::io::Error::from_raw_os_error(status as i32)); }
    Ok(())
}

pub fn show_documents(target: &str, dry: bool, token: &CancelToken) -> Result<(), String> {
    if token.is_cancelled() { return Err(VOLUME_CANCELLED_MN.into()); }
    if dry { return Ok(()); }
    if !(target.starts_with("search-ms:") || std::path::Path::new(target).is_dir()) {
        return Err("Хавтас олдсонгүй.".into());
    }
    #[cfg(windows)]
    launch_shell_target(target).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn lookup_registry_app_path(exe: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for hive in [
        format!("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}", exe),
        format!("HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}", exe),
    ] {
        if let Ok(out) = std::process::Command::new("reg")
            .args(["query", &hive, "/ve"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if let Some(pos) = line.find("REG_SZ") {
                        let raw = line[pos + 6..].trim().trim_matches('"');
                        if !raw.is_empty() && std::path::Path::new(raw).is_file() {
                            return Some(raw.to_string());
                        }
                    }
                    if let Some(pos) = line.find("REG_EXPAND_SZ") {
                        let raw = line[pos + 13..].trim().trim_matches('"');
                        if !raw.is_empty() && std::path::Path::new(raw).is_file() {
                            return Some(raw.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn find_exe_in_common_dirs(exe_names: &[&str]) -> Option<String> {
    let targets: Vec<String> = exe_names.iter().map(|e| e.to_lowercase()).collect();
    if targets.is_empty() {
        return None;
    }
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    for env_key in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "APPDATA"] {
        if let Some(v) = std::env::var_os(env_key) {
            let p = std::path::PathBuf::from(v);
            if env_key == "LOCALAPPDATA" {
                roots.push(p.join("Programs"));
            }
            roots.push(p);
        }
    }
    for root in roots {
        if let Some(found) = walk_for_exe(&root, &targets, 0, 3) {
            return Some(found.display().to_string());
        }
    }
    None
}

#[cfg(windows)]
fn walk_for_exe(dir: &std::path::Path, targets: &[String], depth: usize, max_depth: usize) -> Option<std::path::PathBuf> {
    if depth > max_depth {
        return None;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return None;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let low = name.to_lowercase();
                if targets.iter().any(|t| *t == low) {
                    return Some(path);
                }
            }
        } else if path.is_dir() && depth < max_depth {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = walk_for_exe(&sub, targets, depth + 1, max_depth) {
            return Some(found);
        }
    }
    None
}

#[cfg(windows)]
fn find_start_menu_shortcut(display_name: &str, aliases: &[&str]) -> Option<String> {
    let mut needles: Vec<String> = vec![display_name.to_lowercase()];
    for a in aliases {
        let low = a.to_lowercase();
        if low.len() >= 3 && !needles.contains(&low) {
            needles.push(low);
        }
    }
    let mut dirs = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push(std::path::PathBuf::from(pd).join("Microsoft").join("Windows").join("Start Menu").join("Programs"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        dirs.push(std::path::PathBuf::from(ad).join("Microsoft").join("Windows").join("Start Menu").join("Programs"));
    }
    for dir in dirs {
        if let Some(found) = walk_for_lnk(&dir, &needles, 0, 4) {
            return Some(found.display().to_string());
        }
    }
    None
}

#[cfg(windows)]
fn walk_for_lnk(dir: &std::path::Path, needles: &[String], depth: usize, max_depth: usize) -> Option<std::path::PathBuf> {
    if depth > max_depth {
        return None;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return None;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    let low = stem.to_lowercase();
                    if needles.iter().any(|n| low.contains(n)) {
                        return Some(path);
                    }
                }
            }
        } else if path.is_dir() && depth < max_depth {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = walk_for_lnk(&sub, needles, depth + 1, max_depth) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod universal_control_tests {
    use super::*;
    use rainydive_core::{find_catalog_app_by_id, EmergencyStop, HotkeyAction, ScrollDirection};

    #[test]
    fn catalog_launcher_hotkeys_and_scroll_respect_dry_run_and_cancel() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        let word = find_catalog_app_by_id("microsoft-word").unwrap();
        let out = launch_catalog_app(word, true, &token).unwrap();
        assert!(out.dry_run);
        assert!(out.detail_mn.contains("Microsoft Word"));

        let hk = execute_hotkey_action(HotkeyAction::NewTab, true, &token).unwrap();
        assert!(hk.dry_run);

        let sc = scroll_mouse(ScrollDirection::Down, 5, true, &token).unwrap();
        assert!(sc.dry_run);

        stop.trigger();
        assert!(matches!(launch_catalog_app(word, false, &token), Err(ControlError::Cancelled)));
        assert!(matches!(execute_hotkey_action(HotkeyAction::Copy, false, &token), Err(ControlError::Cancelled)));
    }
}
