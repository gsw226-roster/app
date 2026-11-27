import type { Status } from "./types";

/** FNV-1a, so the same session id always draws the same mark. */
export function hash(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

const SHAPES = [
  "M16 6a10 10 0 1 1 0 20a10 10 0 1 1 0-20Z",
  "M8 8h16v16H8Z",
  "M16 5l11 11l-11 11L5 16Z",
  "M16 6l10.5 18h-21Z",
  "M16 5l9.5 5.5v11L16 27l-9.5-5.5v-11Z",
  "M11 6h10l5 10l-5 10H11L6 16Z",
];

export function accountClass(account: string | null): string {
  if (!account) return "acc-unknown";
  if (account === "main" || account === "work") return `acc-${account}`;
  return "acc-other";
}

export function Avatar({ id, account, status, size = 32 }: { id: string; account: string | null; status: Status; size?: number }) {
  const h = hash(id);
  const shape = SHAPES[h % SHAPES.length];
  const hue = (h >>> 8) % 360;
  const rot = ((h >>> 16) % 4) * 90;
  const dot = (h >>> 20) % 3;
  return (
    <span className={`avatar ${accountClass(account)}`} style={{ width: size, height: size }} aria-hidden="true">
      <svg viewBox="0 0 32 32" width={size} height={size}>
        <circle className="avatar-ring" cx="16" cy="16" r="15" />
        <g transform={`rotate(${rot} 16 16)`}>
          <path d={shape} transform="translate(16 16) scale(0.62) translate(-16 -16)" style={{ fill: `oklch(0.68 0.11 ${hue})` }} />
          {dot > 0 && <circle cx={dot === 1 ? 16 : 19} cy={dot === 1 ? 16 : 13} r="1.8" className="avatar-dot" />}
        </g>
      </svg>
      <span className={`badge badge-${status}`} />
    </span>
  );
}
