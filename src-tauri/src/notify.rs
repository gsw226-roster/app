//! Decides which notifications a new snapshot deserves. Pure, so it is unit tested;
//! `lib.rs` hands the result to the OS.
use crate::config::NotifyConfig;
use crate::model::{Snapshot, Status};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Waiting,
    Done,
    Error,
    Limit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub kind: Kind,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub struct Notifier {
    /// Last seen status per `host/session`. Missing hosts keep their entries, so a
    /// disconnect and reconnect does not look like a new transition.
    last: HashMap<String, Status>,
    /// `(account, window, resets_at)` already announced as near the limit.
    limits: HashSet<(String, &'static str, u64)>,
    primed: bool,
}

fn transition_kind(from: Status, to: Status) -> Option<Kind> {
    match (from, to) {
        (a, b) if a == b => None,
        (_, Status::Waiting) => Some(Kind::Waiting),
        (_, Status::Error) => Some(Kind::Error),
        (Status::Working | Status::Waiting, Status::Idle | Status::Done) => Some(Kind::Done),
        _ => None,
    }
}

fn enabled(cfg: &NotifyConfig, k: Kind) -> bool {
    match k {
        Kind::Waiting => cfg.waiting,
        Kind::Done => cfg.done,
        Kind::Error => cfg.error,
        Kind::Limit => cfg.limit,
    }
}

impl Notifier {
    /// The first snapshot only records state; otherwise every open session would notify at launch.
    pub fn update(&mut self, snap: &Snapshot, cfg: &NotifyConfig) -> Vec<Note> {
        let mut notes = vec![];
        for host in snap.hosts.iter().filter(|h| h.connected) {
            for s in &host.sessions {
                let key = format!("{}/{}", host.id, s.key);
                let prev = self.last.insert(key, s.status);
                let Some(prev) = prev else { continue };
                let Some(kind) = transition_kind(prev, s.status) else { continue };
                if !self.primed || !enabled(cfg, kind) {
                    continue;
                }
                let what = match kind {
                    Kind::Waiting => "입력이나 승인을 기다립니다",
                    Kind::Done => "작업을 마쳤습니다",
                    Kind::Error => "오류가 났습니다",
                    Kind::Limit => unreachable!(),
                };
                let folder = s.cwd.rsplit(['/', '\\']).find(|x| !x.is_empty()).unwrap_or(&s.cwd);
                let who = s.name.clone().unwrap_or_else(|| folder.to_string());
                notes.push(Note { kind, title: format!("{} · {}", host.label, who), body: what.to_string() });
            }
        }
        for acc in &snap.accounts {
            let Some(u) = &acc.usage else { continue };
            for (name, label, w) in [("five_hour", "5시간", &u.five_hour), ("seven_day", "주간", &u.seven_day)] {
                let Some(w) = w else { continue };
                if w.used_percentage < cfg.limit_percent {
                    continue;
                }
                let fresh = self.limits.insert((acc.label.clone(), name, w.resets_at.unwrap_or(0)));
                if fresh && self.primed && cfg.limit {
                    notes.push(Note {
                        kind: Kind::Limit,
                        title: format!("{} 계정 플랜 한도 임박", acc.label),
                        body: format!("{label} 사용량 {:.0}%", w.used_percentage),
                    });
                }
            }
        }
        self.primed = true;
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn session(key: &str, status: Status) -> Session {
        Session {
            key: key.into(),
            source: Source::Paseo,
            agent_id: Some(key.into()),
            session_id: None,
            name: Some("fake".into()),
            cwd: "/fake/proj".into(),
            account: Some("work".into()),
            provider: Some("claude-work".into()),
            status,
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

    fn snap(connected: bool, sessions: Vec<Session>, pct: f64) -> Snapshot {
        Snapshot {
            hosts: vec![Host { id: "mac".into(), label: "Mac".into(), connected, error: None, local: true, sessions }],
            accounts: vec![Account {
                label: "work".into(),
                config_dir: "/fake".into(),
                usage: Some(Usage {
                    five_hour: Some(Window { used_percentage: pct, resets_at: Some(1) }),
                    seven_day: None,
                    updated_at: 0,
                    source: "statusline".into(),
                }),
            }],
            taken_at: 0,
            synced: vec![],
            crew: vec![],
        }
    }

    #[test]
    fn each_transition_notifies_once() {
        let cfg = NotifyConfig::default();
        let mut n = Notifier::default();
        assert!(n.update(&snap(true, vec![session("a", Status::Working)], 10.0), &cfg).is_empty(), "first snapshot is silent");
        let k = |v: Vec<Note>| v.into_iter().map(|x| x.kind).collect::<Vec<_>>();
        assert_eq!(k(n.update(&snap(true, vec![session("a", Status::Waiting)], 10.0), &cfg)), [Kind::Waiting]);
        assert!(n.update(&snap(true, vec![session("a", Status::Waiting)], 10.0), &cfg).is_empty(), "same state repeats nothing");
        assert_eq!(k(n.update(&snap(true, vec![session("a", Status::Working)], 10.0), &cfg)), Vec::<Kind>::new());
        assert_eq!(k(n.update(&snap(true, vec![session("a", Status::Idle)], 10.0), &cfg)), [Kind::Done]);
        assert_eq!(k(n.update(&snap(true, vec![session("a", Status::Error)], 10.0), &cfg)), [Kind::Error]);
        assert_eq!(k(n.update(&snap(true, vec![session("a", Status::Error)], 85.0), &cfg)), [Kind::Limit]);
        assert!(n.update(&snap(true, vec![session("a", Status::Error)], 90.0), &cfg).is_empty(), "limit once per window");
    }

    #[test]
    fn reconnect_is_not_a_transition() {
        let cfg = NotifyConfig::default();
        let mut n = Notifier::default();
        n.update(&snap(true, vec![session("a", Status::Working)], 0.0), &cfg);
        assert!(n.update(&snap(false, vec![], 0.0), &cfg).is_empty());
        assert!(n.update(&snap(true, vec![session("a", Status::Working)], 0.0), &cfg).is_empty());
    }

    #[test]
    fn kinds_can_be_turned_off() {
        let cfg = NotifyConfig { done: false, limit: false, ..NotifyConfig::default() };
        let mut n = Notifier::default();
        n.update(&snap(true, vec![session("a", Status::Working)], 0.0), &cfg);
        assert!(n.update(&snap(true, vec![session("a", Status::Done)], 99.0), &cfg).is_empty());
        assert_eq!(n.update(&snap(true, vec![session("a", Status::Waiting)], 99.0), &cfg).len(), 1);
    }
}
