use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::AppHandle;

use super::*;

const KEY: &str = "atoll-antigravity";
const SCRIPT: &str = "atoll-antigravity-hook.mjs";
static CONFIG_LOCK: Mutex<()> = Mutex::new(());

struct ConfiguredHook {
    node: String,
    legacy: bool,
}

enum ConfigChange<'a> {
    Install(&'a str),
    Uninstall,
    Migrate,
}

fn config_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(".gemini/config/hooks.json"))
}

fn shell_quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

fn hook_group(command: &str) -> Value {
    json!({
        "SessionStart": [{ "type": "command", "command": format!("{command} SessionStart"), "timeout": 5 }],
        "PreInvocation": [{ "type": "command", "command": format!("{command} PreInvocation"), "timeout": 5 }],
        "Stop": [{ "type": "command", "command": format!("{command} Stop"), "timeout": 5 }]
    })
}

// Recognize commands targeting the deployed Atoll script, even when the
// configured Node binary has moved. Extra user handlers make the key a conflict.
fn owned_hook(group: &Value, script: &str) -> Option<ConfiguredHook> {
    let command = group
        .pointer("/SessionStart/0/command")?
        .as_str()?
        .strip_suffix(" SessionStart")?;
    let suffix = format!(" {}", shell_quote(script));
    let quoted_node = command.strip_suffix(&suffix)?;
    let node = quoted_node
        .strip_prefix('\'')?
        .strip_suffix('\'')?
        .replace("'\\''", "'");
    if !Path::new(&node).is_absolute() || shell_quote(&node) != quoted_node {
        return None;
    }
    let mut shape = group.clone();
    if let Some(enabled) = shape.as_object_mut()?.remove("enabled") {
        enabled.as_bool()?;
    }
    let legacy_handler = shape.as_object_mut()?.remove("PreToolUse");
    if legacy_handler.as_ref().is_some_and(|handler| {
        *handler != json!([{
            "matcher": "^(run_command|write_file|edit_file)$",
            "hooks": [{ "type": "command", "command": format!("{command} PreToolUse"), "timeout": 75 }]
        }])
    }) {
        return None;
    }
    (shape == hook_group(command)).then_some(ConfiguredHook {
        node,
        legacy: legacy_handler.is_some(),
    })
}

fn read_config(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Cannot read {}: {error}", path.display())),
    }
}

fn parse_config(original: Option<&[u8]>, path: &Path) -> Result<Value, String> {
    let Some(original) = original else {
        return Ok(json!({}));
    };
    let value: Value = serde_json::from_slice(hook_bridge::strip_utf8_bom(original))
        .map_err(|error| format!("Invalid JSON in {}: {error}", path.display()))?;
    if !value.is_object() {
        return Err(format!("{} must contain a JSON object", path.display()));
    }
    Ok(value)
}

fn update_config(path: &Path, script: &str, change: ConfigChange<'_>) -> Result<(), String> {
    let _guard = lock_state(&CONFIG_LOCK);
    // Follow an existing symlink so atomic replacement preserves the link.
    let path = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => fs::canonicalize(path)
            .map_err(|error| format!("Cannot resolve {}: {error}", path.display()))?,
        _ => path.to_path_buf(),
    };
    let original = read_config(&path)?;
    let mut config = parse_config(original.as_deref(), &path)?;
    let groups = config.as_object_mut().expect("validated JSON object");
    let owned = groups.get(KEY).and_then(|group| owned_hook(group, script));
    match change {
        ConfigChange::Migrate => {
            if !owned.is_some_and(|hook| hook.legacy) {
                return Ok(());
            }
            if let Some(group) = groups.get_mut(KEY).and_then(Value::as_object_mut) {
                group.remove("PreToolUse");
            }
        }
        ConfigChange::Install(_) | ConfigChange::Uninstall
            if owned.is_none() && groups.contains_key(KEY) =>
        {
            return Err(format!(
                "{} contains a conflicting {KEY} hook",
                path.display()
            ));
        }
        ConfigChange::Install(node) => {
            let group = hook_group(&format!("{} {}", shell_quote(node), shell_quote(script)));
            if groups.get(KEY) == Some(&group) {
                return Ok(());
            }
            groups.insert(KEY.into(), group);
        }
        ConfigChange::Uninstall => {
            if groups.remove(KEY).is_none() {
                return Ok(());
            }
        }
    }

    let parent = path.parent().ok_or("Missing hooks config directory")?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    let temp = parent.join(format!(".atoll-hooks-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<(), String> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp).map_err(|error| error.to_string())?;
        if let Ok(metadata) = fs::metadata(&path) {
            file.set_permissions(metadata.permissions())
                .map_err(|error| error.to_string())?;
        }
        serde_json::to_writer_pretty(&mut file, &config).map_err(|error| error.to_string())?;
        file.write_all(b"\n")
            .and_then(|_| file.sync_all())
            .map_err(|error| error.to_string())?;
        if read_config(&path)? != original {
            return Err("Hooks changed while Atoll was editing them. Try again.".into());
        }
        fs::rename(&temp, &path).map_err(|error| error.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|error| format!("Cannot update {}: {error}", path.display()))
}

pub(crate) fn antigravity_hook_status(app: &AppHandle) -> HookStatus {
    let mut status = HookStatus::default();
    if !cfg!(target_os = "macos") || capture::force_hook_uninstalled() {
        return status;
    }
    let Some(path) = config_path() else {
        return status;
    };
    let Some(script) = atoll_local_hooks_dir().map(|dir| dir.join(SCRIPT)) else {
        return status;
    };
    status.settings_path = path.to_string_lossy().into_owned();
    status.script_path = script.to_string_lossy().into_owned();
    let config = read_config(&path).and_then(|bytes| parse_config(bytes.as_deref(), &path));
    let group = config.as_ref().ok().and_then(|config| config.get(KEY));
    let configured = group.and_then(|value| owned_hook(value, &status.script_path));
    if configured.as_ref().is_some_and(|hook| hook.legacy) {
        if let Err(error) = update_config(&path, &status.script_path, ConfigChange::Migrate) {
            eprintln!("Atoll could not migrate the Antigravity hook: {error}");
        }
    }
    status.installed = configured.is_some()
        && group
            .and_then(|value| value.get("enabled"))
            .and_then(Value::as_bool)
            != Some(false);
    if status.installed {
        refresh_deployed_hook_assets_if_needed(app, SCRIPT);
    }
    if configured.is_none() {
        if let Ok(source) = resolve_install_hook_script_path(app, SCRIPT) {
            status.script_path = source;
        }
    }
    let script = Path::new(&status.script_path);
    status.script_found =
        script.is_file() && script.with_file_name("atoll-hook-bridge.mjs").is_file();
    if let Some(hook) = configured {
        status.node_found = node_executable_ready(&hook.node);
        status.node_path = hook.node;
    }
    status.with_observation(app, "antigravity")
}

fn change_installation(app: &AppHandle, install: bool) -> Result<HookStatus, String> {
    if !cfg!(target_os = "macos") {
        return Err("Antigravity hooks are available on macOS.".into());
    }
    let path = config_path().ok_or("Cannot determine home directory")?;
    let script = atoll_local_hooks_dir()
        .ok_or("Cannot determine local data directory")?
        .join(SCRIPT);
    let node = if install {
        let source = resolve_install_hook_script_path(app, SCRIPT)?;
        let node = resolve_node_executable()?;
        materialize_hook_deployment(app, SCRIPT, &source)?;
        Some(node)
    } else {
        None
    };
    let change = node
        .as_deref()
        .map_or(ConfigChange::Uninstall, ConfigChange::Install);
    update_config(&path, &script.to_string_lossy(), change)?;
    if install {
        if let Err(error) = hook_bridge::refresh_bridge_config_file(app) {
            eprintln!("Atoll could not refresh Antigravity bridge config: {error}");
        }
    }
    crate::agent_events::reset(app, "antigravity");
    emit_hook_snapshot_changed(app)?;
    Ok(antigravity_hook_status(app))
}

#[tauri::command]
pub(crate) fn get_antigravity_hook_status(app: AppHandle) -> Result<HookStatus, String> {
    Ok(antigravity_hook_status(&app))
}

#[tauri::command]
pub(crate) fn install_antigravity_hooks(app: AppHandle) -> Result<HookStatus, String> {
    change_installation(&app, true)
}

#[tauri::command]
pub(crate) fn uninstall_antigravity_hooks(app: AppHandle) -> Result<HookStatus, String> {
    change_installation(&app, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_config() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("atoll-antigravity-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        (root.join("hooks.json"), root)
    }

    #[test]
    fn install_reinstall_and_uninstall_only_touch_the_atoll_group() {
        let (path, root) = temporary_config();
        let script = "/Atoll's data/atoll-antigravity-hook.mjs";
        let gemini = root.join("settings.json");
        let gemini_settings = br#"{"hooks":{"BeforeTool":[]}}"#;
        fs::write(&gemini, gemini_settings).unwrap();
        let other_hooks = json!({
            "$schema": "https://example.com/schema",
            "personal": {"PreInvocation": [{"command": "echo x"}]}
        });
        fs::write(&path, other_hooks.to_string()).unwrap();

        update_config(&path, script, ConfigChange::Install("/bin/old node")).unwrap();
        let first = fs::read(&path).unwrap();
        update_config(&path, script, ConfigChange::Install("/bin/old node")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), first);
        update_config(&path, script, ConfigChange::Install("/bin/new node")).unwrap();

        let result: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let group = &result[KEY];
        let hook = owned_hook(group, script).unwrap();
        assert_eq!(hook.node, "/bin/new node");
        assert!(!hook.legacy);
        assert!(group.get("PreToolUse").is_none());
        assert!(group["Stop"][0]["command"]
            .as_str()
            .unwrap()
            .ends_with(" Stop"));

        update_config(&path, script, ConfigChange::Uninstall).unwrap();
        update_config(&path, script, ConfigChange::Uninstall).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
            other_hooks
        );
        assert_eq!(fs::read(&gemini).unwrap(), gemini_settings);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn migration_removes_only_the_owned_legacy_tool_handler() {
        let (path, root) = temporary_config();
        let script = "/Atoll's data/atoll-antigravity-hook.mjs";
        let command = "'/bin/old node' '/Atoll'\\''s data/atoll-antigravity-hook.mjs'";
        let mut current_group = hook_group(command);
        current_group["enabled"] = json!(false);
        let mut legacy_group = current_group.clone();
        legacy_group["PreToolUse"] = json!([{
            "matcher": "^(run_command|write_file|edit_file)$",
            "hooks": [{ "type": "command", "command": format!("{command} PreToolUse"), "timeout": 75 }]
        }]);
        let hook = owned_hook(&legacy_group, script).unwrap();
        assert!(hook.legacy);
        assert_eq!(hook.node, "/bin/old node");
        let mut config = json!({
            "atoll-antigravity": legacy_group,
            "personal": { "PreToolUse": [{ "hooks": [{ "command": "echo personal" }] }] }
        });
        let mut edited_config = config.clone();
        edited_config[KEY]["PreToolUse"][0]["hooks"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "command": "echo personal" }));
        let edited = edited_config.to_string();
        fs::write(&path, &edited).unwrap();
        update_config(&path, script, ConfigChange::Migrate).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);

        fs::write(&path, config.to_string()).unwrap();
        update_config(&path, script, ConfigChange::Migrate).unwrap();
        let migrated = fs::read(&path).unwrap();
        config[KEY] = current_group;
        assert_eq!(serde_json::from_slice::<Value>(&migrated).unwrap(), config);
        update_config(&path, script, ConfigChange::Migrate).unwrap();
        assert_eq!(fs::read(&path).unwrap(), migrated);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_and_foreign_config_are_preserved() {
        let (path, root) = temporary_config();
        for original in [
            b"{\"incomplete\":".as_slice(),
            b"[]".as_slice(),
            br#"{"atoll-antigravity":{"SessionStart":[{"command": "echo foreign"}]}}"#,
        ] {
            fs::write(&path, original).unwrap();
            for change in [ConfigChange::Install("/bin/node"), ConfigChange::Uninstall] {
                assert!(update_config(&path, "/Atoll/atoll-antigravity-hook.mjs", change).is_err());
                assert_eq!(fs::read(&path).unwrap(), original);
            }
        }
        fs::remove_dir_all(root).unwrap();
    }
}
