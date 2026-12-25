use thiserror::Error;

pub const MUTEX_NAME: &str = r"Local\RainyStudio.Rainydive.v2.SingleInstance";
pub const MAIN_WINDOW_TITLE: &str = "Rainydive";

#[derive(Debug, Error)]
pub enum SingleInstanceError {
    #[error("Rainydive аль хэдийн ажиллаж байна — нээлттэй цонхыг урд гаргалаа")]
    AlreadyRunning,
    #[error("Mutex үүсгэж чадсангүй: {0}")]
    System(String),
}

/// Holds the OS single-instance lock for the lifetime of the application.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
    #[cfg(not(windows))]
    _marker: (),
}

// SAFETY: The Win32 mutex handle is owned exclusively by this guard and only closed on Drop.
unsafe impl Send for SingleInstanceGuard {}

impl SingleInstanceGuard {
    pub fn acquire() -> Result<Self, SingleInstanceError> {
        #[cfg(windows)]
        {
            use std::ptr;
            use windows_sys::Win32::Foundation::{
                CloseHandle, GetLastError, ERROR_ALREADY_EXISTS,
            };
            use windows_sys::Win32::System::Threading::CreateMutexW;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
            };

            let mut wide_name: Vec<u16> = MUTEX_NAME.encode_utf16().collect();
            wide_name.push(0);

            let handle = unsafe { CreateMutexW(ptr::null(), 1, wide_name.as_ptr()) };
            if handle.is_null() {
                return Err(SingleInstanceError::System("CreateMutexW returned null".into()));
            }
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_ALREADY_EXISTS {
                unsafe {
                    let mut wide_title: Vec<u16> = MAIN_WINDOW_TITLE.encode_utf16().collect();
                    wide_title.push(0);
                    let hwnd = FindWindowW(ptr::null(), wide_title.as_ptr());
                    if !hwnd.is_null() {
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                    }
                    CloseHandle(handle);
                }
                return Err(SingleInstanceError::AlreadyRunning);
            }

            Ok(Self { handle })
        }
        #[cfg(not(windows))]
        {
            Ok(Self { _marker: () })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.handle.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}
