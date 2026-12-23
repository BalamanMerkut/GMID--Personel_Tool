<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Az kullanılan ayarlar: kapalı gelir, tıklayınca açılır.
  import type { Snippet } from "svelte";
  import Icon from "../Icon.svelte";
  let { children, baslik = "Gelişmiş", alt = "" }: { children: Snippet; baslik?: string; alt?: string } = $props();
</script>

<details>
  <summary><Icon name="chevr" size={16} /><b>{baslik}</b>{#if alt}<span>{alt}</span>{/if}</summary>
  <div class="ic">{@render children()}</div>
</details>

<style>
  summary { display: flex; align-items: center; gap: 9px; padding: 10px 14px; border: 1px solid var(--line); border-radius: 12px; background: rgba(23, 26, 30, 0.6); cursor: pointer; list-style: none; color: var(--muted); }
  summary::-webkit-details-marker { display: none; }
  summary:hover { border-color: var(--gold-dim); color: var(--text); }
  summary :global(svg) { transition: transform 0.18s; }
  details[open] summary :global(svg) { transform: rotate(90deg); }
  span { font-size: 13px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ic { display: flex; flex-direction: column; gap: 16px; padding-top: 14px; }
</style>
