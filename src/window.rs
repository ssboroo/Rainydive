use rainydive::Result;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Change { Minimize, Maximize, Restore }

pub fn parse(text: &str) -> Option<Change> {
    let lower = text.to_lowercase();
    let words = lower.trim_end_matches(['.', '!']).split_whitespace().collect::<Vec<_>>().join(" ");
    let request = words.strip_prefix("идэвхтэй ").unwrap_or(&words);
    match request {
        "цонхыг багасга" | "цонх багасга" | "цонхоо багасга" | "цонхоо хураа" |
        "цонхыг доошлуул" | "tsonhoo bagasga" | "minimize window" => Some(Change::Minimize),
        "цонхыг томруул" | "цонх томруул" | "цонхоо томруул" | "цонхоо том болго" |
        "цонхыг дэлгэц дүүргэ" | "tsonhoo tomruul" | "maximize window" => Some(Change::Maximize),
        "цонхоо хэвийн болго" | "цонхыг хэвийн болго" | "цонхоо сэргээ" |
        "цонх сэргээ" | "tsonhoo sergee" | "restore window" => Some(Change::Restore),
        _ => None,
    }
}

pub struct Target {
    pub label: String,
    #[cfg(windows)] handle: usize,
    #[cfg(windows)] pid: u32,
    #[cfg(windows)] change: Change,
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::Win32::Foundation::HWND;
    use std::time::{Duration, Instant};
    use std::sync::Mutex;

    static LAST: Mutex<Option<(usize,u32)>> = Mutex::new(None);

    fn identity(hwnd: HWND) -> Option<(usize,u32)> {
        let mut pid = 0;
        // Only inspect visible, titled top-level windows outside this process.
        unsafe {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) <= 0 {
                return None;
            }
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        (pid != 0 && pid != std::process::id()).then_some((hwnd as usize, pid))
    }

    pub fn select(change: Change) -> Result<Target> {
        let saved = *LAST.lock().unwrap();
        let previous = saved.filter(|&(id,pid)| change == Change::Restore &&
            identity(id as HWND) == Some((id,pid)) && unsafe { IsIconic(id as HWND) != 0 });
        let (handle,pid) = previous.or_else(|| identity(unsafe { GetForegroundWindow() }))
            .ok_or("Удирдах программаа урд гаргаад дахин хэлнэ үү.")?;
        let mut title = [0u16; 256];
        let n = unsafe { GetWindowTextW(handle as HWND, title.as_mut_ptr(), title.len() as i32) };
        if n <= 0 { return Err("Цонхны нэр уншиж чадсангүй.".into()); }
        let action = match change {
            Change::Minimize => "Багасгах", Change::Maximize => "Томруулах", Change::Restore => "Сэргээх",
        };
        let label = format!("{} · {}", action, String::from_utf16_lossy(&title[..n as usize]));
        Ok(Target { handle, pid, change, label })
    }

    pub fn apply(target: Target) -> Result<String> {
        let hwnd = target.handle as HWND;
        let key = (target.handle,target.pid);
        let (command, result) = match target.change {
            Change::Minimize => (SW_SHOWMINNOACTIVE, "Цонхыг багасгалаа."),
            Change::Maximize => (SW_MAXIMIZE, "Цонхыг томрууллаа."),
            Change::Restore => (SW_RESTORE, "Цонхыг сэргээв."),
        };
        if identity(hwnd) != Some(key) { return Err("Сонгосон цонх солигдсон байна.".into()); }
        if unsafe { ShowWindowAsync(hwnd, command) } == 0 {
            return Err("Windows хүсэлтийг хүлээж авсангүй.".into());
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) && identity(hwnd) == Some(key) {
            let minimized = unsafe { IsIconic(hwnd) != 0 };
            let maximized = unsafe { IsZoomed(hwnd) != 0 };
            let done = match target.change {
                Change::Minimize => minimized,
                Change::Maximize => maximized && !minimized,
                Change::Restore => !minimized && (!maximized || *LAST.lock().unwrap() == Some(key)),
            };
            if done {
                let mut saved = LAST.lock().unwrap();
                if target.change == Change::Minimize { *saved = Some(key); }
                else if *saved == Some(key) { *saved = None; }
                return Ok(result.into());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        Err("Цонхны төлөв өөрчлөгдсөнийг шалгаж чадсангүй.".into())
    }
}
#[cfg(windows)]
pub use platform::{apply, select};
#[cfg(not(windows))]
pub fn select(_: Change) -> Result<Target> { Err("Windows шаардлагатай.".into()) }
#[cfg(not(windows))]
pub fn apply(_: Target) -> Result<String> { Err("Windows шаардлагатай.".into()) }

#[test]
fn window_commands() {
    assert_eq!(parse("Идэвхтэй цонхоо томруул."), Some(Change::Maximize));
    assert_eq!(parse("цонхоо хураа"), Some(Change::Minimize));
    assert_eq!(parse("Цонхоо сэргээ!"), Some(Change::Restore));
    for text in ["цонхоо битгий томруул", "цонхоо хураа юу?", "цонхоо хаа"] {
        assert_eq!(parse(text), None);
    }
}
