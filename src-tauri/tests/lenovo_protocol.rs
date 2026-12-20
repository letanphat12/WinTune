use wintune_core::adapters::windows::lenovo::{
    always_on_usb_commands, battery_night_charge_command, encode_fan_table_bytes, fn_lock_command,
    is_white_kbd_driver_supported, nvapi_pstates20_struct_size, pack_hybrid_mode,
    pack_instant_boot, parse_always_on_usb, parse_battery_night_charge, parse_fn_lock,
    parse_white_kbd_backlight, unpack_hybrid_mode, unpack_instant_boot, validate_fan_table,
    white_kbd_backlight_command, AlwaysOnUsbMode, HybridMode, InstantBootMode, LenovoPowerMode,
    WhiteKeyboardBacklightMode,
};

#[test]
fn always_on_usb_bitmask_and_commands() {
    assert_eq!(parse_always_on_usb(0u32.swap_bytes()), AlwaysOnUsbMode::Off);
    assert_eq!(
        parse_always_on_usb((1u32 << 31).swap_bytes()),
        AlwaysOnUsbMode::OnWhenSleeping
    );
    assert_eq!(
        parse_always_on_usb(((1u32 << 31) | (1u32 << 23)).swap_bytes()),
        AlwaysOnUsbMode::OnAlways
    );
    assert_eq!(always_on_usb_commands(AlwaysOnUsbMode::Off), &[0xB, 0x12]);
    assert_eq!(
        always_on_usb_commands(AlwaysOnUsbMode::OnWhenSleeping),
        &[0xA, 0x12]
    );
    assert_eq!(
        always_on_usb_commands(AlwaysOnUsbMode::OnAlways),
        &[0xA, 0x13]
    );
}

#[test]
fn fn_lock_and_night_charge_protocol() {
    assert!(!parse_fn_lock(0));
    assert!(parse_fn_lock(1u32 << 10));
    assert_eq!(fn_lock_command(true), 0xE);
    assert_eq!(fn_lock_command(false), 0xF);

    assert!(parse_battery_night_charge(0).is_err());
    assert_eq!(parse_battery_night_charge(0x1).ok(), Some(false));
    assert_eq!(parse_battery_night_charge(0x11).ok(), Some(true));
    assert_eq!(battery_night_charge_command(true), 0x8000_0012);
    assert_eq!(battery_night_charge_command(false), 0x0000_0012);
}

#[test]
fn white_keyboard_backlight_protocol() {
    assert!(is_white_kbd_driver_supported(0x4));
    assert!(is_white_kbd_driver_supported(0x5));
    assert!(!is_white_kbd_driver_supported(0x2));

    assert_eq!(
        parse_white_kbd_backlight(0x1).ok(),
        Some(WhiteKeyboardBacklightMode::Off)
    );
    assert_eq!(
        parse_white_kbd_backlight(0x3).ok(),
        Some(WhiteKeyboardBacklightMode::Low)
    );
    assert_eq!(
        parse_white_kbd_backlight(0x5).ok(),
        Some(WhiteKeyboardBacklightMode::High)
    );
    assert!(parse_white_kbd_backlight(0x9).is_err());

    assert_eq!(white_kbd_backlight_command(WhiteKeyboardBacklightMode::Off), 0x0_0023);
    assert_eq!(white_kbd_backlight_command(WhiteKeyboardBacklightMode::Low), 0x1_0023);
    assert_eq!(white_kbd_backlight_command(WhiteKeyboardBacklightMode::High), 0x2_0023);
}

#[test]
fn hybrid_instant_boot_and_power_mode_mappings() {
    for mode in [
        HybridMode::Hybrid,
        HybridMode::HybridIgpuOnly,
        HybridMode::HybridAuto,
        HybridMode::DgpuOnly,
    ] {
        let (gs, ig) = unpack_hybrid_mode(mode);
        assert_eq!(pack_hybrid_mode(gs != 0, ig), mode);
    }

    for ib in [
        InstantBootMode::Off,
        InstantBootMode::AcAdapter,
        InstantBootMode::UsbPowerDelivery,
        InstantBootMode::AcAdapterAndUsbPowerDelivery,
    ] {
        let (ac, pd) = unpack_instant_boot(ib);
        assert_eq!(pack_instant_boot(ac, pd), ib);
    }

    assert_eq!(LenovoPowerMode::from_wmi_code(1), Some(LenovoPowerMode::Quiet));
    assert_eq!(LenovoPowerMode::from_wmi_code(2), Some(LenovoPowerMode::Balanced));
    assert_eq!(LenovoPowerMode::from_wmi_code(3), Some(LenovoPowerMode::Performance));
    assert_eq!(LenovoPowerMode::from_wmi_code(254), Some(LenovoPowerMode::Custom));
    assert_eq!(LenovoPowerMode::from_wmi_code(255), Some(LenovoPowerMode::Custom));
    assert_eq!(LenovoPowerMode::Custom.to_wmi_code(), 255);
}

#[test]
fn fan_table_64byte_encoding_and_validation() {
    let levels: [u16; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let bytes = encode_fan_table_bytes(&levels);
    assert_eq!(bytes.len(), 64);
    assert_eq!(bytes[0], 1); // FSTM
    assert_eq!(bytes[1], 0); // FSID
    assert_eq!(&bytes[2..6], &[0, 0, 0, 0]); // FSTL
    for (i, &lvl) in levels.iter().enumerate() {
        let off = 6 + i * 2;
        assert_eq!(u16::from_le_bytes([bytes[off], bytes[off + 1]]), lvl);
    }
    assert!(bytes[26..].iter().all(|&b| b == 0));

    assert!(validate_fan_table(&levels, true).is_ok());
    assert!(validate_fan_table(&[0, 0, 0, 0, 0, 0, 0, 1, 3, 5], false).is_ok());
    assert!(validate_fan_table(&[0, 1, 1, 1, 1, 1, 1, 1, 3, 5], true).is_err());
    assert!(validate_fan_table(&[1, 1, 1, 1, 1, 1, 1, 1, 3, 11], true).is_err());
}

#[test]
fn nvapi_pstates20_struct_size_matches_win64_abi() {
    assert_eq!(nvapi_pstates20_struct_size(), 7316);
}
