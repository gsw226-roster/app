import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Avatar, accountClass } from "./Avatar";
import { Settings } from "./Settings";
import { Accounts } from "./Accounts";
import { Crew, crewLabel, findCrew } from "./Crew";
import { OrgChart, seatBody } from "./OrgChart";
import {
  agoLabel,
  attentionCounts,
  buildTree,
  homeDir,
  hostCountLabel,
  liveSubagents,
  parentLabel,
  percentLabel,
  resetLabel,
  resumeCommand,
  sessionTitle,
  shortModel,
  statusText,
  subagentSummary,
  syncLabel,
} from "./tree";
import type { Row } from "./tree";
import type { Account, CrewMember, Snapshot, Subagent, UsageWindow } from "./types";

const POLL_MS = 2000;

function useSnapshot(): Snapshot | null {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  useEffect(() => {
    let alive = true;
    const tick = () =>
      invoke<Snapshot>("get_snapshot")
        .then((s) => alive && setSnap(s))
        .catch(() => {});
    tick();
    const t = setInterval(tick, POLL_MS);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, []);
  return snap;
}

function useNow(): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, []);
  return now;
}

function AccountLabel({ account }: { account: string | null }) {
  return <span className={`acct ${accountClass(account)}`}>{account ?? "계정 불명"}</span>;
}

function Meter({ name, w, now }: { name: string; w: UsageWindow | null | undefined; now: number }) {
  const pct = w ? Math.min(100, Math.max(0, w.usedPercentage)) : 0;
  const high = pct >= 80;
  const reset = resetLabel(w, now);
  return (
    <div className="meter">
      <span className="meter-name">{name}</span>
      <span className={`meter-value ${w ? "" : "is-empty"} ${high ? "is-high" : ""}`}>{percentLabel(w)}</span>
      {w && (
        <span className="meter-track" aria-hidden="true">
          <span className={`meter-fill ${high ? "is-high" : ""}`} style={{ width: `${pct}%` }} />
        </span>
      )}
      {reset && <span className="meter-reset">{reset}</span>}
    </div>
  );
}

function UsageRow({ a, now }: { a: Account; now: number }) {
  const u = a.usage;
  return (
    <li className="usage" aria-label={`${a.label} 계정 플랜 사용량`}>
      <AccountLabel account={a.label} />
      {!u || (!u.fiveHour && !u.sevenDay) ? (
        <span className="usage-none">정보 없음</span>
      ) : (
        <>
          <Meter name="5시간" w={u.fiveHour} now={now} />
          <Meter name="주간" w={u.sevenDay} now={now} />
          <span className="usage-age">{agoLabel(u.updatedAt, now)}</span>
        </>
      )}
    </li>
  );
}

function UsageList({ accounts, now, compact }: { accounts: Account[]; now: number; compact?: boolean }) {
  if (accounts.length === 0) return null;
  return (
    <ul className={`usages ${compact ? "is-compact" : ""}`}>
      {accounts.map((a) => (
        <UsageRow key={a.label} a={a} now={now} />
      ))}
    </ul>
  );
}

/** Crew members, and the bodies they wear so other sessions don't. */
interface CrewInfo {
  members: CrewMember[];
  bodies: string[];
}

function SubagentRow({ s, crew }: { s: Subagent; crew: CrewInfo }) {
  const m = findCrew(crew.members, s.crew);
  return (
    <li className="sub">
      <Avatar id={s.id} status={s.status} size={18} body={m?.avatar} avoid={crew.bodies} />
      <span className="sub-kind" title={m ? m.id : undefined}>
        {m ? crewLabel(m) : (s.kind ?? "서브에이전트")}
      </span>
      <span className="sub-desc">{s.description ?? ""}</span>
      <span className={`status status-${s.status}`}>{statusText(s)}</span>
      <span className="sub-model" title={s.model ?? undefined}>
        {s.model ? shortModel(s.model) : ""}
      </span>
    </li>
  );
}

function Subagents({ subs, crew }: { subs: Subagent[]; crew: CrewInfo }) {
  const [open, setOpen] = useState(false);
  const shown = open ? subs : liveSubagents(subs);
  return (
    <div className="subs">
      <button type="button" className="disclosure" aria-expanded={open} onClick={() => setOpen(!open)}>
        {subagentSummary(subs)}
      </button>
      {shown.length > 0 && (
        <ul className="sub-list">
          {shown.map((x) => (
            <SubagentRow key={x.id} s={x} crew={crew} />
          ))}
        </ul>
      )}
    </div>
  );
}

interface SessionRowProps {
  row: Row;
  /** Lead of its project, a member listed under the lead, or the project's only session (no lead mark). */
  place: "lead" | "member" | "solo";
  /** Host the project is shown under; a row running elsewhere names its own host. */
  shownOn: string;
  accounts: Account[];
  crew: CrewInfo;
  now: number;
}

function SessionRow({ row: { s, host }, place, shownOn, accounts, crew, now }: SessionRowProps) {
  const [note, setNote] = useState<string | null>(null);
  const flash = (m: string) => {
    setNote(m);
    setTimeout(() => setNote(null), 2500);
  };
  const open = () =>
    invoke("open_agent", { hostId: host.id, agentId: s.agentId })
      .then(() => flash("Paseo에서 열었습니다"))
      .catch((e) => flash(String(e)));
  const command = s.source === "local" ? resumeCommand(s, accounts) : null;
  const copy = () =>
    invoke("copy_text", { text: command })
      .then(() => flash("재개 명령을 복사했습니다"))
      .catch((e) => flash(String(e)));
  const title = sessionTitle(s);
  const id8 = (s.sessionId ?? s.key).slice(0, 8);
  const pending = s.pendingPermissions > 0 ? ` ${s.pendingPermissions}건` : "";
  const member = findCrew(crew.members, s.crew);
  // The lead seat wears the lead's body unless the session ran as another crew member.
  const body = seatBody(s, place === "lead", crew.members);
  return (
    <li className={`srow is-${place} is-${s.status} ${s.archived ? "is-archived" : ""}`}>
      <Avatar id={s.sessionId ?? s.key} status={s.status} size={36} body={body} avoid={crew.bodies} />
      <div className="srow-body">
        <div className="srow-line">
          {place === "lead" && <span className="srow-lead">팀장</span>}
          <span className={`srow-title ${title.named ? "" : "is-unnamed"}`} title={title.text}>
            {title.text}
          </span>
          <AccountLabel account={s.account} />
        </div>
        <div className="srow-line srow-sub">
          <span className={`status status-${s.status}`}>
            {statusText(s)}
            {pending}
          </span>
          {member && (
            <span className="srow-crew" title={member.id}>
              <span className="srow-crew-name">{member.displayName}</span> · {member.role}
            </span>
          )}
          {title.named && s.task && <span className="srow-task">{s.task}</span>}
          {!title.named && <span className="srow-id">{id8}</span>}
          {host.id !== shownOn && <span className="srow-tag">{host.label}</span>}
          {s.source === "local" && <span className="srow-tag">터미널</span>}
          {s.archived && <span className="srow-tag">보관됨</span>}
        </div>
      </div>
      <div className="srow-meta" title={s.model ?? "모델 정보 없음"}>
        {s.model && <span>{shortModel(s.model)}</span>}
        <span>{s.updatedAt ? agoLabel(s.updatedAt, now).replace(" 기준", "") : ""}</span>
      </div>
      <div className="srow-action">
        {s.source === "paseo" ? (
          <button type="button" className="act" onClick={open}>
            Paseo에서 열기
          </button>
        ) : (
          // A synced session from another host resumes there, not here.
          host.local && (
            <button type="button" className="act" onClick={copy} title={command ?? ""}>
              재개 명령 복사
            </button>
          )
        )}
      </div>
      {note && (
        <div className="srow-note" role="status">
          {note}
        </div>
      )}
      {s.subagents.length > 0 && <Subagents subs={s.subagents} crew={crew} />}
    </li>
  );
}

export default function App() {
  const snap = useSnapshot();
  const now = useNow();
  const [showArchived, setShowArchived] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [accountsOpen, setAccountsOpen] = useState(false);
  const [crewOpen, setCrewOpen] = useState(false);
  const [orgOpen, setOrgOpen] = useState(false);
  const crew = useMemo<CrewInfo>(() => {
    const members = snap?.crew ?? [];
    return { members, bodies: members.map((m) => m.avatar) };
  }, [snap]);
  const tree = useMemo(() => buildTree(snap?.hosts ?? [], showArchived, now), [snap, showArchived, now]);

  const counts = attentionCounts(tree);
  const tally = (
    [
      ["tally-waiting", `대기 ${counts.waiting}`, counts.waiting],
      ["tally-error", `오류 ${counts.error}`, counts.error],
      ["tally-working", `작업 중 ${counts.working}`, counts.working],
    ] as const
  ).filter((x) => x[2] > 0);
  const localHome = homeDir(snap?.accounts ?? []);

  return (
    <div className="app">
      <header className="top">
        <h1 className="brand">roster</h1>
        {tally.length > 0 && (
          <p className="tally">
            {tally.map(([cls, text], i) => (
              <span key={cls}>
                {i > 0 && <span aria-hidden="true"> · </span>}
                <span className={cls}>{text}</span>
              </span>
            ))}
          </p>
        )}
        <label className="toggle">
          <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} />
          보관 포함
        </label>
        <button type="button" onClick={() => setOrgOpen(true)}>
          조직도
        </button>
        <button type="button" onClick={() => setCrewOpen(true)}>
          직원
        </button>
        <button type="button" onClick={() => setAccountsOpen(true)}>
          계정
        </button>
        <button type="button" onClick={() => setSettingsOpen(true)}>
          설정
        </button>
      </header>

      <UsageList accounts={snap?.accounts ?? []} now={now} />

      <main className="tree">
        {!snap && <p className="empty">세션을 불러오는 중입니다.</p>}
        {tree.map((node) => {
          const { host, projects } = node;
          const synced = snap?.synced.find((x) => x.hostId === host.id);
          const home = host.local ? localHome : homeDir(synced?.accounts ?? []);
          return (
            <section key={host.id} className="host" aria-label={host.label}>
              <h2 className="host-head">
                <span className={`conn ${host.connected ? "is-on" : "is-off"}`} aria-hidden="true" />
                <span className="host-name">{host.label}</span>
                <span className="host-count">{hostCountLabel(node)}</span>
                {!host.connected && host.error && host.error !== "확인 중" && (
                  <span className="host-error" title={host.error}>
                    {host.error}
                  </span>
                )}
                {synced ? (
                  <span className="host-hint">{syncLabel(synced.writtenAt, now)}</span>
                ) : (
                  !host.local && host.connected && <span className="host-hint">Paseo 정보만</span>
                )}
              </h2>
              {synced && <UsageList accounts={synced.accounts} now={now} compact />}
              {host.connected && node.shown === 0 && projects.length === 0 && <p className="empty">최근 24시간 안에 활동한 세션이 없습니다. 보관 포함을 켜면 전체를 봅니다.</p>}
              {projects.map((f) => {
                const parent = parentLabel(f.path, home);
                const rowProps = { shownOn: host.id, accounts: snap?.accounts ?? [], crew, now };
                return (
                  <div key={f.path} className="folder">
                    <h3 className="folder-head" title={f.path}>
                      <span className="folder-name">{f.label}</span>
                      {parent && (
                        <span className="folder-path">
                          <bdi>{parent}</bdi>
                        </span>
                      )}
                    </h3>
                    <ul className="sessions">
                      <SessionRow key={`${f.lead.host.id}:${f.lead.s.key}`} row={f.lead} place={f.members.length ? "lead" : "solo"} {...rowProps} />
                      {f.members.map((r) => (
                        <SessionRow key={`${r.host.id}:${r.s.key}`} row={r} place="member" {...rowProps} />
                      ))}
                    </ul>
                  </div>
                );
              })}
            </section>
          );
        })}
      </main>
      {settingsOpen && <Settings onClose={() => setSettingsOpen(false)} />}
      {accountsOpen && <Accounts onClose={() => setAccountsOpen(false)} />}
      {orgOpen && <OrgChart tree={tree} members={crew.members} onClose={() => setOrgOpen(false)} />}
      {crewOpen && <Crew members={crew.members} onClose={() => setCrewOpen(false)} />}
    </div>
  );
}
