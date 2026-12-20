// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Fotoğrafın üstündeki katmanlar (yazı, emoji, şekil, fırça, bulanık/mozaik fırçası) ve son resmin çizimi.
// Katman koordinatları "çerçeve" pikselindedir (döndürülmüş resmin tam çözünürlüğü); kırpma değişse de
// katmanlar resimdeki yerinde kalır.
import { canvas, type Rect } from "./pipeline";

export interface TextLayer {
  id: string;
  kind: "text";
  x: number;
  y: number;
  size: number;
  rot: number;
  text: string;
  color: string;
  font: string;
  bold: boolean;
  /** Kenar çizgisi rengi; boşsa yok. */
  outline: string;
  /** Arkasında yarı saydam kutu. */
  box: boolean;
}

export interface ShapeLayer {
  id: string;
  kind: "shape";
  shape: "arrow" | "line" | "rect" | "ellipse";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  width: number;
  fill: boolean;
}

export interface StrokeLayer {
  id: string;
  kind: "stroke";
  mode: "pen" | "blur" | "mosaic";
  points: number[];
  color: string;
  width: number;
}

export type Layer = TextLayer | ShapeLayer | StrokeLayer;

export interface Frame {
  /** Kenarlık kalınlığı: kısa kenarın yüzdesi. */
  border: number;
  color: string;
  /** Köşe yuvarlaklığı: kısa kenarın yüzdesi (50 = daire/elips). */
  radius: number;
}

export const FRAME0: Frame = { border: 0, color: "#ffffff", radius: 0 };

export const FONTS: { id: string; label: string; css: string }[] = [
  { id: "sans", label: "Sade", css: "'Segoe UI', 'Inter', system-ui, sans-serif" },
  { id: "impact", label: "Meme (kalın)", css: "Impact, 'Haettenschweiler', 'Arial Black', sans-serif" },
  { id: "serif", label: "Klasik", css: "Georgia, 'Times New Roman', serif" },
  { id: "hand", label: "El yazısı", css: "'Segoe Script', 'Comic Sans MS', cursive" },
  { id: "mono", label: "Daktilo", css: "Consolas, 'Courier New', monospace" },
  { id: "display", label: "Başlık", css: "'Bahnschrift', 'Arial Narrow', sans-serif" },
];

export function fontCss(l: TextLayer) {
  const f = FONTS.find((x) => x.id === l.font)?.css ?? FONTS[0].css;
  return `${l.bold ? "700" : "400"} ${l.size}px ${f}`;
}

/** Yazının kutusu (yerel koordinatlarda, merkez 0,0). */
export function textBox(ctx: CanvasRenderingContext2D, l: TextLayer) {
  ctx.save();
  ctx.font = fontCss(l);
  const lines = l.text.split("\n");
  const w = Math.max(...lines.map((s) => ctx.measureText(s || " ").width));
  ctx.restore();
  const lh = l.size * 1.15;
  const pad = l.box ? l.size * 0.35 : l.outline ? l.size * 0.08 : 0;
  return { w: w + pad * 2, h: lh * lines.length + pad * 2, lh, lines };
}

let measure: CanvasRenderingContext2D | null = null;
function mctx() {
  measure ??= canvas(2, 2).getContext("2d")!;
  return measure;
}

function drawText(ctx: CanvasRenderingContext2D, l: TextLayer) {
  const b = textBox(ctx, l);
  ctx.save();
  ctx.translate(l.x, l.y);
  ctx.rotate((l.rot * Math.PI) / 180);
  if (l.box) {
    ctx.fillStyle = "rgba(0,0,0,0.55)";
    const r = l.size * 0.25;
    ctx.beginPath();
    ctx.roundRect(-b.w / 2, -b.h / 2, b.w, b.h, r);
    ctx.fill();
  }
  ctx.font = fontCss(l);
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.lineJoin = "round";
  const top = -((b.lines.length - 1) * b.lh) / 2;
  b.lines.forEach((s, i) => {
    const y = top + i * b.lh;
    if (l.outline) {
      ctx.strokeStyle = l.outline;
      ctx.lineWidth = Math.max(2, l.size * 0.12);
      ctx.strokeText(s, 0, y);
    }
    ctx.fillStyle = l.color;
    ctx.fillText(s, 0, y);
  });
  ctx.restore();
}

function drawShape(ctx: CanvasRenderingContext2D, l: ShapeLayer) {
  ctx.save();
  ctx.strokeStyle = l.color;
  ctx.fillStyle = l.color;
  ctx.lineWidth = l.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  const x = Math.min(l.x1, l.x2);
  const y = Math.min(l.y1, l.y2);
  const w = Math.abs(l.x2 - l.x1);
  const h = Math.abs(l.y2 - l.y1);
  ctx.beginPath();
  if (l.shape === "rect") {
    ctx.roundRect(x, y, w, h, l.width * 0.8);
    if (l.fill) ctx.fill();
    else ctx.stroke();
  } else if (l.shape === "ellipse") {
    ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
    if (l.fill) ctx.fill();
    else ctx.stroke();
  } else {
    ctx.moveTo(l.x1, l.y1);
    ctx.lineTo(l.x2, l.y2);
    ctx.stroke();
    if (l.shape === "arrow") {
      const a = Math.atan2(l.y2 - l.y1, l.x2 - l.x1);
      const hl = Math.max(l.width * 3.2, 14);
      ctx.beginPath();
      ctx.moveTo(l.x2, l.y2);
      ctx.lineTo(l.x2 - hl * Math.cos(a - 0.45), l.y2 - hl * Math.sin(a - 0.45));
      ctx.lineTo(l.x2 - hl * Math.cos(a + 0.45), l.y2 - hl * Math.sin(a + 0.45));
      ctx.closePath();
      ctx.fill();
    }
  }
  ctx.restore();
}

function strokePath(ctx: CanvasRenderingContext2D, l: StrokeLayer) {
  const p = l.points;
  ctx.lineWidth = l.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(p[0], p[1]);
  if (p.length === 2) ctx.lineTo(p[0] + 0.01, p[1]);
  for (let i = 2; i < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]);
  ctx.stroke();
}

/**
 * Taban resmin (kırpılmış, `s` ölçekli) üstüne katmanları çizer. `crop` çerçeve pikselinde kırpma
 * kökenidir; `minDim` bulanıklık/mozaik gücünü resmin boyuna göre ayarlamak için kısa kenar.
 */
export function drawLayers(base: HTMLCanvasElement, layers: Layer[], s: number, origin: { x: number; y: number }, minDim: number) {
  const ctx = base.getContext("2d")!;
  const hide = layers.filter((l): l is StrokeLayer => l.kind === "stroke" && l.mode !== "pen");
  for (const mode of ["blur", "mosaic"] as const) {
    const list = hide.filter((l) => l.mode === mode);
    if (!list.length) continue;
    const fx = canvas(base.width, base.height);
    const f = fx.getContext("2d")!;
    if (mode === "blur") {
      f.filter = `blur(${Math.max(2, minDim * 0.014 * s)}px)`;
      f.drawImage(base, 0, 0);
      f.filter = "none";
    } else {
      const block = Math.max(4, minDim * 0.022 * s);
      const sm = canvas(base.width / block, base.height / block);
      sm.getContext("2d")!.drawImage(base, 0, 0, sm.width, sm.height);
      f.imageSmoothingEnabled = false;
      f.drawImage(sm, 0, 0, base.width, base.height);
    }
    const m = canvas(base.width, base.height);
    const mc = m.getContext("2d")!;
    mc.setTransform(s, 0, 0, s, -origin.x * s, -origin.y * s);
    mc.strokeStyle = "#000";
    for (const l of list) strokePath(mc, l);
    f.globalCompositeOperation = "destination-in";
    f.drawImage(m, 0, 0);
    ctx.drawImage(fx, 0, 0);
  }
  ctx.save();
  ctx.setTransform(s, 0, 0, s, -origin.x * s, -origin.y * s);
  for (const l of layers) {
    if (l.kind === "text") drawText(ctx, l);
    else if (l.kind === "shape") drawShape(ctx, l);
    else if (l.mode === "pen") {
      ctx.strokeStyle = l.color;
      strokePath(ctx, l);
    }
  }
  ctx.restore();
}

/** Kenarlık ve köşe yuvarlaklığıyla son resim. */
export function framed(img: HTMLCanvasElement, fr: Frame, s: number, minDim: number) {
  const b = Math.round((fr.border / 100) * minDim * s);
  const out = canvas(img.width + b * 2, img.height + b * 2);
  const ctx = out.getContext("2d")!;
  const r = (fr.radius / 100) * Math.min(out.width, out.height);
  ctx.save();
  if (r > 0) {
    ctx.beginPath();
    if (fr.radius >= 50) ctx.ellipse(out.width / 2, out.height / 2, out.width / 2, out.height / 2, 0, 0, Math.PI * 2);
    else ctx.roundRect(0, 0, out.width, out.height, r);
    ctx.clip();
  }
  if (b) {
    ctx.fillStyle = fr.color;
    ctx.fillRect(0, 0, out.width, out.height);
  }
  if (b && r > 0 && fr.radius < 50) {
    ctx.beginPath();
    ctx.roundRect(b, b, img.width, img.height, Math.max(0, r - b));
    ctx.clip();
  }
  ctx.drawImage(img, b, b);
  ctx.restore();
  return out;
}

/** Tıklanan noktadaki en üstteki seçilebilir katman. */
export function hit(layers: Layer[], x: number, y: number, tol: number): Layer | null {
  for (let i = layers.length - 1; i >= 0; i--) {
    const l = layers[i];
    if (l.kind === "text") {
      const b = textBox(mctx(), l);
      const a = (-l.rot * Math.PI) / 180;
      const dx = x - l.x;
      const dy = y - l.y;
      const lx = dx * Math.cos(a) - dy * Math.sin(a);
      const ly = dx * Math.sin(a) + dy * Math.cos(a);
      if (Math.abs(lx) <= b.w / 2 + tol && Math.abs(ly) <= b.h / 2 + tol) return l;
    } else if (l.kind === "shape") {
      if (l.shape === "rect" || l.shape === "ellipse") {
        const x0 = Math.min(l.x1, l.x2) - tol;
        const y0 = Math.min(l.y1, l.y2) - tol;
        if (x >= x0 && y >= y0 && x <= Math.max(l.x1, l.x2) + tol && y <= Math.max(l.y1, l.y2) + tol) return l;
      } else if (segDist(x, y, l.x1, l.y1, l.x2, l.y2) <= l.width / 2 + tol) return l;
    }
  }
  return null;
}

function segDist(px: number, py: number, x1: number, y1: number, x2: number, y2: number) {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const L = dx * dx + dy * dy || 1;
  const t = Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / L));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

/** Seçili katmanın çerçeve pikselindeki dört köşesi (seçim kutusu için). */
export function corners(l: Layer): [number, number][] {
  if (l.kind === "text") {
    const b = textBox(mctx(), l);
    const a = (l.rot * Math.PI) / 180;
    return ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([sx, sy]) => {
      const lx = (sx * b.w) / 2 + sx * 6;
      const ly = (sy * b.h) / 2 + sy * 6;
      return [l.x + lx * Math.cos(a) - ly * Math.sin(a), l.y + lx * Math.sin(a) + ly * Math.cos(a)];
    });
  }
  if (l.kind === "shape") {
    const x0 = Math.min(l.x1, l.x2);
    const y0 = Math.min(l.y1, l.y2);
    const x1 = Math.max(l.x1, l.x2);
    const y1 = Math.max(l.y1, l.y2);
    return [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
  }
  return [];
}

export function move(l: Layer, dx: number, dy: number) {
  if (l.kind === "text") {
    l.x += dx;
    l.y += dy;
  } else if (l.kind === "shape") {
    l.x1 += dx;
    l.x2 += dx;
    l.y1 += dy;
    l.y2 += dy;
  }
}

export function cropPx(c: Rect, W: number, H: number) {
  return { x: c.x * W, y: c.y * H, w: c.w * W, h: c.h * H };
}
