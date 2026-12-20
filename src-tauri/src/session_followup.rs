//! Quick follow-up dispatcher for session chat.
//!
//! - CLI agents (`claude`, `codex`) attempt a background resume command when
//!   their binary is installed locally.
//! - IDE and other agents (or missing CLI binaries) copy the follow-up prompt
//!   to the clipboard and focus the target agent window/terminal.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{clipboard_history, lock_state, platform, token_history, AgentKind, AppState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FollowupResult {
    pub(crate) mode: String, // "dispatched" | "copied_and_focused"
    pub(crate) message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FollowupCompletedEvent {
    pub(crate) session_id: String,
    pub(crate) ok: bool,
    pub(crate) message: String,
}

pub(crate) fn build_cli_followup_args(
    agent: &AgentKind,
    session_id: &str,
    prompt: &str,
) -> Option<(&'static str, Vec<String>)> {
    match agent {
        AgentKind::Claude => Some((
            "claude",
            vec![
                "--resume".to_string(),
                session_id.to_string(),
                "-p".to_string(),
                prompt.to_string(),
            ],
        )),
        AgentKind::Codex => Some((
            "codex",
            vec![
                "exec".to_string(),
                "resume".to_string(),
                session_id.to_string(),
                prompt.to_string(),
            ],
        )),
        _ => None,
    }
}

fn find_session_meta(state: &AppState, session_id: &str) -> Option<(AgentKind, String)> {
    if let Some(info) = lock_state(&state.known_sessions).get(session_id) {
        return Some((info.agent.clone(), info.cwd.clone()));
    }
    lock_state(&state.requests)
        .iter()
        .find(|r| r.session == session_id)
        .map(|r| (r.agent.clone(), r.cwd.clone()))
}

#[tauri::command]
pub(crate) async fn send_session_followup(
    app: AppHandle,
    session_id: String,
    prompt: String,
) -> Result<FollowupResult, String> {
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("Follow-up prompt cannot be empty".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (agent, cwd) = {
            let state = app.state::<AppState>();
            find_session_meta(&state, &session_id).ok_or_else(|| "Session not found".to_string())?
        };

        if let Some((bin, args)) = build_cli_followup_args(&agent, &session_id, &prompt) {
            let mut cmd = Command::new(bin);
            cmd.args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .stdin(Stdio::null());
            if !cwd.is_empty() && cwd != "." && Path::new(&cwd).is_dir() {
                cmd.current_dir(&cwd);
            }
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            if let Ok(child) = cmd.spawn() {
                let app_clone = app.clone();
                let sid = session_id.clone();
                let label = crate::hook_bridge::agent_resolved_label(&agent).to_string();
                std::thread::spawn(move || {
                    let outcome = child.wait_with_output();
                    let (ok, message) = match outcome {
                        Ok(out) if out.status.success() => {
                            (true, format!("{label} completed follow-up"))
                        }
                        Ok(out) => {
                            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                            let short = if err.is_empty() {
                                format!("{label} exited with {}", out.status)
                            } else {
                                err.chars().take(160).collect()
                            };
                            (false, short)
                        }
                        Err(e) => (false, e.to_string()),
                    };
                    let _ = app_clone.emit(
                        "followup-completed",
                        FollowupCompletedEvent {
                            session_id: sid,
                            ok,
                            message,
                        },
                    );
                });
                return Ok(FollowupResult {
                    mode: "dispatched".into(),
                    message: format!(
                        "Dispatched to {}",
                        crate::hook_bridge::agent_resolved_label(&agent)
                    ),
                });
            }
        }

        // Graceful fallback: copy prompt to clipboard and focus the agent app/terminal.
        let _ = crate::write_clipboard_payload(
            &app,
            &clipboard_history::ClipboardPayload::Text(prompt),
        );
        let agent_key = token_history::agent_kind_key(&agent);
        let state_ref = app.state::<AppState>();
        let _ = platform::open_agent_app(&app, &state_ref, &agent_key, &cwd, Some(&session_id));
        Ok(FollowupResult {
            mode: "copied_and_focused".into(),
            message: format!(
                "Copied & focused {}",
                crate::hook_bridge::agent_resolved_label(&agent)
            ),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_expected_cli_args_for_claude_and_codex() {
        let (bin, args) =
            build_cli_followup_args(&AgentKind::Claude, "sess-1", "run tests").expect("claude");
        assert_eq!(bin, "claude");
        assert_eq!(args, vec!["--resume", "sess-1", "-p", "run tests"]);

        let (bin, args) =
            build_cli_followup_args(&AgentKind::Codex, "sess-2", "fix lint").expect("codex");
        assert_eq!(bin, "codex");
        assert_eq!(args, vec!["exec", "resume", "sess-2", "fix lint"]);

        assert!(build_cli_followup_args(&AgentKind::Cursor, "c1", "hi").is_none());
    }
}
