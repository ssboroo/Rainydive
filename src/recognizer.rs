use std::{io::{Read,Write},process::{Child,Command,Stdio}};
use rainydive::Result;

pub struct Recognizer(Child);
impl Drop for Recognizer {
    fn drop(&mut self) {
        let _=self.0.kill();
        let _=self.0.wait();
    }
}
impl Recognizer {
    pub fn start() -> Result<Self> {
        let exe=std::env::current_exe()?.with_file_name(if cfg!(windows){"rainydive-speech.exe"}else{"rainydive-speech"});
        let mut cmd=Command::new(exe);
        #[cfg(windows)] {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child=Self(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e|format!("rainydive-speech ажилласангүй. ZIP-ийг бүрэн задлаарай. {e}"))?);
        let mut greeting=[0u8;4];
        child.0.stdout.as_mut().ok_or("No pipe")?.read_exact(&mut greeting)
            .map_err(|_|"Ярианы загвар ачаалсангүй. Загвар болон төхөөрөмжийн нийцлийг шалгана уу.")?;
        if greeting!=*b"RD01" {return Err("Ярианы хөдөлгүүрийн хувилбар зөрлөө.".into());}
        Ok(child)
    }
    pub fn decode(&mut self,audio:&[f32])->Result<String>{
        let input=self.0.stdin.as_mut().ok_or("No input pipe")?;
        input.write_all(&(audio.len() as u32).to_le_bytes())?;
        let bytes:Vec<_>=audio.iter().flat_map(|v|v.to_le_bytes()).collect();
        input.write_all(&bytes)?;
        input.flush()?;
        let output=self.0.stdout.as_mut().ok_or("No output pipe")?;
        let mut size=[0u8;4];
        output.read_exact(&mut size)?;
        let n=u32::from_le_bytes(size) as usize;
        if n>65536 {return Err("Invalid response".into());}
        let mut buf=vec![0;n];
        output.read_exact(&mut buf)?;
        Ok(String::from_utf8(buf)?)
    }
}
