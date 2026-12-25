#![cfg_attr(windows, windows_subsystem = "windows")]
mod recognizer;
mod personal;
mod brand;
mod cloud;
mod voice;
mod window;
mod control;
#[cfg(windows)] mod desktop;
#[cfg(windows)] mod vision;
#[cfg(windows)] mod controls;
#[cfg(windows)] mod front;
#[cfg(windows)] mod launcher;
#[cfg(windows)]
mod opendive_input;
mod dictation;
mod handsfree;
mod grid;
mod design;
use voice::{Event as VoiceEvent, Mic, Speech};
use std::time::{Duration, Instant};
use eframe::egui::{self, *};
use rainydive::{directory, documents, launch, merge, intent::{self, Task}};
use std::{path::PathBuf, sync::mpsc::{self, Receiver}};

const BLUE: Color32 = Color32::from_rgb(23, 100, 255);
const INK: Color32 = Color32::from_rgb(22, 33, 63);
const MUTE: Color32 = Color32::from_rgb(83, 99, 128);

enum Plan { #[cfg(windows)] Desktop(Box<desktop::Job>), Control(control::Target), App { task: Task, dir: PathBuf, files: Vec<PathBuf> }, Window(window::Target) }
type Reply = (String, Option<Plan>);

fn repair_speech(input:String)->String{
    match input.trim().trim_end_matches(['.','!']).to_lowercase().as_str(){
        "оюуны машин лээ"|"оюуны машин нээ"|"тооны машин лээ"|"тооны машинаа лээ"|"тооны машин нэ"|"тооны машин нээх"=> "Тооны машин нээ".into(),
        _=>input
    }
}
fn complex_goal(s:&str)->bool{
    let s=s.to_lowercase();
    ["нээгээд","нээж","дараа нь","тэгээд","болгоод","явуулаад","дараад"," and "," then "].iter().any(|p|s.contains(*p))
}

fn prepare(input: String, dir: PathBuf) -> rainydive::Result<Reply> {
    if let Some(text) = dictation::payload(&input) {
        dictation::validate(text)?;
        let target = control::select(control::Action::Dictate, text)?;
        return Ok((target.label.clone(), Some(Plan::Control(target))));
    }
    if let Some(action) = control::parse(&input) {
        let target = control::select(action, &input)?;
        return Ok((target.label.clone(), Some(Plan::Control(target))));
    }
    if let Some(change) = window::parse(&input) {
        let target = window::select(change)?;
        return Ok((target.label.clone(), Some(Plan::Window(target))));
    }
    let task = intent::parse(&input, std::env::var("RAINY_AI").as_deref() == Ok("1"));

    let mut msg = task.label().to_owned();
    let mut files = vec![];
    if matches!(task, Task::Stop | Task::Ask) { return Ok((msg, None)); }
    if task.listing() || matches!(task, Task::Merge | Task::Folder) {
        if !dir.is_absolute() || !dir.is_dir() { return Err("RAINY_DIR хавтсаа шалгана уу.".into()); }
        msg.push_str(&format!("\n{}", dir.display()));
        if task != Task::Folder {
            files = documents(&dir, task)?;
            msg.push_str(&format!("\nНийт {} файл", files.len()));
            for f in files.iter().take(150) { msg.push_str(&format!("\n{}", f.file_name().unwrap_or_default().to_string_lossy())); }
            if files.len() > 150 {
                if task == Task::Merge {
                    for f in &files[150..] { msg.push_str(&format!("\n{}", f.display())); }
                } else { msg.push_str("\nЭхний 150 файлыг харуулав."); }
            }
            if task.listing() || files.is_empty() { return Ok((msg, None)); }
            if dir.join("Rainydive-report.xlsx").exists() {
                return Err("Rainydive-report.xlsx аль хэдийн байна. Тайлангаа зөөж дахин оролдоно уу.".into());
            }
            msg.push_str("\nRainydive-report.xlsx • Зөвхөн утгыг хуулна.");
        }
    }
    Ok((msg, Some(Plan::App { task, dir, files })))
}

fn execute(plan: Plan) -> rainydive::Result<Reply> {
    let (task, dir, files) = match plan {
        #[cfg(windows)] Plan::Desktop(job)=>return job.resume(),
        Plan::Control(target) => return Ok((control::apply(target)?, None)),
        Plan::Window(target) => return Ok((window::apply(target)?, None)),
        Plan::App { task, dir, files } => (task, dir, files),
    };
    let result = if task == Task::Merge {
        let path = dir.join("Rainydive-report.xlsx");
        let count = merge(&files, &path)?;
        format!("{count} мөр хадгаллаа.\n{}", path.display())
    } else {
        #[cfg(not(test))]
        launch(task, &dir)?;
        #[cfg(test)]
        if task==Task::Notes && std::env::var("RAINY_CI_NOTEPAD").as_deref()==Ok("1"){
            launch(task,&dir)?;
        }else{assert_eq!(task,Task::Calculator);}
        if task==Task::Calculator {return Ok(("Тооны машин нээх хүсэлт илгээлээ.".into(),None));}
        "Нээх хүсэлт илгээлээ.".to_owned()
    };
    Ok((result, None))
}

#[derive(Default)]
struct Dive {
    visual:bool,
    #[cfg(windows)] link:vision::Link,
    #[cfg(windows)] questions:Option<Receiver<vision::Question>>,
    #[cfg(windows)] question:Option<vision::Question>,
    stop:std::sync::Arc<std::sync::atomic::AtomicBool>,
    agent:bool, progress:Option<Receiver<String>>,
    design: design::Design,
    online:cloud::Settings,
    input_only: bool, selected_device: String, devices: Vec<String>, last_audio: Option<Instant>, last_sound:Option<Instant>, peak:f32,
    enrolling:bool, mic_test: bool, level: f32, device: String, transcript: String,
    grid: Option<grid::Grid>, grid_until: Option<Instant>,
    direct: bool, paused: bool,
    wake_only: bool, awake_until: Option<Instant>,
    mic: Option<Mic>, mic_status: String, deadline: Option<Instant>,
    folder: Option<PathBuf>, previous: String,
    input: String, message: String, pending: Option<Plan>,
    worker: Option<Receiver<(Reply,bool)>>, focus: bool,
}

impl Dive {
    fn grid_command(&mut self, ctx: &Context, words: &str) -> rainydive::Result<()> {
        use grid::Choice;
        let choice = grid::parse(words);
        if choice == Some(Choice::Start) {
            self.reset_prompt();
            self.grid = Some(grid::Grid::start()?);
        } else if let Some(active) = self.grid.as_mut() {
            match choice {
                Some(Choice::Cells(path)) => active.navigate(Some(path))?,
                Some(Choice::Back) => active.navigate(None)?,
                Some(Choice::Move) | Some(Choice::Click(_)) => {
                    let (x,y) = self.grid.take().unwrap().place()?;
                    self.grid_until = None;
                    if let Some(Choice::Click(right)) = choice {
                        let label = format!("{} ({x}, {y})", if right {"Баруун товч"} else {"Товших"});
                        let target = control::select(control::Action::GridClick(right,x,y), &label)?;
                        self.message = target.label.clone();
                        self.pending = Some(Plan::Control(target));
                        self.deadline = Some(Instant::now()+Duration::from_secs(30));
                        ctx.request_repaint_after(Duration::from_secs(30));
                    } else { self.message = format!("Заагч ({x}, {y})"); }
                    return Ok(());
                }
                Some(Choice::Cancel) => {
                    self.reset_prompt();
                    self.message = "Торыг хаалаа.".into();
                    return Ok(());
                }
                _ => {}
            }
        }
        self.message = "1–9 · Буц · Энд оч · Энд дар · Цуцал".into();
        self.grid_until = Some(Instant::now()+Duration::from_secs(45));
        ctx.request_repaint_after(Duration::from_secs(45));
        Ok(())
    }

    fn reset_prompt(&mut self) {
        self.grid = None;
        self.grid_until = None;
        self.pending = None;
        self.deadline = None;
        self.awake_until = None;
    }

    fn restart_voice(&mut self,ctx:&Context,enroll:bool){
        self.mic=None;
        self.enrolling=enroll;
        self.toggle_mic(ctx);
    }

    fn toggle_mic(&mut self, ctx: &Context) {
        self.abort_agent();
        self.design.muted=false;
        self.reset_prompt();
        self.paused = false;
        self.level = 0.;
        self.last_audio=None; self.last_sound=None; self.peak=0.;
        self.design.levels.fill(0.);
        self.design.error=false;
        self.device.clear();
        self.awake_until = None;
        self.pending = None;
        self.deadline = None;
        if self.mic.take().is_some() {
            self.enrolling=false;
            self.mic_status = "Микрофон унтарсан".into();
        } else {
            if self.online.audio==0 && !self.input_only && !self.enrolling {
                self.compact(ctx,false);
                self.mic_test=false;
                self.design.page=9;
                self.mic_status="Ярианы загвараа сонгоно уу".into();
                return;
            }
            self.mic_status = "Ачаалж байна…".into();
            self.mic = Some(Mic::start(ctx.clone(),self.selected_device.clone(),self.input_only,self.enrolling,self.online.clone()));
        }
    }

    fn hear(&mut self, ctx: &Context, words: String) {
        self.transcript.clone_from(&words);
        if self.mic_test { return; }
        let called = voice::wake(&words);
        let addressed = called.is_some();
        let words = called.unwrap_or(words);
        let control = voice::classify(&words);
        if control == Speech::Off { self.toggle_mic(ctx); return; }
        use handsfree::Mode;
        let mode = handsfree::mode(&words);
        if self.paused {
            if addressed && mode == Some(Mode::Resume) {
                self.paused = false;
                self.message = "Үргэлжлүүлж байна.".into();
            }
            return;
        }
        if mode == Some(Mode::Pause) {
            if self.online.audio!=0 {self.toggle_mic(ctx);return;}
            self.paused = true;
            self.reset_prompt();
            self.message = "Түр зогслоо. «Рэйни үргэлжлүүл» гэж хэлнэ үү.".into();
            return;
        }
        if control==Speech::Cancel {self.abort_agent();self.reset_prompt();self.message="Цуцаллаа.".into();return;}
        #[cfg(windows)]
        if self.question.is_some() && control==Speech::Confirm{
            if let Some(q)=self.question.take(){let _=q.1.send(true);}
            return
        }
        if self.worker.is_some() { self.message="Ажил дуусахад дахин хэлнэ үү.".into(); return; }
        if addressed && words.is_empty() {
            self.pending = None;
            self.deadline = None;
            self.awake_until = Some(Instant::now() + Duration::from_secs(12));
            ctx.request_repaint_after(Duration::from_secs(12));
            self.message = "Командаа хэлнэ үү.".into();
            return;
        }
        let waiting = self.awake_until.take().is_some_and(|end| Instant::now() < end);
        if self.pending.is_some() && dictation::payload(&words).is_none() && voice::negative(&words) {
            self.pending = None;
            self.deadline = None;
            self.message = "Үйлдлийг цуцаллаа.".into();
            return;
        }
        if self.grid.is_none() && self.wake_only && !addressed && !waiting && control != Speech::Cancel &&
            !(control == Speech::Confirm && self.deadline.is_some()) { self.message="Эхлээд «Рэйни» гэж дуудаарай.".into(); return; }
        if self.grid.is_some() || grid::parse(&words) == Some(grid::Choice::Start) {
            if let Err(e) = self.grid_command(ctx, &words) {
                self.reset_prompt();
                self.message = e.to_string();
            }
            return;
        }
        match words.trim().trim_end_matches(['.', '!']).to_lowercase().as_str() {
            "хөвүүлэх" | "жижиг горим" => { self.compact(ctx,true); return; }
            "дэлгэх" | "үндсэн цонх" | "нүүр" => { self.compact(ctx,false);self.design.page=0;return; }
            "тохиргоо нээ" | "тохиргоо" => {self.compact(ctx,false);self.design.page=1;return;}
            "миний хэллэг" => {self.compact(ctx,false);self.design.page=7;return;}
            "миний хоолой" => {self.compact(ctx,false);self.design.page=6;return;}
            "үүлэн тохиргоо" => {self.compact(ctx,false);self.design.page=9;return;}
            "бараан горим" => { ctx.set_theme(ThemePreference::Dark); return; }
            "цайвар горим" => { ctx.set_theme(ThemePreference::Light); return; }
            _ => {}
        }
        if let Some(mode) = mode {
            self.reset_prompt();
            match mode {
                Mode::Help => { self.compact(ctx,false); self.design.page=2; self.message = handsfree::HELP.into(); },
                Mode::Review => {
                    self.direct = false;
                    self.message = "Үйлдэл бүрийг батална.".into();
                }
                _ => {}
            }
            return;
        }
        if control == Speech::Cancel {
            self.pending = None;
            self.deadline = None;
            self.message = "Цуцаллаа.".into();
            return;
        }
        if control == Speech::Confirm {
            if self.deadline.take().is_some_and(|until| Instant::now() < until) {
                if let Some(plan) = self.pending.take() {
                    self.run(ctx, move || execute(plan));
                    return;
                }
            }
            self.message = "Батлах дуут хүсэлт алга.".into();
            self.pending = None;
            return;
        }
        let input = if control == Speech::Repeat { self.previous.clone() } else { words };
        if input.is_empty() { return; }
        let saved=personal::corrected(&input);
        let learned=saved.is_some();
        let input=repair_speech(saved.unwrap_or(input));
        self.transcript=input.clone();
        self.input.clear();
        if dictation::payload(&input).is_none() { if !learned {self.previous.clone_from(&input);}else{self.previous.clear();} } else { self.previous.clear(); }
        self.dispatch(ctx,input,learned);
    }
    fn abort_agent(&self){
        #[cfg(windows)] self.link.stop.ask();
        self.stop.store(true,std::sync::atomic::Ordering::Release);}
    fn dispatch(&mut self,ctx:&Context,input:String,learned:bool){
        if self.worker.is_some() || self.pending.is_some(){return;}
        let dir = self.folder.clone().unwrap_or_else(directory);
        let online=self.online.clone();
        self.stop=Default::default();
        let cancel=self.stop.clone();
        let direct=self.direct && !learned;
        let (updates,progress)=mpsc::channel();
        self.progress=Some(progress);
        let agent=self.agent && online.brain==2;
        #[cfg(windows)]
        let vision_link=if agent && self.visual{
            let (tx,rx)=mpsc::channel();
            self.questions=Some(rx);
            self.link=vision::Link{questions:Some(tx),..Default::default()};
            Some(self.link.clone())
        }else{None};
        let immediate = direct && (handsfree::direct(&input) || dictation::payload(&input).is_some());
        self.run(ctx, move || {
            #[cfg(windows)]
            if direct && !cancel.load(std::sync::atomic::Ordering::Acquire){
                if let Some(name)=known_app(&input){return desktop::launch_installed(name)}
            }
            if online.brain!=0 && dictation::payload(&input).is_none() && control::parse(&input).is_none()
                && window::parse(&input).is_none() && (intent::parse(&input,false)==Task::Ask || (agent && complex_goal(&input))) {
                if voice::negative(&input){return Ok(("Цуцаллаа.".into(),None))}
                #[cfg(windows)]
                if agent{
                    if let Some(link)=vision_link{return vision::run(input,online,link,direct,updates)}
                    return desktop::start(updates,input,online,cancel,direct);
                }
                if let Some(command)=online.understand(&input)? {
                    let (label,plan)=prepare(command.to_string(),dir)?;
                    if direct && handsfree::direct(command) && !cancel.load(std::sync::atomic::Ordering::Acquire){
                        if let Some(p)=plan{return execute(p)}
                    }
                    return Ok((label,plan))
                }else{
                    return Err("Команд танигдсангүй. Самбарын горим дээр дарж OpenDive сонгоно уу.".into())
                
                }
            }
            if cancel.load(std::sync::atomic::Ordering::Acquire){return Ok(("Цуцаллаа.".into(),None))}
            let (message, plan) = prepare(input, dir)?;
            match plan {
                Some(p) if immediate => execute(p),
                other => Ok((message, other)),
            }
        });
    }

    fn poll_voice(&mut self, ctx: &Context) {
        if let Some(mic)=&self.mic {
            ctx.request_repaint_after(Duration::from_millis(80));
            if let Some(peak)=mic.meter.read() {
                self.last_audio=Some(Instant::now());
                if peak>0.00001 { self.last_sound=self.last_audio; }
                self.peak=peak;
                self.level=((peak.max(0.000001).log10()*20.+80.)/80.).clamp(0.,1.);
                self.design.levels.rotate_right(1);
                self.design.levels[0]=self.level;
            } else if self.last_audio.is_some_and(|t|t.elapsed()>Duration::from_secs(1)) {
                self.design.levels.fill(0.);
                self.level=0.;
            }
        }
        while let Some(mic) = &self.mic {
            match mic.events.try_recv() {
                Ok(VoiceEvent::Device(name)) => self.device = name,
                Ok(VoiceEvent::Words(text)) => self.hear(ctx, text),
                Ok(VoiceEvent::Enrolled(v))=>{
                    self.message=if personal::save("speaker.json",&serde_json::to_vec(&v).unwrap()).is_ok(){"Хоолойг бүртгэлээ".into()}else{"Профайл хадгалагдсангүй".into()};
                    self.restart_voice(ctx,false);
                    break;
                },
                Ok(VoiceEvent::Late(text)) => {
                    self.transcript=text;
                    self.mic_status="Дахин хэлнэ үү".into();
                    self.message="Танилт 30 секундээс хэтэрсэн тул үйлдлийг цуцаллаа.".into();
                },
                Ok(VoiceEvent::Status(s)) => self.mic_status = s.into(),
                Err(mpsc::TryRecvError::Empty) => break,
                other => {
                    self.enrolling=false; self.design.error=true;
                    self.mic_status = match other {
                        Ok(VoiceEvent::Error(e)) => e,
                        _ => "Микрофон зогслоо.".into(),
                    };
                    self.reset_prompt();
                    self.mic = None;
                    self.pending = None;
                    self.deadline = None;
                }
            }
        }
    }

    fn run(&mut self, ctx: &Context, work: impl FnOnce() -> rainydive::Result<Reply> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.deadline = None;
        self.awake_until = None;
        self.reset_prompt();
        self.worker = Some(rx);
        self.pending = None;
        self.design.page=0;
        self.design.error=false;
        self.message = "Ажиллаж байна…".into();
        let ctx = ctx.clone();
        let spawned=std::thread::Builder::new().stack_size(8*1024*1024).spawn(move || {
            let reply = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(Ok(value)) => (value,false),
                Ok(Err(err)) => ((err.to_string(),None),true),
                Err(_) => (("Ажиллагаа тасалдлаа.".into(),None),true),
            };
            let _ = tx.send(reply);
            ctx.request_repaint();
        });
        if spawned.is_err(){self.worker=None;self.design.error=true;self.message="Үйлдэл эхлүүлэх боломжгүй байна.".into();}
    }
}

fn action(text: &str) -> impl Widget + '_ {
    Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(BLUE).corner_radius(10).min_size(vec2(96., 40.))
}

impl eframe::App for Dive {
    fn clear_color(&self,_:&Visuals)->[f32;4]{[0.;4]}
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(Key::F9)) { self.compact(ctx,!self.design.compact); }
        if ctx.input(|i| i.key_pressed(Key::F8)) { self.toggle_mic(ctx); }
        if self.awake_until.is_some_and(|end| Instant::now() >= end) {
            self.awake_until = None;
            self.message.clear();
        }
        if self.grid_until.is_some_and(|end| Instant::now() >= end) {
            self.reset_prompt();
            self.message = "Тор хаагдлаа.".into();
        }
        #[cfg(windows)]
        if let Some(q)=self.questions.as_ref().and_then(|rx|rx.try_recv().ok()){
            self.question=Some(q);
        }
        self.poll_voice(ctx);
        if self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            if let Some(rx)=&self.progress{
                for msg in rx.try_iter(){self.message=msg;}
            }
        }
        if let Some(reply) = self.worker.as_ref().and_then(|r| match r.try_recv(){
            Ok(value)=>Some(value),
            Err(mpsc::TryRecvError::Disconnected)=>Some((("Үйлдэл тасарлаа.".into(),None),true)),
            Err(mpsc::TryRecvError::Empty)=>None,
        }) {
            ((self.message, self.pending),self.design.error) = reply;
            if !self.agent && self.design.remember && self.pending.is_none() && !self.design.error {
                let title=self.message.lines().next().unwrap_or_default();
                self.design.history.push(title.chars().take(90).collect());
                if self.design.history.len()>20 { self.design.history.remove(0); }
            }
            self.worker = None;
            #[cfg(windows)] { self.questions=None;self.question=None; }
            if self.paused {
                self.reset_prompt();
                self.message = "Түр зогслоо. «Рэйни үргэлжлүүл» гэж хэлнэ үү.".into();
            }
            if self.pending.is_some() && (self.mic.is_some() || self.agent) {
                self.deadline = Some(Instant::now() + Duration::from_secs(30));
                ctx.request_repaint_after(Duration::from_secs(30));
            }
        }
        if self.pending.is_none() { self.deadline = None; }
        if self.deadline.is_some_and(|until| Instant::now() >= until) {
            self.pending = None;
            self.deadline = None;
            self.message = "Батлах хугацаа дууслаа. Командаа дахин хэлнэ үү.".into();
        }
        let idle = self.worker.is_none();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.abort_agent();
            if self.design.escape.is_some_and(|t| t.elapsed()<Duration::from_millis(650)){
                if self.mic.is_some(){ self.toggle_mic(ctx); }
                self.design.muted=false;
                self.compact(ctx,false);
                self.design.escape=None;
            }else{ self.design.escape=Some(Instant::now()); }
            self.pending = None;
            self.awake_until = None;
            self.reset_prompt();
            self.transcript.clear();
            self.input.clear();
            self.design.page=0;self.design.error=false;
            self.message.clear();
            self.focus = true;
        }
        if idle && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::ArrowUp)) && !self.previous.is_empty() {
            self.input.clone_from(&self.previous);
            self.pending = None;
            self.message.clear();
            self.focus = true;
        }
        if idle {
            if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
                self.pending = None;
                if path.is_absolute() && path.is_dir() {
                    self.folder = Some(path);
                    self.message.clear();
                    self.focus = true;
                } else { self.message = "Хавтас чирж оруулна уу.".into(); }
            }
        }
        if self.design.started.is_none() {
            self.design.started=Some(Instant::now());
            if !self.mic_test && !std::env::args_os().any(|arg| arg=="--no-mic" || arg=="--expanded") {self.compact(ctx,true);}
        }
        self.render(ctx);
    }
}

fn diagnostic(code:&str) {
    use std::io::Write;
    if let Some(path)=voice::choice_file().map(|p|p.with_file_name("diagnostics.log")){
        if let Some(parent)=path.parent(){let _=std::fs::create_dir_all(parent);}
        if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(path){
            let _=writeln!(file,"{:?} {} {}",std::time::SystemTime::now(),env!("CARGO_PKG_VERSION"),code);
        }
    }
}

fn main() -> eframe::Result<()> {
    std::panic::set_hook(Box::new(|info|{
        if let Some(loc)=info.location(){diagnostic(&format!("panic {}:{}",loc.file(),loc.line()));}
    }));
    if std::env::args_os().any(|a| a == "--check-model") {
        std::process::exit(if voice::check_model().is_ok() { 0 } else { 1 });
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_transparent(true).with_icon(design::icon()).with_inner_size(design::base()).with_min_inner_size([500.,480.]),
        ..Default::default()
    };
    eframe::run_native("Rainydive", options, Box::new(|cc| {
        cc.egui_ctx.set_theme(ThemePreference::Light);
        let mut bold_loaded=false;
        if let Some(bytes) = std::env::var_os("SystemRoot")
            .and_then(|root| std::fs::read(PathBuf::from(root).join("Fonts/segoeui.ttf")).ok()) {
            let mut fonts = FontDefinitions::default();
            if let Some(bold)=std::env::var_os("SystemRoot").and_then(|root|std::fs::read(PathBuf::from(root).join("Fonts/segoeuib.ttf")).ok()){
                fonts.font_data.insert("Bold".into(),FontData::from_owned(bold).into());
                bold_loaded=true;
                let mut family=fonts.families[&FontFamily::Proportional].clone();
                family.insert(0,"Bold".into());
                fonts.families.insert(FontFamily::Name("Bold".into()),family);
            }
            fonts.font_data.insert("Segoe".into(), FontData::from_owned(bytes).into());
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0,"Segoe".into());
            cc.egui_ctx.set_fonts(fonts);
        }
        let mut app = Dive { focus:true, ..Default::default() };
        app.design.bold=bold_loaded;
        app.input_only=std::env::args_os().any(|arg|arg=="--input-test");
        app.selected_device=voice::choice_file().and_then(|f|std::fs::read_to_string(f).ok()).unwrap_or_default();
        app.devices=voice::devices();
        app.mic_test = app.input_only || std::env::args_os().any(|arg| arg == "--mic-test");
        app.direct = !app.mic_test && !std::env::args_os().any(|arg|arg=="--review");
        app.wake_only = std::env::args_os().any(|arg| arg == "--wake");
        if app.mic_test && !std::env::args_os().any(|arg|arg=="--no-mic") {
            app.toggle_mic(&cc.egui_ctx);
        }
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_mode_ignores_background_commands() {
        let mut app = Dive { wake_only: true, ..Default::default() };
        let ctx = Context::default();
        app.hear(&ctx, "Тооны машинаа нээ".into());
        assert!(app.worker.is_none());
        app.hear(&ctx, "Рэйни!".into());
        assert!(app.awake_until.is_some());
        app.hear(&ctx, "Цуцал".into());
        assert!(app.awake_until.is_none());
        app.hear(&ctx, "Цонхоо хураа".into());
        assert!(app.worker.is_none());
    }

    #[test]
    fn late_confirmation_cannot_launch() {
        let mut app = Dive { wake_only: true, ..Default::default() };
        app.pending = Some(Plan::App { task: Task::Calculator, dir: PathBuf::new(), files: vec![] });
        app.deadline = Some(Instant::now() - Duration::from_secs(1));
        app.hear(&Context::default(), "Тийм гүйцэтгэ".into());
        assert!(app.worker.is_none() && app.pending.is_none());
    }
}

#[test]
fn invalid_dictation_never_reaches_planner() {
    for text in ["Бич", "бич: ", "бич: Нэг\nЭнтер дар", "BICH: a\tb"] {
        assert!(prepare(text.to_owned(), PathBuf::new()).is_err());
    }
}

#[test]
fn hands_free_pause_requires_wake_to_resume() {
    let mut app = Dive { direct:true, ..Default::default() };
    let ctx = Context::default();
    app.hear(&ctx, "Түр зогс.".into());
    assert!(app.paused);
    app.hear(&ctx, "Таб дар".into());
    app.hear(&ctx, "Үргэлжлүүл".into());
    assert!(app.paused && app.worker.is_none());
    app.hear(&ctx, "Рэйни, үргэлжлүүл!".into());
    assert!(!app.paused);
    app.hear(&ctx, "Баталж ажилла".into());
    assert!(!app.direct);
}

#[test]
fn mic_test_is_read_only() {
    let mut app = Dive { mic_test: true, direct: true, ..Default::default() };
    for words in ["Тооны машинаа нээ", "Тийм гүйцэтгэ", "Дэлгэц хуваа", "Рэйни, дар"] {
        app.hear(&Context::default(), words.into());
        assert_eq!(app.transcript, words);
        assert!(app.worker.is_none() && app.pending.is_none() && app.grid.is_none());
    }
}

#[test]
fn calculator_voice_regression() {
    let ctx=Context::default();
    for phrase in ["Оюуны машин лээ.","Тооны машинаа нээ.", "toonii mashinaa nee", "Рэйни, тооны машин нээгээрэй!"] {
        let mut app=Dive{direct:true,..Default::default()};
        app.hear(&ctx,phrase.to_owned());
        let ((msg,pending),err)=app.worker.take().expect("voice dispatch")
            .recv_timeout(Duration::from_secs(5)).expect("command response");
        assert!(!err && pending.is_none(),"{phrase}: {msg}");
        assert_eq!(msg,"Тооны машин нээх хүсэлт илгээлээ.");
        app.message=msg;
        let rendered=ctx.run(RawInput::default(),|ctx|app.render(ctx));
        assert!(!rendered.shapes.is_empty());
    }
}

#[test]
fn speech_correction_is_narrow(){
    for s in ["Бич, Оюуны машин лээ.","Оюуны машин битгий нээ","тооны машин нээ?"]{ assert_eq!(repair_speech(s.into()),s); }
    assert!(complex_goal("Chrome нээгээд шинэ таб гарга"));
}
fn known_app(input:&str)->Option<&'static str>{
    let clean=input.trim().trim_end_matches(['.','!']).to_lowercase();
    let s=clean.strip_suffix(" нээ").or_else(||clean.strip_suffix(" нээгээрэй")).or_else(||clean.strip_prefix("open "))?;
    Some(match s.trim(){
        "chrome"|"хром"|"гугл хром"|"google chrome"|"кром"=>"Google Chrome",
        "ворд"|"word"|"microsoft word"=>"Word",
        "эксэл"|"эксель"|"эксэль"|"excel"=>"Excel",
        "powerpoint"|"power point"|"пауэрпойнт"=>"PowerPoint",
        "edge"|"microsoft edge"=>"Microsoft Edge",
        "firefox"=>"Firefox",
        _=>return None
    })
}
#[test]
fn launch_intent_is_exact(){
    assert_eq!(known_app("Хром нээ."),Some("Google Chrome"));
    assert!(known_app("Хром битгий нээ").is_none());
    assert!(known_app("Хром нээгээд шинэ таб гарга").is_none());
}
#[cfg(windows)]
#[test]
#[ignore="isolated Windows runner with Notepad"]
fn real_windows_notepad(){
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW,IsWindowVisible};
    assert_eq!(std::env::var("RAINY_CI_NOTEPAD").unwrap(),"1");
    let class:Vec<u16>="Notepad".encode_utf16().chain([0]).collect();
    let visible=||unsafe{let h=FindWindowW(class.as_ptr(),std::ptr::null());!h.is_null()&&IsWindowVisible(h)!=0};
    assert!(!visible(),"needs a clean desktop");
    let mut app=Dive{direct:true,..Default::default()};
    app.online.audio=3;app.online.brain=2;app.agent=true;app.visual=true;
    app.hear(&Context::default(),"Notepad нээ".into());
    let ((msg,plan),error)=app.worker.take().unwrap().recv_timeout(Duration::from_secs(8)).unwrap();
    assert!(!error&&plan.is_none(),"{msg}");
    for _ in 0..100{
        if visible(){return}
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("Notepad window missing");
}
