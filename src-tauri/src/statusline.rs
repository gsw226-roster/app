//! `roster statusline`: records plan usage that Claude passes to the status line command,
//! and swaps `statusLine.command` in `~/.claude/settings.json` (the one allowed outside write).
use crate::config::{data_dir, home, now_ms, parse_iso_ms, utc_stamp, write_atomic};
use crate::local::label_for_dir;
use crate::model::{Usage, Window};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

fn window(v: Option<&Value>, pct_key: &str) -> Option<Window> {
    let v = v?;
    let used_percentage = v.get(pct_key)?.as_f64()?;
    let resets_at = match v.get("resets_at") {
        Some(Value::Number(n)) => n.as_f64().map(|s| (s * 1000.0) as u64),
        Some(Value::String(s)) => parse_iso_ms(s),
        _ => None,
    };
    Some(Window { used_percentage, resets_at })
}

/// Parses the status line stdin JSON. None when there is no `rate_limits` window.
pub fn parse_input(input: &str, now: u64) -> Option<Usage> {
    let v: Value = serde_json::from_str(input).ok()?;
    let rl = v.get("rate_limits")?;
    let (five_hour, seven_day) = (window(rl.get("five_hour"), "used_percentage"), window(rl.get("seven_day"), "used_percentage"));
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    Some(Usage { five_hour, seven_day, updated_at: now, source: "statusline".into() })
}

/// `<configDir>/usage-cache.json`: percent 0-100, ISO resets, observed at file mtime. Fallback only.
pub fn read_usage_cache(config_dir: &Path) -> Option<Usage> {
    let p = config_dir.join("usage-cache.json");
    let v: Value = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
    let (five_hour, seven_day) = (window(v.get("five_hour"), "utilization"), window(v.get("seven_day"), "utilization"));
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    Some(Usage { five_hour, seven_day, updated_at: crate::config::mtime_ms(&p)?, source: "usage-cache".into() })
}

pub fn usage_path(label: &str) -> PathBuf {
    let safe: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    data_dir().join("usage").join(format!("{safe}.json"))
}

pub fn read_usage(label: &str) -> Option<Usage> {
    serde_json::from_slice(&std::fs::read(usage_path(label)).ok()?).ok()
}

fn current_label() -> String {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".claude"));
    label_for_dir(&dir)
}

/// Claude redraws the status line many times a minute; the same numbers are rewritten only
/// once this old, so `updatedAt` stays fresh without a write on every redraw.
const REWRITE_SAME_MS: u64 = 60_000;

/// Write `new` unless `old` already holds the same windows and is recent enough.
pub fn needs_write(old: Option<&Usage>, new: &Usage) -> bool {
    old.is_none_or(|o| {
        o.five_hour != new.five_hour || o.seven_day != new.seven_day || new.updated_at.saturating_sub(o.updated_at) >= REWRITE_SAME_MS
    })
}

/// The status line entry point. Never prints to stdout, never fails the caller.
pub fn record_from_stdin() {
    let mut input = String::new();
    let _ = std::io::stdin().take(4 * 1024 * 1024).read_to_string(&mut input);
    if let Some(u) = parse_input(&input, now_ms()) {
        let label = current_label();
        if !needs_write(read_usage(&label).as_ref(), &u) {
            return;
        }
        let p = usage_path(&label);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec(&u) {
            let _ = write_atomic(&p, &bytes);
        }
    }
}

// ---- settings.json swap ----

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SwapState {
    pub settings_path: String,
    pub backup_path: String,
    pub original_command: String,
    pub roster_command: String,
    pub swapped_at: u64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SwapStatus {
    pub settings_path: String,
    pub current_command: Option<String>,
    pub roster_command: String,
    pub swapped: bool,
    pub state: Option<SwapState>,
}

pub fn settings_path() -> PathBuf {
    home().join(".claude").join("settings.json")
}

fn state_path() -> PathBuf {
    data_dir().join("statusline-swap.json")
}

#[cfg(unix)]
pub fn command_for(exe: &Path) -> String {
    format!("'{}' statusline", exe.display().to_string().replace('\'', "'\\''"))
}

#[cfg(windows)]
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\" statusline", exe.display())
}

pub fn roster_command() -> String {
    std::env::current_exe().map(|p| command_for(&p)).unwrap_or_else(|_| "roster statusline".into())
}

fn command_of(v: &Value) -> Option<&str> {
    v.pointer("/statusLine/command")?.as_str()
}

/// Replaces only the JSON string literal of `statusLine.command`, leaving every other byte as is.
/// Refuses when the literal is not found exactly once or the result changes anything else.
pub fn replace_command(raw: &str, new_cmd: &str) -> Result<String, String> {
    let mut v: Value = serde_json::from_str(raw).map_err(|_| "settings.json을 읽지 못했습니다".to_string())?;
    let old = command_of(&v).ok_or("statusLine.command가 없습니다")?.to_string();
    let old_lit = serde_json::to_string(&old).map_err(|e| e.to_string())?;
    let new_lit = serde_json::to_string(new_cmd).map_err(|e| e.to_string())?;
    if raw.matches(&old_lit).count() != 1 {
        return Err("statusLine.command 위치를 하나로 정할 수 없습니다".into());
    }
    let out = raw.replacen(&old_lit, &new_lit, 1);
    if let Some(c) = v.pointer_mut("/statusLine/command") {
        *c = Value::String(new_cmd.to_string());
    }
    let check: Value = serde_json::from_str(&out).map_err(|_| "바꾼 결과가 JSON이 아닙니다")?;
    if check != v {
        return Err("statusLine.command 밖이 바뀌어 중단했습니다".into());
    }
    Ok(out)
}

/// Writes only if the file still holds `expected`, keeping permissions.
pub(crate) fn write_if_unchanged(path: &Path, expected: &[u8], new: &[u8]) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let now = std::fs::read(path).map_err(|e| e.to_string())?;
    if now != expected {
        return Err(format!("그사이 {name}이 바뀌었습니다. 다시 시도해 주세요"));
    }
    let perms = std::fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    let tmp = path.with_file_name(format!(".{name}.roster-tmp-{}", std::process::id()));
    std::fs::write(&tmp, new).map_err(|e| e.to_string())?;
    let _ = std::fs::set_permissions(&tmp, perms);
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// `<file>.before-roster-<UTC stamp>` next to `real`, never overwriting, no more readable than it.
pub(crate) fn write_backup(real: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let backup = real.with_file_name(format!("{name}.before-roster-{}", utc_stamp(now_ms())));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
        .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
        .map_err(|e| format!("백업 실패: {e}"))?;
    if let Ok(m) = std::fs::metadata(real) {
        let _ = std::fs::set_permissions(&backup, m.permissions());
    }
    Ok(backup)
}

pub fn install_at(settings: &Path, new_cmd: &str) -> Result<SwapState, String> {
    let real = std::fs::canonicalize(settings).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&real).map_err(|e| e.to_string())?;
    let raw = String::from_utf8(bytes.clone()).map_err(|_| "settings.json이 UTF-8이 아닙니다")?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| "settings.json을 읽지 못했습니다")?;
    let original = command_of(&v).ok_or("statusLine.command가 없습니다")?.to_string();
    if original == new_cmd {
        return read_state().ok_or_else(|| "이미 바뀌어 있지만 백업 기록이 없습니다".to_string());
    }
    let out = replace_command(&raw, new_cmd)?;
    let backup = write_backup(&real, &bytes)?;
    write_if_unchanged(&real, &bytes, out.as_bytes())?;
    let state = SwapState {
        settings_path: real.display().to_string(),
        backup_path: backup.display().to_string(),
        original_command: original,
        roster_command: new_cmd.to_string(),
        swapped_at: now_ms(),
    };
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    write_atomic(&state_path(), &serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(state)
}

pub fn read_state() -> Option<SwapState> {
    serde_json::from_slice(&std::fs::read(state_path()).ok()?).ok()
}

/// Puts the original command back. Returns true when the file now equals the backup byte for byte.
pub fn restore() -> Result<bool, String> {
    let st = read_state().ok_or("되돌릴 기록이 없습니다")?;
    let path = PathBuf::from(&st.settings_path);
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let raw = String::from_utf8(bytes.clone()).map_err(|_| "settings.json이 UTF-8이 아닙니다")?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| "settings.json을 읽지 못했습니다")?;
    if command_of(&v) != Some(st.roster_command.as_str()) {
        return Err("상태줄이 roster 것이 아닙니다. 덮어쓰지 않았습니다".into());
    }
    let out = replace_command(&raw, &st.original_command)?;
    write_if_unchanged(&path, &bytes, out.as_bytes())?;
    let _ = std::fs::remove_file(state_path());
    Ok(std::fs::read(&st.backup_path).ok().as_deref() == Some(out.as_bytes()))
}

pub fn status() -> SwapStatus {
    let path = settings_path();
    let current = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| command_of(&v).map(str::to_string));
    let roster_command = roster_command();
    SwapStatus {
        settings_path: path.display().to_string(),
        swapped: current.as_deref() == Some(roster_command.as_str()),
        current_command: current,
        roster_command,
        state: read_state(),
    }
}

/// `roster statusline [--install | --restore]`. Exit code is always 0 for the plain form.
pub fn cli(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        None => {
            record_from_stdin();
            0
        }
        Some("--install") => match install_at(&settings_path(), &roster_command()) {
            Ok(s) => {
                eprintln!("상태줄을 바꿨습니다. 백업: {}", s.backup_path);
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Some("--restore") => match restore() {
            Ok(same) => {
                eprintln!("되돌렸습니다. 백업과 같음: {same}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        // Unknown flags from a future Claude must not break the status line.
        Some(_) => {
            record_from_stdin();
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::tests::TempDir;

    #[test]
    fn same_usage_is_not_rewritten_on_every_redraw() {
        let w = |p| Some(Window { used_percentage: p, resets_at: Some(1) });
        let u = |p, t| Usage { five_hour: w(p), seven_day: None, updated_at: t, source: "statusline".into() };
        assert!(needs_write(None, &u(10.0, 0)));
        assert!(!needs_write(Some(&u(10.0, 1000)), &u(10.0, 1000 + REWRITE_SAME_MS - 1)));
        assert!(needs_write(Some(&u(10.0, 1000)), &u(10.0, 1000 + REWRITE_SAME_MS)), "refresh updatedAt");
        assert!(needs_write(Some(&u(10.0, 1000)), &u(11.0, 1001)), "numbers changed");
    }

    const SAMPLE: &str = "{\n  \"permissions\": {\"allow\": [\"Bash(ls:*)\"]},\n  \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"fake-hook --x 'y'\"}]}]},\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"if [ -f '/fake/orca.sh' ]; then /bin/sh '/fake/orca.sh'; fi\"\n  },\n  \"theme\": \"dark\"\n}\n";

    #[test]
    fn parses_rate_limits() {
        let j = r#"{"model":{"id":"x"},"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1795800000},"seven_day":{"used_percentage":41,"resets_at":"2026-11-29T16:00:00Z"}}}"#;
        let u = parse_input(j, 7).unwrap();
        assert_eq!(u.five_hour, Some(Window { used_percentage: 23.5, resets_at: Some(1_795_800_000_000) }));
        assert_eq!(u.seven_day.unwrap().used_percentage, 41.0);
        assert_eq!(u.updated_at, 7);
        assert_eq!(parse_input("", 0), None);
        assert_eq!(parse_input("{oops", 0), None);
        assert_eq!(parse_input(r#"{"rate_limits":{}}"#, 0), None);
        assert_eq!(parse_input(r#"{"session_id":"s"}"#, 0), None);
    }

    #[test]
    fn replaces_only_the_command_literal() {
        let out = replace_command(SAMPLE, "'/Apps/roster' statusline").unwrap();
        let diff: Vec<_> = SAMPLE.lines().zip(out.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].1, "    \"command\": \"'/Apps/roster' statusline\"");
        assert_eq!(replace_command(&out, "if [ -f '/fake/orca.sh' ]; then /bin/sh '/fake/orca.sh'; fi").unwrap(), SAMPLE);
    }

    #[test]
    fn refuses_ambiguous_or_missing() {
        let dup = SAMPLE.replace("fake-hook --x 'y'", "if [ -f '/fake/orca.sh' ]; then /bin/sh '/fake/orca.sh'; fi");
        assert!(replace_command(&dup, "x").is_err());
        assert!(replace_command("{\"theme\":\"dark\"}", "x").is_err());
        assert!(replace_command("{", "x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn quotes_exe_path() {
        assert_eq!(command_for(Path::new("/a b/it's/roster")), "'/a b/it'\\''s/roster' statusline");
    }

    /// Install then restore on a temp file; the result must match the original byte for byte.
    /// Uses its own data dir so it never touches the real one.
    #[test]
    fn install_and_restore_roundtrip() {
        let t = TempDir::new("swap");
        // SAFETY: tests in this module that touch ROSTER_DATA_DIR run only here.
        unsafe { std::env::set_var("ROSTER_DATA_DIR", t.0.join("data")) };
        let settings = t.0.join("settings.json");
        std::fs::write(&settings, SAMPLE).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&settings, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        let st = install_at(&settings, "'/Apps/roster' statusline").unwrap();
        let after = std::fs::read_to_string(&settings).unwrap();
        assert!(after.contains("'/Apps/roster' statusline"));
        assert_eq!(std::fs::read_to_string(&st.backup_path).unwrap(), SAMPLE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(Path::new(&st.backup_path)), mode(&settings));
        }
        // Installing again is a no-op.
        assert_eq!(install_at(&settings, "'/Apps/roster' statusline").unwrap().backup_path, st.backup_path);
        assert!(restore().unwrap());
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), SAMPLE);
        assert!(restore().is_err(), "nothing left to restore");
    }
}
