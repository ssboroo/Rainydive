use std::sync::Arc;
#[cfg(windows)]
use std::thread;
use std::thread::JoinHandle;

use rainydive_core::EmergencyStop;

pub const EMERGENCY_HOTKEY_LABEL: &str = "Ctrl+Alt+Pause";
pub const SUMMON_HOTKEY_LABEL: &str = "Alt+Space";

/// Background listener for global Windows hotkeys:
/// - Ctrl+Alt+Pause -> EmergencyStop + on_emergency_stop
/// - Alt+Space -> on_summon (restores/focuses Rainydive minimal card)
pub struct HotkeyListener {
    #[cfg(windows)]
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl HotkeyListener {
    pub fn start(
        stop: EmergencyStop,
        on_emergency_stop: Arc<dyn Fn() + Send + Sync + 'static>,
        on_summon: Arc<dyn Fn() + Send + Sync + 'static>,
    ) -> Self {
        #[cfg(windows)]
        {
            use std::mem::zeroed;
            use std::ptr;
            use std::sync::mpsc;
            use windows_sys::Win32::System::Threading::GetCurrentThreadId;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, VK_PAUSE, VK_SPACE,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY,
            };

            const HOTKEY_EMERGENCY_STOP: i32 = 0x5244;
            const HOTKEY_SUMMON: i32 = 0x5245;
            let (tx, rx) = mpsc::channel::<u32>();

            let handle = thread::spawn(move || unsafe {
                let mut msg: MSG = zeroed();
                PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let tid = GetCurrentThreadId();
                let _ = tx.send(tid);

                let stop_reg = RegisterHotKey(
                    ptr::null_mut(),
                    HOTKEY_EMERGENCY_STOP,
                    MOD_CONTROL | MOD_ALT,
                    VK_PAUSE as u32,
                ) != 0;

                let summon_reg = RegisterHotKey(
                    ptr::null_mut(),
                    HOTKEY_SUMMON,
                    MOD_ALT,
                    VK_SPACE as u32,
                ) != 0;

                if stop_reg || summon_reg {
                    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                        if msg.message == WM_HOTKEY {
                            match msg.wParam as i32 {
                                HOTKEY_EMERGENCY_STOP => {
                                    stop.trigger();
                                    on_emergency_stop();
                                }
                                HOTKEY_SUMMON => {
                                    on_summon();
                                }
                                _ => {}
                            }
                        }
                    }
                    if stop_reg {
                        UnregisterHotKey(ptr::null_mut(), HOTKEY_EMERGENCY_STOP);
                    }
                    if summon_reg {
                        UnregisterHotKey(ptr::null_mut(), HOTKEY_SUMMON);
                    }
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
            let _ = (stop, on_emergency_stop, on_summon);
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
