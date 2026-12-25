use super::*;

pub fn base() -> Vec2 { vec2(546.,592.) }
const NIGHT: Color32 = Color32::from_rgb(11,19,43);
const ICE: Color32 = Color32::from_rgb(245,248,253);
const AQUA: Color32 = Color32::from_rgb(0,184,255);

#[derive(Default)]
pub struct Design {
    draft_visual:bool, draft_agent:bool, pub escape:Option<Instant>, pub silent:bool, pub muted:bool, pub bold: bool, pub compact: bool,
    pub page: usize,
    pub levels: [f32; 15],
    pub history: Vec<String>,
    pub remember: bool,
    pub error: bool,
    pub started: Option<Instant>,
    size: Option<Vec2>,
    configured:bool,draft:cloud::Settings,
    search:String, ids:Vec<String>, fetching:Option<Receiver<std::result::Result<Vec<String>,String>>>, check:Option<Receiver<String>>,status:String,
    icon:Option<TextureHandle>,wide:bool, alias:String,
}

pub fn icon() -> IconData {
    let rgba=crate::brand::pixels();
    IconData { rgba, width:64, height:64 }
}

fn shorten(text:&str, max:usize) -> String {
    let mut iter=text.lines().next().unwrap_or("").chars();
    let mut shown:String=iter.by_ref().take(max).collect();
    if iter.next().is_some(){shown.push('…');}
    shown
}

impl Dive {
    pub fn compact(&mut self, ctx:&Context, on:bool) {
        if self.design.compact == on || self.mic_test { return; }
        if on { self.design.size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size())); }
        self.design.compact = on;
        self.design.page = 0;
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(if on { vec2(530.,166.) } else { vec2(500.,480.) }));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(if on { vec2(530.,166.) } else { self.design.size.unwrap_or_else(base) }));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(!on));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }));
        ctx.request_repaint();
    }

    fn symbol(ui:&mut Ui,c:Pos2,kind:u8,color:Color32) {
        let p=ui.painter();
        let s=Stroke::new(2.5,color);
        match kind {
            0=>for x in [-6.,6.] { p.rect_filled(Rect::from_center_size(c+vec2(x,0.),vec2(6.,21.)),3,color); },
            1=>{
                p.circle_stroke(c,5.,s);
                let pts:Vec<_>=(0..=48).map(|k|{
                    let a=k as f32*std::f32::consts::TAU/48.;
                    c+vec2(a.cos(),a.sin())*if matches!(k%6,1..=3){15.}else{12.}
                }).collect();
                p.add(Shape::line(pts,s));
            }
            2=>{
                p.rect_stroke(Rect::from_center_size(c-vec2(0.,4.),vec2(13.,23.)),7,s,StrokeKind::Middle);
                p.add(Shape::line((0..=32).map(|i|{let a=i as f32*std::f32::consts::PI/32.;c+vec2(13.*a.cos(),13.*a.sin()-1.)}).collect(),s));
                p.line_segment([c+vec2(0.,12.),c+vec2(0.,18.)],s);
                p.line_segment([c+vec2(-6.,18.),c+vec2(6.,18.)],s);
            }
            _=>{p.add(Shape::convex_polygon(vec![c+vec2(-7.,-11.),c+vec2(11.,0.),c+vec2(-7.,11.)],color,Stroke::NONE));}
        }
    }

    fn network(&mut self,ui:&mut Ui,ctx:&Context){
        ui.heading("Удирдлага");
        ui.checkbox(&mut self.direct,"Энгийн үйлдэл болон «Бич…» командыг шууд гүйцэтгэх");
        ui.checkbox(&mut self.design.draft_agent,"OpenDive · Цонхны товч, цэсийг уншиж олон алхмаар ажиллах");
        ui.small("Идэвхжүүлбэл танигдаагүй даалгаварт цонхны гарчиг, програм болон харагдах удирдлагын нэрсийг OpenAI руу илгээнэ. Алхам бүр API төлбөртэй байж болно. Нууц мэдээлэлтэй цонхоо хаана уу.");
        if self.design.draft_agent{
            ui.checkbox(&mut self.design.draft_visual,"Харааны горим · Идэвхтэй цонхны зураг ашиглах");
            ui.small("Сонговол алхам бүрд идэвхтэй цонхны зургийг OpenAI руу илгээнэ. Цонх солигдоход дараагийн цонх ч орно. Эмзэг мэдээлэлтэй цонхыг урьдчилж хаана уу.");
        }
        ui.separator();
        if self.design.error && self.mic_status.contains("OpenAI"){ui.colored_label(Color32::from_rgb(200,70,65),&self.mic_status);}
        ui.add_space(6.);
        let draft=&mut self.design.draft;
        if !self.design.configured {draft.audio=3;draft.brain=2;self.design.configured=true;}
        if let Some(rx)=&self.design.fetching {
            ctx.request_repaint_after(Duration::from_millis(150));
            if let Ok(result)=rx.try_recv(){
                self.design.fetching=None;
                match result{
                    Ok(ids)=>{self.design.status=format!("{} загвар олдлоо",ids.len());self.design.ids=ids;}
                    Err(e)=>self.design.status=e,
                }
            }
        }
        if self.design.draft_agent{
            ui.horizontal(|ui|{
                ui.label("Алхам · 0 бол тогтмол хязгааргүй");
                ui.add(DragValue::new(&mut draft.limit).range(0..=10000));
            });
            ui.small("Давталтад орвол зогсоно. Зогсоохдоо улаан товч эсвэл «Цуцал» ашиглана уу.");
        }
        ui.strong("Яриа таних");
        ui.horizontal_wrapped(|ui|{for(i,name) in cloud::AUDIO.iter().enumerate(){ui.selectable_value(&mut draft.audio,i,*name);}});
        ui.strong("Команд ойлгох");
        ui.horizontal_wrapped(|ui|{for(i,name)in cloud::BRAIN.iter().enumerate(){ui.selectable_value(&mut draft.brain,i,*name);}});
        for i in 0..4{
            if !draft.needs(i){continue}
            ui.separator();
            ui.strong(["Gemini","OpenAI","Claude","Google Cloud · EU"][i]);
            if i==1{
                ui.label("OpenAI API түлхүүр");
                if ui.add(TextEdit::singleline(&mut draft.keys[1]).password(true).desired_width(f32::INFINITY)).changed(){
                    self.design.search.clear();self.design.ids.clear();self.design.fetching=None;self.design.status.clear();
                }
                if ui.add_enabled(!draft.keys[1].trim().is_empty()&&self.design.fetching.is_none(),Button::new("Бүх загварыг татах")).clicked(){
                    let key=draft.keys[1].clone();
                    let (tx,rx)=mpsc::channel();
                    self.design.fetching=Some(rx);
                    self.design.status="Жагсаалт татаж байна…".into();
                    std::thread::spawn(move||{let _=tx.send(cloud::catalog(&key).map_err(|e|e.to_string()));});
                }
                if !self.design.ids.is_empty(){
                    catalog_panel(ui,&self.design.ids,&mut self.design.search,draft);
                }
                if draft.brain==2 && specialized(&draft.models[1]){
                    ui.colored_label(Color32::from_rgb(212,118,28),"Энэ загвар тусгай зориулалттай. Команд тайлбарлах Responses API-д тохирохгүй байж болно.");
                }
                ui.small("Ярианд gpt-transcribe, богино командын текстэд GPT-6 Luna санал болгоно. Төслийн эрхээс хамаарч загвараа солино.");
                if draft.audio==3{picker(ui,"Монгол яриа · Transcriptions",&mut draft.stt,&self.design.ids,true);}
                if draft.brain==2{picker(ui,"Команд · Responses",&mut draft.models[1],&self.design.ids,false);}
                continue;
            }
            ui.label(if i==3{"Төслийн ID"}else{"Загвар"});
            ui.add(TextEdit::singleline(if i==3{&mut draft.project}else{&mut draft.models[i]}).desired_width(f32::INFINITY));
            ui.label(if i==3{"OAuth 2.0 access token"}else{"API түлхүүр"});
            ui.add(TextEdit::singleline(&mut draft.keys[i]).password(true).desired_width(f32::INFINITY));
        }
        ui.add_space(6.);
        if draft.audio!=0 {ui.label("Микрофон асаалттай үед илэрсэн яриаг сонгосон үйлчилгээ рүү илгээнэ. «Рэйни» шүүлт дараа нь ажиллана.");}
        if draft.brain!=0 {ui.label("Танигдаагүй командын текстийг AI-д илгээнэ. Санал болгосон үйлдлийг батлуулна.");}
        ui.label("Түлхүүр зөвхөн энэ удаа хадгалагдана. Үйлчилгээ төлбөртэй байж болно.");
        ui.small("Шалгах үед чимээгүй аудио эсвэл жишээ команд илгээнэ.");
        let mut apply=false;
        if let Some(rx)=&self.design.check {
            ctx.request_repaint_after(Duration::from_millis(200));
            if let Ok(t)=rx.try_recv(){self.design.status=t;self.design.check=None;}
        }
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(draft.active()&&self.design.check.is_none(),Button::new("Холболт шалгах")).clicked(){
                let cfg=draft.clone();
                let (tx,rx)=mpsc::channel();
                self.design.check=Some(rx);
                self.design.status="Шалгаж байна…".into();
                std::thread::spawn(move||{let _=tx.send(match cfg.check(){Ok(())=>"Холболт амжилттай".into(),Err(e)=>e.to_string()});});
            }
            if ui.add(action(if self.design.draft_agent{"OpenDive идэвхжүүлэх"}else{"Хэрэглэх"})).clicked(){apply=true;}
            if ui.button("Салгах").clicked(){*draft=Default::default();self.design.draft_agent=false;self.design.ids.clear();self.design.fetching=None;apply=true;}
        });
        if apply{
            if self.design.draft_agent && draft.brain!=2{self.design.status="OpenDive ашиглахдаа OpenAI командын загвар сонгоно уу.".into();return;}
            match draft.validate(){
                Ok(())=>{
                    self.visual=self.design.draft_agent && self.design.draft_visual;self.agent=self.design.draft_agent;self.online=draft.clone();self.design.muted=false;
                    self.design.status="Сонголтыг идэвхжүүллээ".into();
                    self.design.check=None;
                    if self.mic.is_some(){self.mic=None;self.enrolling=false;self.reset_prompt();}
                    if self.online.active() {self.message.clear();self.design.error=false;self.design.page=0;self.mic_status="F8 · Микрофон асаах".into();self.compact(ctx,true);}
                }
                Err(e)=>self.design.status=e.to_string()
            }
        }
        ui.label(&self.design.status);
    }
    fn header(&mut self,ui:&mut Ui,ctx:&Context,ink:Color32){
        let tex=self.design.icon.get_or_insert_with(||ctx.load_texture("drop",ColorImage::from_rgba_unmultiplied([64,64],&crate::brand::pixels()),Default::default())).id();
        ui.horizontal(|ui|{
            ui.image((tex,Vec2::splat(31.)));
            ui.label(RichText::new("RAINYDIVE").strong().size(20.).color(ink));
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if !self.mic_test && !self.enrolling && ui.button("Хөвүүлэх").clicked(){self.compact(ctx,true);}
                let name=if self.online.audio!=0{cloud::AUDIO[self.online.audio]}else if self.online.brain!=0{cloud::BRAIN[self.online.brain]}else{"OpenAI тохируулах"};
                if !self.enrolling && ui.selectable_label(self.online.active(),name).clicked()&&self.pending.is_none(){self.design.page=9;}
                let (dot,_)=ui.allocate_exact_size(vec2(9.,10.),Sense::hover());
                ui.painter().circle_filled(dot.center(),4.,if self.online.active(){BLUE}else{Color32::from_rgb(13,178,125)});
            });
        });
        ui.add_space(6.);
        ui.separator();
        ui.add_space(5.);
    }
    fn chime(&self){
        #[cfg(windows)]
        if !self.design.silent {
            #[link(name="user32")]
            extern "system" {fn MessageBeep(kind:u32)->i32;}
            unsafe { MessageBeep(0x40); }
        }
    }

    fn console(&mut self,ui:&mut Ui,ctx:&Context){
        let c=ui.available_rect_before_wrap().center();
        let w=(ui.available_width()-14.).clamp(320.,680.);
        let shell=Rect::from_center_size(c,vec2(w,134.));
        let p=ui.painter().clone();
        let dark=ui.visuals().dark_mode;
        let ink=if dark{Color32::WHITE}else{Color32::from_rgb(26,30,38)};
        let dim=if dark{Color32::from_gray(182)}else{Color32::from_gray(99)};
        let fill=if dark{Color32::from_gray(35)}else{Color32::WHITE};
        let soft=if dark{Color32::from_gray(52)}else{Color32::from_gray(245)};
        let busy=self.worker.is_some();
        let pending=self.pending.is_some();
        let live=self.mic.is_some()&&!self.paused;
        for i in (1..=6).rev(){p.rect_filled(shell.expand(i as f32).translate(vec2(0.,2.)),32,Color32::from_black_alpha(5));}
        p.rect_filled(shell,26,fill);
        p.rect_stroke(shell,26,Stroke::new(1.,Color32::from_black_alpha(19)),StrokeKind::Inside);
        let at=|x:f32,y:f32|shell.min+vec2(x,y);
        let hit=|id:&str,center:Pos2,size:Vec2|ui.interact(Rect::from_center_size(center,size),ui.id().with(id),Sense::click());
        let drag=ui.interact(Rect::from_min_max(at(8.,1.),at(w-248.,38.)),ui.id().with("drag"),Sense::click_and_drag());
        if drag.drag_started(){ctx.send_viewport_cmd(ViewportCommand::StartDrag);}
        let accent=if pending{Color32::from_rgb(225,126,20)}else if live{Color32::from_rgb(0,164,123)}else{BLUE};
        p.circle_filled(at(23.,22.),4.,accent);
        let state=if pending{"Батлах шаардлагатай"}else if busy{"Ажиллаж байна…"}else if live{"Сонсож байна"}else{"RAINYDIVE"};
        p.text(at(36.,22.),Align2::LEFT_CENTER,state,FontId::proportional(14.),ink);
        let mode=if self.visual{"OpenDive · Зураг"}else if self.agent&&self.online.brain==2{"OpenDive · Цэс"}else{"OpenDive асаах"};
        if !busy && !pending && hit("choose-mode",at(w-167.,22.),vec2(144.,32.)).on_hover_text("OpenDive тохируулах").clicked(){
            self.design.draft_agent=true;
            self.design.draft.brain=2;
            self.compact(ctx,false);self.design.page=9;
        }
        if w>420.{p.text(at(w-101.,22.),Align2::RIGHT_CENTER,mode,FontId::proportional(13.),BLUE);}
        let settings=hit("settings",at(w-68.,22.),vec2(36.,30.)).on_hover_text("Тохиргоо");
        for dx in [-6.,0.,6.]{p.circle_filled(at(w-68.+dx,22.),1.7,dim);}
        let hide=hit("hide",at(w-27.,22.),vec2(32.,28.)).on_hover_text("Хураах");
        p.line_segment([at(w-33.,22.),at(w-21.,22.)],Stroke::new(1.6,dim));
        if hide.clicked(){ctx.send_viewport_cmd(ViewportCommand::Minimized(true));}
        if settings.clicked()&&!busy&&!pending{self.compact(ctx,false);self.design.page=9;}
        #[cfg(windows)]
        if let Some(q)=&self.question{
            let question=q.0.clone();
            let mut yes=false;
            let mut no=false;
            ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(at(16.,38.),at(w-16.,129.))),|ui|{
                ScrollArea::vertical().max_height(44.).show(ui,|ui|{ui.label(&question);});
                ui.horizontal(|ui|{
                    yes=ui.button("Тийм, гүйцэтгэ").clicked();
                    no=ui.button("Цуцлах").clicked();
                    ui.small("30 секунд · Дуугаар баталж болно");
                });
            });
            if yes||no{if let Some(q)=self.question.take(){let _=q.1.send(yes);}}
            return;
        }
        let detail:&str=if self.design.error && self.mic_status.contains("OpenAI"){&self.mic_status}
            else if !self.message.is_empty(){&self.message}else if !self.transcript.is_empty(){&self.transcript}
            else if !self.online.active(){"OpenDive асаах дээр дарж загвараа сонгоно уу."}else{"Зорилгоо хэлнэ үү эсвэл доор бичнэ үү"};
        let info=hit("detail",at(w/2.,53.),vec2(w-30.,26.)).on_hover_text(detail);
        p.text(at(19.,53.),Align2::LEFT_CENTER,shorten(&detail.replace('\n'," · "),((w-42.)/9.) as usize),FontId::proportional(14.),if self.design.error{Color32::from_rgb(209,60,55)}else{dim});
        if info.clicked()&&!pending&&!busy{self.compact(ctx,false);self.design.page=3;}
        let mic=at(w-91.,98.);
        let mic_hit=hit("mic",mic,Vec2::splat(44.)).on_hover_text("Микрофон · F8");
        let go=at(w-38.,98.);
        let go_hit=hit("go",go,Vec2::splat(46.)).on_hover_text(if busy{"Зогсоох"}else{"Илгээх"});
        p.circle_filled(mic,22.,if live{Color32::from_rgb(0,154,243)}else{soft});
        if live{
            for i in -4i32..=4{
                let k=i.unsigned_abs() as usize;
                let h=(3.+self.design.levels[k].sqrt()*11.)*(1.-k as f32*0.12);
                let a=mic+vec2(i as f32*3.5,0.);
                p.line_segment([a-vec2(0.,h),a+vec2(0.,h)],Stroke::new(2.,Color32::WHITE));
            }
        }else{
            let s=Stroke::new(1.8,ink);
            p.rect_stroke(Rect::from_center_size(mic-vec2(0.,3.),vec2(8.,14.)),4,s,StrokeKind::Middle);
            p.add(Shape::line((0..=24).map(|j|{let a=j as f32*std::f32::consts::PI/24.;mic+vec2(8.*a.cos(),8.*a.sin())}).collect(),s));
            p.line_segment([mic+vec2(0.,8.),mic+vec2(0.,11.)],s);
        }
        if mic_hit.clicked()&&!pending{
            if self.online.audio==0{self.design.draft_agent=true;self.design.draft.brain=2;self.design.draft.audio=3;}
            self.toggle_mic(ctx);
        }
        p.circle_filled(go,22.,if busy{Color32::from_rgb(220,57,57)}else{Color32::from_gray(22)});
        if busy{
            p.rect_filled(Rect::from_center_size(go,Vec2::splat(14.)),3,Color32::WHITE);
            if go_hit.clicked(){self.abort_agent();self.message="Зогсоож байна…".into();}
        }else{p.arrow(go+vec2(0.,9.),vec2(0.,-18.),Stroke::new(2.,Color32::WHITE));}
        let rect=Rect::from_min_max(at(14.,76.),at(w-123.,120.));
        p.rect_filled(rect,22,soft);
        let edit=ui.put(rect.shrink2(vec2(14.,10.)),TextEdit::singleline(&mut self.input).text_color(ink).frame(false).font(FontId::proportional(16.)).hint_text("Юу хийлгэх вэ?").char_limit(600));
        if !busy && !pending && (go_hit.clicked() || (edit.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter)))){
            let text=self.input.trim().to_owned();
            if !text.is_empty(){self.input.clear();self.dispatch(ctx,text,false);}
            else if self.online.brain==0{self.design.draft_agent=true;self.compact(ctx,false);self.design.page=9;}
        }
    }

    fn wave(&self, ui:&mut Ui, small:bool) {
        let live = self.mic.is_some() && !self.paused;
        let width = if small { 74. } else { ui.available_width().min(394.) };
        let height = if small { 32. } else { 100. };
        let (r,_) = ui.allocate_exact_size(vec2(width,height),Sense::hover());
        let half:i32 = if small {5} else {14};
        let step = width / (2*half+1) as f32;
        let t = ui.input(|i| i.time as f32);
        if !small {
            let p = ui.painter();
            for j in 0..14 {
                let k=j as f32/13.;
                let points:Vec<_>=(0..=96).map(|i|{
                    let u=i as f32/96.;
                    let taper=(u*std::f32::consts::PI).sin();
                    let y=(u*9.+2.8*k).sin()*taper*(13.+self.level*18.)+(k-0.5)*22.*taper;
                    pos2(r.left()+u*r.width(),r.center().y+y)
                }).collect();
                p.add(Shape::line(points,Stroke::new(1.,Color32::from_rgba_unmultiplied(35,163,255,32))));
            }
        }
        for n in -half..=half {
            let k = n.unsigned_abs() as usize;
            let edge = k as f32 / (half+1) as f32;
            let volume = if live { self.design.levels[k] } else { 0. };
            let scale = if self.worker.is_some() { 0.42+0.26*(t*6.-n as f32*0.6).sin() }
                else if live { 0.12 + volume.sqrt()*0.88 } else { 0.04 };
            let len = (height-6.)*(1.-edge*0.82)*scale;
            let c = r.center()+vec2(n as f32*step,0.);
            let accent = if !live { Color32::from_rgb(139,155,183) }
                else if small || ui.visuals().dark_mode { AQUA }
                else { Color32::from_rgb(23,(70.+edge*130.) as u8,255) };
            ui.painter().rect_filled(Rect::from_center_size(c,vec2(step*0.54,len.max(step*0.54))),6,accent.gamma_multiply(1.-edge*0.48));
        }
    }

    fn pause_voice(&mut self) {
        self.reset_prompt();
        if self.online.audio!=0{self.mic=None;self.message.clear();self.mic_status="Микрофон унтарсан".into();return}
        self.paused = !self.paused;
        self.message = if self.paused { "Микрофон асаалттай · «Рэйни үргэлжлүүл» гэж хэлнэ үү.".into() } else { String::new() };
    }

    fn mic_button(&mut self,ui:&mut Ui,ctx:&Context) {
        let (r,resp) = ui.allocate_exact_size(vec2(64.,64.),Sense::click());
        let c = r.center();
        let p = ui.painter();
        for i in 0..5 {
            p.circle_filled(c,32.+i as f32*1.3+self.level*2.,Color32::from_rgba_unmultiplied(42,124,255,16));
        }
        p.circle_filled(c,31.,if resp.hovered() { Color32::from_rgb(48,104,255) } else { BLUE });
        let s = Stroke::new(2.4,Color32::WHITE);
        p.rect_stroke(Rect::from_center_size(c-vec2(0.,4.),vec2(11.,19.)),6,s,StrokeKind::Middle);
        let arc:Vec<_>=(0..=24).map(|i| {
            let a = std::f32::consts::PI*i as f32/24.;
            c + vec2(11.*a.cos(),11.*a.sin()-1.)
        }).collect();
        p.add(Shape::line(arc,s));
        p.line_segment([c+vec2(0.,10.),c+vec2(0.,15.)],s);
        p.line_segment([c+vec2(-5.,15.),c+vec2(5.,15.)],s);
        if self.mic.is_none() { p.line_segment([c-vec2(14.,14.),c+vec2(14.,14.)],s); }
        if resp.on_hover_text("Микрофон асаах / унтраах · F8").clicked() { self.toggle_mic(ctx); }
    }

    fn input_panel(&mut self,ui:&mut Ui,ctx:&Context) {
        let old=self.selected_device.clone();
        let name=if old.is_empty() {"Windows үндсэн оролт"} else {old.as_str()};
        egui::ComboBox::from_id_salt("mic_source").width(ui.available_width().min(420.)).selected_text(name).show_ui(ui,|ui|{
            ui.selectable_value(&mut self.selected_device,String::new(),"Windows үндсэн оролт");
            for dev in &self.devices {ui.selectable_value(&mut self.selected_device,dev.clone(),dev);}
        });
        let changed=old!=self.selected_device;
        if changed {
            if let Some(file)=voice::choice_file() {
                if let Some(parent)=file.parent() {let _=std::fs::create_dir_all(parent);}
                if std::fs::write(file,&self.selected_device).is_err(){self.message="Сонголт хадгалагдсангүй.".into();}
            }
        }
        let mut reconnect=false;
        ui.horizontal_wrapped(|ui|{
            if ui.button("Жагсаалт шинэчлэх").clicked(){self.devices=voice::devices();}
            reconnect=ui.button("Дахин холбох").clicked();
            for (name,uri) in [("Дууны тохиргоо","ms-settings:sound"),("Зөвшөөрөл","ms-settings:privacy-microphone")] {
                if ui.button(name).clicked(){
                    if let Some(root)=std::env::var_os("SystemRoot"){
                        let _=std::process::Command::new(std::path::PathBuf::from(root).join("explorer.exe")).arg(uri).spawn();
                    }
                }
            }
        });
        if reconnect || (changed && self.mic.is_some()) {
            self.mic=None;
            self.transcript.clear();
            self.toggle_mic(ctx);
        }
        if self.mic.is_some() {
            let label=if !self.last_audio.is_some_and(|t| t.elapsed()<Duration::from_secs(2)) {
                "Оролтын өгөгдөл ирээгүй · Төхөөрөмжөө шалгана уу".to_string()
            } else if !self.last_sound.is_some_and(|t|t.elapsed()<Duration::from_secs(2)) {
                "Дохио 0 · Mute болон Input volume шалгана уу".to_string()
            } else {format!("Оролтын түвшин  {:.0} dBFS",20.*self.peak.max(0.000001).log10())};
            ui.add(egui::ProgressBar::new(self.level).text(label).desired_height(24.));
        } else {ui.label(&self.mic_status);}
    }
    pub fn render(&mut self,ctx:&Context) {
        if self.pending.is_some() || (self.design.compact && self.design.error) || (self.design.compact && self.message.contains("тодруулна")) {
            self.compact(ctx,false);
            if self.pending.is_some(){self.design.page=0;}
        }
        let compact=self.design.compact;
        let wide=!compact&&(self.design.page!=0||self.mic_test);
        if !compact && self.design.wide!=wide{
            self.design.wide=wide;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(if wide{vec2(880.,650.)}else{base()}));
        }
        let dark=ctx.style().visuals.dark_mode;
        let ink=if dark {Color32::WHITE} else {INK};
        let muted=if dark {Color32::from_rgb(174,194,226)} else {MUTE};
        let card=if dark {Color32::from_rgb(24,38,68)} else {Color32::WHITE};
        let accent=if dark {AQUA} else {BLUE};
        let bg=if compact {Color32::TRANSPARENT}else if dark {NIGHT} else {ICE};
        if self.worker.is_some() || self.deadline.is_some() {ctx.request_repaint_after(Duration::from_millis(100));}
        CentralPanel::default().frame(egui::Frame::new().fill(bg).inner_margin(if compact { 6 } else if self.design.page==0 && !self.mic_test && self.pending.is_none() { 12 } else { 20 })).show(ctx,|ui|{
            ui.visuals_mut().override_text_color=Some(ink);
            if !compact{self.header(ui,ctx,ink);}
            if compact || (self.design.page==0 && !self.mic_test && self.pending.is_none()) {
                self.console(ui,ctx);
                return;
            }
            ui.spacing_mut().item_spacing=vec2(8.,8.);
            ui.spacing_mut().button_padding=vec2(9.,7.);
            let tint=if dark {Color32::from_rgb(35,52,87)} else {Color32::from_rgb(227,236,255)};
            let border=if dark {Color32::from_rgb(43,63,97)} else {Color32::from_rgb(217,228,251)};
            {
                let widgets=&mut ui.visuals_mut().widgets;
                widgets.inactive.weak_bg_fill=tint;
                widgets.inactive.bg_stroke=Stroke::NONE;
                widgets.inactive.corner_radius=CornerRadius::same(10);
                widgets.hovered.weak_bg_fill=accent.gamma_multiply(0.23);
                widgets.hovered.corner_radius=CornerRadius::same(10);
                widgets.hovered.bg_stroke=Stroke::new(1.,accent);
                widgets.active.corner_radius=CornerRadius::same(10);
            }
            if self.design.page!=0 && self.pending.is_none(){
                let width=if ui.available_width()<620.{132.}else{182.};
                egui::SidePanel::left("navigation").resizable(false).exact_width(width)
                    .frame(egui::Frame::new().inner_margin(5)).show_inside(ui,|ui|{
                    for (id,label) in [(0,"Нүүр"),(1,"Яриа таних"),(9,"Үүлэн AI"),(6,"Миний хоолой"),(7,"Миний хэллэг"),(2,"Команд"),(8,"Нууцлал"),(5,"Тухай")]{
                        let chosen=self.design.page==id;
                        let color=if chosen{Color32::WHITE}else{ink};
                        let btn=Button::new(RichText::new(label).size(15.).color(color)).corner_radius(11)
                            .fill(if chosen{BLUE}else{Color32::TRANSPARENT});
                        if ui.add_sized([ui.available_width()-6.,39.],btn).clicked(){
                            if self.enrolling && id!=6{self.restart_voice(ctx,false);}
                            self.design.page=id;
                            self.design.error=false;
                        }
                    }
                    if width>150. && ui.available_height()>94.{
                        ui.with_layout(Layout::bottom_up(Align::Min),|ui|{
                            ui.small("90220101");ui.small("business@rainy.studio");ui.strong("RAINY STUDIO");
                        });
                    }
                });
            }
            ScrollArea::vertical().id_salt(self.design.page).show(ui,|ui|{
                ui.set_width(ui.available_width());
                if self.design.page!=0 && self.design.page!=4 {
                    ui.add_space(12.);
                    if self.design.page==5 {
                        egui::Frame::new().fill(card).corner_radius(20).inner_margin(24).show(ui,|ui|{
                            ui.set_width((ui.available_width()-8.).max(200.));
                            ui.vertical_centered(|ui|{
                                let (_,r)=ui.allocate_space(vec2(72.,72.));
                                ui.painter().rect_filled(r,18,BLUE);
                                Self::symbol(ui,r.center(),2,Color32::WHITE);
                                ui.add_space(10.);
                                ui.label(RichText::new("Rainydive").strong().size(32.));
                                ui.label(format!("Монгол дуут удирдлага  ·  {}",env!("CARGO_PKG_VERSION")));
                                ui.add_space(22.);
                                ui.label(RichText::new("RAINY STUDIO").color(accent).strong().size(18.));
                                ui.hyperlink_to("business@rainy.studio","mailto:business@rainy.studio");
                                ui.label("90220101");
                                ui.add_space(16.);
                                if ui.button("Тохиргоо руу буцах").clicked(){self.design.page=1;}
                            });
                        });
                        return;
                    }
                    if self.design.page==3 {
                        ui.heading("Үр дүн");
                        ui.label(&self.message);
                        return;
                    }
                    if self.design.page==9{
                        egui::Frame::new().fill(card).corner_radius(17).inner_margin(18).show(ui,|ui|{
                            ui.set_width(ui.available_width());
                            self.network(ui,ctx);
                        });
                        return
                    }
                    if self.design.page==1{
                        ui.heading("Яриа таних");
                        ui.label("Офлайн загваруудыг түр унтраасан. Таны файлууд хадгалагдсан.");
                        if ui.button("OpenAI болон бусад үйлчилгээ").clicked(){self.design.page=9;}
                        ui.heading("Микрофон");
                        self.input_panel(ui,ctx);
                        if !self.mic_test && ui.add(action("Микрофон шалгах")).clicked(){
                            self.mic_test=true;self.design.page=0;self.reset_prompt();self.transcript.clear();
                            if self.mic.is_none(){self.toggle_mic(ctx);}
                        }
                        return
                    }
                    if self.design.page==6{
                        ui.heading("Миний хоолой");
                        if self.enrolling{
                            ui.add_space(8.);
                            self.wave(ui,false);
                            ui.label(RichText::new("Өнөөдөр тэнгэр цэлмэг байна.").size(19.));
                            ui.label("Дараа нь хоёр өөр өгүүлбэр хэлээрэй.");
                        }
                            let path=crate::personal::file("speaker.json");
                            if path.exists(){
                                ui.label("Зөвхөн бүртгэлтэй хоолойг сонсоно. Энэ нь нэвтрэх хамгаалалт биш.");
                                if ui.button("Хоолойн профайл устгах").clicked() && std::fs::remove_file(path).is_ok(){self.restart_voice(ctx,false);}
                            }else if crate::personal::available("speaker.onnx") && !self.input_only{
                                ui.label("Гурван өөр өгүүлбэрийг тус бүр 3–5 секунд хэлнэ. Зөвхөн хоолойн тоон шинжийг энэ компьютерт хадгална.");
                                if self.enrolling {
                                    ui.colored_label(accent,&self.mic_status);
                                    if ui.button("Бүртгэл цуцлах").clicked(){self.restart_voice(ctx,false);}
                                }else if ui.button("Миний хоолойг бүртгэх").clicked(){self.restart_voice(ctx,true);}
                            }else{ui.label("Хоолой ялгахын тулд бүрэн суулгагч ашиглана уу.");}
                            ui.add_space(10.);
                        return
                    }
                    if self.design.page==7{
                            ui.heading("Миний хэллэг");
                            ui.label("Таньсан үг");
                            ui.horizontal_wrapped(|ui|{
                                ui.text_edit_singleline(&mut self.design.alias);
                                if ui.button("Сүүлийн хэллэг").clicked(){self.design.alias=self.transcript.clone();}
                            });
                            let mut map=crate::personal::phrases();
                            ui.strong(format!("Миний хэллэг  ·  {}",map.len()));
                            ui.label("Сүүлд таньсан хэллэгтээ үйлдэл онооно. Тохирох бүрд баталгаа асууна.");
                            if let Some(key)=crate::personal::key(if self.design.alias.is_empty(){&self.transcript}else{&self.design.alias}){
                                ui.label(format!("«{}»",key));
                                ui.horizontal_wrapped(|ui|{
                                    for target in crate::personal::TARGETS{
                                        if ui.selectable_label(map.get(&key).is_some_and(|s|s==target),target).clicked(){
                                            map.insert(key.clone(),target.into());
                                            if crate::personal::save("phrases.json",&serde_json::to_vec(&map).unwrap()).is_err(){self.message="Хэллэг хадгалагдсангүй".into();}
                                        }
                                    }
                                });
                            }
                            for (key,value) in &map{
                                ui.horizontal_wrapped(|ui|{
                                    ui.label(format!("{key} → {value}"));
                                    if ui.small_button("Мартах").clicked(){
                                        let mut copy=map.clone();copy.remove(key);
                                        let _=crate::personal::save("phrases.json",&serde_json::to_vec(&copy).unwrap());
                                    }
                                });
                            }
                        return
                    }
                    if self.design.page==8 {
                        ui.heading("Нууцлал ба тохиргоо");
                        ui.label("Микрофоныг F8 товчоор бүрэн унтраана.");
                        ui.horizontal_wrapped(|ui|{
                            for (name,pref) in [("Цайвар",ThemePreference::Light),("Бараан",ThemePreference::Dark),("Систем",ThemePreference::System)] {
                                if ui.selectable_label(ctx.options(|o|o.theme_preference)==pref,name).clicked(){ctx.set_theme(pref);}
                            }
                        });
                        ui.add_space(14.);
                        if !self.mic_test {
                            if ui.checkbox(&mut self.direct,"Шууд горим").changed(){self.reset_prompt();}
                            if ui.checkbox(&mut self.wake_only,"«Рэйни» гэж дуудсаны дараа сонсох").changed(){self.reset_prompt();}
                            if ui.checkbox(&mut self.design.remember,"Энэ удаагийн үйлдлийн түүх").changed(){self.design.history.clear();}
                        }
                        ui.add_space(14.);
                        ui.label(format!("Микрофон  ·  {}",self.device));
                        ui.label(if self.online.active(){"Үүлэн AI идэвхтэй. Аудио эсвэл текст сонгосон үйлчилгээ рүү илгээгдэнэ."}else{"Яриа танилт унтраалттай."});
                        ui.label(if std::env::var("RAINY_AI").as_deref()==Ok("1") {"Танигдаагүй командын текст localhost руу очиж болно."}else{"Localhost холболт идэвхгүй."});
                        ui.label(format!("Ажлын хавтас  ·  {}",self.folder.clone().unwrap_or_else(directory).display()));
                        ui.label("Хавтас чирж солино.");
                        if self.folder.is_some() && ui.button("Анхны хавтас").clicked(){self.folder=None;self.reset_prompt();}
                        ui.label(format!("Rainydive  ·  {}",env!("CARGO_PKG_VERSION")));
                    } else {
                        ui.heading("Даалгавар өгөх");
                        if ui.button("Команд бичих").clicked(){self.design.page=4;self.focus=true;}
                        ui.label(handsfree::HELP);
                        ui.add_space(15.);
                        ui.add_space(12.);
                        ui.heading("Үйлдлийн түүх");
                        if !self.design.remember {ui.label("Тохиргооноос идэвхжүүлнэ. Бичүүлсэн текстийг хадгалахгүй.");}
                        for line in self.design.history.iter().rev(){ui.label(line);}
                        if !self.design.history.is_empty() && ui.button("Түүх цэвэрлэх").clicked(){self.design.history.clear();}
                    }
                    return;
                }
                let pending=self.pending.is_some();
                let busy=self.worker.is_some();
                if pending || self.design.error {
                    ui.add_space(15.);
                    ui.heading(if pending {"Үйлдлээ батална уу"} else {"Үйлдэл тасалдлаа"});
                    if self.design.error && self.mic.is_none() {ui.label(&self.mic_status);}
                }
                if !pending && !self.design.error && !self.mic_test {
                egui::Frame::new().fill(card).stroke(Stroke::new(1.,border)).inner_margin(18).corner_radius(24).show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.horizontal(|ui|{
                    let active=self.mic.is_some();
                    let color=if pending||self.paused {Color32::from_rgb(226,149,29)}else if active{Color32::from_rgb(15,181,134)}else{muted};
                    let (dot,_)=ui.allocate_exact_size(vec2(12.,16.),Sense::hover());
                    ui.painter().circle_filled(dot.center(),4.,color);
                    ui.label(RichText::new(if self.mic_test {"ОРОЛТ ШАЛГАХ"} else if self.paused {"ТҮР ЗОГССОН"} else if self.wake_only {"РЭЙНИ"} else if self.direct {"ШУУД ГОРИМ"} else {"БАТАЛГААТАЙ ГОРИМ"}).size(12.).strong().color(muted));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        ui.label(RichText::new("МОНГОЛ  /  MN").size(12.).color(accent).strong());
                    });
                });
                ui.vertical_centered(|ui|{
                    ui.add_space(4.);
                    self.wave(ui,false);
                    let title=if pending {"Баталгаажуулах"} else if busy {"Ажиллаж байна"} else if self.paused {"Түр зогссон"} else if self.mic.is_none() {"Микрофон унтарсан"} else {self.mic_status.as_str()};
                    ui.label(RichText::new(title).strong().size(29.));
                    if self.mic.is_none() && !self.mic_status.is_empty(){ui.label(&self.mic_status);}
                    ui.label(RichText::new(if self.input_only {"Микрофондоо ярьж түвшинг шалгана уу"} else if self.transcript.is_empty() {"«Тооны машинаа нээ» гэж хэлээрэй"}else{self.transcript.as_str()}).size(18.).color(muted));
                    ui.add_space(8.);
                    ui.allocate_ui_with_layout(vec2(252.,68.),Layout::left_to_right(Align::Center),|ui|{
                        if ui.add_enabled(self.mic.is_some() && !self.mic_test,Button::new(if self.paused {"Үргэлжлүүл"}else{"Түр зогс"}).min_size(vec2(84.,34.))).clicked(){self.pause_voice();}
                        self.mic_button(ui,ctx);
                        if ui.add_sized([84.,34.],Button::new("Тохиргоо")).clicked(){self.design.page=1;}
                    });
                    ui.add_space(5.);
                    ui.label(RichText::new(if self.mic.is_none() {"F8  ·  Микрофон асаах"} else if self.paused {"Микрофон асаалттай"} else {self.device.as_str()}).color(muted).size(13.));
                });
                if self.mic.is_some() {
                    let (bar,_)=ui.allocate_exact_size(vec2(ui.available_width(),5.),Sense::hover());
                    ui.painter().rect_filled(bar,3,tint);
                    if self.level>0. {
                        ui.painter().rect_filled(Rect::from_min_size(bar.min,vec2(bar.width()*self.level,5.)),3,accent);
                    }
                }
                });
                ui.add_space(12.);
                }
                if pending {
                    let secs=self.deadline.map(|t|t.saturating_duration_since(Instant::now()).as_secs()+1).unwrap_or(0);
                    let prompt = if self.deadline.is_some(){ format!("Тийм гүйцэтгэ  /  Цуцал   ·   {secs} сек") } else {"Үйлдлээ батална уу".into()};
                    ui.label(RichText::new(prompt).color(accent).strong());
                    ui.horizontal(|ui|{
                        if ui.add(action("Батлах")).clicked(){if let Some(plan)=self.pending.take(){self.run(ctx,move||execute(plan));}}
                        if ui.button("Цуцлах").clicked(){self.reset_prompt();self.message.clear();}
                    });
                }
                if !self.message.is_empty(){
                    egui::Frame::new().fill(card).corner_radius(14).inner_margin(14).show(ui,|ui|{
                        ui.set_width(ui.available_width());
                        if busy {ui.spinner();}
                        ui.label(RichText::new(&self.message).size(15.).color(if self.design.error{Color32::from_rgb(235,82,73)}else{ink}));
                    });
                }
                if self.mic_test {
                    ui.label("Зөвхөн шалгалт · Команд биелэхгүй");
                    ui.label(&self.mic_status);
                    ui.label(RichText::new(&self.transcript).size(19.).color(accent));
                    if ui.add(action("Удирдлагад шилжих")).clicked(){
                        self.mic=None;
                        self.input_only=false;
                        self.mic_test=false;
                        self.direct=true;
                        self.transcript.clear();
                        self.input.clear();
                        self.message.clear();
                        self.toggle_mic(ctx);
                        return;
                    }
                    ui.horizontal_wrapped(|ui|{
                        ui.label(RichText::new("Микрофон шалгах").size(19.).strong());
                        if !self.input_only && self.mic.is_some(){
                            let ready=self.mic_status.starts_with("Сонсож") || self.mic_status.starts_with("Үг таниг") || self.mic_status.starts_with("Дохио");
                            if ui.add_enabled(ready,action("4 секунд ярих")).clicked() {
                                self.transcript.clear();
                                if let Some(m)=&self.mic {m.meter.record.store(true,std::sync::atomic::Ordering::Release);}
                            }
                        }
                    });
                    self.input_panel(ui,ctx);
                    if self.input_only {ui.label("Зөвхөн дууны түвшин шалгана. Яриа танихын тулд Test-Microphone.cmd нээнэ.");return;}
                    ui.label("Энэ горимд команд гүйцэтгэхгүй. Дууг файлд хадгалахгүй.");
                    if !self.transcript.is_empty(){ui.label(intent::parse(&self.transcript,false).label());}
                    return;
                }
                if !pending && !busy && !self.design.error {
                    ui.add_space(8.);
                    egui::Frame::new().fill(card).corner_radius(14).inner_margin(10).show(ui,|ui|{
                        ui.horizontal(|ui|{
                            let edit=ui.add_sized([ui.available_width()-108.,40.],TextEdit::singleline(&mut self.input).frame(false).font(FontId::proportional(17.)).hint_text("Командаа бичих…").char_limit(600));
                            if self.focus {edit.request_focus();self.focus=false;}
                            if ui.add(action("Шалгах")).clicked() || (edit.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter))) {
                                let text=self.input.trim().to_owned();
                                if !text.is_empty(){
                                    self.previous=if dictation::payload(&text).is_none(){text.clone()}else{String::new()};
                                    self.dispatch(ctx,text,false);
                                }
                            }
                        });
                    });
                    ui.add_space(8.);
                    ui.label(RichText::new("ХУРДАН СОНГОЛТ").size(12.).strong().color(muted));
                    ui.horizontal_wrapped(|ui|{
                        let width=((ui.available_width()-32.)/5.).floor().max(68.);
                        for (name,cmd) in [("Excel","Excel харуул"),("Нэгтгэх","Excel нэгтгэ"),("PDF","PDF харуул"),("Зураг","Зураг харуул"),("Хавтас","Хавтсаа нээ")]{
                            if ui.add(Button::new(RichText::new(name).color(accent)).fill(card).corner_radius(12).min_size(vec2(width,40.))).clicked(){
                                self.input=cmd.into();
                                let dir=self.folder.clone().unwrap_or_else(directory);
                                self.run(ctx,move||prepare(cmd.into(),dir));
                            }
                        }
                    });
                }
            });
        });
    }
}

#[test]
fn render_all_modes() {
    let ctx=Context::default();
    let mut app=Dive::default();
    for (page,compact,mic_test) in [(9,false,false),(5,false,false),(6,false,false),(7,false,false),(8,false,false),(0,false,false),(1,false,false),(2,false,false),(0,true,false),(0,false,true)] {
        app.design.page=page;
        app.design.compact=compact;
        app.mic_test=mic_test;
        let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,if compact{vec2(530.,166.)}else{base()})),..Default::default()};
        let output=ctx.run(input,|ctx|app.render(ctx));
        assert!(!output.shapes.is_empty());
    }
    assert_eq!(icon().rgba.len(),64*64*4);
}

fn picker(ui:&mut Ui,title:&str,current:&mut String,ids:&[String],audio:bool){
    ui.label(title);
    let defaults:&[&str]=if audio{&["gpt-transcribe","gpt-4o-mini-transcribe","gpt-4o-transcribe","whisper-1"]}else{&["gpt-6-luna","gpt-6.1-sol","gpt-6.1-terra","gpt-6-astra","gpt-6-sol","gpt-4.1-mini","gpt-4.1","gpt-4o-mini"]};
    egui::ComboBox::from_id_salt(title).width(ui.available_width()).selected_text(current.as_str()).show_ui(ui,|ui|{
        if ids.is_empty() || (audio && !ids.iter().any(|s|cloud::speech_model(s))){
            for &id in defaults{ui.selectable_value(current,id.to_owned(),id);}
        }else{
            if !audio{
                for &id in defaults.iter().filter(|id|id.starts_with("gpt-6")){
                    if ids.iter().any(|s|s==id){ui.selectable_value(current,id.to_owned(),id);}
                }
                ui.separator();
            }
            for preferred in [true,false]{
                for id in ids{
                    if !audio && id.starts_with("gpt-6") && defaults.contains(&id.as_str()){continue;}
                    if cloud::speech_model(id)!=audio {continue;}
                    let likely=if audio{id.contains("transcribe")||id.starts_with("whisper")}else{id.starts_with("gpt-")&&!id.contains("audio")&&!id.contains("transcribe")&&!id.contains("realtime")&&!id.contains("image")};
                    if likely==preferred{ui.selectable_value(current,id.clone(),id.as_str());}
                }
                if preferred{ui.separator();}
            }
        }
    });
    ui.add(TextEdit::singleline(current).id_salt(("edit",title)).desired_width(f32::INFINITY));
}

fn specialized(id:&str)->bool{
    ["image","sora","dall-e","embed","moderation","tts","audio","realtime","search-preview"].iter().any(|s|id.contains(*s))
}
fn matching<'a>(ids:&'a [String],query:&str)->Vec<&'a str>{
    let q=query.trim().to_ascii_lowercase();
    ids.iter().map(String::as_str).filter(|id|id.to_ascii_lowercase().contains(&q)).collect()
}
fn catalog_panel(ui:&mut Ui,ids:&[String],query:&mut String,draft:&mut cloud::Settings){
    ui.separator();
    ui.strong(format!("OpenAI · Бүх загвар ({})",ids.len()));
    ui.horizontal(|ui|{
        if ui.button("Бүгд").clicked(){query.clear();}
        ui.add(TextEdit::singleline(query).hint_text("Загварын ID хайх").desired_width(f32::INFINITY));
    });
    let rows=matching(ids,query);
    ui.small(format!("{} / {} · Сонгоод доорх Хэрэглэх товчийг дарна уу.",rows.len(),ids.len()));
    ScrollArea::vertical().id_salt("all-openai-models").max_height(145.).show(ui,|ui|{
        for id in rows{
            let speech=cloud::speech_model(id);
            let selected=if speech{draft.audio==3 && draft.stt==id}else{draft.brain==2 && draft.models[1]==id};
            let role=if speech{"Яриа"}else if specialized(id){"Тусгай"}else{"Текст"};
            if ui.selectable_label(selected,format!("{role}   ·   {id}")).clicked(){
                if speech{draft.audio=3;draft.stt=id.into();}
                else{draft.brain=2;draft.models[1]=id.into();}
            }
        }
    });
    ui.separator();
}
#[test]
fn catalog_shows_all_and_searches(){
    let ids:Vec<_>=(0..95).map(|i|format!("model-{i}")).collect();
    assert_eq!(matching(&ids,"").len(),95);
    assert_eq!(matching(&ids," MODEL-94 "),vec!["model-94"]);
    assert!(matching(&ids,"absent").is_empty());
    assert!(specialized("gpt-image-1"));
}
