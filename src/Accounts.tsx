import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AccountChange, AccountInfo, AccountPlan, AccountRequest } from "./types";

const ACTION: Record<AccountChange["action"], string> = {
  create: "만들기",
  link: "링크",
  copy: "복사",
  skip: "건너뜀",
  remove: "지우기",
  edit: "고치기",
};

const TITLE: Record<AccountRequest["kind"], string> = {
  addAccount: "계정 추가",
  removeAccount: "계정 폴더 지우기",
  registerProvider: "Paseo에 등록",
  unregisterProvider: "Paseo 등록 되돌리기",
};

/** The inserted JSON without its leading comma and file indentation, for reading. */
export function snippetText(s: string): string {
  const t = s.replace(/^,?\n?/, "");
  const indent = (l: string) => l.length - l.trimStart().length;
  const cut = indent(t);
  return t
    .split("\n")
    .map((l) => l.slice(Math.min(cut, indent(l))))
    .join("\n");
}

/** Write actions an account offers. Each one only opens a preview. */
export function actionsFor(a: AccountInfo): { label: string; req: AccountRequest }[] {
  if (a.label === "main") return [];
  const out: { label: string; req: AccountRequest }[] = [];
  if (!a.provider) out.push({ label: "Paseo에 등록", req: { kind: "registerProvider", name: a.label } });
  if (a.providerByRoster) out.push({ label: "Paseo 등록 되돌리기", req: { kind: "unregisterProvider", name: a.label } });
  if (!a.email) out.push({ label: "폴더 지우기", req: { kind: "removeAccount", name: a.label } });
  return out;
}

export interface AccountsViewProps {
  accounts: AccountInfo[] | null;
  plan: AccountPlan | null;
  busy: boolean;
  onPreview: (req: AccountRequest) => void;
  onConfirm: (plan: AccountPlan) => void;
  onCancel: () => void;
  onLaunch: (label: string) => void;
}

export function AccountsView({ accounts, plan, busy, onPreview, onConfirm, onCancel, onLaunch }: AccountsViewProps) {
  const [name, setName] = useState("");
  return (
    <>
      <fieldset>
        <legend>목록</legend>
        {!accounts && <p className="hint">확인 중</p>}
        <ul className="account-list">
          {(accounts ?? []).map((a) => (
            <li key={a.label} className="account-item">
              <div className="account-id">
                <span className="account-label">{a.label}</span>
                <span className={a.email ? "" : "dim"}>{a.email ?? "로그인 전"}</span>
              </div>
              <p className="hint mono">
                {a.configDir}
                {a.provider ? ` · Paseo ${a.provider}` : " · Paseo 미등록"}
              </p>
              <div className="row">
                <button type="button" onClick={() => onLaunch(a.label)} disabled={busy}>
                  Claude 실행
                </button>
                {actionsFor(a).map((x) => (
                  <button key={x.req.kind} type="button" onClick={() => onPreview(x.req)} disabled={busy || !!plan}>
                    {x.label}
                  </button>
                ))}
              </div>
            </li>
          ))}
        </ul>
      </fieldset>
      <fieldset>
        <legend>계정 추가</legend>
        <p className="hint">~/.claude-이름 폴더를 만들고 공유 항목을 main 폴더와 이어 둡니다. 무엇을 링크하고 복사하는지는 미리보기에서 보여 드립니다. 로그인은 Claude에서 직접 합니다.</p>
        <div className="row">
          <input type="text" aria-label="새 계정 이름" placeholder="이름 (예: side)" value={name} onChange={(e) => setName(e.target.value.trim())} />
          <button type="button" onClick={() => onPreview({ kind: "addAccount", name })} disabled={busy || !!plan || !name}>
            미리보기
          </button>
        </div>
      </fieldset>
      {plan && (
        <fieldset className="plan" aria-label="미리보기">
          <legend>미리보기: {TITLE[plan.request.kind]}</legend>
          <ul className="plan-list mono">
            {plan.changes.map((c) => (
              <li key={c.path} className={c.action === "skip" ? "dim" : ""}>
                <span className="plan-action">{ACTION[c.action]}</span> {c.path}
                {c.target && c.action !== "skip" && ` → ${c.target}`}
                {c.action === "skip" && " (main에 없음)"}
              </li>
            ))}
          </ul>
          {plan.snippet && <pre className="snippet mono">{snippetText(plan.snippet)}</pre>}
          {plan.request.kind === "registerProvider" && <p className="hint">바꾸기 전에 같은 폴더에 백업하고, 끝나면 Paseo가 설정을 다시 읽습니다.</p>}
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
    </>
  );
}

export function Accounts({ onClose }: { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [accounts, setAccounts] = useState<AccountInfo[] | null>(null);
  const [plan, setPlan] = useState<AccountPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);

  const refresh = () =>
    invoke<AccountInfo[]>("accounts_list")
      .then(setAccounts)
      .catch((e) => setMsg(String(e)));
  useEffect(() => {
    ref.current?.showModal();
    refresh();
  }, []);

  const run = (p: Promise<unknown>) => {
    setBusy(true);
    return p.catch((e) => setMsg(String(e))).finally(() => setBusy(false));
  };
  const preview = (req: AccountRequest) => {
    setMsg(null);
    run(invoke<AccountPlan>("accounts_preview", { req }).then(setPlan));
  };
  const confirm = (p: AccountPlan) =>
    run(
      invoke<string>("accounts_apply", { plan: p })
        .then(setMsg)
        .finally(() => {
          setPlan(null);
          refresh();
        }),
    );
  const launch = (label: string) => run(invoke("account_launch", { label }).then(() => setMsg(`${label} 계정으로 Claude를 열었습니다.`)));

  return (
    <dialog ref={ref} className="settings" onClose={onClose} aria-labelledby="accounts-title">
      <h2 id="accounts-title">계정</h2>
      <AccountsView accounts={accounts} plan={plan} busy={busy} onPreview={preview} onConfirm={confirm} onCancel={() => setPlan(null)} onLaunch={launch} />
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
