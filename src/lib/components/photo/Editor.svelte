<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Fotoğraf düzenleyici: kırp/döndür, ışık-renk ayarları, hazır filtreler, yazı/emoji, çizim,
  // bulanık/mozaik ile gizleme, çerçeve ve hazır boyutlarla kaydetme. Önizleme ekran boyutunda,
  // kayıt tam çözünürlükte çizilir.
  import Neler from "../Neler.svelte";
  import Icon from "../../Icon.svelte";
  import type { IconName } from "../../icons";
  import { notify } from "../../toast.svelte";
  import { baseImage, canvas, effective, frameSize, GEO0, PRESETS, SLIDERS, ZERO, type Adjust, type Geo, type Rect } from "../../photo/pipeline";
  import { corners, drawLayers, FONTS, FRAME0, framed, hit, move, textBox, type Frame, type Layer, type ShapeLayer, type StrokeLayer, type TextLayer } from "../../photo/layers";
  import { copyImage, encode, loadImage, pickImages, saveAs, sizeText, stem, type Format } from "../../photo/io";

  type Tool = "crop" | "adjust" | "filter" | "text" | "draw" | "hide" | "frame" | "export";
  const TOOLS: { id: Tool; label: string; icon: IconName }[] = [
    { id: "crop", label: "Kırp", icon: "cut" },
    { id: "adjust", label: "Ayarlar", icon: "sparkle" },
    { id: "filter", label: "Filtreler", icon: "palette" },
    { id: "text", label: "Yazı", icon: "heading" },
    { id: "draw", label: "Çizim", icon: "edit" },
    { id: "hide", label: "Gizle", icon: "grid" },
    { id: "frame", label: "Çerçeve", icon: "image" },
    { id: "export", label: "Kaydet", icon: "download" },
  ];
  const COLORS = ["#ffffff", "#000000", "#e3c270", "#e06a6a", "#ff9f43", "#5cc08a", "#35a0a2", "#4a8cff", "#b57cff", "#ff8fc8"];
  const EMOJIS = ["😂", "🤣", "😍", "😎", "🥲", "😭", "😡", "🤯", "🥳", "😴", "🤔", "🙄", "😱", "🤡", "💀", "👻", "👀", "👍", "👎", "👏", "🙏", "💪", "🔥", "✨", "⭐", "❤️", "💔", "💯", "🎉", "🎮", "🏆", "⚽", "🍕", "☕", "🐱", "🐶", "🌈", "☀️", "🌙", "⚡"];
  const ASPECTS: { label: string; v: number | null | "orig" }[] = [
    { label: "Serbest", v: null }, { label: "Orijinal", v: "orig" }, { label: "1:1", v: 1 }, { label: "4:5", v: 4 / 5 },
    { label: "3:2", v: 3 / 2 }, { label: "16:9", v: 16 / 9 }, { label: "9:16", v: 9 / 16 },
  ];
  interface Target { id: string; label: string; w: number; h: number; maxKb?: number; round?: boolean; group: string }
  const TARGETS: Target[] = [
    { id: "avatar", label: "Profil resmi", w: 512, h: 512, round: true, group: "Discord" },
    { id: "banner", label: "Profil afişi", w: 680, h: 240, group: "Discord" },
    { id: "icon", label: "Sunucu simgesi", w: 512, h: 512, round: true, group: "Discord" },
    { id: "sbanner", label: "Sunucu afişi", w: 960, h: 540, group: "Discord" },
    { id: "emoji", label: "Emoji", w: 128, h: 128, maxKb: 256, group: "Discord" },
    { id: "igsq", label: "Gönderi (kare)", w: 1080, h: 1080, group: "Instagram" },
    { id: "igp", label: "Gönderi (dikey)", w: 1080, h: 1350, group: "Instagram" },
    { id: "story", label: "Hikâye / Reels", w: 1080, h: 1920, group: "Instagram" },
    { id: "yt", label: "YouTube kapağı", w: 1280, h: 720, group: "Diğer" },
    { id: "x", label: "X (Twitter) afişi", w: 1500, h: 500, group: "Diğer" },
    { id: "wall", label: "Masaüstü arka planı", w: 1920, h: 1080, group: "Diğer" },
    { id: "wall2k", label: "Arka plan (2K)", w: 2560, h: 1440, group: "Diğer" },
  ];
  const LONG = [0, 3840, 2560, 1920, 1280, 1080, 720];

  let { onempty }: { onempty?: (empty: boolean) => void } = $props();

  let src = $state.raw<ImageBitmap | null>(null);
  let path = $state("");
  let geo = $state<Geo>(structuredClone(GEO0));
  let adj = $state<Adjust>({ ...ZERO });
  let presetId = $state("none");
  let strength = $state(100);
  let layers = $state<Layer[]>([]);
  let frame = $state<Frame>({ ...FRAME0 });
  let tool = $state<Tool>("adjust");
  let selId = $state<string | null>(null);
  let drawSub = $state<"pen" | "arrow" | "line" | "rect" | "ellipse">("pen");
  let color = $state("#e06a6a");
  let width = $state(8);
  let fill = $state(false);
  let hideMode = $state<"blur" | "mosaic">("mosaic");
  let hideSize = $state(20);
  let aspect = $state<number | null>(null);
  let round = $state(false);
  let fmt = $state<Format>("png");
  let quality = $state(92);
  let target = $state<Target | null>(null);
  let longSide = $state(0);
  let compare = $state(false);
  let busy = $state(false);

  let cv = $state<HTMLCanvasElement>();
  let sw = $state(0);
  let sh = $state(0);
  let scale = 1;
  let border = 0;
  let baseKey = "";
  let baseCache: HTMLCanvasElement | null = null;
  let raf = 0;
  let thumbs = $state<Record<string, string>>({});
  let thumbKey = "";

  const preset = $derived(PRESETS.find((p) => p.id === presetId) ?? PRESETS[0]);
  const eff = $derived(effective(adj, preset, strength / 100));
  const sel = $derived(layers.find((l) => l.id === selId) ?? null);
  const dims = $derived(src ? frameSize(src, geo) : { W: 1, H: 1 });
  const minDim = $derived(Math.min(geo.crop.w * dims.W, geo.crop.h * dims.H));
  const outInfo = $derived.by(() => {
    if (!src) return "";
    const b = (frame.border / 100) * minDim * 2;
    let w = geo.crop.w * dims.W + b;
    let h = geo.crop.h * dims.H + b;
    if (target) return `${target.w}×${target.h}`;
    const k = longSide ? Math.min(1, longSide / Math.max(w, h)) : 1;
    w = Math.round(w * k);
    h = Math.round(h * k);
    return `${w}×${h}`;
  });

  // ——— Geçmiş (geri al / ileri al) ———
  let undo: string[] = [];
  let redo: string[] = [];
  let last = "";
  let canUndo = $state(false);
  let canRedo = $state(false);
  const snap = () => JSON.stringify({ geo, adj, presetId, strength, layers, frame });
  function restore(s: string) {
    const o = JSON.parse(s);
    geo = o.geo;
    adj = o.adj;
    presetId = o.presetId;
    strength = o.strength;
    layers = o.layers;
    frame = o.frame;
    if (selId && !layers.some((l) => l.id === selId)) selId = null;
  }
  function commit() {
    const now = snap();
    if (now === last) return;
    undo.push(last);
    if (undo.length > 80) undo.shift();
    redo = [];
    last = now;
    canUndo = true;
    canRedo = false;
  }
  function doUndo() {
    const prev = undo.pop();
    if (prev === undefined) return;
    redo.push(snap());
    restore(prev);
    last = snap();
    canUndo = undo.length > 0;
    canRedo = true;
  }
  function doRedo() {
    const next = redo.pop();
    if (next === undefined) return;
    undo.push(snap());
    restore(next);
    last = snap();
    canUndo = true;
    canRedo = redo.length > 0;
  }

  // ——— Açma ———
  export async function openPath(p: string) {
    try {
      busy = true;
      setImage(await loadImage(p), p);
    } catch (e) {
      notify(`Açılamadı: ${e}`, "info");
    } finally {
      busy = false;
    }
  }
  export function openBitmap(b: ImageBitmap, name: string) {
    setImage(b, name);
  }
  function setImage(b: ImageBitmap, p: string) {
    src = b;
    path = p;
    geo = structuredClone(GEO0);
    adj = { ...ZERO };
    presetId = "none";
    strength = 100;
    layers = [];
    frame = { ...FRAME0 };
    selId = null;
    aspect = null;
    round = false;
    target = null;
    baseKey = "";
    undo = [];
    redo = [];
    canUndo = canRedo = false;
    last = snap();
    onempty?.(false);
  }
  async function pick() {
    const [p] = await pickImages(false);
    if (p) await openPath(p);
  }
  function close() {
    src = null;
    path = "";
    onempty?.(true);
  }

  // ——— Çizim ———
  function schedule() {
    if (!raf) raf = requestAnimationFrame(draw);
  }
  $effect(() => {
    void JSON.stringify([geo, adj, presetId, strength, layers, frame, tool, selId, compare, sw, sh, round]);
    void src;
    schedule();
  });

  const FULL: Rect = { x: 0, y: 0, w: 1, h: 1 };

  function draw() {
    raf = 0;
    if (!src || !cv || sw < 50 || sh < 50) return;
    const { W, H } = dims;
    const cropMode = tool === "crop";
    const md = minDim;
    const b = cropMode ? 0 : (frame.border / 100) * md;
    const vw = cropMode ? W : geo.crop.w * W + 2 * b;
    const vh = cropMode ? H : geo.crop.h * H + 2 * b;
    const s = Math.min((sw - 24) / vw, (sh - 24) / vh, 3);
    scale = s;
    border = b;
    const dpr = devicePixelRatio || 1;
    const rs = s * dpr;
    const e = compare ? effective(ZERO, PRESETS[0], 0) : eff;
    const key = JSON.stringify([cropMode ? { ...geo, crop: null } : geo, compare, e, rs]);
    if (key !== baseKey || !baseCache) {
      baseCache = baseImage(src, geo, e, rs, cropMode ? FULL : geo.crop);
      baseKey = key;
    }
    let img = canvas(baseCache.width, baseCache.height);
    img.getContext("2d")!.drawImage(baseCache, 0, 0);
    if (!cropMode && !compare) {
      drawLayers(img, layers, rs, { x: geo.crop.x * W, y: geo.crop.y * H }, md);
      img = framed(img, frame, rs, md);
    }
    cv.width = img.width;
    cv.height = img.height;
    cv.style.width = `${img.width / dpr}px`;
    cv.style.height = `${img.height / dpr}px`;
    const ctx = cv.getContext("2d")!;
    ctx.drawImage(img, 0, 0);
    // Çerçeve pikselinden tuval pikseline.
    const ox = cropMode ? 0 : (b - geo.crop.x * W) * rs;
    const oy = cropMode ? 0 : (b - geo.crop.y * H) * rs;
    ctx.setTransform(rs, 0, 0, rs, ox, oy);
    if (cropMode) {
      const c = { x: geo.crop.x * W, y: geo.crop.y * H, w: geo.crop.w * W, h: geo.crop.h * H };
      ctx.fillStyle = "rgba(0,0,0,0.55)";
      ctx.beginPath();
      ctx.rect(0, 0, W, H);
      ctx.rect(c.x, c.y, c.w, c.h);
      ctx.fill("evenodd");
      const lw = 1.5 / s;
      ctx.strokeStyle = "rgba(255,255,255,0.35)";
      ctx.lineWidth = lw;
      for (const k of [1, 2]) {
        ctx.beginPath();
        ctx.moveTo(c.x + (c.w * k) / 3, c.y);
        ctx.lineTo(c.x + (c.w * k) / 3, c.y + c.h);
        ctx.moveTo(c.x, c.y + (c.h * k) / 3);
        ctx.lineTo(c.x + c.w, c.y + (c.h * k) / 3);
        ctx.stroke();
      }
      if (round) {
        ctx.strokeStyle = "rgba(227,194,112,0.9)";
        ctx.setLineDash([6 / s, 5 / s]);
        ctx.beginPath();
        ctx.ellipse(c.x + c.w / 2, c.y + c.h / 2, c.w / 2, c.h / 2, 0, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);
      }
      ctx.strokeStyle = "#e3c270";
      ctx.lineWidth = 2 / s;
      ctx.strokeRect(c.x, c.y, c.w, c.h);
      ctx.fillStyle = "#e3c270";
      const hs = 9 / s;
      for (const [x, y] of [[c.x, c.y], [c.x + c.w, c.y], [c.x, c.y + c.h], [c.x + c.w, c.y + c.h]]) ctx.fillRect(x - hs / 2, y - hs / 2, hs, hs);
    } else if (sel && !compare) {
      const pts = corners(sel);
      if (pts.length) {
        ctx.strokeStyle = "#e3c270";
        ctx.lineWidth = 1.5 / s;
        ctx.setLineDash([5 / s, 4 / s]);
        ctx.beginPath();
        pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
        ctx.closePath();
        ctx.stroke();
        ctx.setLineDash([]);
        if (sel.kind === "text") {
          const [hx, hy] = pts[1];
          ctx.fillStyle = "#e3c270";
          ctx.beginPath();
          ctx.arc(hx, hy, 7 / s, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  }

  // Filtre küçük resimleri.
  $effect(() => {
    if (!src) return;
    const key = JSON.stringify([geo.rot, geo.flipH, geo.flipV, geo.crop, path]);
    if (key === thumbKey) return;
    thumbKey = key;
    const s = 96 / Math.max(geo.crop.w * dims.W, geo.crop.h * dims.H);
    const out: Record<string, string> = {};
    for (const p of PRESETS) out[p.id] = baseImage(src, geo, effective(ZERO, p, 1), s).toDataURL("image/jpeg", 0.8);
    thumbs = out;
  });

  // ——— Fare ile etkileşim ———
  type Drag =
    | { k: "crop"; mode: string; x0: number; y0: number; c0: Rect }
    | { k: "move"; x0: number; y0: number; start: string }
    | { k: "handle"; cx: number; cy: number; d0: number; a0: number; size0: number; rot0: number }
    | { k: "stroke"; layer: StrokeLayer }
    | { k: "shape"; layer: ShapeLayer };
  let drag: Drag | null = null;

  function toFrame(e: PointerEvent) {
    const r = cv!.getBoundingClientRect();
    const px = (e.clientX - r.left) / scale;
    const py = (e.clientY - r.top) / scale;
    if (tool === "crop") return { x: px, y: py };
    return { x: px - border + geo.crop.x * dims.W, y: py - border + geo.crop.y * dims.H };
  }

  const uid = () => Math.random().toString(36).slice(2, 10);
  const brush = () => (width * minDim) / 400;

  function down(e: PointerEvent) {
    if (!src || e.button !== 0) return;
    const p = toFrame(e);
    const tol = 8 / scale;
    cv!.setPointerCapture(e.pointerId);
    if (tool === "crop") {
      const { W, H } = dims;
      const c = { x: geo.crop.x * W, y: geo.crop.y * H, w: geo.crop.w * W, h: geo.crop.h * H };
      const t = 14 / scale;
      const nearL = Math.abs(p.x - c.x) < t;
      const nearR = Math.abs(p.x - (c.x + c.w)) < t;
      const nearT = Math.abs(p.y - c.y) < t;
      const nearB = Math.abs(p.y - (c.y + c.h)) < t;
      let mode = (nearT ? "n" : nearB ? "s" : "") + (nearL ? "w" : nearR ? "e" : "");
      if (aspect && mode.length === 1) mode = "";
      if (!mode) mode = p.x > c.x && p.x < c.x + c.w && p.y > c.y && p.y < c.y + c.h ? "move" : "";
      if (mode) drag = { k: "crop", mode, x0: p.x, y0: p.y, c0: { ...geo.crop } };
      return;
    }
    if (tool === "draw" && drawSub === "pen") {
      const l: StrokeLayer = { id: uid(), kind: "stroke", mode: "pen", points: [p.x, p.y], color, width: brush() };
      layers.push(l);
      drag = { k: "stroke", layer: layers[layers.length - 1] as StrokeLayer };
      return;
    }
    if (tool === "hide") {
      const l: StrokeLayer = { id: uid(), kind: "stroke", mode: hideMode, points: [p.x, p.y], color: "#000", width: (hideSize * minDim) / 400 };
      layers.push(l);
      drag = { k: "stroke", layer: layers[layers.length - 1] as StrokeLayer };
      return;
    }
    // Seçili yazının döndür/büyüt tutamacı.
    if (sel?.kind === "text") {
      const [hx, hy] = corners(sel)[1];
      if (Math.hypot(p.x - hx, p.y - hy) < 12 / scale) {
        drag = { k: "handle", cx: sel.x, cy: sel.y, d0: Math.hypot(hx - sel.x, hy - sel.y), a0: Math.atan2(hy - sel.y, hx - sel.x), size0: sel.size, rot0: sel.rot };
        return;
      }
    }
    const h = hit(layers, p.x, p.y, tol);
    if (h) {
      selId = h.id;
      if (h.kind === "text") tool = "text";
      drag = { k: "move", x0: p.x, y0: p.y, start: JSON.stringify(h) };
      return;
    }
    if (tool === "draw") {
      const l: ShapeLayer = { id: uid(), kind: "shape", shape: drawSub as ShapeLayer["shape"], x1: p.x, y1: p.y, x2: p.x, y2: p.y, color, width: brush(), fill };
      layers.push(l);
      selId = l.id;
      drag = { k: "shape", layer: layers[layers.length - 1] as ShapeLayer };
      return;
    }
    selId = null;
  }

  function movePtr(e: PointerEvent) {
    if (!drag) return;
    const p = toFrame(e);
    if (drag.k === "crop") {
      const { W, H } = dims;
      const c0 = drag.c0;
      let x = c0.x * W;
      let y = c0.y * H;
      let w = c0.w * W;
      let h = c0.h * H;
      const dx = p.x - drag.x0;
      const dy = p.y - drag.y0;
      const m = drag.mode;
      const min = 24 / scale;
      if (m === "move") {
        x = Math.max(0, Math.min(W - w, x + dx));
        y = Math.max(0, Math.min(H - h, y + dy));
      } else {
        let x2 = x + w;
        let y2 = y + h;
        if (m.includes("w")) x = Math.max(0, Math.min(x2 - min, x + dx));
        if (m.includes("e")) x2 = Math.min(W, Math.max(x + min, x2 + dx));
        if (m.includes("n")) y = Math.max(0, Math.min(y2 - min, y + dy));
        if (m.includes("s")) y2 = Math.min(H, Math.max(y + min, y2 + dy));
        w = x2 - x;
        h = y2 - y;
        if (aspect) {
          // Köşe tutamacı: genişliğe göre yüksekliği ayarla, karşı köşe sabit kalsın.
          let nh = w / aspect;
          const ax = m.includes("w") ? x2 : x;
          const ay = m.includes("n") ? y2 : y;
          const maxH = m.includes("n") ? ay : H - ay;
          const maxW = m.includes("w") ? ax : W - ax;
          if (nh > maxH) nh = maxH;
          let nw = nh * aspect;
          if (nw > maxW) {
            nw = maxW;
            nh = nw / aspect;
          }
          w = nw;
          h = nh;
          x = m.includes("w") ? ax - w : ax;
          y = m.includes("n") ? ay - h : ay;
        }
      }
      geo.crop = { x: x / W, y: y / H, w: w / W, h: h / H };
    } else if (drag.k === "stroke") {
      drag.layer.points.push(p.x, p.y);
    } else if (drag.k === "shape") {
      drag.layer.x2 = p.x;
      drag.layer.y2 = p.y;
    } else if (drag.k === "move" && sel) {
      const o = JSON.parse(drag.start) as Layer;
      Object.assign(sel, o);
      move(sel, p.x - drag.x0, p.y - drag.y0);
    } else if (drag.k === "handle" && sel?.kind === "text") {
      const d = Math.hypot(p.x - drag.cx, p.y - drag.cy);
      const a = Math.atan2(p.y - drag.cy, p.x - drag.cx);
      sel.size = Math.max(6, (drag.size0 * d) / Math.max(1, drag.d0));
      let r = drag.rot0 + ((a - drag.a0) * 180) / Math.PI;
      for (const snapA of [-180, -90, 0, 90, 180]) if (Math.abs(r - snapA) < 4) r = snapA;
      sel.rot = r;
    }
    schedule();
  }

  function up() {
    if (!drag) return;
    if (drag.k === "shape") {
      const l = drag.layer;
      if (Math.hypot(l.x2 - l.x1, l.y2 - l.y1) < 4 / scale) {
        layers = layers.filter((x) => x.id !== l.id);
        selId = null;
      }
    }
    drag = null;
    commit();
  }

  // ——— Araç işlemleri ———
  function rotate(d: 90 | -90) {
    geo.rot = (((geo.rot + d) % 360) + 360) % 360 as Geo["rot"];
    geo.crop = { ...FULL };
    aspect = null;
    commit();
  }
  function flip(h: boolean) {
    if (h) geo.flipH = !geo.flipH;
    else geo.flipV = !geo.flipV;
    commit();
  }
  function setAspect(v: number | null | "orig", r = false) {
    round = r;
    const a = v === "orig" ? (src ? frameSize(src, { ...geo, rot: 0 }).W / frameSize(src, { ...geo, rot: 0 }).H : null) : v;
    aspect = a;
    if (!a) return;
    const { W, H } = dims;
    const cx = (geo.crop.x + geo.crop.w / 2) * W;
    const cy = (geo.crop.y + geo.crop.h / 2) * H;
    let w = W;
    let h = W / a;
    if (h > H) {
      h = H;
      w = H * a;
    }
    const x = Math.max(0, Math.min(W - w, cx - w / 2));
    const y = Math.max(0, Math.min(H - h, cy - h / 2));
    geo.crop = { x: x / W, y: y / H, w: w / W, h: h / H };
    commit();
  }
  function resetCrop() {
    geo = structuredClone(GEO0);
    aspect = null;
    round = false;
    commit();
  }
  function resetAdjust() {
    adj = { ...ZERO };
    commit();
  }

  function addText(text = "Yazı", opts: Partial<TextLayer> = {}) {
    const { W, H } = dims;
    const l: TextLayer = {
      id: uid(), kind: "text", text, color: "#ffffff", font: "sans", bold: true, outline: "#000000", box: false, rot: 0,
      size: minDim * 0.08, x: (geo.crop.x + geo.crop.w / 2) * W, y: (geo.crop.y + geo.crop.h / 2) * H, ...opts,
    };
    layers.push(l);
    selId = l.id;
    tool = "text";
    commit();
    queueMicrotask(() => (document.querySelector(".ed-text") as HTMLTextAreaElement | null)?.select());
  }
  function addMeme() {
    const { W, H } = dims;
    const cx = (geo.crop.x + geo.crop.w / 2) * W;
    const top = geo.crop.y * H;
    const ch = geo.crop.h * H;
    const size = minDim * 0.11;
    const base: Partial<TextLayer> = { font: "impact", bold: false, color: "#ffffff", outline: "#000000", size, x: cx };
    addText("ÜST YAZI", { ...base, y: top + size * 0.8 });
    addText("ALT YAZI", { ...base, y: top + ch - size * 0.8 });
  }
  function addEmoji(e: string) {
    addText(e, { outline: "", bold: false, size: minDim * 0.16, x: undefined as never, y: undefined as never });
    const l = layers[layers.length - 1] as TextLayer;
    l.x = (geo.crop.x + geo.crop.w / 2) * dims.W;
    l.y = (geo.crop.y + geo.crop.h / 2) * dims.H;
  }
  function removeSel() {
    if (!selId) return;
    layers = layers.filter((l) => l.id !== selId);
    selId = null;
    commit();
  }
  function toFront() {
    const i = layers.findIndex((l) => l.id === selId);
    if (i < 0) return;
    const [l] = layers.splice(i, 1);
    layers.push(l);
    commit();
  }
  function clearHide() {
    layers = layers.filter((l) => !(l.kind === "stroke" && l.mode !== "pen"));
    commit();
  }

  function chooseTarget(t: Target | null) {
    target = t;
    if (t) {
      setAspect(t.w / t.h, !!t.round);
      if (t.maxKb && fmt === "png") fmt = "png";
      tool = "crop";
      notify(`${t.label}: ${t.w}×${t.h}. Kırpma alanını istediğin yere taşı, sonra Kaydet.`, "info");
    }
  }

  // ——— Kaydetme ———
  function renderFull(): HTMLCanvasElement {
    const { W, H } = dims;
    const cw = geo.crop.w * W;
    const ch = geo.crop.h * H;
    const md = minDim;
    const bw = 2 * (frame.border / 100) * md;
    let s = Math.min(1, 8000 / Math.max(cw + bw, ch + bw));
    if (target) s = Math.max(target.w / (cw + bw), target.h / (ch + bw));
    else if (longSide) s = Math.min(s, longSide / Math.max(cw + bw, ch + bw));
    const img = baseImage(src!, geo, eff, s);
    drawLayers(img, layers, s, { x: geo.crop.x * W, y: geo.crop.y * H }, md);
    const out = framed(img, frame, s, md);
    if (!target || (out.width === target.w && out.height === target.h)) return out;
    const t = canvas(target.w, target.h);
    const k = Math.max(target.w / out.width, target.h / out.height);
    const ctx = t.getContext("2d")!;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(out, (target.w - out.width * k) / 2, (target.h - out.height * k) / 2, out.width * k, out.height * k);
    return t;
  }

  async function save() {
    if (!src) return;
    busy = true;
    try {
      const out = renderFull();
      const { blob, quality: q } = await encode(out, fmt, quality / 100, target?.maxKb ? target.maxKb * 1024 : 0);
      const p = await saveAs(blob, `${stem(path)}-gmid.${fmt}`, fmt);
      if (p) {
        const extra = target?.maxKb && q < quality / 100 ? ` · ${target.maxKb} KB sınırı için kalite %${Math.round(q * 100)}'e indirildi` : "";
        const over = target?.maxKb && blob.size > target.maxKb * 1024 ? ` · dikkat: ${target.maxKb} KB sınırının üstünde, JPG ya da WEBP seç` : "";
        notify(`Kaydedildi · ${out.width}×${out.height} · ${sizeText(blob.size)}${extra}${over}`, "check");
      }
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = false;
    }
  }

  async function copy() {
    if (!src) return;
    try {
      await copyImage(renderFull());
      notify("Panoya kopyalandı · Discord'da Ctrl+V", "copy");
    } catch (e) {
      notify(`Kopyalanamadı: ${e}`, "info");
    }
  }

  function key(e: KeyboardEvent) {
    if (!src) return;
    const t = e.target as HTMLElement;
    const typing = t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
    if ((e.ctrlKey || e.metaKey) && !typing) {
      const k = e.key.toLowerCase();
      if (k === "z" && !e.shiftKey) {
        e.preventDefault();
        doUndo();
      } else if (k === "y" || (k === "z" && e.shiftKey)) {
        e.preventDefault();
        doRedo();
      }
    } else if ((e.key === "Delete" || e.key === "Backspace") && !typing && selId) {
      e.preventDefault();
      removeSel();
    }
  }

  function setSlider(k: keyof Adjust, v: number) {
    adj[k] = v;
  }
</script>

<svelte:window onkeydown={key} />

{#if !src}
  <div class="empty panel">
    <span class="mark"><Icon name="image" size={30} /></span>
    <b class="title">{busy ? "Açılıyor…" : "Bir fotoğraf aç"}</b>
    <span class="sub">Sürükleyip bırak, <b>Ctrl+V</b> ile yapıştır ya da seç. JPG, PNG, WEBP, HEIC, TIFF…</span>
    <button class="btn" onclick={pick} disabled={busy}><Icon name="folder" size={15} />Fotoğraf seç</button>
  </div>
  <div class="neler-yer">
    <Neler
      liste={[
        { ikon: "cut", renk: "#e3c270", ad: "Kırp", yazi: "Profil resmi, sunucu afişi, YouTube kapağı, hikâye: hazır ölçüler." },
        { ikon: "palette", renk: "#a889e8", ad: "Ayar ve filtre", yazi: "Işık ve renk ayarı; tek tıkla hazır filtreler." },
        { ikon: "heading", renk: "#6f9fe8", ad: "Yazı ve emoji", yazi: "Fotoğrafın üstüne yazı ve emoji koy, sürükleyip yerleştir." },
        { ikon: "edit", renk: "#5cc08a", ad: "Çizim", yazi: "Üstüne serbestçe çiz, bir yeri göster." },
        { ikon: "grid", renk: "#ff9a4a", ad: "Gizle", yazi: "Yüz, isim ya da adres gibi yerleri okunmaz yap." },
        { ikon: "sparkle", renk: "#4fb6b0", ad: "Kolaj ve sticker", yazi: "Yukarıdaki sekmelerde: birkaç fotoğrafı birleştir, arka planı sil." },
      ]}
    />
  </div>
{:else}
  <div class="ed">
    <div class="top">
      <span class="name" title={path}>{stem(path)}</span>
      <div class="acts">
        <button class="ib" title="Geri al (Ctrl+Z)" disabled={!canUndo} onclick={doUndo}><Icon name="undo" size={16} /></button>
        <button class="ib" title="İleri al (Ctrl+Y)" disabled={!canRedo} onclick={doRedo}><Icon name="redo" size={16} /></button>
        <button class="btn ghost sm" title="Basılı tut: düzenlemeden önceki hali" onpointerdown={() => (compare = true)} onpointerup={() => (compare = false)} onpointerleave={() => (compare = false)}>Önce / sonra</button>
        <button class="btn ghost sm" onclick={pick}><Icon name="folder" size={13} />Başka aç</button>
        <button class="btn ghost sm" onclick={copy}><Icon name="copy" size={13} />Kopyala</button>
        <button class="btn sm" onclick={save} disabled={busy}><Icon name="download" size={13} />Kaydet</button>
        <button class="ib" title="Kapat" onclick={close}><Icon name="x" size={16} /></button>
      </div>
    </div>
    <div class="body">
      <nav class="tools">
        {#each TOOLS as t (t.id)}
          <button class:on={tool === t.id} onclick={() => (tool = t.id)}><Icon name={t.icon} size={18} /><span>{t.label}</span></button>
        {/each}
      </nav>
      <div class="stage" bind:clientWidth={sw} bind:clientHeight={sh}>
        <canvas
          bind:this={cv}
          class:crosshair={tool === "draw" || tool === "hide"}
          onpointerdown={down}
          onpointermove={movePtr}
          onpointerup={up}
          onpointercancel={up}
        ></canvas>
      </div>
      <aside class="side">
        {#if tool === "crop"}
          <h4>Oran</h4>
          <div class="chips">
            {#each ASPECTS as a (a.label)}
              <button class="chip-b" class:on={a.v === "orig" ? false : aspect === a.v && !round} onclick={() => setAspect(a.v)}>{a.label}</button>
            {/each}
          </div>
          <h4>Döndür ve aynala</h4>
          <div class="row">
            <button class="btn ghost sm" onclick={() => rotate(-90)}><Icon name="undo" size={13} />Sola</button>
            <button class="btn ghost sm" onclick={() => rotate(90)}><Icon name="redo" size={13} />Sağa</button>
            <button class="btn ghost sm" onclick={() => flip(true)}>↔ Yatay</button>
            <button class="btn ghost sm" onclick={() => flip(false)}>↕ Dikey</button>
          </div>
          <label class="sl">
            <span>Düzleştir <b>{geo.angle.toFixed(1).replace(".", ",")}°</b></span>
            <input type="range" min="-45" max="45" step="0.5" bind:value={geo.angle} onchange={commit} ondblclick={() => ((geo.angle = 0), commit())} />
          </label>
          <p class="hint">Köşelerden sürükleyerek kırp, ortadan tutup taşı. Kaydırıcıya çift tıkla: sıfırla.</p>
          <button class="btn ghost sm" onclick={resetCrop}><Icon name="restore" size={13} />Kırpmayı sıfırla</button>
        {:else if tool === "adjust"}
          {#each ["ışık", "renk", "ayrıntı"] as g (g)}
            <h4>{g === "ışık" ? "Işık" : g === "renk" ? "Renk" : "Ayrıntı"}</h4>
            {#each SLIDERS.filter((x) => x.group === g) as s (s.key)}
              <label class="sl">
                <span>{s.label} <b>{Math.round(adj[s.key])}</b></span>
                <input type="range" min={s.min} max={s.max} value={adj[s.key]} oninput={(e) => setSlider(s.key, +e.currentTarget.value)} onchange={commit} ondblclick={() => (setSlider(s.key, 0), commit())} />
              </label>
            {/each}
          {/each}
          <button class="btn ghost sm" onclick={resetAdjust}><Icon name="restore" size={13} />Hepsini sıfırla</button>
        {:else if tool === "filter"}
          <div class="fgrid">
            {#each PRESETS as p (p.id)}
              <button class="fl" class:on={presetId === p.id} onclick={() => ((presetId = p.id), commit())}>
                {#if thumbs[p.id]}<img src={thumbs[p.id]} alt="" />{:else}<span class="ph"></span>{/if}
                <span>{p.name}</span>
              </button>
            {/each}
          </div>
          {#if presetId !== "none"}
            <label class="sl">
              <span>Yoğunluk <b>%{strength}</b></span>
              <input type="range" min="0" max="100" bind:value={strength} onchange={commit} />
            </label>
          {/if}
        {:else if tool === "text"}
          <div class="row">
            <button class="btn sm" onclick={() => addText()}><Icon name="plus" size={13} />Yazı ekle</button>
            <button class="btn ghost sm" onclick={addMeme}>Meme yazısı</button>
          </div>
          {#if sel?.kind === "text"}
            <textarea class="ed-text" rows="3" bind:value={sel.text} onchange={commit}></textarea>
            <div class="row">
              <select bind:value={sel.font} onchange={commit} aria-label="Yazı tipi">
                {#each FONTS as f (f.id)}<option value={f.id}>{f.label}</option>{/each}
              </select>
              <button class="chip-b" class:on={sel.bold} onclick={() => sel?.kind === "text" && ((sel.bold = !sel.bold), commit())}><b>K</b></button>
            </div>
            <label class="sl">
              <span>Boyut <b>{Math.round(sel.size)}</b></span>
              <input type="range" min={Math.max(6, minDim * 0.02)} max={minDim * 0.4} bind:value={sel.size} onchange={commit} />
            </label>
            <h4>Renk</h4>
            <div class="sw">
              {#each COLORS as c (c)}<button style:background={c} class:on={sel.color === c} aria-label={c} onclick={() => sel?.kind === "text" && ((sel.color = c), commit())}></button>{/each}
              <input type="color" bind:value={sel.color} onchange={commit} aria-label="Özel renk" />
            </div>
            <div class="row">
              <label class="tg"><input type="checkbox" checked={!!sel.outline} onchange={(e) => sel?.kind === "text" && ((sel.outline = e.currentTarget.checked ? (sel.color === "#000000" ? "#ffffff" : "#000000") : ""), commit())} />Kenar çizgisi</label>
              <label class="tg"><input type="checkbox" bind:checked={sel.box} onchange={commit} />Arka kutu</label>
            </div>
            <div class="row">
              <button class="btn ghost sm" onclick={toFront}>Öne getir</button>
              <button class="btn ghost sm danger" onclick={removeSel}><Icon name="trash" size={13} />Sil</button>
            </div>
            <p class="hint">Yazıyı sürükleyerek taşı; sağ üstteki altın noktadan çevirerek döndür ve büyüt.</p>
          {:else}
            <p class="hint">Bir yazıya tıklayarak seç ya da yeni ekle.</p>
          {/if}
          <h4>Emoji</h4>
          <div class="emo">
            {#each EMOJIS as em (em)}<button onclick={() => addEmoji(em)}>{em}</button>{/each}
          </div>
        {:else if tool === "draw"}
          <div class="chips">
            {#each [["pen", "Fırça"], ["arrow", "Ok"], ["line", "Çizgi"], ["rect", "Kutu"], ["ellipse", "Daire"]] as [id, label] (id)}
              <button class="chip-b" class:on={drawSub === id} onclick={() => (drawSub = id as typeof drawSub)}>{label}</button>
            {/each}
          </div>
          <h4>Renk</h4>
          <div class="sw">
            {#each COLORS as c (c)}<button style:background={c} class:on={color === c} aria-label={c} onclick={() => (color = c)}></button>{/each}
            <input type="color" bind:value={color} aria-label="Özel renk" />
          </div>
          <label class="sl">
            <span>Kalınlık <b>{width}</b></span>
            <input type="range" min="1" max="40" bind:value={width} />
          </label>
          {#if drawSub === "rect" || drawSub === "ellipse"}<label class="tg"><input type="checkbox" bind:checked={fill} />İçi dolu</label>{/if}
          {#if sel?.kind === "shape"}<button class="btn ghost sm danger" onclick={removeSel}><Icon name="trash" size={13} />Seçili şekli sil</button>{/if}
          <p class="hint">Fotoğrafın üstünde sürükleyerek çiz. Şekle tıklayıp taşıyabilirsin; yanlış çizgiyi Ctrl+Z ile geri al.</p>
        {:else if tool === "hide"}
          <div class="chips">
            <button class="chip-b" class:on={hideMode === "mosaic"} onclick={() => (hideMode = "mosaic")}>Mozaik</button>
            <button class="chip-b" class:on={hideMode === "blur"} onclick={() => (hideMode = "blur")}>Bulanık</button>
          </div>
          <label class="sl">
            <span>Fırça boyutu <b>{hideSize}</b></span>
            <input type="range" min="4" max="80" bind:value={hideSize} />
          </label>
          <p class="hint">İsim, şifre, yüz, plaka gibi yerlerin üstünden fareyle geç. Kaydedilen resimde o bölge geri açılamaz.</p>
          <button class="btn ghost sm" onclick={clearHide}><Icon name="restore" size={13} />Gizlemeleri temizle</button>
        {:else if tool === "frame"}
          <label class="sl">
            <span>Kenarlık <b>{frame.border}</b></span>
            <input type="range" min="0" max="15" step="0.5" bind:value={frame.border} onchange={commit} />
          </label>
          <div class="sw">
            {#each COLORS as c (c)}<button style:background={c} class:on={frame.color === c} aria-label={c} onclick={() => ((frame.color = c), commit())}></button>{/each}
            <input type="color" bind:value={frame.color} onchange={commit} aria-label="Özel renk" />
          </div>
          <label class="sl">
            <span>Köşe yuvarlaklığı <b>{frame.radius}</b></span>
            <input type="range" min="0" max="50" bind:value={frame.radius} onchange={commit} />
          </label>
          <div class="row">
            <button class="btn ghost sm" onclick={() => ((frame.radius = 50), setAspect(1, true))}>Yuvarlak profil resmi</button>
            <button class="btn ghost sm" onclick={() => ((frame = { ...FRAME0 }), commit())}>Sıfırla</button>
          </div>
          <p class="hint">Yuvarlak köşeli ya da daire resimlerde köşelerin şeffaf kalması için PNG ya da WEBP kaydet.</p>
        {:else if tool === "export"}
          <h4>Hazır boyutlar</h4>
          {#each ["Discord", "Instagram", "Diğer"] as g (g)}
            <span class="glabel">{g}</span>
            <div class="tlist">
              {#each TARGETS.filter((t) => t.group === g) as t (t.id)}
                <button class:on={target?.id === t.id} onclick={() => chooseTarget(target?.id === t.id ? null : t)}>
                  <span>{t.label}</span><small>{t.w}×{t.h}{t.maxKb ? ` · ${t.maxKb} KB` : ""}</small>
                </button>
              {/each}
            </div>
          {/each}
          {#if !target}
            <label class="sl">
              <span>Uzun kenar</span>
              <select bind:value={longSide}>
                {#each LONG as l (l)}<option value={l}>{l ? `${l} px` : "Orijinal boyut"}</option>{/each}
              </select>
            </label>
          {/if}
          <h4>Biçim</h4>
          <div class="chips">
            {#each ["png", "jpg", "webp"] as f (f)}<button class="chip-b" class:on={fmt === f} onclick={() => (fmt = f as Format)}>{f.toUpperCase()}</button>{/each}
          </div>
          {#if fmt !== "png"}
            <label class="sl">
              <span>Kalite <b>%{quality}</b></span>
              <input type="range" min="40" max="100" bind:value={quality} />
            </label>
          {/if}
          <p class="hint">Çıktı: <b>{outInfo}</b>{target?.maxKb ? ` · ${target.maxKb} KB sınırı aşılırsa JPG/WEBP kalitesi kendiliğinden düşürülür` : ""}</p>
          <div class="row">
            <button class="btn" onclick={save} disabled={busy}><Icon name="download" size={15} />Kaydet</button>
            <button class="btn ghost" onclick={copy}><Icon name="copy" size={15} />Panoya kopyala</button>
          </div>
        {/if}
      </aside>
    </div>
  </div>
{/if}

<style>
  .neler-yer { margin-top: 16px; }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 60px 24px; text-align: center; border: 1.5px dashed rgba(227, 194, 112, 0.35); }
  .mark { width: 60px; height: 60px; border-radius: 18px; display: grid; place-items: center; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .title { font-family: var(--f-display); font-size: 20px; }
  .ed { display: flex; flex-direction: column; gap: 10px; height: calc(100vh - 210px); min-height: 520px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; flex: 1; }
  .acts { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .ib { width: 32px; height: 32px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); display: grid; place-items: center; cursor: pointer; }
  .ib:disabled { opacity: 0.35; cursor: default; }
  .ib:not(:disabled):hover { border-color: var(--gold-dim); }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 74px minmax(0, 1fr) 290px; gap: 10px; }
  .tools { display: flex; flex-direction: column; gap: 4px; overflow: auto; }
  .tools button { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 9px 4px; border-radius: 12px; border: 1px solid transparent; background: transparent; color: var(--muted); font-size: 11.5px; cursor: pointer; }
  .tools button:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .tools button.on { color: var(--gold); border-color: rgba(227, 194, 112, 0.4); background: rgba(227, 194, 112, 0.1); }
  .stage {
    min-width: 0; min-height: 0; display: grid; place-items: center; overflow: hidden; border-radius: 14px; border: 1px solid var(--line);
    background: repeating-conic-gradient(#1b1d21 0 25%, #202227 0 50%) 0 0 / 20px 20px;
  }
  canvas { display: block; touch-action: none; cursor: default; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); }
  canvas.crosshair { cursor: crosshair; }
  .side { overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 14px; border-radius: 14px; border: 1px solid var(--line); background: rgba(34, 37, 42, 0.72); }
  h4 { margin: 4px 0 0; font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold); font-weight: 600; }
  .glabel { font-size: 12px; color: var(--muted); }
  .chips, .row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chip-b { padding: 6px 10px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); font-size: 12.5px; cursor: pointer; }
  .chip-b.on { border-color: var(--gold); color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .sl { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .sl span { display: flex; justify-content: space-between; color: var(--muted); }
  .sl b { color: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; }
  .sl input[type="range"] { width: 100%; accent-color: var(--gold); }
  .hint { margin: 0; font-size: 12.5px; color: var(--muted); line-height: 1.5; }
  .fgrid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .fl { display: flex; flex-direction: column; gap: 4px; align-items: center; padding: 4px; border-radius: 10px; border: 1px solid transparent; background: transparent; color: var(--muted); font-size: 11.5px; cursor: pointer; }
  .fl img, .fl .ph { width: 100%; aspect-ratio: 1; object-fit: cover; border-radius: 8px; background: rgba(255, 255, 255, 0.05); display: block; }
  .fl.on { border-color: var(--gold); color: var(--gold); }
  textarea { width: 100%; resize: vertical; font: inherit; }
  select { flex: 1; }
  .sw { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .sw button { width: 24px; height: 24px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); cursor: pointer; padding: 0; }
  .sw button.on { border-color: var(--gold); box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.35); }
  .sw input[type="color"] { width: 28px; height: 26px; padding: 0; border: 0; background: transparent; cursor: pointer; }
  .tg { display: flex; align-items: center; gap: 6px; font-size: 13px; cursor: pointer; }
  .emo { display: grid; grid-template-columns: repeat(8, 1fr); gap: 2px; }
  .emo button { font-size: 20px; padding: 4px 0; border: 0; border-radius: 8px; background: transparent; cursor: pointer; font-family: "Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", sans-serif; }
  .emo button:hover { background: rgba(255, 255, 255, 0.07); }
  .tlist { display: flex; flex-direction: column; gap: 4px; }
  .tlist button { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; padding: 7px 10px; border-radius: 9px; border: 1px solid var(--line); background: transparent; color: var(--text); font-size: 13px; cursor: pointer; text-align: left; }
  .tlist button small { color: var(--muted); font-size: 11.5px; white-space: nowrap; }
  .tlist button.on { border-color: var(--gold); background: rgba(227, 194, 112, 0.1); }
  .danger { color: var(--bad) !important; }
  @media (max-width: 1100px) {
    .body { grid-template-columns: 64px minmax(0, 1fr) 250px; }
  }
</style>
