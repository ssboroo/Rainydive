//! Shared ONNX Runtime (`ort`, load-dynamic) discovery for TTS, Moonshine STT, and Silero VAD.

use std::path::PathBuf;
use std::sync::OnceLock;

use ort::environment::Environment;

/// Discover the ONNX Runtime shared library (`onnxruntime.dll` on Windows, `libonnxruntime.so` on Linux).
pub fn discover_onnxruntime_lib() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
        let p = PathBuf::from(env_path.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    #[cfg(windows)]
    let names = ["onnxruntime.dll"];
    #[cfg(not(windows))]
    let names = ["libonnxruntime.so", "libonnxruntime.so.1"];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for dir in [
                exe_dir.to_path_buf(),
                exe_dir.join("bin"),
                exe_dir.join("resources").join("bin"),
            ] {
                for n in &names {
                    let p = dir.join(n);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Load ONNX Runtime once per process. Missing DLLs return a Mongolian error instead of panicking.
pub fn ensure_ort_env() -> Result<&'static Environment, String> {
    let res = ORT_ENV.get_or_init(|| {
        let lib = discover_onnxruntime_lib()
            .ok_or_else(|| "ONNX Runtime (onnxruntime.dll) олдсонгүй".to_string())?;
        let env = ort::init_from(lib.to_string_lossy().as_ref())
            .map_err(|e| format!("ONNX Runtime номын сан ачаалж чадсангүй: {e}"))?
            .build()
            .map_err(|e| format!("ONNX Runtime эхлүүлж чадсангүй: {e}"))?;
        Ok(env)
    });
    match res {
        Ok(env) => Ok(env),
        Err(err) => Err(err.clone()),
    }
}

pub fn onnxruntime_available() -> bool {
    discover_onnxruntime_lib().is_some()
}
