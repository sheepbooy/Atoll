use std::collections::HashMap;

use serde_json::Value;

use crate::pricing::UNKNOWN_MODEL;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptFormat {
    Claude,
    Codex,
    /// Cursor transcripts use `{"role": ..., "message": {...}}` without a
    /// top-level `"type"` field and currently carry no token-usage data.
    Cursor,
    /// ZCode model-I/O rollouts (`~/.zcode/cli/rollout/model-io-sess_*.jsonl`)
    /// use one `{"type": "model_io"}` line per request+response round trip.
    Zcode,
    Antigravity,
    Dsh,
}

pub struct CodexTokenParseResult {
    #[allow(dead_code)] // parsed for correctness; session UI uses daily_delta increments
    pub session_total: TokenUsageDelta,
    pub daily_delta: TokenUsageDelta,
    pub daily_delta_by_model: HashMap<String, TokenUsageDelta>,
    pub next_offset: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenUsageDelta {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
}

impl TokenUsageDelta {
    pub fn add_assign(&mut self, other: TokenUsageDelta) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.cache_read_tokens = self
            .cache_read_tokens
            .saturating_add(other.cache_read_tokens);
        self.cache_creation_tokens = self
            .cache_creation_tokens
            .saturating_add(other.cache_creation_tokens);
    }
}

pub fn detect_transcript_format_from_line(line: &str) -> Option<TranscriptFormat> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let entry: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return None,
    };

    if let Some(msg_type) = entry.get("type").and_then(Value::as_str) {
        return match msg_type {
            "session_meta" | "response_item" | "event_msg" | "turn_context" => {
                Some(TranscriptFormat::Codex)
            }
            "human" | "user" | "assistant" => Some(TranscriptFormat::Claude),
            "turn_ended" => {
                if entry.get("status").is_some() && entry.get("message").is_none() {
                    Some(TranscriptFormat::Cursor)
                } else {
                    None
                }
            }
            "model_io" => {
                if entry.get("sessionId").is_some() {
                    Some(TranscriptFormat::Zcode)
                } else {
                    None
                }
            }
            _ => None,
        };
    }

    // Cursor transcripts use "role" instead of "type" at the top level
    if let Some(role) = entry.get("role").and_then(Value::as_str) {
        if matches!(role, "user" | "assistant") && entry.get("message").is_some() {
            if entry.get("message").and_then(|m| m.get("usage")).is_some() {
                return Some(TranscriptFormat::Claude);
            }
            return Some(TranscriptFormat::Cursor);
        }
    }

    None
}

pub fn detect_transcript_format(path: &str) -> TranscriptFormat {
    use std::fs::File;
    use std::io::{BufRead, BufReader};

    let file = File::open(path).ok();
    if let Some(file) = file {
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(format) = detect_transcript_format_from_line(&line) {
                return format;
            }
        }
    }

    TranscriptFormat::Claude
}

pub struct ParsedChatMessage {
    pub role: String,
    pub content: String,
    pub tool_name: Option<String>,
}

pub fn read_codex_cwd_from_transcript(path: &str) -> Option<String> {
    use std::io::{BufRead, BufReader};

    let file = std::fs::File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let entry: Value = serde_json::from_str(trimmed).ok()?;
    if entry.get("type").and_then(Value::as_str) != Some("session_meta") {
        return None;
    }

    entry
        .get("payload")
        .and_then(|payload| payload.get("cwd"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|cwd| !cwd.is_empty())
        .map(str::to_string)
}

pub fn parse_codex_message_line(line: &str) -> Option<ParsedChatMessage> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let entry: Value = serde_json::from_str(trimmed).ok()?;
    if entry.get("type").and_then(Value::as_str) != Some("response_item") {
        return None;
    }

    let payload = entry.get("payload").unwrap_or(&Value::Null);
    let payload_type = payload.get("type").and_then(Value::as_str).unwrap_or("");

    match payload_type {
        "message" => {
            let role = payload
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("assistant");
            let content = extract_codex_message_content(payload);
            if content.is_empty() {
                return None;
            }
            Some(ParsedChatMessage {
                role: role.to_string(),
                content,
                tool_name: None,
            })
        }
        "function_call" | "custom_tool_call" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(payload_type);
            Some(ParsedChatMessage {
                role: "assistant".into(),
                content: String::new(),
                tool_name: Some(name.to_string()),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
pub fn parse_codex_messages(lines: &[String]) -> Vec<ParsedChatMessage> {
    lines
        .iter()
        .filter_map(|line| parse_codex_message_line(line))
        .collect()
}

const SUBAGENT_TERMINAL_SUBSTRINGS: &[&str] = &[
    "request interrupted by user for tool use",
    "request interrupted by user",
];

pub fn is_subagent_terminal_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    SUBAGENT_TERMINAL_SUBSTRINGS
        .iter()
        .any(|pattern| lower.contains(pattern))
}

fn extract_claude_transcript_text(entry: &Value) -> String {
    if let Some(message) = entry.get("message") {
        if let Some(content) = message.get("content") {
            if let Some(text) = content.as_str() {
                return text.to_string();
            }
            if let Some(arr) = content.as_array() {
                let parts: Vec<String> = arr
                    .iter()
                    .filter_map(|block| {
                        if block.get("type")?.as_str()? == "text" {
                            block
                                .get("text")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        } else {
                            None
                        }
                    })
                    .collect();
                return parts.join("\n");
            }
        }
    }
    String::new()
}

fn terminal_text_from_transcript_entry(entry: &Value) -> Option<String> {
    if let Some(msg_type) = entry.get("type").and_then(Value::as_str) {
        return match msg_type {
            "human" | "user" | "assistant" => {
                let text = extract_claude_transcript_text(entry);
                if text.is_empty() {
                    None
                } else {
                    Some(text)
                }
            }
            "response_item" => {
                let payload = entry.get("payload").unwrap_or(&Value::Null);
                let content = extract_codex_message_content(payload);
                if content.is_empty() {
                    None
                } else {
                    Some(content)
                }
            }
            _ => None,
        };
    }

    // Cursor transcripts use "role" instead of "type"
    if matches!(entry.get("role").and_then(Value::as_str), Some("assistant")) {
        let text = extract_claude_transcript_text(entry);
        if !text.is_empty() {
            return Some(text);
        }
    }

    None
}

/// Detect subagent termination signals written to transcript when SubagentStop
/// hooks are missed (e.g. user interrupt during tool use).
pub fn extract_subagent_terminal_message(path: &str) -> Option<String> {
    use std::fs::File;
    use std::io::{BufRead, BufReader};

    let file = File::open(path).ok()?;
    let reader = BufReader::new(file);
    let mut last_terminal: Option<String> = None;

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if let Some(text) = terminal_text_from_transcript_entry(&entry) {
            if is_subagent_terminal_text(&text) {
                last_terminal = Some(text.chars().take(200).collect());
            }
        }
    }

    last_terminal
}

fn extract_codex_message_content(payload: &Value) -> String {
    let content = payload.get("content");
    if let Some(text) = content.and_then(Value::as_str) {
        return text.to_string();
    }

    if let Some(arr) = content.and_then(Value::as_array) {
        let parts: Vec<String> = arr
            .iter()
            .filter_map(|block| {
                let block_type = block.get("type").and_then(Value::as_str)?;
                if matches!(block_type, "input_text" | "output_text" | "text") {
                    block
                        .get("text")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                } else {
                    None
                }
            })
            .collect();
        return parts.join("\n");
    }

    String::new()
}

pub fn parse_codex_tokens_from_reader<R: std::io::BufRead + std::io::Seek>(
    reader: &mut R,
    offset: u64,
    today_key: &str,
) -> Result<CodexTokenParseResult, String> {
    use std::io::SeekFrom;

    let mut session_total = TokenUsageDelta::default();
    let mut daily_delta = TokenUsageDelta::default();
    let mut daily_delta_by_model: HashMap<String, TokenUsageDelta> = HashMap::new();
    let mut current_model = UNKNOWN_MODEL.to_string();
    let mut next_offset = offset;

    if offset > 0 {
        reader
            .seek(SeekFrom::Start(offset))
            .map_err(|error| format!("Cannot seek transcript: {error}"))?;
    }

    let mut line_buf = String::new();
    loop {
        line_buf.clear();
        let bytes = reader
            .read_line(&mut line_buf)
            .map_err(|error| format!("Cannot read transcript: {error}"))?;
        if bytes == 0 {
            break;
        }
        next_offset += bytes as u64;

        let trimmed = line_buf.trim();
        if trimmed.is_empty() {
            continue;
        }

        let entry: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if entry.get("type").and_then(Value::as_str) != Some("event_msg") {
            continue;
        }

        let payload = entry.get("payload").unwrap_or(&Value::Null);
        let payload_type = payload.get("type").and_then(Value::as_str).unwrap_or("");

        if payload_type == "turn_context" || payload_type == "session_meta" {
            if let Some(model) = extract_codex_model(payload) {
                current_model = model;
            }
            continue;
        }

        if payload_type != "token_count" {
            continue;
        }

        let info = payload.get("info");
        if info.is_none() {
            continue;
        }

        let model = extract_codex_model(payload).unwrap_or_else(|| current_model.clone());

        if let Some(total) =
            token_usage_from_codex_usage(info.and_then(|v| v.get("total_token_usage")))
        {
            session_total = total;
        }

        let timestamp = entry.get("timestamp").and_then(Value::as_str).unwrap_or("");
        if crate::local_time::is_local_today(timestamp, today_key) {
            if let Some(last) =
                token_usage_from_codex_usage(info.and_then(|v| v.get("last_token_usage")))
            {
                daily_delta.add_assign(last);
                daily_delta_by_model
                    .entry(model)
                    .or_default()
                    .add_assign(last);
            }
        }
    }

    Ok(CodexTokenParseResult {
        session_total,
        daily_delta,
        daily_delta_by_model,
        next_offset,
    })
}

fn extract_codex_model(payload: &Value) -> Option<String> {
    first_json_string(
        payload,
        &["model", "model_slug", "modelSlug", "model_id", "modelId"],
    )
    .or_else(|| {
        payload
            .get("info")
            .and_then(|info| first_json_string(info, &["model", "model_slug", "modelSlug"]))
    })
}

fn first_json_string(source: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| source.get(*key).and_then(Value::as_str).map(str::to_string))
}

fn token_usage_from_codex_usage(usage: Option<&Value>) -> Option<TokenUsageDelta> {
    let usage = usage?;
    let input_tokens = usage
        .get("input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output_tokens = usage
        .get("output_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning_output_tokens = usage
        .get("reasoning_output_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cache_read_tokens = usage
        .get("cached_input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    Some(TokenUsageDelta {
        input_tokens,
        output_tokens: output_tokens.saturating_add(reasoning_output_tokens),
        cache_read_tokens,
        cache_creation_tokens: 0,
    })
}

pub struct ZcodeTokenParseResult {
    pub daily_delta: TokenUsageDelta,
    pub daily_delta_by_model: HashMap<String, TokenUsageDelta>,
    pub next_offset: u64,
}

/// Parse token usage out of a ZCode model-I/O rollout JSONL.
///
/// Every line is one request+response round trip (`type: "model_io"`) with a
/// per-line `completedAt` timestamp, so only lines finished today contribute to
/// the daily delta. Usage prefers the provider-agnostic `response.usage`
/// object, where `inputTokens` *includes* cached reads and has to be reduced
/// by `cacheReadTokens` to match the Anthropic-style accounting used
/// everywhere else in Atoll; the provider-native Anthropic usage object is the
/// fallback. Error and retried-attempt lines still carry usage and are counted,
/// matching what the provider actually bills.
pub fn parse_zcode_tokens_from_reader<R: std::io::BufRead + std::io::Seek>(
    reader: &mut R,
    offset: u64,
    today_key: &str,
) -> Result<ZcodeTokenParseResult, String> {
    use std::io::SeekFrom;

    let mut daily_delta = TokenUsageDelta::default();
    let mut daily_delta_by_model: HashMap<String, TokenUsageDelta> = HashMap::new();
    let mut next_offset = offset;

    if offset > 0 {
        reader
            .seek(SeekFrom::Start(offset))
            .map_err(|error| format!("Cannot seek transcript: {error}"))?;
    }

    let mut line_buf = String::new();
    loop {
        line_buf.clear();
        let bytes = reader
            .read_line(&mut line_buf)
            .map_err(|error| format!("Cannot read transcript: {error}"))?;
        if bytes == 0 {
            break;
        }
        next_offset += bytes as u64;

        let trimmed = line_buf.trim();
        if trimmed.is_empty() {
            continue;
        }

        let entry: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if entry.get("type").and_then(Value::as_str) != Some("model_io") {
            continue;
        }

        let timestamp = entry
            .get("completedAt")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !crate::local_time::is_local_today(timestamp, today_key) {
            continue;
        }

        let Some(usage) = zcode_usage_from_line(&entry) else {
            continue;
        };

        let model = entry
            .get("model")
            .and_then(|model| model.get("modelId"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| UNKNOWN_MODEL.to_string());

        daily_delta.add_assign(usage);
        daily_delta_by_model
            .entry(model)
            .or_default()
            .add_assign(usage);
    }

    Ok(ZcodeTokenParseResult {
        daily_delta,
        daily_delta_by_model,
        next_offset,
    })
}

fn zcode_usage_from_line(entry: &Value) -> Option<TokenUsageDelta> {
    let response = entry.get("response")?;

    if let Some(usage) = response.get("usage") {
        let input_total = usage.get("inputTokens").and_then(Value::as_u64);
        let output_tokens = usage.get("outputTokens").and_then(Value::as_u64);
        if input_total.is_some() || output_tokens.is_some() {
            let cache_read_tokens = usage
                .get("cacheReadTokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            return Some(TokenUsageDelta {
                input_tokens: input_total.unwrap_or(0).saturating_sub(cache_read_tokens),
                output_tokens: output_tokens.unwrap_or(0),
                cache_read_tokens,
                cache_creation_tokens: usage
                    .get("cacheWriteTokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
            });
        }
    }

    // Fallback: provider-native Anthropic usage already excludes cache reads.
    let usage = response
        .get("providerMetadata")?
        .get("anthropic")?
        .get("usage")?;
    Some(TokenUsageDelta {
        input_tokens: usage
            .get("input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        output_tokens: usage
            .get("output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_read_tokens: usage
            .get("cache_read_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_creation_tokens: usage
            .get("cache_creation_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_codex_format() {
        let line = r#"{"type":"session_meta","payload":{"id":"abc"}}"#;
        assert_eq!(
            detect_transcript_format_from_line(line),
            Some(TranscriptFormat::Codex)
        );
    }

    #[test]
    fn reads_codex_cwd_from_session_meta() {
        let dir =
            std::env::temp_dir().join(format!("atoll-codex-transcript-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("rollout-test.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"session_meta","payload":{"id":"abc","cwd":"C:/Users/test/project"}}"#,
        )
        .expect("write transcript");

        let cwd = read_codex_cwd_from_transcript(&path.to_string_lossy()).expect("read cwd");
        assert_eq!(cwd, "C:/Users/test/project");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_codex_messages() {
        let lines = vec![
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Hello"}]}}"#
                .to_string(),
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Hi there"}]}}"#
                .to_string(),
            r#"{"type":"response_item","payload":{"type":"function_call","name":"exec_command","call_id":"c1"}}"#
                .to_string(),
        ];
        let messages = parse_codex_messages(&lines);
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[1].content, "Hi there");
        assert_eq!(messages[2].tool_name.as_deref(), Some("exec_command"));
    }

    #[test]
    fn detects_subagent_interruption_in_claude_transcript() {
        let dir =
            std::env::temp_dir().join(format!("atoll-subagent-terminal-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("agent-test.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Working..."}]}}"#,
                "\n",
                r#"{"type":"user","message":{"role":"user","content":"Request interrupted by user for tool use"}}"#,
                "\n",
            ),
        )
        .expect("write transcript");

        let message =
            extract_subagent_terminal_message(&path.to_string_lossy()).expect("terminal message");
        assert!(message.contains("interrupted by user"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_codex_token_count() {
        let jsonl = r#"{"type":"event_msg","timestamp":"2026-06-19T10:00:00.000Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":100,"cached_input_tokens":50,"output_tokens":20,"reasoning_output_tokens":5},"last_token_usage":{"input_tokens":10,"cached_input_tokens":5,"output_tokens":2,"reasoning_output_tokens":1}}}}
"#;
        let mut reader = std::io::BufReader::new(std::io::Cursor::new(jsonl.as_bytes()));
        let result = parse_codex_tokens_from_reader(
            &mut reader,
            0,
            &crate::local_time::local_day_key_from_iso("2026-06-19T10:00:00.000Z")
                .expect("local day key"),
        )
        .expect("parse");
        assert_eq!(result.session_total.input_tokens, 100);
        assert_eq!(result.session_total.output_tokens, 25);
        assert_eq!(result.session_total.cache_read_tokens, 50);
        assert_eq!(result.daily_delta.input_tokens, 10);
        assert_eq!(result.daily_delta.output_tokens, 3);
    }

    #[test]
    fn attributes_codex_tokens_to_current_model() {
        let jsonl = concat!(
            r#"{"type":"event_msg","timestamp":"2026-06-19T10:00:00.000Z","payload":{"type":"turn_context","model":"gpt-4o"}}"#,
            "\n",
            r#"{"type":"event_msg","timestamp":"2026-06-19T10:00:00.000Z","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":10,"cached_input_tokens":0,"output_tokens":2,"reasoning_output_tokens":0}}}}"#,
            "\n",
        );
        let mut reader = std::io::BufReader::new(std::io::Cursor::new(jsonl.as_bytes()));
        let result = parse_codex_tokens_from_reader(
            &mut reader,
            0,
            &crate::local_time::local_day_key_from_iso("2026-06-19T10:00:00.000Z")
                .expect("local day key"),
        )
        .expect("parse");
        assert_eq!(
            result
                .daily_delta_by_model
                .get("gpt-4o")
                .unwrap()
                .input_tokens,
            10
        );
    }

    #[test]
    fn detects_zcode_format_from_model_io_line() {
        let line = r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","model":{"modelId":"GLM-5.3"}}"#;
        assert_eq!(
            detect_transcript_format_from_line(line),
            Some(TranscriptFormat::Zcode)
        );
        assert_eq!(
            detect_transcript_format_from_line(r#"{"type":"model_io"}"#),
            None
        );
    }

    #[test]
    fn parses_zcode_model_io_usage() {
        let jsonl = concat!(
            r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","completedAt":"2026-08-29T10:00:00.000Z","model":{"modelId":"GLM-5.3"},"response":{"usage":{"inputTokens":38758,"outputTokens":147,"totalTokens":38905,"cacheReadTokens":38400,"cacheWriteTokens":12}}}"#,
            "\n",
            r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","completedAt":"2026-08-29T10:01:00.000Z","model":{"modelId":"GLM-4.7"},"response":{"providerMetadata":{"anthropic":{"usage":{"input_tokens":2490,"output_tokens":30,"cache_read_input_tokens":25920}}}}}"#,
            "\n",
            // Yesterday's line must not count toward today's delta.
            r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","completedAt":"2026-08-28T10:00:00.000Z","model":{"modelId":"GLM-5.3"},"response":{"usage":{"inputTokens":1000,"outputTokens":50,"cacheReadTokens":0,"cacheWriteTokens":0}}}"#,
            "\n",
        );
        let mut reader = std::io::BufReader::new(std::io::Cursor::new(jsonl.as_bytes()));
        let result = parse_zcode_tokens_from_reader(
            &mut reader,
            0,
            &crate::local_time::local_day_key_from_iso("2026-08-29T10:00:00.000Z")
                .expect("local day key"),
        )
        .expect("parse");

        // inputTokens includes cache reads: 38758 - 38400 = 358.
        assert_eq!(result.daily_delta.input_tokens, 358 + 2490);
        assert_eq!(result.daily_delta.output_tokens, 147 + 30);
        assert_eq!(result.daily_delta.cache_read_tokens, 38400 + 25920);
        assert_eq!(result.daily_delta.cache_creation_tokens, 12);
        assert_eq!(
            result
                .daily_delta_by_model
                .get("GLM-5.3")
                .unwrap()
                .input_tokens,
            358
        );
        assert_eq!(
            result
                .daily_delta_by_model
                .get("GLM-4.7")
                .unwrap()
                .output_tokens,
            30
        );
    }

    #[test]
    fn zcode_parse_tracks_next_offset_incrementally() {
        let first = r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","completedAt":"2026-08-29T10:00:00.000Z","model":{"modelId":"GLM-5.3"},"response":{"usage":{"inputTokens":300,"outputTokens":40,"cacheReadTokens":200,"cacheWriteTokens":0}}}
"#;
        let second = r#"{"type":"model_io","sessionId":"sess_6ea9e07c-3ff6-4ca8-9e02-8b24a06b401b","completedAt":"2026-08-29T10:05:00.000Z","model":{"modelId":"GLM-5.3"},"response":{"usage":{"inputTokens":500,"outputTokens":60,"cacheReadTokens":300,"cacheWriteTokens":0}}}
"#;
        let today = &crate::local_time::local_day_key_from_iso("2026-08-29T10:00:00.000Z")
            .expect("local day key");

        let mut reader = std::io::BufReader::new(std::io::Cursor::new(first.as_bytes()));
        let first_result = parse_zcode_tokens_from_reader(&mut reader, 0, today).expect("parse");
        assert_eq!(first_result.next_offset, first.len() as u64);
        assert_eq!(first_result.daily_delta.input_tokens, 100);

        let mut full = first.to_string();
        full.push_str(second);
        let mut reader = std::io::BufReader::new(std::io::Cursor::new(full.as_bytes()));
        let second_result =
            parse_zcode_tokens_from_reader(&mut reader, first_result.next_offset, today)
                .expect("parse");
        assert_eq!(second_result.next_offset, full.len() as u64);
        assert_eq!(second_result.daily_delta.input_tokens, 200);
    }
}
