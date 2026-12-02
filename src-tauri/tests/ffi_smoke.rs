use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::Once;

use serde_json::Value;
use wintune_core::ffi::{wintune_free_string, wintune_init, wintune_invoke};

static ENV_INIT: Once = Once::new();

fn ensure_test_localappdata() {
    ENV_INIT.call_once(|| {
        if let Ok(dir) = tempfile::tempdir() {
            std::env::set_var("LOCALAPPDATA", dir.path());
            // Keep TempDir alive for the lifetime of the test binary so logs/ledger stay valid.
            std::mem::forget(dir);
        }
    });
}

fn take_json(ptr: *mut c_char) -> Value {
    assert!(!ptr.is_null(), "FFI must return a non-null JSON pointer");
    let raw = unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .expect("FFI JSON must be valid UTF-8")
        .to_owned();
    wintune_free_string(ptr);
    serde_json::from_str(&raw).expect("FFI response must be valid JSON")
}

fn invoke(cmd: &str, args: &str) -> Value {
    ensure_test_localappdata();
    let c_cmd = CString::new(cmd).expect("cmd CString");
    let c_args = CString::new(args).expect("args CString");
    take_json(wintune_invoke(c_cmd.as_ptr(), c_args.as_ptr()))
}

#[test]
fn ffi_init_and_basic_queries() {
    ensure_test_localappdata();
    let init = take_json(wintune_init());
    assert_eq!(init["ok"], Value::Bool(true), "init failed: {init}");
    assert_eq!(init["data"]["initialized"], Value::Bool(true));

    let uac = invoke("get_uac_status", "{}");
    assert_eq!(uac["ok"], Value::Bool(true), "uac failed: {uac}");
    assert!(uac["data"]["isAdmin"].is_boolean());
    assert!(uac["data"]["modeLabel"].is_string());

    let paths = invoke("get_app_paths", "");
    assert_eq!(paths["ok"], Value::Bool(true), "paths failed: {paths}");
    assert!(paths["data"]["root"].is_string());
    assert!(paths["data"]["backups_dir"].is_string());
}

#[test]
fn ffi_handles_errors_and_null_pointers_safely() {
    ensure_test_localappdata();
    let unknown = invoke("non_existent_command", "{}");
    assert_eq!(unknown["ok"], Value::Bool(false));
    assert!(unknown["error"]
        .as_str()
        .unwrap_or("")
        .contains("unknown command"));

    let null_cmd = take_json(wintune_invoke(std::ptr::null(), std::ptr::null()));
    assert_eq!(null_cmd["ok"], Value::Bool(false));

    wintune_free_string(std::ptr::null_mut());
}
