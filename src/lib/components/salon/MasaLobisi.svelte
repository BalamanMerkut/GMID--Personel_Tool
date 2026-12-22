<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  export type LobiKoltuk = { ad: string; avatar: string | null; bot: boolean; kullanici?: string | null } | null;
  export type LobiOda = { id: number; sahip: string; alt: string; durum: string; oynaniyor: boolean; koltuklar: LobiKoltuk[] };
</script>

<script lang="ts">
  // Oyun lobisi (sunucu listesi gibi): her oda yukarıdan bakılan yuvarlak bir masa; koltuklarda oturanların
  // resimleri, boş koltuk gri "+" (tıklayınca o koltuğa oturulur). İlk kart "Yeni masa". Oyuna girince önce masa
  // açılır; bu liste masadaki "Masalar" düğmesiyle gelir.
  import type { Snippet } from "svelte";
  import Icon from "../../Icon.svelte";
  import type { OdaOyunu } from "../../salon-oda";
  import BaskaMasa from "./BaskaMasa.svelte";
  import Avatar from "../social/Avatar.svelte";
  import OyunSimge from "./OyunSimge.svelte";

  let {
    odalar,
    kece = "yesil",
    simge,
    yeniYazi = "Yeni masa",
    yeniAlt = "",
    mesgul = false,
    yeni,
    katil,
    ayarlar,
    baska = null,
    git,
    kalkti,
    izle,
    geri,
  }: {
    odalar: LobiOda[];
    kece?: "yesil" | "bordo" | "lacivert";
    simge: string;
    yeniYazi?: string;
    yeniAlt?: string;
    mesgul?: boolean;
    yeni: () => void;
    katil: (id: number, yer: number | null) => void;
    ayarlar?: Snippet;
    /** Kişi başka bir oyunun masasında oturuyor. */
    baska?: { id: number; oyun: OdaOyunu } | null;
    git?: (oyun: OdaOyunu) => void;
    kalkti?: () => void;
    /** Oturmadan masaya bakmak. */
    izle?: (id: number) => void;
    /** Listeden, bakılan masaya dönmek. */
    geri?: () => void;
  } = $props();

  // Koltuğun masa çevresindeki yeri (üstten saat yönünde).
  function yer(i: number, n: number) {
    const a = (i / n) * Math.PI * 2 - Math.PI / 2;
    return { x: 50 + Math.cos(a) * 41, y: 50 + Math.sin(a) * 41 };
  }
</script>

{#if geri}<button class="btn ghost sm masaya" onclick={geri}><Icon name="back" size={15} />Masaya dön</button>{/if}
{#if baska}<div class="baska-yer"><BaskaMasa {baska} {git} {kalkti} /></div>{/if}
<div class="lobi">
  <article class="masa-kart yeni">
    <div class="sahne">
      <div class="masa {kece} hayalet"><span class="amblem"><OyunSimge ad={simge} boy={30} /></span></div>
      <button class="arti-buyuk" disabled={mesgul} onclick={yeni} aria-label={yeniYazi}><Icon name="plus" size={26} /></button>
    </div>
    <div class="alt">
      <b>{yeniYazi}</b>
      {#if yeniAlt}<span class="sub small">{yeniAlt}</span>{/if}
      {#if ayarlar}<div class="ayar">{@render ayarlar()}</div>{/if}
    </div>
  </article>

  {#each odalar as o (o.id)}
    {@const dolu = o.koltuklar.filter(Boolean).length}
    <article class="masa-kart" class:oynaniyor={o.oynaniyor}>
      <div class="sahne">
        <div class="masa {kece}">
          <span class="amblem"><OyunSimge ad={simge} boy={30} /></span>
          <span class="doluluk">{dolu}/{o.koltuklar.length}</span>
        </div>
        {#each o.koltuklar as k, i (i)}
          {@const p = yer(i, o.koltuklar.length)}
          {#if k}
            <span class="koltuk" style:left="{p.x}%" style:top="{p.y}%" title={k.ad}>
              {#if k.bot}<span class="bot">🤖</span>{:else}<Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={34} nokta={false} />{/if}
            </span>
          {:else}
            <button class="koltuk bos" style:left="{p.x}%" style:top="{p.y}%" disabled={mesgul} onclick={() => katil(o.id, i)} title="Bu koltuğa otur" aria-label="Boş koltuk, otur"><Icon name="plus" size={14} /></button>
          {/if}
        {/each}
      </div>
      <div class="alt">
        <b>{o.sahip} masası</b>
        <span class="sub small">{o.alt}</span>
        <span class="durum" class:canli={o.oynaniyor}><i></i>{o.durum}</span>
      </div>
      <div class="dugmeler">
        {#if izle}<button class="btn ghost sm" onclick={() => izle(o.id)}>İzle</button>{/if}
        <button class="btn sm katil" disabled={mesgul || dolu >= o.koltuklar.length} onclick={() => katil(o.id, null)}>{dolu >= o.koltuklar.length ? "Dolu" : "Otur"}</button>
      </div>
    </article>
  {/each}
</div>

<style>
  .masaya { align-self: center; }
  .baska-yer { align-self: center; }
  .dugmeler { display: flex; justify-content: center; gap: 8px; }
  .lobi { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 270px)); justify-content: center; gap: 16px; }
  .masa-kart {
    position: relative; display: flex; flex-direction: column; gap: 10px; padding: 14px 14px 12px; border-radius: 20px;
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.035), rgba(0, 0, 0, 0.12)), var(--coal-2);
    border: 1px solid var(--line); transition: border-color 0.2s, transform 0.2s, box-shadow 0.2s;
  }
  .masa-kart:hover { border-color: var(--gold-dim); transform: translateY(-2px); box-shadow: 0 10px 28px rgba(0, 0, 0, 0.35); }
  .masa-kart.yeni { border-style: dashed; border-color: var(--line-2); }
  .sahne { position: relative; width: 100%; max-width: 200px; aspect-ratio: 1; margin: 0 auto; }
  .masa {
    position: absolute; inset: 21%; border-radius: 50%; display: grid; place-items: center;
    border: 7px solid #5a3b1e;
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.35), inset 0 0 22px rgba(0, 0, 0, 0.55), 0 0 0 2px #2b1c0e, 0 8px 18px rgba(0, 0, 0, 0.5);
    background-image: radial-gradient(circle at 50% 40%, rgba(255, 255, 255, 0.12), transparent 60%);
  }
  .masa.yesil { background-color: #1d6b43; }
  .masa.bordo { background-color: #6d1f2a; }
  .masa.lacivert { background-color: #1d3a6b; }
  .masa.hayalet { opacity: 0.35; filter: grayscale(0.4); }
  .amblem { display: grid; place-items: center; color: #f6efd9; filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.5)); }
  .doluluk { position: absolute; bottom: 14%; font-size: 11px; font-weight: 800; color: rgba(255, 255, 255, 0.85); letter-spacing: 0.04em; }
  .koltuk {
    position: absolute; width: 38px; height: 38px; margin: -19px 0 0 -19px; border-radius: 50%; display: grid; place-items: center;
    background: #1b1d22; box-shadow: 0 0 0 2px var(--gold-dim), 0 3px 8px rgba(0, 0, 0, 0.5);
  }
  .koltuk .bot { font-size: 20px; }
  .koltuk.bos {
    background: rgba(255, 255, 255, 0.04); border: 2px dashed #5c6168; box-shadow: none; color: #8a9097; cursor: pointer; padding: 0;
    transition: color 0.15s, border-color 0.15s, background 0.15s, transform 0.15s;
  }
  .koltuk.bos:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); background: rgba(227, 194, 112, 0.12); transform: scale(1.12); }
  .arti-buyuk {
    position: absolute; inset: 34%; border-radius: 50%; display: grid; place-items: center; cursor: pointer;
    background: rgba(227, 194, 112, 0.14); border: 2px dashed var(--gold-dim); color: var(--gold-glow); transition: transform 0.15s, background 0.15s;
  }
  .arti-buyuk:hover:not(:disabled) { transform: scale(1.08); background: rgba(227, 194, 112, 0.24); }
  .alt { display: flex; flex-direction: column; gap: 3px; align-items: center; text-align: center; }
  .alt b { font-family: var(--f-display); font-size: 14.5px; }
  .small { font-size: 12px; }
  .ayar { display: flex; flex-direction: column; gap: 8px; align-items: center; margin-top: 6px; width: 100%; }
  .durum { display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px; color: var(--muted); margin-top: 2px; }
  .durum i { width: 7px; height: 7px; border-radius: 50%; background: #6b7077; }
  .durum.canli { color: var(--good); }
  .durum.canli i { background: var(--good); box-shadow: 0 0 8px var(--good); animation: nabiz 1.6s infinite; }
  .katil { min-width: 96px; justify-content: center; }
  @keyframes nabiz { 50% { opacity: 0.4; } }
</style>
