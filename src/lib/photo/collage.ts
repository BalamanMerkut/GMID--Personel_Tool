// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Kolaj şablonları: her kutu birim kare içinde [x, y, w, h].
export type Cell = [number, number, number, number];
export interface Template {
  id: string;
  n: number;
  cells: Cell[];
}

/** Satır satır: counts[i] = i. satırdaki kutu sayısı. */
function rows(counts: number[], heights?: number[]): Cell[] {
  const hs = heights ?? counts.map(() => 1 / counts.length);
  const out: Cell[] = [];
  let y = 0;
  counts.forEach((k, i) => {
    for (let j = 0; j < k; j++) out.push([j / k, y, 1 / k, hs[i]]);
    y += hs[i];
  });
  return out;
}

/** Sütun sütun. */
function cols(counts: number[], widths?: number[]): Cell[] {
  return rows(counts, widths).map(([x, y, w, h]) => [y, x, h, w]);
}

/** Bir büyük kutu ve karşısında üst üste/yan yana k kutu. */
function big(side: "left" | "right" | "top" | "bottom", k: number, r = 0.62): Cell[] {
  const small = 1 - r;
  if (side === "left" || side === "right") {
    const bx = side === "left" ? 0 : small;
    const sx = side === "left" ? r : 0;
    return [[bx, 0, r, 1], ...Array.from({ length: k }, (_, i) => [sx, i / k, small, 1 / k] as Cell)];
  }
  const by = side === "top" ? 0 : small;
  const sy = side === "top" ? r : 0;
  return [[0, by, 1, r], ...Array.from({ length: k }, (_, i) => [i / k, sy, 1 / k, small] as Cell)];
}

/** 3×3 ızgarada sol üstte 2×2 büyük kutu. */
function corner(): Cell[] {
  const t = 1 / 3;
  return [[0, 0, 2 * t, 2 * t], [2 * t, 0, t, t], [2 * t, t, t, t], [0, 2 * t, t, t], [t, 2 * t, t, t], [2 * t, 2 * t, t, t]];
}

/** Solda büyük, sağda 2×2. */
function bigQuad(): Cell[] {
  return [[0, 0, 0.5, 1], [0.5, 0, 0.25, 0.5], [0.75, 0, 0.25, 0.5], [0.5, 0.5, 0.25, 0.5], [0.75, 0.5, 0.25, 0.5]];
}

const LIST: Cell[][] = [
  cols([1, 1]), rows([1, 1]), cols([1, 1], [0.64, 0.36]), rows([1, 1], [0.62, 0.38]),
  cols([1, 1, 1]), rows([1, 1, 1]), big("left", 2), big("top", 2), big("right", 2), big("bottom", 2),
  rows([2, 2]), cols([1, 1, 1, 1]), big("left", 3), big("top", 3), rows([1, 3]), rows([3, 1]), rows([1, 2, 1]),
  rows([2, 3]), rows([3, 2]), cols([2, 3]), big("left", 4), big("top", 4), bigQuad(),
  rows([3, 3]), rows([2, 2, 2]), corner(), rows([1, 2, 3]), rows([2, 4]),
  rows([3, 4]), rows([2, 3, 2]), rows([1, 3, 3]),
  rows([4, 4]), rows([2, 2, 2, 2]), rows([3, 2, 3]), rows([1, 3, 4]),
  rows([3, 3, 3]), rows([2, 3, 4]), rows([4, 1, 4]),
];

export const TEMPLATES: Template[] = LIST.map((cells, i) => ({ id: `t${i}`, n: cells.length, cells }));

export const RATIOS: { id: string; label: string; w: number; h: number }[] = [
  { id: "1:1", label: "Kare", w: 1, h: 1 },
  { id: "4:5", label: "Instagram", w: 4, h: 5 },
  { id: "9:16", label: "Hikâye", w: 9, h: 16 },
  { id: "16:9", label: "Yatay", w: 16, h: 9 },
  { id: "3:2", label: "Fotoğraf", w: 3, h: 2 },
  { id: "a4", label: "A4 baskı", w: 1, h: 1.4142 },
];

/** Boşluklar düşülmüş kutu dikdörtgeni (piksel). */
export function cellRect(c: Cell, W: number, H: number, g: number) {
  const e = 1e-6;
  const l = c[0] * W + (c[0] < e ? g : g / 2);
  const t = c[1] * H + (c[1] < e ? g : g / 2);
  const r = (c[0] + c[2]) * W - (c[0] + c[2] > 1 - e ? g : g / 2);
  const b = (c[1] + c[3]) * H - (c[1] + c[3] > 1 - e ? g : g / 2);
  return { x: l, y: t, w: Math.max(1, r - l), h: Math.max(1, b - t) };
}
