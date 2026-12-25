use crate::{cloud::Settings, controls::SystemControls, launcher::SystemLauncher, opendive_input::SystemInput, Plan, Reply};
use opendive_core::{Command,Controls,Executor,FrameMap,Display,Point,Size,Mode,Front,Place,Button,Target};
use rainydive::Result;
use std::{sync::{Arc,atomic::{AtomicBool,Ordering}},time::{Instant,Duration}};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct Job {
    progress:std::sync::mpsc::Sender<String>,
    device:Executor<SystemInput>, map:FrameMap, cfg:Settings, goal:String,
    history:Vec<String>, stop:Arc<AtomicBool>, direct:bool,
    pending:Option<(Command,Front,Option<Target>,Instant)>,
}
pub fn restricted(app:&str)->bool{
    let s=app.to_lowercase();
    ["terminal","powershell","cmd.exe","command prompt","pwsh","regedit","keepass","1password","bitwarden","credential","task manager","security"].iter().any(|k|s.contains(k))
}
fn caution(label:&str)->bool{
    let s=label.to_lowercase();
    ["илгээ","устга","төлбөр","төлөх","худалд","захиал","хуваалц","нийтэл","шилжүүл","суулга","батлах","хадгал","нэвтр","зөвшөөр","хаах","татах","download","save","allow","accept","agree","upload","grant","apply","subscribe","order","continue","next step","ok\"","reset","sign in"].iter().any(|k|s.contains(k))
}
pub fn policy(cmd:&Command,goal:&str,label:&str,focus:Option<&Target>)->Result<bool>{
    use Command::*;
    let review=match cmd{
        Click{at:Place::Control{..},button:Button::Left,count:1..=2} =>
            caution(label) || !label.contains('"') || !(label.starts_with("tab ")||label.starts_with("menuitem ")||label.starts_with("field ")||label.starts_with("treeitem ")||label.starts_with("button ")||label.starts_with("link ")),
        Scroll{at:Place::Control{..},dx:0,dy:-6..=6}=>false,
        Key{keys}=>match keys.as_slice(){
            [opendive_core::Key::Enter]=>true,
            [opendive_core::Key::Tab|opendive_core::Key::PageDown|opendive_core::Key::PageUp|opendive_core::Key::Down|opendive_core::Key::Up|opendive_core::Key::Left|opendive_core::Key::Right]=>false,
            [opendive_core::Key::Ctrl,opendive_core::Key::Char('f'|'l'|'t')]=>false,
            _=>return Err("Энэ товчны хослолыг автоматаар дарахгүй.".into())
        },
        Type{text}=>{
            if text.is_empty() || text.len()>1600 || text.contains(char::is_control) ||
                !focus.is_some_and(|t|!t.secret && matches!(t.role,"field"|"document")){
                return Err("Энгийн бичих талбарт фокус өгнө үү.".into())
            }
            !goal.contains(text.as_str()) || text.contains(':') || text.contains('/') || caution(text)
        }
        Open{name} if !restricted(name) && !name.is_empty() && name.chars().all(|c|c.is_alphanumeric()||" -_.".contains(c)) =>
            !["notepad","calculator","paint","microsoft excel","excel","microsoft word","word","google chrome","microsoft edge","downloads","documents","pictures","desktop","firefox","microsoft powerpoint"].contains(&name.to_lowercase().as_str()),
        Wait{ms:1..=1500}=>false,
        _=>return Err("Дэмжээгүй үйлдэл тул зогслоо.".into())
    };
    Ok(review)
}
fn front()->Result<Front>{
    let f=SystemControls::default().front().ok_or("Удирдах цонх олдсонгүй.")?;
    if restricted(&f.app)||restricted(&f.title){return Err("Хамгаалалттай цонх дээр зогслоо.".into())}
    Ok(f)
}
pub fn start(progress:std::sync::mpsc::Sender<String>,goal:String,cfg:Settings,stop:Arc<AtomicBool>,direct:bool)->Result<Reply>{
    let mut device=Executor::new(SystemInput).with_controls(SystemControls::default()).with_launcher(SystemLauncher);
    device.set_mode(Mode::Drive);
    let metric=|index|unsafe{GetSystemMetrics(index)};
    let frame=Size::new(metric(SM_CXVIRTUALSCREEN).max(1) as u32,metric(SM_CYVIRTUALSCREEN).max(1) as u32);
    let map=FrameMap{frame,display:Display{id:0,origin:Point::new(metric(SM_XVIRTUALSCREEN),metric(SM_YVIRTUALSCREEN)),size:frame,primary:true}};
    Box::new(Job{progress,device,map,cfg,goal,stop,direct,history:vec![],pending:None}).resume()
}
impl Job {
    fn check(&self)->Result<()>{
        if self.stop.load(Ordering::Acquire){return Err("Зогсоолоо.".into())}
        Ok(())
    }
    fn perform(&mut self,cmd:Command,f:Front,focus:Option<Target>)->Result<()>{
        self.check()?;
        if front()?!=f{return Err("Цонх солигдсон тул зогслоо.".into())}
        if !self.device.give_back() || front()?!=f{return Err("Цонх өөрчлөгдсөн тул зогслоо.".into())}
        if matches!(cmd,Command::Type{..}|Command::Key{..}) && SystemControls::default().focused()!=focus{
            return Err("Фокус солигдсон тул цуцаллаа.".into())
        }
        self.check()?;
        let _=self.progress.send(format!("{} / 12   ·   {}   ·   {}",self.history.len()+1,f.app,match &cmd{
            Command::Click{..}=>"Товшиж байна",Command::Type{..}=>"Бичиж байна",Command::Open{..}=>"Нээж байна",Command::Scroll{..}=>"Гүйлгэж байна",_=>"Удирдаж байна"}));
        self.device.run(&cmd,Some(&self.map))?;
        self.history.push(cmd.to_string());
        std::thread::sleep(Duration::from_millis(360));
        Ok(())
    }
    pub fn resume(mut self:Box<Self>)->Result<Reply>{
        if let Some((cmd,f,focus,at))=self.pending.take(){
            if at.elapsed()>Duration::from_secs(30){return Err("Батлах хугацаа дууссан.".into())}
            self.perform(cmd,f,focus)?;
        }
        while self.history.len()<12{
            self.check()?;
            let f=front()?;
            let _=self.progress.send(format!("{} / 12   ·   {}   ·   Цонхыг уншиж байна",self.history.len()+1,f.app));
            let pos=self.device.pointer()?;
            let list=self.device.list_controls(&self.map);
            if front()?!=f{return Err("Цонх солигдлоо.".into())}
            let _=self.progress.send(format!("{} / 12   ·   {}   ·   Дараагийн үйлдлийг сонгож байна",self.history.len()+1,f.app));
            let line=self.cfg.desktop_step(&self.goal,&f.app,&f.title,&list,&self.history)?;
            self.check()?;
            if line.lines().count()!=1 || line.len()>2500{return Err("Нэг алхам хүлээж байв.".into())}
            let cmd=line.parse::<Command>()?;
            match &cmd{
                Command::Done{summary}=>return Ok((format!("{} алхам · {}",self.history.len(),summary),None)),
                Command::Ask{question}=>return Ok((format!("Тодруулна уу · {question}"),None)),
                _=>{}
            }
            if self.history.iter().rev().take(2).filter(|s|**s==cmd.to_string()).count()==2{return Err("Нэг үйлдэл давтагдсан тул зогслоо.".into())}
            if self.device.pointer()?!=pos || front()?!=f{return Err("Удирдлагыг танд шилжүүллээ.".into())}
            let focus=SystemControls::default().focused();
            if focus.as_ref().is_some_and(|t|t.secret){return Err("Нууц талбарт зогслоо.".into())}
            let step=self.device.plan(&cmd,Some(&self.map))?;
            let name=step.control.unwrap_or_default();
            let review=policy(&cmd,&self.goal,&name,focus.as_ref())?;
            let danger=self.device.weigh(&cmd,Some(&self.map))?;
            if !self.direct || review || danger.is_some(){
                let msg=format!("{} · {}\n{}  {}\nТийм гүйцэтгэ / Цуцал",f.app,f.title,cmd,name);
                self.pending=Some((cmd,f,focus,Instant::now()));
                return Ok((msg,Some(Plan::Desktop(self))))
            }
            self.perform(cmd,f,focus)?;
        }
        Ok(("12 алхамд хүрч зогслоо. Үр дүнгээ шалгана уу.".into(),None))
    }
}
#[test]
fn guardrails(){
    for s in ["key enter","open Unknown"]{assert_eq!(policy(&s.parse().unwrap(),"","",None).unwrap(),true);}
    for s in ["key win+r","click 40 60","open https://example.org"]{assert!(policy(&s.parse().unwrap(),"","",None).is_err());}
    assert!(caution("Устгах"));
    assert!(restricted("PowerShell"));
}

pub fn launch_installed(name:&str)->Result<Reply>{
    let mut executor=Executor::new(SystemInput).with_launcher(SystemLauncher);
    executor.set_mode(Mode::Drive);
    let cmd=Command::Open{name:name.into()};
    if executor.weigh(&cmd,None)?.is_some(){return Err("Энэ програмыг гараар нээнэ үү.".into())}
    let step=executor.run(&cmd,None)?;
    Ok((format!("Нээх хүсэлт илгээлээ · {}",step.opens.unwrap_or_else(||name.into())),None))
}
