import { useEffect, useRef } from "react";
import { Avatar } from "./Avatar";
import { BODIES } from "./avatars";

/** localStorage key of the bodies picked for leads: `{ [session id]: body name }`. */
export const LEAD_BODY_STORE = "roster.leadBodies";

/** Stored picks; unknown body names and anything broken are left out. */
export function readLeadBodies(raw: string | null): Record<string, string> {
  let v: unknown;
  try {
    v = JSON.parse(raw ?? "");
  } catch {
    return {};
  }
  if (!v || typeof v !== "object" || Array.isArray(v)) return {};
  return Object.fromEntries(Object.entries(v).filter(([, b]) => typeof b === "string" && BODIES.some((x) => x.name === b)));
}

/** `picks` with `id` wearing `body`; `null` (auto) removes the entry. */
export function setLeadBody(picks: Record<string, string>, id: string, body: string | null): Record<string, string> {
  const { [id]: _, ...rest } = picks;
  return body ? { ...rest, [id]: body } : rest;
}

interface GridProps {
  /** Session id, so the auto choice shows the body the id picks. */
  id: string;
  current: string | null;
  onPick: (body: string | null) => void;
}

export function LeadBodyGrid({ id, current, onPick }: GridProps) {
  const cell = (body: string | null, label: string) => (
    <li key={body ?? ""}>
      <button type="button" className="pick-cell" aria-label={label} aria-pressed={current === body} autoFocus={current === body} title={label} onClick={() => onPick(body)}>
        <Avatar id={id} status="idle" size={48} body={body} avoid={[]} />
        {body === null && <span>자동</span>}
      </button>
    </li>
  );
  return <ul className="pick-grid">{[cell(null, "자동"), ...BODIES.map((b) => cell(b.name, b.name))]}</ul>;
}

/** Dialog to pick a lead's body; a pick applies at once and closes it. */
export function LeadBodyPicker({ id, current, onPick, onClose }: GridProps & { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className="settings" onClose={onClose} aria-labelledby="pick-title">
      <h2 id="pick-title">팀장 아바타</h2>
      <LeadBodyGrid
        id={id}
        current={current}
        onPick={(b) => {
          onPick(b);
          ref.current?.close();
        }}
      />
      <div className="row end">
        <button type="button" onClick={() => ref.current?.close()}>
          닫기
        </button>
      </div>
    </dialog>
  );
}
