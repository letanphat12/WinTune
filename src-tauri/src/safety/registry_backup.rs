//! Registry key export/import through `reg.exe`.

use std::path::Path;

use crate::core::models::CoreError;

/// Hides `reg.exe` behind a trait so tests can use a mock.
pub trait RegistryBackupProvider: Send + Sync {
    /// Exports `key_path` (e.g. `HKCU\Software\X`) to a `.reg` file, overwriting it.
    fn export_key(&self, key_path: &str, dest_reg_file: &Path) -> Result<(), CoreError>;

    /// Imports a `.reg` file previously produced by `export_key`.
    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError>;
}

const VALID_ROOTS: &[&str] = &[
    "HKLM",
    "HKCU",
    "HKCR",
    "HKU",
    "HKCC",
    "HKEY_LOCAL_MACHINE",
    "HKEY_CURRENT_USER",
    "HKEY_CLASSES_ROOT",
    "HKEY_USERS",
    "HKEY_CURRENT_CONFIG",
];

/// Checks that `key_path` starts with a known hive and has no unsafe characters.
pub fn validate_key_path(key_path: &str) -> Result<(), CoreError> {
    let trimmed = key_path.trim();
    let root = trimmed.split('\\').next().unwrap_or_default();
    let bad_chars = trimmed
        .chars()
        .any(|c| matches!(c, '\0' | '"' | '\r' | '\n'));
    if trimmed.is_empty()
        || bad_chars
        || !VALID_ROOTS.iter().any(|r| r.eq_ignore_ascii_case(root))
    {
        return Err(CoreError::Validation(format!(
            "invalid registry key path: {key_path}"
        )));
    }
    Ok(())
}

/// Real implementation that runs `reg.exe export` / `reg.exe import`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsRegExeProvider;

impl WindowsRegExeProvider {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
fn run_reg(op: &str, args: &[&std::ffi::OsStr]) -> Result<(), CoreError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = std::process::Command::new("reg.exe")
        .arg(op)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let code = output.status.code().map_or(u32::MAX, |c| c as u32);
    let stderr_lower = stderr.to_lowercase();
    if stderr_lower.contains("access is denied")
        || stderr_lower.contains("từ chối truy cập")
        || stderr_lower.contains("拒绝访问")
    {
        return Err(CoreError::PermissionDenied(format!("reg.exe {op}: {stderr}")));
    }
    Err(CoreError::Win32 {
        api: format!("reg.exe {op}"),
        code,
        message: stderr,
    })
}

#[cfg(windows)]
impl RegistryBackupProvider for WindowsRegExeProvider {
    fn export_key(&self, key_path: &str, dest_reg_file: &Path) -> Result<(), CoreError> {
        use std::ffi::OsStr;

        validate_key_path(key_path)?;
        if let Some(parent) = dest_reg_file.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        run_reg(
            "export",
            &[
                OsStr::new(key_path.trim()),
                dest_reg_file.as_os_str(),
                OsStr::new("/y"),
            ],
        )?;
        if !dest_reg_file.is_file() {
            return Err(CoreError::Validation(format!(
                "reg.exe export produced no file: {}",
                dest_reg_file.display()
            )));
        }
        Ok(())
    }

    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError> {
        if !reg_file.is_file() {
            return Err(CoreError::Validation(format!(
                "registry backup file not found: {}",
                reg_file.display()
            )));
        }
        run_reg("import", &[reg_file.as_os_str()])
    }
}

#[cfg(not(windows))]
impl RegistryBackupProvider for WindowsRegExeProvider {
    fn export_key(&self, key_path: &str, _dest_reg_file: &Path) -> Result<(), CoreError> {
        validate_key_path(key_path)?;
        Err(CoreError::Validation(
            "reg.exe is only available on Windows".to_string(),
        ))
    }

    fn import_file(&self, _reg_file: &Path) -> Result<(), CoreError> {
        Err(CoreError::Validation(
            "reg.exe is only available on Windows".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_path_validation() {
        assert!(validate_key_path(r"HKCU\Software\Test").is_ok());
        assert!(validate_key_path(r"hkey_local_machine\SYSTEM").is_ok());
        assert!(validate_key_path("").is_err());
        assert!(validate_key_path(r"FOO\Bar").is_err());
        assert!(validate_key_path("HKCU\\Soft\"ware").is_err());
    }
}
