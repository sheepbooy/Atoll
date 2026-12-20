//! Unified per-agent metadata and hook dispatch registry.
//!
//! Adding a new coding agent only requires registering one [`AgentDescriptor`]
//! entry here (plus its hook installer module), instead of manually updating
//! `compute_listening_online`, `build_hook_health`, `write_bridge_config`, and
//! per-agent IPC switches across the crate.

use serde::Serialize;
use tauri::AppHandle;

use crate::{AgentKind, HookHealthSnapshot, HookStatus};

#[derive(Debug, Clone)]
pub(crate) struct AgentDescriptor {
    #[allow(dead_code)]
    pub(crate) kind: AgentKind,
    pub(crate) key: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) route_path: &'static str,
    pub(crate) bridge_url_key: &'static str,
    pub(crate) supports_blocking_approval: bool,
    pub(crate) supports_updated_input: bool,
    pub(crate) supports_windows: bool,
    pub(crate) status_fn: fn(&AppHandle) -> HookStatus,
    pub(crate) install_fn: fn(AppHandle) -> Result<HookStatus, String>,
    pub(crate) uninstall_fn: fn(AppHandle) -> Result<HookStatus, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentCatalogEntry {
    pub(crate) key: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) route_path: &'static str,
    pub(crate) supports_blocking_approval: bool,
    pub(crate) supports_updated_input: bool,
    pub(crate) supports_windows: bool,
}

impl From<&AgentDescriptor> for AgentCatalogEntry {
    fn from(desc: &AgentDescriptor) -> Self {
        Self {
            key: desc.key,
            display_name: desc.display_name,
            route_path: desc.route_path,
            supports_blocking_approval: desc.supports_blocking_approval,
            supports_updated_input: desc.supports_updated_input,
            supports_windows: desc.supports_windows,
        }
    }
}

pub(crate) const AGENT_REGISTRY: &[AgentDescriptor] = &[
    AgentDescriptor {
        kind: AgentKind::Claude,
        key: "claude",
        display_name: "Claude Code",
        route_path: "/claude/pre-tool-use",
        bridge_url_key: "claudeUrl",
        supports_blocking_approval: true,
        supports_updated_input: true,
        supports_windows: true,
        status_fn: crate::claude_hook_status,
        install_fn: crate::install_claude_hooks,
        uninstall_fn: crate::uninstall_claude_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Codex,
        key: "codex",
        display_name: "Codex",
        route_path: "/codex/hook",
        bridge_url_key: "codexUrl",
        supports_blocking_approval: true,
        supports_updated_input: true,
        supports_windows: true,
        status_fn: crate::codex_hook_status,
        install_fn: crate::install_codex_hooks,
        uninstall_fn: crate::uninstall_codex_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Cursor,
        key: "cursor",
        display_name: "Cursor",
        route_path: "/cursor/hook",
        bridge_url_key: "cursorUrl",
        supports_blocking_approval: false,
        supports_updated_input: true,
        supports_windows: true,
        status_fn: crate::cursor_hook_status,
        install_fn: crate::install_cursor_hooks,
        uninstall_fn: crate::uninstall_cursor_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Zcode,
        key: "zcode",
        display_name: "ZCode",
        route_path: "/zcode/hook",
        bridge_url_key: "zcodeUrl",
        supports_blocking_approval: true,
        supports_updated_input: true,
        supports_windows: true,
        status_fn: crate::zcode_hook_status,
        install_fn: crate::install_zcode_hooks,
        uninstall_fn: crate::uninstall_zcode_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Gemini,
        key: "gemini",
        display_name: "Gemini CLI",
        route_path: "/gemini/hook",
        bridge_url_key: "geminiUrl",
        supports_blocking_approval: true,
        supports_updated_input: true,
        supports_windows: true,
        status_fn: crate::gemini_hook_status,
        install_fn: crate::install_gemini_hooks,
        uninstall_fn: crate::uninstall_gemini_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Antigravity,
        key: "antigravity",
        display_name: "Antigravity",
        route_path: "/antigravity/hook",
        bridge_url_key: "antigravityUrl",
        supports_blocking_approval: false,
        supports_updated_input: false,
        supports_windows: false,
        status_fn: crate::antigravity_hook_status,
        install_fn: crate::install_antigravity_hooks,
        uninstall_fn: crate::uninstall_antigravity_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Opencode,
        key: "opencode",
        display_name: "OpenCode",
        route_path: "/opencode/hook",
        bridge_url_key: "opencodeUrl",
        supports_blocking_approval: true,
        supports_updated_input: false,
        supports_windows: true,
        status_fn: crate::opencode_hook_status,
        install_fn: crate::install_opencode_hooks,
        uninstall_fn: crate::uninstall_opencode_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Dsh,
        key: "dsh",
        display_name: "DeepSeek Harness",
        route_path: "/dsh/hook",
        bridge_url_key: "dshUrl",
        supports_blocking_approval: true,
        supports_updated_input: false,
        supports_windows: true,
        status_fn: crate::dsh_hook_status,
        install_fn: crate::install_dsh_hooks,
        uninstall_fn: crate::uninstall_dsh_hooks,
    },
    AgentDescriptor {
        kind: AgentKind::Pi,
        key: "pi",
        display_name: "Pi",
        route_path: "/pi/hook",
        bridge_url_key: "piUrl",
        supports_blocking_approval: true,
        supports_updated_input: false,
        supports_windows: true,
        status_fn: crate::pi_hook_status,
        install_fn: crate::install_pi_hooks,
        uninstall_fn: crate::uninstall_pi_hooks,
    },
];

pub(crate) fn find_agent(key: &str) -> Option<&'static AgentDescriptor> {
    AGENT_REGISTRY.iter().find(|entry| entry.key == key)
}

#[allow(dead_code)]
pub(crate) fn find_agent_by_kind(kind: &AgentKind) -> Option<&'static AgentDescriptor> {
    AGENT_REGISTRY.iter().find(|entry| &entry.kind == kind)
}

pub(crate) fn is_agent_supported_on_current_os(desc: &AgentDescriptor) -> bool {
    cfg!(target_os = "macos") || desc.supports_windows
}

pub(crate) fn set_hook_health_slot(
    snapshot: &mut HookHealthSnapshot,
    key: &str,
    status: HookStatus,
) {
    match key {
        "claude" => snapshot.claude = status,
        "codex" => snapshot.codex = status,
        "cursor" => snapshot.cursor = status,
        "zcode" => snapshot.zcode = status,
        "gemini" => snapshot.gemini = status,
        "antigravity" => snapshot.antigravity = status,
        "opencode" => snapshot.opencode = status,
        "dsh" => snapshot.dsh = status,
        "pi" => snapshot.pi = status,
        _ => {}
    }
}

pub(crate) fn bridge_urls_json(
    host: &str,
    port: u16,
) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    for entry in AGENT_REGISTRY {
        map.insert(
            entry.bridge_url_key.to_string(),
            serde_json::Value::String(format!("http://{host}:{port}{}", entry.route_path)),
        );
    }
    map
}

#[tauri::command]
pub(crate) fn get_agent_catalog() -> Vec<AgentCatalogEntry> {
    AGENT_REGISTRY.iter().map(AgentCatalogEntry::from).collect()
}

#[tauri::command]
pub(crate) fn get_agent_hook_status(app: AppHandle, agent: String) -> Result<HookStatus, String> {
    let desc = find_agent(&agent).ok_or_else(|| format!("Unknown agent: {agent}"))?;
    Ok((desc.status_fn)(&app))
}

#[tauri::command]
pub(crate) fn install_agent_hooks(app: AppHandle, agent: String) -> Result<HookStatus, String> {
    let desc = find_agent(&agent).ok_or_else(|| format!("Unknown agent: {agent}"))?;
    (desc.install_fn)(app)
}

#[tauri::command]
pub(crate) fn uninstall_agent_hooks(app: AppHandle, agent: String) -> Result<HookStatus, String> {
    let desc = find_agent(&agent).ok_or_else(|| format!("Unknown agent: {agent}"))?;
    (desc.uninstall_fn)(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_contains_all_unique_agents() {
        let mut keys = HashSet::new();
        let mut routes = HashSet::new();
        let mut url_keys = HashSet::new();
        for desc in AGENT_REGISTRY {
            assert!(keys.insert(desc.key), "duplicate key {}", desc.key);
            assert!(
                routes.insert(desc.route_path),
                "duplicate route {}",
                desc.route_path
            );
            assert!(
                url_keys.insert(desc.bridge_url_key),
                "duplicate bridge url key {}",
                desc.bridge_url_key
            );
        }
        assert!(keys.contains("dsh"));
        assert!(keys.contains("antigravity"));
        assert_eq!(AGENT_REGISTRY.len(), 9);
    }

    #[test]
    fn bridge_urls_cover_every_registered_agent() {
        let urls = bridge_urls_json("127.0.0.1", 47_777);
        assert_eq!(urls.len(), AGENT_REGISTRY.len());
        assert_eq!(
            urls["dshUrl"].as_str(),
            Some("http://127.0.0.1:47777/dsh/hook")
        );
        assert_eq!(
            urls["claudeUrl"].as_str(),
            Some("http://127.0.0.1:47777/claude/pre-tool-use")
        );
    }
}
