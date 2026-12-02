//! T01 foundation tests. Every case is mocked; none touch real system state.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tempfile::TempDir;

use wintune_core::core::cancellation::CancellationToken;
use wintune_core::core::logging::{init_logging, LOG_FILE_PREFIX};
use wintune_core::core::models::{CoreError, ModuleId, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::core::uac::{
    build_args_string, quote_windows_arg, UacProvider, UacStatus, MODE_ADMIN, MODE_STANDARD,
};

// ---------------------------------------------------------------- paths

#[test]
fn app_paths_from_root_and_ensure_dirs() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().join("WinTuneStudio");
    let paths = AppPaths::from_root(root.clone());

    assert!(paths.logs_dir.starts_with(&root));
    assert!(paths.backups_dir.starts_with(&root));
    assert!(paths.reg_backups_dir.starts_with(&root));
    assert!(paths.audit_ledger_path().starts_with(&root));
    assert_eq!(
        paths.audit_ledger_path().extension().and_then(|e| e.to_str()),
        Some("json")
    );

    paths.ensure_dirs().expect("ensure_dirs");
    assert!(paths.logs_dir.is_dir());
    assert!(paths.backups_dir.is_dir());
    assert!(paths.reg_backups_dir.is_dir());

    // Calling it a second time must not fail.
    paths.ensure_dirs().expect("ensure_dirs idempotent");
}

// ---------------------------------------------------------------- logging

fn log_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .expect("read logs dir")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(LOG_FILE_PREFIX))
        })
        .collect()
}

#[test]
fn init_logging_creates_file_and_is_reentrant() {
    let tmp1 = TempDir::new().expect("tempdir");
    let tmp2 = TempDir::new().expect("tempdir");
    let dir1 = tmp1.path().join("logs");
    let dir2 = tmp2.path().join("logs");

    let guard1 = init_logging(&dir1, "debug").expect("first init");
    let first_is_global = guard1.is_global_subscriber();
    tracing::info!("kiểm tra UTF-8: Tối ưu hệ thống ✓");

    // A second init must not panic and must return Ok.
    let guard2 = init_logging(&dir2, "info").expect("second init");
    assert!(!guard2.is_global_subscriber());

    // An invalid filter string falls back to "info".
    let guard3 = init_logging(&dir2, "%%%not-a-filter%%%").expect("fallback filter");

    drop(guard3);
    drop(guard2);
    drop(guard1); // flush the background writer

    assert!(!log_files(&dir1).is_empty(), "rolling log file not created");
    assert!(!log_files(&dir2).is_empty(), "rolling log file not created");

    if first_is_global {
        let content: String = log_files(&dir1)
            .iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect();
        assert!(content.contains("Tối ưu hệ thống ✓"), "log not UTF-8: {content}");
    }
}

// ---------------------------------------------------------------- cancellation

#[test]
fn cancellation_token_clone_cancel_check_reset() {
    let token = CancellationToken::new();
    let clone = token.clone();

    assert!(!token.is_cancelled());
    assert!(token.check().is_ok());

    clone.cancel();
    assert!(token.is_cancelled());
    assert!(matches!(token.check(), Err(CoreError::Cancelled)));

    token.reset();
    assert!(!clone.is_cancelled());
    assert!(clone.check().is_ok());
}

#[test]
fn cancellation_token_across_threads() {
    let token = CancellationToken::default();
    let worker = token.clone();
    let handle = std::thread::spawn(move || {
        while worker.check().is_ok() {
            std::thread::yield_now();
        }
        worker.is_cancelled()
    });
    token.cancel();
    assert!(handle.join().expect("thread join"));
}

// ---------------------------------------------------------------- models serde

#[test]
fn risk_level_serde_roundtrip() {
    for level in [RiskLevel::Safe, RiskLevel::Moderate, RiskLevel::Advanced] {
        let json = serde_json::to_string(&level).expect("serialize");
        let back: RiskLevel = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, level);
    }
    let safe = serde_json::to_string(&RiskLevel::Safe).expect("serialize");
    let adv = serde_json::to_string(&RiskLevel::Advanced).expect("serialize");
    assert_ne!(safe, adv);
}

#[test]
fn module_id_serde_roundtrip() {
    let all = [
        ModuleId::Dashboard,
        ModuleId::Memory,
        ModuleId::StartupServices,
        ModuleId::Cleaner,
        ModuleId::Tweaks,
        ModuleId::Safety,
    ];
    let json = serde_json::to_string(&all).expect("serialize");
    let back: Vec<ModuleId> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, all.to_vec());
}

// ---------------------------------------------------------------- UAC (mock)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MockMode {
    Admin,
    StandardUser,
    ElevationFails,
}

struct MockUacProvider {
    mode: MockMode,
    restart_calls: Mutex<Vec<(PathBuf, Vec<String>)>>,
}

impl MockUacProvider {
    fn new(mode: MockMode) -> Self {
        Self {
            mode,
            restart_calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(PathBuf, Vec<String>)> {
        self.restart_calls.lock().expect("lock").clone()
    }
}

impl UacProvider for MockUacProvider {
    fn is_elevated(&self) -> Result<bool, CoreError> {
        Ok(self.mode == MockMode::Admin)
    }

    fn restart_as_admin(&self, exe_path: &Path, args: &[&str]) -> Result<(), CoreError> {
        self.restart_calls.lock().expect("lock").push((
            exe_path.to_path_buf(),
            args.iter().map(|s| s.to_string()).collect(),
        ));
        match self.mode {
            MockMode::Admin | MockMode::StandardUser => Ok(()),
            MockMode::ElevationFails => Err(CoreError::PermissionDenied(
                "user declined the UAC elevation prompt".to_string(),
            )),
        }
    }
}

/// Mirrors the app flow: relaunch elevated only when not already admin.
fn ensure_admin(provider: &dyn UacProvider, exe: &Path) -> Result<bool, CoreError> {
    if provider.is_elevated()? {
        return Ok(false);
    }
    provider.restart_as_admin(exe, &["--elevated"])?;
    Ok(true)
}

#[test]
fn mock_uac_admin() {
    let p = MockUacProvider::new(MockMode::Admin);
    assert_eq!(
        p.status().expect("status"),
        UacStatus {
            is_admin: true,
            can_elevate: false,
            mode_label: MODE_ADMIN.to_string(),
        }
    );
    assert!(!ensure_admin(&p, Path::new("C:\\App\\wintune.exe")).expect("ok"));
    assert!(p.calls().is_empty());
}

#[test]
fn mock_uac_standard_user() {
    let p = MockUacProvider::new(MockMode::StandardUser);
    let s = p.status().expect("status");
    assert!(!s.is_admin);
    assert!(s.can_elevate);
    assert_eq!(s.mode_label, MODE_STANDARD);

    assert!(ensure_admin(&p, Path::new("C:\\App\\wintune.exe")).expect("ok"));
    let calls = p.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, PathBuf::from("C:\\App\\wintune.exe"));
    assert_eq!(calls[0].1, vec!["--elevated".to_string()]);
}

#[test]
fn mock_uac_elevation_failure() {
    let p = MockUacProvider::new(MockMode::ElevationFails);
    assert!(!p.status().expect("status").is_admin);
    let err = ensure_admin(&p, Path::new("C:\\App\\wintune.exe")).expect_err("must fail");
    assert!(matches!(err, CoreError::PermissionDenied(_)));
    assert_eq!(p.calls().len(), 1);
}

#[test]
fn windows_arg_quoting() {
    assert_eq!(quote_windows_arg("plain"), "plain");
    assert_eq!(quote_windows_arg(""), "\"\"");
    assert_eq!(quote_windows_arg("C:\\Program Files\\x"), "\"C:\\Program Files\\x\"");
    assert_eq!(quote_windows_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
    assert_eq!(quote_windows_arg("dir with\\"), "\"dir with\\\\\"");
    assert_eq!(
        build_args_string(&["--elevated", "a b"]),
        "--elevated \"a b\""
    );
}
