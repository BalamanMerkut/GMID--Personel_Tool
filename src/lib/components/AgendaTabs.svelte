<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Ajanda'nın üstteki kısayolları: Notlar · Hatırlatıcılar · Sayaç · Ders Kaydı. Başlığın yanında durur; seçili olan
  // altın ve yazılı, dar pencerede diğerleri yalnız simge.
  import Icon from "../Icon.svelte";
  import { flip } from "svelte/animate";
  import { menu, sekmeTasi, sekmeTus, siraliSekmeler } from "../menu.svelte";
  import { surukle } from "../surukle";
  import type { NavGroup } from "../nav";
  import { rozet } from "../rozet.svelte";

  let { group, current, onnavigate }: { group: NavGroup; current: string; onnavigate: (id: string) => void } = $props();
  let tutulan = $state<string | null>(null);
  const tabs = $derived((void menu.sekmeler, siraliSekmeler(group)));
</script>

<nav class="atabs" aria-label="Ajanda bölümleri" data-surukle>
  {#each tabs as t (t.id)}
    {@const r = rozet(t.id)}
    <button
      class="tab"
      class:tutulan={tutulan === t.id}
      data-tok={t.id}
      use:surukle={{ id: t.id, eksen: "x", tasi: (id, h) => sekmeTasi(group, id, h), durum: (x) => (tutulan = x) }}
      onkeydown={(e) => sekmeTus(e, group, t.id)}
      animate:flip={{ duration: 160 }}
      class:on={t.id === current} aria-current={t.id === current ? "page" : undefined} title={t.label} aria-label={t.label} onclick={() => t.id !== current && onnavigate(t.id)}>
      <Icon name={t.icon} size={17} />
      <span class="lb">{t.label}</span>
      {#if r}<i class="bd {r.ton}" class:dot={!r.yazi} title={r.ipucu}>{r.yazi}</i>{/if}
    </button>
  {/each}
</nav>

<style>
  .tutulan { box-shadow: inset 0 0 0 1px var(--gold); }
  .atabs { position: relative; display: flex; align-items: center; gap: 2px; padding: 4px; border-radius: 12px; background: rgba(255, 255, 255, 0.035); border: 1px solid var(--line); min-width: 0; }
  .tab { position: relative; display: inline-flex; align-items: center; gap: 7px; border: 0; background: transparent; color: var(--muted); font: 600 13.5px var(--f-body); padding: 7px 13px; border-radius: 9px; cursor: pointer; white-space: nowrap; transition: background 0.15s, color 0.15s; }
  .tab:hover:not(.on) { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .tab.on { color: #1a1408; background: var(--gold); box-shadow: 0 4px 14px rgba(227, 194, 112, 0.22); cursor: default; }
  .bd { font-style: normal; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; font-size: 12px; font-weight: 700; display: grid; place-items: center; }
  .bd.teal { background: var(--teal); color: #071415; }
  .bd.red { background: #e5484d; color: #fff; }
  .bd.dot { min-width: 9px; width: 9px; height: 9px; padding: 0; animation: goz 1.2s ease-in-out infinite; }
  .tab.on .bd.teal { background: rgba(26, 20, 8, 0.82); color: var(--gold-glow); }
  @keyframes goz { 50% { opacity: 0.35; } }
  /* Dar pencerede seçili olmayan kısayollar yalnız simge. */
  @media (max-width: 1480px) {
    .tab:not(.on) .lb { display: none; }
    .tab:not(.on) { padding: 7px 11px; }
    .tab:not(.on) .bd { position: absolute; top: -5px; right: -3px; min-width: 16px; height: 16px; padding: 0 3px; }
    .tab:not(.on) .bd.dot { min-width: 8px; width: 8px; height: 8px; top: 3px; right: 3px; }
  }
  @media (prefers-reduced-motion: reduce) { .bd.dot { animation: none; } }
</style>
