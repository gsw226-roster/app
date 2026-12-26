import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Avatar, accountClass } from "./Avatar";
import { Settings } from "./Settings";
import { Accounts } from "./Accounts";
import { Crew, crewLabel, findCrew } from "./Crew";
import { OrgChart, isLead, seatLook } from "./OrgChart";
import { LEAD_BODY_STORE, LeadBodyPicker, readLeadBodies, setLeadBody } from "./LeadBody";
import { Spotlight, leadAnchor } from "./Spotlight";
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
  spotlight,
  statusText,
  subagentSummary,
  syncLabel,
} from "./tree";
import type { HostNode, Project, Row } from "./tree";
import { FOLD_STORE, foldAll, foldSummary, pruneFold, readFold, rowKey, toggleKey } from "./fold";
import type { Fold } from "./fold";
import type { Account, CrewMember, Snapshot, Subagent, UsageWindow } from "./types";

/** The backend pushes a snapshot only when its content changed; the first one is fetched. */
export function useSnapshot(): Snapshot | null {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  useEffect(() => {
    let alive = true;
    const un = listen<Snapshot>("snapshot", (e) => alive && setSnap(e.payload));
    invoke<Snapshot>("get_snapshot")
      .then((s) => alive && setSnap((cur) => cur ?? s))
      .catch(() => {});
    return () => {
      alive = false;
      void un.then((f) => f());
    };
  }, []);
  return snap;
}

/** Ticks every 30 s while `running`, and catches up at once when it resumes. */
export function useNow(running = true): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!running) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, [running]);
  return now;
}

/** False while the page is hidden: window closed, minimized or covered. */
function usePageVisible(): boolean {
  const [visible, setVisible] = useState(() => typeof document === "undefined" || document.visibilityState !== "hidden");
  useEffect(() => {
    const on = () => setVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return visible;
}

/** Stops the bots' looping motion (see `.is-paused` in styles.css). */
export function pauseMotion(paused: boolean) {
  document.documentElement.classList.toggle("is-paused", paused);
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

export function UsageList({ accounts, now, compact }: { accounts: Account[]; now: number; compact?: boolean }) {
  if (accounts.length === 0) return null;
  return (
    <ul className={`usages ${compact ? "is-compact" : ""}`}>
      {accounts.map((a) => (
        <UsageRow key={a.label} a={a} now={now} />
      ))}
    </ul>
  );
}

/** "대기 1 · 오류 1 · 작업 중 3", leaving out zeros; nothing when all are zero. */
export function Tally({ tree }: { tree: HostNode[] }) {
  const counts = attentionCounts(tree);
  const tally = (
    [
      ["tally-waiting", `대기 ${counts.waiting}`, counts.waiting],
      ["tally-error", `오류 ${counts.error}`, counts.error],
      ["tally-working", `작업 중 ${counts.working}`, counts.working],
    ] as const
  ).filter((x) => x[2] > 0);
  if (tally.length === 0) return null;
  return (
    <p className="tally">
      {tally.map(([cls, text], i) => (
        <span key={cls}>
          {i > 0 && <span aria-hidden="true"> · </span>}
          <span className={cls}>{text}</span>
        </span>
      ))}
    </p>
  );
}

/** Crew members, and the bodies they wear so other sessions don't. */
interface CrewInfo {
  members: CrewMember[];
  bodies: string[];
  /** Bodies picked for leads, by session id, and how to open the picker for one. */
  picks: Record<string, string>;
  pick: (id: string) => void;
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

function Subagents({ subs, crew, open, onToggle }: { subs: Subagent[]; crew: CrewInfo; open: boolean; onToggle: () => void }) {
  const shown = open ? subs : liveSubagents(subs);
  return (
    <div className="subs">
      <button type="button" className="disclosure" aria-expanded={open} onClick={onToggle}>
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
  subsOpen: boolean;
  onToggleSubs: () => void;
  /** Set on a lead with members: whether they are shown, and how to fold or open them. */
  members?: { open: boolean; onToggle: () => void };
}

function SessionRow({ row: { s, host }, place, shownOn, accounts, crew, now, subsOpen, onToggleSubs, members }: SessionRowProps) {
  const [note, setNote] = useState<string | null>(null);
  const noteTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const flash = (m: string) => {
    setNote(m);
    // An earlier message's timer must not cut this one short.
    clearTimeout(noteTimer.current);
    noteTimer.current = setTimeout(() => setNote(null), 2500);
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
  const id = s.sessionId ?? s.key;
  const avatar = <Avatar id={id} status={s.status} size={36} {...seatLook(s, place === "lead", crew.members, crew.bodies, crew.picks)} />;
  return (
    <li
      className={`srow is-${place} is-${s.status} ${s.archived ? "is-archived" : ""}`}
      // A spotlight card scrolls to and focuses its lead's row.
      id={place === "member" ? undefined : leadAnchor(rowKey({ s, host }))}
      tabIndex={place === "member" ? undefined : -1}
    >
      {isLead(s, place === "lead", crew.members) ? (
        <button type="button" className="avatar-pick" aria-label="팀장 아바타 바꾸기" title="팀장 아바타 바꾸기" onClick={() => crew.pick(id)}>
          {avatar}
        </button>
      ) : (
        avatar
      )}
      <div className="srow-body">
        <div className="srow-line">
          {members ? (
            <button
              type="button"
              className="disclosure srow-lead"
              aria-expanded={members.open}
              title={members.open ? "직원 접기" : "직원 펴기"}
              onClick={members.onToggle}
            >
              팀장
            </button>
          ) : (
            place === "lead" && <span className="srow-lead">팀장</span>
          )}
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
      {s.subagents.length > 0 && <Subagents subs={s.subagents} crew={crew} open={subsOpen} onToggle={onToggleSubs} />}
    </li>
  );
}

type RowContext = Pick<SessionRowProps, "shownOn" | "accounts" | "crew" | "now">;

interface ProjectSessionsProps extends RowContext {
  project: Project;
  fold: Fold;
  onToggleLead: (key: string) => void;
  onToggleSubs: (key: string) => void;
}

/** A project's lead and members; folded members leave one summary line that opens them again. */
export function ProjectSessions({ project: f, fold, onToggleLead, onToggleSubs, ...ctx }: ProjectSessionsProps) {
  const leadKey = rowKey(f.lead);
  const open = !fold.leads.includes(leadKey);
  const toggleLead = () => onToggleLead(leadKey);
  const row = (r: Row, place: SessionRowProps["place"]) => {
    const key = rowKey(r);
    return <SessionRow key={key} row={r} place={place} {...ctx} subsOpen={fold.subs.includes(key)} onToggleSubs={() => onToggleSubs(key)} />;
  };
  if (f.members.length === 0) return <ul className="sessions">{row(f.lead, "solo")}</ul>;
  return (
    <ul className="sessions">
      <SessionRow
        row={f.lead}
        place="lead"
        {...ctx}
        subsOpen={fold.subs.includes(leadKey)}
        onToggleSubs={() => onToggleSubs(leadKey)}
        members={{ open, onToggle: toggleLead }}
      />
      {open ? (
        f.members.map((r) => row(r, "member"))
      ) : (
        <li className="srow-fold">
          <button type="button" className="fold-summary" aria-expanded={false} onClick={toggleLead}>
            {foldSummary(f.members).map((x, i) => (
              <span key={x.text}>
                {i > 0 && <span aria-hidden="true"> · </span>}
                <span className={x.status ? `status status-${x.status}` : undefined}>{x.text}</span>
              </span>
            ))}
          </button>
        </li>
      )}
    </ul>
  );
}

export function storedLeadBodies(): Record<string, string> {
  try {
    return readLeadBodies(localStorage.getItem(LEAD_BODY_STORE));
  } catch {
    return {};
  }
}

/** Bodies picked for leads, kept across restarts on this computer, and the session whose picker is open. */
function useLeadBodies() {
  const [picks, setPicks] = useState(storedLeadBodies);
  const [picking, setPicking] = useState<string | null>(null);
  useEffect(() => {
    try {
      localStorage.setItem(LEAD_BODY_STORE, JSON.stringify(picks));
    } catch {
      // No storage: the pick still shows for this run.
    }
  }, [picks]);
  return { picks, picking, setPicking, choose: (id: string, body: string | null) => setPicks((p) => setLeadBody(p, id, body)) };
}

function storedFold(): Fold {
  try {
    return readFold(localStorage.getItem(FOLD_STORE));
  } catch {
    return readFold(null);
  }
}

/** Fold state kept across snapshot refreshes and app restarts; keys of sessions that are gone are dropped. */
function useFold(snap: Snapshot | null) {
  const [fold, setFold] = useState(storedFold);
  useEffect(() => {
    if (snap) setFold((f) => pruneFold(f, snap.hosts));
  }, [snap]);
  useEffect(() => {
    try {
      localStorage.setItem(FOLD_STORE, JSON.stringify(fold));
    } catch {
      // No storage (private mode, quota): folding still works for this run.
    }
  }, [fold]);
  return {
    fold,
    toggleLead: (k: string) => setFold((f) => ({ ...f, leads: toggleKey(f.leads, k) })),
    toggleSubs: (k: string) => setFold((f) => ({ ...f, subs: toggleKey(f.subs, k) })),
    setAll: (tree: HostNode[], folded: boolean) => setFold(foldAll(tree, folded)),
  };
}

export default function App() {
  const snap = useSnapshot();
  const visible = usePageVisible();
  const now = useNow(visible);
  const reported = useRef(false);
  useEffect(() => {
    pauseMotion(!visible);
    // Only changes are reported: the backend starts from the launch flag (`--hidden`).
    if (reported.current) void invoke("set_visible", { visible }).catch(() => {});
    reported.current = true;
  }, [visible]);
  const [showArchived, setShowArchived] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [accountsOpen, setAccountsOpen] = useState(false);
  const [crewOpen, setCrewOpen] = useState(false);
  const [orgOpen, setOrgOpen] = useState(false);
  const { picks, picking, setPicking, choose } = useLeadBodies();
  const crew = useMemo<CrewInfo>(() => {
    const members = snap?.crew ?? [];
    return { members, bodies: members.map((m) => m.avatar), picks, pick: setPicking };
  }, [snap, picks]);
  const tree = useMemo(() => buildTree(snap?.hosts ?? [], showArchived, now), [snap, showArchived, now]);
  const { fold, toggleLead, toggleSubs, setAll } = useFold(snap);
  const foldable = tree.some((n) => n.projects.some((p) => p.members.length || [p.lead, ...p.members].some((r) => r.s.subagents.length)));

  const localHome = homeDir(snap?.accounts ?? []);

  return (
    <div className="app">
      <header className="top">
        <h1 className="brand">roster</h1>
        <Tally tree={tree} />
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
      <Spotlight spots={spotlight(tree, now)} crew={crew} now={now} hosts={tree.length} />

      <main className="tree">
        {!snap && <p className="empty">세션을 불러오는 중입니다.</p>}
        {foldable && (
          <div className="tree-tools">
            <button type="button" className="act" onClick={() => setAll(tree, false)}>
              전체 펴기
            </button>
            <button type="button" className="act" onClick={() => setAll(tree, true)}>
              전체 접기
            </button>
          </div>
        )}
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
              {host.connected && projects.length === 0 && <p className="empty">{showArchived ? "세션이 없습니다." : "보관하지 않은 세션이 없습니다. 보관 포함을 켜면 전체를 봅니다."}</p>}
              {projects.map((f) => {
                const parent = parentLabel(f.path, home);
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
                    <ProjectSessions
                      project={f}
                      fold={fold}
                      onToggleLead={toggleLead}
                      onToggleSubs={toggleSubs}
                      shownOn={host.id}
                      accounts={snap?.accounts ?? []}
                      crew={crew}
                      now={now}
                    />
                  </div>
                );
              })}
            </section>
          );
        })}
      </main>
      {settingsOpen && <Settings onClose={() => setSettingsOpen(false)} />}
      {accountsOpen && <Accounts onClose={() => setAccountsOpen(false)} />}
      {orgOpen && <OrgChart tree={tree} members={crew.members} picks={picks} onClose={() => setOrgOpen(false)} />}
      {picking && <LeadBodyPicker id={picking} current={picks[picking] ?? null} onPick={(b) => choose(picking, b)} onClose={() => setPicking(null)} />}
      {crewOpen && <Crew members={crew.members} onClose={() => setCrewOpen(false)} />}
    </div>
  );
}
