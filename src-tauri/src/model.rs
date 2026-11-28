use serde::{Deserialize, Serialize};

/// Normalized status. `raw` on the session keeps the source value for unknown cases.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Working,
    Waiting,
    Done,
    Idle,
    Error,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Paseo,
    Local,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Subagent {
    pub id: String,
    pub kind: Option<String>,
    pub description: Option<String>,
    pub model: Option<String>,
    pub status: Status,
    pub updated_at: Option<u64>,
    /// Crew member id when `kind` (the agent type) is one.
    pub crew: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// Stable key: Paseo agent id, or Claude session id for local-only sessions.
    pub key: String,
    pub source: Source,
    pub agent_id: Option<String>,
    pub session_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
    /// Account label (`main`, `work`, ...) or None for "계정 불명".
    pub account: Option<String>,
    pub provider: Option<String>,
    pub status: Status,
    pub status_raw: String,
    pub task: Option<String>,
    pub model: Option<String>,
    pub updated_at: Option<u64>,
    pub archived: bool,
    pub pending_permissions: usize,
    pub subagents: Vec<Subagent>,
    /// Crew member the session ran as: Paseo label `crew=<id>` or `claude --agent <id>`.
    pub crew: Option<String>,
    /// Paseo agent id of the agent that spawned this one. None for local and synced sessions.
    pub parent: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub id: String,
    pub label: String,
    pub connected: bool,
    /// Redacted error text when not connected.
    pub error: Option<String>,
    pub local: bool,
    pub sessions: Vec<Session>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub used_percentage: f64,
    /// Unix ms.
    pub resets_at: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    /// Unix ms of the observation.
    pub updated_at: u64,
    /// `statusline` or `usage-cache`.
    pub source: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub label: String,
    pub config_dir: String,
    pub usage: Option<Usage>,
}

/// Another host's sync file, as last pulled.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedHost {
    pub host_id: String,
    /// Unix ms the other host wrote its file.
    pub written_at: u64,
    pub accounts: Vec<Account>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub hosts: Vec<Host>,
    pub accounts: Vec<Account>,
    pub taken_at: u64,
    pub synced: Vec<SyncedHost>,
    pub crew: Vec<crate::crew::Member>,
}
