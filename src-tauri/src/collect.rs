use crate::config::{expand_tilde, home, now_ms, parse_iso_ms, AppConfig, HostConfig};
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
    inspect: Option<Inspect>,
    task: Option<String>,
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

    pub fn poll(&mut self, cfg: &HostConfig, bin: &str) -> Host {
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

        // Details for agents that are not closed, or whose status changed since last fetch.
        let need: Vec<String> = items
            .iter()
            .filter(|i| i.status != "closed" || self.details.get(&i.id).is_none_or(|d| d.status_raw != i.status))
            .map(|i| i.id.clone())
            .collect();
        for chunk in need.chunks(DETAIL_PARALLEL) {
            let fetched: Vec<(String, Detail)> = std::thread::scope(|s| {
                let hs: Vec<_> = chunk
                    .iter()
                    .map(|id| {
                        let ep = ep.clone();
                        s.spawn(move || {
                            let inspect = paseo::run(bin, &ep, &PaseoCmd::Inspect(id.clone()), DETAIL_TIMEOUT)
                                .ok()
                                .and_then(|o| paseo::parse_inspect(&o.stdout));
                            let task = paseo::run(bin, &ep, &PaseoCmd::Logs(id.clone()), DETAIL_TIMEOUT)
                                .ok()
                                .and_then(|o| paseo::current_task(&o.stdout))
                                .map(|t| paseo::redact(&t, &if ep.secret { vec![ep.host.as_str()] } else { vec![] }));
                            (id.clone(), inspect, task)
                        })
                    })
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok()).map(|(id, inspect, task)| (id, inspect, task)).collect::<Vec<_>>()
            })
            .into_iter()
            .map(|(id, inspect, task)| {
                let status_raw = items.iter().find(|i| i.id == id).map(|i| i.status.clone()).unwrap_or_default();
                (id, Detail { status_raw, inspect, task })
            })
            .collect();
            for (id, d) in fetched {
                // Keep the previous detail when this fetch failed, so a slow host does not blank fields.
                let prev = self.details.get(&id).cloned();
                let d = Detail {
                    inspect: d.inspect.or(prev.as_ref().and_then(|p| p.inspect.clone())),
                    task: d.task.or(prev.and_then(|p| p.task)),
                    status_raw: d.status_raw,
                };
                self.details.insert(id, d);
            }
        }
        let live: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        self.details.retain(|id, _| live.contains(id.as_str()));

        let paseo_cfg = read_paseo_config();
        let home = home();
        host.sessions = items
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
                }
            })
            .collect();
        host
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
}

impl LocalState {
    pub fn local_sessions(&mut self, dirs: &[ConfigDir]) -> HashMap<String, Session> {
        let registered = local::registered_sessions(dirs);
        let pids: Vec<u32> = registered.values().map(|r| r.pid).filter(|p| *p > 0).collect();
        let alive = local::alive_pids(&pids);
        let history = self.history.lookup(dirs);
        let hidden: Vec<PathBuf> = vec![home().join(".aside")];
        local::collect_sessions(&LocalInput {
            dirs,
            registered: &registered,
            history: &history,
            alive: &alive,
            hidden_prefixes: &hidden,
            now: now_ms(),
        })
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
    Snapshot { hosts, accounts: accounts(&dirs), taken_at: now_ms() }
}

/// One full synchronous pass, for `roster dump`.
pub fn collect_once(cfg: &AppConfig) -> Snapshot {
    let hosts: Vec<Host> = std::thread::scope(|s| {
        let hs: Vec<_> = cfg.hosts.iter().map(|h| s.spawn(|| HostPoller::default().poll(h, &cfg.paseo_bin))).collect();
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
        }
    }

    #[test]
    fn merges_linked_local_session_into_agent() {
        let mut host = Host { id: "mac".into(), label: "Mac".into(), connected: true, error: None, local: true, sessions: vec![s("agent-1", Source::Paseo)] };
        let mut linked = s("sess-1", Source::Local);
        linked.model = Some("claude-fake".into());
        linked.subagents = vec![Subagent { id: "x".into(), kind: None, description: None, model: None, status: Status::Done, updated_at: None }];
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
    fn missing_connection_file_is_disconnected_not_a_crash() {
        let cfg = HostConfig { id: "windows".into(), label: "Windows".into(), host_file: Some("/nonexistent/roster/offer".into()), ..Default::default() };
        let mut p = HostPoller::default();
        let h = p.poll(&cfg, "/nonexistent/paseo");
        assert!(!h.connected);
        assert_eq!(h.error.as_deref(), Some("연결 파일이 없습니다"));
        assert_eq!(p.failures, 1);
        assert!(p.next_delay() > LIST_INTERVAL);
    }

    #[test]
    fn unreachable_binary_marks_only_that_host() {
        let cfg = HostConfig { id: "mac".into(), label: "Mac".into(), host: Some("127.0.0.1:1".into()), local: true, ..Default::default() };
        let h = HostPoller::default().poll(&cfg, "/nonexistent/paseo");
        assert!(!h.connected && h.error.is_some());
    }

    #[test]
    fn newest_usage_wins() {
        let u = |t| Usage { five_hour: None, seven_day: None, updated_at: t, source: String::new() };
        assert_eq!(newest_usage(Some(u(1)), Some(u(2))).unwrap().updated_at, 2);
        assert_eq!(newest_usage(None, Some(u(3))).unwrap().updated_at, 3);
        assert!(newest_usage(None, None).is_none());
    }
}
