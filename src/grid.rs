use rainydive::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Area { x:i32, y:i32, w:i32, h:i32 }

impl Area {
    fn cell(self, n:i32) -> Self {
        let col = (n-1)%3;
        let row = (n-1)/3;
        let left = self.w*col/3;
        let top = self.h*row/3;
        Self { x:self.x+left, y:self.y+top,
               w:self.w*(col+1)/3-left, h:self.h*(row+1)/3-top }
    }
    fn center(self) -> (i32,i32) { (self.x+self.w/2, self.y+self.h/2) }
}

#[derive(Debug, PartialEq)]
pub enum Choice { Start, Back, Move, Click(bool), Cells(Vec<i32>), Cancel }

pub fn parse(s:&str) -> Option<Choice> {
    let s = s.trim().trim_end_matches(['.','!']).to_lowercase();
    match s.as_str() {
        "дэлгэц хуваа" | "дэлгэцээ хуваа" | "тор харуул" | "тор" => Some(Choice::Start),
        "буц" | "буцах" | "нэг ухар" => Some(Choice::Back),
        "энд оч" | "заагч тавь" => Some(Choice::Move),
        "дар" | "энд дар" | "зүүн товч дар" => Some(Choice::Click(false)),
        "баруун товч дар" => Some(Choice::Click(true)),
        "тор хаа" | "цуцал" | "зогс" | "боль" | "үгүй" => Some(Choice::Cancel),
        _ => {
            let mut path = Vec::new();
            for word in s.split(|c:char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
                match word {
                    "нэг" => path.push(1), "хоёр" => path.push(2), "гурав" => path.push(3),
                    "дөрөв" => path.push(4), "тав" => path.push(5), "зургаа" => path.push(6),
                    "долоо" => path.push(7), "найм" => path.push(8), "ес" => path.push(9),
                    w if w.bytes().all(|b| (b'1'..=b'9').contains(&b)) =>
                        path.extend(w.bytes().map(|b| (b-b'0') as i32)),
                    _ => return None,
                }
            }
            (1..=6).contains(&path.len()).then_some(Choice::Cells(path))
        }
    }
}

pub struct Grid {
    levels: Vec<Area>,
    overlay: platform::Overlay,
}

impl Grid {
    pub fn start() -> Result<Self> {
        let root = platform::screen()?;
        Ok(Self { levels:vec![root], overlay:platform::Overlay::new(root)? })
    }
    pub fn navigate(&mut self, path:Option<Vec<i32>>) -> Result<()> {
        let mut next = self.levels.clone();
        if let Some(cells) = path {
            for n in cells {
                let parent = *next.last().unwrap();
                if parent.w < 3 || parent.h < 3 { break; }
                next.push(parent.cell(n));
            }
        } else if next.len()>1 { next.pop(); }
        let area = *next.last().unwrap();
        self.overlay = platform::Overlay::new(area)?;
        self.levels = next;
        Ok(())
    }
    pub fn place(self) -> Result<(i32,i32)> {
        let point = self.levels.last().unwrap().center();
        drop(self);
        platform::place(point)?;
        Ok(point)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*};
    use std::ptr::{null, null_mut};

    pub(super) fn screen() -> Result<Area> {
        unsafe {
            let mut p = POINT { x:0,y:0 };
            if GetCursorPos(&mut p)==0 { return Err("Заагч олдсонгүй.".into()); }
            let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info)==0 { return Err("Дэлгэц олдсонгүй.".into()); }
            let r = info.rcMonitor;
            Ok(Area{x:r.left,y:r.top,w:r.right-r.left,h:r.bottom-r.top})
        }
    }

    pub(super) fn place((x,y):(i32,i32)) -> Result<()> {
        unsafe {
            if [1,2,4].iter().any(|&k| windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(k)<0)
                || SetCursorPos(x,y)==0 { return Err("Заагчийг хөдөлгөж чадсангүй.".into()); }
            let mut p = POINT{x:0,y:0};
            if GetCursorPos(&mut p)==0 || (p.x,p.y)!=(x,y) { return Err("Заагчийн байрлал зөрлөө.".into()); }
        }
        Ok(())
    }

    unsafe extern "system" fn paint(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT {
        if msg != WM_PAINT { return DefWindowProcW(hwnd,msg,w,l); }
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd,&mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd,&mut r);
        FillRect(dc,&r,GetStockObject(BLACK_BRUSH) as _);
        let brush = CreateSolidBrush(0x00db5024);
        let area = Area{x:0,y:0,w:r.right,h:r.bottom};
        SetBkMode(dc,TRANSPARENT as i32);
        SetTextColor(dc,0x00ffffff);
        FrameRect(dc,&r,brush);
        for n in 1..=9 {
            let a = area.cell(n);
            let (x,y) = a.center();
            let border = RECT{left:a.x,top:a.y,right:a.x+a.w,bottom:a.y+a.h};
            FrameRect(dc,&border,brush);
            if a.w>=18 && a.h>=18 {
                let badge = RECT{left:x-9,top:y-9,right:x+9,bottom:y+9};
                FillRect(dc,&badge,brush);
                TextOutW(dc,x-4,y-8,&(48+n as u16),1);
            }
        }
        DeleteObject(brush as _);
        EndPaint(hwnd,&ps);
        0
    }

    pub(super) struct Overlay(usize);
    impl Overlay {
        pub(super) fn new(area:Area)->Result<Self> {
            unsafe {
                let class:Vec<u16> = "RainydiveVoiceGrid\0".encode_utf16().collect();
                let mut wc:WNDCLASSW = std::mem::zeroed();
                wc.lpfnWndProc = Some(paint);
                wc.hInstance = GetModuleHandleW(null());
                wc.lpszClassName = class.as_ptr();
                if RegisterClassW(&wc)==0 && GetLastError()!=ERROR_CLASS_ALREADY_EXISTS {
                    return Err("Тор бүртгэж чадсангүй.".into());
                }
                let hwnd = CreateWindowExW(WS_EX_NOACTIVATE|WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_TOOLWINDOW|WS_EX_TOPMOST,
                    class.as_ptr(),null(),WS_POPUP,area.x,area.y,area.w,area.h,
                    null_mut(),null_mut(),wc.hInstance,null());
                if hwnd.is_null() { return Err("Тор үүсгэж чадсангүй.".into()); }
                let owner = Self(hwnd as usize);
                if SetLayeredWindowAttributes(hwnd,0,255,LWA_COLORKEY)==0 {
                    return Err("Тор харуулах боломжгүй.".into());
                }
                ShowWindow(hwnd,SW_SHOWNOACTIVATE);
                InvalidateRect(hwnd,null(),0);
                UpdateWindow(hwnd);
                Ok(owner)
            }
        }
    }
    impl Drop for Overlay {
        fn drop(&mut self) { unsafe { DestroyWindow(self.0 as HWND); } }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    pub(super) struct Overlay;
    pub(super) fn screen()->Result<Area> { Err("Windows шаардлагатай".into()) }
    pub(super) fn place(_:(i32,i32))->Result<()> { Err("Windows шаардлагатай".into()) }
    impl Overlay { pub(super) fn new(_:Area)->Result<Self> { Err("Windows шаардлагатай".into()) } }
}

#[test]
fn spoken_grid() {
    assert_eq!(parse("Тав, гурав, нэг."),Some(Choice::Cells(vec![5,3,1])));
    assert_eq!(parse("531"),parse("5 3 1"));
    for s in ["","0","дар уу?","битгий дар","1234567"] { assert_eq!(parse(s),None); }
}
#[test]
fn grid_covers_monitor() {
    for (w,h) in [(1920,1080),(1366,768),(101,53)] {
        let a = Area{x:-w,y:0,w,h};
        assert_eq!((1..=9).map(|n|a.cell(n).w*a.cell(n).h).sum::<i32>(),w*h);
        let last = a.cell(9);
        assert_eq!((last.x+last.w,last.y+last.h),(0,h));
        assert_eq!(a.cell(1).x,-w);
    }
}
