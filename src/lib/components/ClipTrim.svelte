<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Discord'a hazırla: başlangıç/bitiş seç, hazır seçeneklerden birini seç (boyut, çözünürlük, kare hızı, beklenen
  // MB ve netlik yanında yazar), hazırla, sonucu burada izle; beğenmezsen başka seçenekle dene. Kısa seçim = daha
  // net görüntü (aynı boyuta daha az saniye düşer).
  // "sosyal" kipi: aynı kırpma, ama seçenekler yerine ad ve açıklama; GMID Akış'ta paylaşılır (7 gün durur).
  import Bilgi from "./Bilgi.svelte";
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { klipPaylas } from "../social.svelte";
  import { notify } from "../toast.svelte";
  import { klipAdi } from "../klipAdi";
  import type { Clip, FitChoice, FitOptions, FitResult } from "../types";

  let {
    clip,
    onclose,
    onsaved,
    mode = "discord",
    oyun = null,
  }: { clip: Clip; onclose: () => void; onsaved?: () => void; mode?: "discord" | "sosyal"; oyun?: string | null } = $props();
  const sosyalKip = $derived(mode === "sosyal");
  // Sosyal kipinde akışta görünecek ad ve isteğe bağlı açıklama.
  let ad = $state("");
  let not = $state("");
  /** Medya'daki indirilen video (kimlik "dl:…"): kırpılmış kopyası Videolar'a yeni video olarak eklenir. */
  const isVideo = $derived(clip.id.startsWith("dl:"));

  const QUALITY: Record<FitChoice["quality"], [string, string]> = {
    great: ["Çok net", "good"],
    good: ["Net", "good"],
    ok: ["Orta", "warn"],
    poor: ["Bulanık", "bad"],
  };
  /** Kırpılmışsa en sonda: boyut sınırı yok, orijinal kalitede kopya. */
  const UNLIMITED = "sinirsiz";

  const saved = getJson<{ key?: string }>("clips.discord", {});
  let selected = $state<string>(saved.key ?? "");

  let video = $state<HTMLVideoElement | null>(null);
  let duration = $state(0);
  let current = $state(0);
  let start = $state(0);
  let end = $state(0);
  let loop = $state(false);
  let playing = $state(false);
  let muted = $state(false);
  let track = $state<HTMLDivElement | null>(null);
  let strip = $state<HTMLCanvasElement | null>(null);
  let choices = $state<FitChoice[]>([]);
  let progress = $state<number | null>(null);
  /** Bu pencerede hazırlananlar (karşılaştırmak için). */
  let results = $state<(FitResult & { title: string })[]>([]);
  /** Ortada oynayan: null = orijinal klip. */
  let preview = $state<(FitResult & { title: string }) | null>(null);

  const length = $derived(Math.max(0, end - start));
  const trimmed = $derived(start > 0.05 || (duration > 0 && end < duration - 0.05));
  const src = $derived(api.fileSrc(preview ? preview.path : clip.path));
  const list = $derived.by((): FitChoice[] => {
    if (!trimmed) return choices;
    return [
      ...choices,
      {
        key: UNLIMITED,
        title: "Sınırsız",
        note: isVideo ? "Sadece kırp · orijinal kalite, Videolar'a yeni video olarak eklenir" : "Sadece kırp · orijinal kalite, klibin yanına kaydedilir",
        options: { start, end, limitMb: null, codec: "h264" },
        height: clip.height ?? 1080,
        fps: 0,
        size: clip.size * (length / Math.max(duration, 0.1)),
        quality: "great",
        recommended: false,
      },
    ];
  });
  const choice = $derived(list.find((c) => c.key === selected) ?? list.find((c) => c.recommended) ?? list[0] ?? null);
  /** Ücretsiz sınırda en iyisi bile net değilse: kısaltmayı öner. */
  const suggestCut = $derived(
    !sosyalKip && length > 40 && !choices.some((c) => c.options.limitMb === 10 && (c.quality === "great" || c.quality === "good")),
  );
  /** Sosyal: 50 MB'a sığan uzun klip bulanıklaşır; kısaltmayı öner. */
  const sosyalUzun = $derived(sosyalKip && length > 150);
  /** Sosyal: küçültme bitti, sunucuya yükleniyor. */
  const yukleniyor = $derived(sosyalKip && progress !== null && progress >= 1);

  onMount(() => {
    ad = klipAdi(clip.title, clip.name, clip.kind);
    duration = clip.duration ?? 0;
    end = duration;
    const stop = on<{ id: string; progress: number }>("clip-fit", (e) => {
      if (e.id === clip.id && progress !== null) progress = e.progress;
    });
    return () => void stop.then((f) => f());
  });

  function loaded() {
    if (!video || preview) return;
    if (Number.isFinite(video.duration) && video.duration > 0) {
      duration = video.duration;
      if (!end || end > duration) end = duration;
    }
  }

  // Oynatma hep seçili bölgede: seçimin dışındaysa ya da sonundaysa baştan başlar, sonunda durup başa döner
  // (döngü açıksa yeniden oynar). Sürekli kare kontrolü: bitiş noktası taşmasın.
  let raf = 0;
  function frame() {
    raf = 0;
    if (!video || preview || video.paused) return;
    current = video.currentTime;
    if (current >= end) {
      if (loop) video.currentTime = start;
      else {
        video.pause();
        video.currentTime = start;
        current = start;
      }
    }
    raf = requestAnimationFrame(frame);
  }
  function onplay() {
    playing = true;
    if (!raf) raf = requestAnimationFrame(frame);
  }
  function tick() {
    if (!video || preview) return;
    if (video.paused) current = video.currentTime;
  }

  function toggle() {
    if (!video) return;
    if (preview) {
      if (video.paused) void video.play();
      else video.pause();
      return;
    }
    if (!video.paused) return video.pause();
    if (video.currentTime < start - 0.05 || video.currentTime >= end - 0.15) {
      video.currentTime = start;
      current = start;
    }
    void video.play();
  }

  function setStart(t: number, scrub = false) {
    start = Math.max(0, Math.min(t, end - 0.5));
    if (scrub) show(start);
  }
  function setEnd(t: number, scrub = false) {
    end = Math.min(duration, Math.max(t, start + 0.5));
    if (scrub) show(end);
  }
  /** Tutamak sürüklenirken video o kareyi gösterir (nereden kestiğin görünsün). */
  function show(t: number) {
    if (!video || preview) return;
    video.pause();
    video.currentTime = t;
    current = t;
  }

  // Zaman çizelgesi: tutamaklar, seçimi kaydırma, tıklayıp gitme.
  const at = (e: PointerEvent) => {
    const r = track!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * duration;
  };
  function drag(e: PointerEvent, kind: "start" | "end" | "move" | "seek") {
    if (!track || !duration || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const t0 = at(e);
    const [s0, e0] = [start, end];
    const wasPlaying = !!video && !video.paused;
    const apply = (t: number) => {
      if (kind === "start") setStart(t, true);
      else if (kind === "end") setEnd(t, true);
      else if (kind === "move") {
        const d = Math.max(-s0, Math.min(duration - e0, t - t0));
        start = s0 + d;
        end = e0 + d;
        show(start);
      } else if (video) {
        video.currentTime = t;
        current = t;
      }
    };
    if (kind === "seek") {
      apply(t0);
      // Seçimin dışına tıklamak yalnız o kareyi gösterir; oynatma seçimin içinde kalır.
      if (wasPlaying && (t0 < start || t0 >= end)) video?.pause();
    }
    const mv = (ev: PointerEvent) => apply(at(ev));
    const up = () => {
      el.removeEventListener("pointermove", mv);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", mv);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  }

  // Film şeridi: videodan eşit aralıklı kareler (gizli ikinci bir video ile; asıl oynatıcı kıpırdamaz).
  let stripFor = "";
  $effect(() => {
    const cv = strip;
    const path = clip.path;
    if (!cv || !duration || stripFor === path) return;
    stripFor = path;
    let dead = false;
    const v = document.createElement("video");
    v.muted = true;
    v.preload = "auto";
    v.src = api.fileSrc(path);
    const w = cv.clientWidth || 800;
    const h = cv.clientHeight || 48;
    const dpr = window.devicePixelRatio || 1;
    cv.width = Math.round(w * dpr);
    cv.height = Math.round(h * dpr);
    const ctx = cv.getContext("2d");
    const n = Math.max(4, Math.min(16, Math.round(w / (h * 1.6))));
    const seek = (t: number) =>
      new Promise<void>((ok) => {
        const done = () => (v.removeEventListener("seeked", done), ok());
        v.addEventListener("seeked", done);
        v.currentTime = t;
        setTimeout(done, 2500);
      });
    v.addEventListener(
      "loadeddata",
      async () => {
        const slot = cv.width / n;
        for (let i = 0; i < n && !dead; i++) {
          await seek(((i + 0.5) / n) * duration);
          if (dead || !ctx || !v.videoWidth) break;
          // Kare yuvayı doldurur (taşan kısmı kırpılır).
          const scale = Math.max(slot / v.videoWidth, cv.height / v.videoHeight);
          const sw = slot / scale;
          const sh = cv.height / scale;
          ctx.drawImage(v, (v.videoWidth - sw) / 2, (v.videoHeight - sh) / 2, sw, sh, i * slot, 0, slot + 1, cv.height);
        }
        v.removeAttribute("src");
        v.load();
      },
      { once: true },
    );
    return () => {
      dead = true;
    };
  });
  function lastSeconds(n: number) {
    start = Math.max(0, duration - n);
    end = duration;
  }

  // Seçenekler (kısa bir beklemeyle; kaydırırken her an istenmesin).
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const s = trimmed ? start : null;
    const e = trimmed ? end : null;
    if (!duration || sosyalKip) return;
    clearTimeout(timer);
    timer = setTimeout(() => {
      void api.clips.choices(clip.id, s, e).then((c) => (choices = c)).catch(() => (choices = []));
    }, 200);
  });

  function pick(c: FitChoice) {
    selected = c.key;
    if (c.options.limitMb !== null) {
      void setJson("clips.discord", { key: c.key, limitMb: c.options.limitMb, codec: c.options.codec, smooth: !!c.options.smooth, keep: !!c.options.keep });
    }
  }

  /** Akış'ta paylaş: seçilen bölüm küçültülüp yüklenir; bitince pencere kapanır. */
  async function paylas() {
    progress = 0;
    video?.pause();
    try {
      await klipPaylas({
        id: clip.id,
        ad: ad.trim() || null,
        oyun,
        not: not.trim() || null,
        start: trimmed ? start : null,
        end: trimmed ? end : null,
      });
      notify("Akış'ta paylaşıldı · 7 gün sonra silinir, beğeniler profilinde kalır", "check");
      onclose();
    } catch (e) {
      notify(String(e instanceof Error ? e.message : e), "info");
    } finally {
      progress = null;
    }
  }

  async function go() {
    if (sosyalKip) return paylas();
    if (!choice) return;
    const c = choice;
    progress = 0;
    video?.pause();
    const opts: FitOptions = { ...c.options, start: trimmed ? start : null, end: trimmed ? end : null };
    try {
      const r = await api.clips.fitDiscord(clip.id, opts);
      const item = { ...r, title: c.title };
      if (c.options.limitMb === null) {
        notify(isVideo ? "Kırpılmış kopya Videolar'a eklendi" : "Kırpılmış kopya klibin yanına kaydedildi", "check");
        if (onsaved) onsaved();
        else void api.clips.rescan();
      } else {
        notify(`${c.title} · ${mb(r.size)} hazır · panoya kopyalandı, Discord'da Ctrl+V`, "check");
      }
      results = [item, ...results.filter((x) => x.path !== r.path)];
      preview = item;
    } catch (e) {
      notify(String(e), "info");
    } finally {
      progress = null;
    }
  }

  async function copyAgain(r: FitResult) {
    try {
      await api.clips.readyCopy(r.path);
      notify("Panoya kopyalandı · Discord'da Ctrl+V", "copy");
    } catch (e) {
      notify(String(e), "info");
    }
  }

  function fmt(t: number) {
    const m = Math.floor(t / 60);
    const s = t - m * 60;
    return `${m}:${s.toFixed(1).padStart(4, "0")}`;
  }
  const mb = (b: number) => `${(b / 1e6).toLocaleString("tr-TR", { maximumFractionDigits: b < 1e8 ? 1 : 0 })} MB`;
  const res = (c: { height: number; fps: number }) => `${c.height}p${c.fps ? ` · ${c.fps} fps` : ""}`;
  const pct = (t: number) => (duration ? (t / duration) * 100 : 0);

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape" && progress === null) {
      e.stopPropagation();
      onclose();
      return;
    }
    const t = e.target as HTMLElement | null;
    if (preview || progress !== null || t?.closest("input, textarea, [contenteditable='true']")) return;
    const k = e.key.toLowerCase();
    if (k === " " || k === "k") toggle();
    else if (k === "i") setStart(current);
    else if (k === "o") setEnd(current);
    else if (k === "l") loop = !loop;
    else if (k === "arrowleft" || k === "arrowright") {
      const d = (k === "arrowleft" ? -1 : 1) * (e.shiftKey ? 5 : e.altKey ? 1 / 30 : 1);
      show(Math.max(0, Math.min(duration, current + d)));
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
  $effect(() => () => cancelAnimationFrame(raf));
</script>

<svelte:window onkeydown={onkey} />

<div class="back" role="presentation" onclick={(e) => e.target === e.currentTarget && progress === null && onclose()}>
  <div class="dlg panel" role="dialog" aria-label={sosyalKip ? "Akış'ta paylaş" : "Discord'a hazırla"}>
    <div class="spread">
      <h3 class="h2">
        {#if sosyalKip}<Icon name="send" />Akış'ta paylaş{:else}<Icon name="clip" />{isVideo ? "Kırp ve Discord'a hazırla" : "Discord'a hazırla"}{/if}
      </h3>
      <button class="x" onclick={onclose} disabled={progress !== null} title="Kapat"><Icon name="x" size={18} /></button>
    </div>

    <div class="stage">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={video}
        {src}
        controls={!!preview}
        autoplay={!!preview}
        bind:muted
        onloadedmetadata={loaded}
        ontimeupdate={tick}
        onplay={onplay}
        onpause={() => (playing = false)}
        onclick={() => !preview && toggle()}
      ></video>
      {#if preview}
        <div class="pv">
          <span><b>Hazırlanan:</b> {preview.title} · {mb(preview.size)} · {res(preview)}</span>
          <button class="btn ghost sm" onclick={() => (preview = null)}>Orijinale dön</button>
        </div>
      {/if}
    </div>

    <!-- Video alanı sabit; alttaki bölüm (zaman çizelgesi, seçenekler, hazırlananlar) kendi içinde kayar. -->
    <div class="lower">
    {#if !preview}
      <div class="trim">
        <div class="track" bind:this={track} role="presentation" onpointerdown={(e) => drag(e, "seek")}>
          <canvas class="strip" bind:this={strip}></canvas>
          <span class="shade" style:left="0" style:width="{pct(start)}%"></span>
          <span class="shade" style:left="{pct(end)}%" style:right="0"></span>
          <div class="win" style:left="{pct(start)}%" style:width="{pct(end) - pct(start)}%" role="presentation" onpointerdown={(e) => drag(e, "move")} title="Seçimi kaydır">
            <span class="h l" role="slider" tabindex="-1" aria-label="Başlangıç" aria-valuenow={start} onpointerdown={(e) => drag(e, "start")}><i></i></span>
            <span class="h r" role="slider" tabindex="-1" aria-label="Bitiş" aria-valuenow={end} onpointerdown={(e) => drag(e, "end")}><i></i></span>
          </div>
          <span class="head" style:left="{pct(current)}%"></span>
          <span class="bub tnum" style:left="{pct(start)}%">{fmt(start)}</span>
          <span class="bub tnum end" style:left="{pct(end)}%">{fmt(end)}</span>
        </div>
        <div class="ctl">
          <button class="play" onclick={toggle} title={playing ? "Duraklat (Boşluk)" : "Seçimi oynat (Boşluk)"} aria-label={playing ? "Duraklat" : "Oynat"}>
            <Icon name={playing ? "pause" : "play"} size={18} />
          </button>
          <span class="now tnum">{fmt(current)}</span>
          <button class="ib" class:on={loop} onclick={() => (loop = !loop)} title="Döngü: seçim bitince başa dön (L)"><Icon name="repeat" size={16} /></button>
          <button class="ib" onclick={() => (muted = !muted)} title={muted ? "Sesi aç" : "Sessiz"}><Icon name={muted ? "mute" : "speaker"} size={16} /></button>
          <span class="len tnum"><b>{fmt(length)}</b> seçili</span>
          <button class="btn ghost sm" onclick={() => setStart(current)} title="Başlangıcı oynatma çizgisine al (I)">[ Başlangıç buraya</button>
          <button class="btn ghost sm" onclick={() => setEnd(current)} title="Bitişi oynatma çizgisine al (O)">Bitiş buraya ]</button>
          {#if trimmed}<button class="btn ghost sm" onclick={() => ((start = 0), (end = duration))}>Tamamı</button>{/if}
        </div>
        <span class="keys">Boşluk oynat · I / O başlangıç / bitiş · ← → 1 sn (Shift 5 sn, Alt tek kare) · L döngü · seçimi ortasından tutup kaydırabilirsin</span>
      </div>
    {/if}

    {#if suggestCut && !preview}
      <div class="tip">
        <Icon name="info" size={16} />
        <span>{fmt(length)} uzunluğunda bir video 10 MB'a ancak bulanık sığar. Kısa kesersen çok daha net olur: anlık kayıtlarda aksiyon genelde sondadır.</span>
        <button class="btn sm" onclick={() => lastSeconds(30)}>Son 30 sn</button>
        <button class="btn ghost sm" onclick={() => lastSeconds(15)}>Son 15 sn</button>
      </div>
    {/if}

    {#if sosyalUzun}
      <div class="tip">
        <Icon name="info" size={16} />
        <span>{fmt(length)} uzunluğunda bir klip 50 MB'a sığarken netliği düşer. En güzel anı seçersen daha net görünür.</span>
        <button class="btn sm" onclick={() => lastSeconds(60)}>Son 60 sn</button>
        <button class="btn ghost sm" onclick={() => lastSeconds(30)}>Son 30 sn</button>
      </div>
    {/if}

    {#if sosyalKip}
      <div class="paylas">
        <label>
          <span class="label">Ad</span>
          <input bind:value={ad} maxlength="120" placeholder="Klibin adı" disabled={progress !== null} />
        </label>
        <label>
          <span class="label">Açıklama <em>(isteğe bağlı)</em></span>
          <textarea bind:value={not} maxlength="300" rows="2" placeholder="Ne oldu bu klipte?" disabled={progress !== null}></textarea>
        </label>
        <span class="sub small">{oyun ? `${oyun} · ` : ""}{fmt(length)} · H.264, en çok 50 MB</span>
      </div>
    {:else}
    <div class="choices">
      {#each list as c (c.key)}
        {@const q = QUALITY[c.quality]}
        <button class="ch" aria-pressed={choice?.key === c.key} onclick={() => pick(c)}>
          <span class="top"><b>{c.title}</b>{#if c.recommended}<em>Önerilen</em>{/if}</span>
          <span class="size tnum">≈ {mb(c.size)}</span>
          <span class="meta tnum">{res(c)}{c.options.limitMb !== null && !/^orijinal(-\d+)?$/.test(c.key) ? ` · ${c.options.codec === "av1" ? "AV1" : "H.264"}` : ""}</span>
          <span class="q {q[1]}">{q[0]}</span>
          <span class="note">{c.note}</span>
        </button>
      {:else}
        <p class="sub small">Seçenekler hesaplanıyor…</p>
      {/each}
    </div>
    {/if}

    {#if results.length && !sosyalKip}
      <div class="results">
        <span class="label">Hazırlananlar</span>
        {#each results as r (r.path)}
          <div class="res" class:on={preview?.path === r.path}>
            <span><b>{r.title}</b> · {mb(r.size)} · {res(r)}</span>
            <button class="btn ghost sm" onclick={() => (preview = r)}><Icon name="play" size={13} />İzle</button>
            {#if !r.original}
              <button class="btn ghost sm" onclick={() => copyAgain(r)}><Icon name="copy" size={13} />Panoya</button>
              <button class="btn ghost sm" onclick={() => api.clips.readyReveal(r.path)}><Icon name="folder" size={13} />Klasör</button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    </div>

    <div class="foot">
      {#if yukleniyor}
        <div class="prog"><span class="small">Sosyal'e yükleniyor…</span><span class="pbar bekle"><i></i></span></div>
      {:else if progress !== null}
        <div class="prog"><span class="small">Hazırlanıyor · %{Math.round(progress * 100)}</span><span class="pbar"><i style:width="{progress * 100}%"></i></span></div>
      {:else if sosyalKip}
        <span class="sub small">Akışta 7 gün görünür, sonra video da paylaşım da silinir; aldığı beğeniler profilinde kalır.<Bilgi>Klibin kendisine dokunulmaz.</Bilgi></span>
      {:else}
        <span class="sub small">
          {choice?.options.limitMb === null ? "Kopya klibin yanına kaydedilir; orijinale dokunulmaz." : "Kopya panoya gelir: Discord'da Ctrl+V. Beğenmezsen başka seçenekle yeniden dene; orijinale dokunulmaz."}
        </span>
      {/if}
      {#if sosyalKip}
        <button class="btn" disabled={progress !== null || length < 0.5} onclick={go}>
          <Icon name="send" size={15} />{progress !== null ? "Paylaşılıyor…" : "Akış'ta paylaş"}
        </button>
      {:else}
      <button class="btn" disabled={progress !== null || length < 0.5 || !choice} onclick={go}>
        <Icon name={choice?.options.limitMb === null ? "clip" : "copy"} size={15} />
        {choice?.options.limitMb === null ? "Kırpılmış kopyayı kaydet" : choice ? `${choice.title} · hazırla ve kopyala` : "Hazırla"}
      </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .back { position: fixed; inset: 0; z-index: 70; background: rgba(0, 0, 0, 0.72); display: flex; justify-content: center; align-items: flex-start; padding: 3vh 24px; }
  /* Pencere yukarıdan sabit; video her zaman aynı boyutta, alttaki bölüm uzayıp kısalır ve gerekirse kendi içinde kayar. */
  .dlg { width: min(980px, 100%); max-height: 94vh; overflow: hidden; background: var(--night-2); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); display: flex; flex-direction: column; gap: 12px; }
  .lower { flex: 1 1 auto; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; display: flex; flex-direction: column; gap: 12px; padding-right: 4px; }
  .spread { display: flex; justify-content: space-between; align-items: center; }
  .h2 { margin: 0; }
  .x { border: 0; background: none; color: var(--muted); display: grid; place-items: center; width: 32px; height: 32px; border-radius: 8px; }
  .x:hover { background: rgba(255, 255, 255, 0.06); color: var(--text); }
  .stage { flex: none; height: clamp(200px, 46vh, 520px); background: #000; border-radius: 12px; overflow: hidden; }
  .stage video { width: 100%; height: 100%; display: block; object-fit: contain; }
  .stage video { cursor: pointer; }
  .trim { display: flex; flex-direction: column; gap: 8px; padding: 22px 16px 0; }
  .track { position: relative; height: 52px; border-radius: 8px; background: rgba(255, 255, 255, 0.05); cursor: pointer; touch-action: none; user-select: none; }
  .strip { position: absolute; inset: 0; width: 100%; height: 100%; border-radius: 8px; display: block; }
  .shade { position: absolute; top: 0; bottom: 0; background: rgba(8, 9, 11, 0.72); pointer-events: none; }
  .shade:first-of-type { border-radius: 8px 0 0 8px; }
  .win { position: absolute; top: -3px; bottom: -3px; border-top: 3px solid var(--gold); border-bottom: 3px solid var(--gold); cursor: grab; box-sizing: border-box; }
  .win:active { cursor: grabbing; }
  .h { position: absolute; top: -3px; bottom: -3px; width: 14px; background: var(--gold); display: grid; place-items: center; cursor: ew-resize; }
  .h.l { left: -14px; border-radius: 7px 0 0 7px; }
  .h.r { right: -14px; border-radius: 0 7px 7px 0; }
  .h i { width: 2px; height: 18px; border-radius: 2px; background: #1b1608; opacity: 0.7; }
  .h:hover { background: var(--gold-glow); }
  .head { position: absolute; top: -6px; bottom: -6px; width: 2px; background: #fff; transform: translateX(-1px); pointer-events: none; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.5); }
  .head::before { content: ""; position: absolute; top: -4px; left: -4px; width: 10px; height: 10px; border-radius: 50%; background: #fff; }
  .bub { position: absolute; top: -21px; transform: translateX(-100%); font-size: 12px; font-weight: 700; color: var(--gold-glow); pointer-events: none; white-space: nowrap; padding-right: 4px; }
  .bub.end { transform: none; padding: 0 0 0 4px; }
  .ctl { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .play { width: 38px; height: 38px; border-radius: 50%; border: 0; background: var(--gold); color: #1b1608; display: grid; place-items: center; flex: none; }
  .play:hover { background: var(--gold-glow); }
  .now { font-size: 13px; font-weight: 700; min-width: 52px; }
  .ib { width: 32px; height: 32px; border-radius: 8px; border: 1px solid var(--line-2); background: none; color: var(--muted); display: grid; place-items: center; }
  .ib:hover { color: var(--text); }
  .ib.on { color: var(--gold); border-color: var(--gold-dim); background: rgba(227, 194, 112, 0.1); }
  .len { margin: 0 auto 0 6px; font-size: 13px; color: var(--muted); }
  .len b { color: var(--text); }
  .keys { font-size: 12px; color: var(--dim); }
  .stage { position: relative; }
  .pv { position: absolute; left: 10px; right: 10px; top: 10px; display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 6px 8px 6px 12px; border-radius: 10px; background: rgba(18, 20, 23, 0.86); font-size: 13px; }
  .tip { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 12px; background: rgba(227, 194, 112, 0.08); border: 1px solid rgba(227, 194, 112, 0.35); font-size: 13px; color: var(--muted); flex-wrap: wrap; }
  .tip > :global(svg) { color: var(--gold); flex: none; }
  .tip span { flex: 1 1 300px; }
  .label { font-size: 12px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: var(--dim); }
  .choices { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 8px; }
  .ch { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; padding: 10px 12px; border-radius: 12px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--text); text-align: left; }
  .ch:hover { border-color: var(--gold-dim); }
  .ch[aria-pressed="true"] { border-color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .ch .top { display: flex; align-items: center; gap: 6px; width: 100%; }
  .ch em { margin-left: auto; font-style: normal; font-size: 12px; font-weight: 700; padding: 1px 7px; border-radius: 999px; background: var(--gold); color: #1b1608; }
  .ch .size { font-family: var(--f-display); font-size: 20px; font-weight: 700; }
  .ch .meta { font-size: 12.5px; color: var(--muted); }
  .ch .q { font-size: 12px; font-weight: 700; }
  .ch .q.good { color: var(--good); }
  .ch .q.warn { color: var(--gold-glow); }
  .ch .q.bad { color: var(--bad); }
  .ch .note { font-size: 12px; color: var(--dim); line-height: 1.4; }
  .results { display: flex; flex-direction: column; gap: 6px; }
  .res { display: flex; align-items: center; gap: 8px; padding: 6px 8px 6px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); font-size: 13px; flex-wrap: wrap; }
  .res span { flex: 1 1 220px; }
  .res.on { outline: 1px solid var(--gold-dim); }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .prog { flex: 1; display: flex; flex-direction: column; gap: 6px; min-width: 200px; }
  .pbar { display: block; height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .pbar i { display: block; height: 100%; background: var(--gold); transition: width 0.25s; }
  .pbar.bekle i { width: 35%; animation: bekle 1.1s ease-in-out infinite; }
  @keyframes bekle { from { margin-left: -35%; } to { margin-left: 100%; } }
  .paylas { display: grid; grid-template-columns: 1fr 1.6fr; gap: 10px 14px; align-items: start; }
  .paylas label { display: flex; flex-direction: column; gap: 6px; }
  .paylas em { font-style: normal; text-transform: none; letter-spacing: 0; color: var(--dim); font-weight: 400; }
  .paylas input, .paylas textarea { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 10px; padding: 9px 12px; color: var(--text); font: inherit; font-size: 14px; outline: none; resize: vertical; }
  .paylas input:focus, .paylas textarea:focus { border-color: var(--gold-dim); }
  .paylas > .sub { grid-column: 1 / -1; }
</style>
