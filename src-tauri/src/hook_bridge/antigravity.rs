use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::*;

pub(super) fn route_antigravity_request(
    app: AppHandle,
    request: HttpRequest,
) -> Result<Value, String> {
    let payload: Value = serde_json::from_slice(strip_utf8_bom(&request.body))
        .map_err(|error| format!("Invalid Antigravity hook payload: {error}"))?;
    let event = payload["hook_event_name"].as_str().unwrap_or_default();
    let response = observer_response(event);
    let Some(payload) = normalize_observer_payload(&payload) else {
        return Ok(response);
    };

    enqueue_observer(ObserverJob {
        app,
        hook_event_name: event.to_string(),
        payload,
        kind: ObserverKind::Antigravity,
        generation: 0,
        received_at: 0,
    })?;
    Ok(response)
}

fn normalize_observer_payload(payload: &Value) -> Option<Value> {
    let event = payload.get("hook_event_name")?.as_str()?;
    if !matches!(event, "SessionStart" | "PreInvocation" | "Stop") {
        return None;
    }
    let client = payload.get("client")?.as_str()?;
    if !matches!(client, "app" | "cli") {
        return None;
    }
    let session = payload.get("session_id")?.as_str()?.trim();
    if session.is_empty() || session.len() > 256 {
        return None;
    }
    let cwd = payload["cwd"]
        .as_str()
        .filter(|path| std::path::Path::new(path).is_absolute())
        .unwrap_or(".");
    // Existing session bookkeeping keys by ID across all providers.
    Some(json!({
        "hook_event_name": event,
        "session_id": format!("antigravity:{session}"),
        "client": client,
        "cwd": cwd,
    }))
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
        if let Err(error) =
            refresh_session_token_usage(&state, session, None, Some(&AgentKind::Antigravity))
        {
            eprintln!("Atoll Antigravity token refresh failed: {error}");
        }
    }
    schedule_observer_snapshot_emit(app);
}

fn observer_response(event: &str) -> Value {
    // Older shims can still send PreToolUse. Delegate straight to native policy.
    if matches!(event, "PreToolUse" | "Stop") {
        json!({ "decision": "allow" })
    } else {
        json!({})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_events_keep_only_the_session_metadata() {
        for client in ["app", "cli"] {
            for event in ["SessionStart", "PreInvocation", "Stop"] {
                let payload = json!({
                    "hook_event_name": event,
                    "client": client,
                    "session_id": " 123 ",
                    "cwd": "/project",
                    "lastUserInput": "private prompt",
                    "transcript_path": "/internal/log",
                });
                assert_eq!(
                    normalize_observer_payload(&payload),
                    Some(json!({
                        "hook_event_name": event,
                        "client": client,
                        "session_id": "antigravity:123",
                        "cwd": "/project",
                    }))
                );
            }
        }
    }

    #[test]
    fn legacy_tool_calls_defer_to_native_permissions_without_an_observer_event() {
        let mut input = json!({
            "hook_event_name": "PreToolUse",
            "client": "cli",
            "session_id": "session",
            "tool_name": "run_command",
            "tool_input": { "command": "printf atoll" },
        });
        assert!(normalize_observer_payload(&input).is_none());
        assert_eq!(
            observer_response("PreToolUse"),
            json!({ "decision": "allow" })
        );

        input["hook_event_name"] = json!("Stop");
        assert!(normalize_observer_payload(&input).is_some());
        assert_eq!(observer_response("Stop"), json!({ "decision": "allow" }));
        input["client"] = json!("ide");
        assert!(normalize_observer_payload(&input).is_none());
        assert_eq!(observer_response("PreInvocation"), json!({}));
    }
}
