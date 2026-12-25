use cpal::{traits::{DeviceTrait, HostTrait, StreamTrait}, SampleFormat, SizedSample};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, SyncSender}}, time::Duration};
use crate::recognizer::Recognizer;
use eframe::egui::Context;

pub enum Event { Device(String), Status(&'static str), Words(String), Late(String), Enrolled(Vec<f32>), Error(String) }
#[derive(Default)]
pub struct Meter {
    pub record: AtomicBool,
    peak: std::sync::atomic::AtomicU32,
    frames: std::sync::atomic::AtomicU32,
}
impl Meter {
    fn push(&self, peak:f32) {
        self.peak.fetch_max(peak.abs().min(1.).to_bits(),Ordering::Relaxed);
        self.frames.fetch_add(1,Ordering::Release);
    }
    pub fn read(&self) -> Option<f32> {
        if self.frames.swap(0, Ordering::Acquire) == 0 { return None; }
        Some(f32::from_bits(self.peak.swap(0,Ordering::Relaxed)))
    }
}
pub fn devices() -> Vec<String> {
    cpal::default_host().input_devices().map(|all| all.filter_map(|d|d.name().ok()).collect()).unwrap_or_default()
}
pub fn choice_file() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Rainydive").join("input.txt"))
}
pub struct Mic {
    pub meter: Arc<Meter>,
    pub events: Receiver<Event>,
    stop: Arc<AtomicBool>,
}
impl Drop for Mic {
    fn drop(&mut self) { self.stop.store(true, Ordering::Release); }
}

impl Mic {
    pub fn start(ctx: Context, selected: String, input_only: bool, enrolling:bool,online:crate::cloud::Settings) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let meter=Arc::new(Meter::default());
        let output=meter.clone();
        let (send, events) = mpsc::channel();
        std::thread::spawn(move || {
            let emit = |event| { let _ = send.send(event); ctx.request_repaint(); };
            if let Err(e) = listen(flag, &emit, selected, output, input_only,enrolling,online) { emit(Event::Error(e.to_string())); }
        });
        Self { events, stop, meter }
    }
}

// Keep the same channel through a callback, even on opposite-phase stereo.
fn strongest<T:Copy>(data:&[T], energy:&mut [f32], convert:fn(T)->f32, active:usize)->usize {
    if energy.len()==1 {return 0;}
    energy.fill(0.);
    for frame in data.chunks_exact(energy.len()) {
        for (e,x) in energy.iter_mut().zip(frame) {
            let v=convert(*x);
            if v.is_finite(){*e+=v*v;}
        }
    }
    let mut best=active;
    for i in 0..energy.len() {
        if energy[i]>energy[best] {best=i;}
    }
    if energy[best]>1.6*energy[active] {best} else {active}
}

// Remove DC and band-limit before decimation. Carry history across callbacks.
struct Front {
    taps:Vec<f32>, history:Vec<f32>, pos:usize, dc:f32, alpha:f32
}
impl Front {
    fn new(rate:u64)->Self {
        let mut taps=vec![1.];
        if rate>16000 {
            let half=(rate/1500).clamp(12,128) as i32;
            let f=7000./rate as f32;
            let pi=std::f32::consts::PI;
            taps=(-half..=half).map(|i|{
                let x=pi*i as f32;
                if i==0 {2.*f} else {(2.*f*x).sin()/x*(0.5+0.5*(x/half as f32).cos())}
            }).collect();
            let sum=taps.iter().sum::<f32>();
            for t in &mut taps {*t/=sum;}
        }
        Self{history:vec![0.;taps.len()],taps,pos:0,dc:0.,alpha:1.-(-314.16/rate as f32).exp()}
    }
    fn push(&mut self,v:f32){
        self.dc+=self.alpha*(v-self.dc);
        self.history[self.pos]=v-self.dc;
        self.pos=(self.pos+1)%self.history.len();
    }
    fn read(&self)->f32 {
        let (a,b)=self.history.split_at(self.pos);
        b.iter().chain(a).zip(&self.taps).map(|(x,t)|x*t).sum()
    }
}

fn capture<T: SizedSample + Copy + 'static>(dev: &cpal::Device, cfg: &cpal::StreamConfig,
    send: SyncSender<Vec<f32>>, convert: fn(T) -> f32, stop: Arc<AtomicBool>,
    failed: Arc<AtomicBool>, meter:Arc<Meter>) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = cfg.channels as usize;
    let mut energy=vec![0.;channels];
    let mut active=0;
    dev.build_input_stream(cfg, move |samples: &[T], _| {
        if stop.load(Ordering::Acquire) { return; }
        let mut peak = 0.0f32;
        active=strongest(samples,&mut energy,convert,active);
        let mono:Vec<f32> = samples.chunks_exact(channels).map(|frame| {
            let raw=convert(frame[active]);
            let sample=if raw.is_finite(){raw.clamp(-1.,1.)}else{0.};
            peak=peak.max(sample.abs());
            sample
        }).collect();
        meter.push(peak);
        let _ = send.try_send(mono);
    }, move |_| failed.store(true, Ordering::Release), None)
}

// Fixed 20 ms frames, 320 ms lookback, 700 ms trailing silence.
#[derive(Default)]
struct Gate { ambient: Vec<f32>, floor: f32, level: f32, audio: Vec<f32>, voiced: usize, quiet: usize }
impl Gate {
    fn feed(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let rms = (frame.iter().map(|x| x*x).sum::<f32>() / frame.len() as f32).sqrt();
        // Detect continuous ambient input even when the initial trigger is stuck.
        self.ambient.push(rms);
        if self.ambient.len()>40 { self.ambient.remove(0); }
        if self.ambient.len()==40 {
            let mut levels=[0f32;40];
            levels.copy_from_slice(&self.ambient);
            levels.sort_unstable_by(f32::total_cmp);
            if levels[5]>0.001 && levels[35]<levels[5]*1.65 {
                self.floor=levels[20].min(0.06);
                if self.voiced>0 && self.audio.len()<=40*320 {
                    self.voiced=0;
                    self.audio.clear();
                }
            }
        }
        self.audio.extend_from_slice(frame);
        self.level = rms;
        if self.voiced == 0 {
            self.floor += (rms.min(0.06) - self.floor) * 0.025;
        }
        let threshold = if self.voiced >= 3 {
            (self.floor * 1.75).clamp(0.0016,0.105)
        } else {
            (self.floor * 2.8).clamp(0.0028,0.14)
        };
        if rms > threshold { self.voiced += 1; self.quiet = 0; }
        else { self.quiet += 1; }
        if self.voiced == 0 && self.audio.len() > 5120 {
            self.audio.drain(..320);
        }
        if (self.voiced > 0 && self.quiet >= 35) || self.audio.len() >= 160_000 {
            let old = std::mem::take(self);
            self.floor = old.floor;
            self.ambient=old.ambient;
            if old.voiced >= 7 && old.quiet >= 35 { return Some(old.audio); }
        }
        None
    }
}

fn listen(stop: Arc<AtomicBool>, emit: &impl Fn(Event), selected:String, meter:Arc<Meter>, input_only:bool,enrolling:bool,online:crate::cloud::Settings) -> rainydive::Result<()> {
    let host=cpal::default_host();
    let device = if selected.is_empty() { host.default_input_device() }
        else { host.input_devices()?.find(|d| d.name().ok().as_ref()==Some(&selected)) }
        .ok_or("Микрофон олдсонгүй. Жагсаалтаа шинэчлээд сонгоно уу.")?;
    emit(Event::Device(device.name().unwrap_or_else(|_| "Windows microphone".into())));
    let supported = device.default_input_config()?;
    let cfg = supported.config();
    let rate = cfg.sample_rate.0 as u64;
    let (tx, rx) = mpsc::sync_channel(24);
    let failed = Arc::new(AtomicBool::new(false));
    let stream = match supported.sample_format() {
        SampleFormat::F32 => capture(&device,&cfg,tx,|v:f32| v,stop.clone(),failed.clone(),meter.clone()),
        SampleFormat::I16 => capture(&device,&cfg,tx,|v:i16| v as f32 / 32768.,stop.clone(),failed.clone(),meter.clone()),
        SampleFormat::U16 => capture(&device,&cfg,tx,|v:u16| v as f32 / 32768. - 1.,stop.clone(),failed.clone(),meter.clone()),
        SampleFormat::I32 => capture(&device,&cfg,tx,|v:i32| v as f32 / 2147483648.,stop.clone(),failed.clone(),meter.clone()),
        SampleFormat::F64 => capture(&device,&cfg,tx,|v:f64| v as f32,stop.clone(),failed.clone(),meter.clone()),
        _ => return Err("Микрофоны аудио формат дэмжигдэхгүй байна.".into()),
    }?;
    let mut gate = Gate::default();
    let mut manual:Option<Vec<f32>>=None;
    let mut frame = Vec::with_capacity(320);
    let mut front=Front::new(rate);
    let mut phase = 0u64;
    stream.play().map_err(|e|format!("Микрофон эхэлсэнгүй. Windows зөвшөөрлөө шалгана уу. {e}"))?;
    if input_only {
        emit(Event::Status("Оролт шалгаж байна"));
        while !stop.load(Ordering::Acquire) {
            if failed.load(Ordering::Acquire) { return Err("Микрофон салсан байна.".into()); }
            if let Err(mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_millis(100)) {
                return Err("Микрофон тасарлаа.".into());
            }
        }
        return Ok(());
    }
    let path = std::env::var_os("RAINY_WHISPER_MODEL").map(std::path::PathBuf::from)
        .unwrap_or(std::env::current_exe()?.with_file_name("rainy-mn.bin"));
    if online.audio==0 && !enrolling && crate::personal::model()=="native" && !path.is_file() { return Err("Загвар олдсонгүй. Install-Voice.ps1 ажиллуулна уу.".into()); }
    emit(Event::Status("Монгол ярианы загвар ачаалж байна…"));
    let mut profile=crate::personal::profile()?;
    let mut speaker=if enrolling||profile.is_some(){Some(Recognizer::open("speaker.onnx")?)}else{None};
    let mut vectors:Vec<Vec<f32>>=Vec::new();
    let mut engine=if online.audio==0 && !enrolling{Some(Recognizer::start()?)}else{None};
    if stop.load(Ordering::Acquire) { return Ok(()); }
    for _ in 0..24 { if rx.try_recv().is_err() {break;} }
    emit(Event::Status(if enrolling{"1/3 · Өгүүлбэр хэлнэ үү"}else{"Сонсож байна"}));
    while !stop.load(Ordering::Acquire) {
        if failed.load(Ordering::Acquire) { return Err("Микрофоны холболт тасарлаа.".into()); }
        let chunk = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(v) => v,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err("Микрофон салсан байна.".into()),
        };
        'chunk: for sample in chunk {
            front.push(sample);
            phase += 16000;
            while phase >= rate {
                phase -= rate;
                frame.push(front.read());
                if frame.len() < 320 { continue; }
                if meter.record.swap(false,Ordering::AcqRel) {
                    gate=Gate::default();
                    manual=Some(Vec::with_capacity(64000));
                    emit(Event::Status("4 секунд ярьж эхлээрэй"));
                }
                let clip = if let Some(buf)=manual.as_mut() {
                    buf.extend_from_slice(&frame);
                    if buf.len()>=64000 {
                        let captured=manual.take().unwrap();
                        if captured.iter().all(|v|v.abs()<0.00001) {
                            emit(Event::Status("Дохио алга · Оролтоо солино уу"));
                            None
                        } else { Some(captured) }
                    } else { None }
                } else {gate.feed(&frame)};
                frame.clear();
                if let Some(mut audio) = clip {

                    let maximum = audio.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
                    if maximum > 0.0 && maximum < 0.4 {
                        let gain = (0.4 / maximum).min(8.0);
                        for x in &mut audio { *x *= gain; }
                    }
                    if let Some(check)=speaker.as_mut(){
                        let energy=audio.chunks_exact(320).filter(|f|f.iter().map(|x|x*x).sum::<f32>()>0.004).count();
                        if energy < (if enrolling {45}else{12}){
                            emit(Event::Status("Арай урт хэлээрэй"));
                            continue;
                        }
                        let v:Vec<f32>=serde_json::from_str(&check.decode(&audio)?)?;
                        if !crate::personal::matches(&v,&v){return Err("Хоолой ялгах загвараа шалгана уу".into())}
                        if enrolling{
                            if vectors.iter().any(|u|!crate::personal::matches(u,&v)){
                                emit(Event::Status("Дахин ижил хүн ярина уу"));
                                continue;
                            }
                            vectors.push(v);
                            if vectors.len()<3{
                                emit(Event::Status(if vectors.len()==1{"2/3 · Өөр өгүүлбэр хэлнэ үү"}else{"3/3 · Сүүлийн өгүүлбэр"}));
                            }else{
                                let mut center=vectors[0].clone();
                                for u in &vectors[1..]{for (a,b) in center.iter_mut().zip(u){*a+=b;}}
                                let len=center.iter().map(|x|x*x).sum::<f32>().sqrt();
                                for a in &mut center{*a/=len;}
                                emit(Event::Enrolled(center));
                                return Ok(())
                            }
                            continue;
                        }
                        if !crate::personal::matches(profile.as_ref().unwrap(),&v){
                            emit(Event::Status("Хоолой таарсангүй"));
                            continue;
                        }
                        // Conservative session-only adaptation. Never update from a borderline match.
                        if energy>=55 {
                            if let Some(ref mut center)=profile {
                                let similarity=center.iter().zip(&v).map(|(a,b)|a*b).sum::<f32>();
                                if similarity>0.78 {
                                    for (a,b) in center.iter_mut().zip(&v){*a=0.97*(*a)+0.03*b;}
                                    let len=center.iter().map(|x|x*x).sum::<f32>().sqrt();
                                    for a in center{*a/=len;}
                                }
                            }
                        }
                    }
                    emit(Event::Status("Яриа таньж байна…"));
                    let begin=std::time::Instant::now();
                    if stop.load(Ordering::Acquire){return Ok(());}
                    let text=if online.audio!=0 {
                        match online.transcribe(&audio){
                            Ok(t)=>t,
                            Err(e)=>{
                                emit(Event::Error(format!("AI · {e}")));
                                return Ok(());
                            }
                        }
                    }else{match engine.as_mut().unwrap().decode(&audio) {
                        Ok(text)=>text,
                        Err(_) => {
                            crate::diagnostic("speech worker stopped");
                            emit(Event::Status("Ярианы хөдөлгүүрийг дахин асааж байна…"));
                            drop(engine);
                            engine=Some(Recognizer::start()?);
                            for _ in 0..24 {if rx.try_recv().is_err(){break;}}
                            emit(Event::Status("Дахин хэлнэ үү"));
                            break 'chunk;
                        }
                    }};
                    if stop.load(Ordering::Acquire){return Ok(());}
                    for _ in 0..24 { if rx.try_recv().is_err() {break;} }
                    if begin.elapsed()>Duration::from_secs(30) {
                        emit(Event::Late(text.trim().to_owned()));
                    } else if !text.trim().is_empty() {
                        emit(Event::Words(text.trim().to_owned()));
                        emit(Event::Status("Сонсож байна"));
                    } else {emit(Event::Status("Үг танигдсангүй · Дахин хэлнэ үү"));}
                    break 'chunk;
                }
            }
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
pub enum Speech { Off, Cancel, Confirm, Repeat, Command }
pub fn classify(s: &str) -> Speech {
    let lower = s.to_lowercase();
    match lower.trim_matches(|c:char| c.is_whitespace() || matches!(c,'.'|','|'!')) {
        "микрофон унтраа" | "микрофоноо унтраа" | "сонсохоо боль" => Speech::Off,
        "цуцал" | "боль" | "үгүй" | "зогс" | "цуцлах" => Speech::Cancel,
        "тийм гүйцэтгэ" | "баталж байна" | "тийм, гүйцэтгэ" => Speech::Confirm,
        "дахин давт" | "өмнөх команд" => Speech::Repeat,
        _ => Speech::Command,
    }
}

#[test]
fn voice_controls() {
    assert_eq!(classify("Тийм, гүйцэтгэ."), Speech::Confirm);
    assert_eq!(classify("Тийм гүйцэтгэ үү?"), Speech::Command);
    assert_eq!(classify("Баталж байна гэж хэлээгүй"), Speech::Command);
    assert_eq!(classify("Зогс!"), Speech::Cancel);
    assert_eq!(classify("Сонсохоо боль."), Speech::Off);
    let mut g = Gate::default();
    for _ in 0..100 { assert!(g.feed(&[0.;320]).is_none()); }
    for _ in 0..15 { assert!(g.feed(&[0.1;320]).is_none()); }
    for _ in 0..34 { assert!(g.feed(&[0.;320]).is_none()); }
    assert!(g.feed(&[0.;320]).is_some());
}

// Return the command after a whole wake word. Empty means wait for one phrase.
pub fn wake(text: &str) -> Option<String> {
    let original = text.trim();
    let separator = |c:char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | ':' | '-' | '—');
    let name = original.split(separator).next()?;
    if !matches!(name.to_lowercase().as_str(), "рэйни" | "рейни" | "рэйний" | "рэйни́" | "rainy" | "reini") {
        return None;
    }
    Some(original[name.len()..].trim_start_matches(separator).to_owned())
}

#[test]
fn wake_prefix() {
    assert_eq!(wake("Рэйни, цонхоо хураа."), Some("цонхоо хураа.".into()));
    assert_eq!(wake("Рэйни, Бич: Өглөө УБ."), Some("Бич: Өглөө УБ.".into()));
    assert_eq!(wake("Rainy!"), Some(String::new()));
    assert_eq!(wake("Рейни тооны машин нээ"), Some("тооны машин нээ".into()));
    assert_eq!(wake("Рэйнигийн команд"), None);
    assert_eq!(wake("би рэйни гэж хэлсэн"), None);
}

pub fn negative(text: &str) -> bool {
    text.to_lowercase().split(|c:char| !c.is_alphanumeric()).any(|word|
        matches!(word, "бүү" | "битгий" | "боль" | "цуцал" | "зогс" | "үгүй" | "хэрэггүй")
        || word.ends_with("гүй"))
}

#[test]
fn negative_confirmation() {
    assert!(negative("Үгүй, битгий дар!"));
    assert!(negative("Гүйцэтгэхгүй"));
    assert!(!negative("Тийм, гүйцэтгэ."));
}

// Release check loads the bundled model without opening an audio device.
pub fn check_model() -> rainydive::Result<()> {
    let mut engine=Recognizer::start()?;
    for _ in 0..2 {engine.decode(&vec![0.0f32;32000])?;}
    Ok(())
}

#[test]
fn soft_signal_after_quiet_room() {
    let mut gate = Gate::default();
    let mut manual:Option<Vec<f32>>=None;
    for _ in 0..70 { assert!(gate.feed(&[0.0005;320]).is_none()); }
    for _ in 0..20 { assert!(gate.feed(&[0.008;320]).is_none()); }
    for _ in 0..34 { assert!(gate.feed(&[0.;320]).is_none()); }
    assert!(gate.feed(&[0.;320]).is_some());
}

#[test]
fn meter_separates_missing_silent_and_quiet() {
    let m=Meter::default();
    assert_eq!(m.read(),None);
    m.push(0.0);
    assert_eq!(m.read(),Some(0.0));
    m.push(0.0001);
    m.push(0.00001);
    assert_eq!(m.read(),Some(0.0001));
    assert_eq!(m.read(),None);
}

#[test]
fn keep_soft_endings_and_lookback_across_idle_boundary(){
    let mut g=Gate::default();
    for _ in 0..71 {assert!(g.feed(&[0.0003;320]).is_none());}
    for _ in 0..7 {assert!(g.feed(&[0.0035;320]).is_none());}
    for _ in 0..15 {assert!(g.feed(&[0.002;320]).is_none());}
    for _ in 0..34 {assert!(g.feed(&[0.;320]).is_none());}
    assert_eq!(g.feed(&[0.;320]).unwrap().len(),(16+7+15+35)*320);
}

#[test]
fn input_conditioning(){
    assert_eq!(strongest(&[0.,0.8,0.1,-0.7],&mut [0.;2],|v:f32|v,0),1);
    for rate in [16000,44100,48000,96000] {
        let mut f=Front::new(rate);
        assert!((f.taps.iter().sum::<f32>()-1.).abs()<0.0001);
        if rate>16000 {
            let ripple:f32=f.taps.chunks(2).map(|x|x[0]-x.get(1).copied().unwrap_or_default()).sum();
            assert!(ripple.abs()<0.01);
        }
        for _ in 0..6000 {f.push(0.2);}
        assert!(f.read().abs()<0.0001);
    }
}

#[test]
fn continuous_fan_then_speech_then_fan(){
    let mut gate=Gate::default();
    for _ in 0..130 {assert!(gate.feed(&[0.009;320]).is_none());}
    for i in 0..22 {assert!(gate.feed(&[if i%2==0 {0.08}else{0.04};320]).is_none());}
    for _ in 0..34 {assert!(gate.feed(&[0.009;320]).is_none());}
    assert!(gate.feed(&[0.009;320]).is_some());
}
