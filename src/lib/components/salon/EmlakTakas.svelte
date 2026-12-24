<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  export type Takas = { kimden: number; kime: number; ver: number[]; al: number[]; para: number };
</script>

<script lang="ts">
  // Emlak'ta takas masası, tahtanın ortasında açılır. Hazırlarken: kiminle, ne verip ne alacağın, üste para. Teklif
  // verilince aynı kart herkese görünür; yalnız teklifi alanda "Kabul et / İstemiyorum" düğmeleri vardır.
  import { fade } from "svelte/transition";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import type { LobiKoltuk } from "../../salon-oda";

  type Kare = { ad: string; tur: string; fiyat: number; grup: number; sahip: number | null };
  type Oyuncu = { koltuk: LobiKoltuk; para: number; iflas: boolean; oyunda: boolean };
  let {
    t = $bindable(), kur, tahta, oyuncular, olur, ben, renk, grup, kalan, mesgul, hak = 0, teklifEt, vazgec, yanit,
  }: {
    t: Takas;
    /** Hazırlanıyor (henüz teklif edilmedi). */
    kur: boolean;
    tahta: Kare[];
    oyuncular: Oyuncu[];
    /** Takas edilebilen kareler. */
    olur: number[];
    ben: number | null;
    renk: string[];
    grup: Record<number, [string, string]>;
    /** Yanıt için kalan saniye. */
    kalan: number;
    mesgul: boolean;
    hak?: number;
    teklifEt: () => void;
    vazgec: () => void;
    yanit: (kabul: boolean) => void;
  } = $props();

  const sayi = (n: number) => n.toLocaleString("tr-TR");
  const ad = (i: number) => (i === ben ? "Sen" : (oyuncular[i].koltuk?.ad ?? "Oyuncu"));
  const rakipler = $derived(oyuncular.map((x, i) => ({ x, i })).filter(({ x, i }) => i !== t.kimden && x.oyunda && !x.iflas && x.koltuk));
  const mulkler = (i: number) => tahta.map((k, no) => ({ ...k, no })).filter((k) => k.sahip === i).sort((a, b) => a.grup - b.grup);
  const degistir = (l: number[], no: number) => (l.includes(no) ? l.filter((x) => x !== no) : [...l, no]);
  const paraSinir = (n: number) => Math.max(-oyuncular[t.kime].para, Math.min(oyuncular[t.kimden].para, n));
  const bana = $derived(!kur && t.kime === ben);
  /** Takas olursa bu kişinin tamamlayacağı semtler. */
  function tamamlar(kim: number, gelen: number[]) {
    return [...new Set(gelen.map((k) => tahta[k].grup))].filter((g) => tahta.every((k, i) => k.grup !== g || (k.tur !== "mulk" && k.tur !== "kervansaray") || k.sahip === kim || gelen.includes(i))).map((g) => ({ ad: grup[g]?.[1] ?? "", kosk: g !== 9 }));
  }
  const not = (kim: number, gelen: number[]) =>
    tamamlar(kim, gelen).map((g) => (kim === ben ? { iyi: true, y: `${g.ad} tamam${g.kosk ? ", köşk dikebilirsin" : ", kira artar"}` } : { iyi: false, y: `${ad(kim)}: ${g.ad} tamamlanır` }));
  const notlar = $derived([...not(t.kimden, t.al), ...not(t.kime, t.ver)]);
  const bos = $derived(!t.ver.length && !t.al.length);
</script>

{#snippet yuz(i: number, boy: number)}
  {@const k = oyuncular[i].koltuk}
  <span class="yuz" style:--renk={renk[i]} style:width="{boy}px" style:height="{boy}px">{#if k?.bot || !k}<b>{k?.ad[0] ?? "?"}</b>{:else}<Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={boy - 6} nokta={false} />{/if}</span>
{/snippet}

{#snippet taraf(i: number, secili: number[], sec: (no: number) => void, para: number)}
  {@const l = kur ? mulkler(i) : secili.map((no) => ({ ...tahta[no], no }))}
  <section>
    <header>{@render yuz(i, 32)}<b>{i === ben ? "Sen verirsin" : `${ad(i)} verir`}</b></header>
    <div class="tapular">
      {#each l as k (k.no)}
        {@const acik = olur.includes(k.no)}
        <button class="tapucuk" class:secili={secili.includes(k.no)} style:--g={grup[k.grup]?.[0]} disabled={!kur || !acik} onclick={() => sec(k.no)} title={acik || !kur ? grup[k.grup]?.[1] : "Köşk dikili semt takas edilemez"}>
          <i></i><span>{k.ad}</span><small>{acik || !kur ? sayi(k.fiyat) : "Köşklü"}</small>
        </button>
      {:else}<p>{kur ? "Henüz mülkü yok" : para ? "" : "Mülk vermiyor"}</p>{/each}
      {#if para > 0}<span class="akce"><Icon name="coin" size={16} />{sayi(para)} akçe</span>{/if}
    </div>
  </section>
{/snippet}

<div class="takas" class:bana role="dialog" aria-label="Takas" transition:fade={{ duration: 130 }}>
  <div class="bas">
    <h3>🤝 {kur ? "Takas teklifi" : bana ? `${ad(t.kimden)} sana takas teklif ediyor` : "Takas teklifi"}</h3>
    {#if kur}<span class="alt">{hak < 1 ? "Bu sırada teklif hakkın bitti" : bos ? "Vereceğin ve istediğin mülklere tıkla" : `${kalan} sn · ${hak} teklif hakkın var`}</span><button class="kapat" onclick={vazgec} aria-label="Takası kapat"><Icon name="x" size={16} /></button>
    {:else}<span class="sure">{kalan} sn</span>{/if}
  </div>
  {#if kur && rakipler.length > 1}
    <div class="kisiler">
      {#each rakipler as { x, i } (i)}
        <button aria-pressed={t.kime === i} onclick={() => t.kime !== i && (t = { ...t, kime: i, al: [], para: 0 })}>{@render yuz(i, 26)}{x.koltuk?.ad}</button>
      {/each}
    </div>
  {/if}
  <div class="iki">
    {@render taraf(t.kimden, t.ver, (no) => (t = { ...t, ver: degistir(t.ver, no) }), t.para)}
    <span class="ok" aria-hidden="true">⇄</span>
    {@render taraf(t.kime, t.al, (no) => (t = { ...t, al: degistir(t.al, no) }), -t.para)}
  </div>
  {#if notlar.length}<div class="notlar">{#each notlar as n (n.y)}<span class:iyi={n.iyi}>{n.y}</span>{/each}</div>{/if}
  {#if kur}
    <div class="para">
      <span class="etiket">Üste para</span>
      {#each [-100, -10] as n (n)}<button onclick={() => (t = { ...t, para: paraSinir(t.para + n) })}>{n === -100 ? "−100" : "−10"}</button>{/each}
      <b class:sifir={!t.para}>{t.para ? sayi(Math.abs(t.para)) : "Yok"}<small>{t.para > 0 ? "sen verirsin" : t.para < 0 ? "sen alırsın" : ""}</small></b>
      {#each [10, 100] as n (n)}<button onclick={() => (t = { ...t, para: paraSinir(t.para + n) })}>+{n}</button>{/each}
      <button class="btn teklif" disabled={mesgul || bos || hak < 1} onclick={teklifEt}>Teklif et</button>
    </div>
  {:else if bana}
    <div class="acts">
      <button class="btn ghost" disabled={mesgul} onclick={() => yanit(false)}>İstemiyorum</button>
      <button class="btn buyuk" disabled={mesgul} onclick={() => yanit(true)}><Icon name="check" size={16} />Kabul et</button>
    </div>
  {:else}
    <div class="acts"><span class="alt">{ad(t.kime)} düşünüyor…</span>{#if t.kimden === ben}<button class="btn ghost sm" disabled={mesgul} onclick={vazgec}>Geri çek</button>{/if}</div>
  {/if}
</div>

<style>
  .takas { position: absolute; z-index: 12; left: 50%; top: 50%; transform: translate(-50%, -50%); width: clamp(500px, 68%, 620px); max-height: clamp(440px, 66%, 620px); display: flex; flex-direction: column; gap: 11px; padding: 15px 18px 14px; border-radius: 20px; color: #f6efd9; border: 1px solid rgba(227, 194, 112, 0.55); background: linear-gradient(180deg, #2a2118, #15110d); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.7); }
  .takas.bana { border: 2px solid var(--gold); box-shadow: 0 0 0 5px rgba(227, 194, 112, 0.18), 0 24px 60px rgba(0, 0, 0, 0.7); }
  .bas { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  h3 { margin: 0; font: 700 18px var(--f-display); color: var(--gold-glow); }
  .kapat { display: grid; place-items: center; width: 30px; height: 30px; padding: 0; border: 0; border-radius: 50%; color: rgba(255, 255, 255, 0.75); background: rgba(255, 255, 255, 0.08); }
  .kapat:hover { background: rgba(255, 255, 255, 0.18); }
  .sure { padding: 3px 11px; border-radius: 999px; font-size: 13px; font-weight: 800; color: #1b1608; background: var(--gold); font-variant-numeric: tabular-nums; }
  .kisiler { display: flex; flex-wrap: wrap; gap: 6px; }
  .kisiler button { display: flex; align-items: center; gap: 7px; padding: 4px 12px 4px 4px; border-radius: 999px; font-size: 13px; font-weight: 600; color: rgba(255, 255, 255, 0.8); border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.04); }
  .kisiler button[aria-pressed="true"] { color: #fff; border-color: var(--gold); background: rgba(227, 194, 112, 0.16); }
  .yuz { flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--renk); color: #fff; }
  .yuz b { font: 800 14px var(--f-display); }
  .takas > :global(*) { flex: none; }
  .takas > .iki { flex: 0 1 auto; min-height: 120px; display: grid; grid-template-columns: minmax(0, 1fr) 24px minmax(0, 1fr); gap: 6px; align-items: stretch; grid-template-rows: minmax(0, 1fr); }
  .ok { align-self: center; text-align: center; font-size: 22px; color: var(--gold); }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 8px; padding: 10px; border-radius: 14px; background: rgba(255, 255, 255, 0.05); }
  section header { display: flex; align-items: center; gap: 8px; }
  section header b { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .tapular { display: flex; flex-direction: column; gap: 5px; min-height: 0; max-height: 300px; overflow-y: auto; margin: 0 -4px; padding: 2px 4px; }
  .tapucuk { flex: none; display: flex; align-items: center; gap: 8px; padding: 0 9px 0 0; min-height: 32px; border-radius: 8px; overflow: hidden; text-align: left; border: 1.5px solid transparent; color: #2b2214; background: linear-gradient(180deg, #fbf3dd, #ecdfbd); transition: box-shadow 0.13s; }
  .tapucuk i { flex: none; align-self: stretch; width: 11px; background: var(--g); }
  .tapucuk span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; font-weight: 700; }
  .tapucuk small { font-size: 12px; color: #6b5836; }
  .tapucuk:disabled { opacity: 1; cursor: default; }
  .tapucuk:not(.secili) { opacity: 0.62; }
  .tapucuk:not(.secili, :disabled):hover { opacity: 0.9; }
  .tapucuk:not(.secili):disabled { opacity: 0.35; }
  .tapucuk.secili { border-color: var(--gold); box-shadow: 0 0 0 2px rgba(240, 216, 120, 0.55); }
  .akce { display: inline-flex; align-items: center; gap: 7px; padding: 6px 10px; border-radius: 8px; font-size: 14px; font-weight: 800; color: var(--gold-glow); background: rgba(227, 194, 112, 0.14); }
  section p { margin: 0; font-size: 12.5px; color: rgba(255, 255, 255, 0.6); }
  section p:empty { display: none; }
  .notlar { display: flex; flex-wrap: wrap; gap: 6px; }
  .notlar span { padding: 4px 11px; border-radius: 999px; font-size: 12.5px; font-weight: 600; color: #ffd9a8; background: rgba(227, 140, 60, 0.18); }
  .notlar span.iyi { color: #a9ecc6; background: rgba(92, 192, 138, 0.18); }
  .para { display: flex; align-items: center; justify-content: center; gap: 6px; }
  .teklif { flex: none; white-space: nowrap; margin-left: 8px; padding: 10px 16px; font-size: 15px; }
  .etiket { flex: none; white-space: nowrap; margin-right: 2px; font-size: 13px; font-weight: 600; color: rgba(255, 255, 255, 0.8); }
  .para button:not(.btn) { min-width: 46px; padding: 7px 8px; border-radius: 10px; font-size: 13px; font-weight: 700; color: #f6efd9; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.05); }
  .para button:not(.btn):hover { border-color: var(--gold-dim); }
  .para b { min-width: 84px; display: flex; flex-direction: column; align-items: center; font: 800 18px/1.15 var(--f-display); color: var(--gold-glow); }
  .para b.sifir { color: rgba(255, 255, 255, 0.6); }
  .para small { min-height: 15px; font: 500 12px var(--f-body, inherit); color: rgba(255, 255, 255, 0.7); }
  .acts { display: flex; align-items: center; justify-content: center; gap: 10px; }
  .buyuk { padding: 11px 26px; font-size: 15.5px; }
  .bas .alt { flex: 1; text-align: right; }
  .alt { margin: 0; text-align: center; font-size: 12.5px; color: rgba(255, 255, 255, 0.65); }
</style>
