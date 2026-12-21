<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun kartı: 0..51 (değer = k % 13, 0 = As; takım = k / 13: ♠ ♥ ♦ ♣); null = kapalı kart.
  let { kart, boy = 52, soluk = false }: { kart: number | null; boy?: number; soluk?: boolean } = $props();
  const DEGER = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
  const TAKIM = ["♠", "♥", "♦", "♣"];
  const t = $derived(kart === null ? 0 : Math.floor(kart / 13));
</script>

{#if kart === null}
  <span class="kart arka" style:width="{boy}px" style:height="{boy * 1.42}px"></span>
{:else}
  <span class="kart" class:kirmizi={t === 1 || t === 2} class:soluk style:width="{boy}px" style:height="{boy * 1.42}px" style:font-size="{boy * 0.34}px">
    <b>{DEGER[kart % 13]}</b><i>{TAKIM[t]}</i>
  </span>
{/if}

<style>
  .kart { border-radius: 8px; background: #f6f3ea; color: #1d1f22; display: inline-flex; flex-direction: column; align-items: center; justify-content: center; line-height: 1; font-weight: 800; box-shadow: 0 3px 8px rgba(0, 0, 0, 0.35); flex: none; }
  .kart i { font-style: normal; font-size: 1.1em; }
  .kirmizi { color: #c0392b; }
  .soluk { opacity: 0.45; }
  .arka { background: repeating-linear-gradient(45deg, #7a5c1c 0 6px, #a87c22 6px 12px); border: 2px solid #f6f3ea33; }
</style>
