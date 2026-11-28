import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppConfig, AutostartStatus, NotifyConfig, SwapStatus } from "./types";

const KINDS: { key: keyof Omit<NotifyConfig, "limitPercent">; label: string }[] = [
  { key: "waiting", label: "입력이나 승인을 기다릴 때" },
  { key: "done", label: "작업을 마쳤을 때" },
  { key: "error", label: "오류가 났을 때" },
  { key: "limit", label: "플랜 한도에 가까워질 때" },
];

/** Login start toggle. Shows where the entry goes and what it runs before it is turned on. */
export function AutostartView({ status, onToggle }: { status: AutostartStatus | null; onToggle: (enabled: boolean) => void }) {
  return (
    <fieldset>
      <legend>로그인 시 자동 실행</legend>
      {!status ? (
        <p className="swap-state">확인 중</p>
      ) : !status.supported ? (
        <p className="hint">이 OS에서는 지원하지 않습니다.</p>
      ) : (
        <>
          <label className="check">
            <input type="checkbox" checked={status.enabled} onChange={(e) => onToggle(e.target.checked)} />
            로그인하면 roster를 창 없이 트레이에서 시작
          </label>
          <p className="hint">
            {status.enabled ? "쓰여 있는 곳" : "켜면 쓰는 곳"}: <span className="mono">{status.location}</span>
          </p>
          <p className="hint">
            실행할 명령: <span className="mono">{status.command}</span>
          </p>
          <p className="hint">끄면 이 항목만 지웁니다. 창을 닫아도 roster는 트레이에 남고, 트레이 메뉴의 종료로 끕니다.</p>
          {status.stale && <p className="hint">쓰여 있는 항목이 지금 실행 파일과 다릅니다. 껐다 켜면 지금 위치로 바뀝니다.</p>}
        </>
      )}
    </fieldset>
  );
}

export function Settings({ onClose }: { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [cfg, setCfg] = useState<AppConfig | null>(null);
  const [swap, setSwap] = useState<SwapStatus | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [auto, setAuto] = useState<AutostartStatus | null>(null);

  useEffect(() => {
    ref.current?.showModal();
    invoke<AppConfig>("get_config").then(setCfg);
    invoke<SwapStatus>("statusline_status").then(setSwap);
    invoke<AutostartStatus>("autostart_status").then(setAuto);
  }, []);

  const toggleAuto = (enabled: boolean) =>
    invoke<AutostartStatus>("autostart_set", { enabled })
      .then((st) => {
        setAuto(st);
        setMsg(enabled ? "로그인 시 자동 실행을 켰습니다." : "로그인 시 자동 실행을 껐습니다.");
      })
      .catch((e) => setMsg(String(e)));

  const save = (next: AppConfig) => {
    setCfg(next);
    invoke("set_config", { cfg: next }).catch((e) => setMsg(String(e)));
  };
  const refreshSwap = () => invoke<SwapStatus>("statusline_status").then(setSwap);
  const install = () =>
    invoke("statusline_install")
      .then(() => setMsg("상태줄을 roster로 바꿨습니다."))
      .catch((e) => setMsg(String(e)))
      .finally(refreshSwap);
  const restore = () =>
    invoke<boolean>("statusline_restore")
      .then((same) => setMsg(same ? "원래 상태줄로 되돌렸습니다. 백업과 같습니다." : "원래 상태줄로 되돌렸습니다. 그사이 다른 설정이 바뀌어 백업과는 다릅니다."))
      .catch((e) => setMsg(String(e)))
      .finally(refreshSwap);

  const win = cfg?.hosts.find((h) => !h.local);

  return (
    <dialog ref={ref} className="settings" onClose={onClose} aria-labelledby="settings-title">
      <h2 id="settings-title">설정</h2>
      {cfg && (
        <>
          <fieldset>
            <legend>알림</legend>
            {KINDS.map((k) => (
              <label key={k.key} className="check">
                <input type="checkbox" checked={cfg.notify[k.key]} onChange={(e) => save({ ...cfg, notify: { ...cfg.notify, [k.key]: e.target.checked } })} />
                {k.label}
              </label>
            ))}
            <label className="field">
              한도 임박 기준
              <span className="inline">
                <input
                  type="number"
                  min={1}
                  max={100}
                  value={cfg.notify.limitPercent}
                  onChange={(e) => save({ ...cfg, notify: { ...cfg.notify, limitPercent: Number(e.target.value) || 80 } })}
                />
                %
              </span>
            </label>
          </fieldset>
          {win && (
            <fieldset>
              <legend>{win.label} 연결</legend>
              <label className="field">
                연결 문자열 파일 경로
                <input
                  type="text"
                  className="mono"
                  value={win.hostFile ?? ""}
                  onChange={(e) => save({ ...cfg, hosts: cfg.hosts.map((h) => (h.id === win.id ? { ...h, hostFile: e.target.value } : h)) })}
                />
              </label>
              <p className="hint">파일 경로만 저장합니다. 연결 문자열 값은 저장하거나 보여 주지 않습니다.</p>
            </fieldset>
          )}
          <fieldset>
            <legend>노치</legend>
            <label className="check">
              <input type="checkbox" checked={cfg.notch} onChange={(e) => save({ ...cfg, notch: e.target.checked })} />
              노치에 진행 중인 세션 표시
            </label>
          </fieldset>
        </>
      )}
      <AutostartView status={auto} onToggle={toggleAuto} />
      <fieldset>
        <legend>상태줄</legend>
        <p className="hint">
          Claude가 상태줄을 부를 때 넘기는 플랜 사용량을 계정별로 저장합니다. 화면에는 아무것도 출력하지 않습니다. {swap?.settingsPath} 의 statusLine.command 한 줄만 바꾸고, 바꾸기 전에 백업합니다.
        </p>
        <p className="swap-state">{swap ? (swap.swapped ? "roster 상태줄을 쓰고 있습니다." : "다른 상태줄을 쓰고 있습니다.") : "확인 중"}</p>
        {swap?.state && <p className="hint mono">백업: {swap.state.backupPath}</p>}
        <div className="row">
          <button type="button" onClick={install} disabled={!swap || swap.swapped}>
            roster 상태줄로 바꾸기
          </button>
          <button type="button" onClick={restore} disabled={!swap?.state}>
            원래대로 되돌리기
          </button>
        </div>
      </fieldset>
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
