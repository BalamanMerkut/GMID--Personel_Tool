<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../api";
  import { debounce, on } from "../bus";
  import Switch from "../components/Switch.svelte";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { notify } from "../toast.svelte";
  import type { SoundpadStatus, VoiceConfig } from "../types";

  let { onnavigate }: { onnavigate: (id: string) => void } = $props();

  let st = $state<SoundpadStatus | null>(null);
  let voice = $state<VoiceConfig | null>(null);

  const ICONS: Record<string, IconName> = {
    off: "user", deep: "volumelow", high: "sparkle", chipmunk: "star", giant: "shield",
    robot: "cpu", radio: "network", phone: "chat", cave: "castle", alien: "eye",
  };

  async function refresh() {
    try {
      st = await api.soundpad.status();
      voice = $state.snapshot(st.config.voice) as VoiceConfig;
    } catch (e) {
      notify(String(e), "info");
    }
  }
  onMount(() => {
    void refresh();
    const stop = on("soundpad-changed", debounce(refresh, 80));
    return () => void stop.then((f) => f());
  });

  async function commit(next: VoiceConfig) {
    voice = next;
    try {
      st = await api.soundpad.voice(next);
      voice = $state.snapshot(st.config.voice) as VoiceConfig;
    } catch (e) {
      notify(String(e), "info");
      await refresh();
    }
  }
  const commitSoon = debounce((next: VoiceConfig) => void commit(next), 300);
  function set(change: (v: VoiceConfig) => void, soon = false) {
    if (!voice) return;
    const next = { ...$state.snapshot(voice) } as VoiceConfig;
    change(next);
    voice = next;
    if (soon) commitSoon(next);
    else void commit(next);
  }

  /** Ses Paneli kapalıysa ya da mikrofon kabloya gitmiyorsa ikisini birden açar. */
  async function enable() {
    if (!st) return;
    try {
      st = await api.soundpad.save({ ...$state.snapshot(st.config), enabled: true, passthrough: true });
    } catch (e) {
      notify(String(e), "info");
    }
  }

  const cfg = $derived(st?.config);
  const ready = $derived(!!st?.running && !!cfg?.passthrough);
  const current = $derived(st?.voices.find((v) => v.id === voice?.preset));
  const shifts = $derived(!!current?.shifts || Math.abs(voice?.pitch ?? 0) >= 0.5);
  /** Kaba tahmin: mikrofon paketi ~10 ms + kablo arabelleği ~40 ms + ses perdesi kaydırıcı ~20 ms. */
  const latency = $derived(50 + (shifts ? 20 : 0));
  const pitchText = (p: number) => (p > 0 ? `+${p}` : `${p}`);
  const keyLabel = (k: string) => k.split("+");

  const RENK = ["#e3c270", "#6f9fe8", "#e8a0c8", "#ff9a4a", "#5cc08a", "#9fb4c8", "#8fae5a", "#4fb6b0", "#a889e8", "#7fe07a"];
</script>

<div class="vc">
  <section class="panel wide hero" class:live={ready && voice?.preset !== "off"}>
    <div class="hero-l">
      <span class="ic"><Icon name="wave" size={22} /></span>
      <div>
        <h2 class="h2">Ses Değiştirici</h2>
        <p class="sub small">
          {#if st && !st.supported}
            Ses değiştirici yalnız Windows'ta çalışır.
          {:else if st && !st.devices.cable}
            Önce Ses Paneli'ndeki sanal ses kablosu (VB-CABLE) kurulumunu yap; ses değiştirici aynı kabloyu kullanır.
          {:else if ready && voice?.preset === "off" && !voice?.pitch}
            Hazır; şu an sesin değişmeden gidiyor. Aşağıdan bir sese bas.
          {:else if ready}
            Açık. Discord'da mikrofon olarak <b>{st?.devices.cableMic || "CABLE Output"}</b> seçiliyken karşı taraf sesini
            <b>{current?.name ?? "Kendi sesim"}</b> olarak duyar.
          {:else if st?.error && cfg?.enabled}
            <span class="bad">{st.error}</span>
          {:else}
            Sesin Ses Paneli üzerinden değişir: panel açık ve "Sesim de gitsin" açık olmalı.
          {/if}
        </p>
      </div>
    </div>
    {#if st?.supported && st.devices.cable && !ready}
      <button class="btn" onclick={enable}><Icon name="power" size={15} />Ses Paneli'ni aç</button>
    {:else if st && !st.devices.cable}
      <button class="btn ghost" onclick={() => onnavigate("soundpad")}>Ses Paneli kurulumu</button>
    {/if}
  </section>

  {#if st && voice}
    <section class="panel wide">
      <h3 class="h2"><Icon name="grid" />Sesler <span class="sub small">· karta bas: hemen geçer</span></h3>
      <div class="cards">
        {#each st.voices as v, sira (v.id)}
          {@const on = voice.preset === v.id}
          {@const kerr = st.keyErrors[`voice:${v.id}`]}
          <button class="card" class:on aria-pressed={on} style:--r={RENK[sira % RENK.length]} onclick={() => set((x) => (x.preset = v.id))}>
            <span class="ci"><Icon name={ICONS[v.id] ?? "wave"} size={22} /></span>
            {#if on}<span class="cubuk" aria-hidden="true">{#each Array(5) as _, i (i)}<i style:animation-delay={`${i * -0.23}s`}></i>{/each}</span>{/if}
            <b>{v.name}</b>
            <span class="sub small">{v.desc}</span>
            {#if kerr}
              <span class="bad small" title={kerr}>{kerr}</span>
            {:else if voice.keys && v.key}
              <span class="keys">{#each keyLabel(v.key) as k, i (i)}<kbd>{k}</kbd>{/each}</span>
            {/if}
          </button>
        {/each}
      </div>
    </section>

    <section class="panel">
      <h3 class="h2"><Icon name="wave" />Ton</h3>
      <label class="field">
        <span>Ek ton <b class="tnum">{pitchText(voice.pitch)}</b> <em class="sub small">yarım ton</em></span>
        <input type="range" min="-12" max="12" step="0.5" value={voice.pitch} oninput={(e) => set((x) => (x.pitch = +e.currentTarget.value), true)} />
        <em class="sub small">Seçtiğin sese eklenir: eksi kalınlaştırır, artı inceltir. "Kendi sesim"de de çalışır.</em>
      </label>
      {#if voice.pitch !== 0}
        <div class="row"><button class="btn ghost" onclick={() => set((x) => (x.pitch = 0))}><Icon name="replay" size={15} />Sıfırla</button></div>
      {/if}
    </section>

    <section class="panel">
      <h3 class="h2"><Icon name="headphones" />Dinleme ve kısayollar</h3>
      <div class="line">
        <span><b>Kendimi duy</b><em class="sub small">Değişmiş sesin kulaklıktan da gelir (Ses Paneli'ndeki kulaklık seviyesiyle).</em></span>
        <Switch label="Kendimi duy" checked={voice.hearSelf} onchange={(v) => set((x) => (x.hearSelf = v))} />
      </div>
      <div class="line">
        <span><b>Kısayollar</b><em class="sub small">Ctrl+Shift+0 kendi sesin, 1–9 sıradaki sesler. Oyundayken köşede adı görünür.</em></span>
        <Switch label="Kısayollar" checked={voice.keys} onchange={(v) => set((x) => (x.keys = v))} />
      </div>
      <div class="lat" class:slow={latency > 60}>
        <Icon name="clock" size={15} />
        <span>Gecikme ≈ <b class="tnum">{latency} ms</b></span>
        <em class="sub small">{shifts ? "Ton değişimi ~20 ms ekler; konuşmada fark edilmez." : "Ton değişmediği için ek gecikme yok."}</em>
      </div>
    </section>

    <section class="panel wide tips">
      <ul class="sub small">
        <li><Icon name="info" size={14} /><span>Ses değiştirici mikrofonunu Ses Paneli üzerinden kabloya gönderir; Ses Paneli'ndeki sesler değişmeden çalar.</span></li>
        <li><Icon name="keyboard" size={14} /><span>Kısayollarda Ctrl+Alt kullanılmadı: Türkçe klavyede Ctrl+Alt, AltGr ile aynıdır ve #, $, {"{"}, [ gibi işaretleri yazmayı bozardı.</span></li>
        <li><Icon name="sparkle" size={14} /><span>Yapay zekâ ile ünlü/karakter sesleri sonraki adımda gelecek (NVIDIA ekran kartı gerekecek).</span></li>
      </ul>
    </section>
  {/if}
</div>

<style>
  .vc { display: grid; grid-template-columns: repeat(auto-fit, minmax(380px, 1fr)); gap: 16px; max-width: 1400px; margin: 0 auto; align-items: start; }
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .wide { grid-column: 1 / -1; }
  .bad { color: var(--bad); }
  .hero { flex-direction: row; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
  .hero-l { display: flex; align-items: center; gap: 14px; min-width: 0; flex: 1; }
  .hero-l > div { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .ic { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; background: var(--coal); color: var(--muted); flex: none; }
  .hero.live { border-color: rgba(227, 194, 112, 0.45); }
  .hero.live .ic { color: var(--gold); background: rgba(227, 194, 112, 0.14); }

  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .card {
    display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 14px; text-align: left;
    position: relative; border-radius: 14px; border: 1px solid color-mix(in srgb, var(--r) 26%, transparent); background: linear-gradient(160deg, color-mix(in srgb, var(--r) 11%, transparent), rgba(255, 255, 255, 0.02) 65%); color: var(--text);
    transition: border-color 0.15s, background 0.15s, transform 0.15s;
  }
  .card:hover { border-color: color-mix(in srgb, var(--r) 60%, transparent); transform: translateY(-1px); }
  .card.on { border-color: var(--r); background: linear-gradient(160deg, color-mix(in srgb, var(--r) 28%, transparent), color-mix(in srgb, var(--r) 7%, transparent)); box-shadow: 0 0 22px color-mix(in srgb, var(--r) 25%, transparent); }
  .cubuk { position: absolute; right: 14px; top: 16px; display: flex; align-items: flex-end; gap: 3px; height: 22px; }
  .cubuk i { width: 3px; height: 100%; border-radius: 2px; background: var(--r); transform-origin: 50% 100%; animation: cubuk 0.9s ease-in-out infinite alternate; }
  @keyframes cubuk { from { transform: scaleY(0.2); } to { transform: scaleY(1); } }
  @media (prefers-reduced-motion: reduce) { .cubuk i { animation: none; transform: scaleY(0.6); } }
  .ci { width: 40px; height: 40px; border-radius: 12px; display: grid; place-items: center; background: color-mix(in srgb, var(--r) 14%, transparent); color: var(--r); }
  .keys { display: flex; gap: 3px; margin-top: 2px; }
  kbd { font-family: inherit; font-size: 12px; font-weight: 600; line-height: 1; padding: 3px 6px; border-radius: 6px; border: 1px solid var(--line-2); background: var(--coal); color: var(--muted); }

  .field { display: flex; flex-direction: column; gap: 6px; }
  .field > span { display: flex; align-items: baseline; gap: 6px; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .line > span { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .lat { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding: 10px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); color: var(--good, #7ccf9a); }
  .lat.slow { color: var(--gold); }
  .lat em { flex-basis: 100%; }
  .tips ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 8px; }
  .tips li { display: flex; gap: 8px; align-items: flex-start; }
</style>
