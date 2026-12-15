use crate::model::Status;
use serde::Deserialize;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The only Paseo commands roster may run. There is deliberately no variant that
/// takes free-form arguments, so `status`, `send`, `stop`, `archive` etc. cannot be built.
#[derive(Clone, Debug, PartialEq)]
pub enum PaseoCmd {
    Ls,
    Inspect(String),
    Logs(String),
    Open(String),
    /// Re-reads `~/.paseo/config.json` after roster adds a provider. Only after the user confirms.
    Reload,
}

pub const ALLOWED: [&str; 5] = ["ls", "inspect", "logs", "agent", "reload"];

fn valid_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl PaseoCmd {
    /// Arguments without `--host`. Returns None for ids that could be mistaken for flags.
    pub fn args(&self) -> Option<Vec<String>> {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Some(match self {
            PaseoCmd::Ls => s(&["ls", "-a", "-g", "--json"]),
            PaseoCmd::Inspect(id) if valid_id(id) => s(&["inspect", id, "--json"]),
            PaseoCmd::Logs(id) if valid_id(id) => s(&["logs", id, "--tail", "20", "--json"]),
            PaseoCmd::Open(id) if valid_id(id) => s(&["agent", "open", id, "--json"]),
            PaseoCmd::Reload => s(&["reload", "--json"]),
            _ => return None,
        })
    }
}

/// A resolved endpoint. `secret` marks values that must never leave this process unmasked.
#[derive(Clone)]
pub struct Endpoint {
    pub host: String,
    pub secret: bool,
}

pub struct Output {
    pub stdout: String,
}

/// Runs one allow-listed command. Errors are already redacted.
pub fn run(bin: &str, ep: &Endpoint, cmd: &PaseoCmd, timeout: Duration) -> Result<Output, String> {
    let mut args = cmd.args().ok_or_else(|| "잘못된 에이전트 ID".to_string())?;
    debug_assert!(ALLOWED.contains(&args[0].as_str()));
    args.push("--host".into());
    args.push(ep.host.clone());
    let secrets: Vec<&str> = if ep.secret { vec![ep.host.as_str()] } else { vec![] };

    let mut c = Command::new(bin);
    c.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_console(&mut c);
    let mut child = c.spawn().map_err(|e| redact(&format!("Paseo 실행 실패: {e}"), &secrets))?;
    let out_h = drain(child.stdout.take());
    let err_h = drain(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("응답 없음 ({}초)", timeout.as_secs()));
            }
            Err(e) => return Err(redact(&e.to_string(), &secrets)),
        }
    };
    let stdout = out_h.join().unwrap_or_default();
    let stderr = err_h.join().unwrap_or_default();
    if !status.success() {
        return Err(redact(&truncate(&error_text(&stderr, &stdout), 200), &secrets));
    }
    Ok(Output { stdout })
}

/// With `--json` Paseo prints `{"error":{"code","message"}}` to stderr; fall back to the first line.
fn error_text(stderr: &str, stdout: &str) -> String {
    for text in [stderr, stdout] {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
            let code = v.pointer("/error/code").and_then(|x| x.as_str());
            let msg = v.pointer("/error/message").and_then(|x| x.as_str());
            match (code, msg) {
                (Some(c), Some(m)) => return format!("{c}: {m}"),
                (_, Some(m)) | (Some(m), _) => return m.to_string(),
                _ => {}
            }
        }
    }
    stderr.lines().chain(stdout.lines()).find(|l| !l.trim().is_empty()).unwrap_or("오류").to_string()
}

fn drain<R: Read + Send + 'static>(r: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut r) = r {
            let _ = r.read_to_string(&mut s);
        }
        s
    })
}

#[cfg(windows)]
fn hide_console(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_: &mut Command) {}

/// Masks known secrets and anything URL-shaped (`scheme://...`).
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut s = text.to_string();
    for sec in secrets {
        let sec = sec.trim();
        if sec.len() >= 8 {
            s = s.replace(sec, "[가림]");
        }
    }
    let boundary = |c: char| c.is_whitespace() || "\"'<>()[]{},`".contains(c);
    let mut out = String::with_capacity(s.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if token.contains("://") {
            let scheme_end = token.find("://").unwrap();
            let start = token[..scheme_end]
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || "+.-".contains(c)))
                .map(|i| i + 1)
                .unwrap_or(0);
            out.push_str(&token[..start]);
            out.push_str("[URL]");
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for ch in s.chars() {
        if boundary(ch) {
            flush(&mut token, &mut out);
            out.push(ch);
        } else {
            token.push(ch);
        }
    }
    flush(&mut token, &mut out);
    out
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct LsItem {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub cwd: String,
    /// An object of strings in Paseo 0.18 (`--label crew=frontend` gives `{"crew":"frontend"}`).
    /// Kept loose so another shape never drops the agent.
    #[serde(default)]
    pub labels: Option<serde_json::Value>,
    /// Change stamps: a settled agent is fetched again only when one of these moves.
    #[serde(default, rename = "updatedAt")]
    pub updated_at: Option<String>,
    #[serde(default, rename = "archivedAt")]
    pub archived_at: Option<String>,
}

impl LsItem {
    pub fn label(&self, key: &str) -> Option<String> {
        self.labels.as_ref()?.get(key)?.as_str().map(str::to_string)
    }

    /// Agent that spawned this one: Paseo's own label, else `lead=<id>` set by hand on another machine.
    pub fn parent(&self) -> Option<String> {
        let ok = |p: &String| {
            p.len() <= 128 && *p != self.id && !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        self.label("paseo.parent-agent-id").filter(ok).or_else(|| self.label("lead").filter(ok))
    }
}

/// Skips entries that do not parse instead of failing the whole list.
pub fn parse_ls(json: &str) -> Result<Vec<LsItem>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "목록 형식을 읽지 못함".to_string())?;
    let arr = v.as_array().ok_or_else(|| "목록 형식을 읽지 못함".to_string())?;
    Ok(arr.iter().filter_map(|x| serde_json::from_value(x.clone()).ok()).collect())
}

pub fn provider_base(provider: &str) -> &str {
    provider.split('/').next().unwrap_or("")
}

pub fn is_claude(provider: &str) -> bool {
    let b = provider_base(provider);
    b == "claude" || b.starts_with("claude-")
}

#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Inspect {
    pub model: Option<String>,
    pub status: Option<String>,
    pub archived: Option<bool>,
    pub updated_at: Option<String>,
    pub pending_permissions: Option<Vec<serde_json::Value>>,
    pub parent_agent_id: Option<String>,
}

pub fn parse_inspect(json: &str) -> Option<Inspect> {
    serde_json::from_str(json).ok()
}

/// One line describing what the agent did last, from `logs --json`.
pub fn current_task(logs_json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(logs_json).ok()?;
    let item = v.get("items")?.as_array()?.last()?;
    let first_line = |s: &str| s.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string);
    let line = match item.get("type")?.as_str()? {
        "tool_call" => {
            let name = item.get("name").and_then(|x| x.as_str()).unwrap_or("도구");
            let detail = item.pointer("/detail/command").and_then(|x| x.as_str()).and_then(first_line);
            match detail {
                Some(d) => format!("{name}: {d}"),
                None => name.to_string(),
            }
        }
        _ => item.get("text").and_then(|x| x.as_str()).and_then(first_line)?,
    };
    Some(truncate(&line, 140))
}

pub fn map_status(raw: &str, pending: usize) -> Status {
    if pending > 0 {
        return Status::Waiting;
    }
    match raw {
        "running" => Status::Working,
        "idle" => Status::Idle,
        "closed" => Status::Done,
        "error" => Status::Error,
        _ => Status::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_only_builds_read_and_open() {
        let cmds = [
            PaseoCmd::Ls,
            PaseoCmd::Inspect("a1".into()),
            PaseoCmd::Logs("a1".into()),
            PaseoCmd::Open("a1".into()),
            PaseoCmd::Reload,
        ];
        for c in &cmds {
            let a = c.args().unwrap();
            assert!(ALLOWED.contains(&a[0].as_str()), "{a:?}");
            assert!(!a.iter().any(|x| ["status", "send", "stop", "archive", "delete", "run"].contains(&x.as_str())));
        }
        assert_eq!(PaseoCmd::Open("a1".into()).args().unwrap()[..3], ["agent", "open", "a1"]);
    }

    #[test]
    fn ids_that_look_like_flags_are_rejected() {
        assert!(PaseoCmd::Inspect("--help".into()).args().is_none());
        assert!(PaseoCmd::Open("a; rm".into()).args().is_none());
        assert!(PaseoCmd::Logs(String::new()).args().is_none());
    }

    #[test]
    fn redacts_secret_and_urls() {
        let secret = "paseo://pair?code=FAKEFAKEFAKE123";
        let msg = format!("DAEMON_UNREACHABLE: connect {secret} failed; see https://example.test/x?y=1 or (wss://h:1/p)");
        let r = redact(&msg, &[secret]);
        assert!(!r.contains("FAKEFAKE"));
        assert!(!r.contains("example.test"));
        assert!(!r.contains("wss://"));
        assert!(r.starts_with("DAEMON_UNREACHABLE: connect [가림] failed; see [URL] or ([URL])"), "{r}");
        // A URL with a prefix glued on is still masked, the prefix kept.
        assert_eq!(redact("x=http://a.b/c", &[]), "x=[URL]");
    }

    #[test]
    fn parses_ls_and_filters_claude() {
        let j = r#"[
          {"id":"a1","shortId":"a1","name":"n","provider":"claude-work/claude-opus-5-5","status":"running","cwd":"~/p","created":"1 days ago","labels":{},"extra":1},
          {"id":"a2","provider":"opencode/x","status":"closed","cwd":"C:\\Users\\U\\p"},
          {"id":"a3","provider":"claude","status":"error","cwd":"C:\\Users\\U\\p","labels":{"crew":"frontend","orch":"x"}},
          {"id":"a4","provider":"claude","labels":["odd"]},
          {"broken":true}
        ]"#;
        let items = parse_ls(j).unwrap();
        assert_eq!(items.len(), 4, "an unexpected labels shape keeps the agent");
        let claude: Vec<_> = items.iter().filter(|i| is_claude(&i.provider)).map(|i| i.id.as_str()).collect();
        assert_eq!(claude, ["a1", "a3", "a4"]);
        let crew: Vec<_> = items.iter().map(|i| i.label("crew")).collect();
        assert_eq!(crew, [None, None, Some("frontend".into()), None]);
        assert_eq!(provider_base("claude-work/claude-opus-5-5"), "claude-work");
        assert!(parse_ls("not json").is_err());
        assert!(!is_claude("claudex"));
    }

    #[test]
    fn reads_parent_from_labels() {
        let j = r#"[
          {"id":"c1","labels":{"paseo.parent-agent-id":"p-1","paseo.parent-server-id":"srv_x"}},
          {"id":"c2","labels":{"lead":"p_2"}},
          {"id":"c3","labels":{"lead":"p-3","paseo.parent-agent-id":"p-1"}},
          {"id":"c4","labels":{"lead":"bad id!"}},
          {"id":"c5","labels":{"paseo.parent-agent-id":"c5"}},
          {"id":"c6"},
          {"id":"c7","labels":{"paseo.parent-agent-id":7}},
          {"id":"c8","labels":"odd"},
          {"id":"c9","labels":{"lead":""}},
          {"id":"c10","labels":{"paseo.parent-agent-id":"bad/id","lead":"p-10"}}
        ]"#;
        let items = parse_ls(j).unwrap();
        assert_eq!(items.len(), 10, "an odd label shape keeps the agent");
        let long = LsItem { labels: Some(serde_json::json!({"lead": "a".repeat(129)})), ..items[0].clone() };
        assert_eq!(long.parent(), None);
        let got: Vec<_> = items.iter().map(|i| i.parent()).collect();
        let want: Vec<Option<String>> = [Some("p-1"), Some("p_2"), Some("p-1"), None, None, None, None, None, None, Some("p-10")]
            .iter().map(|x| x.map(str::to_string)).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn parses_inspect_and_status() {
        let j = r#"{"Id":"a1","Provider":"claude","Model":"claude-opus-5-5","Status":"running","Archived":false,
          "UpdatedAt":"2026-11-27T16:36:02.058Z","PendingPermissions":[{"x":1}],"ParentAgentId":null,"Unknown":{}}"#;
        let i = parse_inspect(j).unwrap();
        assert_eq!(i.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(i.pending_permissions.as_ref().map(|v| v.len()), Some(1));
        assert_eq!(map_status("running", 1), Status::Waiting);
        assert_eq!(map_status("running", 0), Status::Working);
        assert_eq!(map_status("closed", 0), Status::Done);
        assert_eq!(map_status("error", 0), Status::Error);
        assert_eq!(map_status("whatever", 0), Status::Unknown);
    }

    #[test]
    fn task_line_from_logs() {
        let tool = r#"{"agentId":"a","items":[{"type":"user_message","text":"hi"},
          {"type":"tool_call","callId":"c","name":"Bash","status":"completed","error":null,"detail":{"type":"shell","command":"cargo test\nsecond","output":"..."}}]}"#;
        assert_eq!(current_task(tool).as_deref(), Some("Bash: cargo test"));
        let msg = r#"{"items":[{"type":"assistant_message","messageId":"m","text":"\n  빌드를 고쳤습니다.\n다음"}]}"#;
        assert_eq!(current_task(msg).as_deref(), Some("빌드를 고쳤습니다."));
        assert_eq!(current_task(r#"{"items":[]}"#), None);
        assert_eq!(current_task("garbage"), None);
    }

    #[test]
    fn error_text_reads_paseo_json_errors() {
        let j = "{\n  \"error\": {\n    \"code\": \"DAEMON_UNREACHABLE\",\n    \"message\": \"Cannot connect to daemon at paseo://pair?x=FAKESECRET1\"\n  }\n}";
        let t = error_text(j, "");
        assert!(t.starts_with("DAEMON_UNREACHABLE: Cannot connect"), "{t}");
        assert!(!redact(&t, &["paseo://pair?x=FAKESECRET1"]).contains("FAKESECRET1"));
        assert_eq!(error_text("plain failure\nmore", ""), "plain failure");
        assert_eq!(error_text("", ""), "오류");
    }

    #[test]
    fn missing_binary_is_an_error_not_a_panic() {
        let ep = Endpoint { host: "paseo://secret-value-xyz".into(), secret: true };
        let e = run("/nonexistent/paseo-bin", &ep, &PaseoCmd::Ls, Duration::from_secs(2)).err().unwrap();
        assert!(!e.contains("secret-value-xyz"));
    }
}
