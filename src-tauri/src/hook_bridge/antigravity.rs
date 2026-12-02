use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::*;

pub(super) fn route_antigravity_request(
    app: AppHandle,
    request: HttpRequest,
    stream: &TcpStream,
) -> Result<Value, String> {
    let payload: Value = serde_json::from_slice(strip_utf8_bom(&request.body))
        .map_err(|error| format!("Invalid Antigravity hook payload: {error}"))?;
    let event = payload["hook_event_name"].as_str().unwrap_or_default();
    let fallback = antigravity_defer_response(event);
    let Some(payload) = normalize_payload(&payload) else {
        return Ok(fallback);
    };

    if event == "PreToolUse" {
        let state = app.state::<AppState>();
        remember_session(&state, &payload);
        drop(state);
        return submit_blocking_permission_request(
            app,
            payload,
            stream,
            permission_request,
            event,
            PermissionResponseStyle::Antigravity,
        )
        .or(Ok(fallback));
    }

    enqueue_observer(ObserverJob {
        app,
        hook_event_name: event.to_string(),
        payload,
        kind: ObserverKind::Antigravity,
        generation: 0,
        received_at: 0,
    })?;
    Ok(fallback)
}

fn normalize_payload(payload: &Value) -> Option<Value> {
    let client = payload.get("client")?.as_str()?;
    if !matches!(client, "app" | "cli") {
        return None;
    }
    let session = payload.get("session_id")?.as_str()?.trim();
    if session.is_empty() || session.len() > 256 {
        return None;
    }
    let event = payload.get("hook_event_name")?.as_str()?;
    let cwd = payload["cwd"]
        .as_str()
        .filter(|path| std::path::Path::new(path).is_absolute())
        .unwrap_or(".");
    // Existing session bookkeeping keys by ID across all providers.
    let mut normalized = json!({
        "hook_event_name": event,
        "session_id": format!("antigravity:{session}"),
        "client": client,
        "cwd": cwd,
    });
    match event {
        "SessionStart" | "PreInvocation" | "Stop" => {}
        "PreToolUse" => {
            let tool = payload.get("tool_name")?.as_str()?;
            let key = match tool {
                "run_command" => "command",
                "write_file" | "edit_file" => "file_path",
                _ => return None,
            };
            let label = payload["tool_input"][key].as_str()?;
            if label.trim().is_empty() || label.len() > MAX_PERMISSION_LABEL_CHARS {
                return None;
            }
            normalized["tool_name"] = json!(tool);
            normalized["tool_input"] = json!({ key: label });
            if let Some(id) = payload["tool_use_id"].as_str().filter(|id| id.len() <= 256) {
                normalized["tool_use_id"] = json!(id);
            }
        }
        _ => return None,
    }
    Some(normalized)
}

fn permission_request(
    id: String,
    payload: Value,
    requested_at: String,
) -> Option<PermissionRequest> {
    let mut request = permission_request_from_tool_payload(
        id,
        payload,
        requested_at,
        AgentKind::Antigravity,
        false,
    )?;
    // The command itself already occupies the card's main line.
    if request.tool_name == "run_command" {
        request.detail.clear();
    }
    Some(request)
}

fn remember_session(state: &AppState, payload: &Value) {
    if let Some(session) = payload_session_id(payload) {
        let cwd = payload["cwd"].as_str().unwrap_or(".");
        register_known_session(state, session, AgentKind::Antigravity, cwd, None);
        touch_session_activity(state, session);
    }
}

pub(super) fn process_antigravity_observer_event(app: &AppHandle, payload: &Value) {
    let state = app.state::<AppState>();
    remember_session(&state, payload);
    if let Some(session) = payload_session_id(payload) {
        if let Err(error) = refresh_session_token_usage(&state, session, None, Some(&AgentKind::Antigravity)) {
            eprintln!("Atoll Antigravity token refresh failed: {error}");
        }
    }
    schedule_observer_snapshot_emit(app);
}

pub(super) fn antigravity_defer_response(event: &str) -> Value {
    if matches!(event, "PreToolUse" | "Stop") {
        json!({ "decision": "allow" })
    } else {
        json!({})
    }
}

pub(super) fn antigravity_permission_response(decision: Decision, note: &str) -> Value {
    match decision {
        Decision::Approved => antigravity_defer_response("PreToolUse"),
        Decision::Denied => json!({
            "decision": "deny",
            "reason": if note.trim().is_empty() { "Denied in Atoll." } else { note.trim() },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_permission_keeps_only_the_command_or_path() {
        for (client, tool, key, label) in [
            ("app", "run_command", "command", "printf atoll"),
            ("cli", "write_file", "file_path", "/project/file.txt"),
            ("cli", "edit_file", "file_path", "/project/file.txt"),
        ] {
            let payload = json!({
                "hook_event_name": "PreToolUse",
                "client": client,
                "session_id": "123",
                "cwd": "/project",
                "tool_name": tool,
                "tool_use_id": "tool-123",
                "tool_input": { key: label, "Content": "private content" },
                "lastUserInput": "private prompt",
                "transcript_path": "/internal/log",
            });
            let normalized = normalize_payload(&payload).unwrap();
            assert_eq!(normalized["tool_input"], json!({ key: label }));
            let request = permission_request("id".into(), normalized, "now".into()).unwrap();
            assert_eq!(request.session, "antigravity:123");
            assert_eq!(request.cwd, "/project");
            assert_eq!(request.tool_use_id.as_deref(), Some("tool-123"));
            assert!(request.command.contains(label));
            assert!(!request.supports_always);
            assert!(request.transcript_path.is_none());
        }
    }

    #[test]
    fn ignored_payloads_and_native_permission_responses() {
        let mut input = json!({
            "hook_event_name": "PreToolUse",
            "client": "cli",
            "session_id": "session",
            "tool_name": "read_file",
        });
        assert!(normalize_payload(&input).is_none());
        input["hook_event_name"] = json!("SessionStart");
        assert!(normalize_payload(&input).is_some());
        input["client"] = json!("ide");
        assert!(normalize_payload(&input).is_none());

        assert_eq!(
            antigravity_permission_response(Decision::Approved, ""),
            json!({"decision": "allow"})
        );
        assert_eq!(
            antigravity_permission_response(Decision::Denied, " stop "),
            json!({"decision": "deny", "reason": "stop"})
        );
        assert_eq!(
            antigravity_defer_response("PreToolUse"),
            json!({"decision": "allow"})
        );
        assert_eq!(
            antigravity_defer_response("Stop"),
            json!({"decision": "allow"})
        );
        assert_eq!(antigravity_defer_response("PreInvocation"), json!({}));
    }
}
