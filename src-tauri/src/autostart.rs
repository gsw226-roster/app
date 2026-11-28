//! Start at login, off by default. Only the settings toggle calls `set`.
//! - Windows: one value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, through `reg.exe`.
//!   Per-user and no UAC, and unlike a Startup-folder shortcut it needs no COM to create.
//! - macOS: a LaunchAgent plist in `~/Library/LaunchAgents`. A plain file, so it needs no
//!   Objective-C bindings (`SMAppService`) or AppleScript automation permission (Login Items).
//!
//! Both start the app with `--hidden`, so it comes up in the tray without a window.
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const HIDDEN_ARG: &str = "--hidden";

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub enabled: bool,
    /// Where the entry lives (registry value or plist path).
    pub location: String,
    /// What would be (or is) written there.
    pub command: String,
    /// The entry exists but points elsewhere (the app moved).
    pub stale: bool,
}

fn exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("실행 파일 위치를 알 수 없습니다: {e}"))
}

// ---- Windows: HKCU Run ----

pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "roster";

pub fn run_command(exe: &Path) -> String {
    format!("\"{}\" {HIDDEN_ARG}", exe.display())
}

#[cfg(windows)]
fn reg(args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(args)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("reg 실행 실패: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("reg {} 실패", args[0]))
    }
}

/// Data of a `REG_SZ` value, `None` when the value (or key) does not exist.
#[cfg(windows)]
pub fn reg_read(key: &str, value: &str) -> Option<String> {
    let out = reg(&["query", key, "/v", value]).ok()?;
    out.lines().find_map(|l| {
        let l = l.trim_start();
        let rest = l.strip_prefix(value)?.trim_start().strip_prefix("REG_SZ")?;
        Some(rest.trim().to_string())
    })
}

#[cfg(windows)]
pub fn reg_write(key: &str, value: &str, data: &str) -> Result<(), String> {
    reg(&["add", key, "/v", value, "/t", "REG_SZ", "/d", data, "/f"]).map(|_| ())
}

#[cfg(windows)]
pub fn reg_delete(key: &str, value: &str) -> Result<(), String> {
    if reg_read(key, value).is_none() {
        return Ok(());
    }
    reg(&["delete", key, "/v", value, "/f"]).map(|_| ())
}

#[cfg(windows)]
pub fn status() -> Status {
    let command = exe().map(|e| run_command(&e)).unwrap_or_default();
    let current = reg_read(RUN_KEY, RUN_VALUE);
    Status {
        supported: true,
        enabled: current.is_some(),
        stale: current.as_deref().is_some_and(|c| c != command),
        location: format!(r"{RUN_KEY}\{RUN_VALUE}"),
        command,
    }
}

#[cfg(windows)]
pub fn set(enabled: bool) -> Result<Status, String> {
    if enabled {
        reg_write(RUN_KEY, RUN_VALUE, &run_command(&exe()?))?;
    } else {
        reg_delete(RUN_KEY, RUN_VALUE)?;
    }
    Ok(status())
}

// ---- macOS: LaunchAgent ----

pub const AGENT_LABEL: &str = crate::config::IDENTIFIER;

pub fn plist_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents").join(format!("{AGENT_LABEL}.plist"))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn plist_text(exe: &Path) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>Label</key>\n  <string>{AGENT_LABEL}</string>\n\
  <key>ProgramArguments</key>\n  <array>\n    <string>{}</string>\n    <string>{HIDDEN_ARG}</string>\n  </array>\n\
  <key>RunAtLoad</key>\n  <true/>\n\
  <key>ProcessType</key>\n  <string>Interactive</string>\n\
</dict>\n</plist>\n",
        xml_escape(&exe.display().to_string())
    )
}

pub fn plist_status(home: &Path, exe: &Path) -> Status {
    let path = plist_path(home);
    let text = plist_text(exe);
    let current = std::fs::read_to_string(&path).ok();
    Status {
        supported: true,
        enabled: current.is_some(),
        stale: current.as_deref().is_some_and(|c| c != text),
        location: path.display().to_string(),
        command: format!("{} {HIDDEN_ARG}", exe.display()),
    }
}

/// Writes or removes only our own plist; launchd picks it up at the next login.
pub fn plist_set(home: &Path, exe: &Path, enabled: bool) -> Result<Status, String> {
    let path = plist_path(home);
    if enabled {
        std::fs::create_dir_all(path.parent().unwrap_or(home)).map_err(|e| e.to_string())?;
        crate::config::write_atomic(&path, plist_text(exe).as_bytes()).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(plist_status(home, exe))
}

#[cfg(target_os = "macos")]
pub fn status() -> Status {
    match exe() {
        Ok(e) => plist_status(&crate::config::home(), &e),
        Err(_) => unsupported(),
    }
}

#[cfg(target_os = "macos")]
pub fn set(enabled: bool) -> Result<Status, String> {
    plist_set(&crate::config::home(), &exe()?, enabled)
}

// ---- other ----

#[allow(dead_code)]
fn unsupported() -> Status {
    Status { supported: false, enabled: false, location: String::new(), command: String::new(), stale: false }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn status() -> Status {
    unsupported()
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn set(_enabled: bool) -> Result<Status, String> {
    Err("이 OS에서는 아직 지원하지 않습니다".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_roundtrip_in_temp_home() {
        let home = std::env::temp_dir().join(format!("roster-autostart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let exe = Path::new("/Applications/roster & co.app/Contents/MacOS/roster");
        assert!(!plist_status(&home, exe).enabled);
        let on = plist_set(&home, exe, true).unwrap();
        assert!(on.enabled && !on.stale, "{on:?}");
        let text = std::fs::read_to_string(plist_path(&home)).unwrap();
        assert!(text.contains("<string>/Applications/roster &amp; co.app/Contents/MacOS/roster</string>"));
        assert!(text.contains("<string>--hidden</string>") && text.contains("<key>RunAtLoad</key>\n  <true/>"));
        assert!(plist_status(&home, Path::new("/elsewhere/roster")).stale);
        let off = plist_set(&home, exe, false).unwrap();
        assert!(!off.enabled && !plist_path(&home).exists());
        // Turning off twice is fine.
        assert!(plist_set(&home, exe, false).is_ok());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn run_command_quotes_the_path() {
        assert_eq!(run_command(Path::new(r"C:\Program Files\roster\roster.exe")), r#""C:\Program Files\roster\roster.exe" --hidden"#);
    }

    /// Uses a throwaway key, never the real Run key.
    #[cfg(windows)]
    #[test]
    fn registry_value_roundtrip_on_test_key() {
        let key = format!(r"HKCU\Software\{}-test-{}", crate::config::IDENTIFIER, std::process::id());
        let data = run_command(Path::new(r"C:\Program Files\roster\roster.exe"));
        assert_eq!(reg_read(&key, RUN_VALUE), None);
        reg_write(&key, RUN_VALUE, &data).unwrap();
        assert_eq!(reg_read(&key, RUN_VALUE).as_deref(), Some(data.as_str()));
        reg_delete(&key, RUN_VALUE).unwrap();
        assert_eq!(reg_read(&key, RUN_VALUE), None);
        assert!(reg_delete(&key, RUN_VALUE).is_ok());
        let _ = reg(&["delete", &key, "/f"]);
    }
}
