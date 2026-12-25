use rainydive::Result;

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Action {
    Move(i32, i32),
    Click(bool),
    GridClick(bool,i32,i32),
    Wheel(i32),
    Key(u16),
    Dictate,
}

pub fn parse(text: &str) -> Option<Action> {
    use Action::*;
    let lower = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let normalized = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = normalized.as_str();
    match s {
        "дар" | "зүүн товч дар" | "хулгана дар" | "click" => Some(Click(false)),
        "баруун товч дар" | "right click" => Some(Click(true)),
        "дээш гүйлгэ" | "scroll up" => Some(Wheel(360)),
        "доош гүйлгэ" | "scroll down" => Some(Wheel(-360)),
        "таб дар" | "tab дар" | "tab" => Some(Key(9)),
        "энтер дар" | "ентер дар" | "enter дар" | "enter" => Some(Key(13)),
        "эскейп дар" | "escape" | "esc дар" => Some(Key(27)),
        "зай ав" | "зай дар" | "space" => Some(Key(32)),
        "эхэнд оч" => Some(Key(36)),
        "төгсгөлд оч" => Some(Key(35)),
        "хуудас дээш" => Some(Key(33)),
        "хуудас доош" => Some(Key(34)),
        "зүүн сум" => Some(Key(37)),
        "дээш сум" => Some(Key(38)),
        "баруун сум" => Some(Key(39)),
        "доош сум" => Some(Key(40)),
        _ => {
            let movement = ["хулганаа ", "хулгана ", "заагчийг ", "курсор ", "mouse "]
                .iter().find_map(|prefix| s.strip_prefix(*prefix))?;
            let (direction, amount) = movement.split_once(' ').unwrap_or((movement, ""));
            let step = match amount.trim_end_matches(" пиксел") {
                "" | "хөдөлгө" => 60,
                "бага" | "арав" => 10,
                "зуун" | "зуу" => 100,
                "их" | "хоёр зуу" => 200,
                digits if digits.bytes().all(|c| c.is_ascii_digit()) => digits.parse().ok()?,
                _ => return None,
            };
            if !(1..=500).contains(&step) { return None; }
            match direction {
                "зүүн" | "зүүнш" | "left" => Some(Move(-step,0)),
                "баруун" | "баруунш" | "right" => Some(Move(step,0)),
                "дээш" | "up" => Some(Move(0,-step)),
                "доош" | "down" => Some(Move(0,step)),
                _ => None,
            }
        }
    }
}

pub struct Target {
    pub label: String,
    #[cfg(windows)] content: String,
    #[cfg(windows)] action: Action,
    #[cfg(windows)] anchor: Anchor,
}

#[cfg(windows)]
#[derive(PartialEq)]
struct Anchor { window: usize, pid: u32, child: usize, point: Option<(i32,i32)> }

#[cfg(windows)]
mod native {
    use super::*;
    use windows_sys::Win32::{Foundation::POINT, UI::{WindowsAndMessaging::*, Input::KeyboardAndMouse::*}};

    fn snapshot(action: Action) -> Result<Anchor> {
        let mut pid = 0;
        let mut point = None;
        unsafe {
            let window = if let Action::GridClick(_,x,y) = action {
                GetAncestor(WindowFromPoint(POINT{x,y}), GA_ROOT)
            } else { GetForegroundWindow() };
            if window.is_null() { return Err("Идэвхтэй цонх алга.".into()); }
            let thread = GetWindowThreadProcessId(window, &mut pid);
            if thread == 0 || pid == std::process::id() {
                return Err("Удирдах программаа урд гаргаад дуугаар команд өгнө үү.".into());
            }
            let child = if matches!(action, Action::Key(_) | Action::Dictate) {
                let mut info: GUITHREADINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
                if GetGUIThreadInfo(thread, &mut info) == 0 || info.hwndFocus.is_null() {
                    return Err("Гарын оролтын талбар тодорхойгүй байна.".into());
                }
                if action == Action::Dictate {
                    let mut class = [0u16; 128];
                    let n = GetClassNameW(info.hwndFocus, class.as_mut_ptr(), class.len() as i32);
                    let name = String::from_utf16_lossy(&class[..n as usize]).to_ascii_lowercase();
                    let style = GetWindowLongW(info.hwndFocus, GWL_STYLE) as u32;
                    // ES_PASSWORD and ES_READONLY. Refuse custom controls with unknown semantics.
                    if !(name == "edit" || name.starts_with("richedit")) || style & (0x20 | 0x800) != 0 {
                        return Err("Notepad эсвэл энгийн Edit/RichEdit талбар сонгоно уу.".into());
                    }
                }
                info.hwndFocus
            } else {
                let mut p = POINT { x:0, y:0 };
                if GetCursorPos(&mut p) == 0 { return Err("Заагч олдсонгүй.".into()); }
                if let Action::GridClick(_,x,y) = action {
                    if (p.x,p.y) != (x,y) { return Err("Заагч хөдөлсөн тул цуцаллаа.".into()); }
                }
                point = Some((p.x,p.y));
                let under = WindowFromPoint(p);
                if !matches!(action, Action::Move(..)) && GetAncestor(under, GA_ROOT) != window {
                    return Err("Заагч идэвхтэй цонхон дээр байх ёстой.".into());
                }
                under
            };
            Ok(Anchor { window:window as usize, pid, child:child as usize, point })
        }
    }

    pub fn select(action: Action, text: &str) -> Result<Target> {
        let anchor = snapshot(action)?;
        let mut buf = [0u16;256];
        let n = unsafe { GetWindowTextW(anchor.window as _,buf.as_mut_ptr(),256) };
        if n <= 0 { return Err("Цонхны нэр тодорхойгүй байна.".into()); }
        let label = format!("{} · {}", text, String::from_utf16_lossy(&buf[..n as usize]));
        let (label, content) = if action == Action::Dictate {
            (format!("Бичих · {}\n{}", String::from_utf16_lossy(&buf[..n as usize]), text), text.to_owned())
        } else { (label, String::new()) };
        Ok(Target { label, anchor, action, content })
    }

    fn send(action: Action, origin: Option<(i32,i32)>) -> Result<()> {
        use opendive_core::{Input, Button, Key, Point};
        let mut device = crate::opendive_input::SystemInput;
        match action {
            Action::Move(dx,dy) => {
                let (x,y) = origin.ok_or("Заагч алга.")?;
                device.move_to(Point::new(x.saturating_add(dx), y.saturating_add(dy)))
            }
            Action::Click(right) | Action::GridClick(right,_,_) =>
                device.click(if right { Button::Right } else { Button::Left }),
            // Win32 counts 120 units per notch, Enigo counts positive steps down.
            Action::Wheel(delta) => device.scroll(0, -(delta / 120)),
            Action::Key(code) => device.press(&[match code {
                9 => Key::Tab, 13 => Key::Enter, 32 => Key::Space,
                33 => Key::PageUp, 34 => Key::PageDown, 35 => Key::End, 36 => Key::Home,
                37 => Key::Left, 38 => Key::Up, 39 => Key::Right, 40 => Key::Down,
                _ => return Err("Дэмжигдээгүй товч.".into()),
            }]),
            Action::Dictate => return Err("Текстийг тусад нь шалгана.".into()),
        }.map_err(|e| format!("OpenDive оролтын алдаа · {e}").into())
    }

    pub fn apply(target: Target) -> Result<String> {
        unsafe {
            if [VK_CONTROL,VK_SHIFT,VK_MENU,VK_LWIN,VK_RWIN,VK_LBUTTON,VK_RBUTTON,VK_MBUTTON]
                .iter().any(|&key| GetAsyncKeyState(key as i32) < 0) {
                return Err("Дарсан товчоо суллаад дахин оролдоно уу.".into());
            }
            if snapshot(target.action)? != target.anchor {
                return Err("Цонх, фокус эсвэл заагч өөрчлөгдсөн тул цуцаллаа.".into());
            }
            match target.action {
                Action::Dictate => {
                    crate::dictation::validate(&target.content)?;
                    let mut batch = Vec::with_capacity(target.content.len() * 2);
                    for unit in target.content.encode_utf16() {
                        for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                            let mut e: INPUT = std::mem::zeroed();
                            e.r#type = INPUT_KEYBOARD;
                            e.Anonymous.ki.wScan = unit;
                            e.Anonymous.ki.dwFlags = flags;
                            batch.push(e);
                        }
                    }
                    let size = std::mem::size_of::<INPUT>() as i32;
                    let count = batch.len() as u32;
                    if SendInput(count, batch.as_ptr(), size) != count {
                        return Err("Текст дутуу орсон байж болно. Дахин бичүүлэхээс өмнө шалгана уу.".into());
                    }
                    return Ok("Текст илгээлээ. Бичсэнээ шалгана уу.".into());
                }
                // OpenDive has no Escape key. Keep the native pair and partial-send cleanup.
                Action::Key(27) => {
                    let mut events: [INPUT;2] = std::mem::zeroed();
                    for e in &mut events { e.r#type = INPUT_KEYBOARD; e.Anonymous.ki.wVk = 27; }
                    events[1].Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
                    let size = std::mem::size_of::<INPUT>() as i32;
                    let sent = SendInput(2, events.as_ptr(), size);
                    if sent != 2 {
                        if sent == 1 { SendInput(1, &events[1], size); }
                        return Err("Windows оролтыг бүрэн хүлээж авсангүй.".into());
                    }
                }
                action => send(action, target.anchor.point)?,
            }
        }
        Ok("Оролтыг илгээлээ.".into())
    }
}
#[cfg(windows)]
pub use native::{select, apply};
#[cfg(not(windows))]
pub fn select(_:Action,_:&str) -> Result<Target> { Err("Windows шаардлагатай.".into()) }
#[cfg(not(windows))]
pub fn apply(_:Target) -> Result<String> { Err("Windows шаардлагатай.".into()) }

#[test]
fn strict_controls() {
    use Action::*;
    for (s,a) in [("Хулганаа баруун 20 пиксел.", Move(20,0)),("Хулгана зүүн бага",Move(-10,0)),
        ("курсор дээш",Move(0,-60)),("Хулганаа доош их",Move(0,200)),("Зүүн товч дар",Click(false)),
        ("баруун товч дар",Click(true)),("доош гүйлгэ",Wheel(-360)),("Энтер дар!",Key(13)),
        ("эхэнд оч",Key(36)),("төгсгөлд оч",Key(35)),("хуудас дээш",Key(33)),("хуудас доош",Key(34)),("Таб дар",Key(9)),("Дээш сум",Key(38))] { assert_eq!(parse(s),Some(a)); }
    for s in ["битгий дар", "энтер дар уу?", "mouse up 0","mouse up 501","дар дараа нь дар","хулгана зүүн -1"] {
        assert_eq!(parse(s),None);
    }
}
