#!/usr/bin/python3
"""Claude Code PreToolUse hook (Bash): the crew rules a machine can check.

worker     any subagent except lead and releaser, or a session on an orch/* branch:
           no push, merge, rebase, reset --hard, branch -D, no commit on main/master
read-only  reviewer, researcher, security, explorer: no git changes, no in-place edits
printer    any subagent or orch/* session: no network command to the 3D printer or its Pi
cad        no ssh, scp, sftp or rsync at all: it only makes files
everyone   no AI trailer in a commit or PR

Rules that need judgment (do only what the briefing says) stay in crew/*.md.
Self-check: python3 scripts/crew-guard.py --test
"""
import json
import os
import re
import subprocess
import sys

INTEGRATORS = {"lead", "releaser"}
READ_ONLY = {"reviewer", "researcher", "security", "explorer"}

GIT = r"\bgit\b(?:\s+-[cC]\s+\S+|\s+--[\w-]+(?:=\S+)?)*\s+"
WORKER = [
    (GIT + r"push\b", "푸시는 팀장만 합니다."),
    (GIT + r"merge\b|\bgh\s+pr\s+merge\b", "머지는 팀장만 합니다."),
    (GIT + r"rebase\b|" + GIT + r"reset\s+(?:\S+\s+)*--hard\b|" + GIT + r"branch\s+(?:\S+\s+)*-D\b",
     "히스토리 재작성, reset --hard, 브랜치 삭제는 팀장이 사용자 확인을 받고 합니다."),
    (GIT + r"(?:checkout|switch)\s+(?:\S+\s+)*(?:main|master)\s*(?:$|[;&|)\n])", "직원은 자기 브랜치에서만 일합니다."),
]
READ_ONLY_DENY = re.compile(
    GIT + r"(?:commit|add|push|merge|rebase|reset|restore|stash|apply|am|cherry-pick|revert|rm|mv|clean|checkout|switch)\b"
    r"|\bsed\s+(?:\S+\s+)*-i|\bperl\s+(?:\S+\s+)*-\w*i")
REMOTE = re.compile(r"\b(?:ssh|scp|sftp|rsync)\s")
NETWORK = re.compile(REMOTE.pattern + r"|\b(?:curl|wget|nc|telnet|python3?|node)\s")
# This repo is public, so the real printer addresses live in a local file, one per line.
HOSTS_FILE = os.path.expanduser("~/.claude/hooks/printer-hosts.txt")
TRAILER = re.compile(r"Co-Authored-By:[^\n]*(?:Claude|Anthropic)|Generated with[^\n]*Claude|noreply@anthropic\.com", re.I)
PUBLISH = re.compile(GIT + r"commit\b|\bgh\s+(?:pr|issue)\s+(?:create|edit|comment)\b")
HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1([^\n]*)\n.*?(?:\n[ \t]*\2[ \t]*(?=\n|$)|\Z)", re.S)
TAIL = " 우회하지 말고 여기서 멈춘 뒤, 남은 일을 보고에 적습니다."


def code_only(command):
    """Drop heredoc bodies and quoted text so a commit message that says "git push" passes."""
    text = HEREDOC.sub(lambda m: m.group(3) + "\n", command)
    # shortcut: quotes are kept whole when a shell runs a string, split them when that misfires
    if re.search(r"\b(?:ba|z)?sh\s+-\w*c\b|\beval\b", text):
        return text
    return re.sub(r"'[^']*'|\"(?:\\.|[^\"\\])*\"", "''", text)


def branch(cwd):
    try:
        return subprocess.run(["git", "-C", cwd, "branch", "--show-current"],
                              capture_output=True, text=True, timeout=3).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def printer_hosts():
    try:
        with open(HOSTS_FILE, encoding="utf-8") as file:
            lines = [line.strip() for line in file]
    except OSError:
        lines = []
    return ["octopi"] + [line for line in lines if line and not line.startswith("#")]


def names_printer(command, hosts):
    return any(re.search(r"(?<![\w.-])" + re.escape(host) + r"(?![\w-])", command) for host in hosts)


def decide(command, agent="", subagent=False, current="", hosts=("octopi",)):
    """Return the denial text, or None to let the command run."""
    code = code_only(command)
    if PUBLISH.search(code) and TRAILER.search(command):
        return "커밋과 PR에 AI 흔적(Co-Authored-By, Generated with)을 넣지 않습니다. 그 줄을 빼고 다시 합니다."
    if agent in READ_ONLY and READ_ONLY_DENY.search(code):
        return "%s 직원은 읽기만 합니다. 고칠 것은 보고에 적습니다.%s" % (agent, TAIL)
    worker = subagent or current.startswith("orch/")
    if worker and NETWORK.search(code) and names_printer(command, hosts):
        return "3D 프린터와 파이는 직원이 건드리지 않습니다. 출력은 사용자가 시작합니다." + TAIL
    if agent == "cad" and REMOTE.search(code):
        return "cad 직원은 다른 컴퓨터에 접속하지 않습니다. 파일까지만 만듭니다." + TAIL
    if agent in INTEGRATORS or not worker:
        return None
    for pattern, why in WORKER:
        if re.search(pattern, code):
            return why + TAIL
    if current in ("main", "master") and re.search(GIT + r"commit\b", code):
        return "직원은 main에 커밋하지 않습니다. 변경을 그대로 두고 보고하면 팀장이 커밋합니다." + TAIL
    return None


def main():
    try:
        event = json.load(sys.stdin)
        command = event.get("tool_input", {}).get("command", "")
        if event.get("tool_name") != "Bash" or not (
                re.search(r"\bgit\b|\bgh\b|\bsed\b|\bperl\b", command) or NETWORK.search(command)):
            return
        reason = decide(command, event.get("agent_type") or "", bool(event.get("agent_id")),
                        branch(event.get("cwd") or "."), printer_hosts())
    except Exception as error:  # a bug here must not stop all work
        print("crew-guard hook error: %r" % error, file=sys.stderr)
        return
    if reason:
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }}, ensure_ascii=False))


def test():
    worker = dict(agent="builder", subagent=True, current="orch/x-1")
    assert decide("git push origin HEAD", **worker)
    assert decide("cd a && git -C b merge main", **worker)
    assert decide("git reset --hard HEAD~1", **worker)
    assert decide("git checkout main && git pull", **worker)
    assert decide("bash -c 'git push'", **worker)
    assert decide("git commit -m x", agent="builder", subagent=True, current="main")
    assert decide("git push", current="orch/x-1"), "Paseo worker: no agent, orch branch"
    assert not decide("git commit -m 'Explain git push and merge rules'", **worker)
    assert not decide("git commit -F - <<'EOF'\nDo not git push here\nEOF", **worker)
    assert not decide("git diff main...HEAD && git log main --oneline", **worker)
    assert not decide("git checkout -b orch/x-2", **worker)
    assert not decide("git push", agent="releaser", subagent=True, current="orch/x-1")
    assert not decide("git push && git merge x", current="main"), "the lead session is free"
    assert decide("git add -A && git commit -m x", agent="reviewer", subagent=True)
    assert decide("sed -i '' s/a/b/ f.rs", agent="explorer", subagent=True)
    assert not decide("git diff HEAD~1 && git log -3 && sed -n 1,9p f", agent="reviewer", subagent=True)
    assert decide("git commit -m \"x\n\nCo-Authored-By: Claude <noreply@anthropic.com>\"", current="main")
    assert not decide("git commit -m 'Read Claude Code transcripts'", current="main")
    hosts = ["octopi", "print.example.com", "192.0.2.5"]
    cad = dict(agent="cad", subagent=True, current="main", hosts=hosts)
    assert decide("ssh pi@192.0.2.5 'ls'", **cad)
    assert decide("curl -X POST \"http://octopi.local/api/job\" -d '{}'", **cad)
    assert decide("curl https://print.example.com/api/job", hosts=hosts, **worker)
    assert decide("curl http://192.0.2.5/api/job", agent="releaser", subagent=True, hosts=hosts)
    assert decide("scp part.stl me@home.example.com:", **cad)
    assert not decide("scp x me@home.example.com:", **worker), "only cad is kept off the home server"
    assert not decide("uv run ~/.claude/skills/print-prep/scripts/printability.py part.stl --printer ENDER5", **cad)
    assert not decide("grep -rn octopi.local docs", **cad)
    assert not decide("curl http://octopi.local/api/version", current="main", hosts=hosts), "the user's own session is free"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
