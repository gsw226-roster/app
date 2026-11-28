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

export function accountClass(account: string | null): string {
  if (!account) return "acc-unknown";
  if (account === "main" || account === "work") return `acc-${account}`;
  return "acc-other";
}

// Cell shapes in a unit cell centred on 0 (edges at ±0.5). "" is an empty cell.
const SHAPES = [
  "",
  "M-.5-.5H.5V.5H-.5Z", // square
  "M-.5 .5V-.5A1 1 0 0 1 .5 .5Z", // quarter circle
  "M-.5 .5A.5 .5 0 0 1 .5 .5Z", // half circle
  "M-.5-.5L.5 .5H-.5Z", // triangle
  "M0-.3A.3 .3 0 1 1 0 .3A.3 .3 0 1 1 0-.3Z", // dot
  "M-.5 0H.5V.5H-.5Z", // bar
];

type Cell = { shape: number; rot: number };

/** mulberry32: stretches the 32-bit hash over every cell choice. */
function rng(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * A 2×2 grid with diagonal mirror or half-turn symmetry, so the cells read as one
 * emblem. (Left-right mirroring was dropped: dots over a half circle read as faces.)
 * `accent` is a diagonal cell that maps onto itself, so the one account-coloured
 * cell stays single; small tiles drop it.
 */
function pattern(id: string, withAccent: boolean) {
  const r = rng(hash(id));
  const pick = (): Cell => ({ shape: Math.floor(r() * SHAPES.length), rot: Math.floor(r() * 4) * 90 });
  const diagonal = r() < 0.5;
  let cells: { x: number; y: number; cell: Cell; flip: string }[] = [];
  // Redraw nearly blank tiles (fewer than two inked cells) and the solid all-square block.
  do {
    const own = new Map<string, Cell>();
    cells = [];
    for (let y = 0; y < 2; y++)
      for (let x = 0; x < 2; x++) {
        const mirrored = diagonal ? x > y : y === 1;
        const key = !mirrored ? `${x},${y}` : diagonal ? `${y},${x}` : `${1 - x},${1 - y}`;
        if (!own.has(key)) own.set(key, pick());
        const flip = !mirrored ? "" : diagonal ? " matrix(0 1 1 0 0 0)" : " rotate(180)";
        cells.push({ x, y, cell: own.get(key)!, flip });
      }
  } while (cells.filter((c) => c.cell.shape).length < 2 || cells.every((c) => c.cell.shape === 1));
  const selfCells = diagonal ? cells.filter((c) => c.x === c.y) : [];
  const accent = withAccent && selfCells.length ? selfCells[Math.floor(r() * 3)] : undefined;
  if (accent && !accent.cell.shape) accent.cell.shape = 1;
  return { cells, accent };
}

export function Avatar({ id, account, status, size = 32 }: { id: string; account: string | null; status: Status; size?: number }) {
  const small = size < 24;
  const border = small ? 1.5 : 2;
  const inset = border + (small ? 1 : 2.5);
  const cell = (size - 2 * inset) / 2;
  const { cells, accent } = pattern(id, !small);
  const signal = status === "working" || status === "waiting" || status === "error";
  return (
    <span className={`avatar ${small ? "avatar-sm " : ""}${accountClass(account)}`} style={{ width: size, height: size }} aria-hidden="true">
      <svg viewBox={`0 0 ${size} ${size}`} width={size} height={size}>
        <rect
          className="avatar-tile"
          x={border / 2}
          y={border / 2}
          width={size - border}
          height={size - border}
          rx={size * 0.24}
          strokeWidth={border}
        />
        {cells.map((c, i) =>
          c.cell.shape ? (
            <path
              key={i}
              className={c === accent ? "avatar-accent" : "avatar-mark"}
              d={SHAPES[c.cell.shape]}
              transform={`translate(${inset + (c.x + 0.5) * cell} ${inset + (c.y + 0.5) * cell}) scale(${cell})${c.flip} rotate(${c.cell.rot})`}
            />
          ) : null,
        )}
      </svg>
      {signal && <span className={`badge badge-${status}`} />}
    </span>
  );
}
