use crate::config::{expand_tilde, home, now_ms, parse_iso_ms, AppConfig, HostConfig};
use crate::crew;
use crate::local::{self, ConfigDir, HistoryCache, LocalInput};
use crate::model::{Account, Host, Session, Snapshot, Source, Status, Usage};
use crate::paseo::{self, Endpoint, Inspect, PaseoCmd};
use crate::statusline;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Every `paseo` call starts an Electron process (about 0.3 s of CPU), so polls slow down
/// while the window is hidden: 15 s while an agent works or waits, else 60 s.
pub const LIST_INTERVAL: Duration = Duration::from_secs(5);
const LIST_HIDDEN_BUSY: Duration = Duration::from_secs(15);
const LIST_HIDDEN_IDLE: Duration = Duration::from_secs(60);
const MAX_BACKOFF: Duration = Duration::from_secs(300);
/// The task line of a running agent (`logs`) is cosmetic, so it is refreshed less often.
const TASK_REFRESH_MS: u64 = 15_000;
const TASK_REFRESH_HIDDEN_MS: u64 = 60_000;
/// Local folders are rescanned this often; Paseo results are merged as soon as they arrive.
const LOCAL_RESCAN_MS: u64 = 5_000;
const LOCAL_RESCAN_HIDDEN_MS: u64 = 15_000;
const LS_TIMEOUT: Duration = Duration::from_secs(12);
const DETAIL_TIMEOUT: Duration = Duration::from_secs(10);
const DETAIL_PARALLEL: usize = 4;

/// A wake-up counter: `wait` sleeps until the timeout or a `notify` after `seen`.
#[derive(Default)]
pub struct Signal {
    count: Mutex<u64>,
    cv: Condvar,
}

impl Signal {
    pub fn notify(&self) {
        *self.count.lock().unwrap() += 1;
        self.cv.notify_all();
    }

    pub fn seen(&self) -> u64 {
        *self.count.lock().unwrap()
    }

    /// Returns the generation to pass next time.
    pub fn wait(&self, seen: u64, d: Duration) -> u64 {
        let g = self.count.lock().unwrap();
        *self.cv.wait_timeout_while(g, d, |g| *g == seen).unwrap().0
    }
}

/// Main window visibility, shared by the pollers. `shown` wakes the Paseo pollers when the
/// window appears; `dirty` wakes the assembler when a host result or the window changes.
#[derive(Default)]
pub struct Activity {
    visible: AtomicBool,
    pub shown: Signal,
    pub dirty: Signal,
}

impl Activity {
    pub fn new(visible: bool) -> Self {
        Activity { visible: AtomicBool::new(visible), ..Default::default() }
    }

    pub fn visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    pub fn set_visible(&self, v: bool) {
        if self.visible.swap(v, Ordering::Relaxed) != v && v {
            self.shown.notify();
            self.dirty.notify();
        }
    }
}

pub fn list_interval(visible: bool, busy: bool) -> Duration {
    match (visible, busy) {
        (true, _) => LIST_INTERVAL,
        (false, true) => LIST_HIDDEN_BUSY,
        (false, false) => LIST_HIDDEN_IDLE,
    }
}

pub fn endpoint(h: &HostConfig) -> Result<Endpoint, String> {
    if let Some(host) = h.host.as_ref().filter(|s| !s.trim().is_empty()) {
        return Ok(Endpoint { host: host.trim().to_string(), secret: false });
    }
    let path = h.host_file.as_ref().ok_or("연결 정보가 없습니다")?;
    let value = std::fs::read_to_string(expand_tilde(path)).map_err(|_| "연결 파일이 없습니다".to_string())?;
    let value = value.trim();
    if value.is_empty() {
        return Err("연결 파일이 비어 있습니다".into());
    }
    Ok(Endpoint { host: value.to_string(), secret: true })
}

/// What `ls` said when the details were fetched: (status, updatedAt, archivedAt).
type Stamp = (String, Option<String>, Option<String>);

fn stamp(i: &paseo::LsItem) -> Stamp {
    (i.status.clone(), i.updated_at.clone(), i.archived_at.clone())
}

#[derive(Clone)]
struct Detail {
    stamp: Stamp,
    task_at: u64,
    inspect: Option<Inspect>,
    task: Option<String>,
}

/// `inspect` (pending permissions, so waiting alerts) every poll while running; settled agents
/// only when `ls` shows a change. Paseo 0.18 reports finished agents as `idle`, so "not closed"
/// alone would refetch everything.
fn needs_inspect(prev: Option<&Detail>, i: &paseo::LsItem) -> bool {
    prev.is_none_or(|d| i.status == "running" || d.stamp != stamp(i))
}

/// `logs` (the task line) on a status change, else at most every `task_ms` while running.
fn needs_logs(prev: Option<&Detail>, i: &paseo::LsItem, now: u64, task_ms: u64) -> bool {
    prev.is_none_or(|d| {
        if i.status == "running" { d.stamp.0 != i.status || now.saturating_sub(d.task_at) >= task_ms } else { d.stamp != stamp(i) }
    })
}

/// State kept between polls of one host.
#[derive(Default)]
pub struct HostPoller {
    details: HashMap<String, Detail>,
    pub failures: u32,
    /// Some agent was working or waiting at the last poll.
    busy: bool,
}

impl HostPoller {
    pub fn next_delay(&self, visible: bool) -> Duration {
        if self.failures == 0 {
            list_interval(visible, self.busy)
        } else {
            (LIST_INTERVAL * 2u32.saturating_pow(self.failures.min(6))).min(MAX_BACKOFF)
        }
    }

    /// `publish` receives the list as soon as `ls` returns, before the slower per-agent details.
    pub fn poll(&mut self, cfg: &HostConfig, bin: &str, visible: bool, mut publish: impl FnMut(Host)) -> Host {
        let mut host = Host {
            id: cfg.id.clone(),
            label: cfg.label.clone(),
            connected: false,
            error: None,
            local: cfg.local,
            sessions: vec![],
        };
        let result = endpoint(cfg).and_then(|ep| {
            let out = paseo::run(bin, &ep, &PaseoCmd::Ls, LS_TIMEOUT)?;
            let items = paseo::parse_ls(&out.stdout)?;
            Ok((ep, items))
        });
        let (ep, items) = match result {
            Ok(x) => x,
            Err(e) => {
                self.failures += 1;
                host.error = Some(e);
                return host;
            }
        };
        self.failures = 0;
        host.connected = true;
        let items: Vec<_> = items.into_iter().filter(|i| paseo::is_claude(&i.provider)).collect();
        host.sessions = self.sessions(cfg, &items);
        publish(host.clone());

        let now = now_ms();
        let task_ms = if visible { TASK_REFRESH_MS } else { TASK_REFRESH_HIDDEN_MS };
        let need: Vec<(&paseo::LsItem, bool, bool)> = items
            .iter()
            .map(|i| {
                let d = self.details.get(&i.id);
                (i, needs_inspect(d, i), needs_logs(d, i, now, task_ms))
            })
            .filter(|(_, a, b)| *a || *b)
            .collect();
        let secrets: Vec<&str> = if ep.secret { vec![ep.host.as_str()] } else { vec![] };
        for chunk in need.chunks(DETAIL_PARALLEL) {
            let fetched: Vec<_> = std::thread::scope(|s| {
                let hs: Vec<_> = chunk
                    .iter()
                    .map(|&(i, want_inspect, want_logs)| {
                        let (ep, secrets) = (&ep, &secrets);
                        s.spawn(move || {
                            let inspect = want_inspect
                                .then(|| paseo::run(bin, ep, &PaseoCmd::Inspect(i.id.clone()), DETAIL_TIMEOUT).ok())
                                .flatten()
                                .and_then(|o| paseo::parse_inspect(&o.stdout));
                            let task = want_logs
                                .then(|| paseo::run(bin, ep, &PaseoCmd::Logs(i.id.clone()), DETAIL_TIMEOUT).ok())
                                .flatten()
                                .and_then(|o| paseo::current_task(&o.stdout))
                                .map(|t| paseo::redact(&t, secrets));
                            (i, want_logs, inspect, task)
                        })
                    })
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok()).collect()
            });
            for (i, fetched_logs, inspect, task) in fetched {
                // Keep the previous values when a fetch failed or was skipped, so fields never blank.
                let prev = self.details.remove(&i.id);
                let d = Detail {
                    stamp: stamp(i),
                    task_at: if fetched_logs { now } else { prev.as_ref().map_or(now, |p| p.task_at) },
                    inspect: inspect.or(prev.as_ref().and_then(|p| p.inspect.clone())),
                    task: task.or(prev.and_then(|p| p.task)),
                };
                self.details.insert(i.id.clone(), d);
            }
        }
        let live: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        self.details.retain(|id, _| live.contains(id.as_str()));
        host.sessions = self.sessions(cfg, &items);
        self.busy = host.sessions.iter().any(|s| matches!(s.status, Status::Working | Status::Waiting));
        host
    }

    fn sessions(&self, cfg: &HostConfig, items: &[paseo::LsItem]) -> Vec<Session> {
        let paseo_cfg = read_paseo_config();
        let home = home();
        items
            .iter()
            .map(|i| {
                let d = self.details.get(&i.id);
                let ins = d.and_then(|d| d.inspect.as_ref());
                let pending = ins.and_then(|x| x.pending_permissions.as_ref()).map_or(0, Vec::len);
                let base = paseo::provider_base(&i.provider);
                let account = if cfg.local {
                    local::provider_account(base, paseo_cfg.as_ref(), &home)
                } else {
                    local::remote_provider_account(base, paseo_cfg.as_ref(), &home)
                };
                let cwd = if cfg.local { expand_tilde(&i.cwd).display().to_string() } else { i.cwd.clone() };
                Session {
                    key: i.id.clone(),
                    source: Source::Paseo,
                    agent_id: Some(i.id.clone()),
                    session_id: None,
                    name: i.name.clone().filter(|n| !n.is_empty()),
                    cwd,
                    account,
                    provider: Some(base.to_string()),
                    status: paseo::map_status(&i.status, pending),
                    status_raw: i.status.clone(),
                    task: d.and_then(|d| d.task.clone()),
                    model: ins.and_then(|x| x.model.clone()).or_else(|| i.provider.split_once('/').map(|x| x.1.to_string())),
                    updated_at: ins.and_then(|x| x.updated_at.as_deref()).and_then(parse_iso_ms),
                    archived: ins.and_then(|x| x.archived).unwrap_or(false),
                    pending_permissions: pending,
                    subagents: vec![],
                    crew: i.label("crew"),
                    parent: i.parent(),
                }
            })
            .collect()
    }
}

fn read_paseo_config() -> Option<Value> {
    serde_json::from_slice(&std::fs::read(home().join(".paseo/config.json")).ok()?).ok()
}

pub fn newest_usage(a: Option<Usage>, b: Option<Usage>) -> Option<Usage> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a.updated_at >= b.updated_at { a } else { b }),
        (a, b) => a.or(b),
    }
}

/// One pass over the local folders, reused until the next rescan is due.
struct LocalScan {
    at: u64,
    dirs: Vec<ConfigDir>,
    sessions: HashMap<String, Session>,
    links: HashMap<String, String>,
    crew: Vec<crew::Member>,
}

/// Local-machine state reused across assemblies.
#[derive(Default)]
pub struct LocalState {
    history: HistoryCache,
    transcripts: local::TranscriptCache,
    last: Option<LocalScan>,
}

pub fn local_rescan_due(last_at: Option<u64>, now: u64, visible: bool) -> bool {
    let every = if visible { LOCAL_RESCAN_MS } else { LOCAL_RESCAN_HIDDEN_MS };
    last_at.is_none_or(|t| now.saturating_sub(t) >= every)
}

impl LocalState {
    pub fn local_sessions(&mut self, dirs: &[ConfigDir]) -> HashMap<String, Session> {
        let registered = local::registered_sessions(dirs);
        let pids: Vec<u32> = registered.values().map(|r| r.pid).filter(|p| *p > 0).collect();
        let alive = local::alive_pids(&pids);
        let history = self.history.lookup(dirs);
        let hidden: Vec<PathBuf> = vec![home().join(".aside")];
        let inp = LocalInput { dirs, registered: &registered, history: &history, alive: &alive, hidden_prefixes: &hidden, now: now_ms() };
        // ponytail: cache holds every transcript read since launch (one entry per recent session), no eviction.
        local::collect_sessions(&inp, &mut self.transcripts)
    }
}

/// Joins Paseo agents on the local host with local Claude sessions via `persistence.sessionId`.
/// A linked local session is folded into its agent (subagents, missing model/task) and not listed twice.
pub fn merge_local(host: &mut Host, mut local: HashMap<String, Session>, links: &HashMap<String, String>) {
    let mut used = HashSet::new();
    for s in host.sessions.iter_mut() {
        let Some(sid) = s.agent_id.as_ref().and_then(|a| links.get(a)) else { continue };
        s.session_id = Some(sid.clone());
        if let Some(l) = local.get(sid) {
            s.subagents = l.subagents.clone();
            if s.model.is_none() {
                s.model = l.model.clone();
            }
            if s.task.is_none() {
                s.task = l.task.clone();
            }
            if s.crew.is_none() {
                s.crew = l.crew.clone();
            }
            used.insert(sid.clone());
        }
    }
    local.retain(|sid, _| !used.contains(sid));
    let mut rest: Vec<Session> = local.into_values().collect();
    rest.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    host.sessions.extend(rest);
}

pub fn accounts(dirs: &[ConfigDir]) -> Vec<Account> {
    dirs.iter()
        .map(|d| Account {
            label: d.label.clone(),
            config_dir: d.path.display().to_string(),
            usage: newest_usage(statusline::read_usage(&d.label), statusline::read_usage_cache(&d.path)),
        })
        .collect()
}

/// Merges the hosts with the local folders, which are rescanned only when due (`force` = now).
pub fn assemble(mut hosts: Vec<Host>, local: &mut LocalState, home: &Path, visible: bool, force: bool) -> Snapshot {
    let now = now_ms();
    if force || local_rescan_due(local.last.as_ref().map(|l| l.at), now, visible) {
        let dirs = local::discover_config_dirs(home);
        let sessions = local.local_sessions(&dirs);
        let links = local::paseo_session_links(&home.join(".paseo/agents"));
        local.last = Some(LocalScan { at: now, dirs, sessions, links, crew: crew::members(home) });
    }
    let scan = local.last.as_ref().expect("scanned above");
    if let Some(h) = hosts.iter_mut().find(|h| h.local) {
        merge_local(h, scan.sessions.clone(), &scan.links);
    }
    tag_crew(&mut hosts, crew::is_member);
    Snapshot { hosts, accounts: accounts(&scan.dirs), taken_at: now, synced: vec![], crew: scan.crew.clone() }
}

/// Same content apart from `taken_at`, so an unchanged snapshot is not pushed to the windows.
pub fn same_content(a: &Snapshot, b: &Snapshot) -> bool {
    let Snapshot { hosts, accounts, taken_at: _, synced, crew } = a;
    *hosts == b.hosts && *accounts == b.accounts && *synced == b.synced && *crew == b.crew
}

/// Time until the next local rescan, for the assembler's sleep.
pub fn until_rescan(local: &LocalState, visible: bool) -> Duration {
    let every = if visible { LOCAL_RESCAN_MS } else { LOCAL_RESCAN_HIDDEN_MS };
    let since = local.last.as_ref().map_or(every, |l| now_ms().saturating_sub(l.at));
    Duration::from_millis(every.saturating_sub(since).max(100))
}

/// Keeps `crew` only for ids that are crew members, and marks subagents whose type is one.
pub fn tag_crew(hosts: &mut [Host], is_member: impl Fn(&str) -> bool) {
    for s in hosts.iter_mut().flat_map(|h| h.sessions.iter_mut()) {
        s.crew = s.crew.take().filter(|c| is_member(c));
        for sub in s.subagents.iter_mut() {
            sub.crew = sub.kind.clone().filter(|k| is_member(k));
        }
    }
}

/// One full synchronous pass, for `roster dump`.
pub fn collect_once(cfg: &AppConfig) -> Snapshot {
    let hosts: Vec<Host> = std::thread::scope(|s| {
        let hs: Vec<_> = cfg.hosts.iter().map(|h| s.spawn(|| HostPoller::default().poll(h, &cfg.paseo_bin, true, |_| {}))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    assemble(hosts, &mut LocalState::default(), &home(), true, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Subagent;

    fn s(key: &str, source: Source) -> Session {
        Session {
            key: key.into(),
            source,
            agent_id: (source == Source::Paseo).then(|| key.to_string()),
            session_id: (source == Source::Local).then(|| key.to_string()),
            name: None,
            cwd: "/fake".into(),
            account: Some("work".into()),
            provider: None,
            status: Status::Working,
            status_raw: String::new(),
            task: None,
            model: None,
            updated_at: None,
            archived: false,
            pending_permissions: 0,
            subagents: vec![],
            crew: None,
            parent: None,
        }
    }

    #[test]
    fn merges_linked_local_session_into_agent() {
        let mut host = Host { id: "mac".into(), label: "Mac".into(), connected: true, error: None, local: true, sessions: vec![s("agent-1", Source::Paseo)] };
        let mut linked = s("sess-1", Source::Local);
        linked.model = Some("claude-fake".into());
        linked.subagents = vec![Subagent { id: "x".into(), kind: None, description: None, model: None, status: Status::Done, updated_at: None, crew: None }];
        let local: HashMap<_, _> = [("sess-1".to_string(), linked), ("sess-2".to_string(), s("sess-2", Source::Local))].into();
        let links: HashMap<_, _> = [("agent-1".to_string(), "sess-1".to_string())].into();
        merge_local(&mut host, local, &links);
        assert_eq!(host.sessions.len(), 2, "linked session not listed twice");
        let a = &host.sessions[0];
        assert_eq!(a.session_id.as_deref(), Some("sess-1"));
        assert_eq!(a.model.as_deref(), Some("claude-fake"));
        assert_eq!(a.subagents.len(), 1);
        assert_eq!(host.sessions[1].key, "sess-2");
    }

    #[test]
    fn tags_only_crew_members() {
        let sub = |kind: &str| Subagent { id: kind.into(), kind: Some(kind.into()), description: None, model: None, status: Status::Done, updated_at: None, crew: None };
        let mut a = s("agent-1", Source::Paseo);
        a.crew = Some("frontend".into());
        a.subagents = vec![sub("tester"), sub("Explore")];
        let mut b = s("sess-2", Source::Local);
        b.crew = Some("humanize-monolith".into());
        let mut hosts = vec![Host { id: "mac".into(), label: "Mac".into(), connected: true, error: None, local: true, sessions: vec![a, b] }];
        tag_crew(&mut hosts, |id| ["frontend", "tester"].contains(&id));
        let ss = &hosts[0].sessions;
        assert_eq!(ss[0].crew.as_deref(), Some("frontend"));
        assert_eq!(ss[0].subagents.iter().map(|x| x.crew.as_deref()).collect::<Vec<_>>(), [Some("tester"), None]);
        assert_eq!(ss[1].crew, None, "an agent that is not crew");
    }

    #[test]
    fn linked_local_session_brings_its_crew() {
        let mut host = Host { id: "mac".into(), label: "Mac".into(), connected: true, error: None, local: true, sessions: vec![s("agent-1", Source::Paseo)] };
        let mut linked = s("sess-1", Source::Local);
        linked.crew = Some("tester".into());
        merge_local(&mut host, [("sess-1".to_string(), linked)].into(), &[("agent-1".to_string(), "sess-1".to_string())].into());
        assert_eq!(host.sessions[0].crew.as_deref(), Some("tester"));
    }

    #[test]
    fn missing_connection_file_is_disconnected_not_a_crash() {
        let cfg = HostConfig { id: "windows".into(), label: "Windows".into(), host_file: Some("/nonexistent/roster/offer".into()), ..Default::default() };
        let mut p = HostPoller::default();
        let h = p.poll(&cfg, "/nonexistent/paseo", true, |_| {});
        assert!(!h.connected);
        assert_eq!(h.error.as_deref(), Some("연결 파일이 없습니다"));
        assert_eq!(p.failures, 1);
        assert!(p.next_delay(true) > LIST_INTERVAL);
    }

    #[test]
    fn unreachable_binary_marks_only_that_host() {
        let cfg = HostConfig { id: "mac".into(), label: "Mac".into(), host: Some("127.0.0.1:1".into()), local: true, ..Default::default() };
        let h = HostPoller::default().poll(&cfg, "/nonexistent/paseo", true, |_| {});
        assert!(!h.connected && h.error.is_some());
    }

    fn item(status: &str, updated: &str) -> paseo::LsItem {
        paseo::LsItem {
            id: "a".into(),
            name: None,
            provider: "claude".into(),
            status: status.into(),
            cwd: String::new(),
            labels: None,
            updated_at: Some(updated.into()),
            archived_at: None,
        }
    }

    #[test]
    fn detail_refresh_rule() {
        let d = |i: &paseo::LsItem, task_at| Detail { stamp: stamp(i), task_at, inspect: None, task: None };
        let (idle, run) = (item("idle", "t1"), item("running", "t1"));
        assert!(needs_inspect(None, &idle) && needs_logs(None, &idle, 0, TASK_REFRESH_MS));
        // Settled: nothing until ls shows a change, however long it has been.
        assert!(!needs_inspect(Some(&d(&idle, 0)), &idle));
        assert!(!needs_logs(Some(&d(&idle, 0)), &idle, 10 * 3600 * 1000, TASK_REFRESH_MS));
        assert!(needs_inspect(Some(&d(&idle, 0)), &item("idle", "t2")), "updatedAt moved");
        assert!(needs_logs(Some(&d(&idle, 0)), &item("idle", "t2"), 1, TASK_REFRESH_MS));
        let archived = paseo::LsItem { archived_at: Some("t3".into()), ..idle.clone() };
        assert!(needs_inspect(Some(&d(&idle, 0)), &archived), "archived");
        assert!(needs_inspect(Some(&d(&run, 0)), &idle) && needs_logs(Some(&d(&run, 0)), &idle, 1, TASK_REFRESH_MS), "finished");
        // Running: inspect every poll (pending permissions), logs only every task_ms.
        assert!(needs_inspect(Some(&d(&run, 0)), &item("running", "t9")));
        assert!(!needs_logs(Some(&d(&run, 1000)), &item("running", "t9"), 1000 + TASK_REFRESH_MS - 1, TASK_REFRESH_MS));
        assert!(needs_logs(Some(&d(&run, 1000)), &run, 1000 + TASK_REFRESH_MS, TASK_REFRESH_MS));
        assert!(!needs_logs(Some(&d(&run, 1000)), &run, 1000 + TASK_REFRESH_MS, TASK_REFRESH_HIDDEN_MS));
        assert!(needs_logs(Some(&d(&idle, 1000)), &run, 1001, TASK_REFRESH_HIDDEN_MS), "started running");
    }

    /// Fake `paseo` (made-up agents): one running, one closed; `pending` file = a permission wait.
    #[cfg(unix)]
    #[test]
    fn hidden_poll_catches_a_permission_wait_without_refetching_settled_agents() {
        use std::os::unix::fs::PermissionsExt;
        let t = crate::local::tests::TempDir::new("fakepaseo");
        let (log, pending, bin) = (t.0.join("calls"), t.0.join("pending"), t.0.join("paseo"));
        let script = r#"#!/bin/sh
echo "$1 $2" >> 'LOG'
case "$1" in
  ls) echo '[{"id":"run1","provider":"claude","status":"running","cwd":"/fake","updatedAt":"t1"},{"id":"old1","provider":"claude","status":"closed","cwd":"/fake","updatedAt":"t0"}]' ;;
  inspect) if [ "$2" = run1 ] && [ -e 'PENDING' ]; then echo '{"PendingPermissions":[{}]}'; else echo '{}'; fi ;;
  logs) echo '{"items":[]}' ;;
esac
"#;
        std::fs::write(&bin, script.replace("LOG", &log.display().to_string()).replace("PENDING", &pending.display().to_string())).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cfg = HostConfig { id: "mac".into(), label: "Mac".into(), host: Some("127.0.0.1:1".into()), local: true, ..Default::default() };
        let calls = || {
            let mut v: Vec<String> = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
            std::fs::remove_file(&log).ok();
            v.sort();
            v
        };
        let status = |h: &Host, id: &str| h.sessions.iter().find(|s| s.key == id).unwrap().status;
        let mut p = HostPoller::default();
        let bin = bin.to_str().unwrap();

        let h = p.poll(&cfg, bin, false, |_| {});
        assert_eq!((status(&h, "run1"), status(&h, "old1")), (Status::Working, Status::Done));
        assert_eq!(calls(), ["inspect old1", "inspect run1", "logs old1", "logs run1", "ls -a"]);
        assert_eq!(p.next_delay(false), Duration::from_secs(15), "hidden with a working agent");

        std::fs::write(&pending, "").unwrap();
        let h = p.poll(&cfg, bin, false, |_| {});
        assert_eq!(status(&h, "run1"), Status::Waiting, "seen on the next hidden poll");
        assert_eq!(calls(), ["inspect run1", "ls -a"], "no logs yet, closed agent untouched");
    }

    #[test]
    fn intervals_follow_window_and_activity() {
        assert_eq!(list_interval(true, false), Duration::from_secs(5));
        assert_eq!(list_interval(true, true), Duration::from_secs(5));
        assert_eq!(list_interval(false, true), Duration::from_secs(15));
        assert_eq!(list_interval(false, false), Duration::from_secs(60));
        let mut p = HostPoller { busy: true, ..Default::default() };
        assert_eq!(p.next_delay(false), Duration::from_secs(15));
        let backoff: Vec<u64> = (1..=8).map(|f| {
            p.failures = f;
            p.next_delay(true).as_secs()
        }).collect();
        assert_eq!(backoff, [10, 20, 40, 80, 160, 300, 300, 300]);
        assert!(local_rescan_due(None, 0, false));
        assert!(!local_rescan_due(Some(1000), 1000 + LOCAL_RESCAN_MS - 1, true));
        assert!(local_rescan_due(Some(1000), 1000 + LOCAL_RESCAN_MS, true));
        assert!(!local_rescan_due(Some(1000), 1000 + LOCAL_RESCAN_MS, false));
        assert!(local_rescan_due(Some(1000), 1000 + LOCAL_RESCAN_HIDDEN_MS, false));
    }

    #[test]
    fn showing_the_window_wakes_sleepers() {
        let a = std::sync::Arc::new(Activity::new(false));
        let seen = a.shown.seen();
        let b = a.clone();
        let t = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            b.shown.wait(seen, Duration::from_secs(30));
            start.elapsed()
        });
        std::thread::sleep(Duration::from_millis(50));
        a.set_visible(false);
        a.set_visible(true);
        assert!(t.join().unwrap() < Duration::from_secs(5));
        assert!(a.visible());
        let g = a.shown.seen();
        a.set_visible(true);
        assert_eq!(a.shown.seen(), g, "already visible: no wake");
        assert_eq!(a.shown.wait(g, Duration::from_millis(10)), g, "times out");
    }

    #[test]
    fn same_content_ignores_taken_at() {
        let host = |status| Host {
            id: "mac".into(),
            label: "Mac".into(),
            connected: true,
            error: None,
            local: true,
            sessions: vec![Session { status, ..s("a", Source::Paseo) }],
        };
        let a = Snapshot { hosts: vec![host(Status::Working)], taken_at: 1, ..Default::default() };
        let b = Snapshot { taken_at: 2, ..a.clone() };
        assert!(same_content(&a, &b));
        let c = Snapshot { hosts: vec![host(Status::Waiting)], ..b.clone() };
        assert!(!same_content(&a, &c));
    }

    #[test]
    fn newest_usage_wins() {
        let u = |t| Usage { five_hour: None, seven_day: None, updated_at: t, source: String::new() };
        assert_eq!(newest_usage(Some(u(1)), Some(u(2))).unwrap().updated_at, 2);
        assert_eq!(newest_usage(None, Some(u(3))).unwrap().updated_at, 3);
        assert!(newest_usage(None, None).is_none());
    }
}
