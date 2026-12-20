//! Rolling local diagnostics log (`~/.atoll/logs/atoll.log`) and redacted
//! diagnostics bundle export. Replaces the legacy Cursor debug log writer.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use regex::Regex;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

use crate::{hook_bridge, lock_state, AppState};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const MAX_EXPORT_LOG_LINES: usize = 200;

static LOG_LOCK: Mutex<()> = Mutex::new(());

fn log_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("ATOLL_LOG_PATH") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    dirs::home_dir().map(|home| home.join(".atoll").join("logs").join("atoll.log"))
}

fn export_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("ATOLL_DIAGNOSTICS_EXPORT_DIR") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    dirs::download_dir().or_else(dirs::home_dir)
}

#[cfg(unix)]
fn set_private_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(mode);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_private_mode(_path: &Path, _mode: u32) {}

/// Scrub bearer tokens, API keys, and home-directory usernames from log text.
pub(crate) fn redact_sensitive(input: &str) -> String {
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_VALUE_RE: OnceLock<Regex> = OnceLock::new();

    let bearer_re = BEARER_RE.get_or_init(|| {
        Regex::new(r"(?i)(bearer\s+)[A-Za-z0-9._~+/=-]{8,}").expect("bearer regex")
    });
    let token_re = TOKEN_RE.get_or_init(|| {
        Regex::new(
            r"\b(sk-(?:ant-)?[A-Za-z0-9_-]{12,}|gh[pousr]_[A-Za-z0-9]{12,}|AKIA[0-9A-Z]{16})\b",
        )
        .expect("token regex")
    });
    let kv_re = KEY_VALUE_RE.get_or_init(|| {
        Regex::new(r#"(?i)("(?:token|auth|api[_-]?key|password|secret)"\s*:\s*")([^"]+)(")"#)
            .expect("kv regex")
    });

    let mut out = bearer_re.replace_all(input, "${1}[REDACTED]").into_owned();
    out = token_re.replace_all(&out, "[REDACTED]").into_owned();
    out = kv_re.replace_all(&out, "${1}[REDACTED]${3}").into_owned();
    if let Some(home) = dirs::home_dir() {
        let home_str = home.to_string_lossy();
        if home_str.len() > 3 {
            out = out.replace(home_str.as_ref(), "~");
        }
    }
    out
}

fn rotate_if_needed(path: &Path) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() < MAX_LOG_BYTES {
        return;
    }
    let backup_1 = path.with_extension("log.1");
    let backup_2 = path.with_extension("log.2");
    let _ = fs::remove_file(&backup_2);
    if backup_1.exists() {
        let _ = fs::rename(&backup_1, &backup_2);
    }
    let _ = fs::rename(path, &backup_1);
}

pub(crate) fn log_event(category: &str, location: &str, message: &str, data: Value) {
    let Some(path) = log_path() else {
        return;
    };
    let line = json!({
        "ts": crate::iso_timestamp_now(),
        "category": category,
        "location": location,
        "message": message,
        "data": data,
    });
    let Ok(raw) = serde_json::to_string(&line) else {
        return;
    };
    let scrubbed = redact_sensitive(&raw);
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
        set_private_mode(parent, 0o700);
    }
    rotate_if_needed(&path);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{scrubbed}");
        set_private_mode(&path, 0o600);
    }
}

/// Drop-in debug logger (only writes in debug builds to avoid noisy disk I/O
/// on every hook event during normal operation).
pub fn debug_log(category: &str, location: &str, message: &str, data: Value) {
    #[cfg(not(debug_assertions))]
    {
        let _ = (category, location, message, data);
    }
    #[cfg(debug_assertions)]
    {
        log_event(category, location, message, data);
    }
}

fn read_recent_log_lines(path: &Path, limit: usize) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<String> = content.lines().map(redact_sensitive).collect();
    let start = lines.len().saturating_sub(limit);
    lines[start..].to_vec()
}

pub(crate) fn build_diagnostics_json(app: &AppHandle, state: &AppState) -> Value {
    let hook_health = lock_state(&state.last_hook_health).clone();
    let notch = *lock_state(&state.notch_metrics);
    let port = state.bridge_port.load(std::sync::atomic::Ordering::SeqCst);
    let bridge_reachable = hook_bridge::is_bridge_reachable(app);
    let recent_logs = log_path()
        .map(|p| read_recent_log_lines(&p, MAX_EXPORT_LOG_LINES))
        .unwrap_or_default();
    let settings_json = crate::atoll_settings_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|raw| redact_sensitive(&raw))
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);

    json!({
        "generatedAt": crate::iso_timestamp_now(),
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "bridge": {
            "port": port,
            "reachable": bridge_reachable,
        },
        "notch": notch,
        "hookHealth": hook_health,
        "settings": settings_json,
        "recentLogs": recent_logs,
    })
}

#[tauri::command]
pub(crate) fn export_diagnostics_bundle(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let dir = export_dir().ok_or_else(|| "diagnostics export directory unavailable".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("atoll-diagnostics-{stamp}.json"));
    let bundle = build_diagnostics_json(&app, &state);
    let formatted = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    let scrubbed = redact_sensitive(&formatted);
    fs::write(&path, scrubbed).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_sensitive_scrubs_tokens_and_secrets() {
        let raw = r#"{"token":"super-secret","msg":"Authorization: Bearer abcdef123456789 key=sk-proj1234567890abcdef"}"#;
        let scrubbed = redact_sensitive(raw);
        assert!(!scrubbed.contains("super-secret"));
        assert!(!scrubbed.contains("abcdef123456789"));
        assert!(!scrubbed.contains("sk-proj1234567890abcdef"));
        assert!(scrubbed.contains("[REDACTED]"));
    }

    #[test]
    fn rolling_logger_writes_and_reads_recent_lines() {
        let path =
            std::env::temp_dir().join(format!("atoll-diag-test-{}.log", uuid::Uuid::new_v4()));
        std::env::set_var("ATOLL_LOG_PATH", path.to_string_lossy().as_ref());
        log_event(
            "test",
            "diagnostics.rs",
            "hello",
            json!({"token": "abc123"}),
        );
        let lines = read_recent_log_lines(&path, 10);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("[REDACTED]"));
        let _ = fs::remove_file(&path);
        std::env::remove_var("ATOLL_LOG_PATH");
    }
}
