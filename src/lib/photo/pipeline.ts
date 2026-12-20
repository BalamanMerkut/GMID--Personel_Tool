// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Fotoğraf düzenleyicinin görüntü işleme çekirdeği: geometri (döndür, aynala, düzleştir, kırp),
// ışık/renk ayarları ve hazır filtreler. Hepsi tarayıcının kendi Canvas'ında, piksel piksel çalışır.

export interface Adjust {
  exposure: number;
  brightness: number;
  contrast: number;
  highlights: number;
  shadows: number;
  saturation: number;
  vibrance: number;
  warmth: number;
  tint: number;
  sharpness: number;
  grain: number;
  vignette: number;
  fade: number;
}

export const ZERO: Adjust = {
  exposure: 0, brightness: 0, contrast: 0, highlights: 0, shadows: 0, saturation: 0, vibrance: 0,
  warmth: 0, tint: 0, sharpness: 0, grain: 0, vignette: 0, fade: 0,
};

export const SLIDERS: { key: keyof Adjust; label: string; min: number; max: number; group: "ışık" | "renk" | "ayrıntı" }[] = [
  { key: "exposure", label: "Pozlama", min: -100, max: 100, group: "ışık" },
  { key: "brightness", label: "Parlaklık", min: -100, max: 100, group: "ışık" },
  { key: "contrast", label: "Kontrast", min: -100, max: 100, group: "ışık" },
  { key: "highlights", label: "Parlak alanlar", min: -100, max: 100, group: "ışık" },
  { key: "shadows", label: "Gölgeler", min: -100, max: 100, group: "ışık" },
  { key: "saturation", label: "Doygunluk", min: -100, max: 100, group: "renk" },
  { key: "vibrance", label: "Canlılık", min: -100, max: 100, group: "renk" },
  { key: "warmth", label: "Sıcaklık", min: -100, max: 100, group: "renk" },
  { key: "tint", label: "Ton (yeşil ↔ mor)", min: -100, max: 100, group: "renk" },
  { key: "sharpness", label: "Keskinlik", min: 0, max: 100, group: "ayrıntı" },
  { key: "grain", label: "Grenlilik", min: 0, max: 100, group: "ayrıntı" },
  { key: "vignette", label: "Kenar karartma", min: 0, max: 100, group: "ayrıntı" },
  { key: "fade", label: "Soluklaştır", min: 0, max: 100, group: "ayrıntı" },
];

type RGB = [number, number, number];
export interface Preset {
  id: string;
  name: string;
  adj: Partial<Adjust>;
  gray?: number;
  sepia?: number;
  /** Gölgelere ve parlak alanlara eklenen renk (bölünmüş tonlama). */
  split?: { sh: RGB; hi: RGB };
}

export const PRESETS: Preset[] = [
  { id: "none", name: "Yok", adj: {} },
  { id: "vivid", name: "Canlı", adj: { saturation: 28, vibrance: 22, contrast: 12 } },
  { id: "cine", name: "Sinematik", adj: { contrast: 18, saturation: -12, fade: 10 }, split: { sh: [-0.02, 0.05, 0.09], hi: [0.08, 0.035, -0.02] } },
  { id: "bw", name: "Siyah beyaz", adj: { contrast: 15 }, gray: 1 },
  { id: "bwd", name: "Dramatik SB", adj: { contrast: 45, vignette: 40, shadows: -10 }, gray: 1 },
  { id: "vintage", name: "Vintage", adj: { fade: 30, saturation: -20, warmth: 15, vignette: 25, grain: 15 }, sepia: 0.35 },
  { id: "warm", name: "Sıcak", adj: { warmth: 35, saturation: 8 } },
  { id: "cool", name: "Soğuk", adj: { warmth: -35, tint: -5 } },
  { id: "faded", name: "Solgun", adj: { fade: 40, contrast: -15, saturation: -15 } },
  { id: "golden", name: "Altın saat", adj: { warmth: 40, exposure: 8, highlights: -10 }, split: { sh: [0.02, 0, -0.03], hi: [0.08, 0.05, 0] } },
  { id: "night", name: "Gece", adj: { exposure: -15, warmth: -30, contrast: 20, vignette: 35 } },
  { id: "film", name: "Film", adj: { grain: 30, fade: 15, contrast: 10, saturation: -10 }, split: { sh: [0, 0.03, 0.05], hi: [0.04, 0.02, 0] } },
  { id: "pastel", name: "Pastel", adj: { fade: 25, saturation: -25, brightness: 10, contrast: -20 } },
  { id: "neon", name: "Neon", adj: { saturation: 55, contrast: 30, tint: 15, vignette: 20 } },
  { id: "sepia", name: "Sepya", adj: { contrast: 5 }, sepia: 1 },
  { id: "matte", name: "Mat", adj: { contrast: -20, fade: 35, highlights: -20 } },
  { id: "bright", name: "Aydınlık", adj: { exposure: 15, shadows: 30, highlights: -20, vibrance: 20 } },
  { id: "retro", name: "Retro", adj: { warmth: 20, saturation: 15, fade: 20, grain: 20, vignette: 30 }, sepia: 0.2 },
  { id: "dark", name: "Karanlık", adj: { exposure: -20, saturation: -40, contrast: 35, vignette: 50 } },
  { id: "nature", name: "Doğa", adj: { vibrance: 35, tint: -10, contrast: 10 } },
  { id: "portrait", name: "Portre", adj: { warmth: 10, shadows: 15, contrast: -5, vibrance: 10 } },
];

export interface Effective {
  a: Adjust;
  gray: number;
  sepia: number;
  split: { sh: RGB; hi: RGB } | null;
}

export function effective(adj: Adjust, preset: Preset, t: number): Effective {
  const a = { ...adj };
  for (const [k, v] of Object.entries(preset.adj) as [keyof Adjust, number][]) a[k] = a[k] + v * t;
  return {
    a,
    gray: (preset.gray ?? 0) * t,
    sepia: (preset.sepia ?? 0) * t,
    split: preset.split ? { sh: preset.split.sh.map((x) => x * t) as RGB, hi: preset.split.hi.map((x) => x * t) as RGB } : null,
  };
}

export function isNeutral(e: Effective) {
  return !e.gray && !e.sepia && !e.split && Object.values(e.a).every((v) => Math.abs(v) < 0.01);
}

/** Işık ve renk ayarlarını piksellere uygular (yerinde). */
export function applyAdjust(img: ImageData, e: Effective, seed = 7) {
  const d = img.data;
  const W = img.width;
  const H = img.height;
  const a = e.a;
  const ex = Math.pow(2, (a.exposure / 100) * 1.5);
  const br = (a.brightness / 100) * 0.25;
  const c = a.contrast / 100;
  const k = c >= 0 ? 1 + c * 1.4 : 1 + c * 0.8;
  const sh = (a.shadows / 100) * 0.5;
  const hi = (a.highlights / 100) * 0.45;
  const w = (a.warmth / 100) * 0.09;
  const tn = (a.tint / 100) * 0.07;
  const sat = 1 + a.saturation / 100;
  const vib = a.vibrance / 100;
  const fade = (a.fade / 100) * 0.22;
  const vg = (a.vignette / 100) * 0.85;
  const gr = (a.grain / 100) * 0.16;
  const gray = e.gray;
  const sep = e.sepia;
  const sp = e.split;
  let rnd = seed >>> 0 || 1;
  const cx = W / 2;
  const cy = H / 2;
  const maxd = Math.sqrt(cx * cx + cy * cy);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = (y * W + x) * 4;
      let r = d[i] / 255;
      let g = d[i + 1] / 255;
      let b = d[i + 2] / 255;
      r = r * ex + br;
      g = g * ex + br;
      b = b * ex + br;
      r = (r - 0.5) * k + 0.5;
      g = (g - 0.5) * k + 0.5;
      b = (b - 0.5) * k + 0.5;
      let L = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const Lc = L < 0 ? 0 : L > 1 ? 1 : L;
      if (sh || hi) {
        const add = sh * (1 - Lc) * (1 - Lc) + hi * Lc * Lc;
        r += add;
        g += add;
        b += add;
      }
      r += w;
      b -= w;
      g -= tn;
      L = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      let s = sat;
      if (vib) {
        const mx = Math.max(r, g, b);
        const mn = Math.min(r, g, b);
        s *= 1 + vib * (1 - Math.min(1, mx - mn) * 1.5);
      }
      if (s !== 1) {
        r = L + (r - L) * s;
        g = L + (g - L) * s;
        b = L + (b - L) * s;
      }
      if (gray) {
        r += (L - r) * gray;
        g += (L - g) * gray;
        b += (L - b) * gray;
      }
      if (sep) {
        const sr = r * 0.393 + g * 0.769 + b * 0.189;
        const sg = r * 0.349 + g * 0.686 + b * 0.168;
        const sb = r * 0.272 + g * 0.534 + b * 0.131;
        r += (sr - r) * sep;
        g += (sg - g) * sep;
        b += (sb - b) * sep;
      }
      if (sp) {
        const l2 = L < 0 ? 0 : L > 1 ? 1 : L;
        r += sp.sh[0] * (1 - l2) + sp.hi[0] * l2;
        g += sp.sh[1] * (1 - l2) + sp.hi[1] * l2;
        b += sp.sh[2] * (1 - l2) + sp.hi[2] * l2;
      }
      if (fade) {
        r = r * (1 - fade) + fade * 0.55;
        g = g * (1 - fade) + fade * 0.55;
        b = b * (1 - fade) + fade * 0.55;
      }
      if (vg) {
        const dx = x - cx;
        const dy = y - cy;
        const dd = Math.sqrt(dx * dx + dy * dy) / maxd;
        const t = dd < 0.45 ? 0 : (dd - 0.45) / 0.55;
        const m = 1 - vg * t * t;
        r *= m;
        g *= m;
        b *= m;
      }
      if (gr) {
        rnd ^= rnd << 13;
        rnd ^= rnd >>> 17;
        rnd ^= rnd << 5;
        const n = ((rnd >>> 0) / 4294967296 - 0.5) * gr;
        r += n;
        g += n;
        b += n;
      }
      d[i] = r * 255;
      d[i + 1] = g * 255;
      d[i + 2] = b * 255;
    }
  }
}

/** Keskinleştirme (3×3 maske). */
export function sharpen(img: ImageData, amount: number) {
  if (amount <= 0) return;
  const k = (amount / 100) * 0.9;
  const W = img.width;
  const H = img.height;
  const s = new Uint8ClampedArray(img.data);
  const d = img.data;
  for (let y = 1; y < H - 1; y++) {
    for (let x = 1; x < W - 1; x++) {
      const i = (y * W + x) * 4;
      for (let c = 0; c < 3; c++) {
        const v = s[i + c];
        const lap = 4 * v - s[i + c - 4] - s[i + c + 4] - s[i + c - W * 4] - s[i + c + W * 4];
        d[i + c] = v + lap * k;
      }
    }
  }
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Geo {
  rot: 0 | 90 | 180 | 270;
  flipH: boolean;
  flipV: boolean;
  /** Düzleştirme açısı (derece). Köşelerde boşluk kalmasın diye resim hafif büyütülür. */
  angle: number;
  /** Çerçeve içinde 0–1 arası kırpma alanı. */
  crop: Rect;
}

export const GEO0: Geo = { rot: 0, flipH: false, flipV: false, angle: 0, crop: { x: 0, y: 0, w: 1, h: 1 } };

export type Src = { width: number; height: number } & CanvasImageSource;

/** Döndürülmüş resmin (çerçevenin) boyutu. */
export function frameSize(src: { width: number; height: number }, geo: Geo) {
  const sw = geo.rot % 180 ? src.height : src.width;
  const sh = geo.rot % 180 ? src.width : src.height;
  return { W: sw, H: sh };
}

function coverZoom(W: number, H: number, deg: number) {
  const t = (Math.abs(deg) * Math.PI) / 180;
  const c = Math.cos(t);
  const s = Math.sin(t);
  return Math.max((W * c + H * s) / W, (W * s + H * c) / H);
}

/** Çerçevenin `crop` bölgesini `s` ölçeğinde, (0,0)'dan başlayarak çizer. */
export function drawGeo(ctx: CanvasRenderingContext2D, src: Src, geo: Geo, s: number, crop: Rect = geo.crop) {
  const { W, H } = frameSize(src, geo);
  ctx.save();
  ctx.imageSmoothingQuality = "high";
  ctx.scale(s, s);
  ctx.translate(-crop.x * W, -crop.y * H);
  ctx.translate(W / 2, H / 2);
  if (geo.angle) {
    ctx.rotate((geo.angle * Math.PI) / 180);
    const z = coverZoom(W, H, geo.angle);
    ctx.scale(z, z);
  }
  ctx.rotate((geo.rot * Math.PI) / 180);
  ctx.scale(geo.flipH ? -1 : 1, geo.flipV ? -1 : 1);
  ctx.drawImage(src, -src.width / 2, -src.height / 2);
  ctx.restore();
}

export function canvas(w: number, h: number) {
  const c = document.createElement("canvas");
  c.width = Math.max(1, Math.round(w));
  c.height = Math.max(1, Math.round(h));
  return c;
}

/** Geometri + ayarlar uygulanmış taban resim. */
export function baseImage(src: Src, geo: Geo, e: Effective, s: number, crop: Rect = geo.crop) {
  const { W, H } = frameSize(src, geo);
  const c = canvas(crop.w * W * s, crop.h * H * s);
  const ctx = c.getContext("2d", { willReadFrequently: true })!;
  drawGeo(ctx, src, geo, s, crop);
  if (!isNeutral(e)) {
    const img = ctx.getImageData(0, 0, c.width, c.height);
    applyAdjust(img, e);
    sharpen(img, e.a.sharpness);
    ctx.putImageData(img, 0, 0);
  }
  return c;
}
