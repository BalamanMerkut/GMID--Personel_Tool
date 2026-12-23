<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Ses düzenleyici: dalga formu, seç → kes / kırp / sessiz / ses düzeyi / yavaş açılış-kapanış / normalleştir /
  // ters çevir, ses inceltme-kalınlaştırma ve hız (ffmpeg), ekolayzer (canlı), geri al / ileri al,
  // MP3 / WAV / M4A / OGG kaydet, Ses Paneli'ne ekle. Videoların ve GMID kliplerinin sesi de açılır.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import Icon from "../Icon.svelte";
  import { notify } from "../toast.svelte";
  import { takeHandoff } from "../handoff";
  import * as E from "../audio/edit";

  const EXT = ["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac", "wma", "mp4", "mkv", "webm", "mov", "avi"];
  const EQ_PRESETS: { id: string; label: string; v: [number, number, number] }[] = [
    { id: "duz", label: "Düz", v: [0, 0, 0] },
    { id: "bas", label: "Bas güçlü", v: [8, 0, 1] },
    { id: "konusma", label: "Konuşma net", v: [-4, 4, 3] },
    { id: "parlak", label: "Parlak", v: [0, 1, 6] },
    { id: "telefon", label: "Telefon", v: [-12, 6, -12] },
    { id: "bogaz", label: "Duvar arkası", v: [3, -6, -12] },
  ];
  const PITCH_PRESETS: { label: string; v: number }[] = [
    { label: "Çok kalın", v: -7 },
    { label: "Kalın", v: -4 },
    { label: "İnce", v: 4 },
    { label: "Sincap", v: 8 },
  ];

  let buf = $state.raw<AudioBuffer | null>(null);
  let pk = $state.raw<E.Peaks | null>(null);
  let name = $state("");
  let srcPath = $state("");
  let undo = $state.raw<AudioBuffer[]>([]);
  let redo = $state.raw<AudioBuffer[]>([]);
  let sel = $state<{ a: number; b: number } | null>(null);
  let head = $state(0);
  let v0 = $state(0);
  let v1 = $state(1);
  let playing = $state(false);
  let loop = $state(false);
  let busy = $state("");
  let over = $state(false);
  let eq = $state<[number, number, number]>([0, 0, 0]);
  let gainDb = $state(6);
  let semis = $state(0);
  let tempo = $state(1);
  let fmt = $state<"mp3" | "wav" | "m4a" | "ogg">("mp3");
  let lastSaved = $state("");

  let canvas = $state<HTMLCanvasElement>();
  let wrapW = $state(800);

  const rate = $derived(buf?.sampleRate ?? 48000);
  const len = $derived(buf?.length ?? 1);
  const hasSel = $derived(!!sel && sel.b - sel.a > 0);
  const range = $derived<[number, number]>(hasSel && sel ? [sel.a, sel.b] : [0, len]);
  const scope = $derived(hasSel ? "Seçime" : "Tümüne");
  const zoomed = $derived(v1 - v0 < len - 1);

  function fmtT(samples: number, ms = true) {
    const s = Math.max(0, samples / rate);
    const m = Math.floor(s / 60);
    const r = s - m * 60;
    return `${m}:${(ms ? r.toFixed(2) : Math.floor(r).toString()).padStart(ms ? 5 : 2, "0")}`.replace(".", ",");
  }

  // ---- Açma ----
  async function openPath(p: string, label?: string, iz?: number) {
    stop();
    busy = "Ses açılıyor…";
    try {
      const probe = inTauri ? (await api.convert.probe([p]).catch(() => []))[0] : null;
      const wav = await api.ses.load(p, iz);
      const b = E.fromWav(wav);
      setBuf(b, true);
      srcPath = p;
      const base = p.split(/[\\/]/).pop() ?? "ses";
      name = label ?? base.replace(/\.[^.]+$/, "");
      lastSaved = "";
      if (probe && probe.duration > 20 * 60) notify("Ses 20 dakikadan uzun: yalnız ilk 20 dakikası açıldı.", "info");
    } catch (e) {
      notify(`Açılamadı: ${e}`, "info");
    } finally {
      busy = "";
    }
  }

  async function pick() {
    const p = await api.ses.pick();
    if (p) await openPath(p);
  }

  function setBuf(b: AudioBuffer, fresh = false) {
    buf = b;
    pk = E.peaks(b);
    if (fresh) {
      undo = [];
      redo = [];
      sel = null;
      head = 0;
      v0 = 0;
      v1 = b.length;
    } else {
      v1 = Math.min(v1, b.length);
      if (v1 - v0 < 16) {
        v0 = 0;
        v1 = b.length;
      }
      head = Math.min(head, b.length);
    }
  }

  /** Geri al için en çok ~500 MB tutulur. */
  function maxUndo(b: AudioBuffer) {
    return Math.max(3, Math.min(30, Math.floor(500e6 / (b.length * b.numberOfChannels * 4))));
  }

  function commit(next: AudioBuffer, newSel: { a: number; b: number } | null = sel) {
    if (!buf) return;
    stop();
    undo = [...undo, buf].slice(-maxUndo(buf));
    redo = [];
    setBuf(next);
    sel = newSel && newSel.b > newSel.a ? { a: Math.min(newSel.a, next.length), b: Math.min(newSel.b, next.length) } : null;
  }

  function doUndo() {
    if (!buf || !undo.length) return;
    stop();
    redo = [...redo, buf];
    const prev = undo[undo.length - 1];
    undo = undo.slice(0, -1);
    setBuf(prev);
    sel = null;
  }
  function doRedo() {
    if (!buf || !redo.length) return;
    stop();
    undo = [...undo, buf];
    const next = redo[redo.length - 1];
    redo = redo.slice(0, -1);
    setBuf(next);
    sel = null;
  }

  // ---- İşlemler ----
  function opCut() {
    if (!buf || !sel || !hasSel) return;
    const a = sel.a;
    commit(E.cut(buf, sel.a, sel.b), null);
    head = a;
  }
  function opCrop() {
    if (!buf || !sel || !hasSel) return;
    commit(E.crop(buf, sel.a, sel.b), null);
    head = 0;
    v0 = 0;
    v1 = buf.length;
  }
  function opSilence() {
    if (!buf || !sel || !hasSel) return;
    commit(E.silence(buf, sel.a, sel.b));
  }
  function opGain(db: number) {
    if (!buf) return;
    const [a, b] = range;
    if (db > 0 && E.peak(buf, a, b) * Math.pow(10, db / 20) > 1) notify("Bazı yerler çok yükseldi ve kesilebilir (cızırtı). Normalleştir daha güvenli.", "info");
    commit(E.gain(buf, a, b, db));
  }
  function opFade(dir: "in" | "out") {
    if (!buf) return;
    let [a, b] = range;
    // Seçim yoksa: baştan / sondan 3 sn.
    if (!hasSel) {
      const n = Math.min(buf.length, Math.round(rate * 3));
      [a, b] = dir === "in" ? [0, n] : [buf.length - n, buf.length];
    }
    commit(E.fade(buf, a, b, dir));
  }
  function opNormalize() {
    if (!buf) return;
    const [a, b] = range;
    commit(E.normalize(buf, a, b));
  }
  function opReverse() {
    if (!buf) return;
    const [a, b] = range;
    commit(E.reverse(buf, a, b));
  }
  async function opFx(st: number, tp: number) {
    if (!buf || (st === 0 && Math.abs(tp - 1) < 0.001)) return;
    if (!inTauri) return notify("Bu efekt uygulamanın içinde çalışır.", "info");
    const [a, b] = range;
    busy = st !== 0 ? "Ses perdesi değiştiriliyor…" : "Hız değiştiriliyor…";
    try {
      const seg = E.slice(buf, a, b);
      const out = E.fromWav(await api.ses.fx(E.toWav(seg), st, tp));
      commit(E.splice(buf, a, b, out), hasSel ? { a, b: a + out.length } : null);
      if (st !== 0) semis = 0;
      else tempo = 1;
    } catch (e) {
      notify(`Uygulanamadı: ${e}`, "info");
    } finally {
      busy = "";
    }
  }

  // ---- Çalma ----
  let ctx: AudioContext | null = null;
  let node: AudioBufferSourceNode | null = null;
  let eqNodes: BiquadFilterNode[] = [];
  let startAt = 0;
  let startPos = 0;
  let loopA = 0;
  let loopB = 0;
  let raf = 0;

  function makeEq(c: BaseAudioContext): BiquadFilterNode[] {
    const lo = c.createBiquadFilter();
    lo.type = "lowshelf";
    lo.frequency.value = 150;
    const mid = c.createBiquadFilter();
    mid.type = "peaking";
    mid.frequency.value = 1200;
    mid.Q.value = 0.8;
    const hi = c.createBiquadFilter();
    hi.type = "highshelf";
    hi.frequency.value = 5000;
    [lo, mid, hi].forEach((f, i) => (f.gain.value = eq[i]));
    lo.connect(mid);
    mid.connect(hi);
    return [lo, mid, hi];
  }

  $effect(() => {
    const v = eq;
    eqNodes.forEach((f, i) => f.gain.setTargetAtTime(v[i], f.context.currentTime, 0.02));
  });

  function play() {
    if (!buf) return;
    stop();
    ctx ??= new AudioContext();
    void ctx.resume();
    const s = ctx.createBufferSource();
    s.buffer = buf;
    eqNodes = makeEq(ctx);
    s.connect(eqNodes[0]);
    eqNodes[2].connect(ctx.destination);
    let from = head;
    let to = buf.length;
    if (sel && hasSel) {
      if (head < sel.a || head >= sel.b - 1) from = sel.a;
      to = sel.b;
    }
    if (from >= buf.length - 1) from = 0;
    if (loop && sel && hasSel) {
      s.loop = true;
      s.loopStart = sel.a / rate;
      s.loopEnd = sel.b / rate;
      loopA = sel.a;
      loopB = sel.b;
      s.start(0, from / rate);
    } else {
      loopA = loopB = 0;
      s.start(0, from / rate, (to - from) / rate);
    }
    startAt = ctx.currentTime;
    startPos = from;
    node = s;
    playing = true;
    s.onended = () => {
      if (node !== s) return;
      head = loop ? head : to;
      stop();
    };
    const tickHead = () => {
      if (!ctx || node !== s) return;
      let p = startPos + (ctx.currentTime - startAt) * rate;
      if (loopB > loopA && p >= loopB) p = loopA + ((p - loopA) % (loopB - loopA));
      head = Math.min(Math.round(p), buf?.length ?? 0);
      // Yakınlaştırılmışken çalma çizgisi görünür kalsın.
      if (head > v1 || head < v0) {
        const w = v1 - v0;
        v0 = Math.max(0, Math.min(len - w, head - w * 0.1));
        v1 = v0 + w;
      }
      raf = requestAnimationFrame(tickHead);
    };
    raf = requestAnimationFrame(tickHead);
  }

  function stop() {
    cancelAnimationFrame(raf);
    if (node) {
      const n = node;
      node = null;
      try {
        n.stop();
      } catch {
        /* zaten durmuş */
      }
      n.disconnect();
    }
    eqNodes.forEach((f) => f.disconnect());
    eqNodes = [];
    playing = false;
  }

  function toggle() {
    if (playing) stop();
    else play();
  }

  // ---- Kaydet ----
  async function render(): Promise<AudioBuffer> {
    if (!buf) throw new Error("Ses yok");
    if (eq.every((v) => v === 0)) return buf;
    const off = new OfflineAudioContext(buf.numberOfChannels, buf.length, buf.sampleRate);
    const s = off.createBufferSource();
    s.buffer = buf;
    const f = makeEq(off);
    s.connect(f[0]);
    f[2].connect(off.destination);
    s.start();
    const out = await off.startRendering();
    // Ekolayzer yükseltirse kesilmesin.
    const p = E.peak(out, 0, out.length);
    return p > 0.999 ? E.gain(out, 0, out.length, 20 * Math.log10(0.98 / p)) : out;
  }

  async function save(toPad = false): Promise<void> {
    if (!buf) return;
    stop();
    const f = toPad && fmt === "wav" ? "mp3" : fmt;
    const dir = srcPath ? srcPath.replace(/[\\/][^\\/]*$/, "") : "";
    const suggested = `${dir ? `${dir}\\` : ""}${name} - düzenlenmiş.${f}`;
    const path = await api.ses.pickSave(suggested, f);
    if (!path) return;
    busy = "Kaydediliyor…";
    try {
      const out = await render();
      const wav = E.toWav(out);
      if (!inTauri) {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(new Blob([wav], { type: "audio/wav" }));
        a.download = `${name}.wav`;
        a.click();
      } else await api.ses.save(wav, path);
      lastSaved = path;
      if (toPad) {
        await api.soundpad.add([path]);
        notify("Kaydedildi ve Ses Paneli'ne eklendi.");
      } else notify("Kaydedildi.");
    } catch (e) {
      notify(`Kaydedilemedi: ${e}`, "info");
    } finally {
      busy = "";
    }
  }

  // ---- Dalga formu ----
  $effect(() => {
    const c = canvas;
    if (!c) return;
    const ro = new ResizeObserver(() => (wrapW = c.clientWidth));
    ro.observe(c);
    return () => ro.disconnect();
  });

  $effect(() => {
    const c = canvas;
    const p = pk;
    const b = buf;
    void [sel?.a, sel?.b, head, v0, v1, wrapW];
    if (!c || !p || !b) return;
    const dpr = devicePixelRatio || 1;
    const W = wrapW;
    const H = c.clientHeight || 200;
    c.width = Math.round(W * dpr);
    c.height = Math.round(H * dpr);
    const g = c.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, W, H);
    const top = 18;
    const h = H - top;
    const mid = top + h / 2;
    const spp = (v1 - v0) / W;
    const x = (s: number) => ((s - v0) / (v1 - v0)) * W;
    // Seçim
    if (sel && hasSel) {
      g.fillStyle = "rgba(227, 194, 112, 0.16)";
      g.fillRect(x(sel.a), top, x(sel.b) - x(sel.a), h);
    }
    // Orta çizgi
    g.fillStyle = "rgba(255,255,255,0.08)";
    g.fillRect(0, mid, W, 1);
    // Dalga
    const data = [...Array(b.numberOfChannels)].map((_, i) => b.getChannelData(i));
    for (let px = 0; px < W; px++) {
      const s0 = Math.floor(v0 + px * spp);
      const s1 = Math.max(s0 + 1, Math.floor(v0 + (px + 1) * spp));
      let mn = 1;
      let mx = -1;
      if (spp >= p.block * 2) {
        for (let j = Math.floor(s0 / p.block); j < Math.min(p.min.length, Math.ceil(s1 / p.block)); j++) {
          if (p.min[j] < mn) mn = p.min[j];
          if (p.max[j] > mx) mx = p.max[j];
        }
      } else {
        for (const d of data)
          for (let i = s0; i < Math.min(s1, d.length); i++) {
            if (d[i] < mn) mn = d[i];
            if (d[i] > mx) mx = d[i];
          }
      }
      if (mx < mn) continue;
      const inSel = sel && hasSel && s0 >= sel.a && s0 < sel.b;
      g.fillStyle = inSel ? "#e3c270" : "#4fb7a8";
      const y0 = mid - mx * (h / 2) * 0.95;
      const y1 = mid - mn * (h / 2) * 0.95;
      g.fillRect(px, y0, 1, Math.max(1, y1 - y0));
    }
    // Zaman cetveli
    g.fillStyle = "rgba(255,255,255,0.03)";
    g.fillRect(0, 0, W, top);
    const secs = (v1 - v0) / b.sampleRate;
    const steps = [0.01, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300];
    const step = steps.find((s) => (s / secs) * W >= 70) ?? 600;
    g.font = "10px system-ui, sans-serif";
    g.fillStyle = "rgba(255,255,255,0.45)";
    for (let t = Math.ceil(v0 / b.sampleRate / step) * step; t <= v1 / b.sampleRate; t += step) {
      const xx = x(t * b.sampleRate);
      g.fillRect(xx, top - 5, 1, 5);
      const m = Math.floor(t / 60);
      const r = t - m * 60;
      const label = step < 1 ? `${m}:${r.toFixed(2).padStart(5, "0")}` : `${m}:${Math.round(r).toString().padStart(2, "0")}`;
      g.fillText(label.replace(".", ","), xx + 3, 11);
    }
    // Çalma çizgisi
    const hx = x(head);
    if (hx >= 0 && hx <= W) {
      g.fillStyle = "#ffffff";
      g.fillRect(Math.round(hx), 0, 1.5, H);
    }
  });

  // ---- Fare ----
  let drag: { mode: "new" | "a" | "b"; anchor: number; moved: boolean; x0: number } | null = null;

  function sampleAt(e: PointerEvent | WheelEvent) {
    const r = canvas!.getBoundingClientRect();
    const t = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    return Math.round(v0 + t * (v1 - v0));
  }
  function pxOf(s: number) {
    return ((s - v0) / (v1 - v0)) * wrapW;
  }

  function down(e: PointerEvent) {
    if (!buf || e.button !== 0) return;
    const s = sampleAt(e);
    const r = canvas!.getBoundingClientRect();
    const x = e.clientX - r.left;
    let mode: "new" | "a" | "b" = "new";
    if (sel && hasSel) {
      if (Math.abs(x - pxOf(sel.a)) < 7) mode = "a";
      else if (Math.abs(x - pxOf(sel.b)) < 7) mode = "b";
    }
    drag = { mode, anchor: mode === "a" ? sel!.b : mode === "b" ? sel!.a : s, moved: false, x0: e.clientX };
    canvas!.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!buf || !canvas) return;
    if (!drag) {
      // İmleç: kenarın üstünde ↔
      const r = canvas.getBoundingClientRect();
      const x = e.clientX - r.left;
      const edge = sel && hasSel && (Math.abs(x - pxOf(sel.a)) < 7 || Math.abs(x - pxOf(sel.b)) < 7);
      canvas.style.cursor = edge ? "ew-resize" : "text";
      return;
    }
    if (!drag.moved && Math.abs(e.clientX - drag.x0) < 3 && drag.mode === "new") return;
    drag.moved = true;
    const s = sampleAt(e);
    sel = { a: Math.min(drag.anchor, s), b: Math.max(drag.anchor, s) };
  }
  function up(e: PointerEvent) {
    if (!drag || !buf) return;
    if (!drag.moved && drag.mode === "new") {
      sel = null;
      head = sampleAt(e);
      if (playing) play();
    } else if (sel) {
      head = sel.a;
      if (playing) play();
    }
    drag = null;
  }
  function wheel(e: WheelEvent) {
    if (!buf) return;
    e.preventDefault();
    if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      const w = v1 - v0;
      const d = ((e.deltaX || e.deltaY) / wrapW) * w;
      v0 = Math.max(0, Math.min(len - w, v0 + d));
      v1 = v0 + w;
      return;
    }
    zoom(e.deltaY < 0 ? 0.8 : 1.25, sampleAt(e));
  }
  function zoom(k: number, at = sel && hasSel ? (sel.a + sel.b) / 2 : head) {
    const w = Math.max(rate * 0.05, Math.min(len, (v1 - v0) * k));
    const t = (at - v0) / (v1 - v0);
    v0 = Math.max(0, Math.min(len - w, at - t * w));
    v1 = v0 + w;
  }
  function zoomSel() {
    if (!sel || !hasSel) return;
    const pad = (sel.b - sel.a) * 0.05;
    v0 = Math.max(0, sel.a - pad);
    v1 = Math.min(len, sel.b + pad);
  }

  function key(e: KeyboardEvent) {
    if (!buf) return;
    const t = e.target as HTMLElement;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
    const k = e.key.toLowerCase();
    if (e.code === "Space") {
      e.preventDefault();
      toggle();
    } else if (k === "delete" || k === "backspace") {
      e.preventDefault();
      opCut();
    } else if ((e.ctrlKey || e.metaKey) && k === "z" && !e.shiftKey) {
      e.preventDefault();
      doUndo();
    } else if ((e.ctrlKey || e.metaKey) && (k === "y" || (k === "z" && e.shiftKey))) {
      e.preventDefault();
      doRedo();
    } else if ((e.ctrlKey || e.metaKey) && k === "a") {
      e.preventDefault();
      sel = { a: 0, b: len };
    } else if (k === "escape") sel = null;
    else if (k === "home") head = 0;
  }

  function close() {
    stop();
    buf = null;
    pk = null;
    undo = [];
    redo = [];
    sel = null;
    srcPath = "";
  }

  onMount(() => {
    const h = takeHandoff("audio");
    if (h?.path) void openPath(h.path, h.name, h.iz);
    let off: (() => void) | undefined;
    let dead = false;
    if (inTauri) {
      void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const t = e.payload.type;
            if (t === "enter" || t === "over") over = true;
            else if (t === "leave") over = false;
            else if (t === "drop") {
              over = false;
              const p = e.payload.paths.find((x) => EXT.includes(x.split(".").pop()?.toLowerCase() ?? ""));
              if (p) void openPath(p);
              else notify("Bırakılan dosya ses ya da video değil.", "info");
            }
          })
          .then((u) => (dead ? u() : (off = u))),
      );
    }
    return () => {
      dead = true;
      off?.();
      stop();
      void ctx?.close();
    };
  });
</script>

<svelte:window onkeydown={key} />

<div class="ses">
  {#if !buf}
    <section class="panel drop" class:over>
      <span class="mark"><Icon name="wave" size={28} /></span>
      <div class="tx">
        <b class="title">{busy || (over ? "Bırak, açalım" : "Ses dosyasını buraya sürükle")}</b>
        <span class="sub">MP3, WAV, M4A, OGG, FLAC… ya da bir videonun sesi.<Bilgi>Kes, kırp, sesi aç/kıs, inceltip kalınlaştır, ekolayzer; MP3 olarak kaydet ya da Ses Paneli'ne ekle.</Bilgi></span>
      </div>
      <button class="btn" onclick={pick} disabled={!!busy}><Icon name="folder" size={15} />Dosya aç</button>
    </section>
    <p class="sub small hint">İpucu: Klipler'de bir klibi açıp "Sesi düzenle" dersen Discord sesi ya da mikrofon ayrı ayrı açılabilir.</p>
  {:else}
    <section class="panel ed">
      <div class="top">
        <div class="nm">
          <b title={srcPath}>{name}</b>
          <span class="sub small">{fmtT(len, false)} · {buf.numberOfChannels === 1 ? "mono" : "stereo"}{busy ? ` · ${busy}` : ""}</span>
        </div>
        <span class="grow"></span>
        <button class="icon-btn" title="Geri al (Ctrl+Z)" disabled={!undo.length || !!busy} onclick={doUndo}><Icon name="undo" size={16} /></button>
        <button class="icon-btn" title="İleri al (Ctrl+Y)" disabled={!redo.length || !!busy} onclick={doRedo}><Icon name="redo" size={16} /></button>
        <button class="btn ghost sm" onclick={pick} disabled={!!busy}><Icon name="folder" size={14} />Başka aç</button>
        <button class="icon-btn" title="Kapat" onclick={close}><Icon name="x" size={16} /></button>
      </div>

      <div class="wave">
        <canvas
          bind:this={canvas}
          onpointerdown={down}
          onpointermove={move}
          onpointerup={up}
          onpointercancel={() => (drag = null)}
          onwheel={wheel}
          aria-label="Dalga formu: sürükleyerek seç, tıklayarak çalma yerini seç"
        ></canvas>
      </div>
      {#if zoomed}
        <input
          class="scroll"
          type="range"
          min="0"
          max={Math.max(0, len - (v1 - v0))}
          step="1"
          value={v0}
          oninput={(e) => {
            const w = v1 - v0;
            v0 = Number(e.currentTarget.value);
            v1 = v0 + w;
          }}
          aria-label="Kaydır"
        />
      {/if}

      <div class="transport">
        <button class="btn play" onclick={toggle} title="Oynat / durdur (Boşluk)"><Icon name={playing ? "pause" : "play"} size={16} />{playing ? "Durdur" : hasSel ? "Seçimi çal" : "Oynat"}</button>
        <button class="btn ghost sm" class:on={loop} onclick={() => (loop = !loop)} disabled={!hasSel} title="Seçimi döngüde çal"><Icon name="repeat" size={14} />Döngü</button>
        <span class="tnum t">{fmtT(head)}</span>
        {#if sel && hasSel}
          <span class="sub small tnum">Seçim: {fmtT(sel.a)} – {fmtT(sel.b)} ({((sel.b - sel.a) / rate).toFixed(2).replace(".", ",")} sn)</span>
          <button class="link" onclick={() => (sel = null)}>Seçimi kaldır</button>
        {:else}
          <span class="sub small">Dalganın üstünde sürükleyerek bir bölüm seç. Ctrl+A hepsini seçer.</span>
        {/if}
        <span class="grow"></span>
        <button class="icon-btn" title="Uzaklaştır" onclick={() => zoom(1.6)}><Icon name="shrink" size={15} /></button>
        <button class="icon-btn" title="Yakınlaştır (fare tekerleği de olur)" onclick={() => zoom(0.6)}><Icon name="expand" size={15} /></button>
        {#if hasSel}<button class="btn ghost sm" onclick={zoomSel}>Seçime yakınlaş</button>{/if}
        {#if zoomed}<button class="btn ghost sm" onclick={() => ((v0 = 0), (v1 = len))}>Tümü</button>{/if}
      </div>
    </section>

    <div class="cols">
      <section class="panel box">
        <h3 class="h2">Düzenle</h3>
        <div class="acts">
          <button class="btn ghost sm" disabled={!hasSel || !!busy} onclick={opCut} title="Seçili bölümü siler (Delete)"><Icon name="cut" size={14} />Kes</button>
          <button class="btn ghost sm" disabled={!hasSel || !!busy} onclick={opCrop} title="Yalnız seçili bölüm kalır, gerisi silinir"><Icon name="expand" size={14} />Yalnız seçili kalsın</button>
          <button class="btn ghost sm" disabled={!hasSel || !!busy} onclick={opSilence} title="Seçili bölümü sessiz yapar (süre aynı kalır)"><Icon name="mute" size={14} />Sessiz yap</button>
        </div>
        <div class="acts">
          <button class="btn ghost sm" disabled={!!busy} onclick={() => opFade("in")} title={hasSel ? "Seçim boyunca sesi sıfırdan açar" : "İlk 3 saniyede sesi sıfırdan açar"}>Yavaş açılış</button>
          <button class="btn ghost sm" disabled={!!busy} onclick={() => opFade("out")} title={hasSel ? "Seçim boyunca sesi kısıp kapatır" : "Son 3 saniyede sesi kısıp kapatır"}>Yavaş kapanış</button>
          <button class="btn ghost sm" disabled={!!busy} onclick={opNormalize} title="En yüksek yer cızırtısız en üst düzeye gelecek şekilde sesi ayarlar">Normalleştir</button>
          <button class="btn ghost sm" disabled={!!busy} onclick={opReverse} title="Sesi tersten çalar">Ters çevir</button>
        </div>
        <div class="row">
          <span class="lbl">Ses düzeyi</span>
          <input type="range" min="-20" max="20" step="1" bind:value={gainDb} />
          <b class="tnum v">{gainDb > 0 ? "+" : ""}{gainDb} dB</b>
        </div>
        <div class="apply"><button class="btn sm" disabled={gainDb === 0 || !!busy} onclick={() => opGain(gainDb)}>Ses düzeyini {scope.toLowerCase()} uygula</button></div>
        <p class="sub small">İşlemler {hasSel ? "seçili bölüme" : "seçim yoksa sesin tümüne"} uygulanır. Yanlış olursa Ctrl+Z.</p>
      </section>

      <section class="panel box">
        <h3 class="h2">Ses perdesi ve hız</h3>
        <div class="row">
          <span class="lbl">İncelt / kalınlaştır</span>
          <input type="range" min="-12" max="12" step="1" bind:value={semis} />
          <b class="tnum v">{semis > 0 ? "+" : ""}{semis}</b>
        </div>
        <div class="acts">
          {#each PITCH_PRESETS as p (p.label)}<button class="chipb" class:on={semis === p.v} onclick={() => (semis = p.v)}>{p.label}</button>{/each}
        </div>
        <div class="apply"><button class="btn sm" disabled={semis === 0 || !!busy} onclick={() => opFx(semis, 1)}>{semis > 0 ? "İnceltmeyi" : semis < 0 ? "Kalınlaştırmayı" : "Perdeyi"} {scope.toLowerCase()} uygula</button></div>
        <div class="row">
          <span class="lbl">Hız</span>
          <input type="range" min="0.5" max="2" step="0.05" bind:value={tempo} />
          <b class="tnum v">{tempo.toFixed(2).replace(".", ",")}×</b>
        </div>
        <div class="apply"><button class="btn sm" disabled={Math.abs(tempo - 1) < 0.001 || !!busy} onclick={() => opFx(0, tempo)}>Hızı {scope.toLowerCase()} uygula</button></div>
        <p class="sub small">İnceltme/kalınlaştırma süreyi değiştirmez; hız da sesin inceliğini değiştirmez.</p>
      </section>

      <section class="panel box">
        <h3 class="h2">Ekolayzer</h3>
        <div class="acts">
          {#each EQ_PRESETS as p (p.id)}<button class="chipb" class:on={eq.every((v, i) => v === p.v[i])} onclick={() => (eq = [...p.v])}>{p.label}</button>{/each}
        </div>
        {#each ["Bas", "Orta", "Tiz"] as l, i (l)}
          <div class="row">
            <span class="lbl">{l}</span>
            <input type="range" min="-12" max="12" step="1" value={eq[i]} oninput={(e) => (eq = eq.map((v, j) => (j === i ? Number(e.currentTarget.value) : v)) as [number, number, number])} />
            <b class="tnum v">{eq[i] > 0 ? "+" : ""}{eq[i]} dB</b>
          </div>
        {/each}
        <p class="sub small">Çalarken anında duyulur; kaydederken sesin tümüne uygulanır.</p>
      </section>
    </div>

    <section class="panel savebar">
      <span class="lbl">Biçim</span>
      <div class="seg">
        {#each ["mp3", "wav", "m4a", "ogg"] as const as f (f)}<button class:on={fmt === f} onclick={() => (fmt = f)}>{f.toUpperCase()}</button>{/each}
      </div>
      <span class="sub small">{fmt === "mp3" ? "Her yerde açılır" : fmt === "wav" ? "Kayıpsız, büyük dosya" : fmt === "m4a" ? "Küçük, iyi kalite" : "Açık biçim"}</span>
      <span class="grow"></span>
      {#if lastSaved}<span class="sub small saved" title={lastSaved}><Icon name="check" size={12} />Kaydedildi</span>{/if}
      <button class="btn ghost" disabled={!!busy} onclick={() => save(true)} title="Kaydeder ve Ses Paneli'ne (Soundpad) ekler"><Icon name="speaker" size={15} />Ses Paneli'ne ekle</button>
      <button class="btn" disabled={!!busy} onclick={() => save(false)}><Icon name="download" size={15} />Kaydet</button>
    </section>
    <p class="sub small hint">Kısayollar: Boşluk oynat/durdur · Delete kes · Ctrl+Z geri al · Ctrl+Y ileri al · Ctrl+A hepsini seç · Esc seçimi kaldır · tekerlek yakınlaştır, Shift+tekerlek kaydır. Asıl dosya değişmez.</p>
  {/if}
</div>

<style>
  .ses { display: flex; flex-direction: column; gap: 14px; max-width: 1200px; margin: 0 auto; }
  .drop { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; padding: 28px 24px; border: 1.5px dashed rgba(227, 194, 112, 0.35); }
  .drop.over { border-color: var(--gold); background: rgba(227, 194, 112, 0.08); }
  .drop:not(.has) { flex-direction: column; justify-content: center; text-align: center; min-height: 320px; padding: 44px 24px; background-image: radial-gradient(ellipse at 50% 35%, rgba(227, 194, 112, 0.08), transparent 65%); }
  .drop:not(.has) .tx { flex: none; align-items: center; max-width: 580px; }
  .drop:not(.has) .mark { width: 76px; height: 76px; border-radius: 22px; box-shadow: 0 0 0 8px rgba(227, 194, 112, 0.05), 0 0 40px rgba(227, 194, 112, 0.16); transition: transform 0.2s; }
  .drop:not(.has).over .mark { transform: translateY(-4px) scale(1.06); }
  .drop:not(.has) .title { font-size: 24px; }
  .mark { width: 56px; height: 56px; border-radius: 16px; display: grid; place-items: center; flex: none; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .tx { flex: 1 1 300px; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .title { font-family: var(--f-display); font-size: 20px; }
  .hint { padding: 0 4px; line-height: 1.5; }
  .ed { display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; align-items: center; gap: 8px; }
  .nm { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .nm b { font-size: 16px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grow { flex: 1; }
  .wave { border-radius: 12px; overflow: hidden; background: rgba(0, 0, 0, 0.28); border: 1px solid var(--line-2); }
  canvas { display: block; width: 100%; height: 210px; cursor: text; touch-action: none; }
  .scroll { width: 100%; }
  .transport { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .play { min-width: 130px; }
  .t { font-size: 15px; font-weight: 600; min-width: 74px; }
  .on { color: var(--gold) !important; border-color: rgba(227, 194, 112, 0.5) !important; }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 14px; }
  .box { display: flex; flex-direction: column; gap: 10px; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .row { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 10px; }
  .row input[type="range"] { grid-column: 1 / -1; grid-row: 2; width: 100%; min-width: 0; }
  .apply { display: flex; justify-content: flex-end; }
  .lbl { font-size: 13px; color: var(--muted); }
  .v { font-size: 13px; text-align: right; }
  .chipb { padding: 4px 10px; border-radius: 999px; border: 1px solid var(--line-2); background: transparent; color: var(--muted); font-size: 12px; cursor: pointer; }
  .chipb.on { background: rgba(227, 194, 112, 0.16); }
  .icon-btn { width: 32px; height: 32px; border-radius: 8px; border: 0; background: transparent; color: var(--muted); display: grid; place-items: center; cursor: pointer; }
  .icon-btn:hover:not(:disabled) { background: rgba(255, 255, 255, 0.06); color: var(--text); }
  .icon-btn:disabled { opacity: 0.3; cursor: default; }
  .link { background: none; border: 0; padding: 0; color: var(--gold); cursor: pointer; font: inherit; font-size: 12px; text-decoration: underline; }
  .savebar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .seg { display: inline-flex; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; }
  .seg button { padding: 6px 12px; background: transparent; border: 0; color: var(--muted); font-size: 13px; cursor: pointer; }
  .seg button + button { border-left: 1px solid var(--line-2); }
  .seg button.on { background: rgba(227, 194, 112, 0.16); color: var(--gold); }
  .saved { color: var(--good); display: inline-flex; align-items: center; gap: 4px; }
</style>
