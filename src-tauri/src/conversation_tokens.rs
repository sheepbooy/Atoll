//! Read Antigravity and DeepSeek Harness usage from their durable logs,
//! independently of Atoll's persisted token totals for other agents.

use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use crate::local_time::{format_local_day_key, local_day_key_from_iso};
use crate::token_history::{agent_kind_key, TokenHistoryDay};
use crate::{
    antigravity_log, antigravity_logs, dsh_log, dsh_logs, lock_state, pricing, AgentKind, AppState,
    TokenUsage,
};

mod dsh;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DailyUsage {
    pub(crate) total: TokenUsage,
    pub(crate) by_model: HashMap<String, TokenUsage>,
}

#[derive(Default)]
pub(crate) struct ConversationTokens {
    sessions: HashMap<(AgentKind, String), UsageLog>,
    revision: u64,
}

struct UsageLog {
    revision: (u64, Option<SystemTime>),
    days: HashMap<String, DailyUsage>,
}

impl ConversationTokens {
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn sessions_on(&self, date: &str) -> HashMap<(AgentKind, String), DailyUsage> {
        self.sessions
            .iter()
            .filter_map(|(session, log)| Some((session.clone(), log.days.get(date)?.clone())))
            .collect()
    }

    pub(crate) fn add_to_history(&self, days: &mut [TokenHistoryDay]) {
        let mut by_date: HashMap<_, _> =
            days.iter_mut().map(|day| (day.date.clone(), day)).collect();
        for ((agent, _), log) in &self.sessions {
            let agent = agent_kind_key(agent);
            for (date, usage) in &log.days {
                let Some(day) = by_date.get_mut(date) else {
                    continue;
                };
                day.usage.add_assign(usage.total.into());
                day.by_agent
                    .entry(agent.clone())
                    .or_default()
                    .add_assign(usage.total.into());
                for (model, tokens) in &usage.by_model {
                    day.by_model
                        .entry(model.clone())
                        .or_default()
                        .add_assign((*tokens).into());
                }
            }
        }
    }
}

pub(crate) fn refresh_since(state: &AppState, start_date: &str) {
    if cfg!(target_os = "macos") {
        refresh_recent_logs(
            state,
            &AgentKind::Antigravity,
            antigravity_logs(),
            start_date,
        );
    }
    refresh_recent_logs(state, &AgentKind::Dsh, dsh_logs(), start_date);
}

fn refresh_recent_logs(
    state: &AppState,
    agent: &AgentKind,
    logs: Vec<(String, PathBuf)>,
    start_date: &str,
) {
    for (session, path) in logs {
        let modified = fs::metadata(&path).and_then(|metadata| metadata.modified());
        if modified.is_ok_and(|modified| {
            let local = chrono::DateTime::<chrono::Local>::from(modified);
            format_local_day_key(local.date_naive()).as_str() < start_date
        }) {
            continue;
        }
        if let Err(error) = refresh_log(state, agent, &session, &path) {
            eprintln!("Atoll {agent:?} token refresh failed: {error}");
        }
    }
}

pub(crate) fn refresh_session(
    state: &AppState,
    session: &str,
    agent: &AgentKind,
) -> Result<(), String> {
    let path = match agent {
        AgentKind::Antigravity => antigravity_log(session),
        AgentKind::Dsh => dsh_log(session),
        _ => return Ok(()),
    }?;
    let Some(path) = path else {
        return Ok(());
    };
    if let Some(known) = lock_state(&state.known_sessions).get_mut(session) {
        known.transcript_path = Some(path.to_string_lossy().into_owned());
    }
    refresh_log(state, agent, session, &path).map_err(|error| error.to_string())
}

fn revision(metadata: Metadata) -> (u64, Option<SystemTime>) {
    (metadata.len(), metadata.modified().ok())
}

fn refresh_log(
    state: &AppState,
    agent: &AgentKind,
    session: &str,
    path: &Path,
) -> std::io::Result<()> {
    let file = File::open(path)?;
    let scanned_revision = revision(file.metadata()?);
    let key = (agent.clone(), session.to_owned());
    if lock_state(&state.conversation_tokens)
        .sessions
        .get(&key)
        .is_some_and(|cached| scanned_revision.1.is_some() && cached.revision == scanned_revision)
    {
        return Ok(());
    }

    let snapshot = file.take(scanned_revision.0);
    let days = match agent {
        AgentKind::Antigravity => read_antigravity_usage(BufReader::new(snapshot)),
        AgentKind::Dsh => dsh::read_usage(zstd::stream::read::Decoder::new(snapshot)?, session),
        _ => return Ok(()),
    }?;
    // A transcript can be rewritten while it is being read. Commit only a
    // stable read, so a late scan cannot overwrite fresher counters.
    let mut cache = lock_state(&state.conversation_tokens);
    if revision(fs::metadata(path)?) == scanned_revision {
        if cache
            .sessions
            .get(&key)
            .map_or(true, |cached| cached.days != days)
        {
            cache.revision = cache.revision.wrapping_add(1);
        }
        cache.sessions.insert(
            key,
            UsageLog {
                revision: scanned_revision,
                days,
            },
        );
    }
    Ok(())
}

#[derive(Deserialize)]
struct LogStep<'a> {
    source: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    step_index: u64,
    created_at: &'a str,
    model: Option<String>,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    cache_creation_tokens: u64,
}

fn read_antigravity_usage(
    mut reader: impl BufRead,
) -> std::io::Result<HashMap<String, DailyUsage>> {
    let mut steps = HashMap::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let Ok(step) = serde_json::from_slice::<LogStep<'_>>(&line) else {
            continue;
        };
        if step.source != "MODEL" || step.kind != "PLANNER_RESPONSE" {
            continue;
        }
        let Some(day) = local_day_key_from_iso(step.created_at) else {
            continue;
        };
        let usage = TokenUsage {
            input_tokens: step.input_tokens,
            output_tokens: step.output_tokens,
            cache_read_tokens: step.cache_read_tokens,
            cache_creation_tokens: step.cache_creation_tokens,
        };
        let model = step
            .model
            .filter(|model| !model.trim().is_empty())
            .unwrap_or_else(|| pricing::UNKNOWN_MODEL.into());
        steps.insert(step.step_index, (day, model, usage));
    }

    let mut days = HashMap::<_, DailyUsage>::new();
    for (day, model, usage) in steps.into_values() {
        if usage.is_zero() {
            continue;
        }
        let daily = days.entry(day).or_default();
        daily.total.add_assign(usage);
        daily.by_model.entry(model).or_default().add_assign(usage);
    }
    Ok(days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token_history::TokenUsageRecord;
    use serde_json::json;

    #[test]
    fn counts_model_steps_once_and_joins_their_local_days_to_history() {
        let today = "2026-12-02T09:00:00Z";
        let yesterday = "2026-12-01T09:00:00Z";
        let day_key = local_day_key_from_iso(today).unwrap();
        let log = [
            json!({"step_index": 0, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": today, "model": "gemini-test", "input_tokens": 10}),
            json!({"step_index": 0, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": today, "model": "gemini-test", "input_tokens": 100, "output_tokens": 15, "cache_read_tokens": 700}),
            json!({"step_index": 1, "source": "SYSTEM", "type": "CHECKPOINT", "created_at": today, "input_tokens": 5000}),
            json!({"step_index": 2, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": yesterday, "output_tokens": 7}),
        ].iter().map(serde_json::Value::to_string).collect::<Vec<_>>().join("\n");
        let days = read_antigravity_usage(log.as_bytes()).unwrap();
        let current = days.get(&day_key).unwrap();
        assert_eq!(current.total.input_tokens, 100);
        assert_eq!(current.total.output_tokens, 15);
        assert_eq!(current.total.cache_read_tokens, 700);
        assert_eq!(current.by_model["gemini-test"], current.total);
        assert_eq!(
            days[&local_day_key_from_iso(yesterday).unwrap()]
                .total
                .output_tokens,
            7
        );

        let tokens = ConversationTokens {
            sessions: HashMap::from([(
                (AgentKind::Antigravity, "antigravity:test".into()),
                UsageLog {
                    revision: (0, None),
                    days,
                },
            )]),
            ..Default::default()
        };
        let original = TokenUsageRecord {
            input_tokens: 200,
            ..Default::default()
        };
        let mut history = [TokenHistoryDay {
            date: day_key,
            usage: original,
            by_agent: HashMap::from([("codex".into(), original)]),
            by_model: HashMap::from([("gemini-test".into(), original)]),
            by_project: HashMap::new(),
            by_project_model: HashMap::new(),
        }];
        tokens.add_to_history(&mut history);
        assert_eq!(history[0].usage.input_tokens, 300);
        assert_eq!(history[0].by_agent["antigravity"].input_tokens, 100);
        assert_eq!(history[0].by_model["gemini-test"].input_tokens, 300);
    }
}
