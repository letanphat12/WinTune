//! Windows System Restore point creation via PowerShell `Checkpoint-Computer`.

use serde::{Deserialize, Serialize};

use crate::core::models::CoreError;

const DEFAULT_DESCRIPTION: &str = "WinTune Studio";
const MAX_DESCRIPTION_LEN: usize = 200;

/// Outcome of a restore point attempt. `created == false` is not an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePointResult {
    pub created: bool,
    pub description: String,
    pub warning: Option<String>,
    pub remediation: Option<String>,
}

impl RestorePointResult {
    pub fn success(description: impl Into<String>) -> Self {
        Self {
            created: true,
            description: description.into(),
            warning: None,
            remediation: None,
        }
    }

    pub fn skipped(
        description: impl Into<String>,
        warning: impl Into<String>,
        remediation: impl Into<String>,
    ) -> Self {
        Self {
            created: false,
            description: description.into(),
            warning: Some(warning.into()),
            remediation: Some(remediation.into()),
        }
    }
}

/// Hides the PowerShell call behind a trait so tests can use a mock.
pub trait RestorePointProvider: Send + Sync {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError>;
}

/// Strips control chars, normalises smart single quotes, trims and caps length.
pub fn sanitize_description(description: &str) -> String {
    let cleaned: String = description
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let capped: String = cleaned.trim().chars().take(MAX_DESCRIPTION_LEN).collect();
    if capped.is_empty() {
        DEFAULT_DESCRIPTION.to_string()
    } else {
        capped
    }
}

/// Builds the PowerShell script. `description` must already be sanitized.
pub fn build_script(description: &str) -> String {
    let escaped = description.replace('\'', "''");
    format!(
        "$ErrorActionPreference = 'Stop'; \
         try {{ \
           Checkpoint-Computer -Description '{escaped}' -RestorePointType 'MODIFY_SETTINGS' \
             -WarningAction SilentlyContinue -WarningVariable wtsWarn; \
           if ($wtsWarn) {{ Write-Output ('WTS_WARN:' + ($wtsWarn -join ' ')); exit 3 }}; \
           Write-Output 'WTS_OK'; exit 0 \
         }} catch {{ Write-Output ('WTS_ERR:' + $_.Exception.Message); exit 2 }}"
    )
}

/// Maps a failure message to a user-facing `(warning, remediation)` pair.
pub fn classify_failure(message: &str) -> (String, String) {
    let lower = message.to_lowercase();
    if lower.contains("1440") || lower.contains("past 24") || lower.contains("already been created") {
        (
            "A restore point was already created in the last 24 hours, so Windows skipped a new one."
                .to_string(),
            "Continue using the existing restore point, or try again after 24 hours. Registry backups are still taken for every change."
                .to_string(),
        )
    } else if (lower.contains("access") && lower.contains("denied"))
        || lower.contains("administrator")
        || lower.contains("privilege")
        || lower.contains("0x80070005")
    {
        (
            "Creating a restore point requires Administrator rights.".to_string(),
            "Restart WinTune Studio as Administrator to enable restore points.".to_string(),
        )
    } else if lower.contains("disabled")
        || lower.contains("turned off")
        || lower.contains("not enabled")
        || lower.contains("service cannot be started")
        || lower.contains("0x80070422")
    {
        (
            "System Restore is disabled on this computer.".to_string(),
            "Open System Properties > System Protection, select the system drive, click Configure and turn on system protection."
                .to_string(),
        )
    } else {
        (
            format!("Could not create a restore point: {message}"),
            "Make sure System Protection is enabled and the app runs as Administrator, then try again."
                .to_string(),
        )
    }
}

/// Base64 encoding (for `powershell -EncodedCommand`).
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = (u32::from(chunk[0]) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Encodes a script as UTF-16LE Base64, the format `-EncodedCommand` expects.
pub fn encode_command(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64_encode(&bytes)
}

/// Real implementation that runs `Checkpoint-Computer` in a hidden PowerShell.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsRestorePointProvider;

impl WindowsRestorePointProvider {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
impl RestorePointProvider for WindowsRestorePointProvider {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let desc = sanitize_description(description);
        let encoded = encode_command(&build_script(&desc));

        let output = match std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
                &encoded,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            Ok(output) => output,
            Err(e) => {
                let (warning, remediation) =
                    classify_failure(&format!("failed to start PowerShell: {e}"));
                return Ok(RestorePointResult::skipped(desc, warning, remediation));
            }
        };

        let stdout = String::from_utf8_lossy(&output.stdout);
        if output.status.success() && stdout.contains("WTS_OK") {
            return Ok(RestorePointResult::success(desc));
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let message = stdout
            .lines()
            .map(str::trim)
            .find_map(|l| l.strip_prefix("WTS_WARN:").or_else(|| l.strip_prefix("WTS_ERR:")))
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .or_else(|| (!stderr.is_empty()).then_some(stderr))
            .unwrap_or_else(|| {
                format!("PowerShell exited with code {:?}", output.status.code())
            });

        tracing::warn!(%message, "restore point not created");
        let (warning, remediation) = classify_failure(&message);
        Ok(RestorePointResult::skipped(desc, warning, remediation))
    }
}

#[cfg(not(windows))]
impl RestorePointProvider for WindowsRestorePointProvider {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        Ok(RestorePointResult::skipped(
            sanitize_description(description),
            "System Restore is only available on Windows.",
            "No action needed; registry backups are used instead.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_known_vectors() {
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert_eq!(base64_encode(b""), "");
    }

    #[test]
    fn description_sanitized_and_escaped() {
        assert_eq!(sanitize_description("  \n "), DEFAULT_DESCRIPTION);
        let d = sanitize_description("It\u{2019}s\r\nok");
        assert_eq!(d, "It's  ok");
        assert!(build_script(&d).contains("-Description 'It''s  ok'"));
        assert_eq!(sanitize_description(&"x".repeat(500)).len(), MAX_DESCRIPTION_LEN);
    }

    #[test]
    fn failure_classification() {
        let (w, _) = classify_failure("A new system restore point cannot be created because one has already been created within the past 1440 minutes.");
        assert!(w.contains("24 hours"));
        let (w, _) = classify_failure("Access is denied. 0x80070005");
        assert!(w.contains("Administrator"));
        let (w, _) = classify_failure("The service cannot be started, either because it is disabled");
        assert!(w.contains("disabled"));
        let (w, _) = classify_failure("weird");
        assert!(w.contains("weird"));
    }

    #[test]
    fn result_serde_roundtrip() {
        let r = RestorePointResult::skipped("d", "w", "r");
        let json = serde_json::to_string(&r).expect("serialize");
        let back: RestorePointResult = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(r, back);
        assert!(!back.created);
    }
}
