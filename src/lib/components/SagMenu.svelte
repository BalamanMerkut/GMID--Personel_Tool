<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import Icon from "../Icon.svelte";
  import { sagMenu, sagMenuKapat, type Is } from "../sagMenu.svelte";

  let kutu: HTMLElement | undefined = $state();
  let yer = $state({ x: 0, y: 0 });
  let bekleyen = $state<Is | null>(null);
  let onceki: HTMLElement | null = null;

  $effect(() => {
    if (!sagMenu.acik || !kutu) return;
    void sagMenu.isler;
    bekleyen = null;
    const { offsetWidth: w, offsetHeight: h } = kutu;
    yer = {
      x: Math.max(8, Math.min(sagMenu.x, innerWidth - w - 8)),
      y: sagMenu.y + h > innerHeight - 8 ? Math.max(8, sagMenu.ustten - h) : sagMenu.y,
    };
    onceki = document.activeElement as HTMLElement | null;
    kutu.focus();
    const disari = (e: Event) => !kutu?.contains(e.target as Node) && sagMenuKapat();
    window.addEventListener("pointerdown", disari, true);
    window.addEventListener("wheel", disari, true);
    window.addEventListener("blur", sagMenuKapat);
    window.addEventListener("resize", sagMenuKapat);
    return () => {
      window.removeEventListener("pointerdown", disari, true);
      window.removeEventListener("wheel", disari, true);
      window.removeEventListener("blur", sagMenuKapat);
      window.removeEventListener("resize", sagMenuKapat);
    };
  });

  function sec(i: Is) {
    if (i.onay && bekleyen !== i) {
      bekleyen = i;
      return;
    }
    sagMenuKapat();
    i.yap();
  }
  function tus(e: KeyboardEvent) {
    const d = [...(kutu?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const n = d.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape" || e.key === "Tab") {
      sagMenuKapat();
      onceki?.focus();
    } else if (e.key === "ArrowDown") d[(n + 1) % d.length]?.focus();
    else if (e.key === "ArrowUp") d[(n <= 0 ? d.length : n) - 1]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if sagMenu.acik}
  <div class="sm" role="menu" tabindex="-1" bind:this={kutu} style:left="{yer.x}px" style:top="{yer.y}px" onkeydown={tus} oncontextmenu={(e) => e.preventDefault()}>
    {#each sagMenu.isler as i, n (n)}
      {#if i}
        <button role="menuitem" class:onay={bekleyen === i} class:sil={!!i.onay} disabled={i.kapali} onclick={(e) => (e.stopPropagation(), sec(i))}>
          <span class="s">{#if i.simge}<Icon name={i.simge} size={16} />{/if}</span><span class="ad">{bekleyen === i ? i.onay : i.ad}</span>{#if i.secili}<Icon name="check" size={15} />{/if}
        </button>
      {:else}<hr />{/if}
    {/each}
  </div>
{/if}

<style>
  .sm { position: fixed; z-index: 95; min-width: 210px; max-width: 320px; max-height: calc(100vh - 16px); overflow-y: auto; padding: 6px; border-radius: 12px; background: #20242b; border: 1px solid var(--line-2); box-shadow: 0 18px 50px rgba(0, 0, 0, 0.55); outline: none; animation: ac 0.1s ease; }
  button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 10px; border: 0; border-radius: 8px; background: none; color: var(--text); font: inherit; font-size: 13.5px; text-align: left; }
  button:hover:not(:disabled), button:focus-visible { background: rgba(227, 194, 112, 0.13); outline: none; }
  button:disabled { opacity: 0.4; }
  .s { display: grid; place-items: center; width: 16px; color: var(--muted); }
  .ad { flex: 1; }
  .sil:hover, .sil.onay { color: #ff9a9a; }
  .sil.onay { background: rgba(224, 106, 106, 0.18) !important; font-weight: 600; }
  hr { margin: 5px 8px; border: 0; border-top: 1px solid var(--line); }
  @keyframes ac { from { opacity: 0; translate: 0 -4px; } }
  @media (prefers-reduced-motion: reduce) { .sm { animation: none; } }
</style>
