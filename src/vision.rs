//! OpenDive session with a window-scoped screen and Responses vision model.
use crate::{cloud::Settings,controls::SystemControls,desktop,front::InFront,launcher::SystemLauncher,opendive_input::SystemInput,Reply};
use opendive_core::{Agent,Ask,Consent,Controls,Command,DesktopError,Display,Ending,Event,Executor,Frame,Mode,Model,ModelError,Place,Point,Screen,Session,Size,Stop};
use std::{sync::mpsc::{self,Sender},time::{Duration,Instant}};

pub struct Question(pub String,pub Sender<bool>);
#[derive(Clone,Default)]
pub struct Link {pub stop:Stop,pub questions:Option<Sender<Question>>}
impl Link{
    fn ask(&self,msg:String)->bool{
        let (tx,rx)=mpsc::channel();
        if !self.questions.as_ref().is_some_and(|q|q.send(Question(msg,tx)).is_ok()){return false}
        let begin=Instant::now();
        while !self.stop.asked()&&begin.elapsed()<Duration::from_secs(30){
            match rx.recv_timeout(Duration::from_millis(80)){
                Ok(answer)=>return answer,Err(mpsc::RecvTimeoutError::Disconnected)=>break,_=>{}
            }
        }
        false
    }
}
struct Active;
fn err(e:impl std::fmt::Display)->DesktopError{DesktopError::Capture(e.to_string())}
fn current()->Result<(InFront,Display),DesktopError>{
    let f=InFront::find().ok_or_else(||err("Ажиллах цонхоо нээнэ үү."))?;
    let w=&f.window;
    let app=w.app_name().map_err(err)?;
    let title=w.title().map_err(err)?;
    if desktop::restricted(&app)||desktop::restricted(&title)||SystemControls::default().focused().is_some_and(|t|t.secret){
        return Err(err("Хамгаалалттай цонхны зургийг илгээхгүй."))
    }
    let d=Display{id:w.id().map_err(err)?,primary:true,origin:Point::new(w.x().map_err(err)?,w.y().map_err(err)?),size:Size::new(w.width().map_err(err)?,w.height().map_err(err)?)};
    if d.size.width<2||d.size.height<2{return Err(err("Цонхыг дэлгэнэ үү."))}
    Ok((f,d))
}
impl Screen for Active{
    fn displays(&self)->Result<Vec<Display>,DesktopError>{Ok(vec![current()?.1])}
    fn capture(&self,d:&Display)->Result<Frame,DesktopError>{
        let (front,now)=current()?;
        if now!=*d{return Err(err("Цонх өөрчлөгдлөө."))}
        let im=front.window.capture_image().map_err(err)?;
        Frame::new(now,Size::new(im.width(),im.height()),im.into_raw())
    }
}
struct Driver{cfg:Settings,link:Link,direct:bool}
fn bad(e:impl std::fmt::Display)->ModelError{ModelError::Unreadable(e.to_string())}
impl Model for Driver{
    fn next(&mut self,a:&Ask<'_>)->Result<String,ModelError>{
        let (before,d)=current().map_err(bad)?;
        if d!=a.picture.display()||self.link.stop.asked(){return Err(ModelError::Stopped)}
        let app=before.told().ok_or_else(||bad("Цонх олдсонгүй."))?;
        let line=self.cfg.visual_step(a,&app.app).map_err(bad)?;
        if self.link.stop.asked(){return Err(ModelError::Stopped)}
        if line.lines().count()!=1||line.len()>2500{return Err(bad("Нэг алхам шаардлагатай."))}
        let cmd=line.parse::<Command>().map_err(bad)?;
        let recent:Vec<_>=a.past.iter().rev().take(17).rev().map(|t|t.reply.clone()).collect();
        if desktop::repeating(&recent,&line){return Err(bad("Давталт илэрсэн тул зогслоо."))}
        if matches!(cmd,Command::Done{..}){return Ok(line)}
        if let Command::Ask{question}=cmd{return Ok(format!("done {}",serde_json::to_string(&question).map_err(bad)?))}
        let mut guard=SystemControls::default();
        if !guard.give_back() || current().map_err(bad)?.1!=d || guard.front()!=Some(app.clone()){return Err(bad("Цонх солигдлоо."))}
        let focus=guard.focused();
        if focus.as_ref().is_some_and(|t|t.secret){return Err(bad("Нууц талбарт зогслоо."))}
        let label=match cmd.at(){
            Some(Place::Control{control})=>a.controls.lines().find_map(|s|s.strip_prefix(&format!("#{control} "))).ok_or_else(||bad("Товч олдсонгүй."))?,
            _=>""
        };
        let review=match &cmd{
            Command::Click{at:Place::Pixel(pt),button:opendive_core::Button::Left,count:1}=>{
                let map=opendive_core::FrameMap{display:d,frame:a.picture.size()};
                let point=map.to_screen(*pt).map_err(bad)?;
                if before.covered.iter().any(|r|r.contains(point)){return Err(bad("Самбарыг холдуулна уу."))}
                true
            }
            _=>desktop::policy(&cmd,a.goal,label,focus.as_ref()).map_err(bad)?
        };
        // A numbered control is also independently checked by OpenDive at execution.
        if (review||!self.direct) && !self.link.ask(format!("{} · {} · {}",app.app,cmd,label)){
            self.link.stop.ask();return Err(ModelError::Stopped)
        }
        if !guard.give_back() || current().map_err(bad)?.1!=d || guard.front()!=Some(app) ||
            (matches!(cmd,Command::Type{..}|Command::Key{..})&&guard.focused()!=focus){
            return Err(bad("Байрлал эсвэл фокус солигдлоо."))
        }
        Ok(line)
    }
}
pub fn run(goal:String,cfg:Settings,link:Link,direct:bool,tx:Sender<String>)->rainydive::Result<Reply>{
    let executor=Executor::new(SystemInput).with_controls(SystemControls::default()).with_launcher(SystemLauncher);
    let mut session=Session::new(Active,executor);
    session.set_mode(Mode::Drive);
    let consent=Consent::default();
    let turns=cfg.turns();
    let mut agent=Agent::new(Driver{cfg,link:link.clone(),direct}).with_stop(link.stop.clone()).with_consent(consent.clone()).with_max_turns(turns);
    let mut steps=0;
    if link.stop.asked(){return Ok(("Цуцаллаа.".into(),None))}
    let ending=agent.run(&mut session,&goal,|event|{
        let msg=match event{
            Event::Asking{turn}=>format!("Алхам {turn} · Цонхыг шинжилж байна"),
            Event::Waiting=>"Хулганыг танд шилжүүллээ.".into(),
            Event::Approval{question,danger}=>{
                if link.ask(danger.question.clone()){consent.give(question)}else{link.stop.ask()}
                return
            }
            Event::Step(s) if !matches!(s.command,Command::Done{..}|Command::Ask{..})=>{steps+=1;format!("Алхам {steps} · Үр дүнг шалгаж байна")}
            Event::Problem{error,..}=>format!("Дахин шалгаж байна · {error}"),
            _=>return
        };let _=tx.send(msg);
    })?;
    let msg=match ending{Ending::Done{summary}=>format!("{steps} алхам · {summary}"),Ending::Stopped=>"Зогсоолоо.".into(),_=>"Алхам дууслаа. Үр дүнг шалгана уу.".into()};
    Ok((msg,None))
}
#[test]
fn real_agent_reobserves_after_input(){
    use opendive_core::fakes::{FakeInput,FakeModel,FakeScreen};
    let screen=FakeScreen::new(Size::new(120,90));
    let input=FakeInput::new();
    let mut session=Session::new(screen.clone(),Executor::new(input.clone()));
    session.set_mode(Mode::Drive);
    let model=FakeModel::replying(["key tab","done \"Боллоо\""]);
    let end=Agent::new(model).with_pause(|_|{}).with_max_turns(3).run(&mut session,"Таб дар",|_|{}).unwrap();
    assert!(matches!(end,Ending::Done{..}));
    assert_eq!(screen.captures(),2);
    assert_eq!(input.sent().len(),1);
}

#[test]
fn long_tasks_continue_until_done(){
    use opendive_core::fakes::{FakeInput,FakeModel,FakeScreen};
    let mut session=Session::new(FakeScreen::new(Size::new(60,40)),Executor::new(FakeInput::new()));
    session.set_mode(Mode::Drive);
    let model=FakeModel::replying(["key tab","key down","key tab","key left","key right","key tab","key home","key down","key up","key tab","key end","key left","key down","key tab"]);
    model.then(Ok("done \"Боллоо\"".into()));
    let end=Agent::new(model).with_pause(|_|{}).with_max_turns(Settings::default().turns()).run(&mut session,"Туршилт",|_|{}).unwrap();
    assert!(matches!(end,Ending::Done{..}));
}
