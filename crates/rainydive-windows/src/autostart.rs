#[cfg(not(windows))]
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

pub const RUN_KEY_PATH: &str = r"HKCUSoftwareMicrosoftWindowsCurrentVersionRun";
pub const RUN_VALUE_NAME: &str = "Rainydive";

#[cfg(not(windows))]
static STUB_AUTOSTART: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Error)]
pub enum AutoStartError {
    #[error("Автомат асах тохиргоо өөрчлөхөд алдаа гарлаа: {0}")]
    System(String),
}

/// Returns whether Rainydive is configured to start automatically with Windows.
pub fn is_autostart_enabled() -> Result<bool, AutoStartError> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let out = Command::new("reg.exe")
            .args(["query", RUN_KEY_PATH, "/v", RUN_VALUE_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| AutoStartError::System(e.to_string()))?;
        Ok(out.status.success())
    }
    #[cfg(not(windows))]
    {
        Ok(STUB_AUTOSTART.load(Ordering::SeqCst))
    }
}

/// Enables or disables Windows HKCU Run auto-start for the current executable.
pub fn set_autostart_enabled(enabled: bool) -> Result<bool, AutoStartError> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| AutoStartError::System(e.to_string()))?;
            let quoted = format!("\"{}\"", exe.display());
            let out = Command::new("reg.exe")
                .args([
                    "add",
                    RUN_KEY_PATH,
                    "/v",
                    RUN_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &quoted,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| AutoStartError::System(e.to_string()))?;
            if !out.status.success() {
                return Err(AutoStartError::System(
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            Ok(true)
        } else {
            let out = Command::new("reg.exe")
                .args(["delete", RUN_KEY_PATH, "/v", RUN_VALUE_NAME, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| AutoStartError::System(e.to_string()))?;
            // reg delete returns non-zero if key doesn't exist; treat as cleanly disabled
            let _ = out;
            Ok(false)
        }
    }
    #[cfg(not(windows))]
    {
        STUB_AUTOSTART.store(enabled, Ordering::SeqCst);
        Ok(enabled)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(windows))]
    use super::*;

    #[test]
    fn toggles_autostart_cleanly() {
        #[cfg(not(windows))]
        {
            assert!(!set_autostart_enabled(false).unwrap());
            assert!(!is_autostart_enabled().unwrap());
            assert!(set_autostart_enabled(true).unwrap());
            assert!(is_autostart_enabled().unwrap());
            assert!(!set_autostart_enabled(false).unwrap());
        }
    }
}
