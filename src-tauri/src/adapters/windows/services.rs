//! Windows Services Manager (SPEC Module 3).
//!
//! - Hard-coded protected service whitelist: never modified, regardless of caller.
//! - Curated catalog of optimisable services with risk labels + Vietnamese descriptions.
//! - `WindowsServiceProvider`: reads via PowerShell CIM (fallback `Get-Service`), writes via
//!   `sc.exe config <name> start= <auto|demand|disabled>`; all child processes use `CREATE_NO_WINDOW`.

use std::collections::HashMap;
use std::process::{Command, Output};

use serde::{Deserialize, Serialize};

use crate::core::models::{CoreError, RiskLevel};

/// Services that must never be stopped, disabled or reconfigured (lowercase).
pub const PROTECTED_SERVICES: &[&str] = &[
    "windefend",
    "mpssvc",
    "bfe",
    "wscsvc",
    "securityhealthservice",
    "sense",
    "dhcp",
    "dnscache",
    "nsi",
    "netman",
    "netprofm",
    "wlansvc",
    "lanmanworkstation",
    "audiosrv",
    "audioendpointbuilder",
    "plugplay",
    "rpcss",
    "rpcendpointmapper",
    "dcomlaunch",
    "lsm",
    "samss",
    "wuauserv",
    "trustedinstaller",
    "bits",
    "cryptsvc",
    "eventlog",
    "schedule",
    "profsvc",
    "usermanager",
    "power",
    "brokerinfrastructure",
    "systemeventsbroker",
    "winmgmt",
];

/// Case-insensitive check against the protected whitelist.
pub fn is_protected_service(name: &str) -> bool {
    let name = name.trim();
    PROTECTED_SERVICES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceStartMode {
    Automatic,
    Manual,
    Disabled,
    Unknown,
}

impl ServiceStartMode {
    /// Value for `sc.exe config <name> start= <value>`.
    fn sc_arg(self) -> Option<&'static str> {
        match self {
            Self::Automatic => Some("auto"),
            Self::Manual => Some("demand"),
            Self::Disabled => Some("disabled"),
            Self::Unknown => None,
        }
    }

    /// Parses CIM `StartMode` ("Auto") or `Get-Service` `StartType` ("Automatic").
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "automatic" => Self::Automatic,
            "manual" => Self::Manual,
            "disabled" => Self::Disabled,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceStatus {
    Running,
    Stopped,
    Paused,
    Pending,
    Unknown,
}

impl ServiceStatus {
    /// Parses CIM `State` ("Start Pending") or `Get-Service` `Status` ("StartPending").
    fn parse(raw: &str) -> Self {
        let s = raw.trim().to_ascii_lowercase();
        match s.as_str() {
            "running" => Self::Running,
            "stopped" => Self::Stopped,
            "paused" => Self::Paused,
            _ if s.contains("pending") => Self::Pending,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceItem {
    pub name: String,
    pub display_name: String,
    pub status: ServiceStatus,
    pub start_mode: ServiceStartMode,
    pub risk_level: RiskLevel,
    pub protected: bool,
    pub description: String,
}

/// One entry in the curated catalog of optimisable services.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuratedService {
    pub name: &'static str,
    pub risk_level: RiskLevel,
    pub description: &'static str,
}

const fn curated(
    name: &'static str,
    risk_level: RiskLevel,
    description: &'static str,
) -> CuratedService {
    CuratedService {
        name,
        risk_level,
        description,
    }
}

/// Curated services that may be safely tuned. None of them is in `PROTECTED_SERVICES`.
pub const CURATED_SERVICES: &[CuratedService] = &[
    curated("DiagTrack", RiskLevel::Safe, "Thu thập & gửi dữ liệu chẩn đoán (telemetry) về Microsoft. Tắt giúp giảm tác vụ nền và I/O."),
    curated("dmwappushservice", RiskLevel::Safe, "Định tuyến tin nhắn WAP Push phục vụ telemetry. Hầu hết máy cá nhân không cần."),
    curated("Fax", RiskLevel::Safe, "Gửi/nhận fax. Không cần nếu không dùng máy fax."),
    curated("MapsBroker", RiskLevel::Safe, "Tải và cập nhật bản đồ ngoại tuyến cho ứng dụng Maps."),
    curated("RetailDemo", RiskLevel::Safe, "Chế độ trình diễn tại cửa hàng bán lẻ. Vô dụng trên máy cá nhân."),
    curated("XboxGipSvc", RiskLevel::Safe, "Hỗ trợ phụ kiện Xbox (tay cầm có dây/không dây). Tắt nếu không dùng tay cầm Xbox."),
    curated("XblAuthManager", RiskLevel::Safe, "Xác thực tài khoản Xbox Live. Tắt nếu không chơi game Xbox/Game Pass."),
    curated("XblGameSave", RiskLevel::Safe, "Đồng bộ save game Xbox Live lên đám mây."),
    curated("XboxNetApiSvc", RiskLevel::Safe, "Mạng Xbox Live (multiplayer). Tắt nếu không chơi game Xbox online."),
    curated("WMPNetworkSvc", RiskLevel::Safe, "Chia sẻ thư viện Windows Media Player qua mạng."),
    curated("RemoteRegistry", RiskLevel::Safe, "Cho phép sửa Registry từ xa. Nên tắt để tăng bảo mật."),
    curated("WerSvc", RiskLevel::Safe, "Báo cáo lỗi ứng dụng (Windows Error Reporting) về Microsoft."),
    curated("wisvc", RiskLevel::Safe, "Chương trình Windows Insider. Không cần nếu không dùng bản Insider."),
    curated("TrkWks", RiskLevel::Safe, "Theo dõi liên kết file NTFS giữa các máy trong mạng. Hiếm khi cần trên máy cá nhân."),
    curated("lfsvc", RiskLevel::Moderate, "Dịch vụ định vị. Tắt sẽ làm mất vị trí cho Maps, Thời tiết, Find My Device."),
    curated("PhoneSvc", RiskLevel::Moderate, "Quản lý trạng thái điện thoại (Phone Link, gọi điện qua PC)."),
    curated("SysMain", RiskLevel::Moderate, "Superfetch: nạp trước ứng dụng vào RAM. Tắt có thể giảm I/O trên HDD nhưng mở app chậm hơn."),
    curated("Spooler", RiskLevel::Moderate, "Hàng đợi in. Tắt sẽ không in được và không dùng được máy in ảo (PDF)."),
    curated("WSearch", RiskLevel::Moderate, "Lập chỉ mục tìm kiếm. Tắt giảm I/O nền nhưng tìm kiếm Start/Explorer chậm hơn."),
    curated("stisvc", RiskLevel::Moderate, "Thu nhận ảnh từ máy quét/máy ảnh (WIA). Tắt nếu không dùng máy scan."),
    curated("DPS", RiskLevel::Moderate, "Chẩn đoán và tự khắc phục sự cố. Tắt làm mất trình Troubleshooter tự động."),
    curated("TermService", RiskLevel::Moderate, "Remote Desktop (chỉ có trên bản Pro/Enterprise). Tắt nếu không điều khiển máy từ xa."),
    curated("bthserv", RiskLevel::Advanced, "Hỗ trợ Bluetooth. Tắt sẽ ngắt chuột/tai nghe/bàn phím Bluetooth."),
    curated("WbioSrvc", RiskLevel::Advanced, "Sinh trắc học (vân tay/khuôn mặt Windows Hello). Tắt sẽ không đăng nhập bằng sinh trắc học được."),
];

/// Looks up a curated entry (case-insensitive).
pub fn curated_service(name: &str) -> Option<&'static CuratedService> {
    let name = name.trim();
    CURATED_SERVICES
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
}

/// Abstraction over the OS service control layer.
pub trait ServiceProvider: Send + Sync {
    fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError>;
    fn set_start_mode(&self, service_name: &str, mode: ServiceStartMode) -> Result<(), CoreError>;
}

/// Guarded entry point: protected services are rejected before the provider is touched.
pub fn safe_set_start_mode(
    provider: &dyn ServiceProvider,
    service_name: &str,
    mode: ServiceStartMode,
) -> Result<(), CoreError> {
    if is_protected_service(service_name) {
        return Err(protected_error(service_name));
    }
    provider.set_start_mode(service_name, mode)
}

fn protected_error(service_name: &str) -> CoreError {
    CoreError::PermissionDenied(format!(
        "service `{}` nằm trong danh sách bảo vệ, không được phép thay đổi",
        service_name.trim()
    ))
}

fn validate_service_name(name: &str) -> Result<(), CoreError> {
    let ok = !name.is_empty()
        && name.len() <= 256
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '$'));
    if ok {
        Ok(())
    } else {
        Err(CoreError::Validation(format!(
            "tên service không hợp lệ: `{name}`"
        )))
    }
}

/// Real provider backed by PowerShell (read) and `sc.exe` (write).
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsServiceProvider;

impl WindowsServiceProvider {
    pub fn new() -> Self {
        Self
    }
}

impl ServiceProvider for WindowsServiceProvider {
    fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError> {
        let output = hidden_command("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &list_script(),
            ])
            .output()?;
        if !output.status.success() {
            return Err(process_error("powershell Get-CimInstance Win32_Service", &output));
        }
        let raw = parse_services_json(&String::from_utf8_lossy(&output.stdout))?;
        Ok(build_items(raw))
    }

    fn set_start_mode(&self, service_name: &str, mode: ServiceStartMode) -> Result<(), CoreError> {
        let name = service_name.trim();
        // Defense in depth: enforce the whitelist even if called directly.
        if is_protected_service(name) {
            return Err(protected_error(name));
        }
        validate_service_name(name)?;
        let start = mode.sc_arg().ok_or_else(|| {
            CoreError::Validation("không thể đặt chế độ khởi động `Unknown`".to_string())
        })?;

        let output = hidden_command("sc.exe")
            .args(["config", name, "start=", start])
            .output()?;
        if output.status.success() {
            tracing::info!(service = name, start, "service start mode changed");
            return Ok(());
        }

        const ERROR_ACCESS_DENIED: u32 = 5;
        const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
        match exit_code(&output) {
            ERROR_ACCESS_DENIED => Err(CoreError::PermissionDenied(format!(
                "cần quyền Administrator để đổi chế độ khởi động của `{name}`"
            ))),
            ERROR_SERVICE_DOES_NOT_EXIST => Err(CoreError::Validation(format!(
                "service `{name}` không tồn tại trên phiên bản Windows này (Home/Pro khác nhau)"
            ))),
            _ => Err(process_error("sc.exe config", &output)),
        }
    }
}

/// Builds a quote-free (no `"`) PowerShell script so argument escaping is trivial.
fn list_script() -> String {
    let names = CURATED_SERVICES
        .iter()
        .map(|c| format!("'{}'", c.name))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "$ErrorActionPreference='Stop';\
         [Console]::OutputEncoding=[System.Text.Encoding]::UTF8;\
         $n=@({names});\
         try{{$s=@(Get-CimInstance -ClassName Win32_Service | Where-Object {{$n -contains $_.Name}} | \
         Select-Object Name,DisplayName,State,StartMode)}}\
         catch{{$s=@(Get-Service -Name $n -ErrorAction SilentlyContinue | \
         Select-Object Name,DisplayName,@{{n='State';e={{$_.Status.ToString()}}}},\
         @{{n='StartMode';e={{$_.StartType.ToString()}}}})}};\
         ConvertTo-Json -InputObject $s -Compress"
    )
}

fn hidden_command(program: &str) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn exit_code(output: &Output) -> u32 {
    output.status.code().map_or(u32::MAX, |c| c as u32)
}

fn process_error(api: &str, output: &Output) -> CoreError {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let message = if stderr.trim().is_empty() {
        stdout.trim().to_string()
    } else {
        stderr.trim().to_string()
    };
    CoreError::Win32 {
        api: api.to_string(),
        code: exit_code(output),
        message,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawService {
    name: Option<String>,
    display_name: Option<String>,
    state: Option<String>,
    start_mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawList {
    Many(Vec<RawService>),
    One(RawService),
}

fn parse_services_json(raw: &str) -> Result<Vec<RawService>, CoreError> {
    let raw = raw.trim().trim_start_matches('\u{feff}');
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    Ok(match serde_json::from_str::<RawList>(raw)? {
        RawList::Many(v) => v,
        RawList::One(s) => vec![s],
    })
}

/// Maps raw rows onto the curated catalog; services missing on this edition are skipped.
fn build_items(raw: Vec<RawService>) -> Vec<ServiceItem> {
    let mut by_name: HashMap<String, RawService> = raw
        .into_iter()
        .filter_map(|r| r.name.clone().map(|n| (n.to_ascii_lowercase(), r)))
        .collect();

    CURATED_SERVICES
        .iter()
        .filter_map(|c| {
            let r = by_name.remove(&c.name.to_ascii_lowercase())?;
            let name = r.name.unwrap_or_else(|| c.name.to_string());
            let protected = is_protected_service(&name);
            Some(ServiceItem {
                display_name: r.display_name.unwrap_or_else(|| name.clone()),
                status: r.state.as_deref().map_or(ServiceStatus::Unknown, ServiceStatus::parse),
                start_mode: r
                    .start_mode
                    .as_deref()
                    .map_or(ServiceStartMode::Unknown, ServiceStartMode::parse),
                risk_level: if protected { RiskLevel::Advanced } else { c.risk_level },
                protected,
                description: c.description.to_string(),
                name,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Default)]
    struct MockProvider {
        called: AtomicBool,
    }

    impl ServiceProvider for MockProvider {
        fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError> {
            Ok(Vec::new())
        }
        fn set_start_mode(&self, _: &str, _: ServiceStartMode) -> Result<(), CoreError> {
            self.called.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn protected_is_case_insensitive() {
        assert!(is_protected_service("WinDefend"));
        assert!(is_protected_service(" WLANSVC "));
        assert!(is_protected_service("UserManager"));
        assert!(!is_protected_service("DiagTrack"));
    }

    #[test]
    fn catalog_is_unique_and_never_protected() {
        let mut seen = HashSet::new();
        for c in CURATED_SERVICES {
            assert!(!is_protected_service(c.name), "{} is protected", c.name);
            assert!(seen.insert(c.name.to_ascii_lowercase()), "duplicate {}", c.name);
        }
    }

    #[test]
    fn safe_helper_blocks_protected_before_provider() {
        let mock = MockProvider::default();
        let err = safe_set_start_mode(&mock, "MpsSvc", ServiceStartMode::Disabled);
        assert!(matches!(err, Err(CoreError::PermissionDenied(_))));
        assert!(!mock.called.load(Ordering::SeqCst));

        safe_set_start_mode(&mock, "DiagTrack", ServiceStartMode::Disabled).expect("allowed");
        assert!(mock.called.load(Ordering::SeqCst));
    }

    #[test]
    fn real_provider_rejects_protected_and_bad_input() {
        let p = WindowsServiceProvider::new();
        assert!(matches!(
            p.set_start_mode("eventlog", ServiceStartMode::Manual),
            Err(CoreError::PermissionDenied(_))
        ));
        assert!(matches!(
            p.set_start_mode("bad name&", ServiceStartMode::Manual),
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            p.set_start_mode("DiagTrack", ServiceStartMode::Unknown),
            Err(CoreError::Validation(_))
        ));
    }

    #[test]
    fn parses_single_object_and_array() {
        let one = r#"{"Name":"SysMain","DisplayName":"SysMain","State":"Running","StartMode":"Auto"}"#;
        let items = build_items(parse_services_json(one).expect("one"));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].status, ServiceStatus::Running);
        assert_eq!(items[0].start_mode, ServiceStartMode::Automatic);
        assert_eq!(items[0].risk_level, RiskLevel::Moderate);
        assert!(!items[0].protected);

        let many = r#"[{"Name":"diagtrack","DisplayName":"Connected User Experiences","State":"Start Pending","StartMode":"Manual"},
                      {"Name":"NotCurated","DisplayName":"x","State":"Running","StartMode":"Auto"},
                      {"Name":"Fax","DisplayName":"Fax","State":"Stopped","StartMode":"Disabled"}]"#;
        let items = build_items(parse_services_json(many).expect("many"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].status, ServiceStatus::Pending);
        assert_eq!(items[1].start_mode, ServiceStartMode::Disabled);

        assert!(parse_services_json("  ").expect("empty").is_empty());
    }

    #[test]
    fn script_has_no_double_quotes() {
        assert!(!list_script().contains('"'));
    }
}
