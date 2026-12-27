<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun sahnesi: seçilen oyun bütün pencereyi kaplar, kendi mekânıyla (perdeli slot salonu, çuha masa, kahvehane…).
  // Üstte yalnız sol üstte "geri" vardır; Esc de menüye döner.
  import { onMount, type Snippet } from "svelte";
  import Icon from "../../Icon.svelte";
  import SunucuYok from "../social/SunucuYok.svelte";
  import { sosyal } from "../../social.svelte";

  let { ad, tema, kapat, children }: { ad: string; tema: string; kapat: () => void; children: Snippet } = $props();

  /** Uygulamanın iskeletinin (yan menü, üst çubuk) dışına taşır; yoksa onların altında kalır. */
  function disari(node: HTMLElement) {
    (document.getElementById("app") ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }
  let kutu: HTMLDivElement | undefined = $state();
  onMount(() => kutu?.focus({ preventScroll: true }));
  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented) return;
    // İçeride açık bir pencere (ör. poker öğretici) varsa Esc önce onundur.
    if (kutu?.querySelector('[role="dialog"]')) return;
    kapat();
  }
</script>

<svelte:window onkeydown={tus} />

<div class="sahne-tam t-{tema}" use:disari bind:this={kutu} tabindex="-1" role="region" aria-label={ad}>
  <div class="zemin" aria-hidden="true">
    {#if tema === "slot"}<i class="perde sol"></i><i class="perde sag"></i><i class="sacak"></i>{/if}
    {#if tema === "yazitura" || tema === "satranc"}<i class="ates"></i>{/if}
    {#if tema === "okey" || tema === "okey101" || tema === "tavla" || tema === "satranc" || tema === "dama" || tema === "blackjack" || tema === "bjmasa" || tema === "kazik" || tema === "poker"}<i class="lamba"></i>{/if}
    {#if tema === "emlak"}
      <svg viewBox="0 0 1200 240" preserveAspectRatio="xMidYMax slice"><path d="M0 240V170h60v-22h14v22h30v-60l26-34 26 34v60h70v-90h12v-16h12v16h16V74h12v16h16V74h12v16h12v90h90v-40h18v-14h14v14h20v-14h14v14h18v40h120V96l40-48 40 48v84h60v-30h14v-14h12v14h18v-14h12v14h14v30h90V84h12V68h12v16h16V68h12v16h16V68h12v16h12v86H1200V240Z" /></svg>
    {/if}
  </div>
  <button class="geri" onclick={kapat} title="Oyunlara dön (Esc)"><Icon name="back" size={20} /><span>Oyunlar</span></button>
  {#if sosyal.ulasilamiyor}<div class="kopuk"><SunucuYok /></div>{/if}
  <div class="ic">{@render children()}</div>
</div>

<style>
  .sahne-tam { position: fixed; inset: 0; z-index: 66; overflow: auto; outline: none; user-select: none; color: var(--text); background: var(--z, #101215); animation: ac 0.28s ease-out; }
  @keyframes ac { from { opacity: 0; transform: scale(1.02); } }
  .kopuk { position: relative; width: min(680px, calc(100% - 280px)); margin: 14px auto 0; }
  .zemin { position: fixed; inset: 0; overflow: hidden; pointer-events: none; }
  .ic { position: relative; min-height: 100%; display: flex; flex-direction: column; justify-content: safe center; gap: 16px; width: min(1320px, 100%); margin: 0 auto; padding: 70px 28px 28px; }
  .ic :global(.panel) { background: rgba(14, 15, 18, 0.78); }
  .t-emlak .ic { width: min(1760px, 100%); }
  /* Bilgi satırı geri düğmesiyle aynı hizada: masaya daha çok yer kalır. */
  .t-okey .ic, .t-okey101 .ic, .t-bjmasa .ic, .t-kazik .ic, .t-tavla .ic, .t-satranc .ic, .t-dama .ic, .t-poker .ic, .t-rulet .ic { width: min(1560px, 100%); }
  .ic:has(:global(.ust)) { justify-content: flex-start; padding-top: 16px; padding-bottom: 16px; gap: 12px; }
  .ic :global(.ust) { padding-left: 122px; min-height: 42px; }
  /* Masa + yanındaki panel (yeni masa ayarları, açık masalar). Panel masanın üstüne hiç binmez. */
  .ic :global(.masa-duzen) { display: grid; gap: 18px; align-items: start; }
  .ic :global(.masa-ana) { min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .ic :global(.yan-panel) { position: sticky; top: 16px; }
  @media (min-width: 1100px) { .ic :global(.masa-duzen.yanli) { grid-template-columns: minmax(0, 1fr) 310px; } }
  @media (max-width: 1099px) { .ic :global(.masa-duzen .yan-panel) { position: static; max-height: none; } }
  /* Panelin içindeki masa ayarları (oyunlar kendi seçeneklerini koyar). */
  .ic :global(.yan-panel .ayar) { display: flex; flex-direction: column; gap: 8px; }
  .ic :global(.yan-panel .ayar.satir) { flex-direction: row; align-items: center; justify-content: space-between; gap: 12px; }
  .ic :global(.yan-panel .ayar-ad) { display: flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 600; color: rgba(255, 255, 255, 0.82); }
  .ic :global(.yan-panel .secenekler) { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .ic :global(.yan-panel .secenekler button) { display: flex; flex-direction: column; align-items: center; justify-content: center; min-height: 38px; padding: 5px 4px; border-radius: 11px; font-size: 13.5px; font-weight: 700; color: rgba(255, 255, 255, 0.8); border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.04); transition: border-color 0.15s, background 0.15s; }
  .ic :global(.yan-panel .secenekler small) { font-size: 12px; font-weight: 500; opacity: 0.75; }
  .ic :global(.yan-panel .secenekler button:hover) { border-color: var(--gold-dim); }
  .ic :global(.yan-panel .secenekler button[aria-pressed="true"]) { color: #1b1608; border-color: var(--gold); background: linear-gradient(180deg, #f3dc9a, var(--gold)); }
  .geri { position: fixed; left: 18px; top: 16px; z-index: 5; display: inline-flex; align-items: center; gap: 8px; padding: 9px 16px 9px 11px; border-radius: 999px; font-weight: 700; color: #f6efd9; border: 1px solid rgba(227, 194, 112, 0.45); background: rgba(10, 11, 13, 0.72); box-shadow: 0 6px 18px rgba(0, 0, 0, 0.4); transition: background 0.15s, transform 0.15s; }
  .geri:hover { background: var(--gold); color: #1b1608; transform: translateX(-2px); }

  .t-slot { --z: radial-gradient(ellipse 70% 60% at 50% 40%, #6a1f2c, #2c0d13 62%, #14060a); }
  .perde { position: absolute; top: 0; bottom: 0; width: clamp(30px, 7.5vw, 160px); background: repeating-linear-gradient(90deg, #3d0f17 0, #7d2534 22px, #a23548 34px, #5a1822 52px); box-shadow: 0 0 60px rgba(0, 0, 0, 0.7); }
  .perde.sol { left: 0; border-radius: 0 0 60% 0 / 0 0 18% 0; }
  .perde.sag { right: 0; border-radius: 0 0 0 60% / 0 0 0 18%; }
  .sacak { position: absolute; top: 0; left: 0; right: 0; height: 40px; background: repeating-linear-gradient(90deg, #6a1c28 0, #a23548 30px, #6a1c28 60px); border-bottom: 5px solid #c9a552; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.6); }

  .t-yazitura { --z: radial-gradient(ellipse 60% 45% at 50% 48%, rgba(255, 178, 84, 0.2), transparent 70%), repeating-linear-gradient(90deg, rgba(0, 0, 0, 0.22) 0 2px, transparent 2px 190px), linear-gradient(180deg, #2b1a0e, #47290f 55%, #24140a); }
  .ates { position: absolute; left: 50%; bottom: -34vh; width: 120vw; height: 70vh; margin-left: -60vw; background: radial-gradient(ellipse, rgba(255, 132, 40, 0.34), rgba(255, 90, 20, 0.12) 45%, transparent 68%); animation: titres 3.2s steps(5) infinite alternate; }
  @keyframes titres { 0% { opacity: 0.7; } 40% { opacity: 1; } 70% { opacity: 0.8; } 100% { opacity: 0.95; } }

  .t-blackjack, .t-bjmasa { --z: radial-gradient(ellipse 80% 70% at 50% 45%, #1c5a3a, #0f3021 60%, #071710); }
  .t-poker { --z: radial-gradient(ellipse 80% 70% at 50% 40%, #1a4a35, #0e2a20 60%, #07140f); }
  .t-okey, .t-okey101 { --z: radial-gradient(ellipse 70% 60% at 50% 38%, #6b4524, #38220f 60%, #1a0f07); }
  .t-kazik { --z: radial-gradient(ellipse 75% 65% at 50% 38%, #5a2a1c, #2b120d 60%, #120706); }
  .t-tavla { --z: radial-gradient(ellipse 70% 60% at 50% 40%, #5c2f1c, #2d150b 60%, #140905); }
  /* Kütüphane: iki yanda loş kitap rafları, altta şöminenin ışığı. */
  .t-satranc { --z: linear-gradient(90deg, rgba(18, 10, 5, 0.62), #1b110a 26% 74%, rgba(18, 10, 5, 0.62)), repeating-linear-gradient(180deg, #2a180c 0 3px, #120a05 3px 12px, rgba(0, 0, 0, 0.55) 12px 30px, transparent 46px 128px), repeating-linear-gradient(90deg, #0d0704 0 2px, #45211d 2px 20px, #0d0704 20px 22px, #24352f 22px 35px, #0d0704 35px 37px, #4d371d 37px 59px, #0d0704 59px 61px, #272d3d 61px 74px, #0d0704 74px 76px, #42241a 76px 97px, #5a4a30 97px 107px), #120a05; }
  .t-dama { --z: radial-gradient(ellipse 70% 60% at 50% 40%, #4d3a1c, #2a1c0c 60%, #140c05); }
  .lamba { position: absolute; left: 50%; top: -12vh; width: 90vw; height: 80vh; margin-left: -45vw; background: radial-gradient(ellipse 50% 60% at 50% 0, rgba(255, 224, 150, 0.26), transparent 75%); }
  .t-rulet { --z: radial-gradient(ellipse 75% 65% at 50% 35%, #4d1620, #260a10 62%, #100508); }
  .t-emlak { --z: radial-gradient(1.5px 1.5px at 12% 18%, #fff, transparent), radial-gradient(1.5px 1.5px at 31% 9%, #ffe9b0, transparent), radial-gradient(1.5px 1.5px at 58% 14%, #fff, transparent), radial-gradient(1.5px 1.5px at 77% 7%, #fff, transparent), radial-gradient(1.5px 1.5px at 91% 20%, #ffe9b0, transparent), linear-gradient(180deg, #0a1730, #14284d 55%, #1c3157); }
  .zemin svg { position: absolute; left: 0; right: 0; bottom: 0; width: 100%; height: 34vh; fill: rgba(6, 12, 26, 0.65); }
  @media (max-width: 700px) { .ic { padding: 64px 14px 18px; } .geri span { display: none; } .geri { padding: 9px; } }
</style>
