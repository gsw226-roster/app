import type { Account, Host, Session, Status, Subagent, UsageWindow } from "./types";

export const RECENT_MS = 24 * 60 * 60 * 1000;

export interface Folder {
  path: string;
  label: string;
  sessions: Session[];
}

export interface HostNode {
  host: Host;
  folders: Folder[];
  shown: number;
  /** Paseo agents, comparable with `paseo ls -a -g`. */
  paseo: number;
  /** Sessions outside Paseo, found in local Claude files. */
  terminal: number;
}

const ACTIVE: Status[] = ["working", "waiting"];

/** Running/waiting, or active in the last 24 h. Unknown activity time is shown rather than hidden. */
export function isVisible(s: Session, showArchived: boolean, now: number): boolean {
  if (showArchived) return true;
  if (s.archived) return false;
  if (ACTIVE.includes(s.status)) return true;
  if (s.updatedAt == null) return true;
  return now - s.updatedAt < RECENT_MS;
}

/** Last path segment, for both `/` and `\` paths. */
export function folderLabel(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

const RANK: Partial<Record<Status, number>> = { waiting: 0, error: 1, working: 2 };

/** Waiting first, then errors, then working, then the rest. */
export function rank(s: { status: Status }): number {
  return RANK[s.status] ?? 3;
}

export function bySessionOrder(a: Session, b: Session): number {
  return rank(a) - rank(b) || (b.updatedAt ?? 0) - (a.updatedAt ?? 0);
}

export function buildTree(hosts: Host[], showArchived: boolean, now: number): HostNode[] {
  return hosts.map((host) => {
    const visible = host.sessions.filter((s) => isVisible(s, showArchived, now));
    const byPath = new Map<string, Session[]>();
    for (const s of visible) {
      const list = byPath.get(s.cwd) ?? [];
      list.push(s);
      byPath.set(s.cwd, list);
    }
    const folders = [...byPath.entries()].map(([path, sessions]) => ({
      path,
      label: folderLabel(path),
      sessions: sessions.sort(bySessionOrder),
    }));
    // Sessions are sorted, so the first one carries the folder's rank and latest activity.
    folders.sort((a, b) => bySessionOrder(a.sessions[0], b.sessions[0]));
    const paseo = host.sessions.filter((s) => s.source === "paseo").length;
    return { host, folders, shown: visible.length, paseo, terminal: host.sessions.length - paseo };
  });
}

/** Top bar counts of shown sessions that are waiting for the user, failed, or working. */
export function attentionCounts(nodes: HostNode[]): { waiting: number; error: number; working: number } {
  const all = nodes.flatMap((n) => n.folders.flatMap((f) => f.sessions));
  const count = (st: Status) => all.filter((s) => s.status === st).length;
  return { waiting: count("waiting"), error: count("error"), working: count("working") };
}

/** `claude-opus-5-5` -> `opus 5.5`. Short names (`haiku`) and unknown forms stay as they are. */
export function shortModel(model: string): string {
  const m = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?$/.exec(model);
  if (!m) return model;
  return `${m[1]} ${m[2]}${m[3] ? `.${m[3]}` : ""}`;
}

/** Home folder of a host, from its account folders (`~/.claude`, `~/.claude-work`). */
export function homeDir(accounts: { configDir: string }[]): string | null {
  for (const a of accounts) {
    const m = /^(.*?)[\\/]+\.claude[^\\/]*[\\/]*$/.exec(a.configDir);
    if (m && m[1]) return m[1];
  }
  return null;
}

/** Parent folder of `path` with the home prefix as `~`, or null when the folder is the root or home itself. */
export function parentLabel(path: string, home: string | null): string | null {
  const trimmed = path.replace(/[\\/]+$/, "");
  const cut = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (cut <= 0) return null;
  const parent = trimmed.slice(0, cut);
  if (!home) return parent;
  const win = /^[a-z]:/i.test(home);
  const same = win ? parent.toLowerCase().startsWith(home.toLowerCase()) : parent.startsWith(home);
  const rest = parent.slice(home.length);
  if (!same || (rest && !/^[\\/]/.test(rest))) return parent;
  return `~${rest}`;
}

/** What a session row calls the session: its name, else its current task, else what kind it is. */
export function sessionTitle(s: Session): { text: string; named: boolean } {
  if (s.name) return { text: s.name, named: true };
  if (s.task) return { text: s.task, named: false };
  return { text: s.source === "local" ? "터미널 세션" : "이름 없는 세션", named: false };
}

/** Subagents shown while the list is folded: the ones that still need watching. */
export function liveSubagents(subs: Subagent[]): Subagent[] {
  return subs.filter((x) => rank(x) < 3);
}

/** "서브에이전트 11개 · 작업 중 1개". */
export function subagentSummary(subs: Subagent[]): string {
  const parts = [`서브에이전트 ${subs.length}개`];
  for (const st of ["waiting", "error", "working"] as const) {
    const n = subs.filter((x) => x.status === st).length;
    if (n) parts.push(`${STATUS_LABEL[st]} ${n}개`);
  }
  return parts.join(" · ");
}

/** "방금 전 기준", "N분 전 기준", "N시간 전 기준", "N일 전 기준". */
export function agoLabel(at: number, now: number): string {
  const min = Math.floor(Math.max(0, now - at) / 60000);
  if (min < 1) return "방금 전 기준";
  if (min < 60) return `${min}분 전 기준`;
  const h = Math.floor(min / 60);
  if (h < 24) return `${h}시간 전 기준`;
  return `${Math.floor(h / 24)}일 전 기준`;
}

/** "동기화 N분 전 기준" for a host whose terminal sessions and usage come from its sync file. */
export function syncLabel(writtenAt: number, now: number): string {
  return `동기화 ${agoLabel(writtenAt, now)}`;
}

/** Count line of a host header. A disconnected host can still list sessions from its sync file. */
export function hostCountLabel(n: HostNode): string {
  const { host, shown, paseo, terminal } = n;
  const term = terminal ? ` · 터미널 ${terminal}개` : "";
  if (host.connected) return `${shown}개 표시 · Paseo ${paseo}개${term}`;
  if (host.error === "확인 중") return "확인 중";
  return `연결 안 됨${term}`;
}

export function percentLabel(w: UsageWindow | null | undefined): string {
  if (!w) return "정보 없음";
  return `${Math.round(w.usedPercentage)}%`;
}

export function resetLabel(w: UsageWindow | null | undefined, now: number): string | null {
  if (!w?.resetsAt) return null;
  if (w.resetsAt <= now) return "초기화 지남";
  const d = new Date(w.resetsAt);
  const time = d.toLocaleTimeString("ko-KR", { hour: "2-digit", minute: "2-digit", hour12: false });
  const sameDay = new Date(now).toDateString() === d.toDateString();
  return sameDay ? `${time} 초기화` : `${d.getMonth() + 1}월 ${d.getDate()}일 ${time} 초기화`;
}

export const STATUS_LABEL: Record<Status, string> = {
  working: "작업 중",
  waiting: "입력/승인 대기",
  done: "완료",
  idle: "유휴",
  error: "오류",
  unknown: "알 수 없음",
};

export function statusText(s: { status: Status; statusRaw?: string }): string {
  if (s.status === "unknown" && s.statusRaw) return s.statusRaw;
  return STATUS_LABEL[s.status];
}

function shellQuote(s: string): string {
  return `'${s.replace(/'/g, `'\\''`)}'`;
}

/** Folder plus resume command for a session outside Paseo, keeping its account folder. */
export function resumeCommand(s: Session, accounts: Account[]): string {
  const acc = accounts.find((a) => a.label === s.account);
  // `main` is the default folder (~/.claude), which needs no CLAUDE_CONFIG_DIR.
  const env = !acc || acc.label === "main" ? "" : `CLAUDE_CONFIG_DIR=${shellQuote(acc.configDir)} `;
  return `cd ${shellQuote(s.cwd)} && ${env}claude --resume ${s.sessionId ?? s.key}`;
}
