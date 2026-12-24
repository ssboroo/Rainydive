#![cfg_attr(windows, windows_subsystem = "windows")]
mod voice;
mod window;
mod control;
mod dictation;
mod handsfree;
mod grid;
use voice::{Event as VoiceEvent, Mic, Speech};
use std::time::{Duration, Instant};
use eframe::egui::{self, *};
use rainydive::{directory, documents, launch, merge, intent::{self, Task}};
use std::{path::PathBuf, sync::mpsc::{self, Receiver}};

const BLUE: Color32 = Color32::from_rgb(43, 83, 222);
const INK: Color32 = Color32::from_rgb(22, 33, 63);
const MUTE: Color32 = Color32::from_rgb(83, 99, 128);

enum Plan { Control(control::Target), App { task: Task, dir: PathBuf, files: Vec<PathBuf> }, Window(window::Target) }
type Reply = (String, Option<Plan>);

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
        Plan::Control(target) => return Ok((control::apply(target)?, None)),
        Plan::Window(target) => return Ok((window::apply(target)?, None)),
        Plan::App { task, dir, files } => (task, dir, files),
    };
    let result = if task == Task::Merge {
        let path = dir.join("Rainydive-report.xlsx");
        let count = merge(&files, &path)?;
        format!("{count} мөр хадгаллаа.\n{}", path.display())
    } else {
        launch(task, &dir)?;
        "Нээх хүсэлт илгээлээ.".to_owned()
    };
    Ok((result, None))
}

#[derive(Default)]
struct Dive {
    mic_test: bool, level: f32, device: String, transcript: String,
    grid: Option<grid::Grid>, grid_until: Option<Instant>,
    direct: bool, paused: bool,
    wake_only: bool, awake_until: Option<Instant>,
    mic: Option<Mic>, mic_status: String, deadline: Option<Instant>,
    folder: Option<PathBuf>, previous: String,
    input: String, message: String, pending: Option<Plan>,
    worker: Option<Receiver<Reply>>, focus: bool,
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

    fn toggle_mic(&mut self, ctx: &Context) {
        self.reset_prompt();
        self.paused = false;
        self.level = 0.;
        self.device.clear();
        self.awake_until = None;
        self.pending = None;
        self.deadline = None;
        if self.mic.take().is_some() {
            self.mic_status = "Микрофон унтарсан".into();
        } else {
            self.mic_status = "Ачаалж байна…".into();
            self.mic = Some(Mic::start(ctx.clone()));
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
            self.paused = true;
            self.reset_prompt();
            self.message = "Түр зогслоо. «Рэйни үргэлжлүүл» гэж хэлнэ үү.".into();
            return;
        }
        if self.worker.is_some() { return; }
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
            !(control == Speech::Confirm && self.deadline.is_some()) { return; }
        if self.grid.is_some() || grid::parse(&words) == Some(grid::Choice::Start) {
            if let Err(e) = self.grid_command(ctx, &words) {
                self.reset_prompt();
                self.message = e.to_string();
            }
            return;
        }
        if let Some(mode) = mode {
            self.reset_prompt();
            match mode {
                Mode::Help => self.message = handsfree::HELP.into(),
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
        self.input.clone_from(&input);
        if dictation::payload(&input).is_none() { self.previous.clone_from(&input); } else { self.previous.clear(); }
        let dir = self.folder.clone().unwrap_or_else(directory);
        let immediate = self.direct && handsfree::direct(&input);
        self.run(ctx, move || {
            let (message, plan) = prepare(input, dir)?;
            match plan {
                Some(p) if immediate => execute(p),
                other => Ok((message, other)),
            }
        });
    }

    fn poll_voice(&mut self, ctx: &Context) {
        while let Some(mic) = &self.mic {
            match mic.events.try_recv() {
                Ok(VoiceEvent::Level(v)) => self.level = v,
                Ok(VoiceEvent::Device(name)) => self.device = name,
                Ok(VoiceEvent::Words(text)) => self.hear(ctx, text),
                Ok(VoiceEvent::Status(s)) => self.mic_status = s.into(),
                Err(mpsc::TryRecvError::Empty) => break,
                other => {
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
        self.message = "Ажиллаж байна…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                .map(|r| r.unwrap_or_else(|e| (e.to_string(), None)))
                .unwrap_or_else(|_| ("Ажиллагаа тасалдлаа.".into(), None));
            let _ = tx.send(reply);
            ctx.request_repaint();
        });
    }
}

fn action(text: &str) -> impl Widget + '_ {
    Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(BLUE).corner_radius(10).min_size(vec2(96., 40.))
}

impl eframe::App for Dive {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(Key::F8)) { self.toggle_mic(ctx); }
        if self.awake_until.is_some_and(|end| Instant::now() >= end) {
            self.awake_until = None;
            self.message.clear();
        }
        if self.grid_until.is_some_and(|end| Instant::now() >= end) {
            self.reset_prompt();
            self.message = "Тор хаагдлаа.".into();
        }
        self.poll_voice(ctx);
        if let Some(reply) = self.worker.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.message, self.pending) = reply;
            self.worker = None;
            if self.paused {
                self.reset_prompt();
                self.message = "Түр зогслоо. «Рэйни үргэлжлүүл» гэж хэлнэ үү.".into();
            }
            if self.pending.is_some() && self.mic.is_some() {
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
        if idle && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.pending = None;
            self.awake_until = None;
            self.reset_prompt();
            self.input.clear();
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
        CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(245,248,255)).inner_margin(24)).show(ctx, |ui| {
            ui.visuals_mut().override_text_color = Some(INK);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(34.,34.), Sense::hover());
                let p = rect.center();
                ui.painter().rect_filled(rect, 11, BLUE);
                for (x,h) in [(-7.,4.),(0.,9.),(7.,6.)] {
                    ui.painter().line_segment([p+vec2(x+1.,-h),p+vec2(x-1.,h)], Stroke::new(3., Color32::WHITE));
                }
                ui.label(RichText::new("Rainydive").size(22.).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !idle { ui.spinner(); }
                    ui.label(RichText::new(if self.pending.is_some() {"Баталгаажуулах"} else if idle {"Бэлэн"} else {"Ажиллаж байна"}).color(MUTE));
                });
            });
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui| {
                let title = if self.mic.is_some() { "Микрофон унтраах · F8" } else { "Ярих · F8" };
                if ui.add(action(title)).clicked() { self.toggle_mic(ctx); }
                if ui.checkbox(&mut self.wake_only, "«Рэйни» гэж дуудах").changed() {
                    self.awake_until = None;
                    self.pending = None;
                    self.deadline = None;
                }
                if ui.checkbox(&mut self.direct, "Шууд горим").changed() { self.reset_prompt(); }
                let status = if self.paused { "Түр зогссон · Микрофон асаалттай" } else { self.mic_status.as_str() };
                ui.label(RichText::new(status).color(MUTE));
            });
            if self.mic.is_some() {
                ui.add(egui::ProgressBar::new(self.level).desired_height(6.).fill(BLUE));
                ui.label(RichText::new(&self.device).size(12.).color(MUTE));
            }
            if self.mic_test {
                ui.add_space(15.);
                ui.heading("Микрофон шалгах");
                ui.label("«Тооны машинаа нээ» гэж хэлээд түр завсарлаарай. Энэ горимд команд гүйцэтгэхгүй.");
                ui.add_space(10.);
                ui.label(RichText::new(if self.transcript.is_empty() { "Таньсан өгүүлбэр энд гарна." } else { &self.transcript }).size(19.).color(BLUE));
                if !self.transcript.is_empty() {
                    let recognized = intent::parse(&self.transcript, false);
                    ui.label(format!("Танигдсан үйлдэл · {}", recognized.label()));
                }
                return;
            }
            if self.deadline.is_some() {
                ui.label(RichText::new("«Тийм гүйцэтгэ» эсвэл «Цуцал» гэж хэлнэ үү · 30 сек").color(BLUE));
            }
            ui.add_space(8.);
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal(|ui| {
                    let path = self.folder.clone().unwrap_or_else(directory);
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    if self.folder.is_some() && ui.small_button("Буцаах").clicked() {
                        self.folder = None;
                        self.pending = None;
                        self.message.clear();
                    }
                    ui.label(RichText::new(format!("{}   ·   Хавтас чирж солино",name.chars().take(24).collect::<String>())).color(MUTE)).on_hover_text(path.display().to_string());
                });
                ui.add_space(6.);
                let mut submit = false;
                egui::Frame::new().fill(Color32::WHITE).corner_radius(15).inner_margin(9)
                    .stroke(Stroke::new(1.,Color32::from_rgb(212,223,248))).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let edit = ui.add_sized([ui.available_width()-108.,40.],
                            TextEdit::singleline(&mut self.input).frame(false).font(FontId::proportional(18.))
                            .hint_text("Юу хийх вэ?").char_limit(600));
                        if self.focus { edit.request_focus(); self.focus = false; }
                        if edit.changed() { self.pending = None; self.message.clear(); }
                        submit = ui.add(action("Шалгах")).clicked() ||
                            (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
                    });
                });
                ui.add_space(10.);
                ui.horizontal_wrapped(|ui| {
                    for (name,cmd) in [("Excel хайх","Excel файлуудыг харуул"),("Нэгтгэх","Excel файлуудыг нэгтгэ"),("PDF","PDF харуул"),("Зураг","Зургууд харуул"),("Хавтас","Хавтсаа нээ")] {
                        if ui.add(Button::new(RichText::new(name).color(BLUE)).fill(Color32::from_rgb(228,235,255))
                            .stroke(Stroke::NONE).corner_radius(12).min_size(vec2(85.,29.))).clicked() {
                            self.input = cmd.into();
                            submit = true;
                        }
                    }
                });
                if submit && !self.input.trim().is_empty() {
                    let text = self.input.clone();
                    if dictation::payload(&text).is_none() { self.previous.clone_from(&text); } else { self.previous.clear(); }
                    let dir = self.folder.clone().unwrap_or_else(directory);
                    self.run(ctx, move || prepare(text, dir));
                }
                ui.add_space(14.);
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        if ui.add(action("Гүйцэтгэх")).clicked() {
                            if let Some(plan) = self.pending.take() { self.run(ctx, move || execute(plan)); }
                        }
                        if ui.button("Цуцлах").clicked() { self.pending = None; self.message.clear(); self.focus = true; }
                    });
                }
            });
            ScrollArea::vertical().show(ui, |ui| {
                if self.message.is_empty() {
                    ui.label(RichText::new("Enter   Шалгах       Esc   Цэвэрлэх      Ctrl + ↑   Өмнөх").color(MUTE));
                } else { ui.label(RichText::new(&self.message).size(15.)); }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args_os().any(|a| a == "--check-model") {
        std::process::exit(if voice::check_model().is_ok() { 0 } else { 1 });
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([630.,540.]).with_min_inner_size([470.,470.]),
        ..Default::default()
    };
    eframe::run_native("Rainydive · 0.11 Beta 2", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(Visuals::light());
        if let Some(bytes) = std::env::var_os("SystemRoot")
            .and_then(|root| std::fs::read(PathBuf::from(root).join("Fonts/segoeui.ttf")).ok()) {
            let mut fonts = FontDefinitions::default();
            fonts.font_data.insert("Segoe".into(), FontData::from_owned(bytes).into());
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0,"Segoe".into());
            cc.egui_ctx.set_fonts(fonts);
        }
        let mut app = Dive { focus:true, ..Default::default() };
        app.mic_test = std::env::args_os().any(|arg| arg == "--mic-test");
        app.direct = std::env::args_os().any(|arg| arg == "--hands-free");
        app.wake_only = std::env::args_os().any(|arg| arg == "--wake");
        if app.mic_test || app.direct || app.wake_only || std::env::args_os().any(|arg| arg == "--voice") {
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
