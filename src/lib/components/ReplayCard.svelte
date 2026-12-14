<script lang="ts">
  // Klip kaydı (son X dakikayı kaydet): aç/kapat, şimdi kaydet, süre / FPS / kalite / ekran ayarları.
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import { notify } from "../toast.svelte";
  import type { ReplaySettings, ReplayStatus } from "../types";

  const SURE: [number, string][] = [
    [30, "30 sn"],
    [60, "1 dk"],
    [120, "2 dk"],
    [300, "5 dk"],
    [600, "10 dk"],
  ];
  const FPS = [30, 60, 120, 144, 165, 240];
  const KALITE: [ReplaySettings["quality"], string][] = [
    ["low", "Düşük (az yer)"],
    ["normal", "Normal"],
    ["high", "Yüksek"],
  ];

  /** Oyun İçi Panel için sıkı görünüm (çerçevesiz, dar). */
  let { compact = false }: { compact?: boolean } = $props();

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
      if (st?.running) void load();
    }, 2000);
    return () => {
      clearInterval(t);
      void stop.then((f) => f());
    };
  });

  async function toggle() {
    if (!st) return;
    busy = true;
    try {
      st = st.running ? await api.replay.stop() : await api.replay.start();
    } catch (e) {
      notify(String(e));
      await load();
    } finally {
      busy = false;
    }
  }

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
    return sn >= 60 ? `${Math.floor(sn / 60)} dk${sn % 60 ? ` ${sn % 60} sn` : ""}` : `${sn} sn`;
  }

  /** Şu an kaydedilebilecek süre (kayıt yeni başladıysa istenenden kısa). */
  const hazir = $derived(st?.running && st.since ? Math.min(st.settings.seconds, Math.floor((now - st.since) / 1000)) : 0);
  const sesYazi = $derived.by(() => {
    if (!st?.audio) return "Ses kapalı";
    const izler = [st.settings.desktop && "masaüstü", st.settings.mic && "mikrofon", st.settings.desktop && st.discordSplit && "Discord"].filter(Boolean);
    const not = st.settings.desktop && !st.discordSplit ? " · Discord ayrılamıyor (Windows 11 gerekir), masaüstü sesinde" : "";
    return `Ses: videoda hepsi tek izde; ayrıca ${izler.join(", ")} ayrı dosya${not}`;
  });
  const fpsYazi = $derived(st ? (st.realFps != null ? `${st.fps} FPS (gerçek ${st.realFps})` : `${st.fps} FPS`) : "");
  const gb = $derived(st ? (st.bufferBytes / 1024 ** 3).toFixed(2) : "0");
</script>

{#if st?.supported && compact}
  <div class="mini">
    <div class="mtop">
      <span class="dot" class:rec={st.running}></span>
      <span class="small mline">
        {#if st.starting}Başlatılıyor…{:else if st.running}Kaydediyor · {fpsYazi} · hazır {sure(hazir)}{:else}Kayıt kapalı{/if}
      </span>
    </div>
    <div class="mbtn">
      {#if st.running}<button class="mb gold" onclick={() => void api.replay.save()} disabled={busy}>Kaydet ({key})</button>{/if}
      <button class="mb" onclick={toggle} disabled={busy || st.starting}>{st.running ? "Durdur" : "Başlat"}</button>
    </div>
    {#if st.error}<span class="err small">{st.error}</span>{/if}
    <div class="mopts">
      <select value={st.settings.seconds} onchange={(e) => set({ seconds: +e.currentTarget.value })} disabled={busy} aria-label="Süre">
        {#each SURE as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
      <select value={st.settings.fps} onchange={(e) => set({ fps: +e.currentTarget.value })} disabled={busy} aria-label="FPS">
        {#each FPS as v (v)}<option value={v}>{v} FPS</option>{/each}
      </select>
      <select value={st.settings.quality} onchange={(e) => set({ quality: e.currentTarget.value as ReplaySettings["quality"] })} disabled={busy} aria-label="Kalite">
        {#each KALITE as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
    </div>
    <div class="mopts">
      <label><input type="checkbox" checked={st.settings.desktop} onchange={(e) => set({ desktop: e.currentTarget.checked })} disabled={busy} />Masaüstü</label>
      <label><input type="checkbox" checked={st.settings.mic} onchange={(e) => set({ mic: e.currentTarget.checked })} disabled={busy} />Mikrofon</label>
      <label><input type="checkbox" checked={st.settings.auto} onchange={(e) => set({ auto: e.currentTarget.checked })} disabled={busy} />Oyunda başlat</label>
    </div>
  </div>
{:else if st?.supported}
  <section class="replay" class:on={st.running}>
    <div class="top">
      <span class="dot" class:rec={st.running}></span>
      <div class="info">
        <b>Klip kaydı</b>
        <span class="sub small">
          {#if st.starting}
            Başlatılıyor… (ilk seferde ekran kartı deneniyor)
          {:else if st.running}
            Kaydediyor · {st.encoder} · {fpsYazi} · son {sure(st.settings.seconds)} tutuluyor · hazır: {sure(hazir)} · diskte {gb} GB
            <br />{sesYazi}
          {:else}
            Kapalı. Açınca son {sure(st.settings.seconds)} sürekli tutulur; <b>{key}</b> ile klip olur.
          {/if}
        </span>
      </div>
      {#if st.running}
        <button class="btn" onclick={() => void api.replay.save()} disabled={busy}><Icon name="clip" size={16} />Şimdi kaydet</button>
      {/if}
      <button class="btn" class:ghost={st.running} onclick={toggle} disabled={busy || st.starting}>
        <Icon name={st.running ? "pause" : "play"} size={16} />{st.running ? "Durdur" : "Başlat"}
      </button>
    </div>

    {#if st.error}
      <div class="err small"><Icon name="info" size={14} />{st.error}</div>
    {/if}

    <div class="opts">
      <label>
        Süre
        <select value={st.settings.seconds} onchange={(e) => set({ seconds: +e.currentTarget.value })} disabled={busy}>
          {#each SURE as [v, l] (v)}<option value={v}>{l}</option>{/each}
        </select>
      </label>
      <label>
        FPS
        <select value={st.settings.fps} onchange={(e) => set({ fps: +e.currentTarget.value })} disabled={busy}>
          {#each FPS as v (v)}<option value={v}>{v}</option>{/each}
        </select>
      </label>
      <label>
        Kalite
        <select value={st.settings.quality} onchange={(e) => set({ quality: e.currentTarget.value as ReplaySettings["quality"] })} disabled={busy}>
          {#each KALITE as [v, l] (v)}<option value={v}>{l}</option>{/each}
        </select>
      </label>
      <label>
        Ekran
        <select value={st.settings.monitor} onchange={(e) => set({ monitor: +e.currentTarget.value })} disabled={busy}>
          {#each [0, 1, 2, 3] as v (v)}<option value={v}>{v + 1}. ekran</option>{/each}
        </select>
      </label>
      <label class="chk">
        <input type="checkbox" checked={st.settings.desktop} onchange={(e) => set({ desktop: e.currentTarget.checked })} disabled={busy} />
        Masaüstü sesi
      </label>
      <label class="chk">
        <input type="checkbox" checked={st.settings.mic} onchange={(e) => set({ mic: e.currentTarget.checked })} disabled={busy} />
        Mikrofon
      </label>
      <label class="chk">
        <input type="checkbox" checked={st.settings.allMonitors} onchange={(e) => set({ allMonitors: e.currentTarget.checked })} disabled={busy} />
        Tüm ekranları kaydet (her ekran ayrı MP4)
      </label>
      <label class="chk">
        <input type="checkbox" checked={st.settings.auto} onchange={(e) => set({ auto: e.currentTarget.checked })} disabled={busy} />
        Oyun açılınca kendiliğinden başlasın
      </label>
    </div>
    <p class="sub small note">
      Görüntü ekran kartında sıkıştırılır, oyunu kastırmaz. Her klip kendi klasörüne kaydedilir: videoda tüm sesler tek izdedir
      (izlemek/paylaşmak için); yanında Masaüstü, Mikrofon ve Discord ayrı dosyadır (düzenlerken videonun sesini kapatıp bunları ekle).
      "Gerçek" FPS istenenin çok altındaysa ekran kartı yetişemiyor: FPS'i ya da kaliteyi düşür. "Eski yakalama" yazıyorsa
      Video İndirici → Araçlar'dan ffmpeg'i güncelle (yeni ffmpeg oyunun her karesini alır). FPS monitörünün yenileme hızını geçemez (144 Hz monitörde 144).
      Kayıt siyah çıkarsa oyunu kenarlıksız pencere moduna al.
    </p>
  </section>
{/if}

<style>
  .replay { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; border-radius: var(--r-md); border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); }
  .replay.on { border-color: rgba(224, 106, 106, 0.45); }
  .top { display: flex; align-items: center; gap: 12px; }
  .info { flex: 1; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--dim); flex: none; }
  .dot.rec { background: var(--bad); box-shadow: 0 0 8px var(--bad); animation: blink 1.6s infinite; }
  @keyframes blink { 50% { opacity: 0.35; } }
  .opts { display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; }
  .opts label { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: var(--muted); }
  .opts select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 8px; padding: 4px 8px; color: var(--text); }
  .err { display: flex; align-items: center; gap: 6px; color: var(--bad); }
  .note { margin: 0; color: var(--dim); }
  .mini { display: flex; flex-direction: column; gap: 8px; }
  .mtop { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .mline { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mbtn { display: flex; gap: 6px; flex-wrap: wrap; }
  .mb { border: 1px solid var(--line-2); background: transparent; color: var(--text); border-radius: 9px; padding: 6px 10px; font-size: 13px; font-weight: 600; }
  .mb.gold { background: var(--gold); border-color: var(--gold); color: #1a1a1a; }
  .mopts { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: center; }
  .mopts select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 8px; padding: 3px 6px; color: var(--text); font-size: 12.5px; }
  .mopts label { display: inline-flex; align-items: center; gap: 4px; font-size: 12.5px; color: var(--muted); }
</style>
