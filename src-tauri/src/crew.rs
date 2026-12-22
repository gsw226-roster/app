//! Crew: Claude Code agent definitions from the app repo's `crew/*.md`, embedded at build time.
//! roster shows which crew member a session ran as, and installs the definitions into
//! `~/.claude/agents/roster/`, the only place this module writes. Writes go through
//! `preview` then `apply(plan)`, like `accounts.rs`.
use crate::accounts::fingerprint;
use crate::statusline::{write_backup, write_if_unchanged};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/crew_files.rs"));
}

/// A parsed definition. `text` is the file as shipped, installed byte for byte.
#[derive(Clone, Debug, PartialEq)]
pub struct Def {
    pub id: String,
    pub display_name: String,
    pub role: String,
    pub avatar: String,
    pub description: String,
    pub model: Option<String>,
    pub skills: Vec<String>,
    pub tools: Vec<String>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Installed {
    Installed,
    Missing,
    /// A file is there with other bytes (edited by the user, or an older definition).
    Different,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub display_name: String,
    pub role: String,
    pub avatar: String,
    pub description: String,
    pub model: Option<String>,
    pub skills: Vec<String>,
    pub tools: Vec<String>,
    pub installed: Installed,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        let mut out = String::new();
        let mut it = v[1..v.len() - 1].chars();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        }
        return out;
    }
    if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        return v[1..v.len() - 1].replace("''", "'");
    }
    v.to_string()
}

/// `a, b`, `[a, b]` or a `- item` block, as a list.
fn list(inline: &str, items: &[String]) -> Vec<String> {
    if !items.is_empty() {
        return items.to_vec();
    }
    let s = inline.trim().trim_start_matches('[').trim_end_matches(']');
    s.split(',').map(unquote).filter(|x| !x.is_empty()).collect()
}

/// The frontmatter of a definition: top-level `key: value` lines, each optionally followed by
/// `- item` lines. Only strings and string lists, which is all the crew files use.
fn frontmatter(text: &str) -> Option<Vec<(String, String, Vec<String>)>> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut out: Vec<(String, String, Vec<String>)> = vec![];
    for line in lines {
        let line = line.trim_end();
        if line == "---" {
            return Some(out);
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with([' ', '\t']) || line.starts_with('-') {
            let item = line.trim_start().strip_prefix('-')?;
            out.last_mut()?.2.push(unquote(item));
            continue;
        }
        let (k, v) = line.split_once(':')?;
        out.push((k.trim().to_string(), v.trim().to_string(), vec![]));
    }
    None
}

pub fn parse(stem: &str, text: &str) -> Option<Def> {
    let fm = frontmatter(text)?;
    let get = |k: &str| fm.iter().find(|x| x.0 == k);
    let s = |k: &str| get(k).map(|x| unquote(&x.1)).filter(|v| !v.is_empty());
    let l = |k: &str| get(k).map(|x| list(&x.1, &x.2)).unwrap_or_default();
    let id = s("name")?;
    if id != stem || !valid_id(&id) {
        return None;
    }
    Some(Def {
        display_name: s("displayName")?,
        role: s("role")?,
        avatar: s("avatar")?,
        description: s("description")?,
        model: s("model"),
        skills: l("useSkills"),
        tools: l("tools"),
        text: text.to_string(),
        id,
    })
}

fn parse_all(files: &[(&str, &[u8])]) -> Vec<Def> {
    let mut out: Vec<Def> = vec![];
    for (stem, bytes) in files {
        match std::str::from_utf8(bytes).ok().and_then(|t| parse(stem, t)) {
            Some(d) if !out.iter().any(|x| x.id == d.id) => out.push(d),
            _ => eprintln!("직원 정의를 읽지 못해 건너뜁니다: {stem}.md"),
        }
    }
    out
}

/// Definitions built into this app. Parsed once.
pub fn defs() -> &'static [Def] {
    static DEFS: std::sync::OnceLock<Vec<Def>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| parse_all(embedded::FILES))
}

pub fn is_member(id: &str) -> bool {
    defs().iter().any(|d| d.id == id)
}

// ---- install ----

fn agents_link(home: &Path) -> PathBuf {
    home.join(".claude").join("agents")
}

/// `~/.claude/agents` with a symlink (or Windows junction) resolved, and whether it exists.
fn agents_dir(home: &Path) -> Result<(PathBuf, bool), String> {
    let p = agents_link(home);
    match fs::symlink_metadata(&p) {
        Err(_) => Ok((p, false)),
        Ok(m) if m.file_type().is_symlink() => {
            let real = fs::canonicalize(&p).map_err(|_| format!("{} 링크가 가리키는 폴더가 없습니다", p.display()))?;
            if real.is_dir() { Ok((real, true)) } else { Err(format!("{} 이(가) 폴더가 아닙니다", p.display())) }
        }
        Ok(m) if m.is_dir() => Ok((p, true)),
        Ok(_) => Err(format!("{} 이(가) 폴더가 아닙니다", p.display())),
    }
}

/// The roster folder inside the agents folder. Only a real folder (not a link) is used.
fn roster_dir(home: &Path) -> Result<(PathBuf, bool, bool), String> {
    let (agents, agents_exists) = agents_dir(home)?;
    let dir = agents.join("roster");
    match fs::symlink_metadata(&dir) {
        Err(_) => Ok((dir, agents_exists, false)),
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => Ok((dir, agents_exists, true)),
        Ok(_) => Err(format!("{} 이(가) 일반 폴더가 아니라 쓰지 않습니다", dir.display())),
    }
}

enum Found {
    Missing,
    Same,
    Other(Vec<u8>),
    /// A link or folder where the file should be. Never written through.
    NotFile,
}

fn found(path: &Path, want: &[u8]) -> Found {
    match fs::symlink_metadata(path) {
        Err(_) => Found::Missing,
        Ok(m) if !m.is_file() => Found::NotFile,
        Ok(_) => match fs::read(path) {
            Ok(b) if b == want => Found::Same,
            Ok(b) => Found::Other(b),
            Err(_) => Found::NotFile,
        },
    }
}

fn state(home: &Path, d: &Def) -> Installed {
    let Ok((dir, _, true)) = roster_dir(home) else { return Installed::Missing };
    match found(&dir.join(format!("{}.md", d.id)), d.text.as_bytes()) {
        Found::Missing => Installed::Missing,
        Found::Same => Installed::Installed,
        Found::Other(_) | Found::NotFile => Installed::Different,
    }
}

fn members_of(defs: &[Def], home: &Path) -> Vec<Member> {
    defs.iter()
        .map(|d| Member {
            id: d.id.clone(),
            display_name: d.display_name.clone(),
            role: d.role.clone(),
            avatar: d.avatar.clone(),
            description: d.description.clone(),
            model: d.model.clone(),
            skills: d.skills.clone(),
            tools: d.tools.clone(),
            installed: state(home, d),
        })
        .collect()
}

pub fn members(home: &Path) -> Vec<Member> {
    members_of(defs(), home)
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Request {
    Install,
    Remove,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// `create` (folder), `write` (new file), `overwrite` (backed up first), `skip` (already
    /// the same), `remove` (file or now-empty folder), `keep` (edited, left in place).
    pub action: String,
    pub path: String,
    /// Fingerprint of the file found at preview time, so a later edit invalidates the plan.
    pub before: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub request: Request,
    pub changes: Vec<Change>,
}

fn change(action: &str, path: &Path, before: Option<&[u8]>) -> Change {
    Change { action: action.into(), path: path.display().to_string(), before: before.map(fingerprint) }
}

pub fn preview(req: Request, home: &Path) -> Result<Plan, String> {
    plan(req, defs(), home)
}

fn plan(req: Request, defs: &[Def], home: &Path) -> Result<Plan, String> {
    if defs.is_empty() {
        return Err("앱에 들어 있는 직원 정의가 없습니다".into());
    }
    let (dir, agents_exists, dir_exists) = roster_dir(home)?;
    let mut p = Plan { request: req, changes: vec![] };
    match req {
        Request::Install => {
            if !home.join(".claude").is_dir() {
                return Err("~/.claude 폴더가 없습니다".into());
            }
            if !agents_exists {
                p.changes.push(change("create", dir.parent().unwrap_or(&dir), None));
            }
            if !dir_exists {
                p.changes.push(change("create", &dir, None));
            }
            for d in defs {
                let f = dir.join(format!("{}.md", d.id));
                p.changes.push(match found(&f, d.text.as_bytes()) {
                    Found::Missing => change("write", &f, None),
                    Found::Same => change("skip", &f, None),
                    Found::Other(b) => change("overwrite", &f, Some(&b)),
                    Found::NotFile => return Err(format!("{} 이(가) 일반 파일이 아니라 쓰지 않습니다", f.display())),
                });
            }
        }
        Request::Remove => {
            if !dir_exists {
                return Err("설치된 직원이 없습니다".into());
            }
            let mut removed = 0;
            for d in defs {
                let f = dir.join(format!("{}.md", d.id));
                match found(&f, d.text.as_bytes()) {
                    Found::Missing => {}
                    Found::Same => {
                        removed += 1;
                        p.changes.push(change("remove", &f, None));
                    }
                    Found::Other(b) => p.changes.push(change("keep", &f, Some(&b))),
                    Found::NotFile => p.changes.push(change("keep", &f, None)),
                }
            }
            let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?.count();
            if entries == removed {
                p.changes.push(change("remove", &dir, None));
            }
        }
    }
    Ok(p)
}

/// Runs a plan the user confirmed. Returns a short message for the screen.
pub fn apply(confirmed: &Plan, home: &Path) -> Result<String, String> {
    apply_with(confirmed, defs(), home)
}

fn apply_with(confirmed: &Plan, defs: &[Def], home: &Path) -> Result<String, String> {
    let fresh = plan(confirmed.request, defs, home)?;
    if fresh != *confirmed {
        return Err("미리보기 뒤에 내용이 바뀌었습니다. 미리보기를 다시 열어 주세요".into());
    }
    let text_for = |path: &Path| {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        defs.iter().find(|d| d.id == stem).map(|d| d.text.as_bytes())
    };
    let fail = |c: &Change, e: String| format!("{} 에서 멈췄습니다: {e}", c.path);
    let count = |a: &str| fresh.changes.iter().filter(|c| c.action == a && c.path.ends_with(".md")).count();
    for c in &fresh.changes {
        let path = Path::new(&c.path);
        match c.action.as_str() {
            "create" => fs::create_dir(path).map_err(|e| fail(c, e.to_string()))?,
            "write" => {
                let text = text_for(path).ok_or("내부 오류")?;
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, text))
                    .map_err(|e| fail(c, e.to_string()))?;
            }
            "overwrite" => {
                let text = text_for(path).ok_or("내부 오류")?;
                let before = fs::read(path).map_err(|e| fail(c, e.to_string()))?;
                write_backup(path, &before).map_err(|e| fail(c, e))?;
                write_if_unchanged(path, &before, text).map_err(|e| fail(c, e))?;
            }
            "remove" if path.extension().is_some_and(|x| x == "md") => {
                // Checked again right before removing: only the exact bytes roster installed.
                if fs::read(path).ok().as_deref() == text_for(path) {
                    fs::remove_file(path).map_err(|e| fail(c, e.to_string()))?;
                }
            }
            // Never recursive: fails if anything appeared in the folder meanwhile.
            "remove" => fs::remove_dir(path).map_err(|e| fail(c, e.to_string()))?,
            _ => {}
        }
    }
    Ok(match fresh.request {
        Request::Install => {
            let (w, o) = (count("write"), count("overwrite"));
            let backed = if o > 0 { format!(" 다른 내용이던 {o}개는 같은 폴더에 백업하고 덮어썼습니다.") } else { String::new() };
            format!("직원 {}명을 설치했습니다.{backed}", w + o)
        }
        Request::Remove => {
            let kept: Vec<&str> = fresh
                .changes
                .iter()
                .filter(|c| c.action == "keep")
                .filter_map(|c| Path::new(&c.path).file_name().and_then(|n| n.to_str()))
                .collect();
            let note = if kept.is_empty() { String::new() } else { format!(" 고친 파일은 남겼습니다: {}", kept.join(", ")) };
            format!("직원 {}명을 지웠습니다.{note}", count("remove"))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::tests::TempDir;

    const A: &str = "---\nname: fake-a\ndescription: \"가짜 \\\"설명\\\": 콜론 포함\"\ndisplayName: 가\nrole: 가짜 직무\navatar: star\nmodel: opus\nuseSkills:\n  - skill-one\n  - \"skill-two\"\ntools: Read, Grep, Glob\ncolor: purple\nunknownKey: whatever\n---\n가짜 본문.\n";
    const B: &str = "---\r\nname: fake-b\r\ndescription: 'b 설명'\r\ndisplayName: 나\r\nrole: 다른 직무\r\navatar: bear\r\ntools: [Read, Bash]\r\n---\r\n";

    fn two() -> Vec<Def> {
        parse_all(&[("fake-a", A.as_bytes()), ("fake-b", B.as_bytes())])
    }

    #[test]
    fn parses_quotes_lists_and_optional_keys() {
        let a = parse("fake-a", A).unwrap();
        assert_eq!(a.description, "가짜 \"설명\": 콜론 포함");
        assert_eq!((a.display_name.as_str(), a.role.as_str(), a.avatar.as_str()), ("가", "가짜 직무", "star"));
        assert_eq!(a.model.as_deref(), Some("opus"));
        assert_eq!(a.skills, ["skill-one", "skill-two"]);
        assert_eq!(a.tools, ["Read", "Grep", "Glob"]);
        assert_eq!(a.text, A);
        let b = parse("fake-b", B).unwrap();
        assert_eq!((b.description.as_str(), b.model.clone(), b.skills.len()), ("b 설명", None, 0));
        assert_eq!(b.tools, ["Read", "Bash"]);
    }

    #[test]
    fn bad_files_are_skipped() {
        let no_role = A.replace("role: 가짜 직무\n", "");
        let unclosed = A.replace("---\n가짜", "가짜");
        for bad in ["", "no frontmatter", &no_role, &unclosed, "---\nname: Fake_A\n---\n", "---\n  - orphan\n---\n"] {
            assert!(parse("fake-a", bad).is_none(), "{bad:?}");
        }
        assert!(parse("other-name", A).is_none(), "name must match the file");
        let got = parse_all(&[("fake-a", A.as_bytes()), ("x", b"\xff\xfe"), ("y", b"---\n---\n"), ("fake-b", B.as_bytes())]);
        assert_eq!(got.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["fake-a", "fake-b"]);
    }

    #[test]
    fn embedded_definitions_all_parse() {
        // Every file in crew/ must parse; a broken one would silently drop a member.
        assert_eq!(defs().len(), embedded::FILES.len());
        for d in defs() {
            // Claude Code loads every listed skill in full at each spawn, so crew files name them
            // under `useSkills` (only roster reads it) and the member reads the file when needed.
            assert!(!d.text.contains("\nskills:"), "{} preloads skills", d.id);
            // The Skill tool lists every installed skill (about 11k tokens per spawn). Only the lead keeps it.
            let denied = d.text.lines().any(|l| l.starts_with("disallowedTools:") && l.contains("Skill"));
            let skill_off = if d.tools.is_empty() { denied } else { !d.tools.iter().any(|t| t == "Skill") };
            assert!(d.id == "lead" || skill_off, "{} has the Skill tool", d.id);
            assert!(d.description.chars().count() <= 80, "{} description goes into every session", d.id);
        }
    }

    fn write(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    /// Fake home with `~/.claude/agents` holding someone else's definition.
    fn home() -> TempDir {
        let t = TempDir::new("crew");
        write(&t.0.join(".claude/agents/other.md"), "not ours");
        t
    }

    /// Every file under `dir` with its bytes, for before/after comparisons.
    fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = vec![];
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                let m = fs::symlink_metadata(&p).unwrap();
                if m.is_dir() {
                    out.push((p.clone(), vec![]));
                    stack.push(p);
                } else {
                    out.push((p.clone(), fs::read(&p).unwrap_or_default()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn install_writes_only_roster_folder_and_remove_restores() {
        let t = home();
        let (h, defs) = (&t.0, two());
        let before = tree(h);
        let p = plan(Request::Install, &defs, h).unwrap();
        assert_eq!(tree(h), before, "preview writes nothing");
        let dir = h.join(".claude/agents/roster");
        let acts: Vec<_> = p.changes.iter().map(|c| (c.action.as_str(), c.path.clone())).collect();
        assert_eq!(acts[0], ("create", dir.display().to_string()));
        assert_eq!(acts[1].0, "write");
        assert_eq!(members_of(&defs, h)[0].installed, Installed::Missing);
        assert!(apply_with(&p, &defs, h).unwrap().starts_with("직원 2명을 설치했습니다."));
        assert_eq!(fs::read_to_string(dir.join("fake-a.md")).unwrap(), A);
        assert_eq!(fs::read_to_string(dir.join("fake-b.md")).unwrap(), B);
        let outside: Vec<_> = tree(h).into_iter().filter(|(p, _)| !p.starts_with(&dir)).collect();
        assert_eq!(outside, before, "nothing outside agents/roster changed");
        assert!(members_of(&defs, h).iter().all(|m| m.installed == Installed::Installed));
        // The same plan cannot run twice, and a fresh one only skips.
        assert!(apply_with(&p, &defs, h).is_err());
        assert!(plan(Request::Install, &defs, h).unwrap().changes.iter().all(|c| c.action == "skip"));

        let r = plan(Request::Remove, &defs, h).unwrap();
        assert_eq!(r.changes.last().unwrap(), &change("remove", &dir, None));
        apply_with(&r, &defs, h).unwrap();
        assert_eq!(tree(h), before, "back to how it was");
    }

    #[test]
    fn writes_need_the_confirmed_plan() {
        let t = home();
        let (h, defs) = (&t.0, two());
        let before = tree(h);
        let forged = Plan { request: Request::Install, changes: vec![] };
        assert!(apply_with(&forged, &defs, h).is_err());
        let p = plan(Request::Install, &defs, h).unwrap();
        // Something changed after the preview: refuse and write nothing.
        write(&h.join(".claude/agents/roster/fake-a.md"), "made after preview");
        assert!(apply_with(&p, &defs, h).is_err());
        assert_eq!(fs::read_to_string(h.join(".claude/agents/roster/fake-a.md")).unwrap(), "made after preview");
        assert!(!h.join(".claude/agents/roster/fake-b.md").exists());
        fs::remove_dir_all(h.join(".claude/agents/roster")).unwrap();
        assert_eq!(tree(h), before);
        // An overwrite preview goes stale when the file is edited again.
        write(&h.join(".claude/agents/roster/fake-a.md"), "v1");
        let p = plan(Request::Install, &defs, h).unwrap();
        write(&h.join(".claude/agents/roster/fake-a.md"), "v2");
        assert!(apply_with(&p, &defs, h).is_err());
    }

    #[test]
    fn overwrite_backs_up_and_remove_keeps_edited_files() {
        let t = home();
        let (h, defs) = (&t.0, two());
        let dir = h.join(".claude/agents/roster");
        write(&dir.join("fake-a.md"), "user version");
        assert_eq!(members_of(&defs, h)[0].installed, Installed::Different);
        let p = plan(Request::Install, &defs, h).unwrap();
        assert_eq!(p.changes[0].action, "overwrite");
        assert!(p.changes[0].before.is_some());
        let msg = apply_with(&p, &defs, h).unwrap();
        assert!(msg.contains("1개는 같은 폴더에 백업"), "{msg}");
        let backups: Vec<_> = fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("fake-a.md.before-roster-")).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(backups[0].path()).unwrap(), "user version");
        assert_eq!(fs::read_to_string(dir.join("fake-a.md")).unwrap(), A);

        // The user edits one installed file; remove leaves it, the backup, and the folder.
        fs::write(dir.join("fake-b.md"), "edited by hand").unwrap();
        let r = plan(Request::Remove, &defs, h).unwrap();
        let acts: Vec<_> = r.changes.iter().map(|c| c.action.as_str()).collect();
        assert_eq!(acts, ["remove", "keep"]);
        assert_eq!(apply_with(&r, &defs, h).unwrap(), "직원 1명을 지웠습니다. 고친 파일은 남겼습니다: fake-b.md");
        assert!(!dir.join("fake-a.md").exists());
        assert_eq!(fs::read_to_string(dir.join("fake-b.md")).unwrap(), "edited by hand");
        assert!(backups[0].path().exists());
        assert_eq!(fs::read_to_string(h.join(".claude/agents/other.md")).unwrap(), "not ours");
    }

    #[test]
    fn creates_missing_agents_folder_and_needs_claude_folder() {
        let t = TempDir::new("crew-empty");
        let defs = two();
        assert!(plan(Request::Install, &defs, &t.0).is_err(), "no ~/.claude");
        fs::create_dir(t.0.join(".claude")).unwrap();
        let p = plan(Request::Install, &defs, &t.0).unwrap();
        assert_eq!(p.changes[0], change("create", &t.0.join(".claude/agents"), None));
        assert_eq!(p.changes[1], change("create", &t.0.join(".claude/agents/roster"), None));
        apply_with(&p, &defs, &t.0).unwrap();
        assert!(t.0.join(".claude/agents/roster/fake-b.md").is_file());
        assert!(plan(Request::Remove, &[], &t.0).is_err(), "no definitions, nothing to do");
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_symlinked_agents_folder_and_refuses_links_inside() {
        let t = TempDir::new("crew-link");
        let h = &t.0;
        write(&h.join("shared-agents/other.md"), "not ours");
        fs::create_dir(h.join(".claude")).unwrap();
        std::os::unix::fs::symlink(h.join("shared-agents"), h.join(".claude/agents")).unwrap();
        let defs = two();
        let p = plan(Request::Install, &defs, h).unwrap();
        assert_eq!(p.changes[0], change("create", &h.join("shared-agents/roster"), None));
        apply_with(&p, &defs, h).unwrap();
        assert!(fs::symlink_metadata(h.join(".claude/agents")).unwrap().file_type().is_symlink(), "link kept");
        assert_eq!(fs::read_to_string(h.join("shared-agents/roster/fake-a.md")).unwrap(), A);
        apply_with(&plan(Request::Remove, &defs, h).unwrap(), &defs, h).unwrap();
        assert!(!h.join("shared-agents/roster").exists());
        assert_eq!(fs::read_to_string(h.join("shared-agents/other.md")).unwrap(), "not ours");

        // A link where a definition goes, or a linked roster folder, is never written through.
        fs::create_dir(h.join("shared-agents/roster")).unwrap();
        std::os::unix::fs::symlink(h.join("shared-agents/other.md"), h.join("shared-agents/roster/fake-a.md")).unwrap();
        assert!(plan(Request::Install, &defs, h).is_err());
        assert_eq!(plan(Request::Remove, &defs, h).unwrap().changes, [change("keep", &h.join("shared-agents/roster/fake-a.md"), None)]);
        fs::remove_file(h.join("shared-agents/roster/fake-a.md")).unwrap();
        fs::remove_dir(h.join("shared-agents/roster")).unwrap();
        std::os::unix::fs::symlink(h.join("shared-agents"), h.join("shared-agents/roster")).unwrap();
        assert!(plan(Request::Install, &defs, h).is_err());
        assert_eq!(fs::read_to_string(h.join("shared-agents/other.md")).unwrap(), "not ours");
    }
}
