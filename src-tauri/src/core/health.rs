//! Quick Health Scan: chấm điểm sức khỏe hệ thống 0–100 từ telemetry, rác và startup.

use serde::{Deserialize, Serialize};

use crate::adapters::windows::telemetry::TelemetrySnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthGrade {
    Excellent,
    Good,
    Fair,
    NeedsAttention,
}

impl HealthGrade {
    pub fn from_score(score: u8) -> Self {
        match score {
            90..=100 => HealthGrade::Excellent,
            75..=89 => HealthGrade::Good,
            50..=74 => HealthGrade::Fair,
            _ => HealthGrade::NeedsAttention,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuickHealthInput {
    pub telemetry: TelemetrySnapshot,
    pub junk_bytes: u64,
    pub enabled_startup_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickHealthReport {
    pub score: u8,
    pub grade: HealthGrade,
    pub issues: Vec<String>,
    pub recommendations: Vec<String>,
}

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

pub fn compute_health_report(input: &QuickHealthInput) -> QuickHealthReport {
    let mut score: i32 = 100;
    let mut issues = Vec::new();
    let mut recs = Vec::new();
    let t = &input.telemetry;

    // 1) RAM trống
    let total = t.ram_total_mb as f64;
    if total <= 0.0 {
        score -= 10;
        issues.push("Không đọc được tổng dung lượng RAM.".to_string());
        recs.push("Chạy lại Quick Scan với quyền phù hợp để đọc thông số RAM.".to_string());
    } else {
        let free_pct = (t.ram_available_mb as f64 / total * 100.0).clamp(0.0, 100.0);
        let penalty = if free_pct < 10.0 {
            35
        } else if free_pct < 20.0 {
            20
        } else if free_pct < 30.0 {
            10
        } else {
            0
        };
        if penalty > 0 {
            score -= penalty;
            issues.push(format!("RAM trống thấp: chỉ còn {:.1}% khả dụng.", free_pct));
            recs.push(
                "Dùng RAM Optimizer để dọn Working Set/Standby List và đóng ứng dụng nặng không dùng."
                    .to_string(),
            );
        }
    }

    // 2) File rác
    let junk = input.junk_bytes;
    let penalty = if junk >= 5 * GB {
        25
    } else if junk >= 2 * GB {
        15
    } else if junk >= 500 * MB {
        5
    } else {
        0
    };
    if penalty > 0 {
        score -= penalty;
        issues.push(format!(
            "Có khoảng {:.2} GB file rác/cache có thể dọn.",
            junk as f64 / GB as f64
        ));
        recs.push(
            "Chạy Junk & Cache Cleaner (xem trước bằng Dry-run) để giải phóng dung lượng."
                .to_string(),
        );
    }

    // 3) Ứng dụng khởi động cùng Windows
    let n = input.enabled_startup_count;
    let penalty = if n > 15 {
        20
    } else if n > 10 {
        12
    } else if n > 5 {
        5
    } else {
        0
    };
    if penalty > 0 {
        score -= penalty;
        issues.push(format!("Có {} ứng dụng khởi động cùng Windows.", n));
        recs.push(
            "Tắt bớt ứng dụng không cần thiết trong Startup Manager để khởi động nhanh hơn."
                .to_string(),
        );
    }

    // 4) Power plan
    let plan = t.power_plan_name.to_lowercase();
    let is_saver = plan.contains("saver") || plan.contains("tiết kiệm");
    let is_perf = plan.contains("high performance")
        || plan.contains("ultimate")
        || plan.contains("hiệu suất");
    if is_saver {
        score -= 15;
        issues.push(format!(
            "Đang dùng gói nguồn tiết kiệm điện ({}).",
            t.power_plan_name
        ));
        recs.push(
            "Chuyển sang Balanced hoặc High Performance khi cắm sạc để máy mượt hơn."
                .to_string(),
        );
    } else if !is_perf {
        score -= 5;
        let name = if t.power_plan_name.trim().is_empty() {
            "không xác định".to_string()
        } else {
            t.power_plan_name.clone()
        };
        issues.push(format!("Gói nguồn hiện tại chưa tối ưu hiệu năng ({}).", name));
        recs.push(
            "Cân nhắc dùng High Performance/Ultimate Performance khi cần hiệu năng cao."
                .to_string(),
        );
    }

    let score = score.clamp(0, 100) as u8;
    QuickHealthReport {
        score,
        grade: HealthGrade::from_score(score),
        issues,
        recommendations: recs,
    }
}
