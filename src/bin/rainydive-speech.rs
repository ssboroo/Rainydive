// Private length-prefixed protocol. No files, network or desktop control.
use std::io::{self,Read,Write};
use whisper_rs::{FullParams,SamplingStrategy,WhisperContext,WhisperContextParameters};

fn serve() -> rainydive::Result<()> {
    let path=std::env::var_os("RAINY_WHISPER_MODEL").map(std::path::PathBuf::from)
        .unwrap_or(std::env::current_exe()?.with_file_name("ggml-large-v3-turbo-q5_0.bin"));
    let model=WhisperContext::new_with_params(&path,WhisperContextParameters::default())?;
    let mut state=model.create_state()?;
    let mut input=io::stdin().lock();
    let mut out=io::stdout().lock();
    out.write_all(b"RD01")?;
    out.flush()?;
    let mut len=[0u8;4];
    while input.read_exact(&mut len).is_ok() {
        let n=u32::from_le_bytes(len) as usize;
        if !(1..=160000).contains(&n) {return Err("Invalid sample count".into());}
        let mut buf=vec![0u8;n*4];
        input.read_exact(&mut buf)?;
        let samples:Vec<f32>=buf.chunks_exact(4).map(|x|f32::from_le_bytes([x[0],x[1],x[2],x[3]])).collect();
        let mut p=FullParams::new(SamplingStrategy::Greedy{best_of:1});
        p.set_language(Some("mn"));
        p.set_translate(false);
        p.set_no_context(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        p.set_n_threads(std::thread::available_parallelism().map_or(2,|n|n.get().min(6)) as i32);
        state.full(p,&samples)?;
        let mut text=String::new();
        for segment in state.as_iter(){text.push_str(segment.to_str_lossy()?.as_ref());}
        out.write_all(&(text.len() as u32).to_le_bytes())?;
        out.write_all(text.as_bytes())?;
        out.flush()?;
    }
    Ok(())
}
fn main(){
    let result=std::thread::Builder::new().stack_size(16*1024*1024).spawn(|| serve().is_ok());
    if !result.is_ok_and(|t|t.join().unwrap_or(false)){std::process::exit(1);}
}
