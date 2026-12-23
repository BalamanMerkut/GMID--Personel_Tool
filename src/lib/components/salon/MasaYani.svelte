<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masanın yanındaki panel (bütün masa oyunlarında aynı): üstte "masa aç" ya da bakılan masaya "otur" kartı, altında
  // açık masaların listesi. Masanın üstünü hiç kapatmaz. Oturunca gizlenir, üst çubuktaki "Masalar" ile geri gelir.
  import type { Snippet } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import type { LobiOda, OdaOyunu } from "../../salon-oda";
  import BaskaMasa from "./BaskaMasa.svelte";
  import OyunSimge from "./OyunSimge.svelte";

  let {
    simge, kece = "yesil", odalar, secili, oturuyor, mesgul = false, oturulur, yeni, otur, izle, bosMasa, kapat,
    ayarlar, oturAyari, ek, acilir = true, baska = null, git, kalkti,
  }: {
    simge: string;
    kece?: "yesil" | "bordo" | "lacivert";
    odalar: LobiOda[];
    /** Bakılan masa; null: boş masa (yeni masa kartı). */
    secili: number | null;
    oturuyor: boolean;
    mesgul?: boolean;
    oturulur: (o: LobiOda) => boolean;
    yeni: () => void;
    otur: (id: number) => void;
    izle: (id: number) => void;
    bosMasa: () => void;
    kapat: () => void;
    /** Yeni masanın ayarları. */
    ayarlar?: Snippet;
    /** Bakılan masaya otururken seçilenler (pokerde getirilecek fiş). */
    oturAyari?: Snippet;
    /** "Masayı aç"ın yanındaki ikinci düğme. */
    ek?: Snippet;
    acilir?: boolean;
    baska?: { id: number; oyun: OdaOyunu } | null;
    git?: (oyun: OdaOyunu) => void;
    kalkti?: () => void;
  } = $props();

  const bakilan = $derived(odalar.find((o) => o.id === secili) ?? null);
  const dolu = (o: LobiOda) => o.koltuklar.filter(Boolean).length;
</script>

<aside class="yan-panel">
  {#if baska}
    <BaskaMasa {baska} {git} {kalkti} />
  {:else if !oturuyor && secili === null}
    <section class="kart">
      <header><b>Yeni masa</b><span>Açınca listede herkes görür</span></header>
      {#if ayarlar}{@render ayarlar()}{/if}
      <div class="dugmeler">
        <button class="btn ana" disabled={mesgul || !acilir} onclick={yeni}><Icon name="plus" size={16} />Masayı aç</button>
        {#if ek}{@render ek()}{/if}
      </div>
    </section>
  {:else if !oturuyor && bakilan}
    {@const olur = oturulur(bakilan)}
    <section class="kart">
      <header><b>{bakilan.sahip} masası</b><span>{bakilan.alt}</span></header>
      {#if olur}
        {#if oturAyari}{@render oturAyari()}{/if}
        <button class="btn ana" disabled={mesgul} onclick={() => otur(bakilan.id)}><Icon name="users" size={16} />Masaya otur</button>
      {:else}<p class="not">{dolu(bakilan) >= bakilan.koltuklar.length ? "Masa dolu, izliyorsun." : "Oyun sürüyor, izliyorsun. Bitince oturabilirsin."}</p>{/if}
    </section>
  {/if}

  <section class="kart liste">
    <header class="satirda">
      <b>Açık masalar{#if odalar.length}<i>{odalar.length}</i>{/if}</b>
      {#if oturuyor}<button class="kapat" onclick={kapat} aria-label="Masalar listesini kapat"><Icon name="x" size={16} /></button>
      {:else if secili !== null && !baska}<button class="btn ghost sm" onclick={bosMasa}><Icon name="plus" size={14} />Masa aç</button>{/if}
    </header>
    {#if !odalar.length}
      <p class="not">Henüz açık masa yok. İlk masayı sen aç, arkadaşların burada görsün.</p>
    {/if}
    <div class="satirlar">
      {#each odalar as o (o.id)}
        {@const olur = oturulur(o)}
        <article class:secili={o.id === secili}>
          <button class="bak" onclick={() => !oturuyor && izle(o.id)} disabled={oturuyor} title={oturuyor ? "Başka masaya bakmak için önce masandan kalk" : "Masaya bak"}>
            <span class="masa {kece}"><OyunSimge ad={simge} boy={18} /><small>{dolu(o)}/{o.koltuklar.length}</small></span>
            <span class="tx">
              <b>{o.sahip} masası</b>
              <span>{o.alt}</span>
              {#if o.not}<span class="ek-not">{o.not}</span>{/if}
              <span class="durum" class:canli={o.oynaniyor}><i></i>{oturuyor && o.id === secili ? "Senin masan" : o.durum}</span>
              <span class="yuzler">
                {#each o.koltuklar as k, i (i)}
                  {#if k?.bot}<span class="yuz" title={k.ad}>🤖</span>
                  {:else if k}<span class="yuz" title={k.ad}><Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={20} nokta={false} /></span>
                  {:else}<span class="yuz bos"></span>{/if}
                {/each}
              </span>
            </span>
          </button>
          {#if !oturuyor && o.id !== secili && olur}<button class="btn sm" disabled={mesgul || !!baska} onclick={() => (oturAyari ? izle(o.id) : otur(o.id))}>Otur</button>
          {:else if !oturuyor && o.id !== secili}<span class="rozet">{dolu(o) >= o.koltuklar.length ? "Dolu" : "Sürüyor"}</span>{/if}
        </article>
      {/each}
    </div>
  </section>
</aside>

<style>
  .yan-panel { display: flex; flex-direction: column; gap: 12px; min-width: 0; max-height: calc(100vh - 32px); }
  .kart { display: flex; flex-direction: column; gap: 14px; padding: 16px; border-radius: 20px; border: 1px solid rgba(227, 194, 112, 0.32); background: linear-gradient(180deg, rgba(34, 30, 24, 0.94), rgba(16, 15, 14, 0.94)); box-shadow: 0 16px 36px rgba(0, 0, 0, 0.4); }
  header { display: flex; flex-direction: column; gap: 2px; }
  header b { font: 700 18px var(--f-display); color: var(--gold-glow); }
  header span, .not { font-size: 12.5px; line-height: 1.45; color: rgba(255, 255, 255, 0.68); }
  .not { margin: 0; }
  .satirda { flex-direction: row; align-items: center; justify-content: space-between; min-height: 30px; }
  .satirda b { display: flex; align-items: center; gap: 8px; font-size: 16px; }
  .satirda b i { min-width: 20px; padding: 1px 6px; border-radius: 999px; text-align: center; font: 800 12px var(--f-body, inherit); color: #1b1608; background: var(--gold); }
  .kapat { display: grid; place-items: center; width: 30px; height: 30px; padding: 0; border: 0; border-radius: 50%; color: var(--muted); background: rgba(255, 255, 255, 0.06); }
  .kapat:hover { color: var(--text); background: rgba(255, 255, 255, 0.12); }
  .dugmeler { display: flex; flex-direction: column; gap: 8px; }
  .ana { justify-content: center; padding: 12px 18px; font-size: 15.5px; }
  .dugmeler > :global(.btn) { justify-content: center; }
  .liste { min-height: 120px; gap: 10px; overflow: hidden; }
  .satirlar { display: flex; flex-direction: column; gap: 8px; overflow-y: auto; margin: 0 -6px; padding: 0 6px; }
  .satirlar:empty { display: none; }
  article { display: flex; align-items: center; gap: 8px; padding: 9px 10px 9px 9px; border-radius: 15px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.03); transition: border-color 0.15s, background 0.15s; }
  article:hover { border-color: var(--gold-dim); }
  article.secili { border-color: var(--gold); background: rgba(227, 194, 112, 0.09); }
  .bak { flex: 1; min-width: 0; display: flex; align-items: center; gap: 11px; padding: 0; border: 0; background: none; color: inherit; text-align: left; }
  .bak:disabled { opacity: 1; cursor: default; }
  .masa { flex: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; width: 54px; height: 54px; border-radius: 50%; border: 4px solid #5a3b1e; color: #f6efd9; box-shadow: inset 0 0 12px rgba(0, 0, 0, 0.5), 0 3px 8px rgba(0, 0, 0, 0.45); }
  .masa small { font-size: 12px; font-weight: 800; line-height: 1; }
  .masa.yesil { background: radial-gradient(circle at 50% 35%, #2f8a5d, #17492f); }
  .masa.bordo { background: radial-gradient(circle at 50% 35%, #93303f, #4a131c); }
  .masa.lacivert { background: radial-gradient(circle at 50% 35%, #34599b, #142a50); }
  .tx { min-width: 0; display: flex; flex-direction: column; gap: 1px; font-size: 12px; color: rgba(255, 255, 255, 0.66); }
  .tx > b { font-size: 14px; color: #f6f1e4; }
  .tx > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .durum { display: flex; align-items: center; gap: 6px; }
  .durum i { width: 7px; height: 7px; flex: none; border-radius: 50%; background: #8a9097; }
  .durum.canli { color: var(--good); }
  .durum.canli i { background: var(--good); }
  .yuzler { display: flex; flex-wrap: wrap; gap: 2px; margin-top: 4px; }
  .ek-not { color: var(--gold-glow); }
  .yuz { flex: none; width: 20px; height: 20px; display: grid; place-items: center; border-radius: 50%; font-size: 13px; background: #22252a; }
  .yuz.bos { background: none; border: 1.5px dashed rgba(255, 255, 255, 0.25); }
  .rozet { flex: none; padding: 3px 9px; border-radius: 999px; font-size: 12px; font-weight: 700; color: rgba(255, 255, 255, 0.6); background: rgba(255, 255, 255, 0.07); }
</style>
