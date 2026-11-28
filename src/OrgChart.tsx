import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { Avatar } from "./Avatar";
import { crewLabel, findCrew } from "./Crew";
import { sessionTitle, statusText, subagentSummary } from "./tree";
import type { HostNode, Row } from "./tree";
import type { CrewMember, Session } from "./types";

/** Whether a session counts as a lead: on the lead seat or run as `lead`, and not another crew member. */
export function isLead(s: Session, lead: boolean, members: CrewMember[]): boolean {
  const m = findCrew(members, s.crew);
  return m ? m.id === "lead" : lead;
}

/** What a session wears, as Avatar props. A crew member keeps its own body. A lead wears the body picked for it
 * (`picks`, by session id), or else picks from every body by its id, so leads look different from each other; any
 * other session picks from the bodies no crew member wears (`worn`). */
export function seatLook(
  s: Session,
  lead: boolean,
  members: CrewMember[],
  worn: readonly string[],
  picks: Readonly<Record<string, string>> = {},
): { body?: string; avoid: readonly string[] } {
  const m = findCrew(members, s.crew);
  if (m && m.id !== "lead") return { body: m.avatar, avoid: worn };
  if (!isLead(s, lead, members)) return { avoid: worn };
  const body = picks[s.sessionId ?? s.key];
  return body ? { body, avoid: [] } : { avoid: [] };
}

interface Size {
  w: number;
  h: number;
}

/** How far to shrink `content` so all of it fits in `box`; never above actual size, and 1 until both are measured. */
export function fitScale(content: Size, box: Size): number {
  if (content.w <= 0 || content.h <= 0 || box.w <= 0 || box.h <= 0) return 1;
  return Math.min(1, box.w / content.w, box.h / content.h);
}

/**
 * How many columns to lay the computers out in (row by row) so the chart shows biggest in `box`.
 * `gap` sits between computers and `pad` around the chart. Ties keep fewer columns.
 */
export function bestColumns(hosts: Size[], gap: number, pad: number, box: Size): number {
  let best = 1;
  let bestScale = 0;
  for (let k = 1; k <= Math.max(1, hosts.length); k++) {
    const cols = Array.from({ length: k }, (_, c) => Math.max(0, ...hosts.filter((_, i) => i % k === c).map((h) => h.w)));
    const rows = Array.from({ length: Math.ceil(hosts.length / k) }, (_, r) => Math.max(0, ...hosts.slice(r * k, r * k + k).map((h) => h.h)));
    const size = {
      w: cols.reduce((a, b) => a + b, 0) + gap * (k - 1) + 2 * pad,
      h: rows.reduce((a, b) => a + b, 0) + gap * Math.max(0, rows.length - 1) + 2 * pad,
    };
    const scale = fitScale(size, box);
    if (scale > bestScale) [best, bestScale] = [k, scale];
  }
  return best;
}

const rowKey = (r: Row) => `${r.host.id}:${r.s.key}`;

function Branch({ node, kids, kind }: { node: ReactNode; kids?: ReactNode[]; kind: string }) {
  return (
    <li className={`oc-branch is-${kind}`}>
      {node}
      {kids && kids.length > 0 && <ul className="oc-kids">{kids}</ul>}
    </li>
  );
}

interface SeatProps {
  row: Row;
  lead: boolean;
  shownOn: string;
  members: CrewMember[];
  bodies: string[];
  picks: Readonly<Record<string, string>>;
  open: ReadonlySet<string>;
  onToggle: (key: string) => void;
  /** Branches drawn under this seat after its subagent bundle: the lead's members. */
  children?: ReactNode[];
}

function Seat({ row, lead, shownOn, members, bodies, picks, open, onToggle, children = [] }: SeatProps) {
  const { s, host } = row;
  const key = rowKey(row);
  const m = findCrew(members, s.crew);
  const title = sessionTitle(s);
  const name = m ? m.displayName : title.text;
  const subs = s.subagents;
  const expanded = open.has(key);
  const node = (
    <div className={`oc-node oc-seat is-${s.status} ${s.archived ? "is-archived" : ""}`} title={title.text}>
      <Avatar id={s.sessionId ?? s.key} status={s.status} size={28} {...seatLook(s, lead, members, bodies, picks)} />
      <div className="oc-text">
        <div className="oc-line">
          {lead && <span className="srow-lead">팀장</span>}
          <span className={`oc-name ${m || title.named ? "" : "is-unnamed"}`}>{name}</span>
        </div>
        <div className="oc-line oc-sub">
          <span className={`status status-${s.status}`}>{statusText(s)}</span>
          {m && <span className="oc-role">{m.role}</span>}
          {host.id !== shownOn && <span className="srow-tag">{host.label}</span>}
        </div>
      </div>
    </div>
  );
  if (subs.length === 0) return <Branch kind="seat" node={node} kids={children} />;
  const bundle = (
    <button type="button" className="oc-node oc-bundle disclosure" aria-expanded={expanded} onClick={() => onToggle(key)}>
      {subagentSummary(subs)}
    </button>
  );
  const kids = expanded
    ? subs.map((x) => {
        const sm = findCrew(members, x.crew);
        return (
          <Branch
            key={x.id}
            kind="sub"
            node={
              <div className="oc-node oc-subagent" title={x.description ?? undefined}>
                <Avatar id={x.id} status={x.status} size={18} body={sm?.avatar} avoid={bodies} />
                <span className="oc-name">{sm ? crewLabel(sm) : (x.kind ?? "서브에이전트")}</span>
                <span className={`status status-${x.status}`}>{statusText(x)}</span>
              </div>
            }
          />
        );
      })
    : undefined;
  return <Branch kind="seat" node={node} kids={[<Branch key="subs" kind="bundle" node={bundle} kids={kids} />, ...children]} />;
}

export interface OrgChartViewProps {
  tree: HostNode[];
  members: CrewMember[];
  /** Bodies picked for leads, by session id. */
  picks?: Readonly<Record<string, string>>;
  /** Sessions (`host:key`) whose subagents are spread out. */
  open: ReadonlySet<string>;
  onToggle: (key: string) => void;
}

/** Computer -> project -> lead -> members -> subagents, drawn left to right from the list's own `buildTree` result. */
export function OrgChartView({ tree, members, picks = {}, open, onToggle }: OrgChartViewProps) {
  if (tree.length === 0) return <p className="hint">표시할 컴퓨터가 없습니다.</p>;
  const bodies = members.map((m) => m.avatar);
  return (
    <ul className="oc-tree" aria-label="조직도">
      {tree.map(({ host, projects }) => (
        <Branch
          key={host.id}
          kind="host"
          node={
            <div className={`oc-node oc-host ${host.connected ? "" : "is-off"}`}>
              <span className={`conn ${host.connected ? "is-on" : "is-off"}`} aria-hidden="true" />
              <span className="oc-name">{host.label}</span>
              {!host.connected && <span className="srow-tag">연결 안 됨</span>}
            </div>
          }
          kids={projects.map((p) => {
            const seat = { shownOn: host.id, members, bodies, picks, open, onToggle };
            return (
              <Branch
                key={p.path}
                kind="project"
                node={
                  <div className="oc-node oc-project" title={p.path}>
                    <span className="oc-name">{p.label}</span>
                  </div>
                }
                kids={[
                  <Seat key={rowKey(p.lead)} row={p.lead} lead={p.members.length > 0} {...seat}>
                    {p.members.map((r) => (
                      <Seat key={rowKey(r)} row={r} lead={false} {...seat} />
                    ))}
                  </Seat>,
                ]}
              />
            );
          })}
        />
      ))}
    </ul>
  );
}

export function OrgChart({ tree, members, picks, onClose }: { tree: HostNode[]; members: CrewMember[]; picks: Readonly<Record<string, string>>; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const canvas = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [whole, setWhole] = useState(true);
  const [size, setSize] = useState({ content: { w: 0, h: 0 }, box: { w: 0, h: 0 }, cols: 1 });
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  // offsetWidth/Height ignore the transform, so they are the chart's actual size at any scale.
  useLayoutEffect(() => {
    const c = canvas.current;
    const t = content.current;
    if (!c || !t || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const box = { w: c.clientWidth, h: c.clientHeight };
      const hosts = [...t.querySelectorAll<HTMLElement>(".oc-tree > li")].map((h) => ({ w: h.offsetWidth, h: h.offsetHeight }));
      const tree = t.querySelector(".oc-tree");
      const gap = tree ? parseFloat(getComputedStyle(tree).rowGap) || 0 : 0;
      const pad = parseFloat(getComputedStyle(t).paddingLeft) || 0;
      setSize({ content: { w: t.offsetWidth, h: t.offsetHeight }, box, cols: bestColumns(hosts, gap, pad, box) });
    };
    const ro = new ResizeObserver(measure);
    ro.observe(c);
    ro.observe(t);
    return () => ro.disconnect();
  }, []);
  const fit = fitScale(size.content, size.box);
  const scale = whole ? fit : 1;
  const toggle = (key: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  return (
    <dialog ref={ref} className="settings orgchart" onClose={onClose} aria-labelledby="orgchart-title">
      <h2 id="orgchart-title">조직도</h2>
      <div ref={canvas} className="oc-canvas">
        {/* The frame takes the scaled size, so the canvas scrolls only at actual size. */}
        <div className="oc-frame" style={{ width: Math.floor(size.content.w * scale), height: Math.floor(size.content.h * scale) }}>
          <div ref={content} className="oc-fit" style={{ transform: scale < 1 ? `scale(${scale})` : undefined, "--oc-cols": size.cols } as CSSProperties}>
            <OrgChartView tree={tree} members={members} picks={picks} open={open} onToggle={toggle} />
          </div>
        </div>
      </div>
      <div className="row end">
        <span className="oc-zoom">{Math.round(scale * 100)}%</span>
        <button type="button" disabled={fit >= 1} onClick={() => setWhole(!whole)}>
          {whole ? "실제 크기" : "전체 보기"}
        </button>
        <button type="button" onClick={() => ref.current?.close()}>
          닫기
        </button>
      </div>
    </dialog>
  );
}
