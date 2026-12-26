use crate::{FileCategory, Intent};

pub fn request(text: &str) -> Option<Intent> {
    let text = text.trim_end_matches(['.', '!', ' ']);
    let folder = match text {
        "татсан хавтас нээ" | "downloads нээ" | "татсан файлууд нээ" => Some("downloads"),
        "ширээний хавтас нээ" | "desktop нээ" => Some("desktop"),
        "баримтын хавтас нээ" | "documents нээ" | "документ нээ" => Some("documents"),
        _ => None,
    };
    if let Some(name) = folder { return Some(Intent::OpenFolder { folder: name.into() }); }
    let tail = [" хай", " хайж өг", " хайгаад өг", " жагсаа", " ол", " олоод өг", " hai", " haih"]
        .iter().find_map(|v| text.strip_suffix(v))?;
    let words: Vec<_> = tail.split_whitespace().collect();
    if words.iter().any(|w| matches!(*w, "google" | "гугл" | "youtube" | "ютуб" | "хөтөч")) {
        return None;
    }
    let mut category = FileCategory::All;
    let mut recognized = false;
    for word in words {
        match word {
            "файл" | "файлаа" | "файлыг" | "файлуудыг" | "файлууд" | "баримт" | "баримтаа"
            | "баримтыг" | "баримтууд" | "документ" | "document" | "documents" | "file" => {}
            "pdf" | "пдф" | "пидиэф" => category = FileCategory::Pdf,
            "ворд" | "word" | "docx" => category = FileCategory::Word,
            "эксел" | "эксэл" | "эксель" | "excel" | "xlsx" => category = FileCategory::Excel,
            "зураг" | "зургууд" | "зурагнууд" | "зурагнуудыг" => category = FileCategory::Image,
            "нэртэй" | "бичиг" | "бүх" => continue,
            _ => continue,
        }
        recognized = true;
    }
    if !recognized { return None; }
    Some(Intent::ListFiles { category, folder: None })
}

pub fn search_uri(text: &str, category: &FileCategory, home: &str) -> String {
    let query = text.split_whitespace().filter(|w| !matches!(*w,
        "нэртэй" | "бичиг" | "бүх" | "файл" | "файлаа" | "файлыг" | "файлуудыг" |
        "файлууд" | "баримт" | "баримтаа" | "баримтыг" | "баримтууд" | "документ" |
        "document" | "documents" | "file" | "pdf" | "пдф" | "пидиэф" | "ворд" | "word" |
        "docx" | "эксел" | "эксэл" | "эксель" | "excel" | "xlsx" | "зураг" | "зургууд" |
        "зурагнууд" | "зурагнуудыг" | "хай" | "хайж" | "хайгаад" | "өг" | "жагсаа" |
        "ол" | "олоод" | "hai" | "haih")).collect::<Vec<_>>().join(" ");
    let ext = category.extensions();
    let types = if ext.is_empty() {
        if text.contains("баримт") || text.contains("document") || text.contains("документ") {
            "System.Kind:document"
        } else { "System.Kind:<>folder" }.to_owned()
    } else {
        format!("({})", ext.iter().map(|e| format!("System.FileExtension:=.{e}")).collect::<Vec<_>>().join(" OR "))
    };
    let name = query.replace('"', " ");
    let aqs = if name.is_empty() { types } else { format!("{types} System.FileName:~=\"{name}\"") };
    let encode = |x: &str| crate::intent::percent_encode_query(x).replace('+', "%20");
    format!("search-ms:query={}&crumb=location:{}", encode(&aqs), encode(home))
}

#[test]
fn search_commands_do_not_open_office() {
    for text in ["тайлан нэртэй ворд файл хай", "document hai", "баримт хай", "зураг хай", "excel файл хай"] {
        assert!(crate::intent::desktop_command(text, &[]));
        assert!(matches!(crate::parse_command(text, &[]), Intent::ListFiles { .. }), "{text}");
    }
    let uri = search_uri("q2 report pdf хай", &FileCategory::Pdf, "C:\\Users\\Test");
    assert!(uri.contains("q2%20report") && uri.contains(".pdf") && uri.contains("location:C%3A"));
}
