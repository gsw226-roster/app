//! Read-only collector for `~/.claude` and `~/.claude-*` config folders and `~/.paseo/agents`.
use crate::config::mtime_ms;
use crate::model::{Session, Source, Status, Subagent};
use crate::paseo::{redact, truncate};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

pub const RECENT_MS: u64 = 24 * 3600 * 1000;
const SUBAGENT_ACTIVE_MS: u64 = 2 * 60 * 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct ConfigDir {
    /// As found under home, e.g. `~/.claude-work` (not canonicalized; the label comes from it).
    pub path: PathBuf,
    pub label: String,
    pub account_uuid: Option<String>,
}

pub fn label_for_dir(dir: &Path) -> String {
    // Split on both separators so a Windows-style CLAUDE_CONFIG_DIR labels the same on any OS.
    let full = dir.to_string_lossy();
    let name = full.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
    match name.strip_prefix(".claude-") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ if name == ".claude" => "main".to_string(),
        _ => name.trim_start_matches('.').to_string(),
    }
}

pub fn discover_config_dirs(home: &Path) -> Vec<ConfigDir> {
    let mut dirs = vec![];
    let default = home.join(".claude");
    if default.is_dir() {
        dirs.push(default);
    }
    if let Ok(rd) = fs::read_dir(home) {
        let mut extra: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(".claude-")) && p.is_dir()
            })
            .collect();
        extra.sort();
        dirs.extend(extra);
    }
    dirs.into_iter()
        .map(|path| {
            let account_uuid = json_str_cached(&account_file(home, &path), "/oauthAccount/accountUuid");
            ConfigDir { label: label_for_dir(&path), path, account_uuid }
        })
        .collect()
}

/// `<dir>/.claude.json`, except the default folder keeps its account file in the home folder.
pub fn account_file(home: &Path, dir: &Path) -> PathBuf {
    let own = dir.join(".claude.json");
    if own.is_file() || dir != home.join(".claude") { own } else { home.join(".claude.json") }
}

pub(crate) fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

/// File (mtime, size); a change in either means the file must be read again.
fn file_key(p: &Path) -> Option<(u64, u64)> {
    let m = fs::metadata(p).ok()?;
    Some((mtime_ms(p).unwrap_or(0), m.len()))
}

type StrCache = HashMap<(PathBuf, &'static str), ((u64, u64), Option<String>)>;
static JSON_STRS: LazyLock<Mutex<StrCache>> = LazyLock::new(Mutex::default);

/// The string at `pointer` in a JSON file, parsed again only when the file's (mtime, size)
/// changed. `.claude.json` is hundreds of KB and agent files number in the hundreds, and both
/// are read on every rescan.
// shortcut: entries for deleted files stay until the app quits; prune if folders churn a lot.
pub(crate) fn json_str_cached(p: &Path, pointer: &'static str) -> Option<String> {
    let key = file_key(p)?;
    let id = (p.to_path_buf(), pointer);
    if let Some((k, v)) = JSON_STRS.lock().unwrap().get(&id) {
        if *k == key {
            return v.clone();
        }
    }
    let v = read_json(p).and_then(|v| v.pointer(pointer)?.as_str().map(str::to_string));
    JSON_STRS.lock().unwrap().insert(id, (key, v.clone()));
    v
}

/// Account label for a Paseo provider, using `~/.paseo/config.json`.
/// `claude` is the default folder (main); others need `extends: claude` + `CLAUDE_CONFIG_DIR`.
pub fn provider_account(base: &str, paseo_config: Option<&Value>, home: &Path) -> Option<String> {
    if base == "claude" {
        return Some(label_for_dir(&home.join(".claude")));
    }
    let p = paseo_config?.pointer(&format!("/agents/providers/{base}"))?;
    if p.get("extends").and_then(|x| x.as_str()) != Some("claude") {
        return None;
    }
    let dir = p.pointer("/env/CLAUDE_CONFIG_DIR")?.as_str()?;
    Some(label_for_dir(&crate::config::expand_tilde_in(dir, home)))
}

/// Label for a provider seen on a remote host, where we cannot read its config.
pub fn remote_provider_account(base: &str, paseo_config: Option<&Value>, home: &Path) -> Option<String> {
    provider_account(base, paseo_config, home).or_else(|| base.strip_prefix("claude-").map(str::to_string))
}

/// `~/.paseo/agents/**/<agentId>.json` -> Claude session id.
pub fn paseo_session_links(agents_dir: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut stack = vec![agents_dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "json") {
                let Some(id) = p.file_stem().and_then(|s| s.to_str()) else { continue };
                if let Some(sid) = json_str_cached(&p, "/persistence/sessionId") {
                    out.insert(id.to_string(), sid);
                }
            }
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Registered {
    pub label: String,
    pub pid: u32,
    pub status: String,
    pub cwd: String,
    pub updated_at: Option<u64>,
}

/// Clue files (sessions/, history.jsonl) only identify an account when no other config
/// folder resolves to the same real path.
fn unique_paths(dirs: &[ConfigDir], rel: &str) -> Vec<(String, PathBuf)> {
    let mut count: HashMap<PathBuf, usize> = HashMap::new();
    let items: Vec<(String, PathBuf)> = dirs
        .iter()
        .filter_map(|d| Some((d.label.clone(), fs::canonicalize(d.path.join(rel)).ok()?)))
        .collect();
    for (_, p) in &items {
        *count.entry(p.clone()).or_default() += 1;
    }
    items.into_iter().filter(|(_, p)| count[p] == 1).collect()
}

pub fn registered_sessions(dirs: &[ConfigDir]) -> HashMap<String, Registered> {
    let mut out = HashMap::new();
    for (label, sdir) in unique_paths(dirs, "sessions") {
        let Ok(rd) = fs::read_dir(&sdir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            // `<pid>.json` only; `<pid>.<hash>.key` files are never opened.
            let stem_is_pid = p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.chars().all(|c| c.is_ascii_digit()));
            if !(stem_is_pid && p.extension().is_some_and(|x| x == "json")) {
                continue;
            }
            let Some(v) = read_json(&p) else { continue };
            let Some(sid) = v.get("sessionId").and_then(|x| x.as_str()) else { continue };
            out.insert(
                sid.to_string(),
                Registered {
                    label: label.clone(),
                    pid: v.get("pid").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                    status: v.get("status").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    cwd: v.get("cwd").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    updated_at: v.get("updatedAt").and_then(|x| x.as_u64()),
                },
            );
        }
    }
    out
}

/// session id -> label, from each folder's own `history.jsonl`. Cached on (mtime, size).
#[derive(Default)]
pub struct HistoryCache {
    files: HashMap<PathBuf, ((u64, u64), HashSet<String>)>,
}

impl HistoryCache {
    pub fn lookup(&mut self, dirs: &[ConfigDir]) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for (label, path) in unique_paths(dirs, "history.jsonl") {
            let Ok(meta) = fs::metadata(&path) else { continue };
            let key = (mtime_ms(&path).unwrap_or(0), meta.len());
            let entry = self.files.entry(path.clone()).or_insert(((u64::MAX, 0), HashSet::new()));
            if entry.0 != key {
                let ids = fs::read_to_string(&path)
                    .unwrap_or_default()
                    .lines()
                    .filter_map(|l| serde_json::from_str::<Value>(l).ok()?.get("sessionId")?.as_str().map(str::to_string))
                    .collect();
                *entry = (key, ids);
            }
            for id in &entry.1 {
                out.entry(id.clone()).or_insert_with(|| label.clone());
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TranscriptInfo {
    pub cwd: Option<String>,
    pub model: Option<String>,
    pub task: Option<String>,
    pub account_uuid: Option<String>,
    /// `claude --agent <name>` writes `{"type":"agent-setting","agentSetting":"<name>"}`.
    pub agent: Option<String>,
}

fn read_range(p: &Path, from_end: bool, max: u64) -> String {
    let Ok(mut f) = fs::File::open(p) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = if from_end { len.saturating_sub(max) } else { 0 };
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = vec![];
    let _ = f.take(max).read_to_end(&mut buf);
    let s = String::from_utf8_lossy(&buf).into_owned();
    // Drop the partial first line when starting mid-file.
    if start > 0 { s.split_once('\n').map(|x| x.1.to_string()).unwrap_or_default() } else { s }
}

fn task_from_assistant(msg: &Value) -> Option<String> {
    let content = msg.get("content")?.as_array()?;
    let first_line = |s: &str| s.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string);
    let line = content.iter().rev().find_map(|c| match c.get("type")?.as_str()? {
        "tool_use" => {
            let name = c.get("name")?.as_str()?;
            let input = c.get("input");
            let detail = ["description", "command", "file_path", "pattern", "prompt"]
                .iter()
                .find_map(|k| input?.get(*k)?.as_str().and_then(first_line));
            Some(match detail {
                Some(d) => format!("{name}: {d}"),
                None => name.to_string(),
            })
        }
        "text" => c.get("text")?.as_str().and_then(first_line),
        _ => None,
    })?;
    Some(truncate(&redact(&line, &[]), 140))
}

pub fn read_transcript(p: &Path) -> TranscriptInfo {
    let info = read_transcript_with(p, 256 * 1024);
    if info.model.is_some() && info.task.is_some() {
        return info;
    }
    // Large tool output or attachments can push the last assistant line further back.
    read_transcript_with(p, 4 * 1024 * 1024)
}

fn read_transcript_with(p: &Path, tail_bytes: u64) -> TranscriptInfo {
    let mut info = TranscriptInfo::default();
    let head = read_range(p, false, 64 * 1024);
    let tail = read_range(p, true, tail_bytes);
    for text in [&head, &tail] {
        for line in text.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            if info.account_uuid.is_none() && v.get("type").and_then(|x| x.as_str()) == Some("session-owner") {
                info.account_uuid = v.get("accountUuid").and_then(|x| x.as_str()).map(str::to_string);
            }
            if info.agent.is_none() && v.get("type").and_then(|x| x.as_str()) == Some("agent-setting") {
                info.agent = v.get("agentSetting").and_then(|x| x.as_str()).map(str::to_string);
            }
            if let Some(c) = v.get("cwd").and_then(|x| x.as_str()) {
                info.cwd = Some(c.to_string());
            }
        }
    }
    for line in tail.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v.get("type").and_then(|x| x.as_str()) != Some("assistant") {
            continue;
        }
        let Some(msg) = v.get("message") else { continue };
        if info.model.is_none() {
            info.model = msg.get("model").and_then(|x| x.as_str()).filter(|m| !m.starts_with('<')).map(str::to_string);
        }
        if info.task.is_none() {
            info.task = task_from_assistant(msg);
        }
        if info.model.is_some() && info.task.is_some() {
            break;
        }
    }
    info
}

pub fn read_subagents(session_dir: &Path, now: u64) -> Vec<Subagent> {
    let Ok(rd) = fs::read_dir(session_dir.join("subagents")) else { return vec![] };
    let mut out: Vec<Subagent> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|jsonl| {
            let stem = jsonl.file_stem()?.to_str()?.to_string();
            let meta = read_json(&jsonl.with_extension("meta.json")).unwrap_or(Value::Null);
            let s = |k: &str| meta.get(k).and_then(|x| x.as_str()).map(str::to_string);
            let updated_at = mtime_ms(&jsonl);
            let finished = meta.get("finished").and_then(|x| x.as_bool()) == Some(true);
            let recent = updated_at.is_some_and(|t| now.saturating_sub(t) < SUBAGENT_ACTIVE_MS);
            Some(Subagent {
                id: stem.strip_prefix("agent-").unwrap_or(&stem).to_string(),
                kind: s("agentType"),
                description: s("description").map(|d| truncate(&d, 140)),
                model: s("model"),
                status: if !finished && recent { Status::Working } else { Status::Done },
                updated_at,
                crew: None,
            })
        })
        .collect();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    out
}

pub fn map_local_status(raw: &str, alive: bool) -> Status {
    if !alive {
        return Status::Done;
    }
    let r = raw.to_ascii_lowercase();
    match r.as_str() {
        "busy" => Status::Working,
        "idle" | "shell" => Status::Idle,
        _ if r.contains("wait") || r.contains("permission") || r.contains("approv") => Status::Waiting,
        _ if r.contains("error") => Status::Error,
        _ => Status::Unknown,
    }
}

/// Signal 0 checks a pid without starting a process: ESRCH = gone, EPERM = someone else's.
#[cfg(unix)]
pub fn alive_pids(pids: &[u32]) -> HashSet<u32> {
    let alive = |pid: u32| {
        let Ok(p) = libc::pid_t::try_from(pid) else { return false };
        // 0 and negatives address process groups, never one process.
        p > 0 && (unsafe { libc::kill(p, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
    };
    pids.iter().copied().filter(|&p| alive(p)).collect()
}

#[cfg(windows)]
pub fn alive_pids(pids: &[u32]) -> HashSet<u32> {
    use std::os::windows::process::CommandExt;
    let want: HashSet<u32> = pids.iter().copied().collect();
    std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.split(',').nth(1)?.trim_matches('"').parse().ok())
                .filter(|p| want.contains(p))
                .collect()
        })
        .unwrap_or_default()
}

/// Real `projects` roots, each read once even when several config folders link to it.
pub fn project_roots(dirs: &[ConfigDir]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    dirs.iter()
        .filter_map(|d| fs::canonicalize(d.path.join("projects")).ok())
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

pub struct LocalInput<'a> {
    pub dirs: &'a [ConfigDir],
    pub registered: &'a HashMap<String, Registered>,
    pub history: &'a HashMap<String, String>,
    pub alive: &'a HashSet<u32>,
    pub hidden_prefixes: &'a [PathBuf],
    pub now: u64,
}

/// Account by the documented order: sessions/ -> history.jsonl -> session-owner -> unknown.
pub fn resolve_account(sid: &str, owner_uuid: Option<&str>, inp: &LocalInput) -> Option<String> {
    if let Some(r) = inp.registered.get(sid) {
        return Some(r.label.clone());
    }
    if let Some(l) = inp.history.get(sid) {
        return Some(l.clone());
    }
    let uuid = owner_uuid?;
    inp.dirs.iter().find(|d| d.account_uuid.as_deref() == Some(uuid)).map(|d| d.label.clone())
}

/// Every session that is registered (running) or whose transcript changed in the last 24 h.
/// Keyed by Claude session id, so a shared `projects` folder yields one entry per session.
/// Parsed transcripts keyed by path, reused while (mtime, size) stays the same.
pub type TranscriptCache = HashMap<PathBuf, ((u64, u64), TranscriptInfo)>;

fn cached_transcript(cache: &mut TranscriptCache, f: &Path, mtime: Option<u64>) -> TranscriptInfo {
    let key = (mtime.unwrap_or(0), fs::metadata(f).map(|m| m.len()).unwrap_or(0));
    match cache.get(f) {
        Some((k, info)) if *k == key => info.clone(),
        _ => {
            let info = read_transcript(f);
            cache.insert(f.to_path_buf(), (key, info.clone()));
            info
        }
    }
}

pub fn collect_sessions(inp: &LocalInput, cache: &mut TranscriptCache) -> HashMap<String, Session> {
    let mut out = HashMap::new();
    for root in project_roots(inp.dirs) {
        let Ok(rd) = fs::read_dir(&root) else { continue };
        for proj in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let Ok(files) = fs::read_dir(&proj) else { continue };
            for f in files.flatten().map(|e| e.path()) {
                if f.extension().is_none_or(|x| x != "jsonl") {
                    continue;
                }
                let Some(sid) = f.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
                let mtime = mtime_ms(&f);
                let reg = inp.registered.get(&sid);
                let alive = reg.is_some_and(|r| inp.alive.contains(&r.pid));
                let recent = mtime.is_some_and(|t| inp.now.saturating_sub(t) < RECENT_MS);
                if !alive && !recent {
                    continue;
                }
                let t = cached_transcript(cache, &f, mtime);
                let cwd = reg.map(|r| r.cwd.clone()).filter(|c| !c.is_empty()).or(t.cwd.clone()).unwrap_or_default();
                if inp.hidden_prefixes.iter().any(|h| Path::new(&cwd).starts_with(h)) {
                    continue;
                }
                let raw = reg.map(|r| r.status.clone()).unwrap_or_else(|| "ended".into());
                let updated_at = [mtime, reg.and_then(|r| r.updated_at)].into_iter().flatten().max();
                out.insert(
                    sid.clone(),
                    Session {
                        key: sid.clone(),
                        source: Source::Local,
                        agent_id: None,
                        session_id: Some(sid.clone()),
                        name: None,
                        cwd,
                        account: resolve_account(&sid, t.account_uuid.as_deref(), inp),
                        provider: None,
                        status: map_local_status(&raw, alive),
                        status_raw: raw,
                        task: t.task,
                        model: t.model,
                        updated_at,
                        archived: false,
                        pending_permissions: 0,
                        subagents: read_subagents(&proj.join(&sid), inp.now),
                        crew: t.agent,
                        parent: None,
                    },
                );
            }
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::config::now_ms;

    pub struct TempDir(pub PathBuf);
    impl TempDir {
        pub fn new(tag: &str) -> Self {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("roster-test-{tag}-{}-{n}", std::process::id()));
            fs::create_dir_all(&p).unwrap();
            TempDir(fs::canonicalize(&p).unwrap())
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    /// Fake home: main (~/.claude) and work (~/.claude-work) sharing `projects` by symlink.
    #[cfg(unix)]
    fn fixture() -> TempDir {
        let t = TempDir::new("local");
        let h = &t.0;
        write(&h.join(".claude.json"), r#"{"oauthAccount":{"accountUuid":"uuid-main"}}"#);
        write(&h.join(".claude-work/.claude.json"), r#"{"oauthAccount":{"accountUuid":"uuid-work"}}"#);
        let proj = h.join(".claude/projects/-fake-proj");
        let line = |sid: &str, owner: &str| {
            format!(
                "{{\"type\":\"session-owner\",\"accountUuid\":\"{owner}\",\"sessionId\":\"{sid}\"}}\n\
                 {{\"type\":\"user\",\"cwd\":\"/fake/proj\",\"sessionId\":\"{sid}\",\"message\":{{\"role\":\"user\",\"content\":\"made up\"}}}}\n\
                 {{\"type\":\"assistant\",\"cwd\":\"/fake/proj\",\"message\":{{\"model\":\"claude-fake-1\",\"content\":[{{\"type\":\"text\",\"text\":\"fake reply\"}},{{\"type\":\"tool_use\",\"name\":\"Bash\",\"input\":{{\"command\":\"echo hi\"}}}}]}}}}\n"
            )
        };
        write(&proj.join("s-reg.jsonl"), &line("s-reg", "uuid-main"));
        write(&proj.join("s-hist.jsonl"), &line("s-hist", "uuid-main"));
        write(&proj.join("s-owner.jsonl"), &line("s-owner", "uuid-work"));
        write(&proj.join("s-none.jsonl"), &line("s-none", "uuid-other"));
        write(&proj.join("s-reg/subagents/agent-a1.jsonl"), "{}\n");
        write(&proj.join("s-reg/subagents/agent-a1.meta.json"), r#"{"agentType":"Explore","description":"fake look","finished":true}"#);
        write(&proj.join("s-reg/subagents/agent-a2.jsonl"), "{}\n");
        write(&proj.join("s-reg/subagents/agent-a2.meta.json"), r#"{"agentType":"general-purpose","model":"haiku"}"#);
        write(&h.join(".claude-work/sessions/4242.json"), r#"{"pid":4242,"sessionId":"s-reg","cwd":"/fake/proj","status":"busy","updatedAt":1}"#);
        write(&h.join(".claude-work/sessions/4242.deadbeef.key"), "not read");
        write(&h.join(".claude-work/history.jsonl"), "{\"sessionId\":\"s-hist\",\"display\":\"x\"}\nbroken line\n");
        std::os::unix::fs::symlink(h.join(".claude/projects"), h.join(".claude-work/projects")).unwrap();
        t
    }

    #[cfg(unix)]
    #[test]
    fn accounts_and_dedup_over_symlinked_projects() {
        let t = fixture();
        let h = &t.0;
        let dirs = discover_config_dirs(h);
        assert_eq!(dirs.iter().map(|d| d.label.as_str()).collect::<Vec<_>>(), ["main", "work"]);
        assert_eq!(dirs[0].account_uuid.as_deref(), Some("uuid-main"));
        assert_eq!(project_roots(&dirs).len(), 1, "symlinked projects read once");

        let registered = registered_sessions(&dirs);
        let history = HistoryCache::default().lookup(&dirs);
        let alive: HashSet<u32> = [4242].into();
        let inp = LocalInput { dirs: &dirs, registered: &registered, history: &history, alive: &alive, hidden_prefixes: &[], now: now_ms() };
        let s = collect_sessions(&inp, &mut TranscriptCache::new());
        assert_eq!(s.len(), 4, "no duplicates from the shared folder");
        assert_eq!(s["s-reg"].account.as_deref(), Some("work"), "sessions/ wins over owner uuid");
        assert_eq!(s["s-hist"].account.as_deref(), Some("work"), "history.jsonl wins over owner uuid");
        assert_eq!(s["s-owner"].account.as_deref(), Some("work"), "session-owner uuid");
        assert_eq!(s["s-none"].account, None, "계정 불명");
        assert_eq!(s["s-reg"].status, Status::Working);
        assert_eq!(s["s-hist"].status, Status::Done);
        assert_eq!(s["s-reg"].model.as_deref(), Some("claude-fake-1"));
        assert_eq!(s["s-reg"].task.as_deref(), Some("Bash: echo hi"));
        assert_eq!(s["s-reg"].cwd, "/fake/proj");
        let subs = &s["s-reg"].subagents;
        assert_eq!(subs.len(), 2);
        let a1 = subs.iter().find(|x| x.id == "a1").unwrap();
        let a2 = subs.iter().find(|x| x.id == "a2").unwrap();
        assert_eq!((a1.status, a2.status), (Status::Done, Status::Working));
        assert_eq!(a2.model.as_deref(), Some("haiku"));
    }

    #[cfg(unix)]
    #[test]
    fn hidden_and_stale_sessions_are_skipped() {
        let t = fixture();
        let dirs = discover_config_dirs(&t.0);
        let reg = HashMap::new();
        let hist = HashMap::new();
        let alive = HashSet::new();
        let hidden = [PathBuf::from("/fake")];
        let inp = LocalInput { dirs: &dirs, registered: &reg, history: &hist, alive: &alive, hidden_prefixes: &hidden, now: now_ms() };
        assert!(collect_sessions(&inp, &mut TranscriptCache::new()).is_empty());
        let inp = LocalInput { hidden_prefixes: &[], now: now_ms() + RECENT_MS * 2, ..inp };
        assert!(collect_sessions(&inp, &mut TranscriptCache::new()).is_empty(), "older than 24 h and not running");
    }

    #[test]
    fn shared_clue_files_do_not_decide_accounts() {
        let t = TempDir::new("shared");
        let h = &t.0;
        write(&h.join(".claude/history.jsonl"), "{\"sessionId\":\"x\"}\n");
        fs::create_dir_all(h.join(".claude-work")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(h.join(".claude/history.jsonl"), h.join(".claude-work/history.jsonl")).unwrap();
        let dirs = discover_config_dirs(h);
        let got = HistoryCache::default().lookup(&dirs);
        #[cfg(unix)]
        assert!(got.is_empty());
        #[cfg(not(unix))]
        assert_eq!(got.get("x").map(String::as_str), Some("main"));
    }

    #[test]
    fn provider_mapping() {
        let home = Path::new("/h");
        let cfg: Value = serde_json::from_str(
            r#"{"agents":{"providers":{"claude-work":{"extends":"claude","env":{"CLAUDE_CONFIG_DIR":"~/.claude-work"}},"oddball":{"extends":"codex"}}}}"#,
        )
        .unwrap();
        assert_eq!(provider_account("claude", Some(&cfg), home).as_deref(), Some("main"));
        assert_eq!(provider_account("claude-work", Some(&cfg), home).as_deref(), Some("work"));
        assert_eq!(provider_account("oddball", Some(&cfg), home), None);
        assert_eq!(provider_account("claude-x", None, home), None);
        assert_eq!(remote_provider_account("claude-x", None, home).as_deref(), Some("x"));
        assert_eq!(label_for_dir(Path::new("/h/.claude")), "main");
        assert_eq!(label_for_dir(Path::new("C:\\Users\\U\\.claude-work")), "work");
        assert_eq!(label_for_dir(Path::new("C:\\Users\\U\\.claude\\")), "main");
    }

    #[test]
    fn agent_setting_names_the_agent() {
        let t = TempDir::new("agent");
        let f = t.0.join("s.jsonl");
        write(&f, "{\"type\":\"agent-setting\",\"agentSetting\":\"fake-crew\",\"sessionId\":\"s\"}\n{\"type\":\"user\",\"cwd\":\"/fake\"}\n");
        assert_eq!(read_transcript(&f).agent.as_deref(), Some("fake-crew"));
        write(&f, "{\"type\":\"user\",\"cwd\":\"/fake\"}\n");
        assert_eq!(read_transcript(&f).agent, None);
    }

    #[test]
    fn session_links_from_paseo_agents() {
        let t = TempDir::new("links");
        write(&t.0.join("a/b/agent-1.json"), r#"{"persistence":{"sessionId":"sess-1"}}"#);
        write(&t.0.join("agent-2.json"), r#"{"persistence":{}}"#);
        write(&t.0.join("bad.json"), "{");
        let l = paseo_session_links(&t.0);
        assert_eq!(l.len(), 1);
        assert_eq!(l["agent-1"], "sess-1");
    }

    #[test]
    fn local_status_mapping() {
        assert_eq!(map_local_status("busy", true), Status::Working);
        assert_eq!(map_local_status("idle", true), Status::Idle);
        assert_eq!(map_local_status("waiting_for_permission", true), Status::Waiting);
        assert_eq!(map_local_status("busy", false), Status::Done);
    }

    #[cfg(unix)]
    #[test]
    fn own_pid_is_alive() {
        let me = std::process::id();
        let alive = alive_pids(&[me, 999_999, 0, u32::MAX]);
        assert_eq!(alive, HashSet::from([me]));
        // pid 1 belongs to root: kill(1, 0) fails with EPERM but the process exists.
        assert!(alive_pids(&[1]).contains(&1));
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(!alive_pids(&[pid]).contains(&pid), "reaped child is gone");
    }

    #[test]
    fn cached_json_rereads_only_after_a_change() {
        let t = TempDir::new("jsoncache");
        let p = t.0.join("a.json");
        write(&p, r#"{"persistence":{"sessionId":"s1"}}"#);
        assert_eq!(json_str_cached(&p, "/persistence/sessionId").as_deref(), Some("s1"));
        // Same size and mtime: served from the cache, so the new value is not seen.
        let mtime = fs::metadata(&p).unwrap().modified().unwrap();
        write(&p, r#"{"persistence":{"sessionId":"s2"}}"#);
        fs::File::options().write(true).open(&p).unwrap().set_modified(mtime).unwrap();
        assert_eq!(json_str_cached(&p, "/persistence/sessionId").as_deref(), Some("s1"));
        write(&p, r#"{"persistence":{"sessionId":"s-longer"}}"#);
        assert_eq!(json_str_cached(&p, "/persistence/sessionId").as_deref(), Some("s-longer"));
        assert_eq!(json_str_cached(&t.0.join("missing.json"), "/x"), None);
    }
}
