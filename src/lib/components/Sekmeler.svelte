<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  import type { IconName } from "../icons";
  export type Sekme<T extends string> = { id: T; ad: string; simge?: IconName; sayi?: number | string; kapali?: boolean; ipucu?: string };
</script>

<script lang="ts" generics="T extends string">
  // Uygulamanın tek sekme bileşeni: koyu oluk içinde sekmeler, seçilenin altın zemini kayarak geçer.
  // Ok tuşlarıyla gezilir (sekme düzeni, erişilebilir: role=tablist/tab).
  import Icon from "../Icon.svelte";

  let {
    sekmeler,
    secili,
    sec,
    boy = "orta",
    etiket = "Sekmeler",
  }: { sekmeler: Sekme<T>[]; secili: T; sec: (id: T) => void; boy?: "kucuk" | "orta"; etiket?: string } = $props();

  let kok: HTMLDivElement | undefined = $state();
  let dugmeler: HTMLButtonElement[] = $state([]);
  let olcu = $state(0);
  const ind = $derived.by(() => {
    void olcu;
    const el = dugmeler[sekmeler.findIndex((s) => s.id === secili)];
    return el ? { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight } : null;
  });

  // Yazı tipi geç yüklenince ya da pencere daralınca (sekmeler alt satıra kayar) zemin yeniden ölçülsün.
  $effect(() => {
    if (!kok) return;
    const ro = new ResizeObserver(() => olcu++);
    ro.observe(kok);
    return () => ro.disconnect();
  });

  function tus(e: KeyboardEvent) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const acik = sekmeler.filter((s) => !s.kapali);
    const i = acik.findIndex((s) => s.id === secili);
    const j = (i + (e.key === "ArrowRight" ? 1 : -1) + acik.length) % acik.length;
    e.preventDefault();
    sec(acik[j].id);
    dugmeler[sekmeler.indexOf(acik[j])]?.focus();
  }
</script>

<div class="sekmeler {boy}" role="tablist" aria-label={etiket} bind:this={kok} onkeydown={tus} tabindex="-1">
  {#if ind}<i class="ind" style:transform="translate({ind.x}px, {ind.y}px)" style:width="{ind.w}px" style:height="{ind.h}px"></i>{/if}
  {#each sekmeler as s, i (s.id)}
    <button
      bind:this={dugmeler[i]}
      role="tab"
      aria-selected={secili === s.id}
      tabindex={secili === s.id ? 0 : -1}
      class:on={secili === s.id}
      disabled={s.kapali}
      title={s.ipucu}
      onclick={() => sec(s.id)}
    >
      {#if s.simge}<Icon name={s.simge} size={boy === "kucuk" ? 13 : 15} />{/if}{s.ad}{#if s.sayi !== undefined && s.sayi !== ""}<span class="n tnum">{s.sayi}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .sekmeler { position: relative; display: inline-flex; align-self: flex-start; width: fit-content; flex-wrap: wrap; gap: 2px; padding: 4px; border-radius: 14px; background: rgba(10, 11, 13, 0.55); border: 1px solid var(--line); max-width: 100%; outline: none; }
  button { position: relative; z-index: 1; display: inline-flex; align-items: center; gap: 7px; padding: 7px 14px; border: 0; border-radius: 10px; background: transparent; color: var(--muted); font: inherit; font-size: 13.5px; font-weight: 600; cursor: pointer; transition: color 0.2s; white-space: nowrap; }
  .kucuk button { padding: 5px 11px; font-size: 12.5px; gap: 6px; }
  button:hover:not(:disabled) { color: var(--text); }
  button:disabled { opacity: 0.4; cursor: default; }
  button:focus-visible { outline: 2px solid var(--gold-dim); outline-offset: 1px; }
  button.on, button.on:hover:not(:disabled) { color: #1b1608; }
  .n { padding: 0 6px; border-radius: 999px; font-size: 12px; font-weight: 700; background: rgba(255, 255, 255, 0.07); color: var(--dim); transition: background 0.2s, color 0.2s; }
  button.on .n { background: rgba(27, 22, 8, 0.16); color: #1b1608; }
  .ind { position: absolute; left: 0; top: 0; border-radius: 10px; background: linear-gradient(180deg, var(--gold-glow), var(--gold)); box-shadow: 0 4px 14px rgba(227, 194, 112, 0.25); transition: transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1), width 0.28s cubic-bezier(0.2, 0.8, 0.2, 1), height 0.28s; pointer-events: none; }
  @media (prefers-reduced-motion: reduce) { .ind { transition: none; } }
</style>
