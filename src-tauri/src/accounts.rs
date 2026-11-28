//! Account management: list config folders, add one in the ccseats layout, launch Claude with
//! one, and register it as a Paseo provider.
//! Every write goes through `preview` then `apply(plan)`. `apply` rebuilds the plan and refuses
//! unless it equals the one the user confirmed, so no code path writes without a preview.
use crate::config::{now_ms, write_atomic};
use crate::local::{account_file, discover_config_dirs, provider_account, read_json};
use crate::statusline::{write_backup, write_if_unchanged};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};

/// Linked to the main folder (ccseats layout, checked 2026-11-28). Everything else
/// (`sessions`, `history.jsonl`, `.claude.json`, caches) stays per account and Claude creates it.
pub const SHARED: [&str; 13] = [
    "projects",
    "settings.json",
    "plugins",
    "skills",
    "agents",
    "CLAUDE.md",
    "backups",
    "chrome",
    "downloads",
    "file-history",
    "paste-cache",
    "tasks",
    "openpets.md",
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub label: String,
    pub config_dir: String,
    /// `oauthAccount.emailAddress` only. No other account field is read.
    pub email: Option<String>,
    /// Paseo provider that runs Claude with this folder.
    pub provider: Option<String>,
    /// roster added that provider and can take it back.
    pub provider_by_roster: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Request {
    AddAccount { name: String },
    RemoveAccount { name: String },
    RegisterProvider { name: String },
    UnregisterProvider { name: String },
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// `create`, `link`, `copy`, `skip`, `remove`, `edit`.
    pub action: String,
    pub path: String,
    pub target: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub request: Request,
    pub changes: Vec<Change>,
    /// JSON text added to (or removed from) the file in an `edit` change.
    pub snippet: Option<String>,
    /// Fingerprint of the edited file at preview time.
    pub fingerprint: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProviderState {
    config_path: String,
    backup_path: String,
    snippet: String,
    registered_at: u64,
}

struct FileEdit {
    path: PathBuf,
    before: Vec<u8>,
    after: String,
}

pub fn paseo_config(home: &Path) -> PathBuf {
    home.join(".paseo").join("config.json")
}

fn state_path(state_dir: &Path, provider: &str) -> PathBuf {
    state_dir.join("paseo-providers").join(format!("{provider}.json"))
}

fn valid_name(n: &str) -> bool {
    n.len() <= 32
        && n != "main"
        && n.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn provider_key(name: &str) -> String {
    format!("claude-{name}")
}

pub(crate) fn fingerprint(b: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    h.write(b);
    format!("{}-{:016x}", b.len(), h.finish())
}

fn provider_for(label: &str, paseo: Option<&Value>, home: &Path) -> Option<String> {
    if label == "main" {
        return Some("claude".into());
    }
    let providers = paseo?.pointer("/agents/providers")?.as_object()?;
    providers.keys().find(|k| *k != "claude" && provider_account(k, paseo, home).as_deref() == Some(label)).cloned()
}

pub fn list(home: &Path, state_dir: &Path) -> Vec<AccountInfo> {
    let paseo = read_json(&paseo_config(home));
    discover_config_dirs(home)
        .into_iter()
        .map(|d| {
            let email = read_json(&account_file(home, &d.path))
                .and_then(|v| v.pointer("/oauthAccount/emailAddress")?.as_str().map(str::to_string));
            let provider = provider_for(&d.label, paseo.as_ref(), home);
            AccountInfo {
                provider_by_roster: provider.as_ref().is_some_and(|p| state_path(state_dir, p).is_file()),
                config_dir: d.path.display().to_string(),
                label: d.label,
                email,
                provider,
            }
        })
        .collect()
}

pub fn preview(req: Request, home: &Path, state_dir: &Path) -> Result<Plan, String> {
    plan(req, home, state_dir).map(|(p, _)| p)
}

fn change(action: &str, path: &Path, target: Option<&Path>) -> Change {
    Change { action: action.into(), path: path.display().to_string(), target: target.map(|t| t.display().to_string()) }
}

fn plan(req: Request, home: &Path, state_dir: &Path) -> Result<(Plan, Option<FileEdit>), String> {
    let name = match &req {
        Request::AddAccount { name } | Request::RemoveAccount { name } | Request::RegisterProvider { name } | Request::UnregisterProvider { name } => name.clone(),
    };
    if !valid_name(&name) {
        return Err("이름은 영문 소문자, 숫자, -, _ 로 32자까지 씁니다. main은 쓸 수 없습니다".into());
    }
    let main = home.join(".claude");
    let dir = home.join(format!(".claude-{name}"));
    let mut p = Plan { request: req.clone(), changes: vec![], snippet: None, fingerprint: None };
    match req {
        Request::AddAccount { .. } => {
            if fs::symlink_metadata(&dir).is_ok() {
                return Err(format!("{} 이(가) 이미 있습니다", dir.display()));
            }
            if !main.is_dir() {
                return Err("~/.claude 폴더가 없습니다".into());
            }
            p.changes.push(change("create", &dir, None));
            for item in SHARED {
                let target = main.join(item);
                let action = if !target.exists() { "skip" } else { link_action(&target) };
                p.changes.push(change(action, &dir.join(item), Some(&target)));
            }
            Ok((p, None))
        }
        Request::RemoveAccount { .. } => {
            let meta = fs::symlink_metadata(&dir).map_err(|_| format!("{} 이(가) 없습니다", dir.display()))?;
            if !meta.is_dir() {
                return Err("계정 폴더가 아닙니다".into());
            }
            let mut entries: Vec<PathBuf> = fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
            entries.sort();
            for e in entries {
                let item = e.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !(SHARED.contains(&item) && is_ours(&e, &main.join(item))) {
                    return Err(format!("roster가 만들지 않은 {item} 이(가) 있어 지우지 않습니다. 로그인했거나 쓰고 있는 계정입니다"));
                }
                p.changes.push(change("remove", &e, None));
            }
            p.changes.push(change("remove", &dir, None));
            Ok((p, None))
        }
        Request::RegisterProvider { .. } => {
            if !dir.is_dir() {
                return Err(format!("{} 이(가) 없습니다", dir.display()));
            }
            let path = fs::canonicalize(paseo_config(home)).map_err(|_| "~/.paseo/config.json이 없습니다".to_string())?;
            let before = fs::read(&path).map_err(|e| e.to_string())?;
            let raw = String::from_utf8(before.clone()).map_err(|_| "config.json이 UTF-8이 아닙니다")?;
            let v: Value = serde_json::from_str(&raw).map_err(|_| "config.json을 읽지 못했습니다")?;
            let key = provider_key(&name);
            let label = crate::local::label_for_dir(&dir);
            if let Some(existing) = provider_for(&label, Some(&v), home) {
                return Err(format!("이미 Paseo에 {existing} 로 등록되어 있습니다"));
            }
            if v.pointer(&format!("/agents/providers/{key}")).is_some() {
                return Err(format!("Paseo에 {key} 가 이미 있습니다"));
            }
            let entry = serde_json::json!({
                "extends": "claude",
                "label": format!("Claude ({name})"),
                "env": { "CLAUDE_CONFIG_DIR": dir.display().to_string() },
            });
            let (after, snippet) = insert_member(&raw, &["agents", "providers"], &key, &entry)?;
            let mut expected = v;
            expected.pointer_mut("/agents/providers").and_then(Value::as_object_mut).ok_or("agents.providers가 객체가 아닙니다")?.insert(key, entry);
            if serde_json::from_str::<Value>(&after).ok() != Some(expected) {
                return Err("프로바이더 밖이 바뀌어 중단했습니다".into());
            }
            p.changes.push(change("edit", &path, None));
            p.snippet = Some(snippet);
            p.fingerprint = Some(fingerprint(&before));
            Ok((p, Some(FileEdit { path, before, after })))
        }
        Request::UnregisterProvider { .. } => {
            let key = provider_key(&name);
            let st: ProviderState = fs::read(state_path(state_dir, &key))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .ok_or("roster가 등록한 기록이 없습니다")?;
            let path = PathBuf::from(&st.config_path);
            let before = fs::read(&path).map_err(|e| e.to_string())?;
            let raw = String::from_utf8(before.clone()).map_err(|_| "config.json이 UTF-8이 아닙니다")?;
            if raw.matches(&st.snippet).count() != 1 {
                return Err(format!("등록한 내용이 그새 바뀌어 자동으로 되돌릴 수 없습니다. 백업: {}", st.backup_path));
            }
            let after = raw.replacen(&st.snippet, "", 1);
            let mut expected: Value = serde_json::from_str(&raw).map_err(|_| "config.json을 읽지 못했습니다")?;
            expected.pointer_mut("/agents/providers").and_then(Value::as_object_mut).and_then(|m| m.remove(&key)).ok_or("프로바이더가 이미 없습니다")?;
            if serde_json::from_str::<Value>(&after).ok() != Some(expected) {
                return Err("프로바이더 밖이 바뀌어 중단했습니다".into());
            }
            p.changes.push(change("edit", &path, None));
            p.snippet = Some(st.snippet);
            p.fingerprint = Some(fingerprint(&before));
            Ok((p, Some(FileEdit { path, before, after })))
        }
    }
}

/// Runs a plan the user confirmed. Returns a short message for the screen.
pub fn apply(confirmed: &Plan, home: &Path, state_dir: &Path) -> Result<String, String> {
    let (fresh, edit) = plan(confirmed.request.clone(), home, state_dir)?;
    if fresh != *confirmed {
        return Err("미리보기 뒤에 내용이 바뀌었습니다. 미리보기를 다시 열어 주세요".into());
    }
    match &fresh.request {
        Request::AddAccount { .. } => add_account(&fresh.changes).map(|_| "계정 폴더를 만들었습니다. 이 계정으로 Claude를 실행해 로그인해 주세요.".into()),
        Request::RemoveAccount { .. } => {
            let (dir, links) = fresh.changes.split_last().ok_or("내부 오류")?;
            let fail = |c: &Change, e: std::io::Error| format!("{} 을(를) 지우지 못했습니다: {e}", c.path);
            for c in links {
                remove_link(Path::new(&c.path)).map_err(|e| fail(c, e))?;
            }
            fs::remove_dir(&dir.path).map_err(|e| fail(dir, e))?;
            Ok("계정 폴더를 지웠습니다.".into())
        }
        Request::RegisterProvider { name } => {
            let e = edit.ok_or("내부 오류")?;
            let backup = write_backup(&e.path, &e.before)?;
            write_if_unchanged(&e.path, &e.before, e.after.as_bytes())?;
            let st = ProviderState {
                config_path: e.path.display().to_string(),
                backup_path: backup.display().to_string(),
                snippet: fresh.snippet.clone().unwrap_or_default(),
                registered_at: now_ms(),
            };
            let sp = state_path(state_dir, &provider_key(name));
            fs::create_dir_all(sp.parent().unwrap()).map_err(|e| e.to_string())?;
            write_atomic(&sp, &serde_json::to_vec_pretty(&st).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            Ok(format!("Paseo에 등록했습니다. 백업: {}", st.backup_path))
        }
        Request::UnregisterProvider { name } => {
            let e = edit.ok_or("내부 오류")?;
            let sp = state_path(state_dir, &provider_key(name));
            let backup = serde_json::from_slice::<ProviderState>(&fs::read(&sp).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?.backup_path;
            write_if_unchanged(&e.path, &e.before, e.after.as_bytes())?;
            let _ = fs::remove_file(&sp);
            let same = fs::read(&backup).ok().as_deref() == Some(e.after.as_bytes());
            Ok(if same { "등록을 되돌렸습니다. 백업과 같습니다.".into() } else { "등록을 되돌렸습니다. 그사이 다른 설정이 바뀌어 백업과는 다릅니다.".into() })
        }
    }
}

fn add_account(changes: &[Change]) -> Result<(), String> {
    let dir = Path::new(&changes[0].path);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700).create(dir).map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    for c in &changes[1..] {
        let (Some(t), "link" | "copy") = (&c.target, c.action.as_str()) else { continue };
        if let Err(e) = make_link(Path::new(t), Path::new(&c.path)) {
            // Undo only what this call made, then the (now empty) folder.
            for done in changes[1..].iter().take_while(|d| d.path != c.path) {
                let _ = remove_link(Path::new(&done.path));
            }
            let _ = fs::remove_dir(dir);
            return Err(format!("{} 을(를) 만들지 못했습니다: {e}", c.path));
        }
    }
    Ok(())
}

/// A link (or on Windows a junction or an unchanged copy) to the main folder's item.
fn is_ours(entry: &Path, main_item: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(entry) else { return false };
    if m.file_type().is_symlink() {
        return fs::read_link(entry).ok().as_deref() == Some(main_item)
            || fs::canonicalize(entry).ok().is_some_and(|c| fs::canonicalize(main_item).ok() == Some(c));
    }
    #[cfg(windows)]
    if m.is_file() {
        return fs::read(main_item).ok().is_some_and(|b| fs::read(entry).ok() == Some(b));
    }
    false
}

#[cfg(unix)]
fn link_action(_target: &Path) -> &'static str {
    "link"
}

#[cfg(unix)]
fn make_link(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(unix)]
fn remove_link(p: &Path) -> std::io::Result<()> {
    fs::remove_file(p)
}

/// File symlinks need Developer Mode on Windows, so folders get junctions and files a copy.
#[cfg(windows)]
fn link_action(target: &Path) -> &'static str {
    if target.is_dir() { "link" } else { "copy" }
}

#[cfg(windows)]
fn make_link(target: &Path, link: &Path) -> std::io::Result<()> {
    if !target.is_dir() {
        return fs::copy(target, link).map(|_| ());
    }
    use std::os::windows::process::CommandExt;
    let st = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .status()?;
    if st.success() { Ok(()) } else { Err(std::io::Error::other("mklink /J 실패")) }
}

#[cfg(windows)]
fn remove_link(p: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::FileTypeExt;
    // Removes the junction itself, never what it points to.
    if fs::symlink_metadata(p)?.file_type().is_symlink_dir() { fs::remove_dir(p) } else { fs::remove_file(p) }
}

// ---- byte-preserving insert into a JSON object ----

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn skip_string(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
    None
}

fn skip_value(b: &[u8], i: usize) -> Option<usize> {
    match *b.get(i)? {
        b'"' => skip_string(b, i),
        b'{' | b'[' => {
            let (mut depth, mut j) = (0usize, i);
            while j < b.len() {
                match b[j] {
                    b'"' => {
                        j = skip_string(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            None
        }
        _ => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b'}' | b']') && !b[j].is_ascii_whitespace() {
                j += 1;
            }
            Some(j)
        }
    }
}

/// Start of the value of `key` in the object starting at `i`.
fn member(b: &[u8], i: usize, key: &str) -> Option<usize> {
    if b.get(i) != Some(&b'{') {
        return None;
    }
    let mut j = skip_ws(b, i + 1);
    while b.get(j) == Some(&b'"') {
        let ke = skip_string(b, j)?;
        let k: String = serde_json::from_slice(&b[j..ke]).ok()?;
        let colon = skip_ws(b, ke);
        if b.get(colon) != Some(&b':') {
            return None;
        }
        let v = skip_ws(b, colon + 1);
        if k == key {
            return Some(v);
        }
        let e = skip_ws(b, skip_value(b, v)?);
        if b.get(e) != Some(&b',') {
            return None;
        }
        j = skip_ws(b, e + 1);
    }
    None
}

/// Adds `"key": value` as the last member of the object at `path`, matching its indentation,
/// without touching any other byte. Returns the new text and the inserted text.
fn insert_member(raw: &str, path: &[&str], key: &str, value: &Value) -> Result<(String, String), String> {
    let b = raw.as_bytes();
    let mut start = skip_ws(b, 0);
    for k in path {
        start = member(b, start, k).ok_or_else(|| format!("{}를 찾지 못했습니다", path.join(".")))?;
    }
    let end = skip_value(b, start).filter(|_| b[start] == b'{').ok_or_else(|| format!("{}가 객체가 아닙니다", path.join(".")))?;
    let inner = &raw[start + 1..end - 1];
    let key_lit = serde_json::to_string(key).map_err(|e| e.to_string())?;
    let compact = serde_json::to_string(value).map_err(|e| e.to_string())?;
    let at = start + 1 + inner.trim_end().len();
    let snippet = if inner.trim().is_empty() {
        format!("{key_lit}:{compact}")
    } else {
        let first = start + 1 + (inner.len() - inner.trim_start().len());
        match raw[..first].rfind('\n').map(|i| i + 1).filter(|&ls| ls > start) {
            Some(ls) => {
                let indent = &raw[ls..first];
                // serde_json pretty-prints with two spaces, the same as Paseo's file.
                let pretty = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?.replace('\n', &format!("\n{indent}"));
                format!(",\n{indent}{key_lit}: {pretty}")
            }
            None => format!(",{key_lit}:{compact}"),
        }
    };
    Ok((format!("{}{snippet}{}", &raw[..at], &raw[at..]), snippet))
}

// ---- launch ----

/// Opens a terminal running `claude` with this account. main runs without `CLAUDE_CONFIG_DIR`
/// because setting it moves main's account file from `~/.claude.json` into the folder.
pub fn launch(label: &str, home: &Path) -> Result<(), String> {
    let d = discover_config_dirs(home).into_iter().find(|d| d.label == label).ok_or("알 수 없는 계정입니다")?;
    let dir = (d.path != home.join(".claude")).then_some(d.path);
    spawn_terminal(dir.as_deref(), home)
}

#[cfg(unix)]
pub fn launch_script(dir: Option<&Path>, cwd: &Path) -> String {
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
    let env = match dir {
        Some(d) => format!("export CLAUDE_CONFIG_DIR={}", q(d)),
        None => "unset CLAUDE_CONFIG_DIR".into(),
    };
    // A login + interactive shell picks up the PATH that finds `claude`.
    format!("#!/bin/sh\nrm -f \"$0\"\n{env}\ncd {} || exit 1\nexec \"${{SHELL:-/bin/zsh}}\" -l -i -c claude\n", q(cwd))
}

/// A `.command` file opened by Terminal. Scripting Terminal with AppleScript would ask for
/// macOS automation permission, so it is not used.
#[cfg(target_os = "macos")]
fn spawn_terminal(dir: Option<&Path>, cwd: &Path) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let p = std::env::temp_dir().join(format!("roster-claude-{}-{}.command", std::process::id(), now_ms()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&p)
        .and_then(|mut f| f.write_all(launch_script(dir, cwd).as_bytes()))
        .map_err(|e| format!("실행 파일을 만들지 못했습니다: {e}"))?;
    let st = std::process::Command::new("open").args(["-a", "Terminal"]).arg(&p).status().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        let _ = fs::remove_file(&p);
        Err("Terminal을 열지 못했습니다".into())
    }
}

#[cfg(windows)]
fn spawn_terminal(dir: Option<&Path>, cwd: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new("cmd");
    c.args(["/c", "start", "roster claude", "/d"]).arg(cwd).args(["cmd", "/k", "claude"]);
    match dir {
        Some(d) => c.env("CLAUDE_CONFIG_DIR", d),
        None => c.env_remove("CLAUDE_CONFIG_DIR"),
    };
    c.spawn().map(|_| ()).map_err(|e| format!("새 창을 열지 못했습니다: {e}"))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn spawn_terminal(_dir: Option<&Path>, _cwd: &Path) -> Result<(), String> {
    Err("이 OS에서는 아직 지원하지 않습니다".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::tests::TempDir;

    const PASEO: &str = "{\n  \"version\": 1,\n  \"daemon\": {\n    \"listen\": \"127.0.0.1:0\"\n  },\n  \"agents\": {\n    \"providers\": {\n      \"claude\": {\n        \"label\": \"Claude\"\n      },\n      \"fake-x\": {\n        \"extends\": \"codex\",\n        \"note\": \"a \\\"quoted\\\" } brace\"\n      }\n    }\n  },\n  \"app\": {}\n}\n";

    fn write(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    /// Fake home with main (all shared items but `chrome`) and an existing `work` account.
    fn home() -> TempDir {
        let t = TempDir::new("accounts");
        let h = &t.0;
        for item in SHARED {
            if item == "chrome" {
                continue;
            }
            if item.contains('.') {
                write(&h.join(".claude").join(item), "fake");
            } else {
                fs::create_dir_all(h.join(".claude").join(item)).unwrap();
            }
        }
        write(&h.join(".claude.json"), r#"{"oauthAccount":{"emailAddress":"main@example.test","accountUuid":"u-main"}}"#);
        write(&h.join(".claude-work/.claude.json"), r#"{"oauthAccount":{"emailAddress":"work@example.test"}}"#);
        write(&h.join(".paseo/config.json"), PASEO);
        t
    }

    fn add(name: &str) -> Request {
        Request::AddAccount { name: name.into() }
    }

    #[test]
    fn names_are_checked() {
        for bad in ["", "main", "Work", "-x", "a/b", "../x", "a b", &"x".repeat(33)] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert!(valid_name("work2") && valid_name("side_b"));
    }

    #[test]
    fn lists_accounts_with_email() {
        let t = home();
        let a = list(&t.0, &t.0.join("data"));
        let pick = |l: &str| a.iter().find(|x| x.label == l).unwrap().clone();
        assert_eq!(pick("main").email.as_deref(), Some("main@example.test"));
        assert_eq!(pick("main").provider.as_deref(), Some("claude"));
        assert_eq!(pick("work").email.as_deref(), Some("work@example.test"));
        assert_eq!(pick("work").provider, None);
    }

    #[cfg(unix)]
    #[test]
    fn add_account_uses_ccseats_layout_and_removes_cleanly() {
        let t = home();
        let (h, data) = (&t.0, t.0.join("data"));
        let p = preview(add("side"), h, &data).unwrap();
        // Preview writes nothing.
        assert!(!h.join(".claude-side").exists());
        assert!(p.changes.iter().any(|c| c.action == "skip" && c.path.ends_with("chrome")));
        apply(&p, h, &data).unwrap();
        let dir = h.join(".claude-side");
        for item in SHARED {
            let l = dir.join(item);
            if item == "chrome" {
                assert!(fs::symlink_metadata(&l).is_err());
                continue;
            }
            assert_eq!(fs::read_link(&l).unwrap(), h.join(".claude").join(item), "{item}");
        }
        for own in ["sessions", "history.jsonl", ".claude.json", "usage-cache.json", "cache", "session-env", "shell-snapshots", "telemetry", "security"] {
            assert!(fs::symlink_metadata(dir.join(own)).is_err(), "{own} must stay per account");
        }
        assert!(list(h, &data).iter().any(|a| a.label == "side" && a.email.is_none()));
        // The same plan cannot run twice.
        assert!(apply(&p, h, &data).is_err());

        let r = preview(Request::RemoveAccount { name: "side".into() }, h, &data).unwrap();
        assert!(dir.exists());
        apply(&r, h, &data).unwrap();
        assert!(!dir.exists());
        // Links were removed, not their targets.
        assert!(h.join(".claude/projects").is_dir() && h.join(".claude/settings.json").is_file());
    }

    /// Windows: folders become junctions, files unchanged copies; removal leaves main intact.
    #[cfg(windows)]
    #[test]
    fn add_account_uses_junctions_and_copies_and_removes_cleanly() {
        let t = home();
        let (h, data) = (&t.0, t.0.join("data"));
        let p = preview(add("side"), h, &data).unwrap();
        assert!(!h.join(".claude-side").exists());
        apply(&p, h, &data).unwrap();
        let dir = h.join(".claude-side");
        for item in SHARED {
            let (l, target) = (dir.join(item), h.join(".claude").join(item));
            if item == "chrome" {
                assert!(fs::symlink_metadata(&l).is_err());
                continue;
            }
            let m = fs::symlink_metadata(&l).unwrap();
            if target.is_dir() {
                assert!(m.file_type().is_symlink(), "{item} should be a junction");
                assert_eq!(fs::canonicalize(&l).unwrap(), fs::canonicalize(&target).unwrap(), "{item}");
            } else {
                assert!(m.is_file() && fs::read(&l).unwrap() == fs::read(&target).unwrap(), "{item} should be a copy");
            }
        }
        // Writing through the junction lands in main's folder.
        fs::write(dir.join("projects/probe.txt"), "x").unwrap();
        assert!(h.join(".claude/projects/probe.txt").is_file());
        fs::remove_file(h.join(".claude/projects/probe.txt")).unwrap();
        assert!(list(h, &data).iter().any(|a| a.label == "side" && a.email.is_none()));
        assert!(apply(&p, h, &data).is_err());

        let r = preview(Request::RemoveAccount { name: "side".into() }, h, &data).unwrap();
        apply(&r, h, &data).unwrap();
        assert!(!dir.exists());
        assert!(h.join(".claude/projects").is_dir() && h.join(".claude/settings.json").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn remove_refuses_a_used_account() {
        let t = home();
        let (h, data) = (&t.0, t.0.join("data"));
        apply(&preview(add("side"), h, &data).unwrap(), h, &data).unwrap();
        write(&h.join(".claude-side/.claude.json"), "{}");
        assert!(preview(Request::RemoveAccount { name: "side".into() }, h, &data).is_err());
        assert!(fs::read_link(h.join(".claude-side/projects")).is_ok(), "nothing removed");
        // An account made outside roster (own files) is refused too.
        assert!(preview(Request::RemoveAccount { name: "work".into() }, h, &data).is_err());
    }

    #[test]
    fn writes_need_the_confirmed_plan() {
        let t = home();
        let (h, data) = (&t.0, t.0.join("data"));
        let forged = Plan { request: add("side"), changes: vec![], snippet: None, fingerprint: None };
        assert!(apply(&forged, h, &data).is_err());
        assert!(!h.join(".claude-side").exists());

        let p = preview(Request::RegisterProvider { name: "work".into() }, h, &data).unwrap();
        let mut tampered = p.clone();
        tampered.snippet = Some("\"x\":1".into());
        assert!(apply(&tampered, h, &data).is_err());
        // The file changed after the preview: refuse and leave it alone.
        let changed = PASEO.replace("\"version\": 1", "\"version\": 2");
        fs::write(h.join(".paseo/config.json"), &changed).unwrap();
        assert!(apply(&p, h, &data).is_err());
        assert_eq!(fs::read_to_string(h.join(".paseo/config.json")).unwrap(), changed);
        assert!(!data.join("paseo-providers").exists());
    }

    #[test]
    fn register_keeps_other_bytes_backs_up_and_restores() {
        let t = home();
        let (h, data) = (&t.0, t.0.join("data"));
        let cfg = h.join(".paseo/config.json");
        let p = preview(Request::RegisterProvider { name: "work".into() }, h, &data).unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), PASEO, "preview writes nothing");
        let snippet = p.snippet.clone().unwrap();
        assert!(snippet.starts_with(",\n      \"claude-work\": {\n        \""), "{snippet}");
        apply(&p, h, &data).unwrap();

        let after = fs::read_to_string(&cfg).unwrap();
        assert_eq!(after.replacen(&snippet, "", 1), PASEO, "only the new member was added");
        let v: Value = serde_json::from_str(&after).unwrap();
        let e = &v["agents"]["providers"]["claude-work"];
        assert_eq!(e["extends"], "claude");
        assert_eq!(e["env"]["CLAUDE_CONFIG_DIR"], h.join(".claude-work").display().to_string());
        let backups: Vec<_> = fs::read_dir(h.join(".paseo")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("config.json.before-roster-")).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(backups[0].path()).unwrap(), PASEO);
        let work = list(h, &data).into_iter().find(|a| a.label == "work").unwrap();
        assert_eq!((work.provider.as_deref(), work.provider_by_roster), (Some("claude-work"), true));
        // Registering again is refused.
        assert!(preview(Request::RegisterProvider { name: "work".into() }, h, &data).is_err());

        let u = preview(Request::UnregisterProvider { name: "work".into() }, h, &data).unwrap();
        assert_eq!(apply(&u, h, &data).unwrap(), "등록을 되돌렸습니다. 백업과 같습니다.");
        assert_eq!(fs::read(&cfg).unwrap(), PASEO.as_bytes(), "restored byte for byte");
        assert!(preview(Request::UnregisterProvider { name: "work".into() }, h, &data).is_err());
    }

    #[test]
    fn inserts_into_empty_and_inline_objects() {
        let v = serde_json::json!({"extends": "claude"});
        let (out, s) = insert_member(r#"{"agents":{"providers":{}}}"#, &["agents", "providers"], "k", &v).unwrap();
        assert_eq!(out, r#"{"agents":{"providers":{"k":{"extends":"claude"}}}}"#);
        assert_eq!(out.replacen(&s, "", 1), r#"{"agents":{"providers":{}}}"#);
        let (out, _) = insert_member(r#"{"agents": {"providers": {"a": [1, "]"]}}}"#, &["agents", "providers"], "k", &v).unwrap();
        assert_eq!(out, r#"{"agents": {"providers": {"a": [1, "]"],"k":{"extends":"claude"}}}}"#);
        assert!(insert_member(r#"{"agents":{}}"#, &["agents", "providers"], "k", &v).is_err());
        assert!(insert_member(r#"{"agents":{"providers":[]}}"#, &["agents", "providers"], "k", &v).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn launch_script_sets_or_clears_config_dir() {
        let s = launch_script(Some(Path::new("/h/.claude-it's")), Path::new("/h"));
        assert!(s.contains("export CLAUDE_CONFIG_DIR='/h/.claude-it'\\''s'\n"), "{s}");
        assert!(s.contains("cd '/h' || exit 1\n") && s.ends_with("-c claude\n"));
        assert!(launch_script(None, Path::new("/h")).contains("unset CLAUDE_CONFIG_DIR\n"));
    }
}
