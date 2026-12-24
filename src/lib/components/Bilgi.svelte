<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "?" düğmesi: uzun açıklama burada saklı durur; üzerine gelince ya da basınca küçük bir kutuda okunur.
  // Kutu pencereye göre yerleşir (kaydırılan panellerde kırpılmaz).
  import type { Snippet } from "svelte";
  let { children, ad = "Açıklama" }: { children: Snippet; ad?: string } = $props();
  let acik = $state(false);
  let sabit = $state(false);
  let dugme: HTMLButtonElement | undefined = $state();
  let yer = $state({ x: 0, y: 0, ust: false });
  const EN = 340;
  function ac() {
    if (!dugme) return;
    const r = dugme.getBoundingClientRect();
    const ust = r.bottom > window.innerHeight * 0.65;
    yer = { x: Math.max(8, Math.min(window.innerWidth - EN - 8, r.left - 24)), y: ust ? window.innerHeight - r.top + 8 : r.bottom + 8, ust };
    acik = true;
  }
  const kapat = () => (acik = sabit = false);
</script>

<svelte:window onkeydowncapture={(e) => e.key === "Escape" && acik && (e.preventDefault(), kapat())} onscrollcapture={() => acik && kapat()} />

<button
  bind:this={dugme} type="button" class="soru" class:acik aria-label={ad} aria-expanded={acik}
  onmouseenter={ac} onmouseleave={() => !sabit && (acik = false)} onblur={kapat}
  onclick={(e) => (e.preventDefault(), e.stopPropagation(), sabit ? kapat() : (ac(), (sabit = true)))}
>?</button>
{#if acik}<span class="kutu" role="tooltip" style:left="{yer.x}px" style:top={yer.ust ? null : `${yer.y}px`} style:bottom={yer.ust ? `${yer.y}px` : null}>{@render children()}</span>{/if}

<style>
  .soru { width: 19px; height: 19px; padding: 0; margin-left: 4px; border-radius: 50%; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--muted); font: 700 12px/1 var(--f-body); display: inline-grid; place-items: center; vertical-align: 1px; flex: none; position: relative; }
  .soru::after { content: ""; position: absolute; inset: -7px; }
  .soru:hover, .soru.acik { border-color: var(--gold); color: var(--gold-glow); }
  .kutu { position: fixed; z-index: 200; width: 340px; max-width: calc(100vw - 16px); padding: 12px 14px; border-radius: 12px; border: 1px solid var(--gold-dim); background: #1d2127; color: var(--text); font: 400 13.5px/1.5 var(--f-body); letter-spacing: 0; text-transform: none; white-space: normal; box-shadow: 0 16px 40px rgba(0, 0, 0, 0.55); pointer-events: none; }
</style>
