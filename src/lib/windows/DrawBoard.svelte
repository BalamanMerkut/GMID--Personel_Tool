<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Çizim tahtası: arkadaşa bir şey anlatmak için boş tuval. Ctrl+C → panoya (Discord'da Ctrl+V).
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import gmidLogo from "../../assets/gmid-logo.webp";
  import gmidMark from "../../assets/gmid-mark.webp";

  /** Ana pencerede (Oyun Masası → Çizim Tahtası) gömülü: başlık çubuğu yok, kısayollar yalnız tahtadayken. */
  let { embedded = false }: { embedded?: boolean } = $props();
  let board: HTMLDivElement | undefined = $state();

  type Tool = "pen" | "arrow" | "rect" | "ellipse" | "text" | "eraser";
  type Pt = { x: number; y: number };
  type Op =
    | { kind: "pen" | "eraser"; color: string; w: number; pts: Pt[] }
    | { kind: "arrow" | "rect" | "ellipse"; color: string; w: number; a: Pt; b: Pt }
    | { kind: "text"; color: string; w: number; at: Pt; text: string };

  const TOOLS: { id: Tool; icon: IconName | "arrowx" | "rectx" | "ellx" | "erasex"; label: string; key: string }[] = [
    { id: "pen", icon: "edit", label: "Kalem", key: "P" },
    { id: "arrow", icon: "arrowx", label: "Ok", key: "A" },
    { id: "rect", icon: "rectx", label: "Kutu", key: "R" },
    { id: "ellipse", icon: "ellx", label: "Daire", key: "E" },
    { id: "text", icon: "heading", label: "Yazı", key: "T" },
    { id: "eraser", icon: "erasex", label: "Silgi", key: "X" },
  ];
  const COLORS = ["#e5484d", "#e3c270", "#30a46c", "#3e8ed0", "#8e4ec6", "#ffffff", "#111111"];
  const SIZES = [3, 6, 12];
  const BGS = [
    { c: "#141b2d", label: "Gece mavisi" },
    { c: "#2a2d33", label: "Gri" },
    { c: "#f5f5f2", label: "Açık" },
  ];
  const saved = (() => {
    try {
      return localStorage.getItem("draw.bg");
    } catch {
      return null;
    }
  })();
  let BG = $state(BGS.some((b) => b.c === saved) ? saved! : BGS[0].c);
  const light = $derived(BG === BGS[2].c);
  function setBg(c: string) {
    BG = c;
    try {
      localStorage.setItem("draw.bg", c);
    } catch {}
    // Arka planla aynı renkteki kalem görünmez olmasın.
    if (light && color === "#ffffff") color = "#111111";
    if (!light && color === "#111111") color = "#ffffff";
    paint();
  }
  /** Kopyalanan resmin arkasındaki silik GMID logosu (yalnız altın çizgiler). */
  const mark = typeof Image !== "undefined" ? Object.assign(new Image(), { src: gmidMark }) : null;

  let tool = $state<Tool>("pen");
  let color = $state(COLORS[0]);
  let size = $state(SIZES[1]);
  let ops = $state<Op[]>([]);
  let redo: Op[] = [];
  let draft: Op | null = null;
  let typing = $state<{ at: Pt; text: string } | null>(null);
  let toast = $state("");
  let full = $state(false);

  let wrap: HTMLDivElement | undefined = $state();
  let cv: HTMLCanvasElement | undefined = $state();
  /** Yazı kutusu açılır açılmaz odaklanır (ilk harfler kaybolmasın). */
  const focusNow = (el: HTMLInputElement) => el.focus();
  let W = 0,
    H = 0;

  function draw(ctx: CanvasRenderingContext2D, op: Op) {
    ctx.strokeStyle = ctx.fillStyle = op.kind === "eraser" ? BG : op.color;
    ctx.lineWidth = op.kind === "eraser" ? op.w * 4 : op.w;
    ctx.lineCap = ctx.lineJoin = "round";
    ctx.beginPath();
    if (op.kind === "pen" || op.kind === "eraser") {
      const p = op.pts;
      if (p.length === 1) {
        ctx.arc(p[0].x, p[0].y, ctx.lineWidth / 2, 0, Math.PI * 2);
        ctx.fill();
        return;
      }
      ctx.moveTo(p[0].x, p[0].y);
      // Yumuşak çizgi: noktaların orta noktalarından geçen eğri.
      for (let i = 1; i < p.length - 1; i++) {
        const m = { x: (p[i].x + p[i + 1].x) / 2, y: (p[i].y + p[i + 1].y) / 2 };
        ctx.quadraticCurveTo(p[i].x, p[i].y, m.x, m.y);
      }
      ctx.lineTo(p[p.length - 1].x, p[p.length - 1].y);
      ctx.stroke();
    } else if (op.kind === "rect") {
      ctx.strokeRect(op.a.x, op.a.y, op.b.x - op.a.x, op.b.y - op.a.y);
    } else if (op.kind === "ellipse") {
      ctx.ellipse((op.a.x + op.b.x) / 2, (op.a.y + op.b.y) / 2, Math.abs(op.b.x - op.a.x) / 2, Math.abs(op.b.y - op.a.y) / 2, 0, 0, Math.PI * 2);
      ctx.stroke();
    } else if (op.kind === "arrow") {
      const { a, b } = op;
      const ang = Math.atan2(b.y - a.y, b.x - a.x);
      const head = Math.max(12, op.w * 3.5);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.moveTo(b.x - head * Math.cos(ang - 0.45), b.y - head * Math.sin(ang - 0.45));
      ctx.lineTo(b.x, b.y);
      ctx.lineTo(b.x - head * Math.cos(ang + 0.45), b.y - head * Math.sin(ang + 0.45));
      ctx.stroke();
    } else if (op.kind === "text") {
      ctx.font = `700 ${12 + op.w * 3}px Inter, system-ui, sans-serif`;
      ctx.textBaseline = "top";
      ctx.fillText(op.text, op.at.x, op.at.y);
    }
  }

  function paint(target = cv, scale = devicePixelRatio || 1, watermark = false) {
    if (!target) return;
    const ctx = target.getContext("2d")!;
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, W, H);
    if (watermark && mark?.complete && mark.naturalWidth) {
      const m = Math.min(W, H) * 0.42;
      ctx.globalAlpha = light ? 0.13 : 0.1;
      ctx.drawImage(mark, (W - m) / 2, (H - m) / 2, m, m);
      ctx.globalAlpha = 1;
    }
    for (const op of ops) draw(ctx, op);
    if (draft) draw(ctx, draft);
  }

  function fit() {
    if (!wrap || !cv) return;
    const r = wrap.getBoundingClientRect();
    W = r.width;
    H = r.height;
    const d = devicePixelRatio || 1;
    cv.width = Math.round(W * d);
    cv.height = Math.round(H * d);
    paint();
  }

  const pos = (e: PointerEvent): Pt => {
    const r = cv!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    if (typing) commitText();
    const p = pos(e);
    if (tool === "text") {
      typing = { at: p, text: "" };
      e.preventDefault(); // tıklama odağı tuvale almasın; yazı kutusu açılır açılmaz odaklanır
      return;
    }
    cv!.setPointerCapture(e.pointerId);
    draft = tool === "pen" || tool === "eraser" ? { kind: tool, color, w: size, pts: [p] } : { kind: tool, color, w: size, a: p, b: p };
    paint();
  }
  function move(e: PointerEvent) {
    if (!draft) return;
    const p = pos(e);
    if ("pts" in draft) draft.pts.push(p);
    else if ("b" in draft) draft.b = p;
    paint();
  }
  function up() {
    if (!draft) return;
    ops = [...ops, draft];
    redo = [];
    draft = null;
    paint();
  }

  function commitText() {
    if (typing && typing.text.trim()) {
      ops = [...ops, { kind: "text", color, w: size, at: typing.at, text: typing.text }];
      redo = [];
    }
    typing = null;
    paint();
  }

  function undo() {
    const last = ops.at(-1);
    if (!last) return;
    redo.push(last);
    ops = ops.slice(0, -1);
    paint();
  }
  function again() {
    const op = redo.pop();
    if (!op) return;
    ops = [...ops, op];
    paint();
  }
  function clear() {
    if (!ops.length) return;
    redo = [...ops].reverse();
    ops = [];
    paint();
  }

  let toastT: ReturnType<typeof setTimeout> | undefined;
  function say(t: string) {
    toast = t;
    clearTimeout(toastT);
    toastT = setTimeout(() => (toast = ""), 2200);
  }

  async function copy() {
    if (typing) commitText();
    const off = document.createElement("canvas");
    const d = Math.max(1, devicePixelRatio || 1);
    off.width = Math.round(W * d);
    off.height = Math.round(H * d);
    paint(off, d, true);
    const blob = await new Promise<Blob | null>((res) => off.toBlob(res, "image/png"));
    if (!blob) return say("Kopyalanamadı");
    try {
      if (inTauri) await api.notes.copyDrawing(Array.from(new Uint8Array(await blob.arrayBuffer())));
      else await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      say("Kopyalandı · Discord'da Ctrl+V");
    } catch (e) {
      say(String(e));
    }
  }

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }
  async function toggleFull() {
    full = !full;
    if (inTauri) await (await win()).setFullscreen(full);
  }
  async function close() {
    if (inTauri) await (await win()).close();
  }

  function key(e: KeyboardEvent) {
    if (embedded) {
      const t = e.target as HTMLElement | null;
      const inField = t?.closest("input, textarea, [contenteditable='true']");
      if (!board?.isConnected || (inField && !board.contains(t)) || (t && t !== document.body && !board.contains(t))) return;
    }
    if (typing) {
      if (e.key === "Escape") typing = null;
      return;
    }
    const c = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (c && k === "c") (e.preventDefault(), void copy());
    else if (c && k === "z") (e.preventDefault(), e.shiftKey ? again() : undo());
    else if (c && k === "y") (e.preventDefault(), again());
    else if (e.key === "Delete") clear();
    else if (!embedded && e.key === "Escape" && full) void toggleFull();
    else if (!embedded && e.key === "F11") (e.preventDefault(), void toggleFull());
    else if (!c) {
      const t = TOOLS.find((t) => t.key.toLowerCase() === k);
      if (t) tool = t.id;
      const n = Number(e.key);
      if (n >= 1 && n <= COLORS.length) color = COLORS[n - 1];
    }
  }

  onMount(() => {
    fit();
    const ro = new ResizeObserver(fit);
    if (wrap) ro.observe(wrap);
    return () => ro.disconnect();
  });
</script>

<svelte:window onkeydown={key} />

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="board" class:light class:embedded bind:this={board} tabindex="-1">
  {#if !embedded}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <header data-tauri-drag-region ondblclick={toggleFull}>
    <span class="brand" data-tauri-drag-region><img src={gmidLogo} alt="GMID" data-tauri-drag-region /></span>
    <span class="wc">
      <button title={full ? "Tam ekrandan çık (F11)" : "Tam ekran (F11)"} onclick={toggleFull}><Icon name={full ? "shrink" : "expand"} size={14} /></button>
      <button class="cl" title="Kapat" onclick={close}><Icon name="x" size={15} /></button>
    </span>
  </header>
  {/if}

  <div class="stage" bind:this={wrap}>
    <canvas bind:this={cv} class:txt={tool === "text"} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}></canvas>
    {#if typing}
      <input
        use:focusNow
        class="ti"
        style:left="{typing.at.x}px"
        style:top="{typing.at.y}px"
        style:color
        style:font-size="{12 + size * 3}px"
        bind:value={typing.text}
        onkeydown={(e) => e.key === "Enter" && commitText()}
        onblur={commitText}
        placeholder="Yaz, Enter"
      />
    {/if}
    {#if !ops.length && !typing}<p class="hint">Çiz, anlat · <b>Ctrl+C</b> ile kopyala, Discord'da <b>Ctrl+V</b></p>{/if}
    {#if toast}<div class="toast">{toast}</div>{/if}

    <div class="bar" role="toolbar" aria-label="Çizim araçları">
      {#each TOOLS as t (t.id)}
        <button class:on={tool === t.id} title="{t.label} ({t.key})" onclick={() => (tool = t.id)}>
          {#if t.icon === "arrowx"}<svg viewBox="0 0 24 24"><path d="M5 19 19 5M10 5h9v9" /></svg>
          {:else if t.icon === "rectx"}<svg viewBox="0 0 24 24"><rect x="4" y="6" width="16" height="12" rx="1.5" /></svg>
          {:else if t.icon === "ellx"}<svg viewBox="0 0 24 24"><ellipse cx="12" cy="12" rx="8.5" ry="6.5" /></svg>
          {:else if t.icon === "erasex"}<svg viewBox="0 0 24 24"><path d="m7 21-4-4 10-10 7 7-7 7H7Zm6 0h8M8.5 11.5l5 5" /></svg>
          {:else}<Icon name={t.icon as IconName} size={17} />{/if}
        </button>
      {/each}
      <i class="sep"></i>
      {#each COLORS as c, i (c)}
        <button class="dot" class:on={color === c} style:--c={c} title="Renk ({i + 1})" aria-label="Renk {i + 1}" onclick={() => ((color = c), tool === "eraser" && (tool = "pen"))}></button>
      {/each}
      <i class="sep"></i>
      {#each SIZES as s (s)}
        <button class="sz" class:on={size === s} title="Kalınlık" aria-label="Kalınlık {s}" onclick={() => (size = s)}><span style:width="{s + 2}px" style:height="{s + 2}px"></span></button>
      {/each}
      <i class="sep"></i>
      {#each BGS as b (b.c)}
        <button class="bgs" class:on={BG === b.c} style:--c={b.c} title="Arka plan: {b.label}" aria-label="Arka plan: {b.label}" onclick={() => setBg(b.c)}></button>
      {/each}
      <i class="sep"></i>
      <button title="Geri al (Ctrl+Z)" disabled={!ops.length} onclick={undo}><Icon name="undo" size={17} /></button>
      <button title="Temizle (Delete)" disabled={!ops.length} onclick={clear}><Icon name="trash" size={17} /></button>
      <button class="cp" title="Panoya kopyala (Ctrl+C)" onclick={copy}><Icon name="copy" size={16} />Kopyala</button>
    </div>
  </div>
</div>

<style>
  :global(html[data-view="cizim"]), :global(html[data-view="cizim"] body) { background: #0f1114; overflow: hidden; }
  .board { position: fixed; inset: 0; display: grid; grid-template-rows: 38px 1fr; background: #0f1114; border: 1px solid rgba(255, 255, 255, 0.08); }
  .board.embedded { position: relative; inset: auto; height: 100%; grid-template-rows: 1fr; border-radius: 14px; overflow: hidden; outline: none; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 0 6px 0 10px; user-select: none; }
  .brand img { height: 24px; display: block; pointer-events: none; }
  .wc { display: flex; gap: 2px; }
  .wc button { width: 30px; height: 26px; border: 0; border-radius: 6px; background: transparent; color: #a9adb5; display: grid; place-items: center; }
  .wc button:hover { background: rgba(255, 255, 255, 0.08); color: #fff; }
  .wc .cl:hover { background: #e5484d; color: #fff; }
  .stage { position: relative; overflow: hidden; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; cursor: crosshair; touch-action: none; }
  canvas.txt { cursor: text; }
  .ti { position: absolute; min-width: 140px; border: 1px dashed rgba(255, 255, 255, 0.35); background: rgba(0, 0, 0, 0.25); font-weight: 700; font-family: Inter, system-ui, sans-serif; padding: 0 4px; outline: none; line-height: 1.1; }
  .hint { position: absolute; left: 50%; top: 42%; translate: -50% -50%; margin: 0; color: rgba(255, 255, 255, 0.2); font-size: 15px; pointer-events: none; }
  .hint b { color: rgba(255, 255, 255, 0.32); font-weight: 600; }
  .light .hint { color: #c6c9ce; }
  .light .ti { background: rgba(255, 255, 255, 0.9); border-color: rgba(0, 0, 0, 0.35); }
  .light .hint b { color: #a7acb3; }
  .bgs { width: 26px; min-width: 26px !important; }
  .bgs::after { content: ""; width: 16px; height: 16px; border-radius: 4px; background: var(--c); box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.3); }
  .bgs.on::after { box-shadow: 0 0 0 2px #16181c, 0 0 0 4px #e3c270; }
  .bgs.on { background: transparent !important; }
  .toast { position: absolute; left: 50%; top: 14px; translate: -50% 0; background: #16181c; color: #fff; border: 1px solid rgba(227, 194, 112, 0.5); padding: 7px 14px; border-radius: 999px; font-size: 13px; font-weight: 600; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35); pointer-events: none; }
  .bar { position: absolute; left: 12px; right: 12px; bottom: 14px; width: fit-content; margin: 0 auto; display: flex; flex-wrap: wrap; justify-content: center; align-items: center; gap: 3px; padding: 6px; border-radius: 14px; background: rgba(22, 24, 28, 0.94); border: 1px solid rgba(255, 255, 255, 0.1); box-shadow: 0 12px 30px rgba(0, 0, 0, 0.35); }
  .bar button { flex: none; height: 32px; min-width: 32px; border: 0; border-radius: 9px; background: transparent; color: #c9ccd2; display: grid; place-items: center; }
  .bar button:hover:not(:disabled) { background: rgba(255, 255, 255, 0.08); color: #fff; }
  .bar button.on { background: rgba(227, 194, 112, 0.18); color: #e3c270; }
  .bar button:disabled { opacity: 0.35; }
  .bar svg { width: 17px; height: 17px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .sep { width: 1px; height: 20px; background: rgba(255, 255, 255, 0.12); margin: 0 4px; flex: none; }
  .dot { width: 26px; min-width: 26px !important; }
  .dot::after { content: ""; width: 16px; height: 16px; border-radius: 999px; background: var(--c); box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.25); }
  .dot.on::after { box-shadow: 0 0 0 2px #16181c, 0 0 0 4px var(--c); }
  .dot.on { background: transparent !important; }
  .sz span { border-radius: 999px; background: currentColor; display: block; }
  .cp { display: flex !important; gap: 6px; padding: 0 12px; background: #e3c270 !important; color: #1b1608 !important; font-weight: 700; font-size: 13px; }
</style>
