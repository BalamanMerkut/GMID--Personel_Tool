<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun Masaları: üstte oyun seçici (her oyun kendi keçe rengiyle), altında seçilen oyunun lobisi ya da masası.
  import Poker from "./Poker.svelte";
  import Rulet from "./Rulet.svelte";
  import Okey from "./Okey.svelte";
  import Emlak from "./Emlak.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import { getJson, setJson } from "../../settings.svelte";

  let { altin = $bindable(0) }: { altin: number } = $props();

  type OyunAdi = "poker" | "okey" | "rulet" | "emlak";
  const OYUNLAR: { ad: OyunAdi; baslik: string; alt: string; simge: string; kece: string }[] = [
    { ad: "poker", baslik: "Poker", alt: "Texas Hold'em · 2-6 kişi", simge: "poker", kece: "yesil" },
    { ad: "okey", baslik: "Okey", alt: "4 kişi · bilgisayar eşli", simge: "okey", kece: "yesil" },
    { ad: "rulet", baslik: "Rulet", alt: "Ortak çark · 8 kişi", simge: "rulet", kece: "bordo" },
    { ad: "emlak", baslik: "Malikâne Emlak", alt: "Mülk oyunu · 2-6 kişi", simge: "emlak", kece: "lacivert" },
  ];
  let secili = $state<OyunAdi>(getJson("salon.oyun", "poker"));
  function sec(o: OyunAdi) {
    secili = o;
    void setJson("salon.oyun", o);
  }
</script>

<nav class="secici" aria-label="Oyun seç">
  {#each OYUNLAR as o (o.ad)}
    <button class="oyun {o.kece}" aria-pressed={secili === o.ad} onclick={() => sec(o.ad)}>
      <span class="madalyon"><OyunSimge ad={o.simge} boy={24} /></span>
      <span class="tx"><b>{o.baslik}</b><small>{o.alt}</small></span>
    </button>
  {/each}
</nav>

{#key secili}
  {#if secili === "rulet"}<Rulet bind:altin />{:else if secili === "okey"}<Okey bind:altin />{:else if secili === "emlak"}<Emlak bind:altin />{:else}<Poker bind:altin />{/if}
{/key}

<style>
  .secici { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 10px; }
  .oyun {
    position: relative; display: flex; align-items: center; gap: 12px; padding: 12px 14px; border-radius: 18px; cursor: pointer; text-align: left;
    border: 1px solid var(--line); color: var(--text); overflow: hidden; transition: border-color 0.2s, transform 0.2s, box-shadow 0.2s;
    background: linear-gradient(120deg, var(--k1) 0%, rgba(34, 37, 42, 0.96) 62%);
  }
  .oyun.yesil { --k1: rgba(29, 107, 67, 0.55); --k2: #1d6b43; }
  .oyun.bordo { --k1: rgba(109, 31, 42, 0.6); --k2: #6d1f2a; }
  .oyun.lacivert { --k1: rgba(29, 58, 107, 0.6); --k2: #1d3a6b; }
  .oyun:hover { transform: translateY(-2px); border-color: var(--gold-dim); }
  .oyun[aria-pressed="true"] { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold), 0 8px 22px rgba(0, 0, 0, 0.35); }
  .madalyon {
    width: 44px; height: 44px; flex: none; border-radius: 50%; display: grid; place-items: center; font-size: 22px; color: #f6efd9;
    background: radial-gradient(circle at 50% 35%, rgba(255, 255, 255, 0.18), transparent 60%), var(--k2);
    border: 3px solid #5a3b1e; box-shadow: 0 0 0 1.5px rgba(227, 194, 112, 0.5), 0 4px 10px rgba(0, 0, 0, 0.45);
  }
  .tx { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .tx b { font-family: var(--f-display); font-size: 15px; }
  .tx small { color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
