//! Quản lý Windows Power Plan thông qua `powercfg.exe`.
//!
//! Mọi GUID đi vào command line đều được kiểm tra bằng [`validate_guid`]
//! để chặn command injection. Phần parse output không phụ thuộc ngôn ngữ
//! hiển thị: chỉ dựa vào GUID 36 ký tự, phần `(<name>)` và dấu `*` cuối dòng.

use serde::{Deserialize, Serialize};

use crate::core::models::CoreError;

pub const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const GUID_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const GUID_POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
pub const GUID_ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

const GUID_LEN: usize = 36;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerPlanInfo {
    pub guid: String,
    pub name: String,
    pub is_active: bool,
}

/// Kiểm tra chuỗi có đúng định dạng UUID `8-4-4-4-12` (hex) hay không.
fn is_guid(s: &str) -> bool {
    s.len() == GUID_LEN
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// Tìm GUID đầu tiên trong dòng, trả về (byte offset, guid).
fn find_guid(line: &str) -> Option<(usize, &str)> {
    line.char_indices().find_map(|(i, _)| {
        line.get(i..i + GUID_LEN)
            .filter(|candidate| is_guid(candidate))
            .map(|candidate| (i, candidate))
    })
}

/// Parse output của `powercfg /list` (hoặc `/getactivescheme`, `/duplicatescheme`).
pub fn parse_powercfg_list(stdout: &str) -> Vec<PowerPlanInfo> {
    stdout
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (idx, guid) = find_guid(line)?;
            let rest = &line[idx + GUID_LEN..];

            let name = match (rest.find('('), rest.rfind(')')) {
                (Some(open), Some(close)) if close > open => rest[open + 1..close].trim().to_string(),
                _ => String::new(),
            };

            Some(PowerPlanInfo {
                guid: guid.to_ascii_lowercase(),
                name,
                is_active: rest.trim_end().ends_with('*'),
            })
        })
        .collect()
}

/// Kiểm tra GUID hợp lệ (`8-4-4-4-12` hex), trả về dạng lowercase đã trim.
pub fn validate_guid(guid: &str) -> Result<String, CoreError> {
    let trimmed = guid.trim();
    if is_guid(trimmed) {
        Ok(trimmed.to_ascii_lowercase())
    } else {
        Err(CoreError::Validation(format!("Invalid power plan GUID: {guid:?}")))
    }
}

pub trait PowerCfgProvider: Send + Sync {
    fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError>;
    fn active_plan(&self) -> Result<PowerPlanInfo, CoreError>;
    fn set_active_plan(&self, guid: &str) -> Result<(), CoreError>;
    /// `Some(guid)` nếu Ultimate Performance đã có / vừa được tạo,
    /// `Ok(None)` nếu hệ thống không hỗ trợ (vd. Modern Standby).
    fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsPowerCfgProvider;

impl WindowsPowerCfgProvider {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use super::*;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Chạy `powercfg.exe` với các tham số cố định (không qua shell).
    fn run_powercfg(args: &[&str]) -> Result<String, CoreError> {
        let output = Command::new("powercfg.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(CoreError::Io)?;

        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(stdout);
        }

        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = match stderr.trim() {
            "" => stdout.trim().to_string(),
            err => err.to_string(),
        };
        let exit_code = output.status.code().unwrap_or(-1);

        Err(CoreError::Win32 {
            api: "powercfg.exe".into(),
            code: exit_code as _,
            message,
        })
    }

    impl PowerCfgProvider for WindowsPowerCfgProvider {
        fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError> {
            run_powercfg(&["/list"]).map(|out| parse_powercfg_list(&out))
        }

        fn active_plan(&self) -> Result<PowerPlanInfo, CoreError> {
            let out = run_powercfg(&["/getactivescheme"])?;
            parse_powercfg_list(&out)
                .into_iter()
                .next()
                .map(|plan| PowerPlanInfo { is_active: true, ..plan })
                .ok_or_else(|| {
                    CoreError::Validation("Unable to parse active power plan from powercfg output".into())
                })
        }

        fn set_active_plan(&self, guid: &str) -> Result<(), CoreError> {
            let guid = validate_guid(guid)?;
            run_powercfg(&["/setactive", &guid]).map(|_| ())
        }

        fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError> {
            let existing = self.list_plans()?.into_iter().find(|plan| {
                plan.guid == GUID_ULTIMATE_PERFORMANCE
                    || plan.name.to_ascii_lowercase().contains("ultimate performance")
            });
            if let Some(plan) = existing {
                return Ok(Some(plan.guid));
            }

            // Modern Standby (S0) thường chặn plan này -> không crash, trả None.
            match run_powercfg(&["/duplicatescheme", GUID_ULTIMATE_PERFORMANCE]) {
                Ok(out) => Ok(parse_powercfg_list(&out).into_iter().next().map(|plan| plan.guid)),
                Err(CoreError::Win32 { .. }) => Ok(None),
                Err(err) => Err(err),
            }
        }
    }
}

#[cfg(not(windows))]
impl PowerCfgProvider for WindowsPowerCfgProvider {
    fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError> {
        Err(unsupported())
    }

    fn active_plan(&self) -> Result<PowerPlanInfo, CoreError> {
        Err(unsupported())
    }

    fn set_active_plan(&self, guid: &str) -> Result<(), CoreError> {
        validate_guid(guid)?;
        Err(unsupported())
    }

    fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError> {
        Ok(None)
    }
}

#[cfg(not(windows))]
fn unsupported() -> CoreError {
    CoreError::Validation("powercfg is only available on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN_LIST: &str = "\
Existing Power Schemes (* Active)
-----------------------------------
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *
Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)
Power Scheme GUID: a1841308-3541-4fab-bc81-f71556f20b4a  (Power saver)
";

    #[test]
    fn parses_english_list() {
        let plans = parse_powercfg_list(EN_LIST);
        assert_eq!(plans.len(), 3);
        assert_eq!(
            plans[0],
            PowerPlanInfo {
                guid: GUID_BALANCED.into(),
                name: "Balanced".into(),
                is_active: true,
            }
        );
        assert_eq!(plans[1].guid, GUID_HIGH_PERFORMANCE);
        assert_eq!(plans[1].name, "High performance");
        assert!(!plans[1].is_active);
        assert_eq!(plans[2].guid, GUID_POWER_SAVER);
    }

    #[test]
    fn parses_localized_list_and_crlf() {
        let out = "Esquemas de energía existentes (* Activo)\r\n\
GUID del esquema de energía: 8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C  (Alto rendimiento)\r\n\
GUID de mode de gestion de l'alimentation : e9a42b02-d5df-448d-aa00-03f14749eb61  (Performances optimales (copie)) *\r\n";
        let plans = parse_powercfg_list(out);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].guid, GUID_HIGH_PERFORMANCE);
        assert_eq!(plans[0].name, "Alto rendimiento");
        assert!(!plans[0].is_active);
        assert_eq!(plans[1].guid, GUID_ULTIMATE_PERFORMANCE);
        assert_eq!(plans[1].name, "Performances optimales (copie)");
        assert!(plans[1].is_active);
    }

    #[test]
    fn parses_active_scheme_and_ignores_garbage() {
        let plans = parse_powercfg_list(
            "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\n",
        );
        assert_eq!(plans.len(), 1);
        assert!(!plans[0].is_active);

        assert!(parse_powercfg_list("").is_empty());
        assert!(parse_powercfg_list("no guid here\n12345678-1234-1234-1234-12345678901\n").is_empty());
    }

    #[test]
    fn validate_guid_accepts_valid() {
        assert_eq!(validate_guid(GUID_BALANCED).ok().as_deref(), Some(GUID_BALANCED));
        assert_eq!(
            validate_guid("  8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C ").ok().as_deref(),
            Some(GUID_HIGH_PERFORMANCE)
        );
    }

    #[test]
    fn validate_guid_rejects_invalid_and_injection() {
        for bad in [
            "",
            "not-a-guid",
            "381b4222-f694-41f0-9685-ff5bb260df2",
            "381b4222-f694-41f0-9685-ff5bb260df2e0",
            "381b4222f694-41f0-9685-ff5bb260df2e-",
            "381b4222-f694-41f0-9685-ff5bb260dfzz",
            "381b4222-f694-41f0-9685-ff5bb260df2e & calc.exe",
            "381b4222-f694-41f0-9685-ff5bb260df2e;del",
            "{381b4222-f694-41f0-9685-ff5bb260df2e}",
        ] {
            assert!(
                matches!(validate_guid(bad), Err(CoreError::Validation(_))),
                "should reject {bad:?}"
            );
        }
    }
}
