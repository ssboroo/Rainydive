use super::{CancelToken,Intent,PathBuf,resolve_user_home};
use std::time::{Duration,Instant};

#[derive(Default)]
pub struct Session {
    generation: Option<CancelToken>,
    until: Option<Instant>,
    excel: bool,
    choices: Vec<PathBuf>,
    current: Option<PathBuf>,
    term: Option<String>,
}

impl Session {
    pub fn start(&mut self,id:&str,token:&CancelToken) {
        *self=Self::default();
        if matches!(id,"microsoft-word"|"microsoft-excel") {
            self.generation=Some(token.clone());
            self.excel=id=="microsoft-excel";
            self.touch();
        }
    }
    fn touch(&mut self) { self.until=Some(Instant::now()+Duration::from_secs(900)); }

    pub fn run(&mut self,cmd:&Intent,token:&CancelToken)->Result<String,String>{
        if self.generation.as_ref().is_none_or(CancelToken::is_cancelled) || self.until.is_none_or(|t| Instant::now()>=t) {
            *self=Self::default();
            return Err("Эхлээд Word эсвэл Excel нээнэ үү.".into());
        }
        let path=match cmd {
            Intent::OfficeOpen{name}=>{
                self.current=None;
                self.term=None;
                self.choices.clear();
                self.choices=lookup(&resolve_user_home(),name,self.excel,token)?;
                if self.choices.is_empty(){return Err("Ийм нэртэй файл олдсонгүй.".into());}
                if self.choices.len()>1 {
                    self.touch();
                    let list=self.choices.iter().enumerate().map(|(i,p)|format!("{}. {}",i+1,p.strip_prefix(resolve_user_home()).unwrap_or(p).display())).collect::<Vec<_>>().join("\n");
                    return Ok(format!("{list}\nЖишээ нь «2 дугаарыг нээ» гэж хэлээрэй."));
                }
                self.choices[0].clone()
            }
            Intent::OfficePick{index}=>self.choices.get(*index).ok_or("Сонголт олдсонгүй.")?.clone(),
            Intent::OfficeFind{..}|Intent::OfficeNext=>{
                let path=self.current.as_ref().ok_or("Эхлээд файлаа олж нээнэ үү.")?;
                let term=if let Intent::OfficeFind{term}=cmd {term.clone()} else {self.term.clone().ok_or("Хайх үгээ хэлнэ үү.")?};
                self.term=None;
                automate(path,self.excel,Some(&term),matches!(cmd,Intent::OfficeNext),token)?;
                self.touch();
                self.term=Some(term);
                return Ok("Таарсан хэсгийг сонголоо.".into());
            }
            _=>return Err("Танигдаагүй үйлдэл.".into())
        };
        automate(&path,self.excel,None,false,token)?;
        self.choices.clear();
        self.touch();
        let msg=format!("«{}» файлыг унших горимоор нээлээ.",path.file_name().unwrap_or_default().to_string_lossy());
        self.current=Some(path);
        Ok(msg)
    }
}

fn lookup(home:&std::path::Path,name:&str,excel:bool,token:&CancelToken)->Result<Vec<PathBuf>,String>{
    let mut dirs=std::collections::VecDeque::from([home.join("Documents"),home.join("Desktop"),home.join("Downloads"),home.join("OneDrive").join("Documents"),home.join("OneDrive").join("Desktop")]);
    let mut found=Vec::new();
    let mut exact=Vec::new();
    let limit=Instant::now()+Duration::from_secs(4);
    let ext=if excel{"xlsx"}else{"docx"};
    while let Some(dir)=dirs.pop_front(){
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if !dir.symlink_metadata().is_ok_and(|m|m.file_attributes() & 1024 == 0){continue;}
        }
        let Ok(files)=std::fs::read_dir(dir) else {continue};
        for entry in files.flatten(){
            if token.is_cancelled() || Instant::now()>limit {return Err("Хайлт зогслоо.".into());}
            let Ok(kind)=entry.file_type() else {continue};
            let p=entry.path();
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if !entry.metadata().is_ok_and(|m|m.file_attributes() & 1024 == 0){continue;}
            }
            if kind.is_dir(){dirs.push_back(p);continue;}
            if !kind.is_file() || !p.extension().is_some_and(|e|e.eq_ignore_ascii_case(ext)){continue;}
            let stem=rainydive_core::intent::normalize_mn(&p.file_stem().unwrap_or_default().to_string_lossy());
            if stem.starts_with("~$"){continue;}
            if stem==name || format!("{stem}.{ext}")==name {exact.push(p);}
            else if stem.contains(name) && found.len()<6 {found.push(p);}
        }
    }
    if !exact.is_empty(){found=exact;}
    found.sort();
    found.dedup();
    if found.len()>5{return Err("Олон файл байна. Нэрийг илүү тодорхой хэлнэ үү.".into());}
    Ok(found)
}

fn automate(path:&std::path::Path,excel:bool,term:Option<&str>,next:bool,token:&CancelToken)->Result<(),String>{
    let error="Word эсвэл Excel болон идэвхтэй баримтаа шалгана уу.";
    let mut cmd=std::process::Command::new(std::env::var_os("SystemRoot").map(PathBuf::from).ok_or(error)?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if token.is_cancelled(){return Err("Зогслоо.".into());}
    let mut child=cmd.args(["-NoProfile","-NonInteractive","-STA","-Command",include_str!("office.ps1")])
        .env("RD_PATH",path).env("RD_APP",if excel{"Excel.Application"}else{"Word.Application"})
        .env("RD_TERM",term.unwrap_or_default()).env("RD_NEXT",if next{"1"}else{"0"})
        .spawn().map_err(|e|e.to_string())?;
    let deadline=Instant::now()+Duration::from_secs(15);
    loop {
        if let Some(status)=child.try_wait().map_err(|e|e.to_string())? {
            return match status.code(){Some(0)=>Ok(()),Some(3)=>Err("Таарах үг олдсонгүй.".into()),_=>Err(error.into())};
        }
        if token.is_cancelled() || Instant::now()>deadline {
            let _=child.kill();
            let _=child.wait();
            return Err("Үйлдэл зогслоо.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rainydive_core::EmergencyStop;
    #[test]
    fn interrupted_work_cannot_resume_after_stop_or_expiry(){
        let stop=EmergencyStop::new();
        let mut session=Session::default();
        session.start("microsoft-word",&stop.token());
        session.current=Some("example.docx".into());
        stop.trigger();
        stop.reset();
        assert!(session.run(&Intent::OfficeNext,&stop.token()).is_err());
        assert!(session.current.is_none());
        session.start("microsoft-excel",&stop.token());
        session.until=Some(Instant::now());
        assert!(session.run(&Intent::OfficeNext,&stop.token()).is_err());
        assert!(session.generation.is_none());
    }
    #[test]
    fn local_matching_and_selection(){
        let token=EmergencyStop::new().token();
        let home=std::env::temp_dir().join(format!("rd-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let docs=home.join("Documents");
        std::fs::create_dir_all(docs.join("2026")).unwrap();
        for name in ["Тайлан.docx","Тайлан.xlsx","Тайлан.docm","Тайлан хуучин.docx","~$Тайлан.docx","Тайлан.docx.exe"] {
            std::fs::write(docs.join(name),[]).unwrap();
        }
        assert_eq!(lookup(&home,"тайлан",false,&token).unwrap(),[docs.join("Тайлан.docx")]);
        assert_eq!(lookup(&home,"тайлан",true,&token).unwrap(),[docs.join("Тайлан.xlsx")]);
        std::fs::write(docs.join("2026/Тайлан.docx"),[]).unwrap();
        assert_eq!(lookup(&home,"тайлан",false,&token).unwrap().len(),2);
        std::fs::remove_dir_all(home).unwrap();
    }
}

#[cfg(all(test,windows))]
#[test]
fn windows_office_script_parses(){
    let result=std::process::Command::new("powershell.exe")
        .args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; [void][scriptblock]::Create($env:RD_TEST_SCRIPT)"])
        .env("RD_TEST_SCRIPT",include_str!("office.ps1")).status().unwrap();
    assert!(result.success());
}
