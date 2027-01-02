<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Sticker yapıcı: fotoğrafın ya da videonun arka planını yapay zekâ ile siler (bilgisayarda çalışır),
  // istenirse yalnız çizilen kutunun içindeki nesneyi alır; silgi/geri getir fırçasıyla düzeltilir,
  // beyaz kontur, gölge, döndürme ve yazı eklenir; Discord/WhatsApp/Telegram boyutlarında kaydedilir.
  import Bilgi from "../Bilgi.svelte";
  import { onMount } from "svelte";
  import { api, inTauri } from "../../api";
  import { on } from "../../bus";
  import Icon from "../../Icon.svelte";
  import { notify } from "../../toast.svelte";
  import { canvas, type Rect } from "../../photo/pipeline";
  import { assetsReady, download, gpuReady, maskFrom, MODELS, MOTOR, segment, type ModelId, type Raw } from "../../photo/segment";
  import { blobToBitmap, copyImage, encode, loadImage, pickImages, saveAs, sizeText, stem, toBlob, type Format } from "../../photo/io";

  interface Preset { id: string; label: string; size: number; still: Format; anim: "gif" | "webp" | "webm"; maxKb: number; animKb: number; note: string }
  const PRESETS: Preset[] = [
    { id: "discord", label: "Discord sticker", size: 320, still: "png", anim: "gif", maxKb: 512, animKb: 512, note: "320×320 · en çok 512 KB" },
    { id: "emoji", label: "Discord emoji", size: 128, still: "png", anim: "gif", maxKb: 256, animKb: 256, note: "128×128 · en çok 256 KB" },
    { id: "whatsapp", label: "WhatsApp", size: 512, still: "webp", anim: "webp", maxKb: 100, animKb: 500, note: "512×512 WEBP · 100 KB (hareketli 500 KB)" },
    { id: "telegram", label: "Telegram", size: 512, still: "png", anim: "webm", maxKb: 512, animKb: 256, note: "512 px · hareketli: WEBM, en çok 3 sn, 256 KB" },
    { id: "free", label: "Serbest", size: 0, still: "png", anim: "gif", maxKb: 0, animKb: 0, note: "Asıl boyut, şeffaf PNG / GIF" },
  ];
  const VIDEO_EXT = ["mp4", "mkv", "webm", "mov", "avi", "gif", "m4v", "flv", "wmv"];
  const WORK_MAX = 2048;

  let src = $state.raw<HTMLCanvasElement | null>(null);
  let name = $state("");
  let model = $state<ModelId>("fast");
  let ready = $state<Record<string, boolean>>({});
  let dl = $state<{ id: string; done: number; total: number } | null>(null);
  let running = $state(false);
  let progress = $state("");
  let raw = $state.raw<Raw | null>(null);
  /** Arka plan kalsın (WhatsApp'taki gibi): bulanık, düşük çözünürlüklü videoda kesim yerine kare ya da yuvarlak sticker. */
  let keepBg = $state<"" | "rect" | "circle">("");
  const has = $derived(!!raw || !!keepBg);
  let edge = $state(55);
  let boxing = $state(false);
  let box = $state<Rect | null>(null);
  /** Kutu çizildi, "Kes" ya da "Vazgeç" bekleniyor (yanlış kutuda hemen işe başlanmasın). */
  let boxDraft = $state(false);
  /** Çalışan kesim durdurulsun. */
  let stopReq = false;
  /** Videoda nesnenin bulunamadığı kareler (animasyondan çıkarılır). */
  let missed = $state(0);
  let brush = $state<"none" | "erase" | "restore">("none");
  let brushSize = $state(24);
  let strokes = $state<{ mode: "erase" | "restore"; w: number; pts: number[] }[]>([]);
  let outline = $state(8);
  let outlineColor = $state("#ffffff");
  let shadow = $state(true);
  let rot = $state(0);
  let caption = $state("");
  let preset = $state<Preset>(PRESETS[0]);
  let gpu = $state(true);

  // Video
  let video = $state<{ path: string; duration: number } | null>(null);
  let vStart = $state(0);
  let vDur = $state(3);
  let fps = $state(12);
  /** `fps`: karelerin alındığı hız (kayıt ve önizleme bununla oynar; sonradan seçilen akıcılık süreyi kaydırmasın). */
  let frames = $state.raw<{ work: string; bmps: HTMLCanvasElement[]; raws: (Raw | null)[]; fps: number; start: number; dur: number } | null>(null);
  let anim = $state.raw<HTMLCanvasElement[]>([]);
  let frameIx = 0;
  let timer: ReturnType<typeof setInterval> | undefined;

  let cv = $state<HTMLCanvasElement>();
  let sw = $state(0);
  let sh = $state(0);
  let scale = 1;
  let raf = 0;

  const srcView = $derived(!has || boxing || brush !== "none");
  const animated = $derived(!!frames);
  const fmtOut = $derived(animated ? preset.anim : preset.still);

  onMount(() => {
    void refreshReady();
    void gpuReady().then((g) => (gpu = g));
    let off: (() => void) | undefined;
    void on<{ id: string; done: number; total: number }>("sticker-download", (p) => (dl = p)).then((u) => (off = u));
    return () => {
      off?.();
      clearInterval(timer);
      if (frames) void cleanup(frames.work);
    };
  });

  async function refreshReady() {
    ready = await assetsReady().catch(() => ({}));
  }

  // ——— Kaynak ———
  function toWork(b: CanvasImageSource & { width: number; height: number }) {
    const k = Math.min(1, WORK_MAX / Math.max(b.width, b.height));
    const c = canvas(b.width * k, b.height * k);
    const ctx = c.getContext("2d")!;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(b, 0, 0, c.width, c.height);
    return c;
  }
  function reset() {
    raw = null;
    box = null;
    boxing = false;
    boxDraft = false;
    missed = 0;
    brush = "none";
    strokes = [];
    rot = 0;
    caption = "";
    stopAnim();
    anim = [];
    if (frames) void cleanup(frames.work);
    frames = null;
    video = null;
  }
  /** `start`: video için başlangıç saniyesi (ör. Klipler'de durdurulan yer). */
  export async function openPath(p: string, start = 0) {
    const ext = p.split(".").pop()?.toLowerCase() ?? "";
    if (VIDEO_EXT.includes(ext) && ext !== "gif") return openVideo(p, start);
    try {
      const b = await loadImage(p);
      reset();
      src = toWork(b);
      name = stem(p);
    } catch (e) {
      notify(`Açılamadı: ${e}`, "info");
    }
  }
  export async function openBitmap(b: ImageBitmap, n: string) {
    reset();
    src = toWork(b);
    name = n;
  }
  export async function openBlob(f: Blob) {
    await openBitmap(await blobToBitmap(f), "yapistirilan");
  }
  async function pickPhoto() {
    const [p] = await pickImages(false);
    if (p) await openPath(p);
  }
  async function pickVideo() {
    if (!inTauri) return notify("Video, uygulamanın içinde çalışır.", "info");
    const { open } = await import("@tauri-apps/plugin-dialog");
    const p = await open({ multiple: false, directory: false, title: "Video seç", filters: [{ name: "Video", extensions: VIDEO_EXT }] });
    if (typeof p === "string") await openVideo(p);
  }
  async function openVideo(p: string, start = 0) {
    if (!inTauri) return;
    reset();
    try {
      const [probe] = await api.convert.probe([p]);
      if (!probe || probe.kind !== "video") return notify("Bu dosya bir video değil.", "info");
      video = { path: p, duration: probe.duration };
      name = stem(p);
      // Başlangıç: verildiyse orası (sondan en az yarım saniye önce), yoksa baş.
      const total = probe.duration || 3;
      vStart = Math.max(0, Math.min(Math.floor(start * 2) / 2, Math.max(0, total - 0.5)));
      // Kısa videonun tamamı, uzununun 6 sn'si (en çok 10 sn seçilebilir).
      vDur = Math.max(0.5, Math.min(6, Math.floor((total - vStart) * 2) / 2));
      await grabFrames();
    } catch (e) {
      notify(String(e), "info");
    }
  }
  async function cleanup(work: string) {
    if (!inTauri) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("sticker_cleanup", { work }).catch(() => {});
  }
  /** Seçilen aralıktan kareleri alır; ilki önizleme olur (kutu bunun üstüne çizilir). */
  async function grabFrames() {
    if (!video) return;
    const { invoke } = await import("@tauri-apps/api/core");
    running = true;
    progress = "Videodan kareler alınıyor…";
    stopAnim();
    anim = [];
    raw = null;
    try {
      if (frames) await cleanup(frames.work);
      frames = null;
      const r = await invoke<{ dir: string; count: number }>("sticker_frames", { path: video.path, start: vStart, dur: vDur, fps, max: 512 });
      const bmps: HTMLCanvasElement[] = [];
      for (let i = 1; i <= r.count; i++) {
        const buf = await invoke<ArrayBuffer>("sticker_frame", { work: r.dir, index: i });
        bmps.push(toWork(await blobToBitmap(new Blob([buf]))));
      }
      const hadCut = !!raw;
      frames = { work: r.dir, bmps, raws: bmps.map(() => null), fps, start: vStart, dur: vDur };
      src = bmps[0];
      if (keepBg) buildAnim();
      else if (hadCut) notify("Yeni kısım alındı. Arka planı silmek için yeniden \"Arka planı sil\"e bas.", "info");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      running = false;
      progress = "";
    }
  }

  // Kısım ya da akıcılık değişince kareler kendiliğinden yeniden alınır (ayrı bir "uygula" düğmesi yok).
  let grabT: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void [vStart, vDur, fps];
    const f = frames;
    if (!video || !f || (f.start === vStart && f.dur === vDur && f.fps === fps)) return;
    clearTimeout(grabT);
    grabT = setTimeout(() => {
      if (running) return;
      void grabFrames();
    }, 700);
  });
  const mmss = (t: number) => `${Math.floor(t / 60)}:${(Math.floor(t) % 60).toString().padStart(2, "0")}${t % 1 ? `,${Math.round((t % 1) * 10)}` : ""}`;
  const maxDur = $derived(video ? Math.max(0.5, Math.min(10, Math.floor((video.duration - vStart) * 2) / 2)) : 10);
  $effect(() => {
    if (vDur > maxDur) vDur = maxDur;
  });

  // ——— Arka plan silme ———
  /** Bu model için daha kaç MB inecek (0: hazır). */
  const inecek = (id: string) => (ready[id] ? 0 : MODELS[id as ModelId].mb) + (ready[MOTOR.id] ? 0 : MOTOR.mb);
  async function ensureModel(): Promise<boolean> {
    await refreshReady();
    if (!inecek(model)) return true;
    try {
      dl = { id: model, done: 0, total: MODELS[model].mb * 1e6 };
      await download([model]);
      await refreshReady();
      return !inecek(model);
    } catch (e) {
      notify(`İndirilemedi: ${e}`, "info");
      return false;
    } finally {
      dl = null;
    }
  }

  async function removeBg() {
    if (!src || running) return;
    if (keepBg) {
      // Arka plan kalıyor: model gerekmez, kutu yalnız kırpma için.
      boxing = false;
      boxDraft = false;
      if (frames) buildAnim();
      return schedule();
    }
    if (!(await ensureModel())) return;
    running = true;
    stopReq = false;
    boxing = false;
    boxDraft = false;
    brush = "none";
    try {
      if (frames) {
        const raws: Raw[] = [];
        const t0 = performance.now();
        for (let i = 0; i < frames.bmps.length; i++) {
          if (stopReq) return notify("Durduruldu.", "info");
          const left = i ? Math.round(((performance.now() - t0) / i) * (frames.bmps.length - i) / 1000) : 0;
          progress = `Kare ${i + 1}/${frames.bmps.length}${i ? ` · ~${left} sn kaldı` : " · model yükleniyor"}`;
          raws.push(await segment(frames.bmps[i], model, box ?? undefined));
        }
        frames = { ...frames, raws };
        raw = raws.find((r) => r.found) ?? raws[0];
        missed = raws.filter((r) => !r.found).length;
        buildAnim();
        if (missed && missed < raws.length)
          notify(`${raws.length} karenin ${missed} tanesinde nesne seçilemedi (çok bulanık ya da kareye sığmıyor); o kareler çıkarıldı.`, "info");
      } else {
        progress = "Arka plan siliniyor…";
        const r = await segment(src, model, box ?? undefined);
        if (stopReq) return notify("Durduruldu.", "info");
        if (!r.found) return notify("Fotoğrafta belirgin bir nesne bulunamadı. Kutu içine al ile istediğin yeri seçip dene.", "info");
        raw = r;
        strokes = [];
      }
    } catch (e) {
      notify(`Arka plan silinemedi: ${e}`, "info");
    } finally {
      running = false;
      progress = "";
    }
  }

  // ——— Maske, kesim ve süsleme ———
  function maskOf(r: Raw, img: HTMLCanvasElement, withStrokes: boolean) {
    const m = maskFrom(r, img.width, img.height, edge);
    if (withStrokes && strokes.length) {
      const ctx = m.getContext("2d")!;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      for (const s of strokes) {
        ctx.globalCompositeOperation = s.mode === "erase" ? "destination-out" : "source-over";
        ctx.strokeStyle = "#fff";
        ctx.lineWidth = s.w;
        ctx.beginPath();
        ctx.moveTo(s.pts[0], s.pts[1]);
        if (s.pts.length === 2) ctx.lineTo(s.pts[0] + 0.01, s.pts[1]);
        for (let i = 2; i < s.pts.length; i += 2) ctx.lineTo(s.pts[i], s.pts[i + 1]);
        ctx.stroke();
      }
    }
    return m;
  }
  function cutout(img: HTMLCanvasElement, mask: HTMLCanvasElement) {
    const c = canvas(img.width, img.height);
    const ctx = c.getContext("2d")!;
    ctx.drawImage(img, 0, 0);
    ctx.globalCompositeOperation = "destination-in";
    ctx.drawImage(mask, 0, 0);
    return c;
  }
  function bbox(c: HTMLCanvasElement): Rect | null {
    const d = c.getContext("2d", { willReadFrequently: true })!.getImageData(0, 0, c.width, c.height).data;
    let x0 = c.width, y0 = c.height, x1 = -1, y1 = -1;
    for (let y = 0; y < c.height; y += 2) {
      for (let x = 0; x < c.width; x += 2) {
        if (d[(y * c.width + x) * 4 + 3] > 24) {
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
      }
    }
    if (x1 < 0) return null;
    return { x: Math.max(0, x0 - 2), y: Math.max(0, y0 - 2), w: Math.min(c.width, x1 + 3) - Math.max(0, x0 - 2), h: Math.min(c.height, y1 + 3) - Math.max(0, y0 - 2) };
  }
  function union(a: Rect | null, b: Rect | null): Rect | null {
    if (!a) return b;
    if (!b) return a;
    const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y);
    return { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y };
  }
  function silhouette(c: HTMLCanvasElement, color: string) {
    const s = canvas(c.width, c.height);
    const x = s.getContext("2d")!;
    x.drawImage(c, 0, 0);
    x.globalCompositeOperation = "source-in";
    x.fillStyle = color;
    x.fillRect(0, 0, s.width, s.height);
    return s;
  }
  /** Kesilmiş resmi kontur, gölge, döndürme ve yazıyla süsler. `bb`: kesimin kullanılacak bölgesi. */
  function compose(cut: HTMLCanvasElement, bb: Rect): HTMLCanvasElement {
    const base = Math.max(bb.w, bb.h);
    const ow = (outline * base) / 300;
    const sd = shadow ? base * 0.035 : 0;
    const pad = Math.ceil(ow + sd * 2.5 + 2);
    const L = canvas(bb.w + pad * 2, bb.h + pad * 2);
    L.getContext("2d")!.drawImage(cut, bb.x, bb.y, bb.w, bb.h, pad, pad, bb.w, bb.h);
    let O = L;
    if (ow > 0.5) {
      const sil = silhouette(L, outlineColor);
      O = canvas(L.width, L.height);
      const o = O.getContext("2d")!;
      const n = Math.max(16, Math.min(48, Math.round(ow * 3)));
      for (let i = 0; i < n; i++) {
        const a = (i / n) * Math.PI * 2;
        o.drawImage(sil, Math.cos(a) * ow, Math.sin(a) * ow);
      }
      o.drawImage(sil, 0, 0);
    }
    let F = canvas(L.width, L.height);
    const f = F.getContext("2d")!;
    if (sd) {
      f.shadowColor = "rgba(0,0,0,0.45)";
      f.shadowBlur = sd;
      f.shadowOffsetY = sd * 0.45;
    }
    f.drawImage(O, 0, 0);
    f.shadowColor = "transparent";
    f.drawImage(L, 0, 0);
    if (rot) {
      const a = (rot * Math.PI) / 180;
      const w = Math.abs(F.width * Math.cos(a)) + Math.abs(F.height * Math.sin(a));
      const h = Math.abs(F.width * Math.sin(a)) + Math.abs(F.height * Math.cos(a));
      const R = canvas(w, h);
      const r = R.getContext("2d")!;
      r.translate(w / 2, h / 2);
      r.rotate(a);
      r.drawImage(F, -F.width / 2, -F.height / 2);
      F = R;
    }
    const text = caption.trim();
    if (text) {
      const fs = Math.max(14, base * 0.15);
      const m = canvas(10, 10).getContext("2d")!;
      const font = `${fs}px Impact, 'Haettenschweiler', 'Arial Black', sans-serif`;
      m.font = font;
      const tw = m.measureText(text).width + fs * 0.6;
      const W = Math.max(F.width, tw);
      const C = canvas(W, F.height + fs * 1.25);
      const c = C.getContext("2d")!;
      c.drawImage(F, (W - F.width) / 2, 0);
      c.font = font;
      c.textAlign = "center";
      c.textBaseline = "middle";
      c.lineJoin = "round";
      c.lineWidth = fs * 0.18;
      c.strokeStyle = "#000";
      const ty = F.height + fs * 0.55;
      c.strokeText(text, W / 2, ty);
      c.fillStyle = "#fff";
      c.fillText(text, W / 2, ty);
      F = C;
    }
    return F;
  }
  function fit(c: HTMLCanvasElement, size: number) {
    if (!size) return c;
    const S = canvas(size, size);
    const k = Math.min((size * 0.96) / c.width, (size * 0.96) / c.height);
    const ctx = S.getContext("2d")!;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(c, (size - c.width * k) / 2, (size - c.height * k) / 2, c.width * k, c.height * k);
    return S;
  }
  /** Arka plan kalınca: kutu (yoksa tüm kare) yuvarlak köşeli kare ya da daire olarak alınır. */
  function shaped(img: HTMLCanvasElement): HTMLCanvasElement {
    const b = box ?? { x: 0, y: 0, w: img.width, h: img.height };
    const c = canvas(img.width, img.height);
    const ctx = c.getContext("2d")!;
    ctx.beginPath();
    if (keepBg === "circle") {
      const r = Math.min(b.w, b.h) / 2;
      ctx.arc(b.x + b.w / 2, b.y + b.h / 2, r, 0, Math.PI * 2);
    } else ctx.roundRect(b.x, b.y, b.w, b.h, Math.min(b.w, b.h) * 0.12);
    ctx.clip();
    ctx.drawImage(img, 0, 0);
    return c;
  }
  function stillResult(): HTMLCanvasElement | null {
    if (!src || !has) return null;
    const cut = keepBg ? shaped(src) : cutout(src, maskOf(raw!, src, true));
    const bb = bbox(cut);
    if (!bb) return null;
    return compose(cut, bb);
  }

  function buildAnim() {
    if (!frames) return;
    // Nesnenin seçilemediği kareler çıkarılır (boş ya da benekli kare animasyonda göz kırpmasın).
    const cuts = keepBg ? frames.bmps.map(shaped) : frames.bmps.flatMap((b, i) => {
      const r = frames!.raws[i];
      return r && r.found ? [cutout(b, maskOf(r, b, false))] : [];
    });
    let bb: Rect | null = null;
    for (const c of cuts) bb = union(bb, bbox(c));
    if (!bb) {
      anim = [];
      return notify("Videoda kesilecek bir şey bulunamadı: nesne çok bulanık ya da kareye sığmıyor. Başka bir aralık dene.", "info");
    }
    anim = cuts.map((c) => compose(c, bb!));
    playAnim();
  }
  function stopAnim() {
    clearInterval(timer);
    timer = undefined;
  }
  function playAnim() {
    stopAnim();
    frameIx = 0;
    timer = setInterval(() => {
      frameIx = (frameIx + 1) % Math.max(1, anim.length);
      schedule();
    }, 1000 / (frames?.fps ?? fps));
  }

  // Süsleme değişince hareketli önizlemeyi yeniden kur.
  let animKey = "";
  $effect(() => {
    const k = JSON.stringify([outline, outlineColor, shadow, rot, caption, edge, keepBg, boxDraft ? null : box]);
    if (k === animKey) return;
    animKey = k;
    if (frames && (keepBg || frames.raws.some(Boolean))) buildAnim();
  });

  // ——— Çizim ———
  function schedule() {
    if (!raf) raf = requestAnimationFrame(draw);
  }
  $effect(() => {
    void [src, raw, keepBg, edge, boxing, box, brush, strokes.length, outline, outlineColor, shadow, rot, caption, sw, sh, anim];
    schedule();
  });

  function draw() {
    raf = 0;
    if (!cv || !src || sw < 50 || sh < 50) return;
    let img: HTMLCanvasElement;
    if (srcView) {
      img = src;
    } else if (animated && anim.length) {
      img = anim[frameIx % anim.length];
    } else {
      img = stillResult() ?? src;
    }
    const s = Math.min((sw - 24) / img.width, (sh - 24) / img.height, 4);
    scale = s;
    const dpr = devicePixelRatio || 1;
    cv.width = Math.round(img.width * s * dpr);
    cv.height = Math.round(img.height * s * dpr);
    cv.style.width = `${img.width * s}px`;
    cv.style.height = `${img.height * s}px`;
    const ctx = cv.getContext("2d")!;
    ctx.setTransform(s * dpr, 0, 0, s * dpr, 0, 0);
    ctx.imageSmoothingQuality = "high";
    if (srcView && raw && !boxing) {
      ctx.globalAlpha = 0.28;
      ctx.drawImage(src, 0, 0);
      ctx.globalAlpha = 1;
      ctx.drawImage(cutout(src, maskOf(raw, src, true)), 0, 0);
    } else ctx.drawImage(img, 0, 0);
    if (srcView && box) {
      ctx.strokeStyle = "#e3c270";
      ctx.lineWidth = 2 / s;
      ctx.setLineDash([7 / s, 5 / s]);
      ctx.strokeRect(box.x, box.y, box.w, box.h);
      ctx.setLineDash([]);
    }
  }

  // ——— Fare: kutu çizme ve fırça ———
  let drag: { x0: number; y0: number } | null = null;
  function pt(e: PointerEvent) {
    const r = cv!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / scale, y: (e.clientY - r.top) / scale };
  }
  function down(e: PointerEvent) {
    if (!src || !srcView || e.button !== 0) return;
    const p = pt(e);
    cv!.setPointerCapture(e.pointerId);
    if (boxing) {
      drag = { x0: p.x, y0: p.y };
      box = { x: p.x, y: p.y, w: 1, h: 1 };
    } else if (brush !== "none" && raw && !frames) {
      strokes.push({ mode: brush, w: (brushSize * Math.max(src.width, src.height)) / 600, pts: [p.x, p.y] });
      drag = { x0: p.x, y0: p.y };
    }
  }
  function movePtr(e: PointerEvent) {
    if (!drag || !src) return;
    const p = pt(e);
    if (boxing) {
      const x = Math.max(0, Math.min(drag.x0, p.x));
      const y = Math.max(0, Math.min(drag.y0, p.y));
      box = { x, y, w: Math.min(src.width, Math.max(drag.x0, p.x)) - x, h: Math.min(src.height, Math.max(drag.y0, p.y)) - y };
    } else if (strokes.length) {
      strokes[strokes.length - 1].pts.push(p.x, p.y);
    }
    schedule();
  }
  function up() {
    if (!drag) return;
    drag = null;
    if (boxing) {
      if (!box || box.w < 8 || box.h < 8) box = null;
      boxDraft = !!box;
    }
  }

  // ——— Kaydetme ———
  async function save() {
    if (!src) return;
    try {
      if (animated) return await saveAnim();
      const r = stillResult();
      if (!r) return notify("Önce arka planı sil.", "info");
      const out = fit(r, preset.size);
      const { blob, quality } = await encode(out, preset.still, 0.9, preset.maxKb * 1024);
      const p = await saveAs(blob, `${name}-sticker.${preset.still}`, preset.still);
      if (!p) return;
      const over = preset.maxKb && blob.size > preset.maxKb * 1024;
      notify(`Kaydedildi · ${out.width}×${out.height} · ${sizeText(blob.size)}${quality < 0.9 ? ` · sınır için kalite %${Math.round(quality * 100)}` : ""}${over ? ` · dikkat: ${preset.maxKb} KB sınırının üstünde` : ""}`, "check");
    } catch (e) {
      notify(String(e), "info");
    }
  }

  async function saveAnim() {
    if (!frames || !anim.length) return notify("Önce arka planı sil.", "info");
    const fmt = preset.anim;
    const { save: dialog } = await import("@tauri-apps/plugin-dialog");
    const out = await dialog({ title: "Kaydet", defaultPath: `${name}-sticker.${fmt}`, filters: [{ name: fmt.toUpperCase(), extensions: [fmt] }] });
    if (!out) return;
    const { invoke } = await import("@tauri-apps/api/core");
    running = true;
    try {
      for (let i = 0; i < anim.length; i++) {
        progress = `Kareler yazılıyor ${i + 1}/${anim.length}`;
        const png = await toBlob(fit(anim[i], preset.size), "png", 1);
        await invoke("sticker_put", new Uint8Array(await png.arrayBuffer()), { headers: { work: encodeURIComponent(frames.work), index: String(i + 1) } });
      }
      let q = 80;
      let size = 0;
      for (;;) {
        progress = `${fmt.toUpperCase()} yapılıyor…`;
        size = await invoke<number>("sticker_encode", { work: frames.work, fps: frames.fps, fmt, quality: q, out });
        if (!preset.animKb || size <= preset.animKb * 1024 || fmt === "gif" || q <= 30) break;
        q -= 15;
      }
      const over = preset.animKb && size > preset.animKb * 1024;
      const tip = over ? ` · dikkat: ${preset.animKb} KB sınırının üstünde; süreyi ya da kare hızını düşür` : q < 80 ? ` · sınır için kalite %${q}` : "";
      notify(`Kaydedildi · ${anim.length} kare · ${sizeText(size)}${tip}`, "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      running = false;
      progress = "";
    }
  }

  async function copy() {
    const r = stillResult();
    if (!r) return;
    try {
      await copyImage(fit(r, preset.size));
      notify("Sticker panoya kopyalandı · Discord'da Ctrl+V", "copy");
    } catch (e) {
      notify(`Kopyalanamadı: ${e}`, "info");
    }
  }
</script>

{#if !src}
  <div class="empty panel">
    <span class="mark"><Icon name="sparkle" size={30} /></span>
    <b class="title">Sticker yap</b>
    <span class="sub">Fotoğrafı ya da videoyu sürükleyip bırak, <b>Ctrl+V</b> ile yapıştır ya da seç. Arka plan yapay zekâyla silinir; fotoğraf bilgisayarından çıkmaz.</span>
    <div class="row">
      <button class="btn" onclick={pickPhoto}><Icon name="image" size={15} />Fotoğraf seç</button>
      <button class="btn ghost" onclick={pickVideo} disabled={running}><Icon name="clip" size={15} />Video seç</button>
    </div>
    {#if running}<span class="sub">{progress}</span>{/if}
  </div>
{:else}
  <div class="st">
    <div class="top">
      <span class="name">{name}{animated ? ` · ${frames?.bmps.length} kare` : ""}</span>
      <div class="acts">
        <button class="btn ghost sm" onclick={pickPhoto}><Icon name="image" size={13} />Fotoğraf</button>
        <button class="btn ghost sm" onclick={pickVideo}><Icon name="clip" size={13} />Video</button>
        <button class="btn ghost sm" onclick={copy} disabled={!has || animated}><Icon name="copy" size={13} />Kopyala</button>
        <button class="btn sm" onclick={save} disabled={!has || running}><Icon name="download" size={13} />Kaydet</button>
        <button class="ib" title="Kapat" onclick={() => ((src = null), reset())}><Icon name="x" size={16} /></button>
      </div>
    </div>
    <div class="body">
      <div class="stage" bind:clientWidth={sw} bind:clientHeight={sh}>
        <canvas bind:this={cv} class:cross={boxing || brush !== "none"} onpointerdown={down} onpointermove={movePtr} onpointerup={up} onpointercancel={up}></canvas>
        {#if running || dl}
          <div class="busy">
            {#if dl}
              <b>{dl.id === MOTOR.id ? "Arka plan silme" : `${MODELS[dl.id as ModelId]?.label ?? ""} model`} indiriliyor (bir kez)</b>
              <span class="bar"><i style:width="{Math.round((dl.done / Math.max(1, dl.total)) * 100)}%"></i></span>
              <span>{sizeText(dl.done)} / {sizeText(dl.total)}</span>
            {:else}
              <b>{progress || "Çalışıyor…"}</b>
              {#if progress.startsWith("Kare") || progress.startsWith("Arka plan")}
                <button class="btn ghost sm" onclick={() => ((stopReq = true), (progress = "Durduruluyor…"))}>Durdur</button>
              {/if}
            {/if}
          </div>
        {/if}
        {#if boxing && boxDraft && !running}
          <div class="tip act">
            <span>Kutu tamam mı? Yeniden çizmek için sürükle.</span>
            <button class="btn sm" onclick={removeBg}><Icon name="sparkle" size={13} />Kutudakini kes</button>
            <button class="btn ghost sm" onclick={() => ((box = null), (boxDraft = false), (boxing = false))}>Vazgeç</button>
          </div>
        {:else if boxing}<div class="tip">Kesmek istediğin şeyin etrafına kutu çiz</div>{/if}
      </div>
      <aside class="side">
        {#if video}
          <h4>Videonun hangi kısmı</h4>
          <div class="span">
            <b>{mmss(vStart)} – {mmss(Math.min(video.duration, vStart + vDur))}</b>
            <span>{vDur.toString().replace(".", ",")} sn · video {mmss(video.duration)}</span>
          </div>
          <label class="sl"><span>Nereden başlasın <b>{mmss(vStart)}</b></span>
            <input type="range" min="0" max={Math.max(0, video.duration - 0.5)} step="0.1" bind:value={vStart} /></label>
          <label class="sl"><span>Kaç saniye sürsün <b>{vDur.toString().replace(".", ",")} sn</b></span>
            <input type="range" min="0.5" max={maxDur} step="0.5" bind:value={vDur} /></label>
          <span class="lbl">Akıcılık</span>
          <div class="chips">
            {#each [[8, "Az"], [12, "Orta"], [15, "Çok"]] as [f, l] (f)}<button class="chip-b" class:on={fps === f} onclick={() => (fps = f as number)}>{l}</button>{/each}
          </div>
          <p class="hint">Akıcılık arttıkça hareket yumuşar ama dosya büyür ve işlem uzar. {frames ? `Şu an ${frames.bmps.length} kare alındı (${frames.dur.toString().replace(".", ",")} sn).` : ""}<Bilgi>Ayarı değiştirince kareler kendiliğinden yeniden alınır. Sticker sınırları: WhatsApp ve Discord en çok 10 sn, Telegram 3 sn.</Bilgi></p>

        {/if}

        <h4>Arka plan</h4>
        <div class="chips">
          <button class="chip-b" class:on={!keepBg} onclick={() => (keepBg = "")}>Sil</button>
          <button class="chip-b" class:on={keepBg === "rect"} onclick={() => (keepBg = "rect")}>Kalsın · kare</button>
          <button class="chip-b" class:on={keepBg === "circle"} onclick={() => (keepBg = "circle")}>Kalsın · yuvarlak</button>
        </div>
        {#if keepBg}
          <div class="row">
            <button class="chip-b" class:on={boxing} onclick={() => ((boxing = !boxing), (boxDraft = false), (brush = "none"))}>Kutu içine al (kırp)</button>
            {#if box}<button class="chip-b" onclick={() => ((box = null), (boxDraft = false))}>Kutuyu kaldır</button>{/if}
          </div>
          <p class="hint">Bulanık ya da düşük çözünürlüklü videolarda kesim yerine görüntü arka planıyla birlikte sticker olur.<Bilgi>Kutu çizersen yalnız o bölge alınır.</Bilgi></p>
        {:else}
        <div class="models">
          {#each Object.entries(MODELS) as [id, m] (id)}
            <button class:on={model === id} onclick={() => (model = id as ModelId)}>
              <b>{m.label}</b><small>{m.hint}</small>
              <small class="dl">{inecek(id) ? `ilk kullanımda ${inecek(id)} MB indirilir` : "hazır"}</small>
            </button>
          {/each}
        </div>
        <div class="row">
          <button class="btn sm" onclick={removeBg} disabled={running}><Icon name="sparkle" size={13} />{raw ? "Yeniden sil" : "Arka planı sil"}</button>
          <button class="chip-b" class:on={boxing} onclick={() => ((boxing = !boxing), (boxDraft = false), (brush = "none"))} title="Birden çok şey varsa yalnız kutunun içindekini al">Kutu içine al</button>
          {#if box}<button class="chip-b" onclick={() => ((box = null), raw && removeBg())}>Kutuyu kaldır</button>{/if}
        </div>
        <p class="hint">{gpu ? "Ekran kartıyla çalışır." : "Bu bilgisayarda ekran kartı hızlandırması yok; işlemciyle çalışır (daha yavaş)."} Fotoğrafta birden çok şey varsa <b>Kutu içine al</b> ile istediğinin etrafına kutu çiz.</p>
        {/if}

        {#if has}
          {#if raw && !keepBg}
          <label class="sl"><span>Kenar <b>{edge < 35 ? "yumuşak" : edge > 75 ? "keskin" : "orta"}</b></span>
            <input type="range" min="0" max="100" bind:value={edge} /></label>
          {/if}
          {#if !animated && raw && !keepBg}
            <h4>Düzelt</h4>
            <div class="chips">
              <button class="chip-b" class:on={brush === "erase"} onclick={() => ((brush = brush === "erase" ? "none" : "erase"), (boxing = false))}>Silgi</button>
              <button class="chip-b" class:on={brush === "restore"} onclick={() => ((brush = brush === "restore" ? "none" : "restore"), (boxing = false))}>Geri getir</button>
              {#if strokes.length}<button class="chip-b" onclick={() => strokes.pop()}>Son fırçayı geri al</button>{/if}
            </div>
            {#if brush !== "none"}
              <label class="sl"><span>Fırça <b>{brushSize}</b></span><input type="range" min="4" max="80" bind:value={brushSize} /></label>
              <button class="btn ghost sm" onclick={() => (brush = "none")}><Icon name="check" size={13} />Bitti, sonucu göster</button>
            {/if}
          {/if}

          <h4>Süsle</h4>
          <label class="sl"><span>Kontur <b>{outline}</b></span><input type="range" min="0" max="20" bind:value={outline} /></label>
          <div class="sw">
            {#each ["#ffffff", "#000000", "#e3c270", "#e06a6a", "#35a0a2", "#b57cff"] as c (c)}
              <button style:background={c} class:on={outlineColor === c} aria-label={c} onclick={() => (outlineColor = c)}></button>
            {/each}
            <input type="color" bind:value={outlineColor} aria-label="Özel renk" />
          </div>
          <label class="tg"><input type="checkbox" bind:checked={shadow} />Gölge</label>
          <label class="sl"><span>Döndür <b>{rot}°</b></span><input type="range" min="-45" max="45" bind:value={rot} ondblclick={() => (rot = 0)} /></label>
          <input class="cap" placeholder="Alt yazı (isteğe bağlı)" bind:value={caption} maxlength="40" />

          <h4>Kaydet</h4>
          <div class="tlist">
            {#each PRESETS as p (p.id)}
              <button class:on={preset.id === p.id} onclick={() => (preset = p)}><span>{p.label}</span><small>{p.note}</small></button>
            {/each}
          </div>
          <p class="hint">Biçim: <b>{fmtOut.toUpperCase()}</b>{animated && preset.id === "telegram" && vDur > 3 ? " · Telegram en çok 3 sn kabul eder" : ""}. Sınır aşılırsa kalite kendiliğinden düşürülür ve kayıttan sonra yazar.</p>
        {/if}
      </aside>
    </div>
  </div>
{/if}

<style>
  .empty { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 60px 24px; text-align: center; border: 1.5px dashed rgba(227, 194, 112, 0.35); }
  .mark { width: 60px; height: 60px; border-radius: 18px; display: grid; place-items: center; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .title { font-family: var(--f-display); font-size: 20px; }
  .st { display: flex; flex-direction: column; gap: 10px; height: calc(100vh - 210px); min-height: 520px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; flex: 1; }
  .acts, .row, .chips { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .ib { width: 32px; height: 32px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); display: grid; place-items: center; cursor: pointer; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 300px; gap: 10px; }
  .stage {
    position: relative; min-width: 0; min-height: 0; display: grid; place-items: center; overflow: hidden; border-radius: 14px; border: 1px solid var(--line);
    background: repeating-conic-gradient(#1b1d21 0 25%, #24272c 0 50%) 0 0 / 20px 20px;
  }
  canvas { display: block; touch-action: none; }
  canvas.cross { cursor: crosshair; }
  .busy { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 12px 18px; border-radius: 14px; background: rgba(20, 22, 26, 0.94); border: 1px solid var(--line-2); font-size: 13px; min-width: 260px; }
  .bar { display: block; width: 100%; height: 5px; border-radius: 5px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, var(--teal), var(--gold)); }
  .span { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; border-radius: 10px; background: rgba(227, 194, 112, 0.08); border: 1px solid rgba(227, 194, 112, 0.25); }
  .span b { font-size: 15px; color: var(--gold); }
  .span span { font-size: 12px; color: var(--muted, #9aa0a6); }
  .lbl { font-size: 12.5px; color: var(--muted, #9aa0a6); }
  .tip.act { display: flex; align-items: center; gap: 8px; white-space: nowrap; padding: 6px 8px 6px 14px; color: var(--text); }
  .tip { position: absolute; top: 12px; left: 50%; transform: translateX(-50%); padding: 6px 14px; border-radius: 999px; background: rgba(20, 22, 26, 0.92); border: 1px solid rgba(227, 194, 112, 0.5); color: var(--gold); font-size: 13px; }
  .side { overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 14px; border-radius: 14px; border: 1px solid var(--line); background: rgba(34, 37, 42, 0.72); }
  h4 { margin: 4px 0 0; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold); font-weight: 600; }
  .models { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .models button { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 8px 10px; border-radius: 10px; border: 1px solid var(--line-2); background: transparent; color: var(--text); text-align: left; cursor: pointer; }
  .models button.on { border-color: var(--gold); background: rgba(227, 194, 112, 0.1); }
  .models small { color: var(--muted); font-size: 12px; line-height: 1.35; }
  .models .dl { color: var(--teal); }
  .chip-b { padding: 6px 10px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); font-size: 12.5px; cursor: pointer; }
  .chip-b.on { border-color: var(--gold); color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .sl { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .sl span { display: flex; justify-content: space-between; color: var(--muted); }
  .sl b { color: var(--text); }
  .sl input { width: 100%; accent-color: var(--gold); }
  .hint { margin: 0; font-size: 12.5px; color: var(--muted); line-height: 1.5; }
  .sw { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .sw button { width: 24px; height: 24px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); cursor: pointer; padding: 0; }
  .sw button.on { border-color: var(--gold); box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.35); }
  .sw input[type="color"] { width: 28px; height: 26px; padding: 0; border: 0; background: transparent; cursor: pointer; }
  .tg { display: flex; align-items: center; gap: 6px; font-size: 13px; cursor: pointer; }
  .cap { width: 100%; }
  .tlist { display: flex; flex-direction: column; gap: 4px; }
  .tlist button { display: flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 7px 10px; border-radius: 9px; border: 1px solid var(--line); background: transparent; color: var(--text); font-size: 13px; cursor: pointer; text-align: left; }
  .tlist button small { color: var(--muted); font-size: 12px; }
  .tlist button.on { border-color: var(--gold); background: rgba(227, 194, 112, 0.1); }
</style>
