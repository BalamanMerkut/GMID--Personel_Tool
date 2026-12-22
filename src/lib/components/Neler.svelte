<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script module lang="ts">
  import type { IconName } from "../icons";
  export type Nel = { ikon: IconName; renk: string; ad: string; yazi: string };
</script>

<script lang="ts">
  // Boş ekranlarda "burada ne var" kartları (bilgi; tıklanmaz).
  import Icon from "../Icon.svelte";
  let { liste }: { liste: Nel[] } = $props();
</script>

<div class="neler">
  {#each liste as n (n.ad)}
    <div class="nel" style:--r={n.renk}>
      <span class="ikon"><Icon name={n.ikon} size={22} /></span>
      <b>{n.ad}</b>
      <span class="sub small">{n.yazi}</span>
    </div>
  {/each}
</div>

<style>
  .neler { display: grid; grid-template-columns: repeat(auto-fit, minmax(270px, 1fr)); gap: 12px; }
  .nel { display: flex; flex-direction: column; gap: 5px; padding: 16px; border-radius: 16px; border: 1px solid color-mix(in srgb, var(--r) 28%, transparent); background: linear-gradient(150deg, color-mix(in srgb, var(--r) 13%, transparent), rgba(255, 255, 255, 0.02) 65%), rgba(28, 30, 35, 0.75); }
  .ikon { display: grid; place-items: center; width: 42px; height: 42px; margin-bottom: 6px; border-radius: 12px; color: var(--r); background: color-mix(in srgb, var(--r) 16%, transparent); }
</style>
