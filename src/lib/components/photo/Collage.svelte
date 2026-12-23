<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kolaj: şablon seç, fotoğrafları kutulara sürükle bırak (ya da kutuya tıkla), kutunun içinde kaydır
  // ve tekerlekle yakınlaştır, kutular arasında sürükleyerek yer değiştir; sonunda tek resim olarak kaydet.
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import { notify } from "../../toast.svelte";
  import { canvas } from "../../photo/pipeline";
  import { cellRect, RATIOS, TEMPLATES, type Template } from "../../photo/collage";
  import { copyImage, encode, loadImage, pickImages, saveAs, sizeText, stem, type Format } from "../../photo/io";

  interface Photo {
    bmp: ImageBitmap;
    name: string;
    zoom: number;
    ox: number;
    oy: number;
  }

  let { onedit }: { onedit?: (b: ImageBitmap, name: string) => void } = $props();

  const COLORS = ["#ffffff", "#000000", "#1b1d21", "#e3c270", "#f4e9d8", "#e06a6a", "#35a0a2", "#4a8cff", "#b57cff", "#ff8fc8"];
  const LONGS = [1080, 2160, 3240];

  let count = $state(4);
  let tpl = $state<Template>(TEMPLATES.find((t) => t.n === 4)!);
  let ratio = $state(RATIOS[0]);
  let slots = $state.raw<(Photo | null)[]>(Array(4).fill(null));
  let tray = $state.raw<Photo[]>([]);
  let gap = $state(3);
  let radius = $state(4);
  let bg = $state("#ffffff");
  let bgMode = $state<"color" | "blur" | "photo">("color");
  let bgPhoto = $state.raw<ImageBitmap | null>(null);
  let bgSoft = $state(false);
  let long = $state(2160);
  let fmt = $state<Format>("jpg");
  let active = $state(-1);
  let hover = $state(-1);
  let dropTo = $state(-1);
  let busy = $state(false);

  let cv = $state<HTMLCanvasElement>();
  let sw = $state(0);
  let sh = $state(0);
  let view = $state({ w: 0, h: 0 });
  let raf = 0;

  const filled = $derived(slots.filter(Boolean).length);

  function setTemplate(t: Template) {
    const photos = [...slots.filter((p): p is Photo => !!p), ...tray];
    tpl = t;
    count = t.n;
    slots = Array.from({ length: t.n }, (_, i) => photos[i] ?? null);
    tray = photos.slice(t.n);
    active = -1;
  }

  async function load(paths: string[]): Promise<Photo[]> {
    const out: Photo[] = [];
    for (const p of paths) {
      try {
        out.push({ bmp: await loadImage(p), name: stem(p), zoom: 1, ox: 0, oy: 0 });
      } catch (e) {
        notify(`${stem(p)} açılamadı: ${e}`, "info");
      }
    }
    return out;
  }

  /** Fotoğrafları `at` kutusundan başlayarak boş kutulara yerleştirir; sığmazsa daha büyük şablona geçer. */
  function place(photos: Photo[], at = -1) {
    if (!photos.length) return;
    const empty = slots.filter((s) => !s).length + (at >= 0 && slots[at] ? 1 : 0);
    if (photos.length > empty && filled + photos.length <= 9 && at < 0) {
      const need = filled + photos.length;
      const t = TEMPLATES.find((x) => x.n === need);
      if (t && t.n !== tpl.n) {
        setTemplate(t);
        notify(`${need} fotoğraf için ${need}'li şablona geçildi.`, "info");
      }
    }
    const next = [...slots];
    const rest = [...photos];
    if (at >= 0) next[at] = rest.shift()!;
    for (let i = 0; i < next.length && rest.length; i++) if (!next[i]) next[i] = rest.shift()!;
    slots = next;
    if (rest.length) {
      tray = [...tray, ...rest];
      notify(`${rest.length} fotoğraf kutulara sığmadı; aşağıda bekliyor.`, "info");
    }
  }

  async function addPhotos(at = -1) {
    const paths = await pickImages(true);
    if (!paths.length) return;
    busy = true;
    place(await load(paths), at);
    busy = false;
  }

  /** Pencereye dosya bırakıldı: bırakılan yerdeki kutudan başla. */
  export async function drop(paths: string[], clientX: number, clientY: number) {
    busy = true;
    const at = cellAt(clientX, clientY);
    place(await load(paths), at);
    busy = false;
    dropTo = -1;
  }
  export function dragOver(clientX: number, clientY: number) {
    dropTo = cellAt(clientX, clientY);
  }
  export function dragLeave() {
    dropTo = -1;
  }

  /** Panodan yapıştırılan resim: seçili boş kutuya, yoksa ilk boş kutuya; hepsi doluysa seçili kutuyu değiştirir. */
  export function paste(b: ImageBitmap) {
    const p: Photo = { bmp: b, name: "yapıştırılan", zoom: 1, ox: 0, oy: 0 };
    let i = active >= 0 && !slots[active] ? active : slots.findIndex((s) => !s);
    if (i < 0) i = active;
    if (i < 0) {
      tray = [...tray, p];
      return notify("Kutular dolu; yapıştırılan resim aşağıda bekliyor. Bir kutu seçip tıkla.", "info");
    }
    const next = [...slots];
    const old = next[i];
    next[i] = p;
    slots = next;
    if (old) tray = [...tray, old];
    active = i;
    const n = slots.findIndex((s) => !s);
    notify(n >= 0 ? "Yapıştırıldı · sıradaki boş kutu için yine Ctrl+V" : "Yapıştırıldı", "check");
  }

  async function pickBg() {
    if (bgPhoto && bgMode !== "photo") {
      bgMode = "photo";
      return;
    }
    const [p] = await pickImages(false);
    if (!p) return;
    try {
      bgPhoto = await loadImage(p);
      bgMode = "photo";
      if (gap < 4) gap = 6;
    } catch (e) {
      notify(`Açılamadı: ${e}`, "info");
    }
  }

  function remove(i: number) {
    const next = [...slots];
    next[i] = null;
    slots = next;
    active = -1;
  }
  function fromTray(k: number) {
    const i = active >= 0 ? active : slots.findIndex((s) => !s);
    if (i < 0) return notify("Önce bir kutu seç ya da boşalt.", "info");
    const p = tray[k];
    const next = [...slots];
    const old = next[i];
    next[i] = p;
    slots = next;
    tray = tray.filter((_, j) => j !== k).concat(old ? [old] : []);
  }
  function shuffle() {
    const photos = slots.filter((p): p is Photo => !!p);
    for (let i = photos.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [photos[i], photos[j]] = [photos[j], photos[i]];
    }
    let k = 0;
    slots = slots.map((s) => (s ? photos[k++] : null));
  }

  // ——— Çizim ———
  function size(longSide: number) {
    const r = ratio.w / ratio.h;
    return r >= 1 ? { W: longSide, H: Math.round(longSide / r) } : { W: Math.round(longSide * r), H: longSide };
  }

  function render(W: number, H: number, preview: boolean) {
    const c = canvas(W, H);
    const ctx = c.getContext("2d")!;
    ctx.imageSmoothingQuality = "high";
    const short = Math.min(W, H);
    const g = (gap * short) / 200;
    const r = (radius * short) / 400;
    const first = slots.find(Boolean);
    const bgImg = bgMode === "photo" ? bgPhoto : bgMode === "blur" ? first?.bmp : null;
    if (bgImg) {
      const soft = bgMode === "blur" || bgSoft;
      if (soft) ctx.filter = `blur(${short * 0.04}px) brightness(0.8)`;
      const m = soft ? short * 0.1 : 0;
      cover(ctx, bgImg, { x: -m, y: -m, w: W + m * 2, h: H + m * 2 }, 1, 0, 0);
      ctx.filter = "none";
    } else {
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, W, H);
    }
    tpl.cells.forEach((cell, i) => {
      const rc = cellRect(cell, W, H, g);
      const p = slots[i];
      ctx.save();
      ctx.beginPath();
      ctx.roundRect(rc.x, rc.y, rc.w, rc.h, r);
      ctx.clip();
      if (p) cover(ctx, p.bmp, rc, p.zoom, p.ox, p.oy);
      else if (preview) {
        ctx.fillStyle = "rgba(128,128,128,0.18)";
        ctx.fillRect(rc.x, rc.y, rc.w, rc.h);
      }
      ctx.restore();
      if (preview) {
        const dpr = devicePixelRatio || 1;
        if (!p) {
          ctx.save();
          ctx.strokeStyle = "rgba(227,194,112,0.6)";
          ctx.setLineDash([6 * dpr, 5 * dpr]);
          ctx.lineWidth = 1.5 * dpr;
          ctx.beginPath();
          ctx.roundRect(rc.x + dpr, rc.y + dpr, rc.w - 2 * dpr, rc.h - 2 * dpr, r);
          ctx.stroke();
          ctx.fillStyle = "rgba(227,194,112,0.9)";
          ctx.font = `600 ${Math.max(11, Math.min(15, rc.w / 9)) * dpr}px system-ui, sans-serif`;
          ctx.textAlign = "center";
          ctx.textBaseline = "middle";
          ctx.fillText("+ Fotoğraf", rc.x + rc.w / 2, rc.y + rc.h / 2);
          ctx.restore();
        }
        if (i === dropTo || i === active || (i === hover && !p)) {
          ctx.save();
          ctx.strokeStyle = i === dropTo ? "#35a0a2" : "#e3c270";
          ctx.lineWidth = 3 * dpr;
          ctx.beginPath();
          ctx.roundRect(rc.x + 1.5 * dpr, rc.y + 1.5 * dpr, rc.w - 3 * dpr, rc.h - 3 * dpr, r);
          ctx.stroke();
          ctx.restore();
        }
      }
    });
    return c;
  }

  function cover(ctx: CanvasRenderingContext2D, b: ImageBitmap, rc: { x: number; y: number; w: number; h: number }, zoom: number, ox: number, oy: number) {
    const k = Math.max(rc.w / b.width, rc.h / b.height) * zoom;
    const dw = b.width * k;
    const dh = b.height * k;
    const x = rc.x + (rc.w - dw) / 2 + (ox * (dw - rc.w)) / 2;
    const y = rc.y + (rc.h - dh) / 2 + (oy * (dh - rc.h)) / 2;
    ctx.drawImage(b, x, y, dw, dh);
  }

  function draw() {
    raf = 0;
    if (!cv || sw < 50 || sh < 50) return;
    const r = ratio.w / ratio.h;
    let w = sw - 24;
    let h = w / r;
    if (h > sh - 24) {
      h = sh - 24;
      w = h * r;
    }
    view = { w, h };
    const dpr = devicePixelRatio || 1;
    const img = render(Math.round(w * dpr), Math.round(h * dpr), true);
    cv.width = img.width;
    cv.height = img.height;
    cv.style.width = `${w}px`;
    cv.style.height = `${h}px`;
    cv.getContext("2d")!.drawImage(img, 0, 0);
  }

  $effect(() => {
    void [tpl, ratio, slots, gap, radius, bg, bgMode, bgPhoto, bgSoft, active, hover, dropTo, sw, sh];
    if (!raf) raf = requestAnimationFrame(draw);
  });

  // ——— Fare ———
  function cellAt(clientX: number, clientY: number) {
    if (!cv) return -1;
    const b = cv.getBoundingClientRect();
    const x = clientX - b.left;
    const y = clientY - b.top;
    const g = (gap * Math.min(view.w, view.h)) / 200;
    return tpl.cells.findIndex((c) => {
      const r = cellRect(c, view.w, view.h, g);
      return x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
    });
  }

  let drag: { i: number; x: number; y: number; ox: number; oy: number; moved: boolean; out: boolean } | null = null;

  function down(e: PointerEvent) {
    const i = cellAt(e.clientX, e.clientY);
    if (i < 0) {
      active = -1;
      return;
    }
    const p = slots[i];
    if (!p) {
      // Boş kutu: seç; Ctrl+V ile yapıştır ya da üstteki düğmeyle fotoğraf seç. Seçiliyse ikinci tıklama dosya seçtirir.
      if (active === i) void addPhotos(i);
      else active = i;
      return;
    }
    cv!.setPointerCapture(e.pointerId);
    active = i;
    drag = { i, x: e.clientX, y: e.clientY, ox: p.ox, oy: p.oy, moved: false, out: false };
  }

  function movePtr(e: PointerEvent) {
    if (!drag) {
      hover = cellAt(e.clientX, e.clientY);
      return;
    }
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (Math.hypot(dx, dy) > 4) drag.moved = true;
    const over = cellAt(e.clientX, e.clientY);
    if (over !== drag.i && over >= 0) {
      drag.out = true;
      dropTo = over;
      return;
    }
    dropTo = -1;
    if (drag.out) return;
    const p = slots[drag.i]!;
    const g = (gap * Math.min(view.w, view.h)) / 200;
    const rc = cellRect(tpl.cells[drag.i], view.w, view.h, g);
    const k = Math.max(rc.w / p.bmp.width, rc.h / p.bmp.height) * p.zoom;
    const spanX = (p.bmp.width * k - rc.w) / 2;
    const spanY = (p.bmp.height * k - rc.h) / 2;
    p.ox = spanX > 0.5 ? Math.max(-1, Math.min(1, drag.ox + dx / spanX)) : 0;
    p.oy = spanY > 0.5 ? Math.max(-1, Math.min(1, drag.oy + dy / spanY)) : 0;
    slots = [...slots];
  }

  function up() {
    if (!drag) return;
    if (dropTo >= 0 && dropTo !== drag.i) {
      const next = [...slots];
      [next[drag.i], next[dropTo]] = [next[dropTo], next[drag.i]];
      slots = next;
      active = dropTo;
    }
    dropTo = -1;
    drag = null;
  }

  function wheel(e: WheelEvent) {
    const i = cellAt(e.clientX, e.clientY);
    const p = slots[i];
    if (!p) return;
    e.preventDefault();
    p.zoom = Math.max(1, Math.min(5, p.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
    active = i;
    slots = [...slots];
  }

  // ——— Kaydetme ———
  function full() {
    const { W, H } = size(long);
    return render(W, H, false);
  }
  async function save() {
    if (!filled) return notify("Önce kutulara fotoğraf ekle.", "info");
    busy = true;
    try {
      const out = full();
      const { blob } = await encode(out, fmt, 0.92);
      const p = await saveAs(blob, `kolaj-${new Date().toISOString().slice(0, 10)}.${fmt}`, fmt);
      if (p) notify(`Kolaj kaydedildi · ${out.width}×${out.height} · ${sizeText(blob.size)}${filled < tpl.n ? ` · ${tpl.n - filled} kutu boş kaldı` : ""}`, "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = false;
    }
  }
  async function copy() {
    if (!filled) return;
    try {
      await copyImage(full());
      notify("Kolaj panoya kopyalandı · Discord'da Ctrl+V", "copy");
    } catch (e) {
      notify(`Kopyalanamadı: ${e}`, "info");
    }
  }
  async function edit() {
    if (!filled) return;
    onedit?.(await createImageBitmap(full()), `kolaj-${new Date().toISOString().slice(0, 10)}`);
  }

  /** Kolajın dışına (çubuk ve bekleyen fotoğraflar hariç) tıklayınca ya da Esc'ye basınca seçim kalkar. */
  function outside(e: PointerEvent) {
    const t = e.target as HTMLElement | null;
    if (active < 0 || !t || t === cv || t.closest(".cellbar, .tray")) return;
    active = -1;
  }
  function esc(e: KeyboardEvent) {
    if (e.key === "Escape" && active >= 0) active = -1;
  }

  function thumbCells(t: Template) {
    return t.cells.map(([x, y, w, h]) => ({ x: x * 40 + 1, y: y * 40 + 1, w: w * 40 - 2, h: h * 40 - 2 }));
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={esc} />

<div class="col">
  <div class="top">
    <div class="acts">
      <button class="btn sm" onclick={() => addPhotos()} disabled={busy}><Icon name="plus" size={13} />Fotoğraf ekle</button>
      <button class="btn ghost sm" onclick={shuffle} disabled={filled < 2}><Icon name="shuffle" size={13} />Karıştır</button>
      <button class="btn ghost sm" onclick={() => ((slots = slots.map(() => null)), (tray = []), (active = -1))} disabled={!filled && !tray.length}><Icon name="x" size={13} />Boşalt</button>
    </div>
    <div class="acts">
      <button class="btn ghost sm" onclick={edit} disabled={!filled}><Icon name="edit" size={13} />Düzenleyicide aç</button>
      <button class="btn ghost sm" onclick={copy} disabled={!filled}><Icon name="copy" size={13} />Kopyala</button>
      <button class="btn sm" onclick={save} disabled={busy || !filled}><Icon name="download" size={13} />Kaydet</button>
    </div>
  </div>
  <div class="body">
    <aside class="side">
      <h4>Fotoğraf sayısı</h4>
      <div class="chips">
        {#each [2, 3, 4, 5, 6, 7, 8, 9] as n (n)}
          <button class="chip-b" class:on={count === n} onclick={() => setTemplate(TEMPLATES.find((t) => t.n === n)!)}>{n}</button>
        {/each}
      </div>
      <h4>Şablon</h4>
      <div class="tgrid">
        {#each TEMPLATES.filter((t) => t.n === count) as t (t.id)}
          <button class:on={tpl.id === t.id} onclick={() => setTemplate(t)} aria-label="Şablon">
            <svg viewBox="0 0 42 42" width="100%">
              {#each thumbCells(t) as c, i (i)}<rect x={c.x} y={c.y} width={c.w} height={c.h} rx="1.5" />{/each}
            </svg>
          </button>
        {/each}
      </div>
      <h4>Boyut</h4>
      <div class="chips">
        {#each RATIOS as r (r.id)}
          <button class="chip-b" class:on={ratio.id === r.id} onclick={() => (ratio = r)}>{r.label}</button>
        {/each}
      </div>
      <label class="sl"><span>Boşluk <b>{gap}</b></span><input type="range" min="0" max="10" step="0.5" bind:value={gap} /></label>
      <label class="sl"><span>Köşe yumuşaklığı <b>{radius}</b></span><input type="range" min="0" max="20" bind:value={radius} /></label>
      <h4>Arka plan</h4>
      <div class="sw">
        {#each COLORS as c (c)}<button style:background={c} class:on={bgMode === "color" && bg === c} aria-label={c} onclick={() => ((bg = c), (bgMode = "color"))}></button>{/each}
        <input type="color" bind:value={bg} oninput={() => (bgMode = "color")} aria-label="Özel renk" />
      </div>
      <div class="chips">
        <button class="chip-b" class:on={bgMode === "blur"} onclick={() => (bgMode = bgMode === "blur" ? "color" : "blur")}>Bulanık (ilk fotoğraf)</button>
        <button class="chip-b" class:on={bgMode === "photo"} onclick={pickBg}><Icon name="image" size={13} />{bgPhoto ? "Arka plan fotoğrafı" : "Fotoğraf seç"}</button>
      </div>
      {#if bgMode === "photo" && bgPhoto}
        <div class="row">
          <label class="tg"><input type="checkbox" bind:checked={bgSoft} />Bulanıklaştır</label>
          <button class="chip-b" onclick={pickBg}>Değiştir</button>
          <button class="chip-b" onclick={() => ((bgPhoto = null), (bgMode = "color"))}>Kaldır</button>
        </div>
      {/if}
      {#if bgMode !== "color" && gap < 2}<p class="hint">Arka planın görünmesi için Boşluk'u artır.</p>{/if}
      <h4>Kaydet</h4>
      <div class="chips">
        {#each LONGS as l (l)}<button class="chip-b" class:on={long === l} onclick={() => (long = l)}>{l} px</button>{/each}
      </div>
      <div class="chips">
        {#each ["jpg", "png", "webp"] as f (f)}<button class="chip-b" class:on={fmt === f} onclick={() => (fmt = f as Format)}>{f.toUpperCase()}</button>{/each}
      </div>
      <p class="hint">Çıktı: {size(long).W}×{size(long).H}</p>
    </aside>
    <div class="stage" bind:clientWidth={sw} bind:clientHeight={sh}>
      <canvas bind:this={cv} onpointerdown={down} onpointermove={movePtr} onpointerup={up} onpointercancel={up} onpointerleave={() => (hover = -1)} onwheel={wheel}></canvas>
      {#if active >= 0 && !slots[active]}
        <div class="cellbar">
          <span>Boş kutu seçili · <b>Ctrl+V</b> ile yapıştır</span>
          <button class="txt" onclick={() => addPhotos(active)}>Fotoğraf seç</button>
        </div>
      {:else if active >= 0 && slots[active]}
        <div class="cellbar">
          <span>{slots[active]?.name}</span>
          <button onclick={() => addPhotos(active)} title="Değiştir"><Icon name="refresh" size={14} /></button>
          <button onclick={() => remove(active)} title="Kutudan çıkar"><Icon name="x" size={14} /></button>
        </div>
      {/if}
    </div>
  </div>
  {#if tray.length}
    <div class="tray">
      <span class="sub small">Kutulara sığmayanlar (tıkla: seçili ya da ilk boş kutuya koy)</span>
      <div class="trow">
        {#each tray as p, k (k)}
          <button onclick={() => fromTray(k)} title={p.name}><canvas use:thumb={p.bmp}></canvas></button>
        {/each}
      </div>
    </div>
  {/if}
  <p class="hint">
    Fotoğrafları pencereye sürükleyip istediğin kutunun üstüne bırak ya da boş kutuya tıklayıp <b>Ctrl+V</b> ile ekran
    görüntüsünü yapıştır (kutu seçili değilse ilk boş kutuya girer).<Bilgi>Kutunun içinde sürükleyerek
    kaydır, fare tekerleğiyle yakınlaştır; bir fotoğrafı başka kutuya sürüklersen yer değiştirirler.</Bilgi></p>
</div>

<script module lang="ts">
  export function thumb(node: HTMLCanvasElement, b: ImageBitmap) {
    const s = 64 / Math.max(b.width, b.height);
    node.width = Math.round(b.width * s);
    node.height = Math.round(b.height * s);
    node.getContext("2d")!.drawImage(b, 0, 0, node.width, node.height);
  }
</script>

<style>
  .col { display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .acts { display: flex; gap: 6px; flex-wrap: wrap; }
  .body { display: grid; grid-template-columns: 290px minmax(0, 1fr); gap: 10px; height: calc(100vh - 250px); min-height: 500px; }
  .side { overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 14px; border-radius: 14px; border: 1px solid var(--line); background: rgba(34, 37, 42, 0.72); }
  h4 { margin: 4px 0 0; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold); font-weight: 600; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip-b { padding: 6px 10px; border-radius: 9px; border: 1px solid var(--line-2); background: transparent; color: var(--text); font-size: 12.5px; cursor: pointer; }
  .chip-b.on { border-color: var(--gold); color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .tgrid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; }
  .tgrid button { padding: 5px; border-radius: 9px; border: 1px solid var(--line); background: transparent; cursor: pointer; }
  .tgrid button.on { border-color: var(--gold); background: rgba(227, 194, 112, 0.1); }
  .tgrid rect { fill: rgba(255, 255, 255, 0.18); }
  .tgrid button.on rect { fill: rgba(227, 194, 112, 0.7); }
  .sl { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .sl span { display: flex; justify-content: space-between; color: var(--muted); }
  .sl b { color: var(--text); }
  .sl input { width: 100%; accent-color: var(--gold); }
  .sw { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .sw button { width: 24px; height: 24px; border-radius: 50%; border: 2px solid rgba(255, 255, 255, 0.15); cursor: pointer; padding: 0; }
  .sw button.on { border-color: var(--gold); box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.35); }
  .sw input[type="color"] { width: 28px; height: 26px; padding: 0; border: 0; background: transparent; cursor: pointer; }
  .row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chip-b { display: inline-flex; align-items: center; gap: 5px; }
  .tg { display: flex; align-items: center; gap: 6px; font-size: 13px; cursor: pointer; }
  .hint { margin: 0; font-size: 12.5px; color: var(--muted); line-height: 1.5; }
  .stage { position: relative; min-width: 0; min-height: 0; display: grid; place-items: center; border-radius: 14px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.25); overflow: hidden; }
  canvas { display: block; touch-action: none; cursor: grab; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); }
  .cellbar { position: absolute; top: 10px; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 4px; padding: 4px 4px 4px 12px; border-radius: 999px; background: rgba(20, 22, 26, 0.92); border: 1px solid var(--line-2); font-size: 12.5px; max-width: 80%; }
  .cellbar span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cellbar button { width: 28px; height: 28px; border-radius: 50%; border: 0; background: transparent; color: var(--text); display: grid; place-items: center; cursor: pointer; }
  .cellbar button.txt { width: auto; padding: 0 12px; border-radius: 999px; background: rgba(227, 194, 112, 0.16); color: var(--gold); font-weight: 600; }
  .cellbar button:hover { background: rgba(255, 255, 255, 0.08); }
  .tray { display: flex; flex-direction: column; gap: 6px; }
  .trow { display: flex; gap: 6px; flex-wrap: wrap; }
  .trow button { padding: 3px; border-radius: 8px; border: 1px solid var(--line); background: transparent; cursor: pointer; }
  .trow canvas { display: block; max-height: 64px; box-shadow: none; cursor: pointer; }
</style>
