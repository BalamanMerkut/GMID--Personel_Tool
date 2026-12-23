<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Güncellemeden sonra bir kez, sağ altta, Giriş Salonu'nda: bu sürümde ne geldi. Kapatınca ya da sayfaya bakınca bir daha çıkmaz.
  import { fly } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import { kartKapat, yenilik } from "../yenilik.svelte";
  import { SON } from "../yenilikler";

  let { onnavigate }: { onnavigate: (id: string) => void } = $props();
</script>

{#if yenilik.hazir && yenilik.kart < SON.v}
  <aside class="kart" aria-label="Yenilikler" transition:fly={{ y: 24, duration: 260 }}>
    <header><Icon name="sparkle" size={18} /><b>{SON.baslik}</b><button class="x" onclick={kartKapat} aria-label="Kapat"><Icon name="x" size={15} /></button></header>
    <ul>{#each SON.maddeler.slice(0, 3) as m (m.yazi)}<li>{m.yazi}</li>{/each}</ul>
    <div class="alt">
      <button class="btn sm" onclick={() => onnavigate("yenilikler")}>Hepsini göster</button>
      <button class="btn ghost sm" onclick={kartKapat}>Tamam</button>
    </div>
  </aside>
{/if}

<style>
  .kart { position: fixed; right: 18px; bottom: 18px; z-index: 60; width: min(380px, calc(100vw - var(--side-w) - 36px)); padding: 16px 18px; border-radius: 16px; background: linear-gradient(160deg, #1d2430, #171a1e 70%); border: 1px solid var(--gold-dim); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55); }
  header { display: flex; align-items: center; gap: 9px; color: var(--gold-glow); }
  b { flex: 1; font: 700 16px var(--f-display); }
  .x { border: 0; background: none; color: var(--muted); width: 28px; height: 28px; display: grid; place-items: center; border-radius: 8px; }
  .x:hover { background: rgba(255, 255, 255, 0.07); color: var(--text); }
  ul { margin: 10px 0 14px; padding-left: 18px; display: flex; flex-direction: column; gap: 6px; font-size: 14px; line-height: 1.45; color: var(--text); }
  .alt { display: flex; gap: 8px; }
</style>
