import type { Account, Host, Session, Status, Subagent, UsageWindow } from "./types";

export const RECENT_MS = 24 * 60 * 60 * 1000;

/** A session with the host it runs on, which can differ from the host whose project shows it. */
export interface Row {
  s: Session;
  host: Host;
}

export interface Project {
  path: string;
  label: string;
  lead: Row;
  /** The lead is archived, the archive toggle is off, and it is shown only because members are. */
  leadOutside: boolean;
  /** The project's other shown sessions, in session order. */
  members: Row[];
}

export interface HostNode {
  host: Host;
  projects: Project[];
  /** Shown sessions running on this host, wherever their project is. */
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

/** Each row's parent within the snapshot. Parents not in the snapshot count as none; a cycle is cut at its smallest key. */
function linkParents(rows: Row[]): Map<Row, Row | null> {
  const byKey = new Map<string, Row>();
  for (const r of rows) if (!byKey.has(r.s.key)) byKey.set(r.s.key, r);
  const parent = new Map<Row, Row | null>();
  for (const r of rows) {
    const p = r.s.parent ? byKey.get(r.s.parent) : undefined;
    parent.set(r, p && p !== r ? p : null);
  }
  for (const r of rows) {
    const seen: Row[] = [];
    let x: Row | null = r;
    while (x && !seen.includes(x)) {
      seen.push(x);
      x = parent.get(x) ?? null;
    }
    if (x) {
      const cycle = seen.slice(seen.indexOf(x));
      parent.set(cycle.reduce((a, b) => (b.s.key < a.s.key ? b : a)), null);
    }
  }
  return parent;
}

const recency = (r: Row) => r.s.updatedAt ?? 0;

/** The project's lead: (1) crew `lead`, (2) most children, (3) a root Paseo agent, (4) anything else.
 * Ties go to a session without a parent, so a chain's top wins, then to recent activity. */
export function pickLead(rows: Row[], parent: Map<Row, Row | null>): Row {
  const kids = new Map<Row, number>();
  for (const r of rows) {
    const p = parent.get(r);
    if (p) kids.set(p, (kids.get(p) ?? 0) + 1);
  }
  const tier = (r: Row) => (r.s.crew === "lead" ? 0 : kids.has(r) ? 1 : !parent.get(r) && r.s.source === "paseo" ? 2 : 3);
  return [...rows].sort(
    (a, b) =>
      tier(a) - tier(b) ||
      (kids.get(b) ?? 0) - (kids.get(a) ?? 0) ||
      Number(!!parent.get(a)) - Number(!!parent.get(b)) ||
      recency(b) - recency(a) ||
      (a.s.key < b.s.key ? -1 : a.s.key > b.s.key ? 1 : 0),
  )[0];
}

/** Rows of a project that pass the default view, for ordering and the top bar counts. */
function shownRows(p: Project): Row[] {
  return p.leadOutside ? p.members : [p.lead, ...p.members];
}

const byRowOrder = (a: Row, b: Row) => bySessionOrder(a.s, b.s);

/** Host -> project -> lead -> members. A session with a parent belongs to its top ancestor's project, on that ancestor's host. */
export function buildTree(hosts: Host[], showArchived: boolean, now: number): HostNode[] {
  const rows = hosts.flatMap((host) => host.sessions.map((s) => ({ s, host })));
  const parent = linkParents(rows);
  const groups = new Map<Host, Map<string, Row[]>>(hosts.map((h) => [h, new Map()]));
  for (const r of rows) {
    let root = r;
    for (let p = parent.get(root); p; p = parent.get(root)) root = p;
    const byPath = groups.get(root.host)!;
    const list = byPath.get(root.s.cwd) ?? [];
    list.push(r);
    byPath.set(root.s.cwd, list);
  }
  const tree = hosts.map((host) => {
    const projects: Project[] = [];
    for (const [path, list] of groups.get(host)!) {
      const visible = list.filter((r) => isVisible(r.s, showArchived, now));
      // Candidates for lead: unarchived sessions, whatever their age, and the ancestors that tie shown sessions together.
      const keep = new Set<Row>(list.filter((r) => showArchived || !r.s.archived));
      if (keep.size === 0) continue;
      for (const v of visible) for (let x = parent.get(v); x; x = parent.get(x)) keep.add(x);
      const lead = pickLead(
        list.filter((r) => keep.has(r)),
        parent,
      );
      const members = visible.filter((r) => r !== lead).sort(byRowOrder);
      projects.push({ path, label: folderLabel(path), lead, leadOutside: lead.s.archived && !showArchived, members });
    }
    const first = (p: Project) => [...shownRows(p)].sort(byRowOrder)[0];
    projects.sort((a, b) => byRowOrder(first(a), first(b)));
    const paseo = host.sessions.filter((s) => s.source === "paseo").length;
    return { host, projects, shown: 0, paseo, terminal: host.sessions.length - paseo };
  });
  // A row can be shown under another host's project, so count where it runs after every project is built.
  const all = tree.flatMap((n) => n.projects.flatMap(shownRows));
  for (const n of tree) n.shown = all.filter((r) => r.host === n.host).length;
  return tree;
}

/** Top bar counts of shown sessions that are waiting for the user, failed, or working. */
export function attentionCounts(nodes: HostNode[]): { waiting: number; error: number; working: number } {
  const all = nodes.flatMap((n) => n.projects.flatMap(shownRows));
  const count = (st: Status) => all.filter((r) => r.s.status === st).length;
  return { waiting: count("waiting"), error: count("error"), working: count("working") };
}

/** A session shown by the notch, with what the list knows about its place. */
export interface NotchItem {
  row: Row;
  /** Lead of a team with members, as the list marks it. */
  lead: boolean;
  project: string;
}

export const NOTCH_SLOTS = 6;
export const NOTCH_SIDE = 3;
export const NOTCH_ROWS = 8;

/** Shown sessions that are waiting, failed or working, on every computer: most urgent first, then most recent. */
export function notchTargets(nodes: HostNode[]): NotchItem[] {
  const items = nodes.flatMap((n) =>
    n.projects.flatMap((p) => shownRows(p).filter((r) => rank(r.s) < 3).map((row) => ({ row, lead: row === p.lead && p.members.length > 0, project: p.label }))),
  );
  return items.sort((a, b) => byRowOrder(a.row, b.row));
}

/** Avatars on the strip, filled from the left; past six the last slot is "+N" (`more`). */
export function notchStrip(items: NotchItem[]): { avatars: NotchItem[]; more: number; left: number; right: number } {
  const avatars = items.length > NOTCH_SLOTS ? items.slice(0, NOTCH_SLOTS - 1) : items;
  const more = items.length - avatars.length;
  const slots = avatars.length + (more ? 1 : 0);
  return { avatars, more, left: Math.min(NOTCH_SIDE, slots), right: Math.max(0, slots - NOTCH_SIDE) };
}

export function notchPanel(items: NotchItem[]): { rows: NotchItem[]; more: number } {
  const rows = items.slice(0, NOTCH_ROWS);
  return { rows, more: items.length - rows.length };
}

/** Command a panel row runs: a Paseo session opens in Paseo, anything else opens roster. */
export function notchAction({ s, host }: Row): [string, Record<string, string>] {
  return s.source === "paseo" && s.agentId ? ["open_agent", { hostId: host.id, agentId: s.agentId }] : ["open_main", {}];
}

/** A quiet team stays in the spotlight this long after its last activity. */
export const SPOTLIGHT_MS = 60 * 60 * 1000;
export const SPOTLIGHT_MAX = 8;

export interface Spot {
  project: Project;
  /** Host the project is shown under. */
  host: Host;
  /** The team's most urgent shown session. */
  top: Row;
  /** The team's latest activity. */
  at: number;
}

/** Leads of teams that are busy, waiting, failed, or active within the hour: most urgent first, then most recent. */
export function spotlight(nodes: HostNode[], now: number): Spot[] {
  const spots: Spot[] = [];
  for (const n of nodes)
    for (const p of n.projects) {
      const team = shownRows(p);
      if (team.length === 0) continue;
      const top = [...team].sort(byRowOrder)[0];
      const at = Math.max(...team.map(recency));
      if (rank(top.s) < 3 || now - at < SPOTLIGHT_MS) spots.push({ project: p, host: n.host, top, at });
    }
  return spots.sort((a, b) => rank(a.top.s) - rank(b.top.s) || b.at - a.at).slice(0, SPOTLIGHT_MAX);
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
