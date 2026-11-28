use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const IDENTIFIER: &str = "dev.gsw226.roster";

/// Same folder Tauri's `app_data_dir()` resolves to, computed without a running app
/// so the `statusline` subcommand writes where the app reads.
/// `ROSTER_DATA_DIR` overrides it for tests.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("ROSTER_DATA_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_dir()
        .unwrap_or_else(|| home().join(".local/share"))
        .join(IDENTIFIER)
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn expand_tilde(p: &str) -> PathBuf {
    expand_tilde_in(p, &home())
}

pub fn expand_tilde_in(p: &str, home: &Path) -> PathBuf {
    if p == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        return home.join(rest);
    }
    PathBuf::from(p)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn mtime_ms(p: &Path) -> Option<u64> {
    let m = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(m.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// (year, month, day) from days since 1970-01-01 (Howard Hinnant's civil_from_days).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// UTC stamp for backup file names, e.g. `20261128-031500Z`.
pub fn utc_stamp(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (y, mo, d) = civil_from_days(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!("{y:04}{mo:02}{d:02}-{:02}{:02}{:02}Z", s / 3600, s % 3600 / 60, s % 60)
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fff…](Z|±HH:MM)`: Paseo emits `Z`, usage-cache `+00:00`.
pub fn parse_iso_ms(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (n(0..4)?, n(5..7)? as u32, n(8..10)? as u32);
    let (h, mi, se) = (n(11..13)?, n(14..16)?, n(17..19)?);
    let rest = &s[19..];
    let tz_at = rest.find(['Z', '+', '-'])?;
    let frac = rest[..tz_at].strip_prefix('.').unwrap_or("");
    if !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ms_part = if frac.is_empty() { 0 } else { format!("{:0<3}", &frac[..frac.len().min(3)]).parse::<i64>().ok()? };
    let tz = &rest[tz_at..];
    let offset_secs = match tz {
        "Z" => 0,
        _ if tz.len() == 6 && tz.as_bytes()[3] == b':' => {
            let sign = if tz.starts_with('-') { -1 } else { 1 };
            sign * (tz[1..3].parse::<i64>().ok()? * 3600 + tz[4..6].parse::<i64>().ok()? * 60)
        }
        _ => return None,
    };
    let secs = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se - offset_secs;
    u64::try_from(secs * 1000 + ms_part).ok()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct HostConfig {
    pub id: String,
    pub label: String,
    /// Literal endpoint such as `127.0.0.1:6767`. Never a secret.
    pub host: Option<String>,
    /// Path to a file holding the pairing URL. Only the path is stored, never the value.
    pub host_file: Option<String>,
    /// The host whose `~/.claude*` and `~/.paseo/agents` are on this machine.
    pub local: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        HostConfig { id: String::new(), label: String::new(), host: None, host_file: None, local: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NotifyConfig {
    pub waiting: bool,
    pub done: bool,
    pub error: bool,
    pub limit: bool,
    pub limit_percent: f64,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        NotifyConfig { waiting: true, done: true, error: true, limit: true, limit_percent: 80.0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub paseo_bin: String,
    pub hosts: Vec<HostConfig>,
    pub notify: NotifyConfig,
    pub sync: SyncConfig,
    /// Show running sessions beside the MacBook notch (macOS with a notch screen only).
    pub notch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncConfig {
    pub enabled: bool,
    /// Local clone of the sync repository.
    pub repo: String,
}

impl Default for SyncConfig {
    fn default() -> Self {
        SyncConfig { enabled: true, repo: "~/Documents/GitHub/roster-sync".into() }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig { paseo_bin: default_paseo_bin(), hosts: default_hosts(), notify: NotifyConfig::default(), sync: SyncConfig::default(), notch: true }
    }
}

/// This machine first, at the local daemon; the other machine through its pairing-URL file.
/// The local host id names this machine's sync file (`hosts/<id>.md`).
fn default_hosts() -> Vec<HostConfig> {
    let local = |id: &str, label: &str| HostConfig { id: id.into(), label: label.into(), host: Some("127.0.0.1:6767".into()), local: true, ..Default::default() };
    let remote = |id: &str, label: &str| HostConfig { id: id.into(), label: label.into(), host_file: Some(format!("~/.paseo/{id}-offer-url")), ..Default::default() };
    if cfg!(windows) {
        vec![local("windows", "Windows"), remote("mac", "Mac")]
    } else {
        vec![local("mac", "Mac"), remote("windows", "Windows")]
    }
}

#[cfg(target_os = "macos")]
fn default_paseo_bin() -> String {
    "/Applications/Paseo.app/Contents/Resources/bin/paseo".into()
}

/// The CLI bundled with the Paseo desktop app (per-user install). `paseo` on PATH is a `.cmd`
/// shim that `Command` cannot find by name, and the npm one can lag behind the daemon.
#[cfg(windows)]
fn default_paseo_bin() -> String {
    dirs::data_local_dir()
        .unwrap_or_else(|| home().join("AppData").join("Local"))
        .join(r"Programs\Paseo\resources\bin\paseo.cmd")
        .to_string_lossy()
        .into_owned()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn default_paseo_bin() -> String {
    "paseo".into()
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load() -> AppConfig {
    std::fs::read(config_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(cfg: &AppConfig) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    write_atomic(&config_path(), &serde_json::to_vec_pretty(cfg)?)
}

/// Write via a sibling temp file and rename, so readers never see a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_roundtrip() {
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_ms("2026-11-27T16:36:02.058Z"), Some(1_795_797_362_058));
        assert_eq!(parse_iso_ms("2026-11-27T16:36:02.5Z"), Some(1_795_797_362_500));
        assert_eq!(parse_iso_ms("2026-11-27T16:36:02.058211+00:00"), Some(1_795_797_362_058));
        assert_eq!(parse_iso_ms("2026-11-28T01:36:02+09:00"), Some(1_795_797_362_000));
        assert_eq!(parse_iso_ms("2026-11-27T16:36:02"), None);
        assert_eq!(parse_iso_ms("not a date"), None);
        assert_eq!(utc_stamp(1_795_797_362_058), "20261127-163602Z");
    }

    #[test]
    fn tilde_handles_both_separators() {
        let h = Path::new("/h");
        assert_eq!(expand_tilde_in("~/.paseo/x", h), PathBuf::from("/h/.paseo/x"));
        assert_eq!(expand_tilde_in("~\\.paseo\\x", h), Path::new("/h").join(".paseo\\x"));
        assert_eq!(expand_tilde_in("C:\\Users\\U\\x", h), PathBuf::from("C:\\Users\\U\\x"));
    }

    #[test]
    fn config_tolerates_partial_file() {
        let c: AppConfig = serde_json::from_str(r#"{"notify":{"done":false}}"#).unwrap();
        assert!(!c.notify.done && c.notify.waiting);
        assert_eq!(c.notify.limit_percent, 80.0);
        assert_eq!(c.hosts.len(), 2);
        assert!(c.sync.enabled && c.sync.repo.ends_with("roster-sync"));
        assert!(c.notch);
        let off: AppConfig = serde_json::from_str(r#"{"notch":false}"#).unwrap();
        assert!(!off.notch);
    }

    #[test]
    fn default_hosts_put_this_machine_local() {
        let hosts = AppConfig::default().hosts;
        let (local, other) = if cfg!(windows) { ("windows", "mac") } else { ("mac", "windows") };
        assert_eq!(hosts.iter().filter(|h| h.local).count(), 1);
        assert_eq!((hosts[0].id.as_str(), hosts[0].local, hosts[0].host.as_deref()), (local, true, Some("127.0.0.1:6767")));
        assert_eq!((hosts[1].id.as_str(), hosts[1].local, hosts[1].host.as_deref()), (other, false, None));
        assert_eq!(hosts[1].host_file.as_deref(), Some(format!("~/.paseo/{other}-offer-url").as_str()));
    }
}
