import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Avatar } from "./Avatar";
import type { CrewChange, CrewMember, CrewPlan, CrewRequest } from "./types";

export function findCrew(crew: CrewMember[], id: string | null): CrewMember | undefined {
  return id ? crew.find((m) => m.id === id) : undefined;
}

/** "별 · 프런트 구현". */
export function crewLabel(m: CrewMember): string {
  return `${m.displayName} · ${m.role}`;
}

const INSTALLED: Record<CrewMember["installed"], string> = {
  installed: "설치됨",
  missing: "설치 안 됨",
  different: "내용이 다름",
};

const ACTION: Record<CrewChange["action"], string> = {
  create: "만들기",
  write: "쓰기",
  overwrite: "덮어씀",
  skip: "같음",
  remove: "지우기",
  keep: "남김",
};

const TITLE: Record<CrewRequest, string> = {
  install: "전체 설치",
  remove: "전체 제거",
};

export interface CrewViewProps {
  members: CrewMember[];
  plan: CrewPlan | null;
  busy: boolean;
  onPreview: (req: CrewRequest) => void;
  onConfirm: (plan: CrewPlan) => void;
  onCancel: () => void;
}

export function CrewView({ members, plan, busy, onPreview, onConfirm, onCancel }: CrewViewProps) {
  const anyInstalled = members.some((m) => m.installed !== "missing");
  const allInstalled = members.length > 0 && members.every((m) => m.installed === "installed");
  const overwrites = plan?.changes.filter((c) => c.action === "overwrite").length ?? 0;
  const kept = plan?.changes.filter((c) => c.action === "keep").length ?? 0;
  return (
    <>
      <fieldset>
        <legend>설치</legend>
        <p className="hint">
          Claude Code의 ~/.claude/agents/roster 폴더에 정의를 복사합니다. 두 계정이 이 폴더를 같이 씁니다. 무엇을 쓰는지는 미리보기에서 보여 드립니다.
        </p>
        <div className="row">
          <button type="button" onClick={() => onPreview("install")} disabled={busy || !!plan || members.length === 0 || allInstalled}>
            전체 설치
          </button>
          <button type="button" onClick={() => onPreview("remove")} disabled={busy || !!plan || !anyInstalled}>
            전체 제거
          </button>
        </div>
      </fieldset>
      {plan && (
        <fieldset className="plan" aria-label="미리보기">
          <legend>미리보기: {TITLE[plan.request]}</legend>
          <ul className="plan-list mono">
            {plan.changes.map((c) => (
              <li key={c.path} className={c.action === "skip" ? "dim" : ""}>
                <span className="plan-action">{ACTION[c.action]}</span> {c.path}
              </li>
            ))}
          </ul>
          {overwrites > 0 && <p className="hint">덮어쓰는 파일은 먼저 같은 폴더에 .before-roster-시각 이름으로 백업합니다.</p>}
          {kept > 0 && <p className="hint">설치한 뒤 고친 파일은 지우지 않고 남깁니다.</p>}
          <div className="row">
            <button type="button" onClick={() => onConfirm(plan)} disabled={busy}>
              확인하고 실행
            </button>
            <button type="button" onClick={onCancel} disabled={busy}>
              취소
            </button>
          </div>
        </fieldset>
      )}
      <fieldset>
        <legend>직원 {members.length}명</legend>
        {members.length === 0 && <p className="hint">앱에 들어 있는 직원 정의가 없습니다.</p>}
        <ul className="crew-list">
          {members.map((m) => (
            <li key={m.id} className="crew-item">
              <Avatar id={m.id} status="done" size={48} body={m.avatar} />
              <div className="crew-body">
                <div className="crew-id">
                  <span className="crew-name">{m.displayName}</span>
                  <span className="crew-role">{m.role}</span>
                  <span className={`crew-state is-${m.installed}`}>{INSTALLED[m.installed]}</span>
                </div>
                <p className="hint">
                  <span className="mono">{m.id}</span>
                  {m.model && ` · ${m.model}`}
                </p>
                {m.skills.length > 0 && <p className="crew-skills mono">{m.skills.join(", ")}</p>}
              </div>
            </li>
          ))}
        </ul>
      </fieldset>
    </>
  );
}

export function Crew({ members, onClose }: { members: CrewMember[]; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [plan, setPlan] = useState<CrewPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);

  const run = (p: Promise<unknown>) => {
    setBusy(true);
    return p.catch((e) => setMsg(String(e))).finally(() => setBusy(false));
  };
  const preview = (req: CrewRequest) => {
    setMsg(null);
    run(invoke<CrewPlan>("crew_preview", { req }).then(setPlan));
  };
  const confirm = (p: CrewPlan) =>
    run(
      invoke<string>("crew_apply", { plan: p })
        .then(setMsg)
        .finally(() => setPlan(null)),
    );

  return (
    <dialog ref={ref} className="settings" onClose={onClose} aria-labelledby="crew-title">
      <h2 id="crew-title">직원</h2>
      <CrewView members={members} plan={plan} busy={busy} onPreview={preview} onConfirm={confirm} onCancel={() => setPlan(null)} />
      {msg && (
        <p className="settings-msg" role="status">
          {msg}
        </p>
      )}
      <div className="row end">
        <button type="button" onClick={() => ref.current?.close()}>
          닫기
        </button>
      </div>
    </dialog>
  );
}
