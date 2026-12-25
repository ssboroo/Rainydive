use std::{io::{Read,Write},process::{Child,Command,Stdio}};
use rainydive::Result;

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
pub struct Recognizer(Child,Receiver<String>);
impl Drop for Recognizer {
    fn drop(&mut self) {
        let _=self.0.kill();
        let _=self.0.wait();
    }
}
impl Recognizer {
    pub fn start() -> Result<Self> {
        Self::open(&crate::personal::model())
    }
    pub fn open(id:&str)->Result<Self>{
        let exe=std::env::current_exe()?.with_file_name(if cfg!(windows){"rainydive-speech.exe"}else{"rainydive-speech"});
        let mut cmd=if id=="native"{Command::new(exe)}else{
            let dir=exe.with_file_name("local");
            let mut c=Command::new(dir.join("python.exe"));
            c.arg("-I").arg("-B").arg(dir.join(if id=="speaker.onnx"{"speaker.py"}else{"local.py"})).arg(id);
            c
        };
        #[cfg(windows)] {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut process=cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e|format!("rainydive-speech ажилласангүй. ZIP-ийг бүрэн задлаарай. {e}"))?;
        let mut output=process.stdout.take().ok_or("No pipe")?;
        let (tx,rx)=mpsc::channel();
        let child=Self(process,rx);
        std::thread::Builder::new().name("speech-replies".into()).spawn(move || {
            let mut size=[0u8;4];
            if output.read_exact(&mut size).is_err() || size!=*b"RD01" {return;}
            if tx.send(String::new()).is_err() {return;}
            while output.read_exact(&mut size).is_ok() {
                let n=u32::from_le_bytes(size) as usize;
                if n>65536 {break;}
                let mut buf=vec![0;n];
                if output.read_exact(&mut buf).is_err(){break;}
                let Ok(text)=String::from_utf8(buf) else {break};
                if tx.send(text).is_err(){break;}
            }
        })?;
        child.1.recv_timeout(Duration::from_secs(90)).map_err(|_|"Ярианы хөдөлгүүр ачаалагдсангүй. Загварын файлаа шалгана уу.")?;
        Ok(child)
    }
    pub fn decode(&mut self,audio:&[f32])->Result<String>{
        let input=self.0.stdin.as_mut().ok_or("No input pipe")?;
        input.write_all(&(audio.len() as u32).to_le_bytes())?;
        let bytes:Vec<_>=audio.iter().flat_map(|v|v.to_le_bytes()).collect();
        input.write_all(&bytes)?;
        input.flush()?;
        Ok(self.1.recv_timeout(Duration::from_secs(180))?)
    }
}
