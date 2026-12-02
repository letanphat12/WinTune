//! Detects UAC elevation and relaunches the app as Administrator.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::models::CoreError;

/// Current elevation state, for display in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UacStatus {
    pub is_admin: bool,
    pub can_elevate: bool,
    pub mode_label: String,
}

pub const MODE_ADMIN: &str = "Administrator";
pub const MODE_STANDARD: &str = "Standard User";

/// Hides the Win32 calls behind a trait so tests can use a full mock.
pub trait UacProvider: Send + Sync {
    /// Reports whether the current process is running as Administrator.
    fn is_elevated(&self) -> Result<bool, CoreError>;

    /// Asks Windows to start `exe_path` elevated (shows the UAC prompt).
    fn restart_as_admin(&self, exe_path: &Path, args: &[&str]) -> Result<(), CoreError>;

    /// Reports whether this platform supports elevation at all.
    fn supports_elevation(&self) -> bool {
        true
    }

    /// Builds a `UacStatus` from `is_elevated` and `supports_elevation`.
    fn status(&self) -> Result<UacStatus, CoreError> {
        let is_admin = self.is_elevated()?;
        Ok(UacStatus {
            is_admin,
            can_elevate: !is_admin && self.supports_elevation(),
            mode_label: if is_admin { MODE_ADMIN } else { MODE_STANDARD }.to_string(),
        })
    }
}

/// Returns the path of the running executable.
pub fn resolve_current_exe() -> Result<PathBuf, CoreError> {
    std::env::current_exe().map_err(CoreError::Io)
}

/// Quotes one argument so `CommandLineToArgvW` reads it back unchanged.
pub fn quote_windows_arg(arg: &str) -> String {
    let needs_quotes = arg.is_empty()
        || arg
            .chars()
            .any(|c| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '"'));
    if !needs_quotes {
        return arg.to_string();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat('\\').take(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat('\\').take(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat('\\').take(backslashes * 2));
    out.push('"');
    out
}

/// Joins arguments into one `lpParameters` string.
pub fn build_args_string(args: &[&str]) -> String {
    args.iter()
        .map(|a| quote_windows_arg(a))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The real Win32 implementation (`IsUserAnAdmin` + `ShellExecuteW("runas")`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsUacProvider;

impl WindowsUacProvider {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use crate::core::models::CoreError;

    /// ERROR_CANCELLED: the user declined the UAC prompt.
    pub const ERROR_CANCELLED: u32 = 1223;

    /// Converts a string to UTF-16 with a trailing NUL. Fails if the input contains a NUL.
    pub fn to_wide_null(s: &OsStr) -> Result<Vec<u16>, CoreError> {
        let mut wide: Vec<u16> = s.encode_wide().collect();
        if wide.contains(&0) {
            return Err(CoreError::Validation(format!(
                "string contains interior NUL: {}",
                s.to_string_lossy()
            )));
        }
        wide.push(0);
        Ok(wide)
    }

    pub fn win32_message(code: u32) -> String {
        // Win32 error codes fit in i32 as raw OS error values.
        std::io::Error::from_raw_os_error(code as i32).to_string()
    }
}

#[cfg(windows)]
impl UacProvider for WindowsUacProvider {
    fn is_elevated(&self) -> Result<bool, CoreError> {
        // SAFETY: `IsUserAnAdmin` takes no arguments, reads no caller memory,
        // and only returns a BOOL for the current process token.
        let result = unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() };
        Ok(result != 0)
    }

    fn restart_as_admin(&self, exe_path: &Path, args: &[&str]) -> Result<(), CoreError> {
        use std::ffi::OsStr;
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        if !exe_path.is_file() {
            return Err(CoreError::Validation(format!(
                "executable not found: {}",
                exe_path.display()
            )));
        }

        let verb = win::to_wide_null(OsStr::new("runas"))?;
        let file = win::to_wide_null(exe_path.as_os_str())?;
        let params = win::to_wide_null(OsStr::new(&build_args_string(args)))?;
        let dir: Option<Vec<u16>> = exe_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| win::to_wide_null(p.as_os_str()))
            .transpose()?;
        let dir_ptr = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());

        // SAFETY: each string pointer points into a NUL-terminated UTF-16
        // buffer (`verb`, `file`, `params`, `dir`) that lives until this call
        // returns. `dir_ptr` may be null, which the API allows. hwnd is null
        // because there is no owner window. ShellExecuteW does not keep these
        // pointers after it returns.
        let hinstance = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                dir_ptr,
                SW_SHOWNORMAL,
            )
        };

        // ShellExecuteW returns a pseudo-HINSTANCE: a value > 32 means success.
        let code = hinstance as isize;
        if code > 32 {
            return Ok(());
        }

        // SAFETY: `GetLastError` only reads this thread's last-error value.
        let last = unsafe { GetLastError() };
        let err_code = if last != 0 { last } else { code as u32 };

        if err_code == win::ERROR_CANCELLED {
            return Err(CoreError::PermissionDenied(
                "user declined the UAC elevation prompt".to_string(),
            ));
        }

        Err(CoreError::Win32 {
            api: "ShellExecuteW".to_string(),
            code: err_code,
            message: win::win32_message(err_code),
        })
    }
}

#[cfg(not(windows))]
impl UacProvider for WindowsUacProvider {
    fn is_elevated(&self) -> Result<bool, CoreError> {
        Ok(false)
    }

    fn restart_as_admin(&self, _exe_path: &Path, _args: &[&str]) -> Result<(), CoreError> {
        Err(CoreError::PermissionDenied(
            "UAC elevation is only supported on Windows".to_string(),
        ))
    }

    fn supports_elevation(&self) -> bool {
        false
    }
}
