<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masada duran hediye: altlığın üstünde bardak. Nereye konacağını masa söyler (`stil` ya da saran kutu).
  // `ad` verilirse kimin hediyesi olduğu altında yazar ve yeri hep ayrılır (uçan bardak oraya konar).
  import { ikramAdi, masada } from "../../ikram.svelte";
  import IkramSimge from "./IkramSimge.svelte";
  let { kisi, boy = 46, stil = "", ad = "" }: { kisi: string | null | undefined; boy?: number; stil?: string; ad?: string } = $props();
  const h = $derived(kisi ? masada.ikram[kisi] : undefined);
</script>

{#snippet bardak()}
  {#if h}{#key h.bitis}<span class="hediye" style="--b:{boy}px;{ad ? "" : stil}" title="{ikramAdi(h.tur)} · {h.kimden} gönderdi"><IkramSimge tur={h.tur} boy={Math.round(boy * 0.86)} /></span>{/key}{/if}
{/snippet}

{#if !ad}{@render bardak()}
{:else if kisi}<span class="yer" class:dolu={h} style="--b:{boy}px;{stil}"><span class="alt" data-hediye={kisi}>{@render bardak()}</span>{#if h}<small>{ad}</small>{/if}</span>{/if}

<style>
  .hediye { flex: none; display: grid; place-items: center; width: var(--b); height: var(--b); z-index: 3; border-radius: 50%; background: radial-gradient(circle at 40% 32%, #8a5a34, #4b2c17 72%); box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.55), 0 5px 12px rgba(0, 0, 0, 0.5); animation: kon 0.35s cubic-bezier(0.2, 1.6, 0.4, 1); }
  /* `--boy`: masa küçük pencerede bardağı küçültebilir. */
  .yer { --bb: var(--boy, var(--b)); display: flex; flex-direction: column; align-items: center; gap: 4px; pointer-events: none; }
  .yer.dolu { pointer-events: auto; }
  .alt { width: var(--bb); height: var(--bb); }
  .alt .hediye { width: 100%; height: 100%; }
  .alt :global(svg) { max-width: 86%; max-height: 86%; }
  .yer small { max-width: 104px; padding: 1px 9px; border-radius: 999px; font-size: 12px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: #f6f1e4; background: rgba(0, 0, 0, 0.46); }
  .hediye :global(svg) { filter: drop-shadow(0 2px 2px rgba(0, 0, 0, 0.5)); }
  @keyframes kon { from { scale: 0.6; } }
</style>
