//! T04 tests: startup, services whitelist, junk dry-run, locked file & cancellation.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tempfile::TempDir;
use wintune_core::adapters::windows::cleaner::{
    clean_junk, scan_junk, BrowserProcessChecker, CategoryPaths, JunkCategoryId,
};
use wintune_core::adapters::windows::services::{
    is_protected_service, safe_set_start_mode, ServiceItem, ServiceProvider, ServiceStartMode,
};
use wintune_core::adapters::windows::startup::{StartupItem, StartupProvider, StartupSource};
use wintune_core::core::cancellation::CancellationToken;
use wintune_core::core::models::{ActionType, CoreError, ModuleId, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::safety::{
    ActionRecord, NewAction, RegistryBackupProvider, RestorePointProvider, RestorePointResult,
    RollbackExecutor, SafetyManager,
};

// ---------- Mocks ----------

#[derive(Default)]
struct MockServiceProvider {
    calls: Mutex<Vec<(String, ServiceStartMode)>>,
}

impl ServiceProvider for MockServiceProvider {
    fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError> {
        Ok(vec![])
    }

    fn set_start_mode(&self, name: &str, mode: ServiceStartMode) -> Result<(), CoreError> {
        self.calls
            .lock()
            .expect("lock")
            .push((name.to_string(), mode));
        Ok(())
    }
}

#[derive(Clone)]
struct MockStartupProvider {
    items: Arc<Mutex<Vec<StartupItem>>>,
}

impl MockStartupProvider {
    fn new() -> Self {
        Self {
            items: Arc::new(Mutex::new(vec![StartupItem {
                id: "RegistryHkcu|HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run|FooApp"
                    .into(),
                name: "FooApp".into(),
                command: "C:\\Foo\\foo.exe".into(),
                location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".into(),
                source: StartupSource::RegistryHkcu,
                enabled: true,
                risk_level: RiskLevel::Safe,
                impact_note: "Per-user app".into(),
            }])),
        }
    }

    fn enabled(&self, id: &str) -> bool {
        self.items
            .lock()
            .expect("lock")
            .iter()
            .find(|i| i.id == id)
            .expect("item exists")
            .enabled
    }
}

impl StartupProvider for MockStartupProvider {
    fn list_startup_items(&self) -> Result<Vec<StartupItem>, CoreError> {
        Ok(self.items.lock().expect("lock").clone())
    }

    fn set_startup_enabled(&self, item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        let mut items = self.items.lock().expect("lock");
        let it = items
            .iter_mut()
            .find(|i| i.id == item.id)
            .ok_or_else(|| CoreError::Validation(item.id.clone()))?;
        it.enabled = enabled;
        Ok(())
    }
}

struct StartupRollback(MockStartupProvider);

impl RollbackExecutor for StartupRollback {
    fn revert_action(&self, record: &ActionRecord) -> Result<(), CoreError> {
        let before = record.before_value.as_bool().unwrap_or(true);
        let items = self.0.list_startup_items()?;
        let item = items
            .into_iter()
            .find(|i| i.id == record.target)
            .ok_or_else(|| CoreError::Validation(record.target.clone()))?;
        self.0.set_startup_enabled(&item, before)
    }
}

struct NoRestorePoint;
impl RestorePointProvider for NoRestorePoint {
    fn create_restore_point(&self, desc: &str) -> Result<RestorePointResult, CoreError> {
        Ok(RestorePointResult::skipped(desc, "mock", "mock"))
    }
}

struct NoRegistryBackup;
impl RegistryBackupProvider for NoRegistryBackup {
    fn export_key(&self, _key: &str, _dest: &Path) -> Result<(), CoreError> {
        Ok(())
    }
    fn import_file(&self, _reg: &Path) -> Result<(), CoreError> {
        Ok(())
    }
}

struct MockBrowserChecker(Vec<String>);
impl BrowserProcessChecker for MockBrowserChecker {
    fn running_browsers(&self) -> Vec<String> {
        self.0.clone()
    }
}

// ---------- Helpers ----------

fn write_bytes(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, vec![b'x'; bytes]).expect("write");
}

struct Fixture {
    _dir: TempDir,
    temp: PathBuf,
    browser: PathBuf,
    shader: PathBuf,
    paths: CategoryPaths,
}

fn fixture() -> Fixture {
    let dir = TempDir::new().expect("tempdir");
    let temp = dir.path().join("win_temp");
    let browser = dir.path().join("browser_cache");
    let shader = dir.path().join("dx_shader");
    for i in 0..8 {
        write_bytes(&temp.join(format!("sub/t{i}.tmp")), 100);
    }
    write_bytes(&browser.join("c1.bin"), 50);
    write_bytes(&shader.join("s1.bin"), 10);
    let paths = CategoryPaths {
        windows_temp: vec![temp.clone()],
        windows_update_cache: vec![],
        directx_shader_cache: vec![shader.clone()],
        browser_cache: vec![browser.clone()],
        recycle_bin: vec![],
        crash_dumps_logs: vec![],
    };
    Fixture {
        _dir: dir,
        temp,
        browser,
        shader,
        paths,
    }
}

fn chrome() -> MockBrowserChecker {
    MockBrowserChecker(vec!["chrome.exe".into()])
}

// ---------- 1. Services whitelist ----------

#[test]
fn services_whitelist_blocks_protected_allows_safe() {
    let p = MockServiceProvider::default();
    for name in ["WinDefend", "BFE", "AudioSrv", "wuauserv", "RpcSs"] {
        assert!(is_protected_service(name), "{name}");
        let r = safe_set_start_mode(&p, name, ServiceStartMode::Disabled);
        assert!(matches!(r, Err(CoreError::PermissionDenied(_))), "{name}: {r:?}");
    }
    assert!(p.calls.lock().expect("lock").is_empty());
    for name in ["DiagTrack", "SysMain"] {
        assert!(!is_protected_service(name));
        safe_set_start_mode(&p, name, ServiceStartMode::Manual).expect("allowed");
    }
    assert_eq!(p.calls.lock().expect("lock").len(), 2);
}

// ---------- 2. Startup toggle + SafetyManager rollback ----------

#[test]
fn startup_toggle_recorded_and_rolled_back() {
    let root = TempDir::new().expect("tempdir");
    let paths = AppPaths::from_root(root.path().to_path_buf());
    let safety = SafetyManager::new(paths, NoRegistryBackup, NoRestorePoint);
    let session = safety.begin_session("Startup toggle", false).expect("session");

    let provider = MockStartupProvider::new();
    let item = provider.list_startup_items().expect("list").pop().expect("item");

    provider.set_startup_enabled(&item, false).expect("disable");
    assert!(!provider.enabled(&item.id));

    let rec = safety
        .record_action(
            session.session_id,
            NewAction {
                module: ModuleId::StartupServices,
                target: item.id.clone(),
                action_type: ActionType::StartupToggle,
                risk_level: RiskLevel::Safe,
                description: "Disable FooApp".into(),
                before_value: serde_json::json!(true),
                after_value: serde_json::json!(false),
                reg_backup_path: None,
            },
        )
        .expect("record");

    let report = safety
        .rollback_action(rec.action_id, &StartupRollback(provider.clone()))
        .expect("rollback");
    assert!(report.is_all_succeeded());
    assert!(provider.enabled(&item.id));
}

// ---------- 3. scan_junk dry-run ----------

#[test]
fn scan_junk_is_dry_run_with_correct_stats() {
    let f = fixture();
    let items = scan_junk(&f.paths, &chrome(), &CancellationToken::new()).expect("scan");

    let temp = items
        .iter()
        .find(|i| i.category == JunkCategoryId::WindowsTemp)
        .expect("temp");
    assert_eq!(temp.file_count, 8);
    assert_eq!(temp.total_bytes, 800);
    assert!(temp.sample_paths.len() <= 5);

    let br = items
        .iter()
        .find(|i| i.category == JunkCategoryId::BrowserCache)
        .expect("browser");
    assert_eq!((br.file_count, br.total_bytes), (1, 50));
    assert!(br.browser_running_warning.is_some());

    let dx = items
        .iter()
        .find(|i| i.category == JunkCategoryId::DirectXShaderCache)
        .expect("shader");
    assert_eq!((dx.file_count, dx.total_bytes), (1, 10));

    // Dry-run must not delete anything.
    assert!(f.temp.join("sub/t0.tmp").exists());
    assert!(f.browser.join("c1.bin").exists());
    assert!(f.shader.join("s1.bin").exists());
}

// ---------- 4. clean_junk ----------

#[test]
fn clean_junk_only_selected_category_keeps_root() {
    let f = fixture();
    let cancel = CancellationToken::new();
    let items = scan_junk(&f.paths, &chrome(), &cancel).expect("scan");
    let report = clean_junk(&items, &[JunkCategoryId::WindowsTemp], &cancel).expect("clean");

    assert!(!report.cancelled);
    assert_eq!(report.deleted_files, 8);
    assert_eq!(report.freed_bytes, 800);
    assert!(f.temp.is_dir(), "root dir must be kept");
    assert!(!f.temp.join("sub/t0.tmp").exists());
    assert!(f.shader.join("s1.bin").exists());
    assert!(f.browser.join("c1.bin").exists());
}

#[cfg(windows)]
#[test]
fn clean_junk_skips_locked_file_without_crash() {
    use std::os::windows::fs::OpenOptionsExt;

    let f = fixture();
    let locked_path = f.temp.join("locked.tmp");
    write_bytes(&locked_path, 20);
    let _guard = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&locked_path)
        .expect("open exclusive");

    let cancel = CancellationToken::new();
    let items = scan_junk(&f.paths, &chrome(), &cancel).expect("scan");
    let report = clean_junk(&items, &[JunkCategoryId::WindowsTemp], &cancel).expect("clean");

    assert!(report.skipped_locked >= 1);
    assert!(locked_path.exists());
}

// ---------- 5. Cancellation ----------

#[test]
fn scan_cancelled_before_start_returns_err() {
    let f = fixture();
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        scan_junk(&f.paths, &chrome(), &cancel),
        Err(CoreError::Cancelled)
    ));
}

#[test]
fn clean_cancelled_sets_report_flag_and_keeps_files() {
    let f = fixture();
    let items = scan_junk(&f.paths, &chrome(), &CancellationToken::new()).expect("scan");
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(cancel.is_cancelled());
    let report = clean_junk(&items, &[JunkCategoryId::WindowsTemp], &cancel).expect("clean");
    assert!(report.cancelled);
    assert!(f.temp.join("sub/t0.tmp").exists());
}
