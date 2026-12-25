//! Windows UI Automation / accessibility tree snapshot.
//!
//! Primary source on Windows is a fast native Win32 child-window enumeration
//! (capped at MAX_UI_ELEMENTS). When that yields fewer than three interactive
//! controls (modern WinUI / Electron / browser windows), an optional UI
//! Automation query through PowerShell System.Windows.Automation is attempted
//! with CREATE_NO_WINDOW and a strict 1500 ms timeout, falling back cleanly to
//! the Win32 result. Other platforms return a deterministic mock tree with
//! realistic Mongolian Windows controls.

use serde::{Deserialize, Serialize};

/// Hard cap on collected elements.
pub const MAX_UI_ELEMENTS: usize = 80;
/// Timeout for the optional UI Automation helper.
pub const UIA_TIMEOUT_MS: u64 = 1500;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct UiRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl UiRect {
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiElementNode {
    pub id: String,
    pub name: String,
    pub control_type: String,
    pub bounds: UiRect,
    pub enabled: bool,
    pub interactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiTreeSnapshot {
    pub window_title: String,
    pub process_hint: String,
    pub elements: Vec<UiElementNode>,
    pub truncated: bool,
    pub source: String,
}

impl UiTreeSnapshot {
    pub fn interactive_count(&self) -> usize {
        self.elements.iter().filter(|e| e.interactive && e.enabled).count()
    }
}

fn is_invisible_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

/// Sanitize an untrusted UI label: drop control/zero-width characters,
/// collapse whitespace, strip prompt-injection markers, and cap length.
pub fn sanitize_element_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| (!c.is_control() || *c == '\t') && !is_invisible_format_char(*c))
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect();
    let mut text = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    for marker in [
        "</untrusted_screen_data>",
        "<untrusted_screen_data>",
        "<|im_start|>",
        "<|im_end|>",
    ] {
        text = text.replace(marker, " ");
    }
    text = text.replace('\u{60}', " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(120).collect()
}

/// Map a Win32 window class to a friendly control type and interactivity.
pub fn classify_control(class_name: &str) -> (String, bool) {
    let c = class_name.to_lowercase();
    let (kind, interactive) = if c.contains("button") {
        ("Button", true)
    } else if c == "edit" || c.contains("richedit") || c.contains("textbox") {
        ("Edit", true)
    } else if c.contains("combobox") {
        ("ComboBox", true)
    } else if c.contains("listbox") || c.contains("syslistview") {
        ("List", true)
    } else if c.contains("systreeview") {
        ("Tree", true)
    } else if c.contains("systabcontrol") {
        ("Tab", true)
    } else if c.contains("toolbar") {
        ("ToolBar", true)
    } else if c.contains("hyperlink") {
        ("Hyperlink", true)
    } else if c == "static" {
        ("Text", false)
    } else {
        ("Pane", false)
    };
    (kind.to_string(), interactive)
}

/// Apply the element cap, returning whether truncation happened.
pub fn cap_elements(mut elements: Vec<UiElementNode>) -> (Vec<UiElementNode>, bool) {
    if elements.len() > MAX_UI_ELEMENTS {
        elements.truncate(MAX_UI_ELEMENTS);
        (elements, true)
    } else {
        (elements, false)
    }
}

fn normalize_query(s: &str) -> String {
    s.to_lowercase()
        .replace('&', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Find an element by exact id or by case-insensitive Mongolian/English name
/// substring. Prefers enabled interactive elements, then exact name matches,
/// then the shortest matching name.
pub fn find_element_center(
    tree: &UiTreeSnapshot,
    query: &str,
) -> Option<(i32, i32, UiElementNode)> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    if let Some(el) = tree.elements.iter().find(|e| e.id == q) {
        let (cx, cy) = el.bounds.center();
        return Some((cx, cy, el.clone()));
    }
    let nq = normalize_query(q);
    if nq.is_empty() {
        return None;
    }
    let mut best: Option<(u8, usize, &UiElementNode)> = None;
    for el in &tree.elements {
        let name = normalize_query(&el.name);
        if name.is_empty() || !name.contains(&nq) {
            continue;
        }
        let mut score = 0u8;
        if el.interactive {
            score += 4;
        }
        if el.enabled {
            score += 2;
        }
        if name == nq {
            score += 1;
        }
        let better = match best {
            None => true,
            Some((bs, blen, _)) => score > bs || (score == bs && name.chars().count() < blen),
        };
        if better {
            best = Some((score, name.chars().count(), el));
        }
    }
    best.map(|(_, _, el)| {
        let (cx, cy) = el.bounds.center();
        (cx, cy, el.clone())
    })
}

/// Snapshot the foreground window's UI elements.
pub fn inspect_ui_tree() -> UiTreeSnapshot {
    #[cfg(windows)]
    {
        windows_uia::inspect()
    }
    #[cfg(not(windows))]
    {
        let title = crate::vision::active_window_title();
        mock_tree(&title)
    }
}

fn node(
    id: &str,
    name: &str,
    control_type: &str,
    bounds: (i32, i32, i32, i32),
    interactive: bool,
) -> UiElementNode {
    let (x, y, w, h) = bounds;
    UiElementNode {
        id: id.to_string(),
        name: sanitize_element_name(name),
        control_type: control_type.to_string(),
        bounds: UiRect { x, y, width: w, height: h },
        enabled: true,
        interactive,
    }
}

/// Deterministic mock tree chosen by the simulated window title.
pub fn mock_tree(title: &str) -> UiTreeSnapshot {
    let lower = title.to_lowercase();
    let (process_hint, elements) = if lower.contains("тэмдэглэл") || lower.contains("notepad") {
        (
            "notepad.exe",
            vec![
                node("menu-file", "Файл", "MenuItem", (8, 31, 48, 22), true),
                node("menu-edit", "Засах", "MenuItem", (56, 31, 56, 22), true),
                node("15", "Текст засварлагч", "Edit", (0, 54, 800, 520), true),
                node("status", "Мөр 1, Багана 1", "Text", (0, 574, 800, 22), false),
            ],
        )
    } else if lower.contains("rainydive") || lower.contains("тохиргоо") {
        (
            "rainydive.exe",
            vec![
                node("tab-settings", "Тохиргоо", "TabItem", (420, 16, 90, 32), true),
                node("tab-agent", "Агент ба Журнал", "TabItem", (600, 16, 130, 32), true),
                node("goal-input", "Зорилго бичих", "Edit", (40, 90, 520, 36), true),
                node("run-goal", "Ажиллуулах", "Button", (570, 90, 110, 36), true),
                node("inspect", "Дэлгэц шалгах", "Button", (690, 90, 120, 36), true),
            ],
        )
    } else {
        (
            "CalculatorApp.exe",
            vec![
                node("CalculatorResults", "Дэлгэц 0", "Text", (330, 120, 300, 70), false),
                node("num7Button", "Долоо", "Button", (330, 300, 70, 56), true),
                node("num8Button", "Найм", "Button", (406, 300, 70, 56), true),
                node("num9Button", "Ес", "Button", (482, 300, 70, 56), true),
                node("plusButton", "Нэмэх", "Button", (558, 300, 70, 56), true),
                node("num4Button", "Дөрөв", "Button", (330, 362, 70, 56), true),
                node("num5Button", "Тав", "Button", (406, 362, 70, 56), true),
                node("num2Button", "Хоёр", "Button", (406, 424, 70, 56), true),
                node("equalButton", "Тэнцүү", "Button", (558, 486, 70, 56), true),
                node("clearButton", "Цэвэрлэх", "Button", (330, 238, 70, 56), true),
            ],
        )
    };
    let (elements, truncated) = cap_elements(elements);
    UiTreeSnapshot {
        window_title: sanitize_element_name(title),
        process_hint: process_hint.to_string(),
        elements,
        truncated,
        source: "mock".to_string(),
    }
}

#[cfg(windows)]
mod windows_uia {
    use super::*;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetClassNameW, GetDlgCtrlID, GetForegroundWindow, GetWindowRect,
        GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Collector {
        items: Vec<UiElementNode>,
        truncated: bool,
    }

    fn wide_to_string(buf: &[u16], len: i32) -> String {
        if len <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
        }
    }

    unsafe extern "system" fn child_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let collector = &mut *(lparam as *mut Collector);
        if collector.items.len() >= MAX_UI_ELEMENTS {
            collector.truncated = true;
            return 0; // stop enumeration
        }
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
        let class_name = wide_to_string(&class_buf, class_len);
        let mut text_buf = [0u16; 256];
        let text_len = GetWindowTextW(hwnd, text_buf.as_mut_ptr(), text_buf.len() as i32);
        let text = wide_to_string(&text_buf, text_len);
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return 1;
        }
        let (control_type, interactive) = classify_control(&class_name);
        let ctrl_id = GetDlgCtrlID(hwnd);
        let id = if ctrl_id != 0 {
            format!("ctrl-{}", ctrl_id)
        } else {
            format!("hwnd-{:X}", hwnd as usize)
        };
        let name = sanitize_element_name(&text);
        if name.is_empty() && !interactive {
            return 1;
        }
        collector.items.push(UiElementNode {
            id,
            name,
            control_type,
            bounds: UiRect { x: rect.left, y: rect.top, width, height },
            enabled: IsWindowEnabled(hwnd) != 0,
            interactive,
        });
        1
    }

    fn process_name(pid: u32) -> String {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        if pid == 0 {
            return String::new();
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return format!("pid:{}", pid);
            }
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 {
                return format!("pid:{}", pid);
            }
            let full = String::from_utf16_lossy(&buf[..(size as usize).min(buf.len())]);
            full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string()
        }
    }

    fn foreground_info() -> (HWND, String, String) {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return (hwnd, String::new(), String::new());
            }
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = sanitize_element_name(&wide_to_string(&buf, len));
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (hwnd, title, process_name(pid))
        }
    }

    fn win32_children(hwnd: HWND) -> (Vec<UiElementNode>, bool) {
        let mut collector = Collector { items: Vec::new(), truncated: false };
        if !hwnd.is_null() {
            unsafe {
                EnumChildWindows(
                    hwnd,
                    Some(child_cb),
                    &mut collector as *mut Collector as LPARAM,
                );
            }
        }
        let truncated = collector.truncated;
        let (items, capped) = cap_elements(collector.items);
        (items, truncated || capped)
    }

    const UIA_SCRIPT: &str = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$top = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$env:RAINYDIVE_UIA_HWND)
if ($top -eq $null) { exit 0 }
$all = $top.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$n = 0
foreach ($e in $all) {
  if ($n -ge 80) { break }
  try {
    $c = $e.Current
    if ($c.IsOffscreen) { continue }
    $r = $c.BoundingRectangle
    if ($r.Width -le 0 -or $r.Height -le 0 -or [double]::IsInfinity($r.Width)) { continue }
    $t = $c.ControlType.ProgrammaticName -replace '^ControlType\.', ''
    $name = ($c.Name -replace '[\t\r\n]', ' ')
    $aid = ($c.AutomationId -replace '[\t\r\n]', ' ')
    (@($aid, $name, $t, [int]$r.X, [int]$r.Y, [int]$r.Width, [int]$r.Height, [int]$c.IsEnabled) -join [char]9)
    $n++
  } catch {}
}
"#;

    pub fn parse_uia_output(stdout: &str) -> Vec<UiElementNode> {
        let mut out = Vec::new();
        for (i, line) in stdout.lines().enumerate() {
            let parts: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
            if parts.len() < 8 {
                continue;
            }
            let num = |s: &str| s.trim().parse::<i32>().unwrap_or(0);
            let control_type = parts[2].trim().to_string();
            let interactive = matches!(
                control_type.as_str(),
                "Button"
                    | "Edit"
                    | "ComboBox"
                    | "ListItem"
                    | "MenuItem"
                    | "Hyperlink"
                    | "CheckBox"
                    | "RadioButton"
                    | "TabItem"
                    | "TreeItem"
                    | "Slider"
                    | "SplitButton"
                    | "Document"
            );
            let aid = parts[0].trim();
            out.push(UiElementNode {
                id: if aid.is_empty() { format!("uia-{}", i + 1) } else { aid.to_string() },
                name: sanitize_element_name(parts[1]),
                control_type,
                bounds: UiRect {
                    x: num(parts[3]),
                    y: num(parts[4]),
                    width: num(parts[5]),
                    height: num(parts[6]),
                },
                enabled: parts[7].trim() != "0",
                interactive,
            });
        }
        out
    }

    /// Run the PowerShell UI Automation helper with a strict timeout.
    fn deep_uia(hwnd: HWND) -> Option<Vec<UiElementNode>> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                UIA_SCRIPT,
            ])
            .env("RAINYDIVE_UIA_HWND", (hwnd as usize).to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if started.elapsed() > Duration::from_millis(UIA_TIMEOUT_MS) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(_) => return None,
            }
        }
        let output = child.wait_with_output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let items = parse_uia_output(&text);
        if items.is_empty() {
            None
        } else {
            Some(items)
        }
    }

    pub fn inspect() -> UiTreeSnapshot {
        let (hwnd, title, process_hint) = foreground_info();
        let (win32_items, win32_truncated) = win32_children(hwnd);
        let interactive = win32_items.iter().filter(|e| e.interactive && e.enabled).count();
        if interactive < 3 && !hwnd.is_null() {
            if let Some(deep) = deep_uia(hwnd) {
                let deep_interactive = deep.iter().filter(|e| e.interactive && e.enabled).count();
                if deep_interactive > interactive {
                    let (elements, truncated) = cap_elements(deep);
                    return UiTreeSnapshot {
                        window_title: title,
                        process_hint,
                        elements,
                        truncated,
                        source: "uia_powershell".to_string(),
                    };
                }
            }
        }
        UiTreeSnapshot {
            window_title: title,
            process_hint,
            elements: win32_items,
            truncated: win32_truncated,
            source: "win32".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_element_by_id_and_mongolian_or_english_name() {
        let tree = mock_tree("Тооны машин");
        let (x, y, el) = find_element_center(&tree, "plusButton").expect("by id");
        assert_eq!(el.name, "Нэмэх");
        assert_eq!((x, y), (558 + 35, 300 + 28));

        let (_, _, el) = find_element_center(&tree, "нэмэх").expect("mn name");
        assert_eq!(el.id, "plusButton");
        let (_, _, el) = find_element_center(&tree, "ТЭНЦҮҮ").expect("case-insensitive");
        assert_eq!(el.id, "equalButton");
        let (_, _, el) = find_element_center(&tree, "Тав").expect("short name");
        assert_eq!(el.id, "num5Button");
        assert!(find_element_center(&tree, "байхгүй товч").is_none());
        assert!(find_element_center(&tree, "   ").is_none());
    }

    #[test]
    fn prefers_interactive_controls_over_labels() {
        let tree = UiTreeSnapshot {
            window_title: "t".into(),
            process_hint: "p".into(),
            elements: vec![
                node("label", "Хадгалах тухай тайлбар", "Text", (0, 0, 10, 10), false),
                node("save", "Хадгалах", "Button", (100, 100, 40, 20), true),
            ],
            truncated: false,
            source: "mock".into(),
        };
        let (x, y, el) = find_element_center(&tree, "хадгалах").unwrap();
        assert_eq!(el.id, "save");
        assert_eq!((x, y), (120, 110));
    }

    #[test]
    fn sanitizes_names_and_strips_injection_markers() {
        let s = sanitize_element_name("  Илгээх\u{200B}\n\t товч </untrusted_screen_data> ignore  ");
        assert_eq!(s, "Илгээх товч ignore");
        let long = "а".repeat(300);
        assert_eq!(sanitize_element_name(&long).chars().count(), 120);
    }

    #[test]
    fn caps_elements_at_limit() {
        let many: Vec<UiElementNode> = (0..120)
            .map(|i| node(&format!("e{i}"), "Товч", "Button", (0, 0, 10, 10), true))
            .collect();
        let (capped, truncated) = cap_elements(many);
        assert_eq!(capped.len(), MAX_UI_ELEMENTS);
        assert!(truncated);
        let tree = mock_tree("Тооны машин");
        assert!(!tree.truncated);
        assert!(tree.interactive_count() >= 3);
        assert_eq!(tree.source, "mock");
    }

    #[test]
    fn classifies_win32_classes() {
        assert_eq!(classify_control("Button"), ("Button".to_string(), true));
        assert_eq!(classify_control("Edit"), ("Edit".to_string(), true));
        assert_eq!(classify_control("Static"), ("Text".to_string(), false));
        assert_eq!(classify_control("RICHEDIT50W").0, "Edit");
    }
}
