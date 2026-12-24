// Keep the recognized payload verbatim. Never classify it as another command.
pub fn payload(text: &str) -> Option<&str> {
    let input = text.trim();
    let separator = |c: char| c.is_whitespace() || matches!(c, ':' | ',' | '.');
    let (verb, rest) = input.split_once(separator).unwrap_or((input, ""));
    match verb.to_lowercase().as_str() {
        "бич" | "бичээрэй" | "bich" | "dictate" => Some(rest.trim_start()),
        _ => None,
    }
}

pub fn validate(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() { return Err("«Бич» гэсний дараа бичүүлэх өгүүлбэрээ хэлнэ үү."); }
    if text.chars().count() > 500 { return Err("Нэг удаад 500 хүртэл тэмдэгт бичнэ."); }
    if text.chars().any(|c| c.is_control() || matches!(c,
        '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
        return Err("Нэг мөр энгийн текст хэлнэ үү.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literal_text() {
        assert_eq!(payload("Бич: Өнөөдөр 15:30-д УБ-т уулзъя!"), Some("Өнөөдөр 15:30-д УБ-т уулзъя!"));
        assert_eq!(payload("Бич, Тийм гүйцэтгэ."), Some("Тийм гүйцэтгэ."));
        assert_eq!(payload("бич Цонхоо хураа"), Some("Цонхоо хураа"));
        assert_eq!(payload("Бичлэг нээ"), None);
        assert_eq!(payload("Битгий бич"), None);
        assert_eq!(payload("BICH Rainy PDF"), Some("Rainy PDF"));
    }
    #[test]
    fn single_line_only() {
        for s in ["", "  ", "a\nb", "abc\t", "a\r", "a\u{2028}b", "\u{1b}"] {
            assert!(validate(s).is_err());
        }
        assert!(validate(&"Ө".repeat(500)).is_ok());
        assert!(validate(&"Ө".repeat(501)).is_err());
    }
}
