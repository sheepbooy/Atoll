use super::*;

#[test]
fn approval_notice_mode_normalization_falls_back_to_interrupt() {
    assert_eq!(normalize_approval_notice_mode("notify"), "notify");
    assert_eq!(normalize_approval_notice_mode("interrupt"), "interrupt");
    assert_eq!(normalize_approval_notice_mode(""), "interrupt");
    assert_eq!(normalize_approval_notice_mode("yolo"), "interrupt");
}

#[test]
fn notification_language_normalization_falls_back_to_english() {
    assert_eq!(normalize_notification_language("zh-CN"), "zh-CN");
    assert_eq!(normalize_notification_language("en"), "en");
    assert_eq!(normalize_notification_language("fr"), "en");
}

#[test]
fn settings_store_roundtrips_preserves_extra_and_falls_back_to_backup() {
    let _guard = settings_env_lock();
    let dir = std::env::temp_dir().join(format!("atoll-settings-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("settings.json");
    std::env::set_var("ATOLL_SETTINGS_PATH", path.to_string_lossy().as_ref());
    std::fs::write(
        &path,
        r#"{"offlineMode": true, "futureCustomKey": "keep-me"}"#,
    )
    .expect("seed settings");

    assert!(load_offline_mode());
    persist_clipboard_sensitive_filter_enabled(false);
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read saved")).expect("json");
    assert_eq!(raw["offlineMode"], true);
    assert_eq!(raw["clipboardSensitiveFilterEnabled"], false);
    assert_eq!(raw["futureCustomKey"], "keep-me");

    // Corrupt primary file; backup copy should be recovered after cache reset.
    std::fs::write(&path, "{broken").expect("corrupt primary");
    reset_settings_cache_for_test();
    let recovered = read_settings();
    assert!(recovered.offline_mode);

    reset_settings_cache_for_test();
    std::env::remove_var("ATOLL_SETTINGS_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn legacy_windows_edge_settings_deserialize_with_pet_defaults() {
    let parsed: PersistedSettings =
        serde_json::from_str(r#"{"windowsEdgePosition": 0.42}"#).expect("deserialize legacy");
    assert!((parsed.windows_edge_position - 0.42).abs() < 1e-6);
    assert_eq!(parsed.windows_pet_position, None);
    assert_eq!(parsed.windows_pet_size, crate::windows_pet::PetSize::Medium);
    assert!(parsed.windows_pet_snap_to_edge);
}
