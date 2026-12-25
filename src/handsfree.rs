// Only deterministic local commands can bypass a second utterance.
use crate::{control, dictation, window};
use rainydive::intent::{self, Task};

pub fn direct(text: &str) -> bool {
    if dictation::payload(text).is_some() { return false; }
    if let Some(action) = control::parse(text) {
        use control::Action::*;
        return matches!(action, Move(..) | Wheel(_) | Key(9 | 33..=40));
    }
    if window::parse(text).is_some() { return true; }
    matches!(intent::parse(text, false),
        Task::Calculator | Task::Notes | Task::Folder | Task::Paint | Task::Processes)
}

#[derive(Debug, PartialEq)]
pub enum Mode { Pause, Resume, Help, Review }

pub fn mode(text: &str) -> Option<Mode> {
    let s = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    match s.as_str() {
        "түр зогс" | "түр зогсоо" | "түр хүлээ" | "амар" => Some(Mode::Pause),
        "үргэлжлүүл" | "үргэлжлүүлье" | "сэрээрэй" | "сэр" => Some(Mode::Resume),
        "тусламж" | "командуудыг харуул" | "юу хийж чадах вэ" => Some(Mode::Help),
        "баталж ажилла" | "шууд горимыг унтраа" => Some(Mode::Review),
        _ => None,
    }
}

pub const HELP: &str = "Зорилгоо энгийн үгээр хэлэх эсвэл бичнэ үү.\n\nЖишээ\nChrome нээгээд шинэ таб гарга\nТатсан файлуудын хавтсыг нээ\nWord дээр Харагдац цэсийг сонго\n\nOpenDive горимд идэвхтэй цонхны товч, цэсийг алхам бүрд дахин уншина. Windows-д харагдахгүй хэсгийг дэлгэцийн тороор зааж болно.\n\nЗогсоох · Цуцал эсвэл Esc\nБатлах · Тийм гүйцэтгэ";

#[test]
fn direct_is_limited() {
    for s in ["Тооны машинаа нээ", "доош гүйлгэ", "таб дар", "цонхоо хураа", "хулганаа зүүн 30"] {
        assert!(direct(s), "{s}");
    }
    for s in ["бич, Тооны машинаа нээ", "Энтер дар", "дар", "зай ав", "зүүн товч дар",
              "Excel нэгтгэ", "notepad битгий нээ", "тодорхойгүй"] {
        assert!(!direct(s), "{s}");
    }
}
