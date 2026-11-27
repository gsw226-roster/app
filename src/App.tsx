import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Avatar, accountClass } from "./Avatar";
import { Settings } from "./Settings";
import { Accounts } from "./Accounts";
import { agoLabel, buildTree, hostCountLabel, percentLabel, resetLabel, resumeCommand, statusText, syncLabel } from "./tree";
import type { Account, Host, Session, Snapshot, Subagent, UsageWindow } from "./types";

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
  return <span className={`chip ${accountClass(account)}`}>{account ?? "계정 불명"}</span>;
}

function Meter({ name, w, now }: { name: string; w: UsageWindow | null | undefined; now: number }) {
  const pct = w ? Math.min(100, Math.max(0, w.usedPercentage)) : 0;
  const reset = resetLabel(w, now);
  return (
    <div className="meter">
      <div className="meter-head">
        <span className="meter-name">{name}</span>
        <span className={`meter-value ${w ? "" : "is-empty"}`}>{percentLabel(w)}</span>
      </div>
      <div className="meter-track" aria-hidden="true">
        <div className={`meter-fill ${pct >= 80 ? "is-high" : ""}`} style={{ width: `${pct}%` }} />
      </div>
      <div className="meter-foot">{reset ?? " "}</div>
    </div>
  );
}

function AccountCard({ a, now }: { a: Account; now: number }) {
  const u = a.usage;
  return (
    <section className="account" aria-label={`${a.label} 계정 플랜 사용량`}>
      <div className="account-head">
        <AccountLabel account={a.label} />
        <span className="account-age">{u ? agoLabel(u.updatedAt, now) : "정보 없음"}</span>
      </div>
      <Meter name="5시간" w={u?.fiveHour} now={now} />
      <Meter name="주간" w={u?.sevenDay} now={now} />
    </section>
  );
}

function SubagentRow({ s, account }: { s: Subagent; account: string | null }) {
  return (
    <li className="sub">
      <Avatar id={s.id} account={account} status={s.status} size={18} />
      <span className="sub-kind">{s.kind ?? "서브에이전트"}</span>
      <span className="sub-desc">{s.description ?? ""}</span>
      <span className={`status status-${s.status}`}>{statusText(s)}</span>
      <span className="mono dim">{s.model ?? ""}</span>
    </li>
  );
}

const SUB_LIMIT = 4;

function SessionRow({ host, s, accounts, now }: { host: Host; s: Session; accounts: Account[]; now: number }) {
  const [note, setNote] = useState<string | null>(null);
  const [allSubs, setAllSubs] = useState(false);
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
  const title = s.name ?? (s.sessionId ?? s.key).slice(0, 8);
  const subs = allSubs ? s.subagents : s.subagents.slice(0, SUB_LIMIT);
  return (
    <li className={`session ${s.archived ? "is-archived" : ""}`}>
      <div className="session-main">
        <Avatar id={s.sessionId ?? s.key} account={s.account} status={s.status} />
        <div className="session-body">
          <div className="session-line">
            <span className="session-title">{title}</span>
            <AccountLabel account={s.account} />
            <span className={`status status-${s.status}`}>
              {statusText(s)}
              {s.pendingPermissions > 0 ? ` ${s.pendingPermissions}건` : ""}
            </span>
            {s.archived && <span className="tag">보관됨</span>}
            {s.source === "local" && <span className="tag">터미널</span>}
          </div>
          <div className="session-task">{s.task ?? "현재 작업 정보 없음"}</div>
        </div>
        <div className="session-meta">
          <span className="mono">{s.model ?? "모델 정보 없음"}</span>
          <span className="dim">{s.updatedAt ? agoLabel(s.updatedAt, now).replace(" 기준", "") : ""}</span>
        </div>
        <div className="session-action">
          {s.source === "paseo" ? (
            <button type="button" onClick={open}>
              Paseo에서 열기
            </button>
          ) : (
            // A synced session from another host resumes there, not here.
            host.local && (
              <button type="button" onClick={copy} title={command ?? ""}>
                재개 명령 복사
              </button>
            )
          )}
        </div>
      </div>
      {note && (
        <div className="session-note" role="status">
          {note}
        </div>
      )}
      {s.subagents.length > 0 && (
        <ul className="subs">
          {subs.map((x) => (
            <SubagentRow key={x.id} s={x} account={s.account} />
          ))}
          {s.subagents.length > SUB_LIMIT && (
            <li>
              <button type="button" className="link" onClick={() => setAllSubs(!allSubs)}>
                {allSubs ? "줄이기" : `서브에이전트 ${s.subagents.length - SUB_LIMIT}개 더 보기`}
              </button>
            </li>
          )}
        </ul>
      )}
    </li>
  );
}

export default function App() {
  const snap = useSnapshot();
  const now = useNow();
  const [showArchived, setShowArchived] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [accountsOpen, setAccountsOpen] = useState(false);
  const tree = useMemo(() => buildTree(snap?.hosts ?? [], showArchived, now), [snap, showArchived, now]);

  return (
    <div className="app">
      <header className="top">
        <h1 className="brand">roster</h1>
        <label className="toggle">
          <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} />
          보관 포함
        </label>
        <button type="button" onClick={() => setAccountsOpen(true)}>
          계정
        </button>
        <button type="button" onClick={() => setSettingsOpen(true)}>
          설정
        </button>
      </header>

      <div className="accounts">
        {(snap?.accounts ?? []).map((a) => (
          <AccountCard key={a.label} a={a} now={now} />
        ))}
      </div>

      <main className="tree">
        {!snap && <p className="empty">세션을 불러오는 중입니다.</p>}
        {tree.map((node) => {
          const { host, folders } = node;
          const synced = snap?.synced.find((x) => x.hostId === host.id);
          return (
            <section key={host.id} className="host" aria-label={host.label}>
              <h2 className="host-head">
                <span className={`conn ${host.connected ? "is-on" : "is-off"}`} aria-hidden="true" />
                <span className="host-name">{host.label}</span>
                <span className="host-count">{hostCountLabel(node)}</span>
                {!host.connected && host.error && host.error !== "확인 중" && <span className="host-error">{host.error}</span>}
                {synced ? (
                  <span className="host-hint">{syncLabel(synced.writtenAt, now)}</span>
                ) : (
                  !host.local && host.connected && <span className="host-hint">Paseo 정보만</span>
                )}
              </h2>
              {synced && synced.accounts.length > 0 && (
                <div className="accounts host-accounts">
                  {synced.accounts.map((a) => (
                    <AccountCard key={a.label} a={a} now={now} />
                  ))}
                </div>
              )}
              {host.connected && folders.length === 0 && <p className="empty">최근 24시간 안에 활동한 세션이 없습니다. 보관 포함을 켜면 전체를 봅니다.</p>}
              {folders.map((f) => (
                <div key={f.path} className="folder">
                  <h3 className="folder-head" title={f.path}>
                    <span className="folder-name">{f.label}</span>
                    <span className="folder-path mono">{f.path}</span>
                  </h3>
                  <ul className="sessions">
                    {f.sessions.map((s) => (
                      <SessionRow key={s.key} host={host} s={s} accounts={snap?.accounts ?? []} now={now} />
                    ))}
                  </ul>
                </div>
              ))}
            </section>
          );
        })}
      </main>
      {settingsOpen && <Settings onClose={() => setSettingsOpen(false)} />}
      {accountsOpen && <Accounts onClose={() => setAccountsOpen(false)} />}
    </div>
  );
}
