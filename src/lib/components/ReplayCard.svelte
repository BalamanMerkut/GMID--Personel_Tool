<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Klip kaydı (son X dakikayı kaydet). Tam görünüm: Ayarlar → Klip kaydı. `compact`: Oyun İçi Panel.
  import Bilgi from "./Bilgi.svelte";
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import { nav } from "../player.svelte";
  import Switch from "./Switch.svelte";
  import { getJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";
  import type { ReplaySettings, ReplayStatus } from "../types";

  const SURE: [number, string][] = [
    [30, "30 sn"],
    [60, "1 dk"],
    [120, "2 dk"],
    [300, "5 dk"],
    [600, "10 dk"],
  ];
  const FPS: [number, string][] = [
    [0, "Otomatik"],
    [30, "30"],
    [60, "60"],
    [120, "120"],
    [144, "144"],
    [165, "165"],
    [240, "240"],
  ];
  const KALITE: [ReplaySettings["quality"], string, string][] = [
    ["low", "Düşük", "Az yer kaplar"],
    ["normal", "Normal", "Dengeli"],
    ["high", "Yüksek", "En net görüntü"],
  ];

  const OYUNDA: [ReplaySettings["game"], string][] = [
    ["light", "Hafif"],
    ["full", "Tam kalite"],
    ["off", "Kaydetme"],
  ];
  /** Oyunda kayıt kapanınca "Sadece oyunda" anlamsız kalır (hiç kaydetmezdi); tersi de öyle. */
  const oyundaSec = (v: ReplaySettings["game"]) => set({ game: v, ...(v === "off" ? { auto: false } : {}) });

  /** Klip cümlesi bu bilgisayarda öğretildiyse dinlenir (Ayarlar → Uşak ve komutlar). */
  const cumle = !!getJson("dictation.iz.klip", null);
  const ad = getJson<string>("dictation.usakAd", "") || "Edgar";

  let { compact = false, onshortcuts }: { compact?: boolean; onshortcuts?: () => void } = $props();

  let st = $state<ReplayStatus | null>(null);
  let busy = $state(false);
  let key = $state("Ctrl+Alt+K");
  let now = $state(Date.now());

  async function load() {
    st = await api.replay.status().catch(() => null);
  }

  onMount(() => {
    if (!inTauri) return;
    void load();
    void api.hotkeys
      .list()
      .then((l) => {
        const h = l.find((x) => x.id === "replay.save");
        if (h) key = h.accel;
      })
      .catch(() => {});
    const stop = on<ReplayStatus>("replay-status", (s) => (st = s));
    const t = setInterval(() => {
      now = Date.now();
      if (st?.settings.enabled) void load();
    }, 2000);
    return () => {
      clearInterval(t);
      void stop.then((f) => f());
    };
  });

  async function set(patch: Partial<ReplaySettings>) {
    if (!st) return;
    busy = true;
    try {
      st = await api.replay.setSettings({ ...st.settings, ...patch });
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }

  function sure(sn: number) {
    return `${Math.floor(sn / 60)}:${String(sn % 60).padStart(2, "0")}`;
  }

  /** Şu an kaydedilebilecek süre (kayıt yeni başladıysa istenenden kısa). */
  const hazir = $derived(st?.running && st.since ? Math.min(st.settings.seconds, Math.floor((now - st.since) / 1000)) : 0);
  const dolu = $derived(st?.running ? Math.min(100, Math.round((hazir / st.settings.seconds) * 100)) : 0);
  const gb = $derived(st ? (st.bufferBytes / 1024 ** 3).toFixed(1) : "0");
  const uzunluk = $derived(st ? (SURE.find(([v]) => v === st!.settings.seconds)?.[1] ?? `${st.settings.seconds} sn`) : "");
  const durum = $derived.by(() => {
    if (!st) return "";
    if (st.starting) return "Başlatılıyor…";
    if (st.running) return st.light ? "Kaydediyor · hafif" : "Kaydediyor";
    if (!st.settings.enabled) return "Kapalı";
    if (st.hafifBekliyor) return "Oyun açık, durduruldu (en hafif)";
    if (st.settings.game === "off" && !st.running && !st.starting && !st.error) return "Oyun açık, durduruldu";
    return st.settings.auto ? "Oyun bekleniyor" : "Hazırlanıyor…";
  });
  const sesYazi = $derived.by(() => {
    if (!st?.audio) return "Kapalı";
    const izler = [st.settings.desktop && "Masaüstü", st.settings.mic && "Mikrofon", st.settings.desktop && st.discordSplit && "Discord"].filter(Boolean);
    return izler.join(" · ");
  });
</script>

{#if st?.supported && compact}
  <div class="mini">
    <div class="mtop">
      <span class="dot" class:rec={st.running}></span>
      <span class="small mline">
        {#if st.running}Kaydediyor · {st.realFps ?? st.fps} FPS · hazır {sure(hazir)}{:else}{durum}{/if}
      </span>
      <Switch label="Klip kaydı" checked={st.settings.enabled} disabled={busy} onchange={(v) => set({ enabled: v })} />
    </div>
    {#if st.running}<button class="mb gold" onclick={() => void api.replay.save()}>Klip kaydet ({key})</button>{/if}
    {#if st.error}<span class="err small">{st.error}</span>{/if}
    <div class="mopts">
      <select value={st.settings.seconds} onchange={(e) => set({ seconds: +e.currentTarget.value })} disabled={busy} aria-label="Süre">
        {#each SURE as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
      <select value={st.settings.fps} onchange={(e) => set({ fps: +e.currentTarget.value })} disabled={busy} aria-label="FPS">
        {#each FPS as [v, l] (v)}<option value={v}>{v ? `${l} FPS` : l}</option>{/each}
      </select>
      <select value={st.settings.quality} onchange={(e) => set({ quality: e.currentTarget.value as ReplaySettings["quality"] })} disabled={busy} aria-label="Kalite">
        {#each KALITE as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
    </div>
  </div>
{:else if st?.supported}
  <div class="cr">
    <section class="hero panel" class:on={st.running}>
      <div class="htop">
        <div class="badge" class:rec={st.running}><Icon name="clip" size={26} /></div>
        <div class="hinfo">
          <div class="htitle">
            <b>Klip kaydı</b>
            <span class="pill" class:live={st.running}><span class="dot" class:rec={st.running}></span>{durum}</span>
          </div>
          <span class="sub small">
            Son {uzunluk} arka planda hep hazır. <kbd>{key}</kbd> ya da {#if cumle}<b>“Bana haset getir, sana kaset getirdim”</b>{:else}<b>“{ad}, klip al”</b>{/if} deyince klip olur.
          </span>
        </div>
        <div class="hact">
          {#if st.running}
            <button class="btn" onclick={() => void api.replay.save()}><Icon name="clip" size={16} />Şimdi kaydet</button>
          {/if}
          <Switch label="Klip kaydı" checked={st.settings.enabled} disabled={busy} onchange={(v) => set({ enabled: v })} />
        </div>
      </div>

      {#if st.running}
        <div class="buf">
          <div class="bar"><i style="width: {dolu}%"></i></div>
          <span class="small tnum">{sure(hazir)} / {sure(st.settings.seconds)} hazır</span>
        </div>
        <div class="stats">
          <div><span>Kodlayıcı</span><b>{st.encoder ?? "—"}</b></div>
          <div><span>Kare hızı</span><b class="tnum">{st.realFps ?? st.fps} FPS</b></div>
          <div><span>Ses</span><b>{sesYazi}</b></div>
          <div><span>Disk</span><b class="tnum">{gb} GB</b></div>
        </div>
      {/if}

      {#if st.running && st.encoder === "İşlemci"}
        <div class="err small"><Icon name="info" size={14} />Kayıt ekran kartı yerine işlemciyle yapılıyor; oyunu yavaşlatabilir.<Bilgi>Genelde başka bir program (NVIDIA ShadowPlay, OBS) aynı anda kaydederken ya da ekran kartı sürücüsü eskiyken olur. Kayıt oyuna yol vermek için düşük öncelikle ve 30 karede çalışır.</Bilgi></div>
      {/if}
      {#if st.error}
        <div class="err small"><Icon name="info" size={14} />{st.error}</div>
      {/if}
    </section>

    <section class="panel grp">
      <h3 class="h2"><Icon name="replay" />Kayıt</h3>
      <div class="opt">
        <div class="ol"><b>Ne zaman kaydetsin</b><span class="sub small">Her zaman: masaüstü anları da (Discord yayını, video…) yakalanır.</span></div>
        <div class="seg">
          <button aria-pressed={!st.settings.auto} onclick={() => set({ auto: false })} disabled={busy}>Her zaman</button>
          <button aria-pressed={st.settings.auto} onclick={() => set({ auto: true, ...(st?.settings.game === "off" ? { game: "light" as const } : {}) })} disabled={busy}>Sadece oyunda</button>
        </div>
      </div>
      <div class="opt">
        <div class="ol">
          <b>Oyun açıkken</b>
          <span class="sub small">Hafif: oyun önce gelir, klip 1080p ve en çok 75 kare olur.<Bilgi>Oyun açılınca kayıt yeniden başlar: tek ekran, küçük görüntü, düşük kare hızı; ekran kartında oyunun arkasında sıra bekler. Aşağıda seçtiklerin (144 kare, tüm ekranlar) oyun kapandıktan 5 dakika sonra geri gelir. "Tam kalite" oyunda da onları kullanır, FPS'i düşürebilir.</Bilgi>
            <button class="olc" onclick={() => nav.go("gamemode")}>Oyununa etkisini ölç</button></span>
        </div>
        <div class="seg">
          {#each OYUNDA as [v, l] (v)}
            <button aria-pressed={st.settings.game === v} onclick={() => oyundaSec(v)} disabled={busy}>{l}</button>
          {/each}
        </div>
      </div>
      <div class="opt">
        <div class="ol"><b>Klip uzunluğu</b><span class="sub small">Kaydettiğinde geriye doğru bu kadarı alınır.</span></div>
        <div class="seg">
          {#each SURE as [v, l] (v)}
            <button aria-pressed={st.settings.seconds === v} onclick={() => set({ seconds: v })} disabled={busy}>{l}</button>
          {/each}
        </div>
      </div>
      <div class="opt">
        <div class="ol">
          <b>Kare hızı</b>
          <span class="sub small">Otomatik: oyunu yormayan hız (144 Hz → 72, 60 Hz → 60).<Bilgi>Kaydın ekran kartına yükü kare hızıyla artar: 144 kare, 72'nin iki katı iş. En akıcı video için 144'ü elle seçebilirsin; seçilen değer ekranın Hz'ini geçmez.</Bilgi></span>
        </div>
        <div class="seg">
          {#each FPS as [v, l] (v)}
            <button aria-pressed={st.settings.fps === v} onclick={() => set({ fps: v })} disabled={busy}>{l}</button>
          {/each}
        </div>
      </div>
      <div class="opt">
        <div class="ol"><b>Kalite</b><span class="sub small">Görüntü ekran kartında sıkıştırılır.</span></div>
        <div class="seg">
          {#each KALITE as [v, l, d] (v)}
            <button aria-pressed={st.settings.quality === v} title={d} onclick={() => set({ quality: v })} disabled={busy}>{l}</button>
          {/each}
        </div>
      </div>
      <div class="opt">
        <div class="ol"><b>Ekran</b><span class="sub small">Kaydedilecek ekran; çözünürlüğü olduğu gibi alınır.</span></div>
        <div class="seg">
          {#each [0, 1, 2, 3] as v (v)}
            <button aria-pressed={st.settings.monitor === v} onclick={() => set({ monitor: v })} disabled={busy}>{v + 1}. ekran</button>
          {/each}
        </div>
      </div>
      <div class="opt">
        <div class="ol"><b>Tüm ekranları kaydet</b><span class="sub small">Her ekran klip klasörüne ayrı MP4 olarak, kendi Hz'inde kaydedilir.</span></div>
        <Switch label="Tüm ekranları kaydet" checked={st.settings.allMonitors} disabled={busy} onchange={(v) => set({ allMonitors: v })} />
      </div>
    </section>

    <section class="panel grp">
      <h3 class="h2"><Icon name="headphones" />Ses</h3>
      <div class="opt">
        <div class="ol"><b>Masaüstü sesi</b><span class="sub small">Oyun, müzik, tarayıcı… Discord ayrıca kendi dosyasına da kaydedilir.</span></div>
        <Switch label="Masaüstü sesi" checked={st.settings.desktop} disabled={busy} onchange={(v) => set({ desktop: v })} />
      </div>
      <div class="opt">
        <div class="ol"><b>Mikrofon</b><span class="sub small">Kendi sesin.</span></div>
        <Switch label="Mikrofon" checked={st.settings.mic} disabled={busy} onchange={(v) => set({ mic: v })} />
      </div>
      <p class="sub small note">
        Videoda tüm sesler tek izdedir; arkadaşların açınca her şeyi duyar. Yanında <b>Masaüstü</b>, <b>Mikrofon</b> ve <b>Discord</b>
        ayrı ses dosyası olarak durur: düzenlerken videonun sesini kapatıp istediğini ekle.
        {#if st.settings.desktop && st.running && !st.discordSplit}Discord'u ayırmak için Windows 11 gerekir; şimdilik masaüstü sesinde.{/if}
      </p>
    </section>

    <section class="panel grp">
      <h3 class="h2"><Icon name="mic" />Kısayol ve sesli komut</h3>
      <div class="opt">
        <div class="ol"><b>Klip kaydet kısayolu</b><span class="sub small">Oyunun içinden de çalışır.</span></div>
        <div class="row">
          <kbd class="big">{key}</kbd>
          {#if onshortcuts}<button class="btn ghost" onclick={onshortcuts}><Icon name="keyboard" size={16} />Değiştir</button>{/if}
        </div>
      </div>
      <div class="opt">
        <div class="ol">
          <b>Sesli komut: “Bana haset getir, sana kaset getirdim”</b>
          <span class="sub small">
            {#if !cumle}Tuşsuz çalışması için önce cümleyi öğret. Öğretmeden de <b>Ctrl + Alt</b> basılıyken “{ad}, klip al” diyebilirsin.{:else if st.settings.voice && st.voice}{st.voice}{:else if st.settings.voice && st.running}Sesli komut başlatılıyor…{:else if st.settings.voice}Kayıt şu an kapalı; sesli komut kayıt açıkken dinler.{:else}Kayıt açıkken bu cümleyi söyleyince klip kaydedilir. Whisper bilgisayarında
              dinler, ses dışarı gitmez.{/if}
          </span>
        </div>
        {#if !cumle}<button class="btn ghost" onclick={() => nav.go("settings/usak")}>Öğret</button>{:else}<Switch label="Sesli komut" checked={st.settings.voice} disabled={busy} onchange={(v) => set({ voice: v })} />{/if}
      </div>
    </section>

    <section class="panel grp">
      <div class="opt">
        <div class="ol">
          <b>Klip klasörü</b>
          <span class="sub small">Videolar\GMID\&lt;oyun&gt;\ içinde her klip kendi klasöründe. Klipler'de de görünür.</span>
        </div>
        <button class="btn ghost" onclick={() => void api.replay.openFolder().catch((e) => notify(String(e)))}>
          <Icon name="folder" size={16} />Klasörü aç
        </button>
      </div>
      <p class="sub small note">Kayıt siyah çıkarsa oyunu kenarlıksız pencere moduna al.</p>
    </section>
  </div>
{/if}

<style>
  .cr { display: flex; flex-direction: column; gap: 16px; }
  .hero { display: flex; flex-direction: column; gap: 14px; position: relative; overflow: hidden; }
  .hero.on { border-color: rgba(227, 194, 112, 0.35); }
  .hero.on::before {
    content: ""; position: absolute; inset: 0; pointer-events: none;
    background: radial-gradient(600px 160px at 0% 0%, rgba(227, 194, 112, 0.1), transparent 70%);
  }
  .htop { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; position: relative; }
  .badge {
    width: 52px; height: 52px; border-radius: 14px; display: grid; place-items: center; flex: none;
    background: var(--coal-2); border: 1px solid var(--line-2); color: var(--muted);
  }
  .badge.rec { color: var(--gold); border-color: var(--gold-dim); box-shadow: 0 0 18px rgba(227, 194, 112, 0.18); }
  .hinfo { display: flex; flex-direction: column; gap: 4px; flex: 1 1 260px; min-width: 0; }
  .htitle { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .htitle b { font-family: var(--f-display); font-size: 18px; }
  .hact { display: flex; align-items: center; gap: 12px; margin-left: auto; }
  .pill {
    display: inline-flex; align-items: center; gap: 6px; padding: 3px 10px; border-radius: 999px;
    font-size: 12px; font-weight: 600; background: var(--coal-2); border: 1px solid var(--line-2); color: var(--muted);
  }
  .pill.live { color: var(--text); border-color: var(--bad); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--dim); flex: none; }
  .dot.rec { background: var(--bad); box-shadow: 0 0 8px var(--bad); animation: blink 1.6s infinite; }
  @keyframes blink { 50% { opacity: 0.35; } }
  .buf { display: flex; align-items: center; gap: 12px; position: relative; }
  .bar { flex: 1; height: 6px; border-radius: 999px; background: var(--coal); overflow: hidden; }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, var(--gold-dim), var(--gold)); transition: width 0.6s; }
  .buf span { color: var(--muted); white-space: nowrap; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: 8px; position: relative; }
  .stats div { display: flex; flex-direction: column; gap: 2px; padding: 10px 12px; border-radius: 10px; background: var(--coal-2); border: 1px solid var(--line); min-width: 0; }
  .stats span { font-size: 12px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: var(--dim); }
  .stats b { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grp { display: flex; flex-direction: column; }
  .grp .h2 { margin-bottom: 6px; }
  .opt { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; padding: 12px 0; border-top: 1px solid var(--line); }
  .grp .h2 + .opt, .grp > .opt:first-child { border-top: 0; }
  .grp > .opt:first-child { padding-top: 0; }
  .ol { display: flex; flex-direction: column; gap: 2px; flex: 1 1 260px; min-width: 0; }
  .note { margin: 8px 0 0; line-height: 1.5; color: var(--dim); }
  .olc { border: 0; background: none; padding: 0; color: var(--gold); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .err { display: flex; align-items: center; gap: 6px; color: var(--bad); position: relative; }
  kbd { font-family: var(--f-body); font-size: 12px; font-weight: 600; padding: 1px 6px; border-radius: 5px; background: var(--coal); border: 1px solid var(--line-2); color: var(--text); }
  kbd.big { font-size: 13px; padding: 6px 10px; }
  /* Oyun İçi Panel */
  .mini { display: flex; flex-direction: column; gap: 8px; }
  .mtop { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .mline { flex: 1; min-width: 0; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mb { border: 1px solid var(--line-2); background: transparent; color: var(--text); border-radius: 9px; padding: 6px 10px; font-size: 13px; font-weight: 600; }
  .mb.gold { background: var(--gold); border-color: var(--gold); color: #1a1a1a; }
  .mopts { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: center; }
  .mopts select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 8px; padding: 3px 6px; color: var(--text); font-size: 12.5px; }
</style>
