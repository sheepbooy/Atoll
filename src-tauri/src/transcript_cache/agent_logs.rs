use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind, Read};

use super::*;
use transcript::TranscriptFormat;

const DSH_LOG: &str = "session.v4.jsonl.zstd";
const ANTIGRAVITY_CLIENTS: [&str; 2] = ["antigravity", "antigravity-cli"];

pub(super) fn read_antigravity_chat(
    state: &AppState,
    session_id: &str,
    limit: usize,
) -> Result<Vec<ChatMessage>, String> {
    let Some(path) = antigravity_log(session_id)? else {
        return Ok(Vec::new());
    };
    read_jsonl_messages_cached(state, &path, Some(TranscriptFormat::Antigravity), limit)
}

pub(crate) fn antigravity_log(session_id: &str) -> Result<Option<PathBuf>, String> {
    let home = dirs::home_dir().ok_or("Cannot locate Antigravity home directory")?;
    find_antigravity_log(&home.join(".gemini"), session_id)
}

pub(crate) fn antigravity_logs() -> Vec<(String, PathBuf)> {
    let Some(root) = dirs::home_dir().map(|home| home.join(".gemini")) else {
        return Vec::new();
    };
    let mut ids = std::collections::HashSet::new();
    for client in ANTIGRAVITY_CLIENTS {
        let Ok(entries) = fs::read_dir(root.join(client).join("brain")) else {
            continue;
        };
        for entry in entries.flatten() {
            let id = entry.file_name();
            if let Some(id) = id.to_str().filter(|id| is_conversation_uuid(id)) {
                ids.insert(format!("antigravity:{id}"));
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| {
            find_antigravity_log(&root, &id)
                .ok()
                .flatten()
                .map(|path| (id, path))
        })
        .collect()
}

fn find_antigravity_log(root: &Path, session_id: &str) -> Result<Option<PathBuf>, String> {
    let id = session_id
        .strip_prefix("antigravity:")
        .filter(|id| is_conversation_uuid(id))
        .ok_or("Invalid Antigravity conversation ID")?;
    let Some(root) = canonical_log_root(root)? else {
        return Ok(None);
    };
    let mut log = None;
    for client in ANTIGRAVITY_CLIENTS {
        let path = root
            .join(client)
            .join("brain")
            .join(id)
            .join(".system_generated/logs/transcript.jsonl");
        if let Some(path) = local_log_file(path)? {
            if log.replace(path).is_some() {
                return Err("Ambiguous Antigravity conversation ID".into());
            }
        }
    }
    Ok(log)
}

pub(super) fn read_dsh_chat(
    state: &AppState,
    session_id: &str,
    limit: usize,
) -> Result<Vec<ChatMessage>, String> {
    let Some(path) = dsh_log(session_id)? else {
        return Ok(Vec::new());
    };
    read_dsh_log_cached(state, &path, session_id, limit)
}

pub(crate) fn dsh_log(session_id: &str) -> Result<Option<PathBuf>, String> {
    // Older bridge events can use a placeholder when the provider has no session ID.
    if session_id == "dsh" {
        return Ok(None);
    }
    let home = crate::hooks::dsh_home().ok_or("Cannot locate DeepSeek Harness home directory")?;
    find_dsh_log(&home.join("sessions"), session_id)
}

pub(crate) fn dsh_logs() -> Vec<(String, PathBuf)> {
    let Some(root) = crate::hooks::dsh_home()
        .and_then(|home| canonical_log_root(&home.join("sessions")).ok().flatten())
    else {
        return Vec::new();
    };
    let Ok(workspaces) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut logs = HashMap::new();
    for workspace in workspaces.flatten() {
        if !workspace.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(sessions) = fs::read_dir(workspace.path()) else {
            continue;
        };
        for entry in sessions.flatten() {
            let name = entry.file_name();
            let Some(id) = name.to_str().filter(|name| {
                name.strip_prefix("session-")
                    .is_some_and(is_conversation_uuid)
            }) else {
                continue;
            };
            if let Ok(Some(path)) = local_log_file(entry.path().join(DSH_LOG)) {
                logs.entry(id.to_owned())
                    .and_modify(|entry| *entry = None)
                    .or_insert(Some(path));
            }
        }
    }
    logs.into_iter()
        .filter_map(|(id, path)| Some((id, path?)))
        .collect()
}

fn find_dsh_log(root: &Path, session_id: &str) -> Result<Option<PathBuf>, String> {
    if !session_id
        .strip_prefix("session-")
        .is_some_and(is_conversation_uuid)
    {
        return Err("Invalid DeepSeek Harness session ID".into());
    }
    let Some(root) = canonical_log_root(root)? else {
        return Ok(None);
    };
    let mut log = None;
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if !entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            continue;
        }
        if let Some(path) = local_log_file(entry.path().join(session_id).join(DSH_LOG))? {
            if log.replace(path).is_some() {
                return Err("Ambiguous DeepSeek Harness session ID".into());
            }
        }
    }
    Ok(log)
}

fn is_conversation_uuid(id: &str) -> bool {
    id.len() == 36 && uuid::Uuid::parse_str(id).is_ok()
}

fn canonical_log_root(root: &Path) -> Result<Option<PathBuf>, String> {
    match dunce::canonicalize(root) {
        Ok(root) if root.is_dir() => Ok(Some(root)),
        Ok(_) => Err("Conversation log root is not a directory".into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Cannot resolve conversation log root: {error}")),
    }
}

fn local_log_file(path: PathBuf) -> Result<Option<PathBuf>, String> {
    match dunce::canonicalize(&path) {
        // A log path must still name this session after resolving symlinks.
        Ok(canonical) if canonical == path && canonical.is_file() => Ok(Some(canonical)),
        Ok(_) => Err("Conversation log is not a file at the expected path".into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Cannot resolve conversation log: {error}")),
    }
}

pub(super) fn parse_antigravity_message(entry: &Value) -> Option<ChatMessage> {
    let role = match (entry["source"].as_str()?, entry["type"].as_str()?) {
        ("USER_EXPLICIT", "USER_INPUT") => "user",
        ("MODEL", "PLANNER_RESPONSE") => "assistant",
        _ => return None,
    };
    text_message(role, entry["content"].as_str()?.to_owned())
}

fn parse_dsh_message(entry: &Value) -> Option<ChatMessage> {
    let data = &entry["data"];
    let (role, message) = match entry["type"].as_str()? {
        "user/message" if data["source"]["kind"] == "user" => ("user", data),
        "assistant/message" => ("assistant", &data["message"]),
        _ => return None,
    };
    if message["role"] != role {
        return None;
    }
    let text = message["content"]
        .as_array()?
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    text_message(role, text)
}

fn text_message(role: &str, content: String) -> Option<ChatMessage> {
    if content.trim().is_empty() {
        return None;
    }
    Some(ChatMessage {
        role: role.into(),
        content: truncate_transcript_content(content),
        tool_name: None,
        tool_input: None,
        tool_output: None,
    })
}

fn read_dsh_log_cached(
    state: &AppState,
    path: &Path,
    session_id: &str,
    limit: usize,
) -> Result<Vec<ChatMessage>, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    let file_len = metadata.len();
    let modified = metadata.modified().ok();
    if file_len == 0 {
        return Ok(Vec::new());
    }
    let cached = state
        .transcript_cache
        .lock()
        .ok()
        .and_then(|mut cache| cache.touch(path));
    if let Some(entry) = cached.filter(|entry| {
        entry.limit == limit
            && entry.format == TranscriptFormat::Dsh
            && entry.file_len == file_len
            && entry.modified == modified
    }) {
        return Ok(entry.messages.into_iter().collect());
    }

    // Read a snapshot of the compressed bytes. If the final frame is still
    // being written, the next poll retries instead of caching a partial read.
    let decoder =
        zstd::stream::read::Decoder::new(file.take(file_len)).map_err(|error| error.to_string())?;
    let mut reader = BufReader::new(decoder);
    let mut line = Vec::new();
    reader
        .by_ref()
        .take(TRANSCRIPT_INITIAL_TAIL_BYTES)
        .read_until(b'\n', &mut line)
        .map_err(|error| error.to_string())?;
    let header: Value = serde_json::from_slice(&line)
        .map_err(|_| "Invalid DeepSeek Harness log header".to_string())?;
    if header["type"] != "session" || header["version"] != 4 || header["id"] != session_id {
        return Err("DeepSeek Harness log does not match this session".into());
    }

    let mut messages = VecDeque::new();
    loop {
        line.clear();
        let bytes = reader
            .by_ref()
            .take(TRANSCRIPT_INITIAL_TAIL_BYTES)
            .read_until(b'\n', &mut line)
            .map_err(|error| error.to_string())?;
        if bytes == 0 {
            break;
        }
        if bytes as u64 == TRANSCRIPT_INITIAL_TAIL_BYTES && !line.ends_with(b"\n") {
            reader
                .skip_until(b'\n')
                .map_err(|error| error.to_string())?;
            continue;
        }
        if let Ok(entry) = serde_json::from_slice(&line) {
            if let Some(message) = parse_dsh_message(&entry) {
                push_transcript_message(&mut messages, message, limit);
            }
        }
    }

    let result = messages.iter().cloned().collect();
    if let Ok(mut cache) = state.transcript_cache.lock() {
        cache.insert(
            path,
            TranscriptCacheEntry {
                limit,
                file_len,
                modified,
                read_offset: file_len,
                carry: Vec::new(),
                format: TranscriptFormat::Dsh,
                messages,
                last_access: 0,
            },
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::core_tests::test_app_state;

    const ID: &str = "12345678-1234-4321-8765-123456789abc";
    const ANTIGRAVITY_ID: &str = "antigravity:12345678-1234-4321-8765-123456789abc";
    const DSH_ID: &str = "session-12345678-1234-4321-8765-123456789abc";

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("atoll-agent-log-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            Self(dunce::canonicalize(root).unwrap())
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn antigravity_finds_app_and_cli_logs_and_reads_appended_messages() {
        for client in ["antigravity", "antigravity-cli"] {
            let dir = TempDir::new();
            let state = test_app_state();
            assert!(find_antigravity_log(&dir.0, ANTIGRAVITY_ID)
                .unwrap()
                .is_none());
            let path = dir
                .0
                .join(client)
                .join("brain")
                .join(ID)
                .join(".system_generated/logs/transcript.jsonl");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            let path = find_antigravity_log(&dir.0, ANTIGRAVITY_ID)
                .unwrap()
                .unwrap();
            let read = || {
                read_jsonl_messages_cached(
                    &state,
                    &path,
                    Some(TranscriptFormat::Antigravity),
                    TRANSCRIPT_MAX_MESSAGES,
                )
            };
            assert!(read().unwrap().is_empty());
            let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(
                file,
                "{}",
                json!({"type":"USER_INPUT","source":"USER_EXPLICIT","content":"Hello"})
            )
            .unwrap();
            writeln!(
                file,
                "{}",
                json!({"type":"SYSTEM_MESSAGE","source":"SYSTEM","content":"internal"})
            )
            .unwrap();
            writeln!(file, "broken json").unwrap();
            write!(file, "{{\"type\":\"PLANNER_RESPONSE\",").unwrap();
            assert_eq!(read().unwrap()[0].content, "Hello");
            writeln!(file, "\"source\":\"MODEL\",\"content\":\"Reply\"}}").unwrap();
            let messages = read().unwrap();
            assert_eq!(messages.len(), 2);
            assert_eq!(messages[0].role, "user");
            assert_eq!(messages[1].role, "assistant");
            assert_eq!(messages[1].content, "Reply");
        }
    }

    #[test]
    fn dsh_reads_concatenated_frames_filters_events_and_recovers_after_partial_write() {
        let dir = TempDir::new();
        let state = test_app_state();
        let folder = dir.0.join("workspace").join(DSH_ID);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(DSH_LOG);
        let header = json!({"type":"session","id":DSH_ID,"version":4});
        let user = json!({"type":"user/message","data":{
            "role":"user","source":{"kind":"user"},"content":[{"type":"text","text":"Hello"}]
        }});
        let context = json!({"type":"user/message","data":{
            "role":"user","source":{"kind":"runtime-context"},"content":[{"type":"text","text":"internal"}]
        }});
        let reply = json!({"type":"assistant/message","data":{"message":{"role":"assistant","content":[
            {"type":"reasoning","text":"internal"},{"type":"text","text":"First"},{"type":"text","text":"Second"}
        ]}}});
        let frame = |text: String| zstd::encode_all(text.as_bytes(), 0).unwrap();
        fs::write(&path, frame(format!("{header}\n"))).unwrap();
        assert_eq!(find_dsh_log(&dir.0, DSH_ID).unwrap(), Some(path.clone()));
        assert!(
            read_dsh_log_cached(&state, &path, DSH_ID, TRANSCRIPT_MAX_MESSAGES)
                .unwrap()
                .is_empty()
        );
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(&frame(format!("{user}\n{context}\ninvalid json\n")))
            .unwrap();
        assert_eq!(
            read_dsh_log_cached(&state, &path, DSH_ID, TRANSCRIPT_MAX_MESSAGES).unwrap()[0].content,
            "Hello"
        );

        let frame = frame(format!("{reply}\n"));
        let split = frame.len() / 2;
        file.write_all(&frame[..split]).unwrap();
        assert!(read_dsh_log_cached(&state, &path, DSH_ID, TRANSCRIPT_MAX_MESSAGES).is_err());
        file.write_all(&frame[split..]).unwrap();
        for _ in 0..2 {
            let messages =
                read_dsh_log_cached(&state, &path, DSH_ID, TRANSCRIPT_MAX_MESSAGES).unwrap();
            assert_eq!(messages.len(), 2);
            assert_eq!(messages[1].role, "assistant");
            assert_eq!(messages[1].content, "First\nSecond");
        }

        let mismatched = folder.join("other.zstd");
        fs::write(
            &mismatched,
            zstd::encode_all(
                b"{\"type\":\"session\",\"version\":4,\"id\":\"other\"}\n".as_slice(),
                0,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(read_dsh_log_cached(&state, &mismatched, DSH_ID, TRANSCRIPT_MAX_MESSAGES).is_err());
    }

    #[test]
    fn local_log_lookup_rejects_path_components_in_session_ids() {
        let dir = TempDir::new();
        assert!(find_antigravity_log(&dir.0, "antigravity:../outside").is_err());
        assert!(find_dsh_log(&dir.0, "session-../outside").is_err());
    }
}
