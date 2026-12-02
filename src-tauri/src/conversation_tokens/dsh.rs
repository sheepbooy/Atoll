use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read};

use chrono::{DateTime, Local};
use serde::Deserialize;

use super::{format_local_day_key, pricing, DailyUsage, TokenUsage};

#[derive(Deserialize)]
struct Header<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    version: u32,
    id: &'a str,
}

#[derive(Deserialize, PartialEq, Eq)]
struct Step {
    turn: u64,
    step: u64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Usage {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
}

#[derive(Deserialize)]
struct Chunk {
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Frame {
    chunk: Option<Chunk>,
}

#[derive(Deserialize)]
struct Assistant {
    #[serde(flatten)]
    step: Step,
    usage: Option<Usage>,
    #[serde(default)]
    stream: Vec<Frame>,
}

#[derive(Deserialize)]
struct ModelSelection {
    model: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Event {
    #[serde(rename = "assistant/message", alias = "assistant/attempt")]
    Assistant { time: i64, data: Assistant },
    #[serde(rename = "llm/retry-started")]
    Retry { data: Step },
    #[serde(rename = "request/context", alias = "model/selection")]
    Model { data: ModelSelection },
    #[serde(other)]
    Other,
}

struct BilledAttempt {
    step: Step,
    day: String,
    model: String,
    tokens: TokenUsage,
}

impl BilledAttempt {
    fn add_to(self, days: &mut HashMap<String, DailyUsage>) {
        if self.tokens.is_zero() {
            return;
        }
        let day = days.entry(self.day).or_default();
        day.total.add_assign(self.tokens);
        day.by_model
            .entry(self.model)
            .or_default()
            .add_assign(self.tokens);
    }
}

pub(super) fn read_usage(
    reader: impl Read,
    session_id: &str,
) -> io::Result<HashMap<String, DailyUsage>> {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line)?;
    if !serde_json::from_slice::<Header<'_>>(&line).is_ok_and(|header| {
        header.kind == "session" && header.version == 4 && header.id == session_id
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid DeepSeek Harness session header",
        ));
    }

    let mut days = HashMap::new();
    let mut last = None::<BilledAttempt>;
    let mut model = pricing::UNKNOWN_MODEL.to_owned();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let Ok(event) = serde_json::from_slice::<Event>(&line) else {
            continue;
        };
        match event {
            Event::Model { data } => model = data.model,
            Event::Retry { data } => {
                if last.as_ref().is_some_and(|attempt| attempt.step == data) {
                    last.take().unwrap().add_to(&mut days);
                }
            }
            Event::Assistant { time, data } => {
                // Like the Harness token meter, use committed usage in preference
                // to the latest streamed sample. Retries close the previous slot.
                let usage = data.usage.or_else(|| {
                    data.stream
                        .into_iter()
                        .rev()
                        .find_map(|frame| frame.chunk?.usage)
                });
                let (Some(usage), Some(time)) = (usage, DateTime::from_timestamp_millis(time))
                else {
                    continue;
                };
                let next = BilledAttempt {
                    step: data.step,
                    day: format_local_day_key(time.with_timezone(&Local).date_naive()),
                    model: model.clone(),
                    tokens: TokenUsage {
                        input_tokens: usage.input_tokens,
                        output_tokens: usage.output_tokens,
                        cache_read_tokens: usage.cache_read_tokens,
                        cache_creation_tokens: usage.cache_write_tokens,
                    },
                };
                if let Some(previous) = last.take().filter(|attempt| attempt.step != next.step) {
                    previous.add_to(&mut days);
                }
                last = Some(next);
            }
            Event::Other => {}
        }
    }
    if let Some(last) = last {
        last.add_to(&mut days);
    }
    Ok(days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn committed_usage_replaces_stream_samples_and_retries_add_separately() {
        let timestamp = 1_795_000_000_000_i64;
        let events = [
            json!({"type":"session","version":4,"id":"session-example"}),
            json!({"type":"request/context","data":{"model":"deepseek-flash"}}),
            json!({"type":"assistant/attempt","time":timestamp,"data":{"turn":1,"step":2,"stream":[
                {"chunk":{"type":"usage","usage":{"inputTokens":8}}},
                {"chunk":{"type":"usage","usage":{"inputTokens":20,"cacheReadTokens":150}}}
            ]}}),
            json!({"type":"llm/retry-started","data":{"turn":1,"step":2}}),
            json!({"type":"assistant/attempt","time":timestamp,"data":{"turn":1,"step":2,"stream":[
                {"chunk":{"type":"usage","usage":{"inputTokens":30}}}
            ]}}),
            json!({"type":"assistant/message","time":timestamp,"data":{"turn":1,"step":2,
                "usage":{"inputTokens":40,"outputTokens":5,"cacheWriteTokens":60},"stream":[
                    {"chunk":{"type":"usage","usage":{"inputTokens":35}}}
                ]
            }}),
        ];
        let log = events
            .iter()
            .map(serde_json::Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        let compressed: Vec<u8> = log
            .split_inclusive('\n')
            .flat_map(|line| zstd::stream::encode_all(line.as_bytes(), 1).unwrap())
            .collect();
        let reader = zstd::stream::read::Decoder::new(compressed.as_slice()).unwrap();
        let days = read_usage(reader, "session-example").unwrap();
        let usage = &days.values().next().unwrap();
        assert_eq!(usage.total.input_tokens, 60);
        assert_eq!(usage.total.output_tokens, 5);
        assert_eq!(usage.total.cache_read_tokens, 150);
        assert_eq!(usage.total.cache_creation_tokens, 60);
        assert_eq!(usage.by_model["deepseek-flash"], usage.total);
        assert!(read_usage(log.as_bytes(), "different-session").is_err());
    }
}
