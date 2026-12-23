<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Dönüştürücü: dosyaları sürükle ya da seç, biçimi seç, Dönüştür. FFmpeg arka planda, sırayla çalışır.
  // Çıktı kaynağın yanına yazılır; mümkünse yeniden kodlamadan (kalite kaybı olmadan) yalnız kap değişir.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { takeHandoff } from "../handoff";
  import { api, inTauri } from "../api";
  import { on } from "../bus";
  import Neler from "../components/Neler.svelte";
  import Icon from "../Icon.svelte";
  import { notify } from "../toast.svelte";
  import type { ConvJob, ConvProbe } from "../types";

  type Row = ConvProbe & { target: string };
  type Quality = "high" | "medium" | "small";

  const GROUPS: { kind: "video" | "audio" | "image"; label: string; list: string[] }[] = [
    { kind: "video", label: "Video", list: ["mp4", "mkv", "webm", "mov", "avi", "gif"] },
    { kind: "audio", label: "Ses", list: ["mp3", "m4a", "wav", "flac", "ogg", "opus"] },
    { kind: "image", label: "Görsel", list: ["png", "jpg", "webp", "bmp", "ico", "tiff"] },
  ];
  const HINT: Record<string, string> = {
    mp4: "Her yerde açılır", mkv: "Çok sesli/altyazılı", webm: "Web için, küçük", mov: "Apple", avi: "Eski cihazlar",
    gif: "Hareketli resim", mp3: "Her yerde çalar", m4a: "Küçük, kaliteli", wav: "Sıkıştırmasız", flac: "Kayıpsız",
    ogg: "Açık biçim", opus: "En küçük", png: "Kayıpsız", jpg: "Fotoğraf", webp: "Küçük", bmp: "Ham",
    ico: "Simge (256 px)", tiff: "Baskı",
  };
  const QUALITY: { id: Quality; label: string }[] = [
    { id: "high", label: "Yüksek" },
    { id: "medium", label: "Dengeli" },
    { id: "small", label: "Küçük dosya" },
  ];
  const HEIGHTS = [0, 1080, 720, 480];

  let rows = $state<Row[]>([]);
  let jobs = $state<ConvJob[]>([]);
  let quality = $state<Quality>("medium");
  let height = $state(0);
  let over = $state(false);
  let reading = $state(false);

  const kinds = $derived(new Set(rows.map((r) => r.kind)));
  const hasVideo = $derived(rows.some((r) => r.kind === "video" && r.target !== "gif" && !GROUPS[1].list.includes(r.target)));
  const active = $derived(jobs.filter((j) => j.status === "queued" || j.status === "running").length);
  const finished = $derived(jobs.length - active);

  function ext(name: string) {
    return name.split(".").pop()?.toLowerCase() ?? "";
  }

  function defaultTarget(p: ConvProbe) {
    const e = ext(p.name);
    const first = p.kind === "video" ? "mp4" : p.kind === "audio" ? "mp3" : "png";
    const second = p.kind === "video" ? "mp3" : p.kind === "audio" ? "m4a" : "jpg";
    return e === first ? second : first;
  }

  async function add(paths: string[], hedef?: string) {
    const fresh = paths.filter((p) => !rows.some((r) => r.path === p));
    if (!fresh.length) return;
    reading = true;
    try {
      const probes = await api.convert.probe(fresh);
      const bad = probes.filter((p) => p.kind === "unknown").length + (fresh.length - probes.length);
      rows = [...rows, ...probes.filter((p) => p.kind !== "unknown").map((p) => ({ ...p, target: hedef && p.targets.includes(hedef) ? hedef : defaultTarget(p) }))];
      if (bad) notify(`${bad} dosya okunamadı ya da desteklenmiyor.`, "info");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      reading = false;
    }
  }

  async function pick() {
    const paths = await api.convert.pick();
    if (paths.length) await add(paths);
  }

  function setAll(t: string) {
    rows = rows.map((r) => (r.targets.includes(t) ? { ...r, target: t } : r));
  }

  async function start() {
    if (!rows.length) return;
    const items = rows.map((r) => ({ path: r.path, target: r.target, quality, height: r.kind === "video" ? height : 0 }));
    try {
      await api.convert.start(items);
      rows = [];
    } catch (e) {
      notify(String(e), "info");
    }
  }

  function size(b: number) {
    if (!b) return "";
    if (b >= 1e9) return `${(b / 1e9).toFixed(1).replace(".", ",")} GB`;
    if (b >= 1e6) return `${(b / 1e6).toFixed(1).replace(".", ",")} MB`;
    return `${Math.max(1, Math.round(b / 1e3))} KB`;
  }

  function dur(s: number) {
    if (!s) return "";
    const m = Math.floor(s / 60);
    const h = Math.floor(m / 60);
    const ss = String(Math.round(s % 60)).padStart(2, "0");
    return h ? `${h}:${String(m % 60).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
  }

  function info(r: Row) {
    return [r.kind === "audio" ? "" : r.width ? `${r.width}×${r.height}` : "", dur(r.duration), size(r.size)].filter(Boolean).join(" · ");
  }

  function folder(p: string) {
    const i = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
    return i > 0 ? p.slice(0, i) : p;
  }

  onMount(() => {
    const h = takeHandoff("convert");
    if (h?.path) void add(h.paths ?? [h.path], h.target);
    void api.convert.list().then((l) => (jobs = l));
    const offs: (() => void)[] = [];
    void on<ConvJob[]>("convert-progress", (l) => (jobs = l)).then((u) => offs.push(u));
    if (inTauri) {
      void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent((e) => {
            const t = e.payload.type;
            if (t === "enter" || t === "over") over = true;
            else if (t === "leave") over = false;
            else if (t === "drop") {
              over = false;
              void add(e.payload.paths);
            }
          })
          .then((u) => offs.push(u)),
      );
    }
    return () => offs.forEach((u) => u());
  });
</script>

<div class="conv">
  <section class="panel drop" class:over class:has={rows.length > 0}>
    <span class="mark"><Icon name="convert" size={28} /></span>
    <div class="tx">
      <b class="title">{reading ? "Dosyalar okunuyor…" : over ? "Bırak, ekleyelim" : "Dosyaları buraya sürükle"}</b>
      <span class="sub">Video, ses ya da görsel; birden çok dosya olabilir. MP4→MP3, MKV→MP4, video→GIF, PNG→WEBP…</span>
    </div>
    <button class="btn" onclick={pick} disabled={reading}><Icon name="folder" size={15} />Dosya seç</button>
  </section>

  {#if !rows.length && !jobs.length}
    <Neler
      liste={[
        { ikon: "film", renk: "#a889e8", ad: "Video", yazi: "MP4, MKV, WEBM, MOV, AVI; kısa klibi GIF yap ya da yalnız sesini al." },
        { ikon: "headphones", renk: "#4fb6b0", ad: "Ses", yazi: "MP3, M4A, WAV, FLAC, OGG, OPUS arasında çevir." },
        { ikon: "image", renk: "#e3c270", ad: "Görsel", yazi: "PNG, JPG, WEBP, BMP, TIFF; resimden ICO simge çıkar." },
      ]}
    />
  {/if}

  {#if rows.length}
    <section class="panel">
      <div class="head">
        <h3 class="h2">Hazırlanan dosyalar <span class="sub small">{rows.length}</span></h3>
        <button class="btn ghost sm" onclick={() => (rows = [])}><Icon name="x" size={13} />Listeyi boşalt</button>
      </div>

      <div class="all">
        <span class="sub small lbl">Hepsini çevir:</span>
        {#each GROUPS as g (g.kind)}
          {#if g.kind === "image" ? kinds.has("image") : g.kind === "video" ? kinds.has("video") : kinds.has("audio") || kinds.has("video")}
            <div class="grp">
              <span class="sub small">{g.label}</span>
              {#each g.list as t (t)}
                <button class="fmt" class:on={rows.every((r) => !r.targets.includes(t) || r.target === t) && rows.some((r) => r.target === t)} title={HINT[t]} onclick={() => setAll(t)}>{t.toUpperCase()}</button>
              {/each}
            </div>
          {/if}
        {/each}
      </div>

      <div class="opts">
        <div class="opt">
          <span class="sub small">Kalite</span>
          <div class="seg">
            {#each QUALITY as q (q.id)}
              <button class:on={quality === q.id} onclick={() => (quality = q.id)}>{q.label}</button>
            {/each}
          </div>
        </div>
        {#if hasVideo}
          <div class="opt">
            <span class="sub small">Video boyutu</span>
            <div class="seg">
              {#each HEIGHTS as h (h)}
                <button class:on={height === h} onclick={() => (height = h)}>{h ? `${h}p` : "Aynı"}</button>
              {/each}
            </div>
          </div>
        {/if}
      </div>

      <div class="list">
        {#each rows as r, i (r.path)}
          <div class="row">
            <span class="kind k-{r.kind}"><Icon name={r.kind === "video" ? "clip" : r.kind === "audio" ? "headphones" : "image"} size={16} /></span>
            <div class="who">
              <b title={r.path}>{r.name}</b>
              <span class="sub small">{info(r)}</span>
            </div>
            <Icon name="arrow" size={14} />
            <select bind:value={r.target} aria-label="Hedef biçim">
              {#each GROUPS as g (g.kind)}
                {@const opts = g.list.filter((t) => r.targets.includes(t))}
                {#if opts.length}
                  <optgroup label={g.kind === "audio" && r.kind === "video" ? "Yalnız ses" : g.label}>
                    {#each opts as t (t)}<option value={t}>{t.toUpperCase()} · {HINT[t]}</option>{/each}
                  </optgroup>
                {/if}
              {/each}
            </select>
            <button class="icon-btn" title="Listeden çıkar" onclick={() => rows.splice(i, 1)}><Icon name="x" size={14} /></button>
          </div>
        {/each}
      </div>

      <div class="go">
        <span class="sub small">Çıktı her dosyanın kendi klasörüne kaydedilir; aynı adda dosya varsa sonuna (1) eklenir.</span>
        <button class="btn" onclick={start}><Icon name="convert" size={15} />Dönüştür ({rows.length})</button>
      </div>
    </section>
  {/if}

  {#if jobs.length}
    <section class="panel">
      <div class="head">
        <h3 class="h2">Dönüştürülenler {#if active}<span class="sub small">{active} sırada</span>{/if}</h3>
        {#if finished}<button class="btn ghost sm" onclick={() => api.convert.clear()}><Icon name="check" size={13} />Bitenleri temizle</button>{/if}
      </div>
      <div class="list">
        {#each jobs as j (j.id)}
          <div class="row job {j.status}">
            <span class="kind st"><Icon name={j.status === "done" ? "check" : j.status === "error" ? "x" : j.status === "cancelled" ? "x" : "convert"} size={16} /></span>
            <div class="who">
              <b title={j.input}>{j.name} <span class="to">→ {j.target.toUpperCase()}</span></b>
              <span class="sub small">
                {#if j.status === "queued"}Sırada bekliyor
                {:else if j.status === "running"}{Math.round(j.progress * 100)}%{j.fast ? " · hızlı: yeniden kodlamadan, kalite kaybı yok" : ""}
                {:else if j.status === "done"}Bitti · {size(j.size)}{j.fast ? " · yeniden kodlamadan" : ""} · {folder(j.output)}
                {:else if j.status === "cancelled"}İptal edildi
                {:else}<span class="err">{j.error}</span>{/if}
              </span>
              {#if j.status === "running" || j.status === "queued"}
                <span class="bar"><i style:width="{Math.round(j.progress * 100)}%"></i></span>
              {/if}
            </div>
            {#if j.status === "done"}
              <button class="btn ghost sm" onclick={() => api.convert.reveal(j.id)}><Icon name="folder" size={13} />Klasörde göster</button>
            {:else if j.status === "running" || j.status === "queued"}
              <button class="btn ghost sm" onclick={() => api.convert.cancel(j.id)}><Icon name="x" size={13} />İptal</button>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}

  <p class="sub small foot">
    Biçim zaten uygunsa (ör. MP4 → MKV, videodaki AAC sesi → M4A) dosya yeniden kodlanmaz, yalnız kabı değişir:
    saniyeler sürer ve kalite hiç düşmez.<Bilgi>Diğer durumlarda seçtiğin kaliteyle yeniden kodlanır. GIF en fazla 480 px
    yükseklikte ve saniyede 10–15 karedir. Dönüştürücü, İndirici'nin kurduğu FFmpeg'i kullanır.</Bilgi></p>
</div>

<style>
  .conv { display: flex; flex-direction: column; gap: 14px; max-width: 1000px; margin: 0 auto; }
  .drop {
    display: flex; align-items: center; gap: 18px; flex-wrap: wrap; padding: 28px 24px;
    border: 1.5px dashed rgba(227, 194, 112, 0.35); transition: border-color 0.15s, background 0.15s;
  }
  .drop.has { padding: 16px 20px; }
  .drop.over { border-color: var(--gold); background: rgba(227, 194, 112, 0.08); }
  .drop:not(.has) { flex-direction: column; justify-content: center; text-align: center; min-height: 320px; padding: 44px 24px; background-image: radial-gradient(ellipse at 50% 35%, rgba(227, 194, 112, 0.08), transparent 65%); }
  .drop:not(.has) .tx { flex: none; align-items: center; max-width: 580px; }
  .drop:not(.has) .mark { width: 76px; height: 76px; border-radius: 22px; box-shadow: 0 0 0 8px rgba(227, 194, 112, 0.05), 0 0 40px rgba(227, 194, 112, 0.16); transition: transform 0.2s; }
  .drop:not(.has).over .mark { transform: translateY(-4px) scale(1.06); }
  .drop:not(.has) .title { font-size: 24px; }
  .mark { width: 56px; height: 56px; border-radius: 16px; display: grid; place-items: center; flex: none; color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .tx { flex: 1 1 300px; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .title { font-family: var(--f-display); font-size: 20px; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 10px; }
  .head .h2 { display: flex; align-items: baseline; gap: 8px; }
  .all { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding: 10px 0; border-top: 1px solid var(--line); }
  .lbl { width: 100%; }
  .grp { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
  .grp > .sub { margin-right: 2px; }
  .fmt {
    padding: 5px 9px; border-radius: 8px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03);
    color: var(--text); font-size: 12px; font-weight: 600; letter-spacing: 0.03em; cursor: pointer;
  }
  .fmt:hover { border-color: rgba(227, 194, 112, 0.5); }
  .fmt.on { border-color: var(--gold); background: rgba(227, 194, 112, 0.16); color: var(--gold); }
  .opts { display: flex; flex-wrap: wrap; gap: 14px 28px; padding: 10px 0 12px; border-top: 1px solid var(--line); }
  .opt { display: flex; flex-direction: column; gap: 6px; }
  .seg { display: inline-flex; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; }
  .seg button { padding: 6px 12px; background: transparent; border: 0; color: var(--muted); font-size: 13px; cursor: pointer; }
  .seg button + button { border-left: 1px solid var(--line-2); }
  .seg button.on { background: rgba(227, 194, 112, 0.16); color: var(--gold); }
  .list { display: flex; flex-direction: column; }
  .row { display: grid; grid-template-columns: 34px minmax(0, 1fr) auto minmax(150px, 220px) auto; gap: 12px; align-items: center; padding: 9px 0; border-top: 1px solid var(--line); }
  .row.job { grid-template-columns: 34px minmax(0, 1fr) auto; }
  .row > :global(svg) { color: var(--muted); }
  .kind { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; background: rgba(255, 255, 255, 0.05); color: var(--muted); }
  .k-video { color: var(--teal); }
  .k-audio { color: var(--gold); }
  .k-image { color: #c9a0e8; }
  .who { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .who b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .who .sub { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .to { color: var(--gold); font-weight: 600; }
  select { width: 100%; }
  .icon-btn { width: 30px; height: 30px; border-radius: 8px; border: 0; background: transparent; color: var(--muted); display: grid; place-items: center; cursor: pointer; }
  .icon-btn:hover { background: rgba(255, 255, 255, 0.06); color: var(--text); }
  .go { display: flex; align-items: center; justify-content: space-between; gap: 14px; flex-wrap: wrap; padding-top: 12px; border-top: 1px solid var(--line); }
  .bar { display: block; height: 4px; border-radius: 4px; background: rgba(255, 255, 255, 0.07); overflow: hidden; margin-top: 3px; }
  .bar i { display: block; height: 100%; border-radius: inherit; background: linear-gradient(90deg, var(--teal), var(--gold)); transition: width 0.3s; }
  .job.done .st { color: var(--good); background: rgba(92, 192, 138, 0.12); }
  .job.error .st { color: var(--bad); background: rgba(224, 106, 106, 0.12); }
  .job.running .st { color: var(--teal); }
  .job.cancelled { opacity: 0.6; }
  .err { color: var(--bad); }
  .foot { line-height: 1.55; }
  @media (max-width: 760px) {
    .row { grid-template-columns: 34px minmax(0, 1fr) auto; }
    .row > :global(svg) { display: none; }
    .row select { grid-column: 2 / 3; }
  }
</style>
