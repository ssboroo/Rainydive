use std::{path::PathBuf,fs,collections::BTreeMap};
use crate::{voice,dictation};
pub const MODELS:[(&str,&str);4]=[("native","Whisper MN · Q5"),("moon","Moonshine MN · Туршилт"),("mn-whisper-base","Whisper Base MN"),("mn-whisper-small","Whisper Small MN · ONNX")];
pub const TARGETS:[&str;4]=["Тооны машинаа нээ","Notepad нээ","Хавтсаа нээ","Paint нээ"];
pub fn file(name:&str)->PathBuf {
    voice::choice_file().unwrap_or_else(||std::env::temp_dir().join("Rainydive").join("input.txt")).with_file_name(name)
}
pub fn save(name:&str,data:&[u8])->std::io::Result<()> {
    let path=file(name);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path,data)
}
pub fn model()->String {
    if let Some(s)=std::env::var("RAINY_MODEL").ok().or_else(||fs::read_to_string(file("model.txt")).ok()){
        if MODELS.iter().any(|(k,_)|*k==s) && available(&s) {return s;}
    }
    if available("mn-whisper-base") {"mn-whisper-base".into()}else{"native".into()}
}
pub fn available(id:&str)->bool{
    let Ok(exe)=std::env::current_exe() else{return false};
    id=="native" || exe.with_file_name("local").join(id).exists()
}
pub fn key(text:&str)->Option<String>{
    if voice::negative(text)||voice::classify(text)!=voice::Speech::Command||dictation::payload(text).is_some()||text.contains('?')||voice::wake(text).is_some(){return None}
    let s=text.trim_matches(|c:char|c.is_whitespace()||".,!".contains(c)).to_lowercase();
    if s.chars().count()<4||s.chars().count()>80||!s.chars().all(|x| x.is_alphabetic()||x==' '){return None}
    Some(s)
}
pub fn phrases()->BTreeMap<String,String>{
    fs::read(file("phrases.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn corrected(text:&str)->Option<String>{
    let s=phrases().remove(&key(text)?)?;
    TARGETS.contains(&s.as_str()).then_some(s)
}
pub fn matches(a:&[f32],b:&[f32])->bool {
    a.len()>=64 && a.len()==b.len() && a.iter().zip(b).map(|(x,y)|x*y).sum::<f32>()>=0.48
}
pub fn profile()->rainydive::Result<Option<Vec<f32>>>{
    let p=file("speaker.json");
    if !p.try_exists()? {return Ok(None)}
    let v:Vec<f32>=serde_json::from_slice(&fs::read(p)?)?;
    if !matches(&v,&v){return Err("Хоолойн профайлаа дахин бүртгэнэ үү".into())}
    Ok(Some(v))
}
#[test]
fn speaker_and_phrases(){
    assert!(matches(&[0.125;64],&[0.125;64]));
    assert!(!matches(&[0.125;64],&[-0.125;64]));
    assert!(!matches(&[],&[]));
    assert!(key("Тооны машин аа.").is_some());
    for s in ["Битгий нээ","Тийм гүйцэтгэ","Бич, сайн уу","Рэйни, хүлээ","Болихгүй"]{assert!(key(s).is_none(),"{s}");}
}
