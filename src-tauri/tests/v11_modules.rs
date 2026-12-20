//! v1.1 unit & mock integration tests:
//! Bloatware AppX whitelist, 21 Tweaks categories, Scheduled Tasks sanitization,
//! Lenovo Legion EnergyDrv bitmask/transitions, ASUS ROG/TUF ATKACPI packet layout,
//! and OEM Hub winget whitelist.

use std::sync::Mutex;

use wintune_core::adapters::windows::bloatware::{
    is_protected_appx, parse_appx_json, safe_remove_appx, validate_package_name, AppxPackageItem,
    AppxProvider,
};
use wintune_core::adapters::windows::hardware::{
    asus_parse_dsts, build_atk_packet, detect_oem, is_whitelisted_winget_id,
    lenovo_battery_commands, lenovo_parse_battery_state, recommended_oem_tools,
    validate_asus_battery_limit, AsusPerformanceMode, DetectedOem, LenovoBatteryMode,
    LenovoThermalMode, ASUS_DEVID_PERF_MODE, ASUS_METHOD_DEVS,
};
use wintune_core::adapters::windows::tasks::{
    parse_scheduled_tasks_json, safe_set_task_enabled, validate_task_segment, ScheduledTaskItem,
    ScheduledTaskProvider,
};
use wintune_core::adapters::windows::tweaks::{TweakCategory, TweakId};
use wintune_core::core::models::CoreError;

#[derive(Default)]
struct MockAppx {
    removed: Mutex<Vec<String>>,
}

impl AppxProvider for MockAppx {
    fn list_packages(&self) -> Result<Vec<AppxPackageItem>, CoreError> {
        Ok(Vec::new())
    }

    fn remove_package(&self, full_name: &str, _name: &str) -> Result<(), CoreError> {
        self.removed.lock().unwrap().push(full_name.to_string());
        Ok(())
    }
}

#[derive(Default)]
struct MockTasks {
    calls: Mutex<Vec<(String, String, bool)>>,
}

impl ScheduledTaskProvider for MockTasks {
    fn list_tasks(&self) -> Result<Vec<ScheduledTaskItem>, CoreError> {
        Ok(Vec::new())
    }

    fn set_task_enabled(
        &self,
        task_path: &str,
        task_name: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        self.calls
            .lock()
            .unwrap()
            .push((task_path.to_string(), task_name.to_string(), enabled));
        Ok(())
    }
}

#[test]
fn v11_appx_whitelist_and_mock_removal() {
    assert!(is_protected_appx("Microsoft.WindowsStore"));
    assert!(is_protected_appx("Microsoft.WindowsTerminal"));
    assert!(is_protected_appx("Microsoft.SecHealthUI"));
    assert!(is_protected_appx("Microsoft.VCLibs.140.00"));
    assert!(!is_protected_appx("Clipchamp.Clipchamp"));
    assert!(!is_protected_appx("Microsoft.BingNews"));

    assert!(validate_package_name("Clipchamp.Clipchamp_1.0.0_x64__yxz26nhyzhsrt").is_ok());
    assert!(validate_package_name("bad; Remove-Item C:\\").is_err());

    let mock = MockAppx::default();
    let blocked = safe_remove_appx(
        &mock,
        "Microsoft.WindowsStore_22401.0_x64__8wekyb3d8bbwe",
        "Microsoft.WindowsStore",
    );
    assert!(matches!(blocked, Err(CoreError::ProtectedTarget(_))));
    assert!(mock.removed.lock().unwrap().is_empty());

    let ok = safe_remove_appx(
        &mock,
        "Clipchamp.Clipchamp_3.0_x64__yxz26nhyzhsrt",
        "Clipchamp.Clipchamp",
    );
    assert!(ok.is_ok());
    assert_eq!(mock.removed.lock().unwrap().len(), 1);

    let json = r#"[
        {"Name":"Microsoft.WindowsStore","PackageFullName":"Microsoft.WindowsStore_1","Version":"1.0","Publisher":"CN=MS","NonRemovable":false},
        {"Name":"Clipchamp.Clipchamp","PackageFullName":"Clipchamp.Clipchamp_1","Version":"3.0","Publisher":"CN=MS","NonRemovable":false}
    ]"#;
    let parsed = parse_appx_json(json).expect("parse appx");
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].name, "Clipchamp.Clipchamp");
    assert!(parsed[0].is_curated_bloat);
    assert!(!parsed[0].is_protected);
    assert!(parsed[1].is_protected);
}

#[test]
fn v11_tweaks_21_categories_covered() {
    assert_eq!(TweakId::ALL.len(), 21);
    let perf = TweakId::ALL
        .iter()
        .filter(|t| t.category() == TweakCategory::Performance)
        .count();
    let privacy = TweakId::ALL
        .iter()
        .filter(|t| t.category() == TweakCategory::Privacy)
        .count();
    let ux = TweakId::ALL
        .iter()
        .filter(|t| t.category() == TweakCategory::UxExplorer)
        .count();
    let power_gpu = TweakId::ALL
        .iter()
        .filter(|t| t.category() == TweakCategory::PowerGpu)
        .count();
    assert_eq!(perf, 5);
    assert_eq!(privacy, 7);
    assert_eq!(ux, 6);
    assert_eq!(power_gpu, 3);
}

#[test]
fn v11_scheduled_tasks_parse_validate_and_toggle() {
    let sample = r#"[
        {"TaskPath":"\\Microsoft\\Windows\\Application Experience\\","TaskName":"Microsoft Compatibility Appraiser","State":"Ready"},
        {"TaskPath":"\\Microsoft\\Windows\\UpdateOrchestrator\\","TaskName":"Schedule Scan","State":"Ready"}
    ]"#;
    let tasks = parse_scheduled_tasks_json(sample).expect("parse tasks");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].task_name, "Microsoft Compatibility Appraiser");
    assert!(tasks[0].enabled);

    assert!(validate_task_segment("bad'; drop", "task_name").is_err());

    let mock = MockTasks::default();
    safe_set_task_enabled(
        &mock,
        r"\Microsoft\Windows\Application Experience\",
        "Microsoft Compatibility Appraiser",
        false,
    )
    .expect("disable task");
    assert_eq!(mock.calls.lock().unwrap().len(), 1);
}

#[test]
fn v11_lenovo_battery_protocol_and_thermal_codes() {
    assert_eq!(detect_oem("LENOVO", "82JQ Legion 5 Pro"), DetectedOem::Lenovo);
    assert_eq!(detect_oem("ASUSTeK COMPUTER INC.", "ROG Zephyrus G14"), DetectedOem::Asus);
    assert_eq!(detect_oem("ASUSTeK", "TUF Gaming A15"), DetectedOem::Asus);

    // After swap_bytes(): bit 17 = charging, bit 26 = rapid charge, bit 29 = conservation.
    let rapid = (1u32 << 17 | 1u32 << 26).swap_bytes();
    let normal = (1u32 << 17).swap_bytes();
    let conservation = (1u32 << 29).swap_bytes();

    assert_eq!(lenovo_parse_battery_state(rapid).unwrap(), LenovoBatteryMode::RapidCharge);
    assert_eq!(lenovo_parse_battery_state(normal).unwrap(), LenovoBatteryMode::Normal);
    assert_eq!(
        lenovo_parse_battery_state(conservation).unwrap(),
        LenovoBatteryMode::Conservation
    );
    assert!(lenovo_parse_battery_state(0).is_err());

    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::Normal, LenovoBatteryMode::Conservation),
        vec![0x3]
    );
    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::RapidCharge, LenovoBatteryMode::Conservation),
        vec![0x8, 0x3]
    );
    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::Conservation, LenovoBatteryMode::Normal),
        vec![0x5]
    );
    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::RapidCharge, LenovoBatteryMode::Normal),
        vec![0x8]
    );
    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::Conservation, LenovoBatteryMode::RapidCharge),
        vec![0x5, 0x7]
    );
    assert_eq!(
        lenovo_battery_commands(LenovoBatteryMode::Normal, LenovoBatteryMode::RapidCharge),
        vec![0x7]
    );

    assert_eq!(LenovoThermalMode::from_wmi_code(1), Some(LenovoThermalMode::Quiet));
    assert_eq!(LenovoThermalMode::from_wmi_code(2), Some(LenovoThermalMode::Balanced));
    assert_eq!(LenovoThermalMode::from_wmi_code(3), Some(LenovoThermalMode::Performance));
    assert_eq!(LenovoThermalMode::from_wmi_code(99), None);
}

#[test]
fn v11_asus_atkacpi_packet_and_bounds() {
    let mut args = [0u8; 8];
    args[0..4].copy_from_slice(&ASUS_DEVID_PERF_MODE.to_le_bytes());
    args[4..8].copy_from_slice(&AsusPerformanceMode::Turbo.to_acpi_code().to_le_bytes());
    let packet = build_atk_packet(ASUS_METHOD_DEVS, &args);
    assert_eq!(packet.len(), 16);
    assert_eq!(&packet[0..4], b"DEVS");
    assert_eq!(u32::from_le_bytes([packet[4], packet[5], packet[6], packet[7]]), 8);
    assert_eq!(
        u32::from_le_bytes([packet[8], packet[9], packet[10], packet[11]]),
        ASUS_DEVID_PERF_MODE
    );
    assert_eq!(u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]), 1);

    // DSTS supported flag = bit 16 (0x00010000)
    assert_eq!(asus_parse_dsts(&0x0001_0050u32.to_le_bytes()), Some(80));
    assert_eq!(asus_parse_dsts(&0x0000_0050u32.to_le_bytes()), None);
    assert_eq!(asus_parse_dsts(&[1, 2]), None);

    assert!(validate_asus_battery_limit(39).is_err());
    assert_eq!(validate_asus_battery_limit(80).unwrap(), 80);
    assert!(validate_asus_battery_limit(101).is_err());

    assert!(is_whitelisted_winget_id("BartoszCichecki.LenovoLegionToolkit"));
    assert!(is_whitelisted_winget_id("seerge.g-helper"));
    assert!(!is_whitelisted_winget_id("Evil.Malware"));

    let tools = recommended_oem_tools(DetectedOem::Asus);
    assert_eq!(tools[0].winget_id, "seerge.g-helper");
}
