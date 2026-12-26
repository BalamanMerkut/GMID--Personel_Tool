<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Klip videosu ve denetimleri. Tarayıcının kendi çubuğu videonun dibinde incecik kalıyor, küçük ekranda
  // tutulamıyordu; burada çubuk videonun altında, her boyutta aynı büyüklükte durur.
  import Icon from "../Icon.svelte";

  let { src, poster, el = $bindable() }: { src: string; poster?: string; el?: HTMLVideoElement } = $props();

  const SES = "gmid.klip.ses";
  const oku = () => {
    const v = Number(localStorage.getItem(SES) ?? 1);
    return v >= 0 && v <= 1 ? v : 1;
  };
  let kutu: HTMLElement | undefined = $state();
  let sure = $state(0);
  let an = $state(0);
  let duruyor = $state(true);
  let ses = $state(oku());
  let sessiz = $state(false);
  let tam = $state(false);
  const oran = $derived(sure ? (an / sure) * 100 : 0);

  const saat = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  const oynat = () => (el?.paused ? void el.play().catch(() => {}) : el?.pause());
  function git(t: number) {
    if (!el) return;
    an = Math.max(0, Math.min(sure, t));
    el.currentTime = an;
  }
  function sesle(v: number) {
    ses = v;
    sessiz = false;
    localStorage.setItem(SES, String(v));
  }
  const buyut = () => void (document.fullscreenElement ? document.exitFullscreen() : kutu?.requestFullscreen())?.catch(() => {});

  // Boşluk: oynat/duraklat · Shift + ok: 5 sn (yalnız ok önceki/sonraki klibe geçer).
  function tus(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input:not([type=range]), textarea, select, button")) return;
    if (e.key === " ") oynat();
    else if (e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) git(an + (e.key === "ArrowLeft" ? -5 : 5));
    else return;
    e.preventDefault();
    e.stopImmediatePropagation();
  }
</script>

<svelte:window onkeydowncapture={tus} onfullscreenchange={() => (tam = document.fullscreenElement === kutu)} />

<div class="oy" class:tam bind:this={kutu}>
  <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <video
    bind:this={el}
    bind:duration={sure}
    bind:currentTime={an}
    bind:paused={duruyor}
    volume={ses}
    muted={sessiz}
    {src}
    {poster}
    autoplay
    playsinline
    onclick={oynat}
    ondblclick={buyut}
  ></video>
  <div class="cubuk">
    <input class="sar" type="range" min="0" max={sure || 1} step="0.01" value={an} style:--o="{oran}%" oninput={(e) => git(Number(e.currentTarget.value))} aria-label="Videoda ilerle" />
    <div class="alt">
      <button class="d ana" onclick={oynat} title={duruyor ? "Oynat (Boşluk)" : "Duraklat (Boşluk)"} aria-label={duruyor ? "Oynat" : "Duraklat"}><Icon name={duruyor ? "play" : "pause"} size={18} /></button>
      <button class="d yz" onclick={() => git(an - 5)} title="5 saniye geri (Shift + ←)">−5 sn</button>
      <button class="d yz" onclick={() => git(an + 5)} title="5 saniye ileri (Shift + →)">+5 sn</button>
      <span class="tnum">{saat(an)} / {saat(sure || 0)}</span>
      <span class="bos"></span>
      <button class="d" onclick={() => (sessiz = !sessiz)} title={sessiz ? "Sesi aç" : "Sessize al"} aria-label={sessiz ? "Sesi aç" : "Sessize al"}><Icon name={sessiz || ses === 0 ? "mute" : "speaker"} size={17} /></button>
      <input class="sar sesi" type="range" min="0" max="1" step="0.01" value={sessiz ? 0 : ses} style:--o="{(sessiz ? 0 : ses) * 100}%" oninput={(e) => sesle(Number(e.currentTarget.value))} aria-label="Ses" />
      <button class="d" onclick={buyut} title={tam ? "Tam ekrandan çık" : "Tam ekran"} aria-label={tam ? "Tam ekrandan çık" : "Tam ekran"}><Icon name="expand" size={17} /></button>
    </div>
  </div>
</div>

<style>
  .oy { display: flex; flex-direction: column; width: 100%; min-height: 0; background: #000; }
  /* Video, pencerede başlık, denetim ve düğmelerden kalan yere sığar: hiçbir şey ekranın altında kalmaz. */
  video { display: block; width: 100%; max-height: max(180px, calc(100vh - 340px)); object-fit: contain; cursor: pointer; }
  .tam video { flex: 1; min-height: 0; max-height: none; }
  .cubuk { flex: none; display: flex; flex-direction: column; gap: 2px; padding: 4px 12px 8px; background: #0f1114; }
  .alt { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--muted); }
  .alt .tnum { margin-left: 6px; white-space: nowrap; }
  .bos { flex: 1; }
  .d { display: grid; place-items: center; min-width: 34px; height: 34px; padding: 0 8px; border: 0; border-radius: 9px; background: none; color: var(--text); font: 600 13px var(--f-body); white-space: nowrap; }
  .d:hover { background: rgba(255, 255, 255, 0.09); }
  .ana { color: #1b1608; background: var(--gold); border-radius: 50%; padding: 0; width: 34px; }
  .ana:hover { background: var(--gold-glow); }
  .sar { appearance: none; width: 100%; height: 22px; margin: 0; background: none; cursor: pointer; }
  .sar::-webkit-slider-runnable-track { height: 6px; border-radius: 3px; background: linear-gradient(90deg, var(--gold) var(--o), rgba(255, 255, 255, 0.18) var(--o)); transition: height 0.12s; }
  .sar::-webkit-slider-thumb { appearance: none; width: 16px; height: 16px; margin-top: -5px; border-radius: 50%; background: var(--gold-glow); box-shadow: 0 0 0 4px rgba(227, 194, 112, 0.2); }
  .sesi { width: 96px; flex: none; }
  @media (max-width: 760px) { .sesi { width: 60px; } }
</style>
