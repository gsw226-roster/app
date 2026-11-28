//! Git sync (requirements 6): each host writes only `hosts/<id>.md` in the sync clone and reads the others.
//! Only an allowlist of fields is serialized, through the dedicated structs below.
use crate::config::{now_ms, write_atomic};
use crate::model::{Account, Host, Session, Snapshot, Source, Status, SyncedHost, Usage, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Minimum gap between two commits of this host's file.
pub const MIN_COMMIT_MS: u64 = 5 * 60 * 1000;
pub const TICK: Duration = Duration::from_secs(60);
const GIT_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncSession {
    /// Claude session id.
    pub session_id: String,
    pub cwd: String,
    pub account: Option<String>,
    pub status: Status,
    pub updated_at: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncAccount {
    pub label: String,
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    /// Unix ms the usage was observed.
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HostFile {
    /// Unix ms this file was written.
    pub written_at: u64,
    pub sessions: Vec<SyncSession>,
    pub accounts: Vec<SyncAccount>,
}

impl HostFile {
    /// Content compared for "changed": observation times alone do not count as a change.
    fn fingerprint(&self) -> (Vec<SyncSession>, Vec<SyncAccount>) {
        let sessions = self.sessions.iter().map(|s| SyncSession { updated_at: None, ..s.clone() }).collect();
        let accounts = self.accounts.iter().map(|a| SyncAccount { updated_at: 0, ..a.clone() }).collect();
        (sessions, accounts)
    }
}

/// Sessions outside Paseo on the local host, plus per-account plan usage.
/// Paseo agents are left out: the other host sees them live through Paseo.
pub fn host_file(snap: &Snapshot, now: u64) -> HostFile {
    let mut sessions: Vec<SyncSession> = snap
        .hosts
        .iter()
        .filter(|h| h.local)
        .flat_map(|h| &h.sessions)
        .filter(|s| s.source == Source::Local)
        .filter_map(|s| {
            Some(SyncSession {
                session_id: s.session_id.clone()?,
                cwd: s.cwd.clone(),
                account: s.account.clone(),
                status: s.status,
                updated_at: s.updated_at,
            })
        })
        .collect();
    sessions.sort_by(|a, b| a.session_id.cmp(&b.session_id));
    let mut accounts: Vec<SyncAccount> = snap
        .accounts
        .iter()
        .filter_map(|a| {
            let u = a.usage.as_ref()?;
            Some(SyncAccount { label: a.label.clone(), five_hour: u.five_hour.clone(), seven_day: u.seven_day.clone(), updated_at: u.updated_at })
        })
        .collect();
    accounts.sort_by(|a, b| a.label.cmp(&b.label));
    HostFile { written_at: now, sessions, accounts }
}

pub fn render(label: &str, f: &HostFile) -> String {
    let json = serde_json::to_string_pretty(f).unwrap_or_default();
    format!(
        "# {label}\n\nroster가 자동으로 쓰는 파일입니다. 직접 고치지 않습니다.\n\
         Paseo 밖 세션과 계정별 플랜 사용량만 담습니다. 앱은 아래 JSON 블록만 읽습니다.\n\n```json\n{json}\n```\n"
    )
}

pub fn parse(md: &str) -> Option<HostFile> {
    let start = md.find("```json")? + "```json".len();
    let rest = &md[start..];
    let end = rest.find("```")?;
    serde_json::from_str(&rest[..end]).ok()
}

pub fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn file_path(repo: &Path, host_id: &str) -> PathBuf {
    repo.join("hosts").join(format!("{}.md", safe_id(host_id)))
}

/// Other hosts' files: `(host id, file)`. Unreadable or malformed files are skipped.
pub fn read_others(repo: &Path, local_id: &str) -> Vec<(String, HostFile)> {
    let own = safe_id(local_id);
    let Ok(rd) = std::fs::read_dir(repo.join("hosts")) else { return vec![] };
    let mut out: Vec<(String, HostFile)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter_map(|p| {
            let id = p.file_stem()?.to_str()?.to_string();
            if id == own {
                return None;
            }
            Some((id, parse(&std::fs::read_to_string(&p).ok()?)?))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Adds synced sessions and plan usage to the matching hosts. A session already listed
/// by Paseo (same session id) stays as Paseo reports it.
pub fn merge_remote(snap: &mut Snapshot, remote: &[(String, HostFile)]) {
    for (id, f) in remote {
        let Some(host) = snap.hosts.iter_mut().find(|h| !h.local && h.id == *id) else { continue };
        add_sessions(host, &f.sessions);
        snap.synced.push(SyncedHost {
            host_id: id.clone(),
            written_at: f.written_at,
            accounts: f
                .accounts
                .iter()
                .map(|a| Account {
                    label: a.label.clone(),
                    config_dir: String::new(),
                    usage: Some(Usage { five_hour: a.five_hour.clone(), seven_day: a.seven_day.clone(), updated_at: a.updated_at, source: "sync".into() }),
                })
                .collect(),
        });
    }
}

fn add_sessions(host: &mut Host, synced: &[SyncSession]) {
    for s in synced {
        let dup = host.sessions.iter().any(|x| x.session_id.as_deref() == Some(&s.session_id) || x.key == s.session_id);
        if dup {
            continue;
        }
        host.sessions.push(Session {
            key: s.session_id.clone(),
            source: Source::Local,
            agent_id: None,
            session_id: Some(s.session_id.clone()),
            name: None,
            cwd: s.cwd.clone(),
            account: s.account.clone(),
            provider: None,
            status: s.status,
            status_raw: String::new(),
            task: None,
            model: None,
            updated_at: s.updated_at,
            archived: false,
            pending_permissions: 0,
            subagents: vec![],
            crew: None,
            parent: None,
        });
    }
}

// ---- git ----

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(repo).args(args).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|e| format!("git 실행 실패: {e}"))?;
    let out_h = drain(child.stdout.take());
    let err_h = drain(child.stderr.take());
    let deadline = Instant::now() + GIT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("git {} 응답 없음", args[0]));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let stdout = out_h.join().unwrap_or_default();
    let stderr = err_h.join().unwrap_or_default();
    if !status.success() {
        let line = stderr.lines().chain(stdout.lines()).find(|l| !l.trim().is_empty()).unwrap_or("오류");
        // Remote URLs can carry credentials; keep only the command name and first line without URLs.
        let line = crate::paseo::redact(line, &[]);
        return Err(format!("git {}: {}", args[0], line.chars().take(200).collect::<String>()));
    }
    Ok(stdout)
}

fn drain<R: std::io::Read + Send + 'static>(r: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut r) = r {
            let _ = r.read_to_string(&mut s);
        }
        s
    })
}

#[derive(Debug, Default, PartialEq)]
pub struct TickResult {
    pub committed: bool,
    pub pushed: bool,
    /// Pull or push failures. Retried on the next tick.
    pub errors: Vec<String>,
}

/// One sync cycle: pull, commit this host's file if it changed and the last write is at least
/// `MIN_COMMIT_MS` old, then push anything not yet on the remote. Never force-pushes.
pub fn tick(repo: &Path, host_id: &str, label: &str, file: &HostFile) -> TickResult {
    let mut r = TickResult::default();
    if !repo.join(".git").exists() {
        r.errors.push("동기화 저장소가 없습니다".into());
        return r;
    }
    if let Err(e) = git(repo, &["pull", "--rebase", "--autostash"]) {
        // A rebase stopped by a conflict must not leave the clone stuck.
        let _ = git(repo, &["rebase", "--abort"]);
        r.errors.push(e);
    }
    let path = file_path(repo, host_id);
    let prev = std::fs::read_to_string(&path).ok().and_then(|s| parse(&s));
    let changed = prev.as_ref().is_none_or(|p| p.fingerprint() != file.fingerprint());
    let due = prev.as_ref().is_none_or(|p| file.written_at.saturating_sub(p.written_at) >= MIN_COMMIT_MS);
    if changed && due {
        let rel = format!("hosts/{}.md", safe_id(host_id));
        let wrote = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| write_atomic(&path, render(label, file).as_bytes()));
        match wrote.map_err(|e| e.to_string()).and_then(|_| git(repo, &["add", "--", &rel])).and_then(|_| {
            git(repo, &["commit", "-m", &format!("Update {} snapshot", safe_id(host_id)), "--", &rel])
        }) {
            Ok(_) => r.committed = true,
            Err(e) => r.errors.push(e),
        }
    }
    let ahead = git(repo, &["rev-list", "--count", "@{u}..HEAD"]).map(|s| s.trim() != "0").unwrap_or(true);
    if ahead {
        match git(repo, &["push"]) {
            Ok(_) => r.pushed = true,
            Err(e) => r.errors.push(e),
        }
    }
    r
}

/// Sync loop body for the app thread: waits for the first real local poll, then ticks.
pub fn step(repo: &Path, snap: &Snapshot, local: &crate::config::HostConfig) -> Option<TickResult> {
    let h = snap.hosts.iter().find(|h| h.local)?;
    if h.error.as_deref() == Some(crate::PLACEHOLDER) || snap.taken_at == 0 {
        return None;
    }
    Some(tick(repo, &local.id, &local.label, &host_file(snap, now_ms())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Subagent;

    fn session(id: &str, source: Source) -> Session {
        Session {
            key: id.into(),
            source,
            agent_id: (source == Source::Paseo).then(|| id.to_string()),
            session_id: Some(format!("sid-{id}")),
            name: Some("FAKE-SECRET-NAME".into()),
            cwd: "/fake/proj".into(),
            account: Some("work".into()),
            provider: Some("claude-work".into()),
            status: Status::Idle,
            status_raw: "FAKE-RAW".into(),
            task: Some("FAKE-SECRET-TASK".into()),
            model: Some("FAKE-SECRET-MODEL".into()),
            updated_at: Some(1_000),
            archived: false,
            pending_permissions: 0,
            subagents: vec![Subagent { id: "x".into(), kind: Some("FAKE-KIND".into()), description: Some("FAKE-SECRET-DESC".into()), model: None, status: Status::Done, updated_at: None, crew: None }],
            crew: Some("FAKE-CREW".into()),
            parent: Some("FAKE-PARENT".into()),
        }
    }

    fn snap() -> Snapshot {
        Snapshot {
            hosts: vec![
                Host { id: "mac".into(), label: "Mac".into(), connected: true, error: None, local: true, sessions: vec![session("a", Source::Paseo), session("t1", Source::Local)] },
                Host { id: "windows".into(), label: "Windows".into(), connected: false, error: Some("응답 없음".into()), local: false, sessions: vec![] },
            ],
            accounts: vec![Account {
                label: "work".into(),
                config_dir: "/fake/home/.claude-work".into(),
                usage: Some(Usage { five_hour: Some(Window { used_percentage: 12.0, resets_at: Some(5) }), seven_day: None, updated_at: 900, source: "statusline".into() }),
            }],
            taken_at: 1,
            synced: vec![],
            crew: vec![],
        }
    }

    #[test]
    fn serializes_only_allowed_fields() {
        let f = host_file(&snap(), 2_000);
        assert_eq!(f.sessions.len(), 1, "Paseo agents are not uploaded");
        let md = render("Mac", &f);
        for bad in ["FAKE-SECRET", "FAKE-RAW", "FAKE-KIND", "FAKE-CREW", "FAKE-PARENT", "claude-work", "/fake/home", "statusline", "sid-a"] {
            assert!(!md.contains(bad), "{bad} leaked");
        }
        let v: serde_json::Value = serde_json::to_value(&f).unwrap();
        let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys(&v), ["accounts", "sessions", "writtenAt"]);
        assert_eq!(keys(&v["sessions"][0]), ["account", "cwd", "sessionId", "status", "updatedAt"]);
        assert_eq!(keys(&v["accounts"][0]), ["fiveHour", "label", "sevenDay", "updatedAt"]);
        assert_eq!(keys(&v["accounts"][0]["fiveHour"]), ["resetsAt", "usedPercentage"]);
        assert_eq!(parse(&md), Some(f));
    }

    #[test]
    fn merges_other_host_and_prefers_paseo() {
        let mut s = snap();
        let mut live = session("w1", Source::Paseo);
        live.session_id = Some("sid-dup".into());
        s.hosts[1].sessions.push(live);
        let f = HostFile {
            written_at: 7,
            sessions: vec![
                SyncSession { session_id: "sid-dup".into(), cwd: "C:\\fake".into(), account: None, status: Status::Working, updated_at: None },
                SyncSession { session_id: "sid-new".into(), cwd: "C:\\fake".into(), account: Some("main".into()), status: Status::Idle, updated_at: Some(3) },
            ],
            accounts: vec![SyncAccount { label: "main".into(), five_hour: None, seven_day: Some(Window { used_percentage: 40.0, resets_at: None }), updated_at: 6 }],
        };
        merge_remote(&mut s, &[("windows".into(), f.clone()), ("mac".into(), f), ("unknown".into(), HostFile { written_at: 0, sessions: vec![], accounts: vec![] })]);
        let w = &s.hosts[1].sessions;
        assert_eq!(w.len(), 2, "duplicate session shown once");
        assert_eq!(w[0].source, Source::Paseo);
        assert_eq!((w[1].key.as_str(), w[1].source), ("sid-new", Source::Local));
        assert_eq!(s.hosts[0].sessions.len(), 2, "local host is never overwritten by a file");
        assert_eq!(s.synced.len(), 1);
        assert_eq!(s.synced[0].written_at, 7);
        assert_eq!(s.synced[0].accounts[0].usage.as_ref().unwrap().seven_day.as_ref().unwrap().used_percentage, 40.0);
    }

    // ---- git tests against temporary repositories only ----

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sh(dir: &Path, args: &[&str]) -> String {
        git(dir, args).unwrap_or_else(|e| panic!("{args:?}: {e}"))
    }

    /// A bare remote with one commit and two clones (this host, the other host).
    fn setup(name: &str) -> (Tmp, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("roster-sync-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let remote = root.join("remote.git");
        sh(&root, &["init", "-q", "--bare", "-b", "main", remote.to_str().unwrap()]);
        let win = root.join("win");
        sh(&root, &["init", "-q", "-b", "main", win.to_str().unwrap()]);
        let cfg = |p: &Path| {
            for (k, v) in [("user.name", "roster-test"), ("user.email", "roster-test@example.invalid"), ("commit.gpgsign", "false")] {
                sh(p, &["config", k, v]);
            }
        };
        cfg(&win);
        std::fs::write(win.join("README.md"), "fake\n").unwrap();
        sh(&win, &["add", "README.md"]);
        sh(&win, &["commit", "-qm", "init"]);
        sh(&win, &["remote", "add", "origin", remote.to_str().unwrap()]);
        sh(&win, &["push", "-q", "-u", "origin", "main"]);
        let mac = root.join("mac");
        sh(&root, &["clone", "-q", remote.to_str().unwrap(), mac.to_str().unwrap()]);
        cfg(&mac);
        (Tmp(root), remote, mac, win)
    }

    fn count(repo: &Path) -> usize {
        sh(repo, &["rev-list", "--count", "HEAD"]).trim().parse().unwrap()
    }

    fn file(at: u64, status: Status) -> HostFile {
        HostFile { written_at: at, sessions: vec![SyncSession { session_id: "s1".into(), cwd: "/fake".into(), account: None, status, updated_at: Some(at) }], accounts: vec![] }
    }

    #[test]
    fn commits_only_on_change_and_at_most_every_five_minutes() {
        let (_t, remote, mac, _win) = setup("interval");
        let t0 = 1_000_000;
        let r = tick(&mac, "mac", "Mac", &file(t0, Status::Working));
        assert!(r.committed && r.pushed, "{r:?}");
        assert!(mac.join("hosts/mac.md").exists());
        let n = count(&remote);
        // Same content later (only times moved): no commit.
        assert!(!tick(&mac, "mac", "Mac", &file(t0 + MIN_COMMIT_MS * 3, Status::Working)).committed);
        // Changed, but within 5 minutes of the last write: no commit.
        assert!(!tick(&mac, "mac", "Mac", &file(t0 + 60_000, Status::Idle)).committed);
        assert_eq!(count(&remote), n);
        // Changed and due.
        let r = tick(&mac, "mac", "Mac", &file(t0 + MIN_COMMIT_MS, Status::Idle));
        assert!(r.committed && r.pushed && r.errors.is_empty(), "{r:?}");
        assert_eq!(count(&remote), n + 1);
    }

    #[test]
    fn recovers_from_network_failure_and_remote_ahead() {
        let (_t, remote, mac, win) = setup("recover");
        let url = remote.to_str().unwrap();
        sh(&mac, &["remote", "set-url", "origin", "/nonexistent/roster-sync.git"]);
        let r = tick(&mac, "mac", "Mac", &file(1, Status::Working));
        assert!(r.committed && !r.pushed && !r.errors.is_empty(), "offline: commit stays local, {r:?}");
        // The other host pushes meanwhile, so the remote is ahead.
        std::fs::create_dir_all(win.join("hosts")).unwrap();
        std::fs::write(win.join("hosts/windows.md"), render("Windows", &file(5, Status::Idle))).unwrap();
        sh(&win, &["add", "hosts/windows.md"]);
        sh(&win, &["commit", "-qm", "Update windows snapshot"]);
        sh(&win, &["push", "-q"]);
        sh(&mac, &["remote", "set-url", "origin", url]);
        let r = tick(&mac, "mac", "Mac", &file(2, Status::Working));
        assert!(!r.committed && r.pushed && r.errors.is_empty(), "next tick rebases and pushes, {r:?}");
        sh(&win, &["pull", "-q"]);
        assert!(win.join("hosts/mac.md").exists());
        assert_eq!(read_others(&mac, "mac").iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["windows"]);
        // Linear history: the other host's commit is an ancestor, nothing was overwritten.
        let log = sh(&win, &["log", "--format=%s"]);
        assert!(log.contains("Update windows snapshot") && log.contains("Update mac snapshot"));
    }

    #[test]
    fn missing_repo_is_an_error_not_a_crash() {
        let r = tick(Path::new("/nonexistent/roster-sync"), "mac", "Mac", &file(1, Status::Idle));
        assert!(!r.committed && !r.errors.is_empty());
        assert!(read_others(Path::new("/nonexistent/roster-sync"), "mac").is_empty());
    }
}
