//! Administrator rights and native error messages.
#[cfg(windows)]
pub use native::*;

/// macOS gives every reading the app uses to a normal user.
#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(not(windows))]
pub fn relaunch_elevated() -> Result<(), String> {
    Err("Not needed on this system".into())
}

#[cfg(not(windows))]
pub fn show_error(text: &str) {
    eprintln!("{text}");
}

#[cfg(windows)]
mod native {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn IsUserAnAdmin() -> i32;
        fn ShellExecuteW(
            window: *mut c_void,
            verb: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    pub fn is_elevated() -> bool {
        // SAFETY: takes no arguments and only reads the current process token.
        unsafe { IsUserAnAdmin() != 0 }
    }

    /// Opens a second, elevated copy of this program. Blocks while the Windows prompt is open.
    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let file = wide(&exe.to_string_lossy());
        let verb = wide("runas");
        // SAFETY: both strings are null-terminated and outlive the call; the other pointers may be null.
        let code = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), null(), null(), 1) };
        match code {
            c if c > 32 => Ok(()),
            5 => Err("Administrator access was declined".into()),
            c => Err(format!("Windows could not restart SpecVerdict (code {c})")),
        }
    }

    pub fn show_error(text: &str) {
        let (text, caption) = (wide(text), wide("SpecVerdict"));
        // SAFETY: both strings are null-terminated and outlive the call. 0x10 is the error icon.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), caption.as_ptr(), 0x10) };
    }
}
