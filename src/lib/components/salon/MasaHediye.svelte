<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyuncunun yerinde duran hediye: altlığın üstünde bardak. Nereye konacağını masa söyler (`stil`).
  import { ikramAdi, masada } from "../../ikram.svelte";
  import IkramSimge from "./IkramSimge.svelte";
  let { kisi, boy = 46, stil = "" }: { kisi: string | null | undefined; boy?: number; stil?: string } = $props();
  const h = $derived(kisi ? masada.ikram[kisi] : undefined);
</script>

{#if h}{#key h.bitis}<span class="hediye" style="--b:{boy}px;{stil}" title="{ikramAdi(h.tur)} · {h.kimden} gönderdi"><IkramSimge tur={h.tur} boy={Math.round(boy * 0.86)} /></span>{/key}{/if}

<style>
  .hediye { flex: none; display: grid; place-items: center; width: var(--b); height: var(--b); z-index: 3; border-radius: 50%; background: radial-gradient(circle at 40% 32%, #8a5a34, #4b2c17 72%); box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.55), 0 5px 12px rgba(0, 0, 0, 0.5); animation: kon 0.35s cubic-bezier(0.2, 1.6, 0.4, 1); }
  .hediye :global(svg) { filter: drop-shadow(0 2px 2px rgba(0, 0, 0, 0.5)); }
  @keyframes kon { from { scale: 0.6; } }
</style>
