<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Okey taşı: fildişi gövde, renkli sayı ve altında nokta; sahte okey yonca, okey (joker) köşede altın yıldız.
  // `tas` null ise ters (arkası) çizilir.
  import { tur, renk, sayi, RENKLER, RENK_ADI, SAHTE } from "../../okey";

  let { tas, okey = null, boy = 44, secili = false, soluk = false }: { tas: number | null; okey?: number | null; boy?: number; secili?: boolean; soluk?: boolean } = $props();
  const k = $derived(tas === null ? -1 : tur(tas));
  const joker = $derived(okey !== null && k === okey);
  const baslik = $derived(tas === null ? "Taş" : k === SAHTE ? "Sahte okey" : `${RENK_ADI[renk(k)]} ${sayi(k)}${joker ? " (okey)" : ""}`);
</script>

<span class="tas" class:arka={tas === null} class:secili class:soluk style:--b="{boy}px" title={baslik}>
  {#if tas !== null}
    {#if k === SAHTE}
      <span class="yonca">♣</span>
    {:else}
      <span class="no {RENKLER[renk(k)]}">{sayi(k)}</span>
      <span class="nokta {RENKLER[renk(k)]}"></span>
    {/if}
    {#if joker}<span class="yildiz">★</span>{/if}
  {/if}
</span>

<style>
  .tas {
    --b: 44px;
    position: relative; flex: none; display: inline-flex; flex-direction: column; align-items: center; justify-content: center; gap: calc(var(--b) * 0.06);
    width: calc(var(--b) * 0.74); height: var(--b); border-radius: calc(var(--b) * 0.12);
    background: linear-gradient(180deg, #fffaf0 0%, #f3ead2 70%, #e6d9b6 100%);
    box-shadow: 0 calc(var(--b) * 0.07) 0 #c9b88d, 0 calc(var(--b) * 0.1) calc(var(--b) * 0.14) rgba(0, 0, 0, 0.45), inset 0 1px 0 #fff;
    transition: transform 0.15s, box-shadow 0.15s, opacity 0.2s; user-select: none;
  }
  .tas.arka { background: linear-gradient(180deg, #e8dcbc, #cfbf94); }
  .tas.arka::after { content: ""; width: 46%; height: 52%; border-radius: 3px; border: 1.5px solid rgba(120, 95, 50, 0.45); }
  .tas.secili { transform: translateY(calc(var(--b) * -0.22)); box-shadow: 0 calc(var(--b) * 0.07) 0 #c9b88d, 0 0 0 2px var(--gold-glow), 0 calc(var(--b) * 0.25) calc(var(--b) * 0.3) rgba(0, 0, 0, 0.5); }
  .tas.soluk { opacity: 0.55; }
  .no { font: 800 calc(var(--b) * 0.44) / 1 var(--f-display); letter-spacing: -0.02em; }
  .nokta { width: calc(var(--b) * 0.13); height: calc(var(--b) * 0.13); border-radius: 50%; }
  .yonca { font-size: calc(var(--b) * 0.5); color: #1f7a44; line-height: 1; }
  .yildiz { position: absolute; top: 1px; right: 2px; font-size: calc(var(--b) * 0.2); color: #c99a3c; text-shadow: 0 0 2px rgba(255, 220, 120, 0.9); }
  .no.kirmizi { color: #c62f2f; }
  .no.sari { color: #d48a06; }
  .no.mavi { color: #1d5bc4; }
  .no.siyah { color: #1c1c1c; }
  .nokta.kirmizi { background: #c62f2f; }
  .nokta.sari { background: #d48a06; }
  .nokta.mavi { background: #1d5bc4; }
  .nokta.siyah { background: #1c1c1c; }
</style>
