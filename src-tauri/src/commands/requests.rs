// Permission-request resolution, archiving and pinning commands.
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use crate::*;

pub(crate) fn resolve_permission_inner(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    decision: Decision,
    note: String,
    updated_input: Option<Value>,
) -> Result<IslandSnapshot, String> {
    let resolved_request = {
        let mut requests = state.requests.lock().map_err(|error| error.to_string())?;
        let Some(request) = requests.iter_mut().find(|request| request.id == id) else {
            return Err(format!("Permission request not found: {id}"));
        };
        if request.status != PermissionStatus::Pending {
            drop(requests);
            return Ok(build_snapshot(app, state));
        }
        request.status = match decision {
            Decision::Approved => PermissionStatus::Approved,
            Decision::Denied => PermissionStatus::Denied,
        };
        if !note.trim().is_empty() {
            request.detail = format!("{} Note: {}", request.detail, note.trim());
        }
        let session_id = request.session.clone();
        let resolved = request.clone();
        let waiter = state
            .hook_waiters
            .lock()
            .map_err(|error| error.to_string())?
            .remove(id);
        if let Some(waiter) = waiter {
            let _ = waiter.send(DecisionWithNote {
                decision,
                note: note.clone(),
                updated_input,
            });
        }
        touch_session_activity(state, &session_id);
        resolved
    };
    approval_history::record_outcome(
        state,
        &resolved_request,
        match decision {
            Decision::Approved => approval_history::HistoryStatus::Approved,
            Decision::Denied => approval_history::HistoryStatus::Denied,
        },
    );
    roll_over_token_usage_if_needed(state);
    let snapshot = build_snapshot(app, state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn resolve_permission_request(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    decision: Decision,
    note: String,
) -> Result<IslandSnapshot, String> {
    resolve_permission_inner(&app, &state, &id, decision, note, None)
}

#[tauri::command]
pub(crate) fn resolve_permission_with_input(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    decision: Decision,
    note: String,
    updated_input: Option<Value>,
) -> Result<IslandSnapshot, String> {
    resolve_permission_inner(&app, &state, &id, decision, note, updated_input)
}

pub(crate) fn is_plan_mode_command(command: &str) -> bool {
    let trimmed = command.trim();
    trimmed == "ExitPlanMode"
        || trimmed == "AskUserQuestion"
        || trimmed.starts_with("ExitPlanMode:")
        || trimmed.starts_with("AskUserQuestion:")
}

pub(crate) fn is_safe_for_bulk_approve(request: &PermissionRequest) -> bool {
    if request.status != PermissionStatus::Pending || request.archived {
        return false;
    }
    if is_plan_mode_command(&request.command) {
        return false;
    }
    let risk = request.risk_level.or_else(|| {
        crate::risk_patterns::assess_request_risk(
            &request.tool_name,
            request.tool_input.as_ref(),
            &request.command,
        )
    });
    risk != Some(crate::risk_patterns::RiskLevel::Danger)
}

#[tauri::command]
pub(crate) fn approve_all_safe_requests(
    app: AppHandle,
    state: State<'_, AppState>,
    agent: Option<String>,
) -> Result<IslandSnapshot, String> {
    let resolved_list: Vec<PermissionRequest> = {
        let mut requests = state.requests.lock().map_err(|error| error.to_string())?;
        let mut approved = Vec::new();
        let mut waiters = state
            .hook_waiters
            .lock()
            .map_err(|error| error.to_string())?;
        for request in requests.iter_mut() {
            if let Some(filter) = agent.as_deref().filter(|s| !s.is_empty()) {
                if crate::token_history::agent_kind_key(&request.agent) != filter {
                    continue;
                }
            }
            if !is_safe_for_bulk_approve(request) {
                continue;
            }
            request.status = PermissionStatus::Approved;
            request.detail = format!("{} Batch-approved from Atoll.", request.detail);
            if let Some(waiter) = waiters.remove(&request.id) {
                let _ = waiter.send(DecisionWithNote {
                    decision: Decision::Approved,
                    note: String::new(),
                    updated_input: None,
                });
            }
            approved.push(request.clone());
        }
        approved
    };

    for req in &resolved_list {
        touch_session_activity(&state, &req.session);
        approval_history::record_outcome(&state, req, approval_history::HistoryStatus::Approved);
    }
    roll_over_token_usage_if_needed(&state);
    let snapshot = build_snapshot(&app, &state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[cfg(test)]
mod bulk_approve_tests {
    use super::*;

    fn req(command: &str, risk: Option<crate::risk_patterns::RiskLevel>) -> PermissionRequest {
        PermissionRequest {
            id: "r1".into(),
            tool_use_id: None,
            agent: AgentKind::Claude,
            tool_name: "Bash".into(),
            session: "s1".into(),
            command: command.into(),
            detail: String::new(),
            cwd: "/repo".into(),
            requested_at: "2026-12-20T00:00:00Z".into(),
            status: PermissionStatus::Pending,
            archived: false,
            supports_always: false,
            transcript_path: None,
            tool_input: None,
            risk_level: risk,
        }
    }

    #[test]
    fn bulk_approve_skips_danger_and_plan_requests() {
        assert!(is_safe_for_bulk_approve(&req("Bash: npm test", None)));
        assert!(is_safe_for_bulk_approve(&req(
            "Bash: npm install",
            Some(crate::risk_patterns::RiskLevel::Caution)
        )));
        assert!(!is_safe_for_bulk_approve(&req(
            "Bash: rm -rf /tmp",
            Some(crate::risk_patterns::RiskLevel::Danger)
        )));
        assert!(!is_safe_for_bulk_approve(&req("Bash: sudo ls", None)));
        assert!(!is_safe_for_bulk_approve(&req("ExitPlanMode", None)));
        assert!(!is_safe_for_bulk_approve(&req("AskUserQuestion", None)));
    }
}

#[tauri::command]
pub(crate) fn set_session_auto_approve(
    state: State<'_, AppState>,
    session: String,
    enabled: bool,
) -> Result<(), String> {
    let mut sessions = state
        .auto_approve_sessions
        .lock()
        .map_err(|error| error.to_string())?;
    if enabled {
        sessions.insert(session);
    } else {
        sessions.remove(&session);
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn archive_request(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<IslandSnapshot, String> {
    let mut requests = state.requests.lock().map_err(|error| error.to_string())?;
    if let Some(request) = requests.iter_mut().find(|r| r.id == id) {
        request.archived = true;
    }
    drop(requests);
    roll_over_token_usage_if_needed(&state);
    let snapshot = build_snapshot(&app, &state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn archive_all_resolved(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<IslandSnapshot, String> {
    // Clone pinned_sessions first and drop its guard so we strictly obey
    // lock order: requests -> known_sessions -> pinned_sessions (never nesting
    // pinned_sessions -> known_sessions).
    let pinned = state
        .pinned_sessions
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let mut requests = state.requests.lock().map_err(|error| error.to_string())?;
    // Archive-all: keep pending requests and requests belonging to pinned sessions.
    requests.retain(|request| {
        request.status == PermissionStatus::Pending || pinned.contains(&request.session)
    });
    // Also remove non-pinned known sessions.
    {
        let mut known = state
            .known_sessions
            .lock()
            .map_err(|error| error.to_string())?;
        known.retain(|session_id, _| pinned.contains(session_id));
    }
    drop(requests);
    roll_over_token_usage_if_needed(&state);
    let snapshot = build_snapshot(&app, &state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn archive_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<IslandSnapshot, String> {
    let removed_pending_ids: Vec<String> = {
        let requests = state.requests.lock().map_err(|error| error.to_string())?;
        requests
            .iter()
            .filter(|request| {
                request.session == session_id && request.status == PermissionStatus::Pending
            })
            .map(|request| request.id.clone())
            .collect()
    };

    for request_id in removed_pending_ids {
        if let Ok(mut waiters) = state.hook_waiters.lock() {
            if let Some(waiter) = waiters.remove(&request_id) {
                let _ = waiter.send(DecisionWithNote {
                    decision: Decision::Denied,
                    note: "Session archived in Atoll.".into(),
                    updated_input: None,
                });
            }
        }
    }

    {
        let mut requests = state.requests.lock().map_err(|error| error.to_string())?;
        // Remove session data outright so retention replay does not keep it visible.
        requests.retain(|request| request.session != session_id);
    }
    {
        let mut known = state
            .known_sessions
            .lock()
            .map_err(|error| error.to_string())?;
        known.remove(&session_id);
    }
    {
        let mut pinned = state
            .pinned_sessions
            .lock()
            .map_err(|error| error.to_string())?;
        pinned.remove(&session_id);
    }
    if let Ok(mut last_seen) = state.session_last_seen.lock() {
        last_seen.remove(&session_id);
    }
    if let Ok(mut totals) = state.session_request_totals.lock() {
        totals.remove(&session_id);
    }
    // Keep session_token_usage so archived sessions still count toward daily totals.
    roll_over_token_usage_if_needed(&state);
    let snapshot = build_snapshot(&app, &state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn pin_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    pinned: bool,
) -> Result<IslandSnapshot, String> {
    {
        let mut pinned_set = state
            .pinned_sessions
            .lock()
            .map_err(|error| error.to_string())?;
        if pinned {
            pinned_set.insert(session_id);
        } else {
            pinned_set.remove(&session_id);
        }
    }
    let snapshot = build_snapshot(&app, &state);
    app.emit("snapshot-changed", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}
