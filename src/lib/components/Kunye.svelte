<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyunun künyesi: Tasarımcı, Yönetmen, Geliştirici, Yayımcı. Ada basınca (onsec verildiyse) o adın öteki oyunları gelir.
  // Kaynaklarda olmayan oyunda kalemle elle yazılır.
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { ALANLAR } from "../kunye";
  import { notify } from "../toast.svelte";
  import type { Game } from "../types";

  let { oyun, onsec }: { oyun: Game; onsec?: (ad: string) => void } = $props();
  let duzenle = $state(false);
  let taslak = $state<Record<string, string>>({});

  // Yönetmen her oyunda ayrı yazılmaz: boşsa satırı da görünmez.
  const satirlar = $derived(ALANLAR.map((a) => ({ ...a, adlar: a.al(oyun) })).filter((a) => a.adlar.length || a.id !== "yonetmen"));

  function ac() {
    taslak = Object.fromEntries(ALANLAR.map((a) => [a.id, a.al(oyun).join("; ")]));
    duzenle = true;
  }
  const bol = (v: string) => v.split(";").map((x) => x.trim()).filter(Boolean);
  async function kaydet() {
    try {
      await api.games.setCredits(oyun.id, { tasarimci: bol(taslak.tasarimci), yonetmen: bol(taslak.yonetmen), gelistirici: bol(taslak.gelistirici), yayimci: bol(taslak.yayimci) });
      duzenle = false;
    } catch (e) {
      notify(String(e), "info");
    }
  }
</script>

{#if duzenle}
  <form class="kunye duz" onsubmit={(e) => (e.preventDefault(), void kaydet())}>
    {#each ALANLAR as a (a.id)}
      <label><span>{a.ad}</span><input bind:value={taslak[a.id]} maxlength="400" placeholder="Birden çoksa ; ile ayır" /></label>
    {/each}
    <div class="son"><button type="button" class="btn ghost" onclick={() => (duzenle = false)}>Vazgeç</button><button class="btn">Kaydet</button></div>
  </form>
{:else}
  <div class="kunye">
    {#each satirlar as a (a.id)}
      <div class="alan">
        <span class="et">{a.ad}</span>
        {#if a.adlar.length}
          <span class="adlar">
            {#each a.adlar as ad (ad)}{#if onsec}<button onclick={() => onsec(ad)} title="{ad}: puanladığın öteki oyunları">{ad}</button>{:else}<b>{ad}</b>{/if}{/each}
          </span>
        {:else}<span class="yok">Bilinmiyor</span>{/if}
      </div>
    {/each}
    <button class="kalem" onclick={ac} title="Künyeyi düzelt" aria-label="Künyeyi düzelt"><Icon name="edit" size={14} /></button>
  </div>
{/if}

<style>
  .kunye { position: relative; display: grid; grid-template-columns: repeat(auto-fit, minmax(128px, 1fr)); gap: 12px 16px; padding: 14px 40px 14px 16px; border-radius: 12px; border: 1px solid rgba(227, 194, 112, 0.28); background: linear-gradient(135deg, rgba(227, 194, 112, 0.08), rgba(255, 255, 255, 0.02)); }
  .alan { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .et { font-size: 12px; font-weight: 600; color: var(--gold); }
  .adlar { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; font-size: 14px; font-weight: 600; line-height: 1.4; overflow-wrap: anywhere; }
  .adlar b { font-weight: 600; }
  .adlar button { display: inline; border: 0; background: none; padding: 0; color: var(--text); font: inherit; text-align: left; cursor: pointer; border-radius: 3px; }
  .adlar button:hover { color: var(--gold-glow); text-decoration: underline; text-underline-offset: 3px; }
  .yok { font-size: 14px; color: var(--dim); }
  .kalem { position: absolute; top: 8px; right: 8px; width: 30px; height: 30px; display: grid; place-items: center; border: 0; border-radius: 8px; background: none; color: var(--dim); }
  .kalem:hover { color: var(--gold-glow); background: rgba(255, 255, 255, 0.06); }
  .duz { grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); padding: 14px 16px; }
  .duz label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; font-weight: 600; color: var(--gold); }
  .duz input { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 9px; padding: 8px 10px; color: var(--text); font-size: 14px; }
  .duz input:focus { border-color: var(--gold-dim); outline: none; }
  .son { grid-column: 1 / -1; display: flex; justify-content: flex-end; gap: 8px; }
</style>
