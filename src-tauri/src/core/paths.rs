//! Manages the `%LOCALAPPDATA%\WinTuneStudio` folder tree.

use std::path::PathBuf;

use super::models::CoreError;

const APP_DIR_NAME: &str = "WinTuneStudio";
const LEDGER_FILE_NAME: &str = "audit_ledger.json";

/// App data paths. Building it touches nothing on disk; call `ensure_dirs` to create them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub logs_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub reg_backups_dir: PathBuf,
}

impl AppPaths {
    /// Builds the tree from an arbitrary root folder (used in tests with `tempfile`).
    pub fn from_root(root: PathBuf) -> Self {
        let logs_dir = root.join("logs");
        let backups_dir = root.join("backups");
        let reg_backups_dir = backups_dir.join("reg");
        Self {
            root,
            logs_dir,
            backups_dir,
            reg_backups_dir,
        }
    }

    /// Reads `%LOCALAPPDATA%` and returns `<LOCALAPPDATA>\WinTuneStudio`.
    pub fn from_env() -> Result<Self, CoreError> {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .ok_or_else(|| CoreError::Validation("LOCALAPPDATA is not set".into()))?;
        Ok(Self::from_root(PathBuf::from(base).join(APP_DIR_NAME)))
    }

    /// `backups\audit_ledger.json`
    pub fn audit_ledger_path(&self) -> PathBuf {
        self.backups_dir.join(LEDGER_FILE_NAME)
    }

    /// Creates all required folders (idempotent).
    pub fn ensure_dirs(&self) -> Result<(), CoreError> {
        for dir in [
            &self.root,
            &self.logs_dir,
            &self.backups_dir,
            &self.reg_backups_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_ensure_dirs() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = AppPaths::from_root(tmp.path().join(APP_DIR_NAME));
        assert!(!paths.root.exists());

        paths.ensure_dirs().expect("ensure_dirs");
        paths.ensure_dirs().expect("ensure_dirs idempotent");

        assert!(paths.logs_dir.is_dir());
        assert!(paths.reg_backups_dir.is_dir());
        assert_eq!(paths.reg_backups_dir, paths.root.join("backups").join("reg"));
        assert_eq!(
            paths.audit_ledger_path(),
            paths.root.join("backups").join("audit_ledger.json")
        );
    }
}
