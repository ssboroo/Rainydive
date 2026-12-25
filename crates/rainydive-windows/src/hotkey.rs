use std::sync::Arc;
#[cfg(windows)]
use std::thread;
use std::thread::JoinHandle;

use rainydive_core::EmergencyStop;

pub const EMERGENCY_HOTKEY_LABEL: &str = "Ctrl+Alt+Pause";

/// Background listener for the global Ctrl+Alt+Pause emergency-stop hotkey.
pub struct HotkeyListener {
    #[cfg(windows)]
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl HotkeyListener {
    /// Starts the global emergency-stop hotkey listener.
    /// When pressed, triggers EmergencyStop and invokes on_trigger.
    pub fn start(
        stop: EmergencyStop,
        on_trigger: Arc<dyn Fn() + Send + Sync + 'static>,
    ) -> Self {
        #[cfg(windows)]
        {
            use std::mem::zeroed;
            use std::ptr;
            use std::sync::mpsc;
            use windows_sys::Win32::System::Threading::GetCurrentThreadId;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, VK_PAUSE,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY,
            };

            const HOTKEY_ID: i32 = 0x5244;
            let (tx, rx) = mpsc::channel::<u32>();

            let handle = thread::spawn(move || unsafe {
                let mut msg: MSG = zeroed();
                // Ensure the thread message queue exists before sending thread_id back.
                PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let tid = GetCurrentThreadId();
                let _ = tx.send(tid);

                let registered = RegisterHotKey(
                    ptr::null_mut(),
                    HOTKEY_ID,
                    MOD_CONTROL | MOD_ALT,
                    VK_PAUSE as u32,
                ) != 0;

                if registered {
                    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                        if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                            stop.trigger();
                            on_trigger();
                        }
                    }
                    UnregisterHotKey(ptr::null_mut(), HOTKEY_ID);
                }
            });

            let thread_id = rx.recv().unwrap_or(0);
            Self {
                thread_id,
                join: Some(handle),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (stop, on_trigger);
            Self { join: None }
        }
    }
}

impl Drop for HotkeyListener {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if self.thread_id != 0 {
                windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    self.thread_id,
                    windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                    0,
                    0,
                );
            }
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}
