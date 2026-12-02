//! T03 tests: protected whitelist, config validation, mock optimizer, auto-clean
//! threshold + cooldown, Quick Health Score. Không chạm Win32 thật.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use wintune_core::adapters::windows::memory::{
    is_protected_process, AutoCleanConfig, MemoryAutoCleaner, MemoryCleanResult,
    MemoryOptimizerProvider, ProcessMemInfo,
};
use wintune_core::adapters::windows::telemetry::TelemetrySnapshot;
use wintune_core::core::health::{compute_health_report, HealthGrade, QuickHealthInput};
use wintune_core::core::models::CoreError;

const STANDBY_MB: u64 = 512;

#[derive(Clone)]
struct MockMemoryOptimizerProvider {
    processes: Vec<ProcessMemInfo>,
    clean_calls: Arc<AtomicUsize>,
}

impl MockMemoryOptimizerProvider {
    fn new() -> Self {
        let p = |pid: u32, name: &str, mem: u64| ProcessMemInfo {
            pid,
            name: name.to_string(),
            memory_mb: mem,
            is_protected: is_protected_process(name),
        };
        Self {
            processes: vec![
                p(4, "System", 200),
                p(600, "csrss.exe", 100),
                p(700, "lsass.exe", 80),
                p(1000, "chrome.exe", 1000),
                p(2000, "notepad.exe", 50),
            ],
            clean_calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn calls(&self) -> usize {
        self.clean_calls.load(Ordering::SeqCst)
    }
}

impl MemoryOptimizerProvider for MockMemoryOptimizerProvider {
    fn top_processes(
        &self,
        limit: usize,
        include_protected: bool,
    ) -> Result<Vec<ProcessMemInfo>, CoreError> {
        let mut v: Vec<_> = self
            .processes
            .iter()
            .filter(|p| include_protected || !p.is_protected)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb));
        v.truncate(limit);
        Ok(v)
    }

    fn optimize_memory(&self, purge_standby: bool) -> Result<MemoryCleanResult, CoreError> {
        self.clean_calls.fetch_add(1, Ordering::SeqCst);
        let mut freed: i64 = 0;
        let mut trimmed: u32 = 0;
        let mut skipped: u32 = 0;
        for p in &self.processes {
            if p.is_protected {
                skipped += 1;
            } else {
                freed += (p.memory_mb / 2) as i64;
                trimmed += 1;
            }
        }
        if purge_standby {
            freed += STANDBY_MB as i64;
        }
        let before = 4096;
        let after = before + freed as u64;
        Ok(MemoryCleanResult {
            before_available_mb: before,
            after_available_mb: after,
            freed_mb: freed,
            trimmed_processes: trimmed,
            skipped_protected: skipped,
            standby_purged: purge_standby,
            warnings: Vec::new(),
        })
    }
}

fn snapshot(total: u64, available: u64, plan: &str) -> TelemetrySnapshot {
    TelemetrySnapshot {
        ram_total_mb: total,
        ram_available_mb: available,
        ram_in_use_mb: total.saturating_sub(available),
        power_plan_name: plan.to_string(),
        ..Default::default()
    }
}

fn config(threshold: f32, cooldown: u64) -> AutoCleanConfig {
    AutoCleanConfig {
        enabled: true,
        threshold_free_pct: threshold,
        threshold_free_mb: 0,
        cooldown_secs: cooldown,
    }
}

#[test]
fn protected_processes_whitelist() {
    for n in ["csrss.exe", "LSASS.EXE", "svchost.exe", "MsMpEng.exe", "System"] {
        assert!(is_protected_process(n), "{n} phải được bảo vệ");
    }
    for n in ["chrome.exe", "notepad.exe"] {
        assert!(!is_protected_process(n), "{n} không được bảo vệ");
    }
}

#[test]
fn auto_clean_config_rejects_short_cooldown() {
    assert!(config(20.0, 10).validate().is_err());
    assert!(config(20.0, 29).validate().is_err());
    assert!(config(20.0, 30).validate().is_ok());
}

#[test]
fn mock_provider_freed_mb_and_protection() {
    let m = MockMemoryOptimizerProvider::new();

    let r = m.optimize_memory(false).expect("optimize");
    assert_eq!(r.freed_mb, 500 + 25);
    assert_eq!(r.trimmed_processes, 2);
    assert_eq!(r.skipped_protected, 3);
    assert!(!r.standby_purged);

    let r2 = m.optimize_memory(true).expect("optimize with standby");
    assert!(r2.standby_purged);
    assert_eq!(r2.freed_mb, 525 + STANDBY_MB as i64);

    let top_no_sys = m.top_processes(5, false).expect("top");
    assert_eq!(top_no_sys.len(), 2);
    assert_eq!(top_no_sys[0].name, "chrome.exe");

    let top_all = m.top_processes(5, true).expect("top all");
    assert_eq!(top_all.len(), 5);
}

#[test]
fn auto_cleaner_threshold_and_cooldown() {
    let mock = MockMemoryOptimizerProvider::new();
    let mut cleaner = MemoryAutoCleaner::new(config(20.0, 60));

    // RAM trống 50% > ngưỡng 20% -> không chạy
    let healthy = snapshot(16_000, 8_000, "Balanced");
    assert!(cleaner.maybe_clean(&mock, &healthy, 100).expect("ok").is_none());
    assert_eq!(mock.calls(), 0);

    // RAM trống 10% < ngưỡng -> chạy
    let low = snapshot(16_000, 1_600, "Balanced");
    let r = cleaner.maybe_clean(&mock, &low, 200).expect("ok");
    assert!(r.is_some());
    assert_eq!(mock.calls(), 1);

    // Trong cooldown (30s sau) -> không chạy lại
    assert!(cleaner.maybe_clean(&mock, &low, 230).expect("ok").is_none());
    assert_eq!(mock.calls(), 1);

    // Hết cooldown (60s+ sau lần chạy) -> chạy lại
    assert!(cleaner.maybe_clean(&mock, &low, 265).expect("ok").is_some());
    assert_eq!(mock.calls(), 2);
}

#[test]
fn auto_cleaner_rejects_invalid_config() {
    let mock = MockMemoryOptimizerProvider::new();
    let mut cleaner = MemoryAutoCleaner::new(config(20.0, 5));
    let low = snapshot(16_000, 1_600, "Balanced");
    assert!(cleaner.maybe_clean(&mock, &low, 1_000).is_err());
}

#[test]
fn health_report_healthy_machine_is_excellent() {
    let input = QuickHealthInput {
        telemetry: snapshot(16_384, 10_000, "High performance"),
        junk_bytes: 100 * 1024 * 1024,
        enabled_startup_count: 3,
    };
    let r = compute_health_report(&input);
    assert!(r.score <= 100);
    assert!(r.score >= 90);
    assert_eq!(r.grade, HealthGrade::Excellent);
    assert!(r.issues.is_empty());
}

#[test]
fn health_report_unhealthy_machine_scores_low() {
    let input = QuickHealthInput {
        telemetry: snapshot(16_384, 800, "Power saver"),
        junk_bytes: 8 * 1024 * 1024 * 1024,
        enabled_startup_count: 25,
    };
    let r = compute_health_report(&input);
    assert!(r.score <= 100);
    assert!(r.score < 50);
    assert_eq!(r.grade, HealthGrade::NeedsAttention);
    assert_eq!(r.issues.len(), 4);
    assert!(!r.recommendations.is_empty());

    let healthy = compute_health_report(&QuickHealthInput {
        telemetry: snapshot(16_384, 10_000, "High performance"),
        junk_bytes: 0,
        enabled_startup_count: 0,
    });
    assert!(healthy.score > r.score);
}

#[test]
fn health_report_zero_total_ram_stays_in_range() {
    let r = compute_health_report(&QuickHealthInput {
        telemetry: snapshot(0, 0, ""),
        junk_bytes: u64::MAX,
        enabled_startup_count: usize::MAX,
    });
    assert!(r.score <= 100);
    assert!(!r.issues.is_empty());
}
