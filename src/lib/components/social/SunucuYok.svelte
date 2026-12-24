<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // GMID sunucusuna ulaşılamayınca topluluk ekranlarında: ışıkları sönük malikâne, sebebi ve "Yeniden dene".
  // Ulaşılıyorsa hiçbir şey çizmez. `buyuk`: ekranda gösterilecek başka bir şey yokken ortada durur.
  import Icon from "../../Icon.svelte";
  import { community, joinDiscord } from "../../community.svelte";
  import { gecici, sosyal, yenidenBaglan } from "../../social.svelte";

  let { buyuk = false }: { buyuk?: boolean } = $props();
  const yerel = $derived(/^http:\/\/(127\.0\.0\.1|localhost)/.test(sosyal.sunucu));
  const yazi = $derived(
    yerel
      ? "Bu bilgisayardaki GMID sunucusu kapalı görünüyor. Açınca burası kendiliğinden gelir."
      : gecici(sosyal.sunucu)
        ? "Arkadaşının bilgisayarı kapalı olabilir. Açıldığı hâlde gelmezse Discord'daki karttan yeniden Bağlan'a bas."
        : "GMID sunucusuna ulaşılamıyor. Geri gelince burası kendiliğinden yenilenir.",
  );
  let deniyor = $state(false);
  function dene() {
    deniyor = true;
    yenidenBaglan();
    setTimeout(() => (deniyor = false), 2500);
  }
</script>

{#if sosyal.anahtar && sosyal.ulasilamiyor}
  <section class="sonuk" class:buyuk role="status">
    <svg viewBox="0 0 120 80" aria-hidden="true">
      <circle cx="96" cy="17" r="9" fill="#d9dfec" opacity=".85" /><circle cx="100" cy="14" r="8" fill="#171c2a" />
      <g fill="#8d97ad"><circle cx="14" cy="14" r="1" /><circle cx="40" cy="8" r="1" /><circle cx="68" cy="13" r="1" /><circle cx="110" cy="38" r="1" /></g>
      <path d="M0 80V70q30-9 60-5t60 0v15Z" fill="#10141d" />
      <path d="M22 72V38h5v4h5v-4h5v4h6V28h6v5h6v-5h8v5h6v-5h6v14h6v-4h5v4h5v-4h5v34Z" fill="#2b3142" />
      <path d="M60 28V14" stroke="#2b3142" stroke-width="2" /><path d="M61 14h11l-3 3 3 3H61Z" fill="#5b6177" />
      <g fill="#151a26"><rect x="29" y="50" width="6" height="8" rx="3" /><rect x="86" y="50" width="6" height="8" rx="3" /><rect x="48" y="39" width="6" height="8" rx="3" /><rect x="67" y="39" width="6" height="8" rx="3" /><path d="M53 72V61a7 7 0 0 1 15 0v11Z" /></g>
      <!-- Kapıda bekleyen tek fener -->
      <g class="fener"><circle cx="75" cy="62" r="9" fill="#e3a84a" opacity=".22" /><rect x="73" y="59" width="4" height="6" rx="1.5" fill="#ffcf7a" /></g>
    </svg>
    <div class="yazi"><b>Malikânenin ışıkları sönük</b><span class="sub">{yazi}</span></div>
    <div class="dugmeler">
      <button class="btn ghost sm" disabled={deniyor} onclick={dene}><Icon name="refresh" size={15} />{deniyor ? "Deneniyor…" : "Yeniden dene"}</button>
      {#if gecici(sosyal.sunucu) && community.discord}<button class="btn ghost sm" onclick={joinDiscord}><Icon name="discord" size={15} />Discord'u aç</button>{/if}
    </div>
  </section>
{/if}

<style>
  .sonuk {
    display: flex; align-items: center; gap: 16px; padding: 12px 16px; border-radius: 16px; border: 1px solid rgba(141, 151, 173, 0.28);
    background: linear-gradient(110deg, #171c2a, #15181e 75%);
  }
  svg { width: 108px; flex: none; }
  .yazi { flex: 1 1 200px; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .yazi b { font-family: var(--f-display); font-size: 15px; }
  .yazi .sub { font-size: 13px; line-height: 1.45; }
  .dugmeler { flex: none; display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; }
  .buyuk { flex-direction: column; text-align: center; gap: 14px; padding: 34px 24px; }
  .buyuk svg { width: 210px; }
  .buyuk .yazi { flex: none; max-width: 460px; align-items: center; }
  .buyuk .yazi b { font-size: 18px; }
  .buyuk .yazi .sub { font-size: 14px; }
  .fener { animation: titrek 3.4s steps(5) infinite; }
  @keyframes titrek { 0%, 100% { opacity: 1; } 45% { opacity: 0.55; } 60% { opacity: 0.9; } 75% { opacity: 0.65; } }
  @media (prefers-reduced-motion: reduce) { .fener { animation: none; } }
  @media (max-width: 700px) { .sonuk { flex-wrap: wrap; } }
</style>
