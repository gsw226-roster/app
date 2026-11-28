use crate::config::{expand_tilde, home, now_ms, parse_iso_ms, AppConfig, HostConfig};
use crate::crew;
use crate::local::{self, ConfigDir, HistoryCache, LocalInput};
use crate::model::{Account, Host, Session, Snapshot, Source, Usage};
use crate::paseo::{self, Endpoint, Inspect, PaseoCmd};
use crate::statusline;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const LIST_INTERVAL: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
const LS_TIMEOUT: Duration = Duration::from_secs(12);
const DETAIL_TIMEOUT: Duration = Duration::from_secs(10);
const DETAIL_PARALLEL: usize = 4;
const SETTLED_REFRESH_MS: u64 = 60_000;
/// A remote call takes about 2 s, so settled remote agents are refreshed less often.
const SETTLED_REFRESH_REMOTE_MS: u64 = 300_000;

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

#[derive(Clone)]
struct Detail {
    status_raw: String,
    fetched_at: u64,
    inspect: Option<Inspect>,
    task: Option<String>,
}

/// Running agents every poll; others when their status changes or at most once per `SETTLED_REFRESH`.
/// Paseo 0.18 reports finished agents as `idle`, so "not closed" alone would refetch everything.
fn needs_detail(prev: Option<&Detail>, status: &str, now: u64, settled_ms: u64) -> bool {
    match prev {
        None => true,
        Some(d) => status == "running" || d.status_raw != status || now.saturating_sub(d.fetched_at) >= settled_ms,
    }
}

/// State kept between polls of one host.
#[derive(Default)]
pub struct HostPoller {
    details: HashMap<String, Detail>,
    pub failures: u32,
}

impl HostPoller {
    pub fn next_delay(&self) -> Duration {
        if self.failures == 0 {
            LIST_INTERVAL
        } else {
            (LIST_INTERVAL * 2u32.saturating_pow(self.failures.min(4))).min(MAX_BACKOFF)
        }
    }

    /// `publish` receives the list as soon as `ls` returns, before the slower per-agent details.
    pub fn poll(&mut self, cfg: &HostConfig, bin: &str, mut publish: impl FnMut(Host)) -> Host {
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
        let settled = if cfg.local { SETTLED_REFRESH_MS } else { SETTLED_REFRESH_REMOTE_MS };
        let need: Vec<&paseo::LsItem> =
            items.iter().filter(|i| needs_detail(self.details.get(&i.id), &i.status, now, settled)).collect();
        let secrets: Vec<&str> = if ep.secret { vec![ep.host.as_str()] } else { vec![] };
        for chunk in need.chunks(DETAIL_PARALLEL) {
            let fetched: Vec<_> = std::thread::scope(|s| {
                let hs: Vec<_> = chunk
                    .iter()
                    .map(|i| {
                        let (ep, secrets) = (&ep, &secrets);
                        s.spawn(move || {
                            let inspect = paseo::run(bin, ep, &PaseoCmd::Inspect(i.id.clone()), DETAIL_TIMEOUT)
                                .ok()
                                .and_then(|o| paseo::parse_inspect(&o.stdout));
                            let task = paseo::run(bin, ep, &PaseoCmd::Logs(i.id.clone()), DETAIL_TIMEOUT)
                                .ok()
                                .and_then(|o| paseo::current_task(&o.stdout))
                                .map(|t| paseo::redact(&t, secrets));
                            (*i, inspect, task)
                        })
                    })
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok()).collect()
            });
            for (i, inspect, task) in fetched {
                // Keep the previous values when this fetch failed, so a slow host does not blank fields.
                let prev = self.details.remove(&i.id);
                let d = Detail {
                    status_raw: i.status.clone(),
                    fetched_at: now,
                    inspect: inspect.or(prev.as_ref().and_then(|p| p.inspect.clone())),
                    task: task.or(prev.and_then(|p| p.task)),
                };
                self.details.insert(i.id.clone(), d);
            }
        }
        let live: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        self.details.retain(|id, _| live.contains(id.as_str()));
        host.sessions = self.sessions(cfg, &items);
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

/// Local-machine state reused across assemblies.
#[derive(Default)]
pub struct LocalState {
    history: HistoryCache,
    transcripts: local::TranscriptCache,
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

pub fn assemble(mut hosts: Vec<Host>, local: &mut LocalState, home: &Path) -> Snapshot {
    let dirs = local::discover_config_dirs(home);
    let sessions = local.local_sessions(&dirs);
    let links = local::paseo_session_links(&home.join(".paseo/agents"));
    if let Some(h) = hosts.iter_mut().find(|h| h.local) {
        merge_local(h, sessions, &links);
    }
    tag_crew(&mut hosts, crew::is_member);
    Snapshot { hosts, accounts: accounts(&dirs), taken_at: now_ms(), synced: vec![], crew: crew::members(home) }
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
        let hs: Vec<_> = cfg.hosts.iter().map(|h| s.spawn(|| HostPoller::default().poll(h, &cfg.paseo_bin, |_| {}))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    assemble(hosts, &mut LocalState::default(), &home())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Status, Subagent};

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
        let h = p.poll(&cfg, "/nonexistent/paseo", |_| {});
        assert!(!h.connected);
        assert_eq!(h.error.as_deref(), Some("연결 파일이 없습니다"));
        assert_eq!(p.failures, 1);
        assert!(p.next_delay() > LIST_INTERVAL);
    }

    #[test]
    fn unreachable_binary_marks_only_that_host() {
        let cfg = HostConfig { id: "mac".into(), label: "Mac".into(), host: Some("127.0.0.1:1".into()), local: true, ..Default::default() };
        let h = HostPoller::default().poll(&cfg, "/nonexistent/paseo", |_| {});
        assert!(!h.connected && h.error.is_some());
    }

    #[test]
    fn detail_refresh_rule() {
        let d = |st: &str, at| Detail { status_raw: st.into(), fetched_at: at, inspect: None, task: None };
        let m = SETTLED_REFRESH_MS;
        assert!(needs_detail(None, "idle", 0, m));
        assert!(needs_detail(Some(&d("running", 100)), "running", 101, m));
        assert!(!needs_detail(Some(&d("idle", 100)), "idle", 101, m));
        assert!(needs_detail(Some(&d("running", 100)), "idle", 101, m), "status changed");
        assert!(needs_detail(Some(&d("closed", 100)), "closed", 100 + m, m));
        assert!(!needs_detail(Some(&d("closed", 100)), "closed", 100 + m, SETTLED_REFRESH_REMOTE_MS));
    }

    #[test]
    fn newest_usage_wins() {
        let u = |t| Usage { five_hour: None, seven_day: None, updated_at: t, source: String::new() };
        assert_eq!(newest_usage(Some(u(1)), Some(u(2))).unwrap().updated_at, 2);
        assert_eq!(newest_usage(None, Some(u(3))).unwrap().updated_at, 3);
        assert!(newest_usage(None, None).is_none());
    }
}
