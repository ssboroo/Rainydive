use crate::Intent;

pub fn parse(input: &str) -> Option<Intent> {
    let s = input.trim_end_matches(['.', '!', ' ', ',']);
    let s = [" өгөөч"," өг"," ээ"].iter().find_map(|x| s.strip_suffix(x)).unwrap_or(s);
    let s = ["одоо ","дараа нь ","тэгээд "].iter().find_map(|x| s.strip_prefix(x)).unwrap_or(s);
    if matches!(s, "дараагийнхыг ол" | "дараагийнх" | "цааш хай" | "дараагийн таарцыг ол") {
        return Some(Intent::OfficeNext);
    }
    if let Some(i) = ["эхнийхийг нээ","хоер дахийг нээ","гурав дахийг нээ","дөрөв дэхийг нээ","тав дахийг нээ"]
        .iter().position(|x| *x == s).or_else(|| s.strip_suffix(" дугаарыг нээ")?.parse::<usize>().ok()?.checked_sub(1)) {
        return (i < 5).then_some(Intent::OfficePick { index: i });
    }
    let clean = |v: &str| v.trim_matches([' ', '«','»','"', '“','”']).to_string();
    if let Some(q) = ["эндээс ","дотроос нь ","энэ файлаас ","энэ баримтаас ","үүнээс ","endees "].iter().find_map(|x| s.strip_prefix(x)) {
        let q = [" хайж"," олоод"," олж"," хайгаад"," хай"," ол"," ol"," hai"].iter().find_map(|x| q.strip_suffix(x))?;
        let term = clean([" гэсэн үгийг нь"," гэдэг үгийг"," гэдэг үг"," гэсэн үгийг"," гэсэн үг"," гэдгийг"," үгийг"," үг"," gedeg ug"," gesen ug"," ug"].iter().find_map(|x| q.strip_suffix(x)).unwrap_or(q));
        return (!term.is_empty() && term.len() <= 240).then_some(Intent::OfficeFind { term });
    }
    let q = [" олоод нээ"," олж нээ"," хайж нээ"," хайгаад нээ"," олж нээгээд"," нээгээд"," нээ"," olj nee"," nee"].iter().find_map(|x| s.strip_suffix(x))?;
    let name = clean([" гэдэг нэртэй файлыг"," nertei file"," нэртэй файлыг"," нэртэй файл"," гэсэн файлыг"," гэдэг файлыг"," файлыг"," файл"," файлаа"," баримтыг"," баримт"," file"," failiig"]
        .iter().find_map(|x| q.strip_suffix(x))?);
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || " -_().".contains(c))).then_some(Intent::OfficeOpen { name })
}

#[test]
fn follow_up_turns() {
    for text in ["борлуулалт нэртэй файлыг олж нээ","эндээс нийт дүн гэдэг үгийг ол","дараагийнхыг ол","хоёр дахийг нээ","тайлан file olj nee"] {
        assert!(crate::intent::desktop_command(text,&[]), "{text}");
    }
    for text in ["тайлан файлыг битгий нээ","эндээс юу ол?", "эндээс хай","../run файл нээ"] {
        assert!(parse(text).is_none());
    }
    assert_eq!(parse("эндээс нийт дүн гэсэн үгийг хай"),Some(Intent::OfficeFind {term:"нийт дүн".into()}));
}
