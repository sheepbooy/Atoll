//! Tracks active agent turns and emits lightweight `turn-summary` events when
//! a long-running task finishes, fails, or hits repeated tool failures.

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;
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
}

#[derive(Debug, Clone)]
struct ActiveTurn {
    started_at: Instant,
    baseline_tokens: u64,
    baseline_cost_usd: f64,
    consecutive_failures: u32,
    stalled_alerted: bool,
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
            });
        turn.consecutive_failures = turn.consecutive_failures.saturating_add(1);
        if turn.consecutive_failures >= STALLED_FAILURE_THRESHOLD && !turn.stalled_alerted {
            turn.stalled_alerted = true;
            return Some(TurnSummaryEvent {
                session_id: session_id.to_string(),
                agent: agent.to_string(),
                cwd: cwd.to_string(),
                status: TurnSummaryStatus::Stalled,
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
        if !failed && duration_secs < min_secs {
            return None;
        }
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
) {
    let state = app.state::<AppState>();
    let (tokens, cost) = session_snapshot_metrics(&state, session_id);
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
    fn emits_completed_only_after_min_duration_and_always_on_failure() {
        let mut tracker = TurnTracker::default();
        let t0 = Instant::now();
        tracker.ensure_started("s1", 100, 0.01, t0);
        assert!(tracker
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
            .is_none());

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
