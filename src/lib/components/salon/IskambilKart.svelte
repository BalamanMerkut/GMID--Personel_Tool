<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Blackjack masalarının büyük kartı: 0..51 (değer = k % 13, 0 = As; takım = k / 13: ♠ ♥ ♦ ♣), null = kapalı.
  // Genişliği dışarıdan gelen --k; `i` dağıtılma sırası (kartlar destenin yanından art arda gelir).
  let { kart, i = 0 }: { kart: number | null; i?: number } = $props();
  const DEGER = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
  const TAKIM = ["♠", "♥", "♦", "♣"];
  const t = $derived(kart === null ? 0 : Math.floor(kart / 13));
</script>

{#if kart === null}<span class="kart arka" style:--i={i}></span>
{:else}<span class="kart" class:kirmizi={t === 1 || t === 2} style:--i={i}><i>{DEGER[kart % 13]}<br />{TAKIM[t]}</i><b>{TAKIM[t]}</b><i class="ters">{DEGER[kart % 13]}<br />{TAKIM[t]}</i></span>{/if}

<style>
  .kart { position: relative; width: var(--k); height: calc(var(--k) * 1.42); border-radius: calc(var(--k) * 0.12); flex: none; background: linear-gradient(160deg, #fffdf7, #efe9da); color: #1d1f22; display: grid; place-items: center; box-shadow: -3px 5px 14px rgba(0, 0, 0, 0.45); animation: dagit 0.42s calc(min(var(--i, 0), 2) * 90ms) cubic-bezier(0.2, 0.8, 0.3, 1) backwards; }
  .kart i { position: absolute; top: 7%; left: 9%; font-style: normal; font-weight: 800; font-size: calc(var(--k) * 0.2); line-height: 1.02; text-align: center; }
  .kart i.ters { top: auto; left: auto; right: 9%; bottom: 7%; transform: rotate(180deg); }
  .kart b { font-size: calc(var(--k) * 0.52); font-weight: 400; }
  .kirmizi { color: #c0392b; }
  .arka { background: radial-gradient(circle, rgba(227, 194, 112, 0.4) 0 16%, transparent 17%), repeating-linear-gradient(45deg, #5b1f2a 0 6px, #7a2a38 6px 12px); box-shadow: inset 0 0 0 4px #f3ecda, -3px 5px 14px rgba(0, 0, 0, 0.45); }
  @keyframes dagit { from { transform: translate(var(--gelis-x, 38vw), var(--gelis-y, -26vh)) rotate(24deg); opacity: 0; } }
</style>
