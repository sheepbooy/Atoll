//! Typed atomic settings store backed by `~/.atoll/settings.json`.
//!
//! Reads the JSON file once per path, falls back to `settings.json.bak` when
//! corrupted, preserves unknown future keys via `#[serde(flatten)] extra`, and
//! writes every update atomically (`tmp → bak → rename`) under a single mutex
//! so concurrent toggles can never drop fields or panic on malformed JSON.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::bluetooth_battery;
use crate::clipboard_history;

pub(crate) const DEFAULT_SESSION_RETENTION_SECS: u64 = 900;
pub(crate) const DEFAULT_SUBAGENT_RETENTION_SECS: u64 = 600;
pub(crate) const DEFAULT_TURN_SUMMARY_MIN_SECS: u64 = 15;
pub(crate) const APPROVAL_NOTICE_INTERRUPT: &str = "interrupt";
pub(crate) const APPROVAL_NOTICE_NOTIFY: &str = "notify";

fn default_true() -> bool {
    true
}
fn default_session_retention_minutes() -> u64 {
    DEFAULT_SESSION_RETENTION_SECS / 60
}
fn default_subagent_retention_minutes() -> u64 {
    DEFAULT_SUBAGENT_RETENTION_SECS / 60
}
fn default_notice_mode() -> String {
    APPROVAL_NOTICE_INTERRUPT.to_string()
}
fn default_language() -> String {
    "en".to_string()
}
fn default_clipboard_limit() -> usize {
    clipboard_history::DEFAULT_MAX_ENTRIES
}
fn default_battery_threshold() -> u8 {
    bluetooth_battery::DEFAULT_ALERT_THRESHOLD
}
fn default_energy_mode() -> String {
    "auto".to_string()
}
fn default_windows_edge_position() -> f64 {
    1.0 / 3.0
}
fn default_windows_pet_size() -> crate::windows_pet::PetSize {
    crate::windows_pet::PetSize::default()
}
fn default_turn_summary_min_secs() -> u64 {
    DEFAULT_TURN_SUMMARY_MIN_SECS
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct PersistedSettings {
    pub(crate) session_retention_minutes: u64,
    pub(crate) subagent_retention_minutes: u64,
    pub(crate) media_card_enabled: bool,
    pub(crate) artwork_backdrop_enabled: bool,
    pub(crate) lyrics_enabled: bool,
    pub(crate) approval_notice_mode: String,
    pub(crate) notification_language: String,
    pub(crate) clipboard_history_enabled: bool,
    pub(crate) clipboard_auto_stage: bool,
    pub(crate) clipboard_history_limit: usize,
    pub(crate) clipboard_sensitive_filter_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preferred_monitor_name: Option<String>,
    pub(crate) risk_guard_enabled: bool,
    pub(crate) bluetooth_battery_card_enabled: bool,
    pub(crate) bluetooth_battery_alert_enabled: bool,
    pub(crate) bluetooth_battery_alert_threshold: u8,
    pub(crate) windows_edge_position: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) windows_pet_position: Option<crate::windows_pet::PetPosition>,
    #[serde(default = "default_windows_pet_size")]
    pub(crate) windows_pet_size: crate::windows_pet::PetSize,
    #[serde(default = "default_true")]
    pub(crate) windows_pet_snap_to_edge: bool,
    pub(crate) energy_mode: String,
    pub(crate) offline_mode: bool,
    pub(crate) turn_summary_enabled: bool,
    pub(crate) turn_summary_min_secs: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) daily_cost_budget_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session_spike_tokens_per_min: Option<u64>,
    #[serde(flatten)]
    pub(crate) extra: Map<String, Value>,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            session_retention_minutes: default_session_retention_minutes(),
            subagent_retention_minutes: default_subagent_retention_minutes(),
            media_card_enabled: default_true(),
            artwork_backdrop_enabled: false,
            lyrics_enabled: false,
            approval_notice_mode: default_notice_mode(),
            notification_language: default_language(),
            clipboard_history_enabled: false,
            clipboard_auto_stage: false,
            clipboard_history_limit: default_clipboard_limit(),
            clipboard_sensitive_filter_enabled: default_true(),
            preferred_monitor_name: None,
            risk_guard_enabled: default_true(),
            bluetooth_battery_card_enabled: default_true(),
            bluetooth_battery_alert_enabled: default_true(),
            bluetooth_battery_alert_threshold: default_battery_threshold(),
            windows_edge_position: default_windows_edge_position(),
            windows_pet_position: None,
            windows_pet_size: default_windows_pet_size(),
            windows_pet_snap_to_edge: default_true(),
            energy_mode: default_energy_mode(),
            offline_mode: false,
            turn_summary_enabled: default_true(),
            turn_summary_min_secs: default_turn_summary_min_secs(),
            daily_cost_budget_usd: None,
            session_spike_tokens_per_min: None,
            extra: Map::new(),
        }
    }
}

static SETTINGS_CACHE: Mutex<Option<(PathBuf, PersistedSettings)>> = Mutex::new(None);

fn lock_settings_cache() -> MutexGuard<'static, Option<(PathBuf, PersistedSettings)>> {
    SETTINGS_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn atoll_settings_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("ATOLL_SETTINGS_PATH") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    dirs::home_dir().map(|home| home.join(".atoll").join("settings.json"))
}

fn read_settings_file(path: &Path) -> Option<PersistedSettings> {
    let content = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&content).ok()?;
    if !value.is_object() {
        return None;
    }
    serde_json::from_value::<PersistedSettings>(value).ok()
}

fn load_settings_from_disk(path: &Path) -> PersistedSettings {
    read_settings_file(path)
        .or_else(|| read_settings_file(&path.with_extension("json.bak")))
        .unwrap_or_default()
}

fn save_settings_atomic(path: &Path, settings: &PersistedSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let formatted = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &formatted).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = std::fs::copy(path, path.with_extension("json.bak"));
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub(crate) fn read_settings() -> PersistedSettings {
    let Some(path) = atoll_settings_path() else {
        return PersistedSettings::default();
    };
    let mut cache = lock_settings_cache();
    let needs_load = cache
        .as_ref()
        .map(|(cached_path, _)| cached_path != &path)
        .unwrap_or(true);
    if needs_load {
        let loaded = load_settings_from_disk(&path);
        *cache = Some((path, loaded));
    }
    cache
        .as_ref()
        .map(|(_, settings)| settings.clone())
        .unwrap_or_default()
}

pub(crate) fn update_settings(mutate: impl FnOnce(&mut PersistedSettings)) {
    let Some(path) = atoll_settings_path() else {
        return;
    };
    let mut cache = lock_settings_cache();
    let needs_load = cache
        .as_ref()
        .map(|(cached_path, _)| cached_path != &path)
        .unwrap_or(true);
    if needs_load {
        let loaded = load_settings_from_disk(&path);
        *cache = Some((path.clone(), loaded));
    }
    if let Some((_, settings)) = cache.as_mut() {
        mutate(settings);
        if !crate::benchmark::enabled() {
            if let Err(error) = save_settings_atomic(&path, settings) {
                eprintln!("Atoll settings: failed to save {}: {error}", path.display());
            }
        }
    }
}

/// Clamp a persisted/UI-supplied notice mode to a known value; unknown input
/// falls back to the historical interrupt behavior.
pub(crate) fn normalize_approval_notice_mode(mode: &str) -> &'static str {
    if mode == APPROVAL_NOTICE_NOTIFY {
        APPROVAL_NOTICE_NOTIFY
    } else {
        APPROVAL_NOTICE_INTERRUPT
    }
}

/// Notification copy follows the UI language; unknown values fall back to English.
pub(crate) fn normalize_notification_language(language: &str) -> &'static str {
    if language == "zh-CN" {
        "zh-CN"
    } else {
        "en"
    }
}

pub(crate) fn load_persisted_retention_secs() -> u64 {
    read_settings().session_retention_minutes.clamp(1, 60) * 60
}

pub(crate) fn load_persisted_subagent_retention_secs() -> u64 {
    read_settings().subagent_retention_minutes.clamp(1, 60) * 60
}

pub(crate) fn persist_settings(session_minutes: Option<u64>, subagent_minutes: Option<u64>) {
    update_settings(|s| {
        if let Some(m) = session_minutes {
            s.session_retention_minutes = m.clamp(1, 60);
        }
        if let Some(m) = subagent_minutes {
            s.subagent_retention_minutes = m.clamp(1, 60);
        }
    });
}

pub(crate) fn persist_settings_value(key: &str, value: Value) {
    update_settings(|s| match key {
        "energyMode" => {
            if let Some(mode) = value.as_str() {
                s.energy_mode = if mode == "full" {
                    "full".into()
                } else {
                    "auto".into()
                };
            }
        }
        "approvalNoticeMode" => {
            if let Some(mode) = value.as_str() {
                s.approval_notice_mode = normalize_approval_notice_mode(mode).to_string();
            }
        }
        "notificationLanguage" => {
            if let Some(lang) = value.as_str() {
                s.notification_language = normalize_notification_language(lang).to_string();
            }
        }
        "riskGuardEnabled" => {
            if let Some(enabled) = value.as_bool() {
                s.risk_guard_enabled = enabled;
            }
        }
        "bluetoothBatteryCardEnabled" => {
            if let Some(enabled) = value.as_bool() {
                s.bluetooth_battery_card_enabled = enabled;
            }
        }
        "bluetoothBatteryAlertEnabled" => {
            if let Some(enabled) = value.as_bool() {
                s.bluetooth_battery_alert_enabled = enabled;
            }
        }
        "bluetoothBatteryAlertThreshold" => {
            if let Some(v) = value.as_u64().and_then(|t| u8::try_from(t).ok()) {
                s.bluetooth_battery_alert_threshold = bluetooth_battery::clamp_alert_threshold(v);
            }
        }
        "windowsEdgePosition" => {
            if let Some(pos) = value.as_f64() {
                if pos.is_finite() {
                    s.windows_edge_position = pos.clamp(0.0, 1.0);
                }
            }
        }
        "offlineMode" => {
            if let Some(enabled) = value.as_bool() {
                s.offline_mode = enabled;
            }
        }
        "clipboardSensitiveFilterEnabled" => {
            if let Some(enabled) = value.as_bool() {
                s.clipboard_sensitive_filter_enabled = enabled;
            }
        }
        other => {
            s.extra.insert(other.to_string(), value);
        }
    });
}

pub(crate) fn load_media_card_enabled() -> bool {
    read_settings().media_card_enabled
}
pub(crate) fn persist_media_card_enabled(enabled: bool) {
    update_settings(|s| s.media_card_enabled = enabled);
}

pub(crate) fn load_approval_notice_mode() -> String {
    normalize_approval_notice_mode(&read_settings().approval_notice_mode).to_string()
}
pub(crate) fn persist_approval_notice_mode(mode: &str) {
    let mode = normalize_approval_notice_mode(mode).to_string();
    update_settings(|s| s.approval_notice_mode = mode);
}

pub(crate) fn load_notification_language() -> String {
    normalize_notification_language(&read_settings().notification_language).to_string()
}
pub(crate) fn persist_notification_language(language: &str) {
    let lang = normalize_notification_language(language).to_string();
    update_settings(|s| s.notification_language = lang);
}

pub(crate) fn load_artwork_backdrop_enabled() -> bool {
    read_settings().artwork_backdrop_enabled
}
pub(crate) fn persist_artwork_backdrop_enabled(enabled: bool) {
    update_settings(|s| s.artwork_backdrop_enabled = enabled);
}

pub(crate) fn persist_retention_minutes(minutes: u64) {
    persist_settings(Some(minutes.clamp(1, 60)), None);
}

pub(crate) fn load_clipboard_history_enabled() -> bool {
    read_settings().clipboard_history_enabled
}
pub(crate) fn persist_clipboard_history_enabled(enabled: bool) {
    update_settings(|s| s.clipboard_history_enabled = enabled);
}

pub(crate) fn load_clipboard_auto_stage() -> bool {
    read_settings().clipboard_auto_stage
}
pub(crate) fn persist_clipboard_auto_stage(enabled: bool) {
    update_settings(|s| s.clipboard_auto_stage = enabled);
}

pub(crate) fn load_clipboard_history_limit() -> usize {
    read_settings().clipboard_history_limit.clamp(
        clipboard_history::MIN_HISTORY_LIMIT,
        clipboard_history::MAX_HISTORY_LIMIT,
    )
}
pub(crate) fn persist_clipboard_history_limit(limit: usize) {
    let clamped = limit.clamp(
        clipboard_history::MIN_HISTORY_LIMIT,
        clipboard_history::MAX_HISTORY_LIMIT,
    );
    update_settings(|s| s.clipboard_history_limit = clamped);
}

pub(crate) fn load_clipboard_sensitive_filter_enabled() -> bool {
    read_settings().clipboard_sensitive_filter_enabled
}
pub(crate) fn persist_clipboard_sensitive_filter_enabled(enabled: bool) {
    update_settings(|s| s.clipboard_sensitive_filter_enabled = enabled);
}

pub(crate) fn load_preferred_monitor_name() -> Option<String> {
    read_settings()
        .preferred_monitor_name
        .filter(|name| !name.is_empty())
}
pub(crate) fn persist_preferred_monitor_name(name: Option<&str>) {
    let normalized = name.filter(|n| !n.is_empty()).map(str::to_string);
    update_settings(|s| s.preferred_monitor_name = normalized);
}

pub(crate) fn load_lyrics_enabled() -> bool {
    read_settings().lyrics_enabled
}
pub(crate) fn persist_lyrics_enabled(enabled: bool) {
    update_settings(|s| s.lyrics_enabled = enabled);
}

pub(crate) fn load_risk_guard_enabled() -> bool {
    read_settings().risk_guard_enabled
}
pub(crate) fn persist_risk_guard_enabled(enabled: bool) {
    update_settings(|s| s.risk_guard_enabled = enabled);
}

pub(crate) fn load_bluetooth_battery_card_enabled() -> bool {
    read_settings().bluetooth_battery_card_enabled
}
pub(crate) fn persist_bluetooth_battery_card_enabled(enabled: bool) {
    update_settings(|s| s.bluetooth_battery_card_enabled = enabled);
}

pub(crate) fn load_bluetooth_battery_alert_enabled() -> bool {
    read_settings().bluetooth_battery_alert_enabled
}
pub(crate) fn persist_bluetooth_battery_alert_enabled(enabled: bool) {
    update_settings(|s| s.bluetooth_battery_alert_enabled = enabled);
}

pub(crate) fn load_bluetooth_battery_alert_threshold() -> u8 {
    bluetooth_battery::clamp_alert_threshold(read_settings().bluetooth_battery_alert_threshold)
}
pub(crate) fn persist_bluetooth_battery_alert_threshold(threshold: u8) {
    let clamped = bluetooth_battery::clamp_alert_threshold(threshold);
    update_settings(|s| s.bluetooth_battery_alert_threshold = clamped);
}

pub(crate) fn load_windows_pet_position() -> Option<crate::windows_pet::PetPosition> {
    read_settings()
        .windows_pet_position
        .map(crate::windows_pet::normalize_pet_position)
}
pub(crate) fn persist_windows_pet_position(pos: Option<crate::windows_pet::PetPosition>) {
    let normalized = pos.map(crate::windows_pet::normalize_pet_position);
    update_settings(|s| s.windows_pet_position = normalized);
}

pub(crate) fn load_windows_pet_size() -> crate::windows_pet::PetSize {
    read_settings().windows_pet_size
}
pub(crate) fn persist_windows_pet_size(size: crate::windows_pet::PetSize) {
    update_settings(|s| s.windows_pet_size = size);
}

pub(crate) fn load_windows_pet_snap_to_edge() -> bool {
    read_settings().windows_pet_snap_to_edge
}
pub(crate) fn persist_windows_pet_snap_to_edge(enabled: bool) {
    update_settings(|s| s.windows_pet_snap_to_edge = enabled);
}

pub(crate) fn load_offline_mode() -> bool {
    read_settings().offline_mode
}
pub(crate) fn persist_offline_mode(enabled: bool) {
    update_settings(|s| s.offline_mode = enabled);
}

pub(crate) fn load_energy_mode() -> String {
    if read_settings().energy_mode == "full" {
        "full".into()
    } else {
        "auto".into()
    }
}

pub(crate) fn load_turn_summary_enabled() -> bool {
    read_settings().turn_summary_enabled
}
pub(crate) fn load_turn_summary_min_secs() -> u64 {
    read_settings().turn_summary_min_secs.clamp(5, 3600)
}
pub(crate) fn persist_turn_summary_settings(enabled: bool, min_secs: u64) {
    update_settings(|s| {
        s.turn_summary_enabled = enabled;
        s.turn_summary_min_secs = min_secs.clamp(5, 3600);
    });
}

pub(crate) fn load_daily_cost_budget_usd() -> Option<f64> {
    read_settings()
        .daily_cost_budget_usd
        .filter(|v| v.is_finite() && *v > 0.0)
}
pub(crate) fn load_session_spike_tokens_per_min() -> Option<u64> {
    read_settings()
        .session_spike_tokens_per_min
        .filter(|v| *v > 0)
}
pub(crate) fn persist_budget_settings(
    daily_cost_budget_usd: Option<f64>,
    session_spike_tokens_per_min: Option<u64>,
) {
    update_settings(|s| {
        s.daily_cost_budget_usd = daily_cost_budget_usd.filter(|v| v.is_finite() && *v > 0.0);
        s.session_spike_tokens_per_min = session_spike_tokens_per_min.filter(|v| *v > 0);
    });
}

#[cfg(test)]
pub(crate) fn settings_env_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_settings_cache_for_test() {
    *lock_settings_cache() = None;
}
