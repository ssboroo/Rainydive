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
}

/// Parsed user intent from Mongolian (Cyrillic/Latin) or natural conversational phrasing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    MergeExcel { folder: Option<String> },
    InspectExcel { path: String },
    ListFiles { category: FileCategory, folder: Option<String> },
    OpenFolder { folder: String },
    OpenApp { app: AppTarget },
    Window { command: WindowCommand },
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
    let prefixes = [
        "рэйни,", "рэйни ", "рейни,", "рейни ", "рэйний,", "рэйний ",
        "rainy,", "rainy ", "reini,", "reini ",
    ];
    for p in prefixes {
        if let Some(rest) = norm.strip_prefix(p) {
            return (true, rest.trim().to_string());
        }
    }
    if norm == "рэйни" || norm == "рейни" || norm == "rainy" {
        return (true, String::new());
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
            " дараа нь ", " тэгээд ", " мөн ", " болоод ",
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
        &["имэйл илгээ", "мэйл явуул", "мессеж илгээ", "илгээгээрэй", "ilgee", "send email", "send message"],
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

    for phrase in custom_phrases {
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

    if let Some(summary) = detect_risky_action(&cleaned) {
        return Intent::RiskySystemAction {
            action_summary: summary.to_string(),
            raw: raw.to_string(),
        };
    }

    if is_multi_step(&cleaned) {
        let split_markers = [" дараа нь ", " тэгээд ", " daraa ni ", " tegeed ", " and then ", " then "];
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

    // Reviewed Rainy LLM variants. Match whole requests only, after safety and dictation.
    // "калькулятор" contains "тор", which would otherwise trigger the voice grid.
    match cleaned.as_str() {
        "калькулятор нээ" | "калькулятор ажиллуул" | "калькулятор асаа"
        | "ээ калькулятор нээ" | "калькулятор асаачих" | "toonii mashin nee" => {
            return Intent::OpenApp {
                app: AppTarget::Calculator,
            };
        }
        "tsonhoo bagasga"
        | "window-оо багасга"
        | "цонхоо багасгаж өгөөч"
        | "цонхыг багасга"
        | "цонхо багасага"
        | "цонхоо багасгаарай"
        | "цонхоо багасга дээ"
        | "цонхоо багасга багасга"
        | "цонх багасгаад өг"
        | "цонхоо багасга"
        | "за цонхоо багасгачих"
        | "цонхоо багасгаач"
        | "ээ цонхоо багасга"
        | "одоогийн цонхыг багасга" => {
            return Intent::Window {
                command: WindowCommand::Minimize,
            };
        }
        "tsonhoo tomosgo"
        | "цонхоо томосго"
        | "цонхо томосго"
        | "цонхыг томосгож өг"
        | "за цонхоо томосгочих"
        | "window-оо томосго"
        | "цонхоо томосгооч"
        | "цонхыг томосгоорой"
        | "цонхоо томосгочих"
        | "энэ цонхыг томосго"
        | "ээ цонхоо томосго" => {
            return Intent::Window {
                command: WindowCommand::Maximize,
            };
        }
        "ээ цонхоо хэвийн болго"
        | "цонхоо өмнөх хэмжээнд нь оруул"
        | "цонхны хэмжээг хэвийн болго"
        | "цонхоо хэвийн хэмжээнд оруул"
        | "за цонхоо өмнөх хэмжээнд нь оруул" => {
            return Intent::Window {
                command: WindowCommand::Restore,
            };
        }
        _ => {}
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

    if contains_any(&cleaned, &["цонх", "tsonh", "window"]) {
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

    if contains_any(&cleaned, &["тооны машин", "калькулятор", "tooni mashin", "calculator", "calc"]) {
        return Intent::OpenApp {
            app: AppTarget::Calculator,
        };
    }
    if contains_any(&cleaned, &["тэмдэглэл", "нотпад", "notepad", "temdeglel"]) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reviewed_mongolian_commands_preserve_guards() {
        for raw in ["Рэйни, калькулятор нээ", "toonii mashin nee"] {
            assert!(matches!(
                parse_command(raw, &[]),
                Intent::OpenApp { app: AppTarget::Calculator }
            ));
        }
        for (raw, command) in [
            ("цонхоо багасгаж өгөөч", WindowCommand::Minimize),
            ("tsonhoo bagasga", WindowCommand::Minimize),
            ("за цонхоо томосгочих", WindowCommand::Maximize),
            ("цонхны хэмжээг хэвийн болго", WindowCommand::Restore),
        ] {
            assert_eq!(parse_command(raw, &[]), Intent::Window { command });
        }
        for raw in ["цонхоо битгий багасга", "цонхоо томосго?", "калькулятор бүү нээ"] {
            assert!(matches!(parse_command(raw, &[]), Intent::Clarify { .. }));
        }
        assert!(matches!(parse_command("тор 5", &[]), Intent::VoiceGrid { .. }));
        assert!(matches!(parse_command("бич цонхоо багасга", &[]), Intent::Dictate { .. }));
    }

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
}
