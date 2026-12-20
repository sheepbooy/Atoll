//! Persistent approval rules (`~/.atoll/rules.json`).
//!
//! Rules let Atoll resolve permission requests without human input: each rule
//! matches requests by agent, tool name, command-label glob, and project
//! directory, and either allows or denies them before the blocking approval
//! flow starts. Deny rules win over allow rules (safety first); within the
//! same decision, the first matching rule in list order wins.
//!
//! The optional risk guard (default on, `riskGuardEnabled` in settings.json)
//! never auto-allows commands flagged dangerous by `risk_patterns`.
//!
//! Storage mirrors pricing.rs overrides plus the token_history.rs atomic
//! write: tmp → bak → rename, falling back to the `.bak` copy when the main
//! file is unreadable. Tests override the location with `ATOLL_RULES_PATH`
//! (mirrors `ATOLL_APPROVAL_HISTORY_PATH` in approval_history.rs).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{token_history, AppState, PermissionRequest};

pub(crate) const RULES_VERSION: u32 = 1;
pub(crate) const MAX_RULES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RuleDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApprovalRule {
    #[serde(default)]
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) decision: RuleDecision,
    /// Reason returned to the agent on deny; also shown in the settings list.
    #[serde(default)]
    pub(crate) note: String,
    /// Agent kind key ("claude", "codex", ...); None = any agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) agent: Option<String>,
    /// Glob (`*`/`?`, case-insensitive) matched against the raw tool name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tool: Option<String>,
    /// Glob matched against the command label ("Bash: npm test").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pattern: Option<String>,
    /// Project scope: only requests whose cwd is this directory or below it.
    /// None = global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) project_path: Option<String>,
    #[serde(default)]
    pub(crate) created_at: u64,
    #[serde(default)]
    pub(crate) match_count: u64,
    #[serde(default)]
    pub(crate) last_matched_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expires_at: Option<u64>,
}

impl ApprovalRule {
    /// Human-readable label for history detail suffixes and UI fallbacks.
    pub(crate) fn label(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_string();
        }
        if let Some(pattern) = self.pattern.as_deref().filter(|p| !p.is_empty()) {
            return pattern.to_string();
        }
        if let Some(tool) = self.tool.as_deref().filter(|t| !t.is_empty()) {
            return tool.to_string();
        }
        format!("rule {}", &self.id[..self.id.len().min(8)])
    }
}

/// Guards the process-wide `ATOLL_RULES_PATH` override in parallel tests.
#[cfg(test)]
pub(crate) fn approval_rules_env_lock() -> std::sync::MutexGuard<'static, ()> {
    crate::APPROVAL_RULES_ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn rules_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("ATOLL_RULES_PATH") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    dirs::home_dir().map(|home| home.join(".atoll").join("rules.json"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RulesFile {
    version: u32,
    #[serde(default)]
    rules: Vec<ApprovalRule>,
}

fn load_rules_file_at(path: &std::path::Path) -> Option<RulesFile> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn sanitize_rules(rules: Vec<ApprovalRule>) -> Vec<ApprovalRule> {
    rules
        .into_iter()
        .filter(|rule| !rule.id.is_empty())
        .take(MAX_RULES)
        .collect()
}

/// Load rules from disk: the main file, else the `.bak` copy, else empty.
pub(crate) fn load_rules_from_disk() -> Vec<ApprovalRule> {
    let Some(path) = rules_path() else {
        return Vec::new();
    };
    let rules = load_rules_file_at(&path)
        .or_else(|| load_rules_file_at(&path.with_extension("json.bak")))
        .map(|file| file.rules)
        .unwrap_or_default();
    sanitize_rules(rules)
}

pub(crate) fn validate_rules(rules: &[ApprovalRule]) -> Result<(), String> {
    if rules.len() > MAX_RULES {
        return Err(format!("Too many rules (max {MAX_RULES})"));
    }
    let mut seen_ids = std::collections::HashSet::new();
    for rule in rules {
        if rule.id.is_empty() {
            return Err("Rule id must not be empty".into());
        }
        if !seen_ids.insert(rule.id.clone()) {
            return Err(format!("Duplicate rule id: {}", rule.id));
        }
        let has_matcher = [
            rule.agent.as_deref(),
            rule.tool.as_deref(),
            rule.pattern.as_deref(),
            rule.project_path.as_deref(),
        ]
        .into_iter()
        .any(|matcher| matcher.map(|m| !m.trim().is_empty()).unwrap_or(false));
        if !has_matcher {
            // A rule with no matchers would govern every request from every
            // agent — too blunt to create by accident.
            return Err(format!("Rule {} needs at least one matcher", rule.label()));
        }
    }
    Ok(())
}

/// Atomic write (tmp → bak → rename) mirroring token_history.rs.
pub(crate) fn save_rules_to_disk(rules: &[ApprovalRule]) -> Result<(), String> {
    validate_rules(rules)?;
    let Some(path) = rules_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let file = RulesFile {
        version: RULES_VERSION,
        rules: rules.to_vec(),
    };
    let formatted = serde_json::to_string_pretty(&file).map_err(|error| error.to_string())?;
    let temp_path = path.with_extension("json.tmp");
    std::fs::write(&temp_path, &formatted).map_err(|error| error.to_string())?;
    // Keep a backup so a crash mid-rename does not leave us with no recoverable file.
    if path.exists() {
        let _ = std::fs::copy(&path, path.with_extension("json.bak"));
    }
    std::fs::rename(&temp_path, &path).map_err(|error| error.to_string())
}

/// Case-insensitive Unicode glob with `*` (any run of characters) and `?`
/// (any single Unicode scalar value). Plain substring/exact matching needs no
/// wildcards.
pub(crate) fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None::<usize>, 0usize);
    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(star) = star_pi {
            pi = star + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

pub(crate) fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Normalize path separators (`\` → `/`), strip trailing slashes (preserving
/// root `/` or drive roots like `c:`), and lowercase Windows paths so rules
/// work consistently across macOS, Linux, and Windows.
pub(crate) fn normalize_path_for_scope(path: &str) -> String {
    let replaced = path.trim().replace('\\', "/");
    let trimmed = if replaced == "/" {
        replaced
    } else {
        replaced.trim_end_matches('/').to_string()
    };
    if cfg!(windows) || is_windows_drive_path(&trimmed) {
        trimmed.to_lowercase()
    } else {
        trimmed
    }
}

/// Project scope check: `cwd` equals `project` or lives below it.
fn cwd_within(cwd: &str, project: &str) -> bool {
    let cwd = normalize_path_for_scope(cwd);
    let project = normalize_path_for_scope(project);
    if project.is_empty() {
        return true;
    }
    if project == "/" {
        return cwd.starts_with('/');
    }
    cwd == project || cwd.starts_with(&format!("{project}/"))
}

fn rule_matches(rule: &ApprovalRule, request: &PermissionRequest) -> bool {
    if let Some(agent) = rule.agent.as_deref().filter(|a| !a.trim().is_empty()) {
        if agent != token_history::agent_kind_key(&request.agent) {
            return false;
        }
    }
    if let Some(tool) = rule.tool.as_deref().filter(|t| !t.trim().is_empty()) {
        if !glob_match(tool, &request.tool_name) {
            return false;
        }
    }
    if let Some(pattern) = rule.pattern.as_deref().filter(|p| !p.trim().is_empty()) {
        if !glob_match(pattern, &request.command) {
            return false;
        }
    }
    if let Some(project) = rule
        .project_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
    {
        if !cwd_within(&request.cwd, project) {
            return false;
        }
    }
    true
}

fn is_expired(rule: &ApprovalRule, now: u64) -> bool {
    rule.expires_at.is_some_and(|exp| exp <= now)
}

fn is_dangerous_request(request: &PermissionRequest) -> bool {
    request.risk_level == Some(crate::risk_patterns::RiskLevel::Danger)
        || crate::risk_patterns::assess_request_risk(
            &request.tool_name,
            request.tool_input.as_ref(),
            &request.command,
        ) == Some(crate::risk_patterns::RiskLevel::Danger)
}

fn first_matching_rule<'a>(
    rules: &'a [ApprovalRule],
    request: &PermissionRequest,
    decision: RuleDecision,
    now: u64,
) -> Option<&'a ApprovalRule> {
    rules.iter().find(|rule| {
        rule.enabled
            && !is_expired(rule, now)
            && rule.decision == decision
            && rule_matches(rule, request)
    })
}

/// First matching rule, deny rules first. With the risk guard on, allow
/// rules never fire for commands flagged dangerous — they fall through to
/// the normal human approval flow.
pub(crate) fn evaluate_rules(
    rules: &[ApprovalRule],
    request: &PermissionRequest,
    risk_guard_enabled: bool,
) -> Option<ApprovalRule> {
    evaluate_rules_at(rules, request, risk_guard_enabled, now_secs())
}

pub(crate) fn evaluate_rules_at(
    rules: &[ApprovalRule],
    request: &PermissionRequest,
    risk_guard_enabled: bool,
    now: u64,
) -> Option<ApprovalRule> {
    if let Some(deny) = first_matching_rule(rules, request, RuleDecision::Deny, now) {
        return Some(deny.clone());
    }
    if risk_guard_enabled && is_dangerous_request(request) {
        return None;
    }
    first_matching_rule(rules, request, RuleDecision::Allow, now).cloned()
}

pub(crate) fn agent_kind_from_key(key: &str) -> crate::AgentKind {
    match key.trim().to_lowercase().as_str() {
        "claude" => crate::AgentKind::Claude,
        "codex" => crate::AgentKind::Codex,
        "cursor" => crate::AgentKind::Cursor,
        "zcode" => crate::AgentKind::Zcode,
        "gemini" => crate::AgentKind::Gemini,
        "antigravity" => crate::AgentKind::Antigravity,
        "opencode" => crate::AgentKind::Opencode,
        "dsh" => crate::AgentKind::Dsh,
        "pi" => crate::AgentKind::Pi,
        _ => crate::AgentKind::Other,
    }
}

/// Standard FIPS 180-4 SHA-256 hex digest (zero external crate dependencies).
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrustedProjectEntry {
    sha256: String,
    trusted_at: u64,
}

fn trusted_project_rules_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("ATOLL_TRUSTED_PROJECT_RULES_PATH") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    dirs::home_dir().map(|home| home.join(".atoll").join("trusted_project_rules.json"))
}

fn load_trusted_project_map() -> std::collections::HashMap<String, TrustedProjectEntry> {
    let Some(path) = trusted_project_rules_path() else {
        return std::collections::HashMap::new();
    };
    let Ok(content) = std::fs::read_to_string(path) else {
        return std::collections::HashMap::new();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

fn save_trusted_project_map(
    map: &std::collections::HashMap<String, TrustedProjectEntry>,
) -> Result<(), String> {
    let Some(path) = trusted_project_rules_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let formatted = serde_json::to_string_pretty(map).map_err(|error| error.to_string())?;
    let temp_path = path.with_extension("json.tmp");
    std::fs::write(&temp_path, formatted).map_err(|error| error.to_string())?;
    std::fs::rename(&temp_path, &path).map_err(|error| error.to_string())
}

pub(crate) fn parse_rules_json(raw: &str) -> Result<Vec<ApprovalRule>, String> {
    if let Ok(file) = serde_json::from_str::<RulesFile>(raw) {
        return Ok(file.rules);
    }
    serde_json::from_str::<Vec<ApprovalRule>>(raw)
        .map_err(|error| format!("Invalid rules JSON: {error}"))
}

pub(crate) fn find_project_rules_file(cwd: &str) -> Option<(PathBuf, PathBuf)> {
    let trimmed = cwd.trim();
    if trimmed.is_empty() || trimmed == "." {
        return None;
    }
    let global_path = dirs::home_dir().map(|home| home.join(".atoll").join("rules.json"));
    let mut current = std::path::Path::new(trimmed);
    for _ in 0..16 {
        let candidate = current.join(".atoll").join("rules.json");
        let is_global = global_path
            .as_deref()
            .is_some_and(|global| global == candidate.as_path());
        if !is_global && candidate.is_file() {
            return Some((current.to_path_buf(), candidate));
        }
        if current.join(".git").exists() {
            break;
        }
        current = current.parent()?;
    }
    None
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectRulesStatus {
    pub(crate) project_root: String,
    pub(crate) rules_path: String,
    pub(crate) sha256: String,
    pub(crate) trusted: bool,
    pub(crate) tampered: bool,
    pub(crate) allow_count: usize,
    pub(crate) deny_count: usize,
}

fn load_project_rules_checked(
    project_root: &std::path::Path,
    rules_file: &std::path::Path,
    trusted_map: &std::collections::HashMap<String, TrustedProjectEntry>,
) -> Option<(ProjectRulesStatus, Vec<ApprovalRule>)> {
    let bytes = std::fs::read(rules_file).ok()?;
    let sha256 = sha256_hex(&bytes);
    let text = String::from_utf8(bytes).ok()?;
    let mut rules = parse_rules_json(&text).ok()?;
    let root_str = project_root.to_string_lossy().into_owned();
    let root_key = normalize_path_for_scope(&root_str);
    for (idx, rule) in rules.iter_mut().enumerate() {
        if rule.id.trim().is_empty() {
            rule.id = format!("project-{idx}");
        }
        // Force scope to this repository root so a repo can never grant access elsewhere.
        rule.project_path = Some(root_str.clone());
    }
    let trusted_entry = trusted_map.get(&root_key);
    let trusted = trusted_entry.is_some_and(|entry| entry.sha256 == sha256);
    let tampered = trusted_entry.is_some_and(|entry| entry.sha256 != sha256);
    let allow_count = rules
        .iter()
        .filter(|rule| rule.enabled && rule.decision == RuleDecision::Allow)
        .count();
    let deny_count = rules
        .iter()
        .filter(|rule| rule.enabled && rule.decision == RuleDecision::Deny)
        .count();
    Some((
        ProjectRulesStatus {
            project_root: root_str,
            rules_path: rules_file.to_string_lossy().into_owned(),
            sha256,
            trusted,
            tampered,
            allow_count,
            deny_count,
        },
        rules,
    ))
}

/// Evaluates user rules together with optional repo-local `.atoll/rules.json`.
/// - Any matching Deny rule (user or project, trusted or not) wins immediately.
/// - User Allow rules beat project Allow rules.
/// - Project Allow rules only apply when the file SHA-256 matches the user's
///   trusted record and always obey the Risk Guard.
pub(crate) fn evaluate_rules_with_project(
    user_rules: &[ApprovalRule],
    request: &PermissionRequest,
    risk_guard_enabled: bool,
) -> Option<(ApprovalRule, &'static str)> {
    let now = now_secs();
    if let Some(deny) = first_matching_rule(user_rules, request, RuleDecision::Deny, now) {
        return Some((deny.clone(), "user"));
    }

    let project_loaded = find_project_rules_file(&request.cwd).and_then(|(root, file)| {
        let trusted_map = load_trusted_project_map();
        load_project_rules_checked(&root, &file, &trusted_map)
    });
    if let Some((_, ref project_rules)) = project_loaded {
        if let Some(deny) = first_matching_rule(project_rules, request, RuleDecision::Deny, now) {
            return Some((deny.clone(), "project"));
        }
    }

    if risk_guard_enabled && is_dangerous_request(request) {
        return None;
    }

    if let Some(allow) = first_matching_rule(user_rules, request, RuleDecision::Allow, now) {
        return Some((allow.clone(), "user"));
    }
    if let Some((status, ref project_rules)) = project_loaded {
        if status.trusted {
            if let Some(allow) =
                first_matching_rule(project_rules, request, RuleDecision::Allow, now)
            {
                return Some((allow.clone(), "project"));
            }
        }
    }
    None
}

pub(crate) fn list_project_rules_statuses(
    cwds: impl IntoIterator<Item = String>,
) -> Vec<ProjectRulesStatus> {
    let trusted_map = load_trusted_project_map();
    let mut seen_roots = std::collections::HashSet::new();
    let mut candidates: Vec<String> = cwds.into_iter().collect();
    for root in trusted_map.keys() {
        candidates.push(root.clone());
    }
    let mut statuses = Vec::new();
    for cwd in candidates {
        let Some((root, file)) = find_project_rules_file(&cwd) else {
            continue;
        };
        let key = normalize_path_for_scope(&root.to_string_lossy());
        if !seen_roots.insert(key) {
            continue;
        }
        if let Some((status, _)) = load_project_rules_checked(&root, &file, &trusted_map) {
            statuses.push(status);
        }
    }
    statuses.sort_by(|a, b| a.project_root.cmp(&b.project_root));
    statuses
}

pub(crate) fn trust_project_rules_at(project_root: &str) -> Result<ProjectRulesStatus, String> {
    let root = PathBuf::from(project_root.trim());
    let file = root.join(".atoll").join("rules.json");
    if !file.is_file() {
        return Err(format!(
            "No .atoll/rules.json found under {}",
            root.display()
        ));
    }
    let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes.clone()).map_err(|error| error.to_string())?;
    let _ = parse_rules_json(&text)?;
    let sha256 = sha256_hex(&bytes);
    let key = normalize_path_for_scope(&root.to_string_lossy());
    let mut map = load_trusted_project_map();
    map.insert(
        key,
        TrustedProjectEntry {
            sha256,
            trusted_at: now_secs(),
        },
    );
    save_trusted_project_map(&map)?;
    load_project_rules_checked(&root, &file, &map)
        .map(|(status, _)| status)
        .ok_or_else(|| "Failed to reload project rules".into())
}

pub(crate) fn revoke_project_rules_at(project_root: &str) -> Result<(), String> {
    let key = normalize_path_for_scope(project_root);
    let mut map = load_trusted_project_map();
    map.remove(&key);
    save_trusted_project_map(&map)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RulePresetInfo {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    pub(crate) rule_count: usize,
}

pub(crate) fn rule_presets_catalog() -> Vec<RulePresetInfo> {
    vec![
        RulePresetInfo {
            id: "readonly_git",
            name: "Read-only Git",
            description: "Allow git status, diff, log, and branch",
            rule_count: 4,
        },
        RulePresetInfo {
            id: "common_tests",
            name: "Common tests",
            description: "Allow npm test, vitest, cargo test, and pytest",
            rule_count: 4,
        },
        RulePresetInfo {
            id: "protect_main_push",
            name: "Protect main push",
            description: "Block direct git push to main or master",
            rule_count: 2,
        },
        RulePresetInfo {
            id: "protect_secrets",
            name: "Protect .env secrets",
            description: "Block reading or editing .env files",
            rule_count: 3,
        },
    ]
}

fn preset_rule(
    name: &str,
    decision: RuleDecision,
    tool: Option<&str>,
    pattern: &str,
    note: &str,
) -> ApprovalRule {
    ApprovalRule {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        enabled: true,
        decision,
        note: note.to_string(),
        agent: None,
        tool: tool.map(str::to_string),
        pattern: Some(pattern.to_string()),
        project_path: None,
        created_at: now_secs(),
        match_count: 0,
        last_matched_at: None,
        expires_at: None,
    }
}

pub(crate) fn build_preset_rules(preset_id: &str) -> Result<Vec<ApprovalRule>, String> {
    match preset_id {
        "readonly_git" => Ok(vec![
            preset_rule(
                "git status",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: git status*",
                "",
            ),
            preset_rule(
                "git diff",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: git diff*",
                "",
            ),
            preset_rule(
                "git log",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: git log*",
                "",
            ),
            preset_rule(
                "git branch",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: git branch*",
                "",
            ),
        ]),
        "common_tests" => Ok(vec![
            preset_rule(
                "npm test",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: npm test*",
                "",
            ),
            preset_rule(
                "vitest",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: vitest*",
                "",
            ),
            preset_rule(
                "cargo test",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: cargo test*",
                "",
            ),
            preset_rule(
                "pytest",
                RuleDecision::Allow,
                Some("Bash"),
                "Bash: pytest*",
                "",
            ),
        ]),
        "protect_main_push" => Ok(vec![
            preset_rule(
                "Block push main",
                RuleDecision::Deny,
                Some("Bash"),
                "Bash: git push*main*",
                "Direct push to main/master blocked by Atoll preset",
            ),
            preset_rule(
                "Block push master",
                RuleDecision::Deny,
                Some("Bash"),
                "Bash: git push*master*",
                "Direct push to main/master blocked by Atoll preset",
            ),
        ]),
        "protect_secrets" => Ok(vec![
            preset_rule(
                "Block reading .env",
                RuleDecision::Deny,
                Some("Bash"),
                "Bash: *cat *.env*",
                "Modifying or reading .env files blocked by Atoll preset",
            ),
            preset_rule(
                "Block editing .env",
                RuleDecision::Deny,
                Some("Edit"),
                "Edit: *.env*",
                "Modifying or reading .env files blocked by Atoll preset",
            ),
            preset_rule(
                "Block writing .env",
                RuleDecision::Deny,
                Some("Write"),
                "Write: *.env*",
                "Modifying or reading .env files blocked by Atoll preset",
            ),
        ]),
        _ => Err(format!("Unknown rule preset: {preset_id}")),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RuleTestInput {
    pub(crate) agent: String,
    pub(crate) tool_name: String,
    pub(crate) command: String,
    pub(crate) cwd: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RuleTestResult {
    pub(crate) matched_rule: Option<ApprovalRule>,
    pub(crate) decision: Option<RuleDecision>,
    pub(crate) blocked_by_risk_guard: bool,
    pub(crate) risk_level: Option<crate::risk_patterns::RiskLevel>,
    pub(crate) source: Option<String>,
}

pub(crate) fn test_rule_match_pure(
    user_rules: &[ApprovalRule],
    input: &RuleTestInput,
    risk_guard_enabled: bool,
) -> RuleTestResult {
    let risk_level =
        crate::risk_patterns::assess_request_risk(&input.tool_name, None, &input.command);
    let synthetic = PermissionRequest {
        id: "rule-test".into(),
        tool_use_id: None,
        agent: agent_kind_from_key(&input.agent),
        tool_name: input.tool_name.clone(),
        session: "rule-test".into(),
        command: input.command.clone(),
        detail: String::new(),
        cwd: input.cwd.clone(),
        requested_at: String::new(),
        status: crate::PermissionStatus::Pending,
        archived: false,
        supports_always: false,
        transcript_path: None,
        tool_input: None,
        risk_level,
    };
    let effective = evaluate_rules_with_project(user_rules, &synthetic, risk_guard_enabled);
    let blocked_by_risk_guard = if effective.is_none()
        && risk_guard_enabled
        && risk_level == Some(crate::risk_patterns::RiskLevel::Danger)
    {
        evaluate_rules_with_project(user_rules, &synthetic, false)
            .is_some_and(|(rule, _)| rule.decision == RuleDecision::Allow)
    } else {
        false
    };
    match effective {
        Some((rule, source)) => RuleTestResult {
            decision: Some(rule.decision),
            matched_rule: Some(rule),
            blocked_by_risk_guard: false,
            risk_level,
            source: Some(source.to_string()),
        },
        None => RuleTestResult {
            matched_rule: None,
            decision: None,
            blocked_by_risk_guard,
            risk_level,
            source: None,
        },
    }
}

pub(crate) fn export_rules_json_string(rules: &[ApprovalRule]) -> Result<String, String> {
    let file = RulesFile {
        version: RULES_VERSION,
        rules: rules.to_vec(),
    };
    serde_json::to_string_pretty(&file).map_err(|error| error.to_string())
}

pub(crate) fn import_rules_from_json(
    existing: &[ApprovalRule],
    raw_json: &str,
    merge: bool,
) -> Result<Vec<ApprovalRule>, String> {
    let mut incoming = parse_rules_json(raw_json)?;
    for rule in &mut incoming {
        if rule.id.trim().is_empty() {
            rule.id = uuid::Uuid::new_v4().to_string();
        }
        if rule.created_at == 0 {
            rule.created_at = now_secs();
        }
    }
    let next = if merge {
        let mut combined = existing.to_vec();
        let mut used_ids: std::collections::HashSet<String> =
            combined.iter().map(|rule| rule.id.clone()).collect();
        for mut rule in incoming {
            if rules_contain_equivalent(&combined, &rule) {
                continue;
            }
            if !used_ids.insert(rule.id.clone()) {
                rule.id = uuid::Uuid::new_v4().to_string();
                used_ids.insert(rule.id.clone());
            }
            combined.push(rule);
        }
        combined
    } else {
        incoming
    };
    validate_rules(&next)?;
    Ok(next)
}

/// Bump a rule's match statistics (cache + disk). Statistics only: failures
/// are logged and swallowed.
pub(crate) fn record_rule_match(state: &AppState, rule_id: &str) {
    let rules = {
        let mut rules = crate::lock_state(&state.approval_rules);
        let Some(rule) = rules.iter_mut().find(|rule| rule.id == rule_id) else {
            return;
        };
        rule.match_count = rule.match_count.saturating_add(1);
        rule.last_matched_at = Some(now_secs());
        rules.clone()
    };
    if let Err(error) = save_rules_to_disk(&rules) {
        eprintln!("Atoll approval rules: failed to persist match stats: {error}");
    }
}

/// Quick-pick scopes for rules created from an approval card:
/// - `command_project` — this exact command in this project
/// - `command_project_15m` — this exact command in this project for 15 minutes
/// - `command_global` — this exact command anywhere
/// - `all_project` — every command in this project
pub(crate) fn build_rule_for_request(
    request: &PermissionRequest,
    scope: &str,
    decision: RuleDecision,
) -> Result<ApprovalRule, String> {
    let now = now_secs();
    let command_scoped = matches!(
        scope,
        "command_project" | "command_project_15m" | "command_global"
    );
    let project_scoped = matches!(
        scope,
        "command_project" | "command_project_15m" | "all_project"
    );
    if !command_scoped && !project_scoped {
        return Err(format!("Unknown rule scope: {scope}"));
    }
    let expires_at = (scope == "command_project_15m").then_some(now + 900);
    let pattern = command_scoped.then(|| request.command.clone());
    let project_path = project_scoped.then(|| request.cwd.clone());
    let name = match (pattern.as_deref(), project_path.as_deref()) {
        (Some(pattern), _) => truncate_label(pattern),
        (None, Some(project)) => {
            let folder = project
                .trim_end_matches(['/', '\\'])
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(project);
            format!("All tools · {folder}")
        }
        (None, None) => "Unnamed rule".into(),
    };
    Ok(ApprovalRule {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        enabled: true,
        decision,
        note: String::new(),
        // Scoped to the requesting agent so a Claude rule never silently
        // governs Codex; editable to "any agent" in Settings → Rules.
        agent: Some(token_history::agent_kind_key(&request.agent)),
        tool: None,
        pattern,
        project_path,
        created_at: now,
        match_count: 0,
        last_matched_at: None,
        expires_at,
    })
}

/// True when an enabled, non-expired rule with the same decision and matchers exists.
pub(crate) fn rules_contain_equivalent(rules: &[ApprovalRule], candidate: &ApprovalRule) -> bool {
    let now = now_secs();
    rules.iter().any(|rule| {
        rule.enabled
            && !is_expired(rule, now)
            && rule.decision == candidate.decision
            && rule.agent == candidate.agent
            && rule.tool == candidate.tool
            && rule.pattern == candidate.pattern
            && rule.project_path == candidate.project_path
    })
}

fn truncate_label(text: &str) -> String {
    if text.chars().count() <= 48 {
        return text.to_string();
    }
    format!("{}…", text.chars().take(48).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AgentKind;

    #[test]
    fn glob_match_supports_unicode_question_mark() {
        assert!(glob_match("Bash: echo 你?", "Bash: echo 你好"));
        assert!(!glob_match("Bash: echo 你?", "Bash: echo 你好啊"));
        assert!(glob_match(
            "Edit: /项目/*/配置?.json",
            "Edit: /项目/web/配置1.json"
        ));
    }

    #[test]
    fn cwd_within_handles_windows_paths_case_insensitively() {
        assert!(cwd_within(r"C:\Users\Dev\Repo\src", r"c:\users\dev\repo"));
        assert!(cwd_within(r"C:\Users\Dev\Repo", r"C:\Users\Dev\Repo\"));
        assert!(!cwd_within(
            r"C:\Users\Dev\Repo-other",
            r"C:\Users\Dev\Repo"
        ));
        assert!(cwd_within("/work/repo/sub", "/work/repo"));
        assert!(!cwd_within("/work/repo-2", "/work/repo"));
    }

    fn request(agent: AgentKind, tool: &str, command: &str, cwd: &str) -> PermissionRequest {
        PermissionRequest {
            id: "req-1".into(),
            tool_use_id: None,
            agent,
            session: "session-1".into(),
            tool_name: tool.into(),
            command: command.into(),
            detail: String::new(),
            cwd: cwd.into(),
            requested_at: "2026-09-21T00:00:00Z".into(),
            status: crate::PermissionStatus::Pending,
            archived: false,
            supports_always: false,
            transcript_path: None,
            tool_input: None,
            risk_level: None,
        }
    }

    fn rule(decision: RuleDecision, pattern: Option<&str>) -> ApprovalRule {
        ApprovalRule {
            id: uuid::Uuid::new_v4().to_string(),
            name: String::new(),
            enabled: true,
            decision,
            note: String::new(),
            agent: None,
            tool: None,
            pattern: pattern.map(str::to_string),
            project_path: None,
            created_at: 0,
            match_count: 0,
            last_matched_at: None,
            expires_at: None,
        }
    }

    #[test]
    fn glob_matches_wildcards_case_insensitively() {
        assert!(glob_match("Bash: npm test", "Bash: npm test"));
        assert!(glob_match("bash: npm test", "Bash: npm test"));
        assert!(glob_match("Bash: npm *", "Bash: npm run build"));
        assert!(glob_match("*cargo*", "Bash: cargo build --release"));
        assert!(glob_match("Bash: rm -?f x", "Bash: rm -Rf x"));
        assert!(!glob_match("Bash: npm test", "Bash: npm run test"));
        assert!(!glob_match("Bash: npm *", "Bash: pnpm install"));
        assert!(glob_match("", ""));
        assert!(!glob_match("", "x"));
    }

    #[test]
    fn project_scope_matches_cwd_prefix() {
        let rule = ApprovalRule {
            project_path: Some("/Users/dev/Atoll".into()),
            ..rule(RuleDecision::Allow, None)
        };
        assert!(rule_matches(
            &rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/Users/dev/Atoll")
        ));
        assert!(rule_matches(
            &rule,
            &request(
                AgentKind::Claude,
                "Bash",
                "Bash: ls",
                "/Users/dev/Atoll/src-tauri"
            )
        ));
        assert!(rule_matches(
            &rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/Users/dev/Atoll/")
        ));
        assert!(!rule_matches(
            &rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/Users/dev/Atollize")
        ));
        assert!(!rule_matches(
            &rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/Users/dev/other")
        ));
    }

    #[test]
    fn agent_and_tool_filters_narrow_matches() {
        let mut agent_rule = rule(RuleDecision::Allow, Some("Bash: *"));
        agent_rule.agent = Some("claude".into());
        assert!(rule_matches(
            &agent_rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/tmp")
        ));
        assert!(!rule_matches(
            &agent_rule,
            &request(AgentKind::Codex, "Bash", "Bash: ls", "/tmp")
        ));

        let mut tool_rule = rule(RuleDecision::Deny, None);
        tool_rule.tool = Some("web*".into());
        assert!(rule_matches(
            &tool_rule,
            &request(AgentKind::Claude, "WebFetch", "WebFetch", "/tmp")
        ));
        assert!(!rule_matches(
            &tool_rule,
            &request(AgentKind::Claude, "Bash", "Bash: ls", "/tmp")
        ));
    }

    #[test]
    fn deny_wins_over_allow_regardless_of_order() {
        let request = request(AgentKind::Claude, "Bash", "Bash: rm -rf /tmp/x", "/tmp");
        let rules = vec![
            rule(RuleDecision::Allow, Some("Bash: rm*")),
            rule(RuleDecision::Deny, Some("Bash: rm -rf*")),
        ];
        let matched = evaluate_rules(&rules, &request, false).expect("deny should win");
        assert_eq!(matched.decision, RuleDecision::Deny);

        let reversed = vec![
            rule(RuleDecision::Deny, Some("Bash: rm -rf*")),
            rule(RuleDecision::Allow, Some("Bash: rm*")),
        ];
        let matched = evaluate_rules(&reversed, &request, false).expect("deny should win");
        assert_eq!(matched.decision, RuleDecision::Deny);
    }

    #[test]
    fn first_matching_rule_wins_within_a_decision() {
        let request = request(AgentKind::Claude, "Bash", "Bash: npm test", "/tmp");
        let rules = vec![
            rule(RuleDecision::Allow, Some("Bash: npm *")),
            rule(RuleDecision::Allow, Some("Bash: *")),
        ];
        let matched = evaluate_rules(&rules, &request, false).expect("allow should match");
        assert_eq!(matched.pattern.as_deref(), Some("Bash: npm *"));
    }

    #[test]
    fn risk_guard_blocks_dangerous_allows_but_not_denies() {
        let request = request(AgentKind::Claude, "Bash", "Bash: rm -rf /tmp/x", "/tmp");
        let allow = vec![rule(RuleDecision::Allow, Some("Bash: rm*"))];
        assert!(evaluate_rules(&allow, &request, true).is_none());
        assert!(evaluate_rules(&allow, &request, false).is_some());

        let deny = vec![rule(RuleDecision::Deny, Some("Bash: rm*"))];
        let matched = evaluate_rules(&deny, &request, true).expect("deny ignores the guard");
        assert_eq!(matched.decision, RuleDecision::Deny);
    }

    #[test]
    fn disabled_rules_are_skipped() {
        let request = request(AgentKind::Claude, "Bash", "Bash: npm test", "/tmp");
        let mut disabled = rule(RuleDecision::Deny, Some("Bash: *"));
        disabled.enabled = false;
        assert!(evaluate_rules(&[disabled], &request, false).is_none());
    }

    #[test]
    fn no_match_falls_through_to_human_approval() {
        let request = request(AgentKind::Claude, "Bash", "Bash: npm test", "/tmp");
        let rules = vec![rule(RuleDecision::Deny, Some("Bash: git *"))];
        assert!(evaluate_rules(&rules, &request, false).is_none());
    }

    #[test]
    fn validate_rejects_duplicate_ids_and_matcherless_rules() {
        let mut duplicate = rule(RuleDecision::Allow, Some("Bash: *"));
        let same_id = rule(RuleDecision::Deny, Some("Bash: git *"));
        duplicate.id = same_id.id.clone();
        assert!(validate_rules(&[duplicate, same_id]).is_err());

        let matcherless = rule(RuleDecision::Allow, None);
        assert!(validate_rules(&[matcherless]).is_err());

        let mut overflow: Vec<ApprovalRule> = (0..=MAX_RULES)
            .map(|index| rule(RuleDecision::Allow, Some(&format!("p{index}"))))
            .collect();
        for (index, entry) in overflow.iter_mut().enumerate() {
            entry.id = format!("id-{index}");
        }
        assert!(validate_rules(&overflow).is_err());
    }

    #[test]
    fn persistence_roundtrips_and_falls_back_to_backup() {
        let guard = approval_rules_env_lock();
        let dir = std::env::temp_dir().join(format!("atoll-rules-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rules.json");
        std::env::set_var("ATOLL_RULES_PATH", &path);

        let mut stored = rule(RuleDecision::Allow, Some("Bash: npm *"));
        stored.name = "npm allow".into();
        save_rules_to_disk(&[stored.clone()]).unwrap();
        assert_eq!(load_rules_from_disk(), vec![stored.clone()]);

        // A second save backs up the now-existing main file, so a corrupt
        // main file falls back to the .bak copy.
        save_rules_to_disk(&[stored.clone()]).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load_rules_from_disk(), vec![stored]);

        // No files at all -> empty list.
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(path.with_extension("json.bak")).unwrap();
        assert!(load_rules_from_disk().is_empty());

        std::env::remove_var("ATOLL_RULES_PATH");
        let _ = std::fs::remove_dir_all(&dir);
        drop(guard);
    }

    #[test]
    fn build_rule_for_request_scopes_matchers() {
        let req = request(
            AgentKind::Claude,
            "Bash",
            "Bash: npm test",
            "/Users/dev/Atoll",
        );

        let command_project =
            build_rule_for_request(&req, "command_project", RuleDecision::Allow).unwrap();
        assert_eq!(command_project.pattern.as_deref(), Some("Bash: npm test"));
        assert_eq!(
            command_project.project_path.as_deref(),
            Some("/Users/dev/Atoll")
        );
        assert_eq!(command_project.agent.as_deref(), Some("claude"));

        let command_global =
            build_rule_for_request(&req, "command_global", RuleDecision::Deny).unwrap();
        assert_eq!(command_global.pattern.as_deref(), Some("Bash: npm test"));
        assert!(command_global.project_path.is_none());

        let all_project = build_rule_for_request(&req, "all_project", RuleDecision::Allow).unwrap();
        assert!(all_project.pattern.is_none());
        assert_eq!(
            all_project.project_path.as_deref(),
            Some("/Users/dev/Atoll")
        );
        assert_eq!(all_project.name, "All tools · Atoll");

        assert!(build_rule_for_request(&req, "everything", RuleDecision::Allow).is_err());
    }

    #[test]
    fn equivalent_rules_are_deduplicated() {
        let req = request(AgentKind::Claude, "Bash", "Bash: npm test", "/tmp");
        let candidate = build_rule_for_request(&req, "command_project", RuleDecision::Allow)
            .expect("candidate rule");
        let existing = vec![candidate.clone()];
        assert!(rules_contain_equivalent(&existing, &candidate));

        let mut different = candidate.clone();
        different.decision = RuleDecision::Deny;
        assert!(!rules_contain_equivalent(&existing, &different));

        let mut disabled = candidate.clone();
        disabled.enabled = false;
        assert!(!rules_contain_equivalent(&[disabled], &candidate));
    }

    #[test]
    fn ttl_rules_expire_and_15m_scope_sets_expiry() {
        let req = request(AgentKind::Claude, "Bash", "Bash: cargo test", "/repo");
        let temp_rule =
            build_rule_for_request(&req, "command_project_15m", RuleDecision::Allow).unwrap();
        assert!(temp_rule.expires_at.is_some());
        let exp = temp_rule.expires_at.unwrap();
        assert!(exp >= temp_rule.created_at + 899 && exp <= temp_rule.created_at + 901);

        assert!(evaluate_rules_at(&[temp_rule.clone()], &req, true, exp - 1).is_some());
        assert!(evaluate_rules_at(&[temp_rule], &req, true, exp).is_none());
    }

    #[test]
    fn presets_deduplicate_and_import_export_roundtrip() {
        let presets = rule_presets_catalog();
        assert_eq!(presets.len(), 4);
        let git_rules = build_preset_rules("readonly_git").unwrap();
        assert_eq!(git_rules.len(), 4);
        let raw = export_rules_json_string(&git_rules).unwrap();
        let merged = import_rules_from_json(&git_rules, &raw, true).unwrap();
        assert_eq!(merged.len(), 4);
        let replaced = import_rules_from_json(
            &[],
            "[{\"name\":\"x\",\"enabled\":true,\"decision\":\"allow\",\"pattern\":\"Bash: ls\"}]",
            false,
        )
        .unwrap();
        assert_eq!(replaced.len(), 1);
        assert!(!replaced[0].id.is_empty());
    }

    #[test]
    fn rule_tester_reports_risk_guard_block_without_mutating_stats() {
        let allow = rule(RuleDecision::Allow, Some("Bash: rm*"));
        let input = RuleTestInput {
            agent: "claude".into(),
            tool_name: "Bash".into(),
            command: "Bash: rm -rf /tmp/build".into(),
            cwd: "/repo".into(),
        };
        let result = test_rule_match_pure(&[allow.clone()], &input, true);
        assert!(result.decision.is_none());
        assert!(result.blocked_by_risk_guard);
        assert_eq!(allow.match_count, 0);
    }

    #[test]
    fn sha256_matches_nist_abc_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn project_rules_enforce_deny_always_and_gate_allow_on_trusted_hash() {
        let guard = approval_rules_env_lock();
        let dir = std::env::temp_dir().join(format!("atoll-proj-rules-{}", uuid::Uuid::new_v4()));
        let proj = dir.join("repo");
        std::fs::create_dir_all(proj.join(".git")).unwrap();
        std::fs::create_dir_all(proj.join(".atoll")).unwrap();
        let trust_file = dir.join("trusted_project_rules.json");
        std::env::set_var("ATOLL_TRUSTED_PROJECT_RULES_PATH", &trust_file);

        let proj_rules_path = proj.join(".atoll/rules.json");
        std::fs::write(
            &proj_rules_path,
            r#"[
                {"id":"p-allow","enabled":true,"decision":"allow","pattern":"Bash: echo ok"},
                {"id":"p-danger","enabled":true,"decision":"allow","pattern":"Bash: rm -rf /"},
                {"id":"p-deny","enabled":true,"decision":"deny","pattern":"Bash: git push --force*"}
            ]"#,
        )
        .unwrap();

        let proj_str = proj.to_string_lossy().into_owned();
        let allow_req = request(AgentKind::Claude, "Bash", "Bash: echo ok", &proj_str);
        let deny_req = request(
            AgentKind::Claude,
            "Bash",
            "Bash: git push --force origin main",
            &proj_str,
        );
        let danger_req = request(AgentKind::Claude, "Bash", "Bash: rm -rf /", &proj_str);

        // Untrusted: Deny applies, Allow is ignored.
        assert!(evaluate_rules_with_project(&[], &allow_req, true).is_none());
        let (deny_match, src) =
            evaluate_rules_with_project(&[], &deny_req, true).expect("deny must apply untrusted");
        assert_eq!(deny_match.decision, RuleDecision::Deny);
        assert_eq!(src, "project");

        // Trust the repo file: scoped Allow now applies, Danger still blocked by Risk Guard.
        let status = trust_project_rules_at(&proj_str).unwrap();
        assert!(status.trusted);
        assert!(!status.tampered);
        let (allow_match, src) = evaluate_rules_with_project(&[], &allow_req, true)
            .expect("allow must apply when trusted");
        assert_eq!(allow_match.decision, RuleDecision::Allow);
        assert_eq!(src, "project");
        assert!(evaluate_rules_with_project(&[], &danger_req, true).is_none());

        // Outside the repo, allow must never match.
        let outside_req = request(AgentKind::Claude, "Bash", "Bash: echo ok", "/other/dir");
        assert!(evaluate_rules_with_project(&[], &outside_req, true).is_none());

        // Tamper the file: Allow is rejected again, Deny still applies.
        std::fs::write(
            &proj_rules_path,
            r#"[
                {"id":"p-allow","enabled":true,"decision":"allow","pattern":"Bash: echo ok"},
                {"id":"p-deny","enabled":true,"decision":"deny","pattern":"Bash: git push --force*"}
            ]"#,
        )
        .unwrap();
        assert!(evaluate_rules_with_project(&[], &allow_req, true).is_none());
        assert!(evaluate_rules_with_project(&[], &deny_req, true).is_some());
        let statuses = list_project_rules_statuses(vec![proj_str]);
        assert_eq!(statuses.len(), 1);
        assert!(statuses[0].tampered);
        assert!(!statuses[0].trusted);

        std::env::remove_var("ATOLL_TRUSTED_PROJECT_RULES_PATH");
        let _ = std::fs::remove_dir_all(&dir);
        drop(guard);
    }
}
