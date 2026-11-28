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

// Dots, bars and half circles are small, detached marks: two of them side by side
// in a row read as a pair of eyes, and the tile turns into a face.
const MARKS = new Set([3, 5, 6]);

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
 * A 2×2 grid mirrored across one of its diagonals, so the cells read as one
 * emblem. (Left-right mirroring made faces; a half turn left only two free cells,
 * too few looks.) `accent` is a cell on the mirror line, so the one
 * account-coloured cell stays single. Exported for tests.
 */
export function pattern(id: string, withAccent = true) {
  const r = rng(hash(id));
  // Pick among the 19 distinct looks, so empty, square and dot (which look the
  // same at every turn) are not four times as common as the rest.
  const pick = (): Cell => {
    const n = Math.floor(r() * 19);
    if (n < 3) return { shape: [0, 1, 5][n], rot: 0 };
    return { shape: [2, 3, 4, 6][(n - 3) >> 2], rot: ((n - 3) & 3) * 90 };
  };
  const anti = r() < 0.5; // mirror across the top-right to bottom-left diagonal
  let cells: { x: number; y: number; cell: Cell; flip: string }[] = [];
  // Redraw nearly blank tiles (fewer than two inked cells), the solid all-square
  // block, and faces (a row holding two marks).
  do {
    const own = new Map<string, Cell>();
    cells = [];
    for (let y = 0; y < 2; y++)
      for (let x = 0; x < 2; x++) {
        const mirrored = anti ? x + y > 1 : x > y;
        const key = !mirrored ? `${x},${y}` : anti ? `${1 - y},${1 - x}` : `${y},${x}`;
        if (!own.has(key)) own.set(key, pick());
        const flip = !mirrored ? "" : anti ? " matrix(0 -1 -1 0 0 0)" : " matrix(0 1 1 0 0 0)";
        cells.push({ x, y, cell: own.get(key)!, flip });
      }
  } while (
    cells.filter((c) => c.cell.shape).length < 2 ||
    cells.every((c) => c.cell.shape === 1) ||
    [0, 2].some((i) => MARKS.has(cells[i].cell.shape) && MARKS.has(cells[i + 1].cell.shape))
  );
  const selfCells = cells.filter((c) => (anti ? c.x + c.y === 1 : c.x === c.y));
  const accent = withAccent ? selfCells[Math.floor(r() * 3)] : undefined;
  if (accent && !accent.cell.shape) accent.cell.shape = 1;
  return { cells, accent };
}

export function Avatar({ id, account, status, size = 32 }: { id: string; account: string | null; status: Status; size?: number }) {
  const small = size < 24;
  const border = small ? 1.5 : 2;
  const inset = border + (small ? 1.5 : 2.5);
  const { cells, accent } = pattern(id, !small);
  // Below 24px a 2×2 grid turns to noise: draw one cell's shape, full size. Skip
  // squares when another shape exists, since a full square is just a grey block.
  const first = cells.find((c) => c.cell.shape > 1) ?? cells.find((c) => c.cell.shape)!;
  const shown = small ? [{ ...first, x: 0, y: 0, flip: "" }] : cells;
  const cell = (size - 2 * inset) / (small ? 1 : 2);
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
        {shown.map((c, i) =>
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
