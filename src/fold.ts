import type { HostNode, Row } from "./tree";
import type { Host, Status } from "./types";

/** Folding of the session list by row key: leads whose members are folded, sessions whose subagents are open.
 * Members are open and subagents folded unless listed. */
export interface Fold {
  leads: string[];
  subs: string[];
}

export const NO_FOLD: Fold = { leads: [], subs: [] };
export const FOLD_STORE = "roster.fold";

export const rowKey = (r: Row) => `${r.host.id}:${r.s.key}`;

/** Stored fold state; anything missing or broken reads as the default. */
export function readFold(raw: string | null): Fold {
  let v: unknown;
  try {
    v = JSON.parse(raw ?? "");
  } catch {
    return NO_FOLD;
  }
  if (!v || typeof v !== "object") return NO_FOLD;
  const list = (x: unknown) => (Array.isArray(x) ? x.filter((k): k is string => typeof k === "string") : []);
  const { leads, subs } = v as Record<string, unknown>;
  return { leads: list(leads), subs: list(subs) };
}

export function toggleKey(list: string[], key: string): string[] {
  return list.includes(key) ? list.filter((k) => k !== key) : [...list, key];
}

/** Every lead's members and every session's subagents folded, or all of them open. */
export function foldAll(nodes: HostNode[], folded: boolean): Fold {
  const projects = nodes.flatMap((n) => n.projects);
  if (folded) return { leads: projects.filter((p) => p.members.length).map((p) => rowKey(p.lead)), subs: [] };
  const rows = projects.flatMap((p) => [p.lead, ...p.members]);
  return { leads: [], subs: rows.filter((r) => r.s.subagents.length).map(rowKey) };
}

/** Drops keys of sessions no longer in the snapshot. A host that is not connected keeps its keys, since its
 * sessions may be missing only for now; so does an empty snapshot. Returns `f` itself when nothing is dropped. */
export function pruneFold(f: Fold, hosts: Host[]): Fold {
  if (hosts.length === 0) return f;
  const live = new Set(hosts.flatMap((h) => h.sessions.map((s) => `${h.id}:${s.key}`)));
  const away = hosts.filter((h) => !h.connected).map((h) => `${h.id}:`);
  const keep = (k: string) => live.has(k) || away.some((p) => k.startsWith(p));
  const leads = f.leads.filter(keep);
  const subs = f.subs.filter(keep);
  return leads.length === f.leads.length && subs.length === f.subs.length ? f : { leads, subs };
}

const SUMMARY: [Status, string][] = [
  ["waiting", "대기"],
  ["error", "오류"],
  ["working", "작업 중"],
];

/** Line left in place of folded members: "직원 N명 · 대기 N · 오류 N · 작업 중 N", zeros left out. */
export function foldSummary(members: Row[]): { text: string; status?: Status }[] {
  const parts: { text: string; status?: Status }[] = [{ text: `직원 ${members.length}명` }];
  for (const [status, label] of SUMMARY) {
    const n = members.filter((r) => r.s.status === status).length;
    if (n) parts.push({ text: `${label} ${n}`, status });
  }
  return parts;
}
