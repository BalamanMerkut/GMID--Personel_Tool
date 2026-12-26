<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Her sayfanın üstünde, hep aynı yerde duran bölüm sekmeleri; canlı sayı ve "yeni" noktası taşır.
  // Sekmeler sığmazsa kaydırılır, seçili olan görünür kalır.
  import { flip } from "svelte/animate";
  import Icon from "../Icon.svelte";
  import { tabOf, type NavGroup } from "../nav";
  import { rozet } from "../rozet.svelte";
  import { menu, sekmeTasi, sekmeTus, siraliSekmeler } from "../menu.svelte";
  import { surukle } from "../surukle";
  import { yeniMi } from "../yenilik.svelte";

  let { group, current, onnavigate }: { group: NavGroup; current: string; onnavigate: (id: string) => void } = $props();
  const acik = $derived(tabOf(current, group));
  let kok: HTMLElement | undefined = $state();
  let genis = $state(0);
  let tutulan = $state<string | null>(null);
  const sirali = $derived((void menu.sekmeler, siraliSekmeler(group)));
  // Sekmeye dönünce içindeki son ekran açılır.
  const son: Record<string, string> = {};
  $effect(() => {
    if (acik) son[acik.id] = current;
    // Pencere ya da menü daralınca da seçili sekme görünür kalsın.
    void genis;
    kok?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
</script>

{#if group.tabs.length > 1}
  <nav class="sekme" aria-label="{group.label} bölümleri" bind:this={kok} bind:clientWidth={genis} data-surukle>
    {#each sirali as t (t.id)}
      {@const r = t.parts.map((p) => rozet(p.id)).find((x) => x)}
      <button
        class:on={t.id === acik?.id}
        class:tutulan={tutulan === t.id}
        data-tok={t.id}
        use:surukle={{ id: t.id, eksen: "x", tasi: (id, h) => sekmeTasi(group, id, h), durum: (x) => (tutulan = x) }}
        onkeydown={(e) => sekmeTus(e, group, t.id)}
        animate:flip={{ duration: 160 }}
        aria-current={t.id === acik?.id ? "page" : undefined} onclick={() => t.id !== acik?.id && onnavigate(son[t.id] ?? t.id)}>
        <span class="sm"><Icon name={t.icon} size={16} /></span>
        <span>{t.label}</span>
        {#if r}<i class="bd {r.ton}" class:dot={!r.yazi} title={r.ipucu}>{r.yazi}</i>
        {:else if t.id !== acik?.id && t.parts.some((p) => yeniMi(p.id))}<i class="yeni" title="Burada yeni bir şey var"></i>{/if}
      </button>
    {/each}
  </nav>
{/if}

<style>
  .sekme { position: relative; display: flex; gap: 4px; padding: 0 22px; overflow-x: auto; scrollbar-width: none; container-type: inline-size; }
  .sekme::-webkit-scrollbar { display: none; }
  button {
    display: inline-flex; align-items: center; gap: 8px; flex: none; padding: 9px 12px 11px; border: 0; border-bottom: 2px solid transparent;
    background: none; color: var(--muted); font: 600 14px var(--f-body); white-space: nowrap; border-radius: 8px 8px 0 0; transition: color 0.15s, border-color 0.15s, background 0.15s;
  }
  button:hover { color: var(--text); background: rgba(255, 255, 255, 0.04); }
  .on { color: var(--gold-glow); border-bottom-color: var(--gold); }
  .tutulan { color: var(--gold-glow); background: rgba(227, 194, 112, 0.14); box-shadow: inset 0 0 0 1px var(--gold); }
  .bd { font-style: normal; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; font-size: 12px; font-weight: 700; display: grid; place-items: center; background: var(--teal); color: #071415; }
  .bd.red { background: #e5484d; color: #fff; }
  .bd.dot { min-width: 9px; width: 9px; height: 9px; padding: 0; animation: goz 1.2s ease-in-out infinite; }
  .yeni { width: 8px; height: 8px; border-radius: 50%; background: var(--gold); box-shadow: 0 0 8px var(--gold); }
  @keyframes goz { 50% { opacity: 0.35; } }
  .sm { display: grid; }
  /* Dar yerde simgeler gider, yazılar kalır: beş sekme de sığar. */
  @container (max-width: 680px) { .sm { display: none; } button { padding-inline: 10px; } }
  @media (max-width: 1100px) { .sekme { padding: 0 14px; } }
  @media (prefers-reduced-motion: reduce) { .bd.dot { animation: none; } }
</style>
