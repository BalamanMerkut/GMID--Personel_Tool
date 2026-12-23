<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Paylaşılan kapak/afiş (sunucudaki ya da Steam'deki adres); açılamazsa baş harfler.
  import { tamAdres } from "../../social.svelte";
  let {
    url,
    ad,
    en = "100%",
    oran = "2 / 3",
    kose = 10,
  }: { url: string | null | undefined; ad: string; en?: string; oran?: string; kose?: number } = $props();
  const tam = $derived(tamAdres(url));
  let kirik = $state(false);
  $effect(() => {
    void tam;
    kirik = false;
  });
  /** Kapağı olmayan her oyun/film hep aynı renkte. */
  const renk = $derived([...ad].reduce((h, c) => (h * 31 + c.codePointAt(0)!) % 360, 7));
  const bas = $derived(ad.split(/\s+/).map((p) => p[0] ?? "").join("").slice(0, 2).toUpperCase());
</script>

{#if tam && !kirik}
  <img class="kapak" src={tam} alt="" loading="lazy" onerror={() => (kirik = true)} style:width={en} style:aspect-ratio={oran} style:border-radius="{kose}px" />
{:else}
  <span class="kapak yok" style:--h={renk} style:width={en} style:aspect-ratio={oran} style:border-radius="{kose}px">{bas}</span>
{/if}

<style>
  .kapak { display: block; flex: none; object-fit: cover; background: #1d2026; }
  .yok { display: grid; place-items: center; background: linear-gradient(150deg, hsl(var(--h) 34% 32%), hsl(var(--h) 30% 13%)); color: hsl(var(--h) 45% 78%); font: 800 1.1em var(--f-display); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.07); }
</style>
