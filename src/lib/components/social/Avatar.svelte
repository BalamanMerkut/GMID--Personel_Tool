<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kişinin Discord resmi (yoksa baş harfleri) ve çevrim içi noktası (yeşil: çevrim içi, mor: oyunda).
  import gmidLogo from "../../../assets/gmid-logo.webp";
  import { ikramAdi, masada } from "../../ikram.svelte";
  import IkramSimge from "../salon/IkramSimge.svelte";
  import { sosyal, type Kisi } from "../../social.svelte";
  let { kisi, boy = 40, nokta = true }: { kisi: Kisi; boy?: number; nokta?: boolean } = $props();
  const bas = $derived(kisi.ad.split(/\s+/).map((p) => p[0] ?? "").join("").slice(0, 2).toUpperCase());
  const c = $derived(sosyal.cevrimici[kisi.id]);
  let kirik = $state(false);
  /** Oyun masasında önüne ısmarlanan (küçük listelerde çizilmez). */
  const ikram = $derived(boy >= 30 ? masada.ikram[kisi.id] : undefined);
</script>

<span class="av" data-kisi={kisi.id} style:width="{boy}px" style:height="{boy}px">
  {#if kisi.id === "gmid"}<img src={gmidLogo} alt="GMID" />{:else if kisi.avatar && !kirik}<img src={kisi.avatar} alt="" loading="lazy" onerror={() => (kirik = true)} />{:else}<span class="bas" style:font-size="{boy * 0.36}px">{bas}</span>{/if}
  {#if nokta && c}<i class:oyunda={!!c.oyun} title={c.oyun ? `${c.oyun} oynuyor` : "Çevrim içi"}></i>{/if}
  {#if ikram}{#key ikram.bitis}<span class="ikram" title="{ikramAdi(ikram.tur)} · {ikram.kimden} ısmarladı"><IkramSimge tur={ikram.tur} boy={Math.round(Math.max(24, boy * 0.58))} /></span>{/key}{/if}
</span>

<style>
  .av { position: relative; display: inline-block; flex: none; border-radius: 50%; vertical-align: middle; }
  img, .bas { width: 100%; height: 100%; border-radius: 50%; object-fit: cover; display: grid; place-items: center; }
  .bas { background: linear-gradient(135deg, #3a3f4a, #262a31); color: var(--gold); font-weight: 800; }
  i { position: absolute; right: 0; bottom: 0; width: 28%; height: 28%; min-width: 9px; min-height: 9px; border-radius: 50%; background: var(--good); box-shadow: 0 0 0 2.5px #1b1d22; }
  .ikram { position: absolute; right: -30%; bottom: -16%; display: flex; filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.6)); animation: kon 0.5s cubic-bezier(0.2, 1.6, 0.4, 1); }
  @keyframes kon { from { opacity: 0; transform: translateY(-26px) scale(1.5); } }
  i.oyunda { background: #8b7cf6; }
</style>
