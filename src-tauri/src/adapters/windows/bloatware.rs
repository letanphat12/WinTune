//! AppX Bloatware Manager: lists pre-installed UWP/Store apps with risk ratings
//! and blocks removal of protected Windows core packages.

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::core::models::{CoreError, RiskLevel};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Hard-coded protected AppX package prefixes/names that must NEVER be removed.
pub const PROTECTED_APPX_PREFIXES: &[&str] = &[
    "microsoft.windowsstore",
    "microsoft.storepurchaseapp",
    "microsoft.desktopappinstaller",
    "microsoft.windowsterminal",
    "microsoft.windowscalculator",
    "microsoft.windowsnotepad",
    "microsoft.sechealthui",
    "microsoft.windowsdefender",
    "microsoft.vclibs",
    "microsoft.net.native",
    "microsoft.ui.xaml",
    "microsoft.windowsappruntime",
    "microsoft.windows.shellexperiencehost",
    "microsoft.windows.startmenuexperiencehost",
    "microsoft.aad.brokerplugin",
    "microsoft.accountscontrol",
    "microsoft.windows.search",
    "microsoft.windows.cloudexperiencehost",
    "microsoft.windows.contentdeliverymanager",
    "microsoft.edgewebview2",
    "microsoft.microsoftedge",
    "microsoft.webview2",
    "microsoft.paint",
    "microsoft.screensketch",
    "microsoft.photos",
    "microsoft.windows.photos",
    "microsoft.heifimageextension",
    "microsoft.hevcvideoextension",
    "microsoft.vp9videoextensions",
    "microsoft.webpimageextension",
    "microsoft.webmediaextensions",
    "microsoft.av1videoextension",
    "microsoft.rawimageextension",
    "microsoft.languageexperiencepack",
    "windows.immersivecontrolpanel",
    "windows.printdialog",
    "windows.cbspreview",
    "microsoftwindows.client",
    "microsoftwindows.undockeddevkit",
    "nvidia",
    "intel",
    "amd",
    "realtek",
];

#[derive(Debug, Clone, Copy)]
pub struct CuratedAppx {
    pub name: &'static str,
    pub display_name: &'static str,
    pub risk_level: RiskLevel,
    pub description: &'static str,
}

pub const CURATED_BLOATWARE: &[CuratedAppx] = &[
    CuratedAppx {
        name: "Clipchamp.Clipchamp",
        display_name: "Microsoft Clipchamp",
        risk_level: RiskLevel::Safe,
        description: "Trình chỉnh sửa video cơ bản cài sẵn của Microsoft.",
    },
    CuratedAppx {
        name: "Microsoft.BingNews",
        display_name: "Microsoft News",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng đọc tin tức MSN/Bing.",
    },
    CuratedAppx {
        name: "Microsoft.BingWeather",
        display_name: "MSN Weather",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng dự báo thời tiết cài sẵn.",
    },
    CuratedAppx {
        name: "Microsoft.BingFinance",
        display_name: "MSN Money",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng theo dõi tài chính/chứng khoán MSN.",
    },
    CuratedAppx {
        name: "Microsoft.BingSports",
        display_name: "MSN Sports",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng tin thể thao MSN.",
    },
    CuratedAppx {
        name: "Microsoft.MicrosoftSolitaireCollection",
        display_name: "Solitaire & Casual Games",
        risk_level: RiskLevel::Safe,
        description: "Bộ game bài Solitaire kèm quảng cáo.",
    },
    CuratedAppx {
        name: "Microsoft.549981C3F5F10",
        display_name: "Cortana",
        risk_level: RiskLevel::Safe,
        description: "Trợ lý ảo Cortana cũ (đã ngừng hỗ trợ).",
    },
    CuratedAppx {
        name: "Microsoft.GetHelp",
        display_name: "Get Help",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng hỗ trợ trực tuyến Microsoft.",
    },
    CuratedAppx {
        name: "Microsoft.Getstarted",
        display_name: "Tips (Get Started)",
        risk_level: RiskLevel::Safe,
        description: "Mẹo sử dụng Windows cài sẵn.",
    },
    CuratedAppx {
        name: "Microsoft.MixedReality.Portal",
        display_name: "Mixed Reality Portal",
        risk_level: RiskLevel::Safe,
        description: "Cổng thực tế ảo hỗn hợp Windows Mixed Reality.",
    },
    CuratedAppx {
        name: "Microsoft.People",
        display_name: "Microsoft People",
        risk_level: RiskLevel::Safe,
        description: "Danh bạ Microsoft People cũ.",
    },
    CuratedAppx {
        name: "Microsoft.SkypeApp",
        display_name: "Skype",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng gọi video Skype cài sẵn.",
    },
    CuratedAppx {
        name: "Microsoft.WindowsFeedbackHub",
        display_name: "Feedback Hub",
        risk_level: RiskLevel::Safe,
        description: "Công cụ gửi phản hồi & chẩn đoán về Microsoft.",
    },
    CuratedAppx {
        name: "Microsoft.MicrosoftOfficeHub",
        display_name: "Microsoft 365 (Office Hub)",
        risk_level: RiskLevel::Safe,
        description: "Cổng quảng bá Microsoft 365 web.",
    },
    CuratedAppx {
        name: "Microsoft.Todos",
        display_name: "Microsoft To Do",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng quản lý công việc Microsoft To Do.",
    },
    CuratedAppx {
        name: "Microsoft.PowerAutomateDesktop",
        display_name: "Power Automate Desktop",
        risk_level: RiskLevel::Safe,
        description: "Công cụ tự động hóa quy trình Power Automate.",
    },
    CuratedAppx {
        name: "MicrosoftCorporationII.QuickAssist",
        display_name: "Quick Assist",
        risk_level: RiskLevel::Moderate,
        description: "Hỗ trợ điều khiển từ xa Quick Assist.",
    },
    CuratedAppx {
        name: "Microsoft.OutlookForWindows",
        display_name: "Outlook (New)",
        risk_level: RiskLevel::Moderate,
        description: "Ứng dụng Outlook nền WebView2 mới.",
    },
    CuratedAppx {
        name: "Microsoft.Windows.DevHome",
        display_name: "Dev Home",
        risk_level: RiskLevel::Safe,
        description: "Bảng điều khiển lập trình viên cài sẵn trên Windows 11.",
    },
    CuratedAppx {
        name: "Microsoft.YourPhone",
        display_name: "Phone Link",
        risk_level: RiskLevel::Moderate,
        description: "Liên kết điện thoại Android/iOS với PC.",
    },
    CuratedAppx {
        name: "Microsoft.ZuneMusic",
        display_name: "Windows Media Player",
        risk_level: RiskLevel::Moderate,
        description: "Trình phát nhạc/video Media Player mặc định.",
    },
    CuratedAppx {
        name: "Microsoft.ZuneVideo",
        display_name: "Movies & TV",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng xem phim/TV của Microsoft.",
    },
    CuratedAppx {
        name: "Microsoft.WindowsSoundRecorder",
        display_name: "Sound Recorder",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng ghi âm mặc định.",
    },
    CuratedAppx {
        name: "Microsoft.GamingApp",
        display_name: "Xbox App",
        risk_level: RiskLevel::Moderate,
        description: "Ứng dụng Xbox / PC Game Pass.",
    },
    CuratedAppx {
        name: "Microsoft.XboxGamingOverlay",
        display_name: "Xbox Game Bar",
        risk_level: RiskLevel::Moderate,
        description: "Thanh overlay quay màn hình/hiệu năng Xbox Game Bar.",
    },
    CuratedAppx {
        name: "Microsoft.Xbox.TCUI",
        display_name: "Xbox TCUI",
        risk_level: RiskLevel::Moderate,
        description: "Giao diện cộng đồng Xbox Live.",
    },
    CuratedAppx {
        name: "Microsoft.XboxSpeechToTextOverlay",
        display_name: "Xbox Speech To Text",
        risk_level: RiskLevel::Safe,
        description: "Chuyển giọng nói thành văn bản trong game Xbox.",
    },
    CuratedAppx {
        name: "Microsoft.BingSearch",
        display_name: "Microsoft Bing Search",
        risk_level: RiskLevel::Safe,
        description: "Tích hợp tìm kiếm web Bing trong Windows Search.",
    },
    CuratedAppx {
        name: "MicrosoftWindows.Client.WebExperience",
        display_name: "Windows Web Experience Pack (Widgets)",
        risk_level: RiskLevel::Moderate,
        description: "Gói chạy bảng Widgets và tin tức trên Taskbar Windows 11.",
    },
    CuratedAppx {
        name: "Microsoft.Copilot",
        display_name: "Microsoft Copilot",
        risk_level: RiskLevel::Safe,
        description: "Ứng dụng trợ lý AI Copilot cài sẵn.",
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppxPackageItem {
    pub name: String,
    pub package_full_name: String,
    pub display_name: String,
    pub version: String,
    pub publisher: String,
    pub risk_level: RiskLevel,
    pub is_protected: bool,
    pub is_curated_bloat: bool,
    pub description: String,
}

pub fn is_protected_appx(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    PROTECTED_APPX_PREFIXES
        .iter()
        .any(|p| lower == *p || lower.starts_with(p))
}

pub fn curated_appx(name: &str) -> Option<&'static CuratedAppx> {
    CURATED_BLOATWARE
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name.trim()))
}

pub fn validate_package_name(name: &str) -> Result<(), CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(CoreError::Validation(format!(
            "tên gói AppX không hợp lệ: `{name}`"
        )));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
    {
        return Err(CoreError::Validation(format!(
            "tên gói AppX chứa ký tự không an toàn: `{name}`"
        )));
    }
    Ok(())
}

pub trait AppxProvider: Send + Sync {
    fn list_packages(&self) -> Result<Vec<AppxPackageItem>, CoreError>;
    fn remove_package(&self, package_full_name: &str, name: &str) -> Result<(), CoreError>;
}

pub fn safe_remove_appx<P: AppxProvider>(
    provider: &P,
    package_full_name: &str,
    name: &str,
) -> Result<(), CoreError> {
    validate_package_name(name)?;
    validate_package_name(package_full_name)?;
    if is_protected_appx(name) {
        return Err(CoreError::ProtectedTarget(format!(
            "Gói hệ thống `{name}` nằm trong danh sách bảo vệ, không được phép gỡ bỏ."
        )));
    }
    provider.remove_package(package_full_name.trim(), name.trim())
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsAppxProvider;

impl WindowsAppxProvider {
    pub fn new() -> Self {
        Self
    }
}

#[derive(Debug, Deserialize)]
struct RawAppxEntry {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "PackageFullName")]
    package_full_name: Option<String>,
    #[serde(rename = "Version")]
    version: Option<String>,
    #[serde(rename = "Publisher")]
    publisher: Option<String>,
    #[serde(rename = "NonRemovable")]
    non_removable: Option<bool>,
}

pub fn parse_appx_json(raw: &str) -> Result<Vec<AppxPackageItem>, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = serde_json::from_str(trimmed)?;
    let entries: Vec<RawAppxEntry> = match val {
        serde_json::Value::Array(_) => serde_json::from_value(val)?,
        serde_json::Value::Object(_) => vec![serde_json::from_value(val)?],
        _ => Vec::new(),
    };

    let mut out = Vec::new();
    for e in entries {
        let name = e.name.unwrap_or_default().trim().to_string();
        let full = e.package_full_name.unwrap_or_default().trim().to_string();
        if name.is_empty() || full.is_empty() {
            continue;
        }
        let non_removable = e.non_removable.unwrap_or(false);
        let curated = curated_appx(&name);
        let is_protected = non_removable || is_protected_appx(&name);
        let (display_name, risk_level, description, is_curated_bloat) = if let Some(c) = curated {
            (
                c.display_name.to_string(),
                c.risk_level,
                c.description.to_string(),
                true,
            )
        } else {
            (
                name.clone(),
                if is_protected {
                    RiskLevel::Advanced
                } else {
                    RiskLevel::Moderate
                },
                if is_protected {
                    "Gói thành phần hệ thống Windows (được bảo vệ).".to_string()
                } else {
                    "Ứng dụng Microsoft Store / UWP đã cài đặt.".to_string()
                },
                false,
            )
        };

        out.push(AppxPackageItem {
            name,
            package_full_name: full,
            display_name,
            version: e.version.unwrap_or_default(),
            publisher: e.publisher.unwrap_or_default(),
            risk_level,
            is_protected,
            is_curated_bloat,
            description,
        });
    }

    // Put curated bloatware first, then alphabetical by display name.
    out.sort_by(|a, b| {
        b.is_curated_bloat
            .cmp(&a.is_curated_bloat)
            .then_with(|| a.is_protected.cmp(&b.is_protected))
            .then_with(|| {
                a.display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase())
            })
    });
    Ok(out)
}

fn run_ps(script: &str) -> Result<std::process::Output, CoreError> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd.output()?)
}

impl AppxProvider for WindowsAppxProvider {
    fn list_packages(&self) -> Result<Vec<AppxPackageItem>, CoreError> {
        let script = concat!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
            "Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.IsResourcePackage } ",
            "| Select-Object Name, PackageFullName, Version, Publisher, NonRemovable ",
            "| ConvertTo-Json -Compress"
        );
        let out = run_ps(script)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(CoreError::System(format!(
                "Get-AppxPackage thất bại: {err}"
            )));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        parse_appx_json(&stdout)
    }

    fn remove_package(&self, package_full_name: &str, name: &str) -> Result<(), CoreError> {
        validate_package_name(package_full_name)?;
        validate_package_name(name)?;
        let script = format!(
            "Remove-AppxPackage -Package '{}' -ErrorAction Stop",
            package_full_name.replace('\'', "''")
        );
        let out = run_ps(&script)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if err.to_ascii_lowercase().contains("access is denied") {
                return Err(CoreError::PermissionDenied(format!(
                    "Cần quyền Administrator để gỡ gói `{name}`: {err}"
                )));
            }
            return Err(CoreError::System(format!(
                "Không thể gỡ `{name}`: {err}"
            )));
        }
        Ok(())
    }
}
