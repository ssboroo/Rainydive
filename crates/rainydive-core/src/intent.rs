mod near;
pub use near::resolve_desktop;
use serde::{Deserialize, Serialize};

use crate::personal::CustomPhrase;

/// Supported native Windows applications that can be opened deterministically offline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTarget {
    Calculator,
    Notepad,
    Paint,
    TaskManager,
    Explorer,
    Browser,
}

impl AppTarget {
    pub fn display_mn(&self) -> &'static str {
        match self {
            Self::Calculator => "Тооны машин",
            Self::Notepad => "Тэмдэглэлийн дэвтэр (Notepad)",
            Self::Paint => "Зургийн самбар (Paint)",
            Self::TaskManager => "Таск менежер",
            Self::Explorer => "Файл хөтөч (Explorer)",
            Self::Browser => "Вэб хөтөч",
        }
    }

    pub fn windows_command(&self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Calculator => ("calc.exe", &[]),
            Self::Notepad => ("notepad.exe", &[]),
            Self::Paint => ("mspaint.exe", &[]),
            Self::TaskManager => ("taskmgr.exe", &[]),
            Self::Explorer => ("explorer.exe", &[]),
            Self::Browser => ("cmd", &["/C", "start", "", "https://"]),
        }
    }
}

/// File filter categories for folder listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    All,
    Excel,
    Pdf,
    Word,
    Image,
}

impl FileCategory {
    pub fn extensions(&self) -> &'static [&'static str] {
        match self {
            Self::All => &[],
            Self::Excel => &["xlsx", "xls", "xlsm", "csv"],
            Self::Pdf => &["pdf"],
            Self::Word => &["docx", "doc"],
            Self::Image => &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
        }
    }

    pub fn label_mn(&self) -> &'static str {
        match self {
            Self::All => "Бүх файл",
            Self::Excel => "Excel хүснэгт",
            Self::Pdf => "PDF баримт",
            Self::Word => "Word баримт",
            Self::Image => "Зураг",
        }
    }
}

/// Deterministic window management actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowCommand {
    Minimize,
    Maximize,
    Restore,
    Focus { target: String },
    List,
    SnapLeft,
    SnapRight,
}

/// System volume adjustment requested by voice/text command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeCommand {
    Up { steps: u8 },
    Down { steps: u8 },
    MuteToggle,
}

/// Universal & app-aware keyboard shortcut actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    Copy,
    Paste,
    Cut,
    Undo,
    Redo,
    SelectAll,
    Save,
    NewFile,
    Print,
    Find,
    ZoomIn,
    ZoomOut,
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PrevTab,
    Refresh,
    Back,
    Forward,
    Bookmark,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    Fullscreen,
    StartSlideshow,
    ToggleMic,
    ToggleCamera,
    OpenTerminal,
    CommandPalette,
    RunCode,
    Screenshot,
    ShowDesktop,
    SwitchWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Parsed user intent from Mongolian (Cyrillic/Latin) or natural conversational phrasing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    MergeExcel { folder: Option<String> },
    InspectExcel { path: String },
    OfficeOpen { name: String }, OfficeFind { term: String }, OfficePick { index: usize }, OfficeNext,
    ListFiles { category: FileCategory, folder: Option<String> },
    OpenFolder { folder: String },
    OpenApp { app: AppTarget },
    OpenCatalogApp { app_id: String, name: String },
    OpenDynamicApp { query: String },
    SwitchApp { target: String },
    CloseApp { target: String },
    Hotkey { action: HotkeyAction, label_mn: String },
    Scroll { direction: ScrollDirection, clicks: i32 },
    PlayMusic { query: Option<String>, platform: String },
    OpenUrl { label: String, url: String },
    CheckWeather { city: String },
    ComposeEmail { to: String, subject: String, body: String },
    CheckTimeDate,
    Calculate {
        expression: String,
        open_app: bool,
        computed_result: Option<String>,
    },
    OpenAndType {
        app: AppTarget,
        text: String,
        save: bool,
    },
    WebSearch {
        engine: String,
        query: String,
        url: String,
    },
    Window { command: WindowCommand },
    Volume { action: VolumeCommand },
    Dictate { text: String },
    VoiceGrid { cell: Option<u8> },
    CustomPhrase { phrase_id: String, name: String, mapped_command: String },
    RiskySystemAction { action_summary: String, raw: String },
    Clarify { reason_mn: String, original: String },
    AgentPlan { goal: String, steps_hint: Vec<String> },
}

/// Normalize Mongolian Cyrillic + common Latin transliterations into a consistent lowercase form.
pub fn normalize_mn(input: &str) -> String {
    let trimmed = input.trim();
    let lower = trimmed.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut prev_space = false;
    for ch in lower.chars() {
        let mapped = match ch {
            'ё' => 'е',
            '\t' | '\n' | '\r' => ' ',
            _ => ch,
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Strip wake word «Рэйни» / "rainy" prefix if present.
pub fn strip_wake_word(input: &str) -> (bool, String) {
    let norm = normalize_mn(input);
    let stems = [
        "рэйний", "рейний", "рэйни", "рейни", "райни", "рэйне", "рени",
        "рэйн", "рейн", "rainy", "reini", "raine", "брэн", "брин",
    ];
    for stem in stems {
        if let Some(after) = norm.strip_prefix(stem) {
            let trimmed = after.trim_start_matches([',', '.', '!', '?', ':', ' ']);
            if after.is_empty() || after.starts_with([',', '.', '!', '?', ':', ' ']) {
                return (true, trimmed.trim().to_string());
            }
        }
    }
    (false, norm)
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| text.contains(n))
}

fn is_negation(norm: &str) -> bool {
    contains_any(
        norm,
        &[
            "битгий", "бүү ", "хэрэггүй", "болиорой", "боль", "бүүр боль",
            "bitgii", "hereggui", "boli", "don't", "do not", "cancel",
        ],
    )
}

fn is_question(norm: &str) -> bool {
    norm.ends_with('?')
        || contains_any(
            norm,
            &[
                "яаж ", "ямар ", "хэрхэн ", "юу вэ", "чадах уу", "болох уу",
                "yaaj ", "yamar ", "herhen ", "yuu ve", "chadah uu",
            ],
        )
}

fn is_multi_step(norm: &str) -> bool {
    contains_any(
        norm,
        &[
            " дараа нь ", " тэгээд ", " хийгээд ", " ороод ", " мөн ", " болоод ",
            " daraa ni ", " tegeed ", " then ", " and then ",
        ],
    )
}

fn detect_risky_action(norm: &str) -> Option<&'static str> {
    if contains_any(norm, &["устга", "арч", "ustga", "delete", "remove file", "format"]) {
        return Some("Файл эсвэл өгөгдөл устгах үйлдэл");
    }
    if contains_any(
        norm,
        &["имэйл илгээ", "мессеж илгээ", "илгээгээрэй", "ilgee", "send message"],
    ) {
        return Some("Гадагш мессеж эсвэл имэйл илгээх үйлдэл");
    }
    if contains_any(norm, &["худалдаж ав", "төлбөр төл", "захиалга баталгаажуул", "purchase", "buy ", "checkout"]) {
        return Some("Худалдан авалт эсвэл төлбөрийн үйлдэл");
    }
    if contains_any(norm, &["унтраа", "дахин асаа", "restart", "shutdown"]) {
        return Some("Компьютер унтраах эсвэл дахин асаах үйлдэл");
    }
    None
}

fn parse_grid_number(norm: &str) -> Option<u8> {
    let words: [(&str, u8); 18] = [
        ("нэг", 1), ("хоёр", 2), ("гурав", 3), ("дөрөв", 4), ("тав", 5),
        ("зургаа", 6), ("долоо", 7), ("найм", 8), ("ес", 9),
        ("neg", 1), ("hoyor", 2), ("gurav", 3), ("duruv", 4), ("tav", 5),
        ("zurgaa", 6), ("doloo", 7), ("naim", 8), ("yes", 9),
    ];
    for (w, n) in words {
        if norm.contains(w) {
            return Some(n);
        }
    }
    for ch in norm.chars() {
        if ('1'..='9').contains(&ch) {
            return Some((ch as u8) - b'0');
        }
    }
    None
}

/// Parse a Mongolian (Cyrillic/Latin) command into a structured Intent.
pub fn parse_command(raw: &str, custom_phrases: &[CustomPhrase]) -> Intent {
    let (_, cleaned) = strip_wake_word(raw);
    if cleaned.is_empty() {
        return Intent::Clarify {
            reason_mn: "Та юу хийлгэхээ тодорхой хэлнэ үү.".to_string(),
            original: raw.to_string(),
        };
    }

    if is_negation(&cleaned) {
        return Intent::Clarify {
            reason_mn: "Үгүйсгэсэн утга илэрсэн тул ямар ч үйлдэл хийсэнгүй. Хэрэв зогсоох бол «Яаралтай зогсоох» товчийг ашиглаарай.".to_string(),
            original: raw.to_string(),
        };
    }

    // Corrections take precedence over broad user shortcuts but only for
    // the complete utterance. Keep negation checks above this point.
    let exact = |text: &str| normalize_mn(text).trim_end_matches(['.', '!', '?', ',', '…', ' ']).to_owned();
    let key = exact(&cleaned);
    for phrase in custom_phrases.iter().filter(|p| p.enabled && p.id.starts_with("heard-")) {
        if !key.is_empty() && exact(&phrase.trigger) == key && detect_risky_action(&cleaned).is_none() {
            return Intent::CustomPhrase {
                phrase_id: phrase.id.clone(),
                name: phrase.name.clone(),
                mapped_command: phrase.action_command.clone(),
            };
        }
    }
    for phrase in custom_phrases.iter().filter(|p| !p.id.starts_with("heard-")) {
        if !phrase.enabled {
            continue;
        }
        let trigger_norm = normalize_mn(&phrase.trigger);
        if !trigger_norm.is_empty() && (cleaned == trigger_norm || cleaned.contains(&trigger_norm)) {
            return Intent::CustomPhrase {
                phrase_id: phrase.id.clone(),
                name: phrase.name.clone(),
                mapped_command: phrase.action_command.clone(),
            };
        }
    }

    if let Some(task) = crate::simple::lookup(&key) {
        return task.intent();
    }

    if let Some(summary) = detect_risky_action(&cleaned) {
        return Intent::RiskySystemAction {
            action_summary: summary.to_string(),
            raw: raw.to_string(),
        };
    }

    if matches!(key.as_str(),
        "toonii mashinaa nee" | "toonii mashin nee" | "tooni mashinaa nee" |
        "тооны машинаа нээ" | "тооны машинаа нээгээч" | "тооны машин нээ ээ" |
        "тооны машин нээж өгөөч" | "тоны машинаа нээ" | "тооны машин нэ")
    {
        return Intent::OpenApp { app: AppTarget::Calculator };
    }

    if let Some(turn) = crate::follow::parse(&cleaned) { return turn; }
    // Web search: "Google дээр ... хай", "YouTube дээр ... хай", "Хөтөч нээгээд ... хай"
    if let Some((engine, query, url)) = parse_web_search(&cleaned) {
        return Intent::WebSearch { engine, query, url };
    }

    if let Some(request) = crate::documents::request(&cleaned) {
        return request;
    }

    // Everyday 1: Current local time & date (100% offline, before is_question)
    if is_time_date_query(&cleaned) {
        return Intent::CheckTimeDate;
    }

    // Everyday 2: Live weather check (before is_question because "цаг агаар ямар байна?" is a question)
    if let Some(city) = parse_weather_query(&cleaned) {
        return Intent::CheckWeather { city };
    }

    // Everyday 3: Compose email (opens pre-filled mailto: draft for user to review & send)
    if let Some((to, subject, body)) = parse_compose_email(&cleaned) {
        return Intent::ComposeEmail { to, subject, body };
    }

    // Everyday 4: Play music / YouTube song
    if let Some((query, platform)) = parse_play_music(&cleaned) {
        return Intent::PlayMusic { query, platform };
    }

    // Prefer direct Calculate / OpenAndType intents over generic AgentPlan
    if contains_any(&cleaned, &["тооны машин", "тоны машин", "калькулятор", "calculator", "tooni mashin"]) {
        if let Some(expr) = extract_math_expression(&cleaned) {
            let computed = eval_math_expression(&expr).map(format_math_result);
            return Intent::Calculate {
                expression: expr,
                open_app: true,
                computed_result: computed,
            };
        }
    }

    // Compound "<app> нээгээд <action>" for any of the 100 apps (e.g. "Word нээгээд Сайн байна уу гэж бичээд хадгал")
    if let Some(steps) = split_open_and_chain(&cleaned) {
        return Intent::AgentPlan {
            goal: raw.trim().to_string(),
            steps_hint: steps,
        };
    }

    if is_multi_step(&cleaned) {
        let split_markers = [" дараа нь ", " тэгээд ", " хийгээд ", " ороод ", " мөн ", " болоод ", " daraa ni ", " tegeed ", " and then ", " then "];
        let mut steps = vec![cleaned.clone()];
        for m in split_markers {
            if cleaned.contains(m) {
                steps = cleaned
                    .split(m)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                break;
            }
        }
        return Intent::AgentPlan {
            goal: raw.trim().to_string(),
            steps_hint: steps,
        };
    }

    if is_question(&cleaned) {
        return Intent::Clarify {
            reason_mn: "Энэ нь асуулт шиг сонсогдож байна. Шууд үйлдэл гүйцэтгэх бол тодорхой команд өгнө үү (ж.нь: «Тооны машин нээ», «Excel нэгтгэ»).".to_string(),
            original: raw.to_string(),
        };
    }

    for prefix in ["бич:", "бич ", "бичээд өг ", "диктовка ", "bich:", "bich ", "type "] {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            let text = rest.trim();
            if !text.is_empty() {
                return Intent::Dictate {
                    text: text.to_string(),
                };
            }
        }
    }

    // Suffix dictation: "Сайн байна уу гэж бич" / "... гэж бичээд"
    if let Some(text) = extract_suffix_dictate(&cleaned) {
        return Intent::Dictate { text };
    }

    // Universal & app-aware keyboard shortcuts
    if let Some((action, label_mn)) = parse_hotkey_command(&cleaned) {
        return Intent::Hotkey { action, label_mn };
    }

    // Mouse wheel scrolling ("доош гүйлгэ", "дээш гүйлгэ")
    if let Some(dir) = parse_scroll_command(&cleaned) {
        return Intent::Scroll { direction: dir, clicks: 5 };
    }

    // Popular web shortcuts & direct domain opening ("youtube нээ", "facebook нээ", "gmail нээ", "ikon.mn нээ")
    if let Some((label, url)) = parse_open_url(&cleaned) {
        return Intent::OpenUrl { label, url };
    }

    // 100-program catalog: Open / Switch / Close (skip native Paint/Notepad/Excel-merge/ListFiles collisions)
    if !contains_any(&cleaned, &["нэгтгэ", "нийлүүл", "жагсаа", "файл", "баримт"]) {
        if let Some(app) = crate::apps_catalog::find_catalog_app(&cleaned) {
            if contains_any(&cleaned, &["хаа", "устга биш", "зогсоо", "close", "exit", "quit"]) {
                return Intent::CloseApp { target: app.name.to_string() };
            }
            if contains_any(&cleaned, &["шилж", "гарга", "руу ор", "switch", "focus"]) {
                return Intent::SwitchApp { target: app.name.to_string() };
            }
            if app.id != "microsoft-paint" {
                return Intent::OpenCatalogApp {
                    app_id: app.id.to_string(),
                    name: app.name.to_string(),
                };
            }
        }
    }

    if contains_any(&cleaned, &["excel", "эксел", "эксель", "хүснэгт", "husnegt"])
        && contains_any(&cleaned, &["нэгтгэ", "нийлүүл", "negtge", "niiluul", "merge"])
    {
        return Intent::MergeExcel { folder: None };
    }
    if contains_any(&cleaned, &["excel", "эксел", "эксель"])
        && contains_any(&cleaned, &["шалга", "хар", "унш", "inspect", "shalg"])
    {
        return Intent::InspectExcel {
            path: cleaned.clone(),
        };
    }

    if contains_any(&cleaned, &["тор", "дэлгэцийн тор", "grid", "нүд", "nud"]) {
        return Intent::VoiceGrid {
            cell: parse_grid_number(&cleaned),
        };
    }

    if contains_any(&cleaned, &["файл", "баримт", "жагсаа", "хай", "file", "list", "зурагнууд"]) {
        let category = if contains_any(&cleaned, &["excel", "эксел", "эксель", "хүснэгт", "xlsx"]) {
            FileCategory::Excel
        } else if contains_any(&cleaned, &["pdf", "пдф"]) {
            FileCategory::Pdf
        } else if contains_any(&cleaned, &["word", "ворд", "docx"]) {
            FileCategory::Word
        } else if contains_any(&cleaned, &["зураг", "zurag", "image", "png", "jpg"]) {
            FileCategory::Image
        } else {
            FileCategory::All
        };
        return Intent::ListFiles {
            category,
            folder: None,
        };
    }

    // System volume (before window rules so "дууны цонх" style phrases stay safe).
    if let Some(action) = parse_volume_command(&cleaned) {
        return Intent::Volume { action };
    }

    if contains_any(&cleaned, &["цонх", "tsonh", "window"]) {
        let snap_word = contains_any(&cleaned, &["наа", "байрлуул", "зэрэгцүүл", "snap", "naa"]);
        if snap_word && contains_any(&cleaned, &["баруун", "baruun", "right"]) {
            return Intent::Window {
                command: WindowCommand::SnapRight,
            };
        }
        if snap_word {
            return Intent::Window {
                command: WindowCommand::SnapLeft,
            };
        }
        if contains_any(&cleaned, &["жижигрүүл", "хураа", "minimize", "jijigruul"]) {
            return Intent::Window {
                command: WindowCommand::Minimize,
            };
        }
        if contains_any(&cleaned, &["томруул", "дэлгэ", "maximize", "tomruul"]) {
            return Intent::Window {
                command: WindowCommand::Maximize,
            };
        }
        if contains_any(&cleaned, &["сэргээ", "буцаа", "restore", "sergee"]) {
            return Intent::Window {
                command: WindowCommand::Restore,
            };
        }
        if contains_any(&cleaned, &["жагсаа", "хар", "list"]) {
            return Intent::Window {
                command: WindowCommand::List,
            };
        }
        return Intent::Window {
            command: WindowCommand::Focus { target: cleaned },
        };
    }

    // Multi-step Calculator: "Тооны машин нээгээд 25+75 бод", "Тооны машин нээгээд 120 үржих 5 бод",
    // "Тооны машин нээгээд хорин тав дээр далан тавыг нэм", or direct "25+75 бод"
    let mentions_calc = contains_any(
        &cleaned,
        &[
            "тооны машин",
            "тоны машин",
            "калькулятор",
            "tooni mashin",
            "calculator",
            "calc",
        ],
    );
    let mentions_compute = contains_any(
        &cleaned,
        &[
            "бод", "тооц", "нэм", "ням", "хас", "үрж", "хуваа", "дээр",
            "calculate", "compute", "+", "-", "*", "/", "×", "÷", "=",
        ],
    );
    if mentions_calc || mentions_compute {
        if let Some(expr) = extract_math_expression(&cleaned) {
            let computed = eval_math_expression(&expr).map(format_math_result);
            return Intent::Calculate {
                expression: expr,
                open_app: true,
                computed_result: computed,
            };
        }
        if mentions_calc {
            return Intent::OpenApp {
                app: AppTarget::Calculator,
            };
        }
    }

    // Multi-step Notepad: "Тэмдэглэл нээгээд сайн байна уу бич" / "Notepad нээгээд ... бич"
    if contains_any(&cleaned, &["тэмдэглэл", "нотпад", "notepad", "temdeglel"]) {
        if let Some((text, save)) = extract_open_and_type_text(&cleaned) {
            return Intent::OpenAndType {
                app: AppTarget::Notepad,
                text,
                save,
            };
        }
        return Intent::OpenApp {
            app: AppTarget::Notepad,
        };
    }
    if contains_any(&cleaned, &["зургийн самбар", "пэйнт", "paint", "mspaint"]) {
        return Intent::OpenApp {
            app: AppTarget::Paint,
        };
    }
    if contains_any(&cleaned, &["таск менежер", "task manager", "taskmgr"]) {
        return Intent::OpenApp {
            app: AppTarget::TaskManager,
        };
    }
    if contains_any(&cleaned, &["файл хөтөч", "explorer", "хавтас нээ", "havtas nee"]) {
        return Intent::OpenApp {
            app: AppTarget::Explorer,
        };
    }
    if contains_any(&cleaned, &["хөтөч", "браузер", "browser", "chrome", "edge"]) {
        return Intent::OpenApp {
            app: AppTarget::Browser,
        };
    }

    if contains_any(&cleaned, &["хавтас", "folder", "havtas"]) {
        return Intent::OpenFolder { folder: cleaned };
    }

    // Dynamic fallback: any installed Windows program via Start Menu scanner ("<name> нээ" / "<name> хаа" / "<name> руу шилж")
    if let Some(intent) = parse_dynamic_app_command(&cleaned) {
        return intent;
    }

    if cleaned.split_whitespace().count() >= 3 {
        Intent::AgentPlan {
            goal: raw.trim().to_string(),
            steps_hint: vec![cleaned],
        }
    } else {
        Intent::Clarify {
            reason_mn: format!("«{}» командыг бүрэн таньсангүй. Тодруулж хэлнэ үү.", raw.trim()),
            original: raw.to_string(),
        }
    }
}

/// Detect a volume command. Requires a sound noun plus a direction/mute verb so
/// unrelated words containing "дуу" (e.g. "дуудах") are not captured.
fn parse_volume_command(cleaned: &str) -> Option<VolumeCommand> {
    let noun = contains_any(
        cleaned,
        &["дуу", "дууг", "дууны", "чимээ", "чанга", "volume", "дууг"],
    );
    if !noun {
        return None;
    }
    let steps = cleaned
        .split(|c: char| !c.is_ascii_digit())
        .find(|t| !t.is_empty())
        .and_then(|t| t.parse::<u32>().ok())
        .map(|n| n.clamp(1, 25) as u8)
        .unwrap_or(5);
    if contains_any(cleaned, &["дуугүй", "mute", "дууг хаа", "дуу хаа", "чимээгүй"]) {
        return Some(VolumeCommand::MuteToggle);
    }
    if contains_any(cleaned, &["сул", "багасга", "бууруул", "нам", "down", "sul", "bagasga"]) {
        return Some(VolumeCommand::Down { steps });
    }
    if contains_any(
        cleaned,
        &["чанга", "ч ангал", "ч янгал", "ихэсгэ", "нэмэ", "өсгө", "up", "changa", "nem"],
    ) {
        return Some(VolumeCommand::Up { steps });
    }
    None
}


/// Extract text to type from commands like "Тэмдэглэл нээгээд сайн байна уу бич" or "Notepad нээгээд hello гэж бич".
fn extract_open_and_type_text(cleaned: &str) -> Option<(String, bool)> {
    let has_type_verb = contains_any(cleaned, &["бич", "bich", "type "]);
    if !has_type_verb {
        return None;
    }
    let save = contains_any(cleaned, &["хадгал", "hadgal", "save"]);
    let after_open = ["нээгээд ", "нээж ", "neegeed ", "open and type ", "open "]
        .iter()
        .find_map(|m| cleaned.split_once(m).map(|(_, r)| r))
        .unwrap_or(cleaned);
    let mut text = after_open.trim().to_string();
    for suffix in [
        " гэж бичээд хадгал",
        " бичээд хадгал",
        " гэж бичээд өг",
        " гэж бич",
        " бичээд өг",
        " бичээрэй",
        " бич",
        " bich",
    ] {
        if let Some(stripped) = text.strip_suffix(suffix) {
            text = stripped.trim().to_string();
            break;
        }
    }
    let text = text.trim_matches(|c| c == '"' || c == '\'' || c == '«' || c == '»').trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some((text, save))
    }
}

/// Percent-encode a UTF-8 query string for Google / YouTube search URLs.
pub fn percent_encode_query(q: &str) -> String {
    let mut out = String::with_capacity(q.len() * 3);
    for b in q.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

/// Parse web search intents like "Хөтөч нээгээд монгол цаг агаар хай",
/// "Google дээр Rust хай", "YouTube дээр монгол дуу хай".
pub fn parse_web_search(cleaned: &str) -> Option<(String, String, String)> {
    let is_youtube = contains_any(cleaned, &["youtube", "юүтүб", "ютүб", "ютуб"]);
    let is_google = contains_any(cleaned, &["google", "гүүгл", "гугл"]);
    let is_browser = contains_any(cleaned, &["хөтөч", "браузер", "browser", "chrome", "edge"]);
    let has_search = contains_any(cleaned, &["хай", "search", "олуул", "үз"]);
    if !has_search || !(is_youtube || is_google || is_browser) {
        return None;
    }

    let mut q = cleaned.to_string();
    for marker in [
        " дээр ", " нээгээд ", " ороод ", " руу ороод ", " -аас ",
        "youtube ", "юүтүб ", "ютүб ", "ютуб ",
        "google ", "гүүгл ", "гугл ",
        "хөтөч ", "браузер ", "browser ",
    ] {
        if let Some((_, rest)) = q.split_once(marker) {
            q = rest.trim().to_string();
        }
    }
    for suffix in [" гэж хайгаад өг", " гэж хай", " хайгаад өг", " хайж өг", " хайх", " хай", " search"] {
        if let Some(stripped) = q.strip_suffix(suffix) {
            q = stripped.trim().to_string();
            break;
        }
    }
    let query = q.trim_matches(|c| c == '"' || c == '\'' || c == '«' || c == '»').trim().to_string();
    if query.is_empty() {
        return None;
    }
    let encoded = percent_encode_query(&query);
    if is_youtube {
        Some((
            "YouTube".into(),
            query,
            format!("https://www.youtube.com/results?search_query={encoded}"),
        ))
    } else {
        Some((
            "Google".into(),
            query,
            format!("https://www.google.com/search?q={encoded}"),
        ))
    }
}

/// Convert spoken Mongolian numbers & math operators into a clean arithmetic expression
/// (e.g. "25+75", "120*5", "хорин тав дээр далан тавыг нэм" -> "25+75").
pub fn extract_math_expression(input: &str) -> Option<String> {
    let norm = normalize_mn(input)
        .replace('×', " * ")
        .replace('÷', " / ")
        .replace('−', " - ");

    // Replace Mongolian spoken operator phrases with symbolic operators.
    let mut s = format!(" {} ", norm);
    for (phrase, op) in [
        (" нэмэх нь ", " + "),
        (" дээр ", " + "),
        (" нэмэх ", " + "),
        (" нэмээд ", " + "),
        (" хасах нь ", " - "),
        (" хасах ", " - "),
        (" үржих нь ", " * "),
        (" үржүүлэх нь ", " * "),
        (" үржих ", " * "),
        (" үржүүлэх ", " * "),
        (" хуваах нь ", " / "),
        (" хуваах ", " / "),
        (" plus ", " + "),
        (" minus ", " - "),
        (" times ", " * "),
        (" divided by ", " / "),
    ] {
        s = s.replace(phrase, op);
    }

    // Tokenize, turning Mongolian number words into numeric tokens and preserving digits/operators.
    let tokens: Vec<String> = s
        .replace('+', " + ")
        .replace('-', " - ")
        .replace('*', " * ")
        .replace('/', " / ")
        .replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, ',' | ';' | '?' | '!' | '=')).to_string())
        .filter(|t| !t.is_empty())
        .collect();

    let mut out_tokens: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        if matches!(tok.as_str(), "+" | "-" | "*" | "/" | "(" | ")") {
            out_tokens.push(tok.clone());
            i += 1;
            continue;
        }
        if tok.chars().all(|c| c.is_ascii_digit() || c == '.') && tok.chars().any(|c| c.is_ascii_digit()) {
            out_tokens.push(tok.clone());
            i += 1;
            continue;
        }
        // Try parsing consecutive Mongolian number words (e.g. "хорин тав" -> 25, "нэг зуун хорин" -> 120)
        if let Some((val, consumed)) = parse_mn_number_words(&tokens[i..]) {
            out_tokens.push(val.to_string());
            i += consumed;
            continue;
        }
        i += 1;
    }

    // Find a valid arithmetic sequence containing at least 2 numbers and 1 operator.
    let mut num_count = 0usize;
    let mut op_count = 0usize;
    let mut expr = String::new();
    for t in &out_tokens {
        let is_op = matches!(t.as_str(), "+" | "-" | "*" | "/");
        if is_op {
            if expr.is_empty() || expr.ends_with(['+', '-', '*', '/']) {
                continue;
            }
            op_count += 1;
            expr.push_str(t);
        } else if t == "(" || t == ")" {
            expr.push_str(t);
        } else {
            num_count += 1;
            expr.push_str(t);
        }
    }
    while expr.ends_with(['+', '-', '*', '/']) {
        expr.pop();
        op_count = op_count.saturating_sub(1);
    }
    if num_count >= 2 && op_count >= 1 {
        Some(expr)
    } else {
        None
    }
}

fn parse_mn_number_words(tokens: &[String]) -> Option<(i64, usize)> {
    let mut total: i64 = 0;
    let mut current: i64 = 0;
    let mut consumed = 0usize;

    for raw in tokens {
        let w = raw
            .trim_end_matches("ыг")
            .trim_end_matches("ийг")
            .trim_end_matches("гийг")
            .trim_end_matches("аас")
            .trim_end_matches("ээс")
            .trim_end_matches("оос")
            .trim_end_matches("өөс")
            .trim_end_matches("тай")
            .trim_end_matches("тэй");
        let matched = match w {
            "тэг" => Some((0, false)),
            "нэг" | "нэгэн" => Some((1, false)),
            "хоёр" => Some((2, false)),
            "гурав" | "гурван" => Some((3, false)),
            "дөрөв" | "дөрвөн" => Some((4, false)),
            "тав" | "таван" => Some((5, false)),
            "зургаа" | "зургаан" => Some((6, false)),
            "долоо" | "долоон" => Some((7, false)),
            "найм" | "найман" => Some((8, false)),
            "ес" | "есөн" => Some((9, false)),
            "арав" | "арван" => Some((10, false)),
            "хорь" | "хорин" => Some((20, false)),
            "гуч" | "гучин" => Some((30, false)),
            "дөч" | "дөчин" => Some((40, false)),
            "тавь" | "тавин" => Some((50, false)),
            "жар" | "жаран" => Some((60, false)),
            "дал" | "далан" => Some((70, false)),
            "ная" | "наян" => Some((80, false)),
            "ер" | "ерэн" => Some((90, false)),
            "зуу" | "зуун" => Some((100, true)),
            "мянга" | "мянган" => Some((1000, true)),
            _ => None,
        };
        match matched {
            Some((mult, true)) => {
                if mult == 100 {
                    current = if current == 0 { 100 } else { current * 100 };
                } else {
                    total += (if current == 0 { 1 } else { current }) * mult;
                    current = 0;
                }
                consumed += 1;
            }
            Some((v, false)) => {
                current += v;
                consumed += 1;
            }
            None => break,
        }
    }

    if consumed > 0 {
        Some((total + current, consumed))
    } else {
        None
    }
}

/// Safe pure-Rust arithmetic evaluator supporting +, -, *, /, decimals, and parentheses.
pub fn eval_math_expression(expr: &str) -> Option<f64> {
    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }
    impl<'a> Parser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }
        fn parse_expr(&mut self) -> Option<f64> {
            let mut val = self.parse_term()?;
            loop {
                self.skip_ws();
                if self.pos >= self.bytes.len() {
                    break;
                }
                match self.bytes[self.pos] {
                    b'+' => {
                        self.pos += 1;
                        val += self.parse_term()?;
                    }
                    b'-' => {
                        self.pos += 1;
                        val -= self.parse_term()?;
                    }
                    _ => break,
                }
            }
            Some(val)
        }
        fn parse_term(&mut self) -> Option<f64> {
            let mut val = self.parse_factor()?;
            loop {
                self.skip_ws();
                if self.pos >= self.bytes.len() {
                    break;
                }
                match self.bytes[self.pos] {
                    b'*' => {
                        self.pos += 1;
                        val *= self.parse_factor()?;
                    }
                    b'/' => {
                        self.pos += 1;
                        let rhs = self.parse_factor()?;
                        if rhs.abs() < 1e-12 {
                            return None;
                        }
                        val /= rhs;
                    }
                    _ => break,
                }
            }
            Some(val)
        }
        fn parse_factor(&mut self) -> Option<f64> {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                return None;
            }
            if self.bytes[self.pos] == b'-' {
                self.pos += 1;
                return Some(-self.parse_factor()?);
            }
            if self.bytes[self.pos] == b'(' {
                self.pos += 1;
                let v = self.parse_expr()?;
                self.skip_ws();
                if self.pos < self.bytes.len() && self.bytes[self.pos] == b')' {
                    self.pos += 1;
                }
                return Some(v);
            }
            let start = self.pos;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'.')
            {
                self.pos += 1;
            }
            if self.pos == start {
                return None;
            }
            std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse::<f64>().ok()
        }
    }
    let mut p = Parser {
        bytes: expr.as_bytes(),
        pos: 0,
    };
    let v = p.parse_expr()?;
    p.skip_ws();
    if p.pos == p.bytes.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

/// Format a numeric calculation result cleanly ("100" instead of "100.0", "2.5" for decimals).
pub fn format_math_result(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.6}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}


fn is_time_date_query(cleaned: &str) -> bool {
    contains_any(
        cleaned,
        &[
            "хэдэн цаг", "цаг хэд", "одоо цаг", "хэдэн өдөр", "өнөөдөр хэд",
            "огноо хэл", "огноо хэд", "what time", "current time", "today's date",
        ],
    )
}

fn parse_weather_query(cleaned: &str) -> Option<String> {
    if !contains_any(cleaned, &["цаг агаар", "цаг уур", "weather", "tsag agaar"]) {
        return None;
    }
    let mut city = cleaned.to_string();
    for noise in [
        "өнөөдөр", "маргааш", "одоо", "цаг агаар", "цаг уур", "tsag agaar", "weather",
        "ямар байна", "ямар бэ", "хэлээд өг", "хар", "шалга", "үз", "хэл", "вэ", "бэ",
        "хотын", "хотод", "дээр", "?", "!", ".", ",",
    ] {
        city = city.replace(noise, " ");
    }
    let trimmed = city.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        Some("Улаанбаатар".to_string())
    } else {
        Some(trimmed)
    }
}

fn parse_compose_email(cleaned: &str) -> Option<(String, String, String)> {
    if !contains_any(
        cleaned,
        &["имэйл бич", "мэйл бич", "имэйл явуул", "мэйл явуул", "mail bich", "mail yavuul", "email bich", "compose email"],
    ) && !(contains_any(cleaned, &["имэйл", "мэйл", "email", "mail"]) && cleaned.contains('@'))
    {
        return None;
    }
    let to = cleaned
        .split_whitespace()
        .find(|w| w.contains('@') && w.contains('.'))
        .map(|w| w.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | '<' | '>' | '"')))
        .unwrap_or("")
        .to_string();
    let mut body = cleaned.to_string();
    if !to.is_empty() {
        body = body.replace(&to, " ");
    }
    for noise in [
        "руу", "рүү", "имэйл бич", "мэйл бич", "имэйл явуул", "мэйл явуул",
        "mail bich", "mail yavuul", "email bich", "compose email", "гэж",
    ] {
        body = body.replace(noise, " ");
    }
    let clean_body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    Some((to, String::new(), clean_body))
}

fn parse_play_music(cleaned: &str) -> Option<(Option<String>, String)> {
    let has_play_verb = contains_any(
        cleaned,
        &["дуу тавь", "хөгжим тавь", "дуу тоглуул", "хөгжим тоглуул", "тавь", "тоглуул", "play "],
    );
    let has_music_context = contains_any(
        cleaned,
        &["дуу", "хөгжим", "youtube", "юүтүб", "ютүб", "ютуб", "spotify", "спотифай", "music", "song"],
    );
    if !has_play_verb || !has_music_context {
        return None;
    }
    let platform = if contains_any(cleaned, &["spotify", "спотифай", "спотифи"]) {
        "spotify".to_string()
    } else {
        "youtube".to_string()
    };

    let mut q = cleaned.to_string();
    for noise in [
        "youtube дээр", "юүтүб дээр", "ютүб дээр", "ютуб дээр",
        "spotify дээр", "спотифай дээр", "youtube", "юүтүб", "ютүб", "ютуб",
        "spotify", "спотифай", "дуу тавь", "хөгжим тавь", "дуу тоглуул", "хөгжим тоглуул",
        "тавиад өг", "тавь", "тоглуул", "play", "дуу", "хөгжим", "нээгээд",
    ] {
        q = q.replace(noise, " ");
    }
    let trimmed = q.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        Some((None, if cleaned.contains("youtube") || cleaned.contains("юүтүб") || cleaned.contains("spotify") || cleaned.contains("спотифай") { platform } else { "system".to_string() }))
    } else {
        Some((Some(trimmed), platform))
    }
}

fn parse_open_url(cleaned: &str) -> Option<(String, String)> {
    let wants_open = contains_any(cleaned, &["нээ", "ор", "open", "nee", "үз", "хар"]);
    let sites: &[(&[&str], &str, &str)] = &[
        (&["youtube", "юүтүб", "ютүб", "ютуб"], "YouTube", "https://www.youtube.com"),
        (&["facebook", "фэйсбүүк", "фейсбүүк"], "Facebook", "https://www.facebook.com"),
        (&["gmail", "жимэйл", "жмэйл"], "Gmail", "https://mail.google.com"),
        (&["google maps", "газрын зураг", "гүүгл мапс"], "Google Maps", "https://maps.google.com"),
        (&["instagram", "инстаграм"], "Instagram", "https://www.instagram.com"),
        (&["wikipedia", "википедиа", "википеди"], "Wikipedia", "https://mn.wikipedia.org"),
        (&["twitter", "твиттер", "x.com"], "X", "https://x.com"),
    ];
    for (keys, label, url) in sites {
        if contains_any(cleaned, keys) && (wants_open || cleaned.split_whitespace().count() <= 2) {
            // Avoid stealing "facebook messenger" from the 100-app catalog
            if *label == "Facebook" && contains_any(cleaned, &["messenger", "мессенжер"]) {
                continue;
            }
            return Some(((*label).to_string(), (*url).to_string()));
        }
    }
    // Direct domain: "ikon.mn нээ", "google.com нээ"
    if wants_open {
        for tok in cleaned.split_whitespace() {
            let clean_tok = tok.trim_matches(|c: char| matches!(c, ',' | '.' | '!' | '?'));
            if (clean_tok.ends_with(".mn")
                || clean_tok.ends_with(".com")
                || clean_tok.ends_with(".org")
                || clean_tok.ends_with(".net")
                || clean_tok.ends_with(".io")
                || clean_tok.ends_with(".ai"))
                && !clean_tok.contains('@')
                && clean_tok.len() >= 4
            {
                let url = if clean_tok.starts_with("http://") || clean_tok.starts_with("https://") {
                    clean_tok.to_string()
                } else {
                    format!("https://{}", clean_tok)
                };
                return Some((clean_tok.to_string(), url));
            }
        }
    }
    None
}

fn extract_suffix_dictate(cleaned: &str) -> Option<String> {
    for suffix in [" гэж бичээд", " гэж бич", " гэж шив", " gej bich"] {
        if let Some(before) = cleaned.strip_suffix(suffix) {
            let text = before.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    None
}

fn parse_hotkey_command(cleaned: &str) -> Option<(HotkeyAction, String)> {
    let table: &[(&[&str], HotkeyAction, &str)] = &[
        (&["хаасан таб сэргээ", "таб сэргээ", "reopen tab"], HotkeyAction::ReopenTab, "Хаасан таб сэргээх (Ctrl+Shift+T)"),
        (&["шинэ таб", "таб нээ", "new tab"], HotkeyAction::NewTab, "Шинэ таб нээх (Ctrl+T)"),
        (&["таб хаа", "close tab"], HotkeyAction::CloseTab, "Таб хаах (Ctrl+W)"),
        (&["дараагийн таб", "next tab"], HotkeyAction::NextTab, "Дараагийн таб (Ctrl+Tab)"),
        (&["өмнөх таб", "prev tab", "previous tab"], HotkeyAction::PrevTab, "Өмнөх таб (Ctrl+Shift+Tab)"),
        (&["шинэчлэ", "хуудас шинэчлэ", "refresh", "reload"], HotkeyAction::Refresh, "Хуудас шинэчлэх (F5)"),
        (&["хавчуурга", "bookmark"], HotkeyAction::Bookmark, "Хавчуурга нэмэх (Ctrl+D)"),
        (&["дараагийн дуу", "next track", "next song"], HotkeyAction::MediaNext, "Дараагийн дуу"),
        (&["өмнөх дуу", "previous track", "prev song"], HotkeyAction::MediaPrev, "Өмнөх дуу"),
        (&["түр зогсоо", "тоглуул", "пауз", "play pause"], HotkeyAction::MediaPlayPause, "Тоглуулах / Түр зогсоох"),
        (&["бүтэн дэлгэц", "fullscreen"], HotkeyAction::Fullscreen, "Бүтэн дэлгэц (F11)"),
        (&["слайд эхлүүл", "танилцуулга эхлүүл", "start slideshow"], HotkeyAction::StartSlideshow, "Слайд эхлүүлэх (F5)"),
        (&["микрофон хаа", "микрофон нээ", "микрофон унтраа", "mute mic", "toggle mic"], HotkeyAction::ToggleMic, "Микрофон хаах/нээх"),
        (&["камер хаа", "камер нээ", "камер унтраа", "toggle camera"], HotkeyAction::ToggleCamera, "Камер хаах/нээх"),
        (&["терминал нээ", "open terminal"], HotkeyAction::OpenTerminal, "Терминал нээх (Ctrl+`)"),
        (&["команд палетт", "command palette"], HotkeyAction::CommandPalette, "Команд палетт (Ctrl+Shift+P)"),
        (&["дэлгэцийн зураг", "скриншот", "screenshot"], HotkeyAction::Screenshot, "Дэлгэцийн зураг авах (Win+Shift+S)"),
        (&["ширээний дэлгэц", "десктоп хар", "show desktop"], HotkeyAction::ShowDesktop, "Ширээний дэлгэц (Win+D)"),
        (&["цонх соль", "switch window", "alt tab"], HotkeyAction::SwitchWindow, "Цонх солих (Alt+Tab)"),
        (&["бүгдийг сонго", "select all"], HotkeyAction::SelectAll, "Бүгдийг сонгох (Ctrl+A)"),
        (&["дахин хий", "redo"], HotkeyAction::Redo, "Дахин хийх (Ctrl+Y)"),
        (&["шинэ файл", "new file"], HotkeyAction::NewFile, "Шинэ файл (Ctrl+N)"),
        (&["хуул", "копи", "copy"], HotkeyAction::Copy, "Хуулах (Ctrl+C)"),
        (&["буулга", "пэйст", "paste"], HotkeyAction::Paste, "Буулгах (Ctrl+V)"),
        (&["зүс", "тасла", "cut"], HotkeyAction::Cut, "Зүсэх (Ctrl+X)"),
        (&["буцаа", "undo"], HotkeyAction::Undo, "Буцаах (Ctrl+Z)"),
        (&["хадгал", "save"], HotkeyAction::Save, "Хадгалах (Ctrl+S)"),
        (&["хэвлэ", "принт", "print"], HotkeyAction::Print, "Хэвлэх (Ctrl+P)"),
    ];
    for (needles, act, label) in table {
        if contains_any(cleaned, needles) {
            // Don't hijack "цонх буцаа" (WindowCommand::Restore) or "файл хай"
            if *act == HotkeyAction::Undo && cleaned.contains("цонх") {
                continue;
            }
            if *act == HotkeyAction::Save && contains_any(cleaned, &["тэмдэглэл", "notepad", "нотпад"]) {
                continue;
            }
            return Some((*act, (*label).to_string()));
        }
    }
    None
}

fn parse_scroll_command(cleaned: &str) -> Option<ScrollDirection> {
    if !contains_any(cleaned, &["гүйлгэ", "скролл", "scroll", "guilge"]) {
        return None;
    }
    if contains_any(cleaned, &["дээш", "up", "deesh"]) {
        Some(ScrollDirection::Up)
    } else {
        Some(ScrollDirection::Down)
    }
}

fn split_open_and_chain(cleaned: &str) -> Option<Vec<String>> {
    if !cleaned.contains(" нээгээд ") {
        return None;
    }
    // Keep Notepad OpenAndType handled directly
    if contains_any(cleaned, &["тэмдэглэл", "нотпад", "notepad", "temdeglel"]) {
        return None;
    }
    // Ignore polite suffix "нээгээд өг"
    if cleaned.ends_with("нээгээд өг") || cleaned.ends_with("нээгээд өгөөч") {
        return None;
    }
    let mut parts = Vec::new();
    let mut iter = cleaned.splitn(2, " нээгээд ");
    let first = iter.next()?.trim();
    let rest = iter.next()?.trim();
    if first.is_empty() || rest.is_empty() {
        return None;
    }
    parts.push(format!("{} нээ", first));
    // Also split "бичээд хадгал"
    if let Some((before_save, after_save)) = rest.split_once(" бичээд ") {
        parts.push(format!("{} бич", before_save.trim()));
        if !after_save.trim().is_empty() {
            parts.push(after_save.trim().to_string());
        }
    } else {
        parts.push(rest.to_string());
    }
    if parts.len() >= 2 {
        Some(parts)
    } else {
        None
    }
}

fn parse_dynamic_app_command(cleaned: &str) -> Option<Intent> {
    for suffix in [" нээгээд өг", " нээгээч", " нээ", " ажиллуул", " open", " nee"] {
        if let Some(name) = cleaned.strip_suffix(suffix) {
            let target = name.trim();
            if !target.is_empty() && target.split_whitespace().count() <= 4 {
                return Some(Intent::OpenDynamicApp {
                    query: target.to_string(),
                });
            }
        }
    }
    for suffix in [" хаа", " close", " exit"] {
        if let Some(name) = cleaned.strip_suffix(suffix) {
            let target = name.trim();
            if !target.is_empty() && target.split_whitespace().count() <= 4 {
                return Some(Intent::CloseApp {
                    target: target.to_string(),
                });
            }
        }
    }
    for suffix in [" руу шилж", " рүү шилж", " гарга"] {
        if let Some(name) = cleaned.strip_suffix(suffix) {
            let target = name.trim();
            if !target.is_empty() && target.split_whitespace().count() <= 4 {
                return Some(Intent::SwitchApp {
                    target: target.to_string(),
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mongolian_cyrillic_and_latin_apps() {
        assert_eq!(
            parse_command("Рэйни, тооны машин нээгээд өг", &[]),
            Intent::OpenApp { app: AppTarget::Calculator }
        );
        assert_eq!(
            parse_command("tooni mashin nee", &[]),
            Intent::OpenApp { app: AppTarget::Calculator }
        );
        assert_eq!(
            parse_command("Notepad нээ", &[]),
            Intent::OpenApp { app: AppTarget::Notepad }
        );
    }

    #[test]
    fn parses_excel_merge_and_file_filters() {
        assert_eq!(
            parse_command("Excel файлуудыг нэгтгэ", &[]),
            Intent::MergeExcel { folder: None }
        );
        assert_eq!(
            parse_command("PDF файлуудыг жагсаа", &[]),
            Intent::ListFiles {
                category: FileCategory::Pdf,
                folder: None
            }
        );
    }

    #[test]
    fn detects_negation_questions_and_multi_step() {
        assert!(matches!(
            parse_command("Excel битгий нэгтгэ", &[]),
            Intent::Clarify { .. }
        ));
        assert!(matches!(
            parse_command("Excel яаж нэгтгэх вэ?", &[]),
            Intent::Clarify { .. }
        ));
        match parse_command("Notepad нээ тэгээд тайлан бич", &[]) {
            Intent::AgentPlan { steps_hint, .. } => assert_eq!(steps_hint.len(), 2),
            other => panic!("expected AgentPlan, got {:?}", other),
        }
    }

    #[test]
    fn detects_voice_grid_and_risky_actions() {
        assert_eq!(
            parse_command("Дэлгэцийн тор тав", &[]),
            Intent::VoiceGrid { cell: Some(5) }
        );
        assert!(matches!(
            parse_command("Энэ файлыг устга", &[]),
            Intent::RiskySystemAction { .. }
        ));
    }

    #[test]
    fn matches_custom_phrases() {
        let phrases = vec![CustomPhrase {
            id: "p1".into(),
            name: "Өглөөний тайлан".into(),
            trigger: "өглөөний тайлан".into(),
            action_command: "Excel нэгтгэ".into(),
            enabled: true,
        }];
        assert_eq!(
            parse_command("Рэйни, өглөөний тайлан", &phrases),
            Intent::CustomPhrase {
                phrase_id: "p1".into(),
                name: "Өглөөний тайлан".into(),
                mapped_command: "Excel нэгтгэ".into(),
            }
        );
    }

    #[test]
    fn parses_window_snap_and_volume_commands() {
        assert_eq!(
            parse_command("цонхыг зүүн тийш наа", &[]),
            Intent::Window { command: WindowCommand::SnapLeft }
        );
        assert_eq!(
            parse_command("цонх баруун тийш наа", &[]),
            Intent::Window { command: WindowCommand::SnapRight }
        );
        assert_eq!(
            parse_command("дууг чангал", &[]),
            Intent::Volume { action: VolumeCommand::Up { steps: 5 } }
        );
        assert_eq!(
            parse_command("дууг 3 шат сулла", &[]),
            Intent::Volume { action: VolumeCommand::Down { steps: 3 } }
        );
        assert_eq!(
            parse_command("дууг 90 шат чангал", &[]),
            Intent::Volume { action: VolumeCommand::Up { steps: 25 } }
        );
        assert_eq!(
            parse_command("дууг хаа", &[]),
            Intent::Volume { action: VolumeCommand::MuteToggle }
        );
    }

    #[test]
    fn parses_calculator_multi_step_and_spoken_mongolian_math() {
        assert_eq!(
            parse_command("Тооны машин нээгээд 25+75 бод", &[]),
            Intent::Calculate {
                expression: "25+75".into(),
                open_app: true,
                computed_result: Some("100".into()),
            }
        );
        assert_eq!(
            parse_command("Тооны машин нээгээд 120 үржих 5 бод", &[]),
            Intent::Calculate {
                expression: "120*5".into(),
                open_app: true,
                computed_result: Some("600".into()),
            }
        );
        assert_eq!(
            parse_command("Тооны машин нээгээд хорин тав дээр далан тавыг нэм", &[]),
            Intent::Calculate {
                expression: "25+75".into(),
                open_app: true,
                computed_result: Some("100".into()),
            }
        );
        assert_eq!(
            parse_command("Тэмдэглэл нээгээд Сайн байна уу бич", &[]),
            Intent::OpenAndType {
                app: AppTarget::Notepad,
                text: "сайн байна уу".into(),
                save: false,
            }
        );
        assert_eq!(
            parse_command("Тэмдэглэл нээгээд Сайн байна уу гэж бичээд хадгал", &[]),
            Intent::OpenAndType {
                app: AppTarget::Notepad,
                text: "сайн байна уу".into(),
                save: true,
            }
        );
        match parse_command("Google дээр Улаанбаатар цаг агаар хай", &[]) {
            Intent::WebSearch { engine, query, url } => {
                assert_eq!(engine, "Google");
                assert_eq!(query, "улаанбаатар цаг агаар");
                assert!(url.starts_with("https://www.google.com/search?q="));
            }
            other => panic!("expected WebSearch, got {:?}", other),
        }
        match parse_command("YouTube дээр монгол дуу хай", &[]) {
            Intent::WebSearch { engine, query, url } => {
                assert_eq!(engine, "YouTube");
                assert_eq!(query, "монгол дуу");
                assert!(url.starts_with("https://www.youtube.com/results?search_query="));
            }
            other => panic!("expected YouTube WebSearch, got {:?}", other),
        }
        // Fuzzy Whisper Mongolian variants
        assert_eq!(
            parse_command("Брэн тооны машиннэ ээ.", &[]),
            Intent::OpenApp { app: AppTarget::Calculator }
        );
        assert_eq!(
            parse_command("Дуу ч ангал", &[]),
            Intent::Volume { action: VolumeCommand::Up { steps: 5 } }
        );
    }

    #[test]
    fn parses_100_catalog_apps_and_universal_actions() {
        assert_eq!(
            parse_command("Word нээ", &[]),
            Intent::OpenCatalogApp {
                app_id: "microsoft-word".into(),
                name: "Microsoft Word".into(),
            }
        );
        assert_eq!(
            parse_command("Телеграм хаа", &[]),
            Intent::CloseApp { target: "Telegram".into() }
        );
        assert_eq!(
            parse_command("Фотошоп руу шилж", &[]),
            Intent::SwitchApp { target: "Adobe Photoshop".into() }
        );
        assert_eq!(
            parse_command("Шинэ таб нээ", &[]),
            Intent::Hotkey {
                action: HotkeyAction::NewTab,
                label_mn: "Шинэ таб нээх (Ctrl+T)".into(),
            }
        );
        assert_eq!(
            parse_command("доош гүйлгэ", &[]),
            Intent::Scroll { direction: ScrollDirection::Down, clicks: 5 }
        );
        match parse_command("Word нээгээд Сайн байна уу гэж бичээд хадгал", &[]) {
            Intent::AgentPlan { steps_hint, .. } => assert_eq!(steps_hint.len(), 3),
            other => panic!("expected 3-step AgentPlan, got {:?}", other),
        }
    }

    #[test]
    fn parses_everyday_youtube_weather_email_time_and_urls() {
        assert_eq!(
            parse_command("YouTube нээ", &[]),
            Intent::OpenUrl {
                label: "YouTube".into(),
                url: "https://www.youtube.com".into(),
            }
        );
        assert_eq!(
            parse_command("YouTube дээр The HU дуу тавь", &[]),
            Intent::PlayMusic {
                query: Some("the hu".into()),
                platform: "youtube".into(),
            }
        );
        assert_eq!(
            parse_command("өнөөдөр цаг агаар ямар байна?", &[]),
            Intent::CheckWeather { city: "Улаанбаатар".into() }
        );
        assert_eq!(
            parse_command("Дархан цаг агаар хар", &[]),
            Intent::CheckWeather { city: "дархан".into() }
        );
        assert_eq!(
            parse_command("одоо хэдэн цаг болж байна?", &[]),
            Intent::CheckTimeDate
        );
        match parse_command("boroo@rainy.studio руу мэйл бич сайн байна уу", &[]) {
            Intent::ComposeEmail { to, body, .. } => {
                assert_eq!(to, "boroo@rainy.studio");
                assert!(body.contains("сайн байна уу"));
            }
            other => panic!("expected ComposeEmail, got {:?}", other),
        }
    }
}

#[cfg(test)]
mod correction_tests {
    use super::*;

    #[test]
    fn latin_and_cyrillic_calculator_commands() {
        for command in ["toonii mashinaa nee", "Рэйни, тооны машинаа нээ!"] {
            assert_eq!(parse_command(command, &[]), Intent::OpenApp { app: AppTarget::Calculator });
        }
    }

    #[test]
    fn correction_respects_negation_and_sentence_boundaries() {
        let mut phrases = [CustomPhrase {
            id: "heard-1".into(), name: "Засвар".into(), enabled: true,
            trigger: "тони мишин".into(), action_command: "тооны машин нээ".into(),
        }];
        assert!(matches!(parse_command("Рэйни, ТОНИ мишин.", &phrases), Intent::CustomPhrase { .. }));
        assert!(!matches!(parse_command("тони мишин гэж хай", &phrases), Intent::CustomPhrase { .. }));
        assert!(matches!(parse_command("битгий тони мишин", &phrases), Intent::Clarify { .. }));
        phrases[0].enabled = false;
        assert!(!matches!(parse_command("тони мишин", &phrases), Intent::CustomPhrase { .. }));
    }
}

// The desktop command parser also recognises nouns inside ordinary sentences.
// Require an explicit instruction before permitting dispatch from user input.
pub fn desktop_command(raw: &str, phrases: &[CustomPhrase]) -> bool {
    fn check(raw: &str, phrases: &[CustomPhrase], depth: u8) -> bool {
        if depth > 3 { return false; }
        let (_, normalized) = strip_wake_word(raw);
        let text = normalized.trim_end_matches(['.', '!', ',', '…', ' ']);
        if text.is_empty() || is_negation(text) || is_question(text) {
            return false;
        }
        let intent = parse_command(text, phrases);
        match &intent {
            Intent::Clarify { .. } | Intent::CheckWeather { .. } | Intent::CheckTimeDate => return false,
            Intent::AgentPlan { steps_hint, .. } => {
                return (2..=12).contains(&steps_hint.len())
                    && steps_hint.iter().all(|s| check(s, phrases, depth + 1));
            }
            Intent::CustomPhrase { phrase_id, mapped_command, .. } => {
                return phrases.iter().any(|p| p.id == *phrase_id && p.enabled
                    && normalize_mn(&p.trigger).trim_end_matches(['.', '!', ',', '…', ' ']) == text)
                    && check(mapped_command, &[], depth + 1);
            }
            Intent::OfficeOpen { .. } | Intent::OfficeFind { .. } | Intent::OfficePick { .. } | Intent::OfficeNext => return true,
            Intent::Dictate { .. } | Intent::OpenAndType { .. } => return true,
            Intent::VoiceGrid { cell: Some(_) } => {
                return ["тор ", "дэлгэцийн тор ", "grid ", "нүд ", "nud "].iter()
                    .any(|prefix| text.strip_prefix(prefix).is_some_and(|rest| {
                        let number = rest.strip_suffix(" дээр дар").unwrap_or(rest);
                        number.parse::<u8>().is_ok()
                    }));
            }
            Intent::VoiceGrid { cell: None } => return matches!(text, "тор" | "дэлгэцийн тор" | "grid" | "тор гарга"),
            Intent::Calculate { .. } if text.chars().all(|c| c.is_ascii_digit() || "+-*/(). ".contains(c)) => return true,
            _ => {}
        }

        if crate::simple::lookup(text).is_some() || crate::documents::request(text).is_some() {
            return true;
        }
        if matches!(text, "шинэ таб" | "дараагийн таб" | "өмнөх таб" | "шинэ файл"
            | "бүтэн дэлгэц" | "скриншот" | "дэлгэцийн зураг" | "дараагийн дуу" | "өмнөх дуу"
            | "пауз" | "дуугүй" | "new tab" | "next tab" | "previous tab" | "select all"
            | "alt tab" | "слайд эхлүүл" | "команд палетт" | "тооны машин нээ ээ") {
            return true;
        }
        let base = [" өгөөч", " өг", " уу"].iter().find_map(|end| text.strip_suffix(end)).unwrap_or(text);
        let last = base.split_whitespace().next_back().unwrap_or("");
        let first = base.split_whitespace().next().unwrap_or("");
        matches!(last,
            "нээ" | "нэ" | "нээгээч" | "нээгээд" | "нээж" | "асаа" | "ажиллуул" | "хаа" | "унтраа"
            | "зогсоо" | "гарга" | "шилж" | "ор" | "хар" | "харуул" | "жагсаа" | "шалга" | "унш"
            | "нэгтгэ" | "нийлүүл" | "хай" | "хайгаад" | "хуул" | "копи" | "буулга" | "пэйст"
            | "хэвлэ" | "принт" | "хадгал" | "шинэчлэ" | "соль" | "буцаа" | "хий" | "сонго"
            | "байрлуул" | "жижигрүүл" | "томруул" | "хураа" | "дэлгэ" | "зэрэгцүүл" | "наа"
            | "сэргээ" | "дар" | "бич" | "шив" | "зүс" | "тасла" | "гүйлгэ" | "скролл"
            | "бод" | "тооц" | "чангал" | "сулла" | "багасга" | "нэм" | "бууруул" | "тоглуул"
            | "эхлүүл" | "устга" | "илгээ" | "nee" | "haa" | "negtge" | "dar" | "guilge"
            | "save" | "copy" | "paste" | "undo" | "redo" | "cut" | "print" | "refresh" | "reload"
            | "mute" | "fullscreen" | "screenshot" | "open" | "close" | "minimize" | "maximize")
            || matches!(first, "open" | "close" | "switch" | "launch" | "scroll" | "search" | "play"
                | "merge" | "list" | "show" | "toggle" | "reopen" | "snap" | "minimize" | "maximize")
    }
    check(raw, phrases, 0)
}

#[test]
fn command_only_rejects_conversation_and_unsupported_steps() {
    for text in ["Сайн байна уу", "Цаг агаар ямар байна", "Хэдэн цаг болж байна",
        "Би Chrome ашигладаг", "Энэ хавтас минийх", "Өчигдөр тооны машин авсан",
        "Рэйни, надад үлгэр ярь", "битгий нээ", "Тооны машин яаж нээх вэ?",
        "Chrome нээ дараа нь үлгэр ярь", "Хуулбар байгаа"] {
        assert!(!desktop_command(text, &[]), "{text}");
    }
    for text in ["Рэйни, тооны машинаа нээ!", "toonii mashinaa nee", "Excel нэгтгэ",
        "Chrome нээ", "дуу чангал", "тор 2 дээр дар", "хуул", "бич сайн байна"] {
        assert!(desktop_command(text, &[]), "{text}");
    }
}
