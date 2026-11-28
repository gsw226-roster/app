import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Avatar } from "./Avatar";
import { crewLabel, findCrew } from "./Crew";
import { sessionTitle, statusText, subagentSummary } from "./tree";
import type { HostNode, Row } from "./tree";
import type { CrewMember, Session } from "./types";

/** The body a session wears: its crew member's, or the lead's on the lead seat; otherwise picked from its id. */
export function seatBody(s: Session, lead: boolean, members: CrewMember[]): string | undefined {
  return findCrew(members, s.crew)?.avatar ?? (lead ? findCrew(members, "lead")?.avatar : undefined);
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
  open: ReadonlySet<string>;
  onToggle: (key: string) => void;
  /** Branches drawn under this seat after its subagent bundle: the lead's members. */
  children?: ReactNode[];
}

function Seat({ row, lead, shownOn, members, bodies, open, onToggle, children = [] }: SeatProps) {
  const { s, host } = row;
  const key = rowKey(row);
  const m = findCrew(members, s.crew);
  const title = sessionTitle(s);
  const name = m ? m.displayName : title.text;
  const subs = s.subagents;
  const expanded = open.has(key);
  const node = (
    <div className={`oc-node oc-seat is-${s.status} ${s.archived ? "is-archived" : ""}`} title={title.text}>
      <Avatar id={s.sessionId ?? s.key} status={s.status} size={28} body={seatBody(s, lead, members)} avoid={bodies} />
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
  /** Sessions (`host:key`) whose subagents are spread out. */
  open: ReadonlySet<string>;
  onToggle: (key: string) => void;
}

/** Computer -> project -> lead -> members -> subagents, drawn left to right from the list's own `buildTree` result. */
export function OrgChartView({ tree, members, open, onToggle }: OrgChartViewProps) {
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
            const seat = { shownOn: host.id, members, bodies, open, onToggle };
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

export function OrgChart({ tree, members, onClose }: { tree: HostNode[]; members: CrewMember[]; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  const toggle = (key: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  return (
    <dialog ref={ref} className="settings orgchart" onClose={onClose} aria-labelledby="orgchart-title">
      <h2 id="orgchart-title">조직도</h2>
      <div className="oc-canvas">
        <OrgChartView tree={tree} members={members} open={open} onToggle={toggle} />
      </div>
      <div className="row end">
        <button type="button" onClick={() => ref.current?.close()}>
          닫기
        </button>
      </div>
    </dialog>
  );
}
