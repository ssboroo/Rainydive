// Resolve small transcription errors only within an explicit command vocabulary.
// Never feed approximate matches to dynamic app lookup, text entry or destructive actions.
use super::{detect_risky_action, is_negation, is_question, normalize_mn, strip_wake_word, CustomPhrase};

const FORMS: &[(&str, &[&str])] = &[
    ("тооны машин нээ", &["тооны машин", "тооны машинаа", "тооны машиныг", "тони машин",
        "тоонымашин", "тооны машиннэ", "калькулятор", "калкулятор", "calculator",
        "tooni mashin", "toonii mashin", "toonii mashinaa"]),
    ("тэмдэглэл нээ", &["тэмдэглэл", "тэмдэглэлээ", "тэмдэглэлийн дэвтэр", "нотпад",
        "нот пад", "notepad", "temdeglel"]),
    ("хөтөч нээ", &["хөтөч", "хөтчөө", "браузер", "браузераа", "browser"]),
    ("chrome нээ", &["кром", "хром", "кроом", "гугл хром", "гугл кром", "google chrome", "chrome"]),
    ("paint нээ", &["пэйнт", "пейнт", "зургийн самбар", "paint"]),
    ("таск менежер нээ", &["таск менежер", "ажлын менежер", "task manager"]),
    ("explorer нээ", &["файл хөтөч", "файлын хөтөч", "файл эксплорер", "file explorer"]),
    ("word нээ", &["ворд", "вордоо", "майкрософт ворд", "word"]),
    ("excel нээ", &["эксел", "эксэл", "эксель", "экселээ", "экссэйл", "эксэйл", "excel"]),
    ("powerpoint нээ", &["пауэр пойнт", "повер пойнт", "пауэрпойнт", "powerpoint"]),
    ("youtube нээ", &["ютуб", "ютүб", "юүтүүб", "ю түүб", "youtube"]),
    ("gmail нээ", &["жимэйл", "жи мэйл", "gmail"]),
    ("facebook нээ", &["фэйсбүүк", "фейсбүүк", "facebook"]),
];

const CONTROLS: &[(&str, &[&str])] = &[
    ("дуу чангал", &["дуу чангал", "дууг чангал", "дуугаа чангал", "дуу нэм", "дуу нэмэгдүүл", "duu changal"]),
    ("дуу багасга", &["дуу багасга", "дууг багасга", "дуугаа багасга", "дуу сулла", "дуу бууруул", "duu bagasga"]),
    ("цонх томруул", &["цонх томруул", "цонхоо томруул", "цонхыг томруул"]),
    ("цонх жижигрүүл", &["цонх жижигрүүл", "цонхоо жижигрүүл", "цонхыг жижигрүүл", "цонх хураа"]),
    ("доош гүйлгэ", &["доош гүйлгэ", "доошоо гүйлгэ", "доош скролл"]),
    ("дээш гүйлгэ", &["дээш гүйлгэ", "дээшээ гүйлгэ", "дээш скролл"]),
    ("шинэ таб", &["шинэ таб", "шинэ таб нээ", "шинэ тааб нээ"]),
];

// One insertion, deletion, replacement or adjacent transposition in a Unicode word.
fn near_word(a: &str, b: &str) -> bool {
    let a: Vec<_> = a.chars().collect();
    let b: Vec<_> = b.chars().collect();
    if a.len().min(b.len()) < 4 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if a.len() > b.len() { return a[i + 1..] == b[i..]; }
    if b.len() > a.len() { return b[i + 1..] == a[i..]; }
    i == a.len() || a[i + 1..] == b[i + 1..]
        || (i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..])
}

fn rank(input: &str, form: &str) -> Option<u8> {
    if input == form { return Some(0); }
    let mut words = input.split_whitespace();
    let mut changed = false;
    for target in form.split_whitespace() {
        let heard = words.next()?;
        if target != heard {
            if changed || !near_word(heard, target) { return None; }
            changed = true;
        }
    }
    words.next().is_none().then_some(1)
}

fn best(input: &str, choices: &[(&'static str, &[&str])]) -> Result<Option<&'static str>, ()> {
    let mut found = None;
    let mut score = 2;
    let mut tie = false;
    for &(command, forms) in choices {
        for form in forms {
            if let Some(value) = rank(input, form) {
                if value < score {
                    found = Some(command);
                    score = value;
                    tie = false;
                } else if value == score && found != Some(command) {
                    tie = true;
                }
            }
        }
    }
    if tie { Err(()) } else { Ok(found) }
}

/// None means that no command should run. Existing phrases win over fuzzy matching.
pub fn resolve_desktop(raw: &str, phrases: &[CustomPhrase]) -> Option<String> {
    let (_, normalized) = strip_wake_word(raw);
    let text = normalized.trim_end_matches(['.', '!', ',', '…', ' ']);
    if text.is_empty() || is_negation(text) || is_question(text) { return None; }
    if text.chars().count() > 80 || detect_risky_action(text).is_some()
        || phrases.iter().any(|p| p.enabled && normalize_mn(&p.trigger) == text)
    {
        return Some(text.to_owned());
    }
    if ["бич ", "бич:", "type ", "bich ", "диктовка "].iter().any(|x| text.starts_with(x)) {
        return Some(raw.trim().to_owned());
    }
    let base = [" өгөөч", " өг"].iter().find_map(|s| text.strip_suffix(s)).unwrap_or(text);
    // Keep split ASR endings confined to known launch targets. No arbitrary lookup.
    if let Some(app) = [" нь ээ"," нь гээ"," н ээ"," н э"," нь нээ"].iter().find_map(|x| base.strip_suffix(x)) {
        return FORMS.iter().find(|(_, forms)| forms.contains(&app)).map(|(cmd,_)| (*cmd).into());
    }
    // Repair spurious boundaries only when the entire control phrase is identical.
    let compact = base.replace(' ', "");
    if let Some((cmd,_)) = CONTROLS.iter().find(|(_,forms)| forms.iter().any(|s| s.replace(' ', "") == compact)) {
        return Some((*cmd).into());
    }
    // A subject and a finite verb are not a program name.
    if base.split_whitespace().next().is_some_and(|s| matches!(s, "та"|"би"|"тэр"|"бид"|"чи"))
        && (base.ends_with(" нээ") || base.ends_with(" ажиллуул")) { return None; }
    let target = [" нээ ээ", " нээ", " нэ", " нээгээч", " нээж", " нээгээд", " нээч", " нээгээрэй", " нээгээдэх", " асаач", " нээгээд өгөөч",
        " ажиллуул", " асаа", " nee", " ne", " open"]
        .iter().find_map(|s| base.strip_suffix(s));
    if let Some(app) = target {
        if let Some(command) = best(app, FORMS).ok()? {
            return Some(command.into());
        }
    }
    match best(base, CONTROLS).ok()? {
        Some(command) => Some(command.into()),
        None => Some(text.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_require_a_unique_best_action() {
        assert_eq!(best("тэмэг", &[("a", &["тэмэгт"]), ("b", &["тэмэгл"])]), Err(()));
        assert!(!near_word("хаа", "нээ"));
        assert!(near_word("машни", "машин"));
        assert!(!near_word("маш", "машин"));
    }

    #[test]
    fn mongolian_recognition_variants() {
        for (heard, expected) in [
            ("тооны машин нь гээ", "тооны машин нээ"),
            ("экссэйл нь ээ", "excel нээ"),
            ("ворд н ээ", "word нээ"),
            ("дуу ч ангал", "дуу чангал"),
            ("Рэйни, тоони машин нэ!", "тооны машин нээ"),
            ("тооны машн нээ", "тооны машин нээ"),
            ("тооны машинаа нээгээд өг", "тооны машин нээ"),
            ("toonii mashinaa nee", "тооны машин нээ"),
            ("тэмдэгэл нээ", "тэмдэглэл нээ"),
            ("гугл кром нээ", "chrome нээ"),
            ("дуугаа чангл", "дуу чангал"),
            ("цонхоо томрул", "цонх томруул"),
            ("доошоо гүйлгэ", "доош гүйлгэ"),
        ] {
            let cmd = resolve_desktop(heard, &[]).unwrap();
            assert_eq!(cmd, expected, "{heard}");
            assert!(super::super::desktop_command(&cmd, &[]), "{cmd}");
        }
        for raw in ["та л хөдөлж нээ","тэр нь ээ","битгий кром нээ", "тооны машин яаж нээх вэ?", "хөтөч нээх үү?"] {
            assert!(resolve_desktop(raw, &[]).is_none());
        }
        for raw in ["файл устг", "тэмдэглэл хаа", "бич тоони машин нэ", "тооны машин авлаа"] {
            assert_eq!(resolve_desktop(raw, &[]).as_deref(), Some(raw));
        }
    }
}
