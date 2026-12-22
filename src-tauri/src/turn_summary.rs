//! Tracks active agent turns and emits lightweight `turn-summary` events when
//! a task finishes, fails, or hits repeated tool failures. Short successful
//! turns update the workspace without triggering a notification.

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{lock_state, pricing, token_history, AgentKind, AppState};

const STALLED_FAILURE_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TurnSummaryStatus {
    Completed,
    Failed,
    Stalled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TurnSummaryEvent {
    pub(crate) session_id: String,
    pub(crate) agent: String,
    pub(crate) cwd: String,
    pub(crate) status: TurnSummaryStatus,
    pub(crate) duration_secs: u64,
    pub(crate) delta_tokens: u64,
    pub(crate) delta_cost_usd: f64,
    pub(crate) files: Vec<String>,
    pub(crate) tests_passed: u32,
    pub(crate) tests_failed: u32,
    pub(crate) silent: bool,
}

#[derive(Debug, Clone)]
struct ActiveTurn {
    started_at: Instant,
    baseline_tokens: u64,
    baseline_cost_usd: f64,
    consecutive_failures: u32,
    stalled_alerted: bool,
    evidence: ToolEvidence,
}

// Retain bounded metadata only. Never store commands, file contents or logs.
#[derive(Debug, Default, Clone)]
struct ToolEvidence {
    files: Vec<String>,
    tests_passed: u32,
    tests_failed: u32,
}

impl ToolEvidence {
    fn record(&mut self, payload: &Value, failed: bool) {
        let tool = payload["tool_name"].as_str().unwrap_or("");
        let input = &payload["tool_input"];
        let response = &payload["tool_response"];
        if matches!(
            tool,
            "Write" | "Edit" | "MultiEdit" | "write_file" | "replace"
        ) && !failed
            && response["is_error"] != true
            && response["success"] != false
        {
            if let Some(name) = input["file_path"]
                .as_str()
                .or_else(|| input["path"].as_str())
            {
                let file: String = name.chars().take(240).collect();
                if !file.is_empty() && self.files.len() < 24 && !self.files.contains(&file) {
                    self.files.push(file);
                }
            }
        }
        if !matches!(tool, "Bash" | "Shell" | "shell" | "run_shell_command") {
            return;
        }
        let command = input["command"].as_str().unwrap_or("").trim();
        if command.contains(['&', '|', ';', '\n', '`', '$', '>', '<']) {
            return;
        }
        let mut args = command.split_whitespace();
        if !matches!(
            (args.next(), args.next(), args.next()),
            (
                Some("npm" | "cargo" | "pnpm" | "yarn" | "go"),
                Some("test"),
                _
            ) | (Some("pytest"), _, _)
                | (Some("vitest"), Some("run"), _)
                | (Some("python" | "python3"), Some("-m"), Some("pytest"))
        ) {
            return;
        }
        let exit = response["exit_code"]
            .as_i64()
            .or_else(|| response["exitCode"].as_i64());
        if let Some(code) = exit {
            if code == 0 && !failed {
                self.tests_passed += 1;
            } else {
                self.tests_failed += 1;
            }
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct TurnTracker {
    turns: HashMap<String, ActiveTurn>,
}

fn total_tokens_of(usage: crate::TokenUsage) -> u64 {
    usage
        .input_tokens
        .saturating_add(usage.output_tokens)
        .saturating_add(usage.cache_read_tokens)
        .saturating_add(usage.cache_creation_tokens)
}

fn session_snapshot_metrics(state: &AppState, session_id: &str) -> (u64, f64) {
    let tokens = lock_state(&state.session_token_usage)
        .get(session_id)
        .copied()
        .map(total_tokens_of)
        .unwrap_or(0);
    let cost = lock_state(&state.session_token_usage_by_model)
        .get(session_id)
        .map(pricing::by_model_cost_usd)
        .unwrap_or(0.0);
    (tokens, cost)
}

impl TurnTracker {
    pub(crate) fn ensure_started(
        &mut self,
        session_id: &str,
        tokens: u64,
        cost: f64,
        now: Instant,
    ) {
        self.turns
            .entry(session_id.to_string())
            .or_insert(ActiveTurn {
                started_at: now,
                baseline_tokens: tokens,
                baseline_cost_usd: cost,
                consecutive_failures: 0,
                stalled_alerted: false,
                evidence: ToolEvidence::default(),
            });
    }

    pub(crate) fn on_tool_success(&mut self, session_id: &str) {
        if let Some(turn) = self.turns.get_mut(session_id) {
            turn.consecutive_failures = 0;
            turn.stalled_alerted = false;
        }
    }

    pub(crate) fn on_tool_failure(
        &mut self,
        session_id: &str,
        agent: &str,
        cwd: &str,
        tokens: u64,
        cost: f64,
        now: Instant,
    ) -> Option<TurnSummaryEvent> {
        let turn = self
            .turns
            .entry(session_id.to_string())
            .or_insert(ActiveTurn {
                started_at: now,
                baseline_tokens: tokens,
                baseline_cost_usd: cost,
                consecutive_failures: 0,
                stalled_alerted: false,
                evidence: ToolEvidence::default(),
            });
        turn.consecutive_failures = turn.consecutive_failures.saturating_add(1);
        if turn.consecutive_failures >= STALLED_FAILURE_THRESHOLD && !turn.stalled_alerted {
            turn.stalled_alerted = true;
            return Some(TurnSummaryEvent {
                session_id: session_id.to_string(),
                agent: agent.to_string(),
                cwd: cwd.to_string(),
                status: TurnSummaryStatus::Stalled,
                files: turn.evidence.files.clone(),
                tests_passed: turn.evidence.tests_passed,
                tests_failed: turn.evidence.tests_failed,
                silent: false,
                duration_secs: now.saturating_duration_since(turn.started_at).as_secs(),
                delta_tokens: tokens.saturating_sub(turn.baseline_tokens),
                delta_cost_usd: (cost - turn.baseline_cost_usd).max(0.0),
            });
        }
        None
    }

    pub(crate) fn finish_turn(
        &mut self,
        session_id: &str,
        agent: &str,
        cwd: &str,
        failed: bool,
        tokens: u64,
        cost: f64,
        min_secs: u64,
        now: Instant,
    ) -> Option<TurnSummaryEvent> {
        let turn = self.turns.remove(session_id)?;
        let duration_secs = now.saturating_duration_since(turn.started_at).as_secs();
        Some(TurnSummaryEvent {
            session_id: session_id.to_string(),
            agent: agent.to_string(),
            cwd: cwd.to_string(),
            status: if failed {
                TurnSummaryStatus::Failed
            } else {
                TurnSummaryStatus::Completed
            },
            duration_secs,
            files: turn.evidence.files,
            tests_passed: turn.evidence.tests_passed,
            tests_failed: turn.evidence.tests_failed,
            silent: !failed && duration_secs < min_secs,
            delta_tokens: tokens.saturating_sub(turn.baseline_tokens),
            delta_cost_usd: (cost - turn.baseline_cost_usd).max(0.0),
        })
    }
}

pub(crate) fn note_turn_start(state: &AppState, session_id: &str) {
    let (tokens, cost) = session_snapshot_metrics(state, session_id);
    lock_state(&state.turn_tracker).ensure_started(session_id, tokens, cost, Instant::now());
}

pub(crate) fn note_tool_outcome(
    app: &AppHandle,
    session_id: &str,
    agent: &AgentKind,
    cwd: &str,
    failed: bool,
    payload: &Value,
) {
    let state = app.state::<AppState>();
    let (tokens, cost) = session_snapshot_metrics(&state, session_id);
    if let Some(turn) = lock_state(&state.turn_tracker).turns.get_mut(session_id) {
        turn.evidence.record(payload, failed);
    }
    let event = if failed {
        lock_state(&state.turn_tracker).on_tool_failure(
            session_id,
            &token_history::agent_kind_key(agent),
            cwd,
            tokens,
            cost,
            Instant::now(),
        )
    } else {
        lock_state(&state.turn_tracker).on_tool_success(session_id);
        None
    };
    if let Some(summary) = event {
        if crate::load_turn_summary_enabled() {
            let _ = app.emit("turn-summary", &summary);
        }
    }
}

pub(crate) fn note_turn_end(
    app: &AppHandle,
    session_id: &str,
    agent: &AgentKind,
    cwd: &str,
    failed: bool,
) {
    let state = app.state::<AppState>();
    crate::reminders::record_focus_turn_completed(app);
    let (tokens, cost) = session_snapshot_metrics(&state, session_id);
    let min_secs = crate::load_turn_summary_min_secs();
    let event = lock_state(&state.turn_tracker).finish_turn(
        session_id,
        &token_history::agent_kind_key(agent),
        cwd,
        failed,
        tokens,
        cost,
        min_secs,
        Instant::now(),
    );
    if let Some(summary) = event {
        if crate::load_turn_summary_enabled() {
            let _ = app.emit("turn-summary", &summary);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TurnSummarySettings {
    pub(crate) enabled: bool,
    pub(crate) min_secs: u64,
}

#[tauri::command]
pub(crate) fn get_turn_summary_settings(_state: State<'_, AppState>) -> TurnSummarySettings {
    TurnSummarySettings {
        enabled: crate::load_turn_summary_enabled(),
        min_secs: crate::load_turn_summary_min_secs(),
    }
}

#[tauri::command]
pub(crate) fn set_turn_summary_settings(enabled: bool, min_secs: u64) -> TurnSummarySettings {
    let clamped = min_secs.clamp(5, 3600);
    crate::persist_turn_summary_settings(enabled, clamped);
    TurnSummarySettings {
        enabled,
        min_secs: clamped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn keeps_only_observed_edits_and_unambiguous_test_exits() {
        use serde_json::json;
        let mut evidence = ToolEvidence::default();
        let edit = json!({"tool_name":"Edit","tool_input":{"file_path":"src/app.ts"}});
        evidence.record(&edit, true);
        assert!(evidence.files.is_empty());
        evidence.record(&edit, false);
        evidence.record(&edit, false);
        assert_eq!(evidence.files, vec!["src/app.ts"]);
        for command in ["npm test", "npm test || true", "echo pytest"] {
            evidence.record(&json!({"tool_name":"Bash","tool_input":{"command":command},"tool_response":{"exit_code":0}}), false);
        }
        evidence.record(
            &json!({"tool_name":"Bash","tool_input":{"command":"pytest"}}),
            false,
        );
        evidence.record(&json!({"tool_name":"Bash","tool_input":{"command":"cargo test"},"tool_response":{"exitCode":1}}), true);
        assert_eq!((evidence.tests_passed, evidence.tests_failed), (1, 1));
    }

    #[test]
    fn silences_only_short_successful_turns() {
        let mut tracker = TurnTracker::default();
        let t0 = Instant::now();
        tracker.ensure_started("s1", 100, 0.01, t0);
        let short = tracker
            .finish_turn(
                "s1",
                "claude",
                "/repo",
                false,
                200,
                0.02,
                15,
                t0 + Duration::from_secs(5),
            )
            .expect("short turns still belong on the board");
        assert!(short.silent);

        tracker.ensure_started("s1", 100, 0.01, t0);
        let done = tracker
            .finish_turn(
                "s1",
                "claude",
                "/repo",
                false,
                350,
                0.05,
                15,
                t0 + Duration::from_secs(20),
            )
            .expect("long turn should summarize");
        assert!(!done.silent);
        assert_eq!(done.status, TurnSummaryStatus::Completed);
        assert_eq!(done.delta_tokens, 250);
        assert_eq!(done.duration_secs, 20);

        tracker.ensure_started("s2", 0, 0.0, t0);
        let failed = tracker
            .finish_turn(
                "s2",
                "codex",
                "/repo",
                true,
                50,
                0.0,
                60,
                t0 + Duration::from_secs(2),
            )
            .expect("failed turn always summarizes");
        assert!(!failed.silent);
        assert_eq!(failed.status, TurnSummaryStatus::Failed);
    }

    #[test]
    fn emits_stalled_once_after_three_consecutive_tool_failures() {
        let mut tracker = TurnTracker::default();
        let t0 = Instant::now();
        assert!(tracker
            .on_tool_failure("s1", "claude", "/repo", 10, 0.0, t0)
            .is_none());
        assert!(tracker
            .on_tool_failure("s1", "claude", "/repo", 20, 0.0, t0)
            .is_none());
        let stalled = tracker
            .on_tool_failure("s1", "claude", "/repo", 30, 0.0, t0)
            .expect("3rd failure stalls");
        assert_eq!(stalled.status, TurnSummaryStatus::Stalled);
        assert!(tracker
            .on_tool_failure("s1", "claude", "/repo", 40, 0.0, t0)
            .is_none());
        tracker.on_tool_success("s1");
        assert!(tracker
            .on_tool_failure("s1", "claude", "/repo", 50, 0.0, t0)
            .is_none());
    }
}
