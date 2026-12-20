//! Non-blocking Git branch and dirty-file-count cache for session summaries.
//!
//! Reads `.git/HEAD` directly (supporting linked worktrees where `.git` is a
//! `gitdir:` file) with zero subprocess cost, and refreshes dirty counts via a
//! background thread with a 15-second TTL so `build_snapshot` never blocks.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::{lock_state, AppState};

const GIT_CACHE_TTL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GitInfo {
    pub(crate) branch: Option<String>,
    pub(crate) dirty_count: Option<usize>,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    info: GitInfo,
    updated_at: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct GitStatusCache {
    entries: HashMap<String, CacheEntry>,
    in_flight: HashSet<String>,
}

fn find_git_dir(start: &Path) -> Option<PathBuf> {
    let mut current = start;
    loop {
        let dot_git = current.join(".git");
        if dot_git.is_dir() {
            return Some(dot_git);
        }
        if dot_git.is_file() {
            let content = fs::read_to_string(&dot_git).ok()?;
            let raw = content
                .lines()
                .find_map(|line| line.strip_prefix("gitdir:"))
                .map(str::trim)?;
            let target = PathBuf::from(raw);
            return Some(if target.is_absolute() {
                target
            } else {
                current.join(target)
            });
        }
        current = current.parent()?;
    }
}

pub(crate) fn read_git_branch_fast(cwd: &Path) -> Option<String> {
    let git_dir = find_git_dir(cwd)?;
    let head = fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let trimmed = head.trim();
    if let Some(reference) = trimmed.strip_prefix("ref:") {
        let reference = reference.trim();
        let branch = reference
            .strip_prefix("refs/heads/")
            .unwrap_or(reference)
            .to_string();
        return (!branch.is_empty()).then_some(branch);
    }
    if trimmed.len() >= 7 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(trimmed[..7].to_string());
    }
    None
}

fn count_dirty_files(cwd: &Path) -> Option<usize> {
    let mut cmd = Command::new("git");
    cmd.args(["status", "--porcelain", "-uno"]).current_dir(cwd);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Some(
        stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
    )
}

impl GitStatusCache {
    /// Returns cached info immediately (falling back to zero-cost `.git/HEAD`
    /// on first miss) and reports whether a background refresh should be spawned.
    pub(crate) fn get_or_schedule(&mut self, cwd: &str, now: Instant) -> (GitInfo, bool) {
        if cwd.is_empty() || cwd == "." {
            return (GitInfo::default(), false);
        }
        if let Some(entry) = self.entries.get(cwd) {
            let stale = now.saturating_duration_since(entry.updated_at) >= GIT_CACHE_TTL;
            let should_refresh = stale && self.in_flight.insert(cwd.to_string());
            return (entry.info.clone(), should_refresh);
        }
        let branch = read_git_branch_fast(Path::new(cwd));
        let info = GitInfo {
            branch,
            dirty_count: None,
        };
        let should_refresh = info.branch.is_some() && self.in_flight.insert(cwd.to_string());
        self.entries.insert(
            cwd.to_string(),
            CacheEntry {
                info: info.clone(),
                updated_at: now,
            },
        );
        (info, should_refresh)
    }

    pub(crate) fn finish_refresh(&mut self, cwd: &str, info: GitInfo, now: Instant) -> bool {
        self.in_flight.remove(cwd);
        let changed = self
            .entries
            .get(cwd)
            .map(|prev| prev.info != info)
            .unwrap_or(true);
        self.entries.insert(
            cwd.to_string(),
            CacheEntry {
                info,
                updated_at: now,
            },
        );
        changed
    }
}

pub(crate) fn lookup_git_info(app: &AppHandle, state: &AppState, cwd: &str) -> GitInfo {
    let (info, should_refresh) =
        lock_state(&state.git_status_cache).get_or_schedule(cwd, Instant::now());
    if should_refresh {
        let app_clone = app.clone();
        let cwd_owned = cwd.to_string();
        std::thread::spawn(move || {
            let path = Path::new(&cwd_owned);
            let branch = read_git_branch_fast(path);
            let dirty_count = branch.as_ref().and_then(|_| count_dirty_files(path));
            let next = GitInfo {
                branch,
                dirty_count,
            };
            let state = app_clone.state::<AppState>();
            let changed = lock_state(&state.git_status_cache).finish_refresh(
                &cwd_owned,
                next,
                Instant::now(),
            );
            if changed {
                let snapshot = crate::build_snapshot(&app_clone, &state);
                let _ = app_clone.emit("snapshot-changed", &snapshot);
            }
        });
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_from_normal_repo_and_worktree_git_file() {
        let base = std::env::temp_dir().join(format!("atoll-git-test-{}", uuid::Uuid::new_v4()));
        let repo = base.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::write(repo.join(".git/HEAD"), "ref: refs/heads/feat/island-ux\n").unwrap();
        assert_eq!(
            read_git_branch_fast(&repo),
            Some("feat/island-ux".to_string())
        );

        let wt_git = base.join("worktree-meta");
        fs::create_dir_all(&wt_git).unwrap();
        fs::write(
            wt_git.join("HEAD"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .unwrap();
        let wt = base.join("wt");
        fs::create_dir_all(&wt).unwrap();
        fs::write(wt.join(".git"), format!("gitdir: {}\n", wt_git.display())).unwrap();
        assert_eq!(read_git_branch_fast(&wt), Some("0123456".to_string()));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_schedules_refresh_and_tracks_staleness() {
        let mut cache = GitStatusCache::default();
        let base = std::env::temp_dir().join(format!("atoll-git-cache-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(base.join(".git")).unwrap();
        fs::write(base.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let cwd = base.to_string_lossy().into_owned();
        let t0 = Instant::now();

        let (info, refresh) = cache.get_or_schedule(&cwd, t0);
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert!(refresh);

        // Already in-flight -> don't double-spawn
        let (_, refresh2) = cache.get_or_schedule(&cwd, t0);
        assert!(!refresh2);

        assert!(cache.finish_refresh(
            &cwd,
            GitInfo {
                branch: Some("main".into()),
                dirty_count: Some(3),
            },
            t0,
        ));
        let (cached, refresh3) = cache.get_or_schedule(&cwd, t0 + Duration::from_secs(2));
        assert_eq!(cached.dirty_count, Some(3));
        assert!(!refresh3);

        let (_, refresh4) = cache.get_or_schedule(&cwd, t0 + GIT_CACHE_TTL);
        assert!(refresh4);

        let _ = fs::remove_dir_all(&base);
    }
}
