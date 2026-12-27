<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Ortak blackjack masası: en çok 4 kişi aynı krupiyeye karşı, herkes kendi bahsiyle. Bahis fişlere basarak konur, sıra soldan
  // sağa geçer, sonda krupiyenin kartları tek tek açılır. Kısayollar: K kart, D dur, İ ikiye katla. Kurallar sunucuda (bjmasa.rs).
  import { onMount, untrack } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Cagir from "./Cagir.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import IskambilKart from "./IskambilKart.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { getJson, setJson } from "../../settings.svelte";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type El = { ad: string; bahis: number; hazir: boolean; kartlar: number[]; deger: number; bitti: boolean; sonuc: string | null; odeme: number };
  type Oda = {
    asama: "bahis" | "oyun" | "sonuc"; kalan: number; sure: number; ben: number | null; sira: number | null;
    kurpiyer: (number | null)[]; kurpiyer_deger: number; oyuncular: { koltuk: (NonNullable<LobiKoltuk> & { ben?: boolean }) | null; net: number | null; el: El | null }[];
    oneri: "kart" | "dur" | "ikiye" | null; ikiye: boolean; onceki: number | null; tur: number;
  };

  const FISLER = [10, 50, 100, 500, 1000, 5000];
  const kisa = (n: number) => (n >= 1000 ? `${(n / 1000).toLocaleString("tr-TR", { maximumFractionDigits: 1 })}B` : String(n));
  const fisRengi = (n: number) => `f${[...FISLER].reverse().find((f) => f <= n) ?? 10}`;
  const sayi = (n: number) => n.toLocaleString("tr-TR");
  const SONUC: Record<string, [string, "iyi" | "kotu" | "esit"]> = {
    blackjack: ["Blackjack!", "iyi"], kazandi: ["Kazandı", "iyi"], krupiye_batti: ["Kazandı", "iyi"], berabere: ["Berabere", "esit"], kaybetti: ["Kaybetti", "kotu"], batti: ["Battı", "kotu"],
  };

  const m = new OdaMasasi<Oda>("bjmasa", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi });
  const oda = $derived(m.oda);
  const mesgul = $derived(m.mesgul);
  const ben = $derived(oda?.ben ?? null);
  const elim = $derived(ben !== null && oda ? oda.oyuncular[ben].el : null);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  let ipucu = $state(getJson("bj.ipucu", true));
  const oneri = $derived(ipucu && siram ? (oda!.oneri === "ikiye" && altin < (elim?.bahis ?? 0) ? "kart" : oda!.oneri) : null);

  // Krupiyenin kartları tek tek açılır; sonuçlar son kart açılınca yazar.
  let acilan = $state(0);
  let acici: ReturnType<typeof setTimeout> | undefined;
  const kurpiyer = $derived(oda ? (oda.asama === "sonuc" ? oda.kurpiyer.slice(0, Math.max(2, acilan)).map((k, i) => (i < acilan ? k : null)) : oda.kurpiyer) : []);
  const kurpiyerDeger = $derived(degeri(kurpiyer.filter((k) => k !== null)));
  const sonuclar = $derived(oda?.asama === "sonuc" && acilan >= oda.kurpiyer.length);

  function degeri(el: number[]): number {
    let t = 0;
    let as = 0;
    for (const k of el) {
      const d = k % 13;
      if (d === 0) as++;
      t += d === 0 ? 11 : Math.min(d + 1, 10);
    }
    for (; t > 21 && as; as--) t -= 10;
    return t;
  }

  const kartSayisi = (o: Oda) => o.oyuncular.reduce((t, x) => t + (x.el?.kartlar.length ?? 0), 0);
  function geldi(y: Oda, o: Oda | null) {
    if (o) {
      const yeni = kartSayisi(y) - (o.asama === "bahis" ? 0 : kartSayisi(o));
      if (y.asama !== "bahis" && yeni > 0) for (let i = 0; i < Math.min(yeni, 6); i++) ses("kart", i * 110);
      const bahis = (x: Oda) => x.oyuncular.reduce((t, k) => t + (k.el?.bahis ?? 0), 0);
      if (bahis(y) > bahis(o)) ses("fis");
      if (y.asama === "oyun" && y.sira === y.ben && y.ben !== null && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 250);
    }
    if (y.asama === "sonuc" && o?.asama !== "sonuc") {
      clearTimeout(acici);
      acilan = o ? 1 : y.kurpiyer.length;
      if (o) ac(y, o.asama === "bahis" ? 1300 : 500);
    } else if (y.asama !== "sonuc") {
      clearTimeout(acici);
      acilan = 0;
    }
  }
  function ac(o: Oda, bekle: number) {
    acici = setTimeout(() => {
      acilan++;
      ses("kart");
      if (acilan < o.kurpiyer.length) return ac(o, 700);
      const e = o.ben !== null ? o.oyuncular[o.ben].el : null;
      const tur = e?.sonuc ? SONUC[e.sonuc]?.[1] : null;
      if (tur && tur !== "esit") ses(tur === "iyi" ? (e!.sonuc === "blackjack" ? "buyuk" : "kazan") : "kaybet", 150);
    }, bekle);
  }

  // Art arda basılan fişler birikir, tek bahis olarak gider.
  let biriken = 0;
  async function koy(n: number) {
    if (oda?.asama !== "bahis") return notify("Bu el bitince bahis koyabilirsin", "coin");
    biriken += n;
    if (mesgul) return;
    if (!m.oturuyor && !(await m.otur())) return void (biriken = 0);
    while (biriken) {
      const miktar = biriken;
      biriken = 0;
      if (!(await m.hamle("bahis", { miktar }))) break;
    }
  }
  function kalk() {
    if (oda?.asama === "oyun" && elim && !confirm("El sürüyor: kalkarsan elinde durmuş sayılırsın, sonucu yine sana yazılır. Kalkılsın mı?")) return;
    void m.hamle("kalk");
  }
  function tus(e: KeyboardEvent) {
    if (!siram || mesgul || e.ctrlKey || e.altKey || (e.target as HTMLElement).closest("input, textarea")) return;
    const k = e.key.toLocaleLowerCase("tr-TR");
    if (k === "k") void m.hamle("kart");
    else if (k === "d") void m.hamle("dur");
    else if ((k === "i" || k === "ı") && oda!.ikiye && altin >= (elim?.bahis ?? 0)) void m.hamle("ikiye");
  }

  onMount(() => {
    const dur = m.baslat();
    return () => {
      clearTimeout(acici);
      dur();
    };
  });
</script>

<svelte:window onkeydown={tus} />

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else}
<div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
  <div class="masa-ana">
{#if oda}
  {@const o = oda}
  <div class="ust">
    <span class="sub">Blackjack · 4 kişi, ortak krupiye</span>
    <NasilOynanir oyun="blackjack" />
    <div class="acts">
      {#if ben !== null}
        {#if m.odaId !== null && o.oyuncular.some((x) => !x.koltuk)}<Cagir oyun="bjmasa" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        {#if m.odaId !== null}
          <Hediyeler oyun="bjmasa" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk)} bind:altin />
          <Tepkiler oyun="bjmasa" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />
        {/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <section class="masa">
    <div class="tabla" aria-hidden="true"></div>
    <div class="deste" aria-hidden="true"><IskambilKart kart={null} /><IskambilKart kart={null} /><IskambilKart kart={null} /></div>
    <div class="krupiye">
      <span class="etiket">Krupiye{#if o.kurpiyer.length}<b class="tnum">{kurpiyerDeger}{sonuclar ? "" : "+"}</b>{/if}</span>
      <div class="kartlar">
        {#each kurpiyer as k, i (i + ":" + k)}<IskambilKart kart={k} {i} />{:else}<span class="yer"></span><span class="yer"></span>{/each}
      </div>
    </div>

    <div class="yazilar" aria-live="polite">
      {#if o.asama === "bahis" && kalan >= 0}
        <b class="sayac">Bahisler açık · {Math.ceil(kalan / 1000)} sn</b><span class="cubuk"><i style:width="{(kalan / o.sure) * 100}%"></i></span>
      {:else if o.asama === "oyun"}
        <b class="sayac">{siram ? "Sıra sende" : `Sırada ${o.oyuncular[o.sira ?? 0]?.el?.ad ?? "…"}`} · {Math.ceil(Math.min(kalan, o.sure) / 1000)} sn</b>
      {:else if o.asama === "sonuc" && !sonuclar}<b class="sayac">Krupiye açıyor…</b>
      {:else if sonuclar && kurpiyerDeger > 21}<b class="sayac">Krupiye battı!</b>
      {:else}<span>BLACKJACK 3'E 2 ÖDER</span><small>Krupiye 17'de durur</small>{/if}
    </div>

    <div class="koltuklar">
      {#each o.oyuncular as x, i (i)}
        {@const e = x.el}
        {@const net = (x.net ?? 0) - (o.asama === "sonuc" && !sonuclar && e ? e.odeme - e.bahis : 0)}
        {@const s = sonuclar && e?.sonuc ? SONUC[e.sonuc] : null}
        <div class="koltuk k{i}" data-koltuk={x.koltuk?.kullanici ?? undefined} class:sira={o.asama === "oyun" && o.sira === i} class:ben={ben === i} class:sonuk={o.asama !== "bahis" && !e}>
          {#if x.koltuk}<MasaHediye kisi={x.koltuk.kullanici} ad={x.koltuk.ad} boy={48} stil="position:absolute;left:calc(50% + 74px);bottom:58px" />{/if}
          <div class="alan">
            {#if e?.kartlar.length}
              <div class="kartlar" class:batti={e.deger > 21}>{#each e.kartlar as k, j (j + ":" + k)}<IskambilKart kart={k} i={j} />{/each}</div>
              <span class="deger" class:kotu={e.deger > 21} class:tam={e.deger === 21}>{e.deger}</span>
            {:else}
              <span class="bahis-yeri" class:dolu={e}>{#if !e}{x.koltuk ? (o.asama === "bahis" ? "Bahis bekleniyor" : "Bu eli izliyor") : ""}{/if}</span>
            {/if}
            {#if e}<span class="fis bahis {fisRengi(e.bahis)}" class:ortada={!e.kartlar.length} title="Bahis {sayi(e.bahis)}">{#key e.bahis}<i>{kisa(e.bahis)}</i>{/key}</span>{/if}
            {#if s}<strong class={s[1]}>{ben === i ? s[0].replace("Kazandı", "Kazandın").replace("Kaybetti", "Kaybettin").replace("Battı", "Battın") : s[0]}{#if s[1] !== "esit"}<em>{s[1] === "iyi" ? `+${sayi(e!.odeme - e!.bahis)}` : `−${sayi(e!.bahis)}`}</em>{/if}</strong>{/if}
          </div>
          {#if x.koltuk}
            <div class="kisi">
              <Avatar kisi={{ id: x.koltuk.kullanici ?? `k${i}`, ad: x.koltuk.ad, avatar: x.koltuk.avatar }} boy={34} nokta={false} />
              <span class="kisi-tx"><b>{x.koltuk.ad}</b><small class:arti={net > 0} class:eksi={net < 0}>{o.asama === "bahis" && e ? (e.hazir ? "Hazır" : "Bahis koydu") : net ? `${net > 0 ? "+" : "−"}${sayi(Math.abs(net))}` : "Masada"}</small></span>
              {#if o.asama === "oyun" && o.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / o.sure) * 100)}%"></span>{/if}
            </div>
          {:else}
            <button class="kisi bos" disabled={mesgul || ben !== null || !!e} onclick={() => m.otur(i)}><Icon name="plus" size={14} />{e ? e.ad : ben === null ? "Otur" : "Boş koltuk"}</button>
          {/if}
        </div>
      {/each}
    </div>
  </section>

  <section class="kontrol">
    {#if siram}
      <div class="dugmeler">
        <button class="b cek" class:onerilen={oneri === "kart"} disabled={mesgul} onclick={() => m.hamle("kart")}>Kart çek<kbd>K</kbd></button>
        <button class="b dur" class:onerilen={oneri === "dur"} disabled={mesgul} onclick={() => m.hamle("dur")}>Dur<kbd>D</kbd></button>
        {#if o.ikiye}<button class="b ikiye" class:onerilen={oneri === "ikiye"} disabled={mesgul || altin < (elim?.bahis ?? 0)} onclick={() => m.hamle("ikiye")} title="Bahsi ikiye katla, tek kart al, dur">İkiye katla<kbd>İ</kbd></button>{/if}
      </div>
    {:else if o.asama === "bahis"}
      {#if altin < 10 && !elim}<AltinAz gerek={10} {altin} />{:else}
        <div class="fis-sec">
          {#each FISLER as f (f)}<button class="fis f{f}" disabled={f > altin} onclick={() => koy(f)} title="Bahsine {sayi(f)} altın ekle">{kisa(f)}</button>{/each}
        </div>
        <span class="kasa" title="Kasandaki altın"><Icon name="coin" size={16} /><b class="tnum">{sayi(altin)}</b></span>
        {#if elim}
          <button class="btn ghost sm" disabled={mesgul} onclick={() => m.hamle("geri_al")}><Icon name="undo" size={14} />Geri al</button>
          <button class="b dagit" disabled={mesgul || elim.hazir} onclick={() => m.hamle("hazir")}>{elim.hazir ? "Diğerleri bekleniyor" : o.oyuncular.filter((x) => x.koltuk).length > 1 ? "Hazırım" : "Dağıt"}</button>
        {:else if o.onceki && ben !== null}
          <button class="btn sm" disabled={mesgul || o.onceki > altin} onclick={() => m.hamle("bahis", { miktar: o.onceki, yerine: true })}><Icon name="replay" size={14} />Aynı bahis · {sayi(o.onceki)}</button>
        {:else}<span class="sub">{ben === null ? "Fişe basman yeter: masaya oturur, bahsini koyarsın" : "Bahsini fişlere basarak koy"}</span>{/if}
      {/if}
    {:else}
      <span class="sub">{ben === null ? "İzliyorsun; el bitince oturup bahis koyabilirsin" : !elim ? "Bu eli izliyorsun, sonraki elde bahsini koyarsın" : o.asama === "sonuc" ? "Yeni el birazdan açılır" : elim.bitti ? "Elin tamam, diğerleri oynuyor" : "Sıranı bekle"}</span>
    {/if}
    <label class="oner" title="Kitaba göre en iyi hamlenin düğmesi parlar"><input type="checkbox" bind:checked={ipucu} onchange={() => void setJson("bj.ipucu", ipucu)} />Hamle öner</label>
  </section>
{:else}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{/if}
  </div>
  {#if !m.oturuyor || m.listeAcik}
    <MasaYani simge="blackjack" kece="yesil" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("bjmasa", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} />
  {/if}
</div>
{/if}

<style>
  .yukleniyor { align-self: center; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }

  .masa { --k: clamp(46px, 8.4vh, 84px); position: relative; height: clamp(400px, calc(100vh - 190px), 820px); display: flex; flex-direction: column; align-items: center; justify-content: space-between; padding: clamp(28px, 4vh, 44px) clamp(24px, 4vw, 70px) clamp(34px, 5vh, 54px); }
  .tabla { position: absolute; inset: 0; border: 18px solid transparent; border-radius: 40px 40px 46% 46% / 40px 40px 34% 34%;
    background: radial-gradient(ellipse at 50% 25%, #35905e, #1f6340 55%, #134028) padding-box, linear-gradient(180deg, #8a5a2e, #5c381a 40%, #3a210d) border-box;
    box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.45), 0 30px 60px rgba(0, 0, 0, 0.55), inset 0 0 90px rgba(0, 0, 0, 0.4); }
  .deste { position: absolute; right: 7%; top: 9%; width: var(--k); height: calc(var(--k) * 1.42); transform: rotate(9deg); }
  .deste :global(.kart) { position: absolute; inset: 0; animation: none; }
  .deste :global(.kart:nth-child(2)) { transform: translate(-3px, -3px); }
  .deste :global(.kart:nth-child(3)) { transform: translate(-6px, -6px); }

  .krupiye, .yazilar { position: relative; display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .etiket { padding: 3px 14px; border-radius: 999px; background: rgba(0, 0, 0, 0.38); font-size: 14px; font-weight: 600; color: rgba(255, 255, 255, 0.86); }
  .etiket b { margin-left: 8px; font-family: var(--f-display); font-size: 17px; color: var(--gold-glow); }
  .kartlar { display: flex; justify-content: center; min-height: calc(var(--k) * 1.42); }
  .kartlar :global(.kart + .kart) { margin-left: calc(var(--k) * -0.42); }
  .krupiye .kartlar :global(.kart + .kart) { margin-left: calc(var(--k) * -0.2); }
  .kartlar.batti { filter: grayscale(0.7) brightness(0.72); }
  .yer { width: var(--k); height: calc(var(--k) * 1.42); border-radius: 10px; border: 2px dashed rgba(255, 255, 255, 0.2); }
  .yer + .yer { margin-left: 12px; }
  .yazilar { gap: 4px; min-height: 46px; justify-content: center; font-family: var(--f-display); font-weight: 800; letter-spacing: 0.2em; color: rgba(227, 194, 112, 0.5); }
  .yazilar small { font-size: 12px; letter-spacing: 0.12em; }
  .sayac { padding: 6px 20px; border-radius: 999px; background: rgba(0, 0, 0, 0.45); color: var(--gold-glow); font-size: 17px; letter-spacing: 0.01em; }
  .cubuk { width: 190px; height: 4px; border-radius: 4px; background: rgba(0, 0, 0, 0.4); overflow: hidden; }
  .cubuk i { display: block; height: 100%; background: var(--gold); transition: width 0.25s linear; }

  .koltuklar { position: relative; width: 100%; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
  .koltuk { position: relative; border-radius: 18px; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; gap: 10px; min-width: 0; }
  .koltuk.k0, .koltuk.k3 { translate: 0 -44px; }
  .koltuk.sonuk { opacity: 0.6; }
  .alan { position: relative; display: grid; place-items: center; min-height: calc(var(--k) * 1.42); min-width: calc(var(--k) * 1.6); }
  .bahis-yeri { width: calc(var(--k) * 1.3); height: calc(var(--k) * 1.3); border-radius: 50%; border: 2px dashed rgba(255, 255, 255, 0.24); display: grid; place-items: center; padding: 8px; text-align: center; font-size: 12px; line-height: 1.25; color: rgba(255, 255, 255, 0.7); }
  .bahis-yeri.dolu { border-color: rgba(227, 194, 112, 0.6); }
  .deger { position: absolute; top: -12px; right: -14px; min-width: 32px; height: 28px; padding: 0 8px; border-radius: 999px; display: grid; place-items: center; font: 800 16px var(--f-display); color: var(--gold-glow); background: #14171a; box-shadow: 0 0 0 2px var(--gold-dim); z-index: 2; }
  .deger.kotu { color: #ffa3a3; }
  .deger.tam { color: #1b1608; background: var(--gold-glow); }
  strong { position: absolute; z-index: 4; top: -18px; left: 50%; translate: -50% -100%; display: flex; align-items: baseline; gap: 10px; padding: 7px 18px; border-radius: 14px; font: 800 17px var(--f-display); white-space: nowrap; background: rgba(8, 12, 10, 0.88); animation: bel 0.35s cubic-bezier(0.2, 1.4, 0.4, 1); }
  strong em { font-style: normal; font-size: 19px; }
  strong.iyi { color: #a4f2c3; box-shadow: 0 0 0 2px rgba(92, 192, 138, 0.7), 0 0 30px rgba(92, 192, 138, 0.35); }
  strong.kotu { color: #ffb0a6; }
  strong.esit { color: var(--gold-glow); }

  .kisi { position: relative; display: flex; align-items: center; gap: 10px; min-width: 132px; max-width: 100%; padding: 6px 14px 6px 8px; border-radius: 999px; background: rgba(0, 0, 0, 0.42); border: 2px solid transparent; }
  .ben .kisi { background: rgba(38, 30, 12, 0.72); border-color: rgba(227, 194, 112, 0.4); }
  .sira .kisi { border-color: var(--gold-glow); box-shadow: 0 0 20px rgba(227, 194, 112, 0.5); }
  .kisi-tx { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .kisi-tx b { font-size: 14px; color: #f6f1e4; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kisi-tx small { font-size: 12px; color: #c4d4c9; white-space: nowrap; }
  .kisi-tx .arti { color: #8fe0b4; }
  .kisi-tx .eksi { color: #f0a0a0; }
  .kisi.bos { justify-content: center; gap: 6px; padding: 10px 14px; border: 2px dashed rgba(255, 255, 255, 0.26); background: rgba(0, 0, 0, 0.2); color: rgba(255, 255, 255, 0.65); font-size: 13px; }
  .kisi.bos:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); }
  .sure { position: absolute; left: 20px; bottom: -1px; max-width: calc(100% - 40px); height: 3px; border-radius: 3px; background: var(--gold); transition: width 0.25s linear; }

  .fis { --r: #e9e4d8; --y: #2a2a2a; width: 54px; height: 54px; padding: 0; border-radius: 50%; border: none; cursor: pointer; user-select: none; display: grid; place-items: center; font: 800 14px var(--f-display); color: var(--y);
    background: radial-gradient(circle, var(--r) 0 54%, transparent 55%), repeating-conic-gradient(var(--r) 0 20deg, #fff 20deg 40deg);
    box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.35), 0 4px 8px rgba(0, 0, 0, 0.5), inset 0 0 0 4px rgba(0, 0, 0, 0.12); transition: transform 0.15s; }
  button.fis:hover:not(:disabled) { transform: translateY(-4px); }
  button.fis:active:not(:disabled) { transform: translateY(-14px) scale(0.94); }
  .fis:disabled { opacity: 0.35; cursor: not-allowed; }
  .fis.bahis { position: absolute; right: -30px; bottom: -8px; width: 46px; height: 46px; font-size: 13px; cursor: default; z-index: 3; }
  .fis.bahis i { font-style: normal; animation: bel 0.3s ease-out; }
  .fis.bahis.ortada { position: absolute; inset: 0; margin: auto; width: 60px; height: 60px; font-size: 15px; }
  .f50 { --r: #c0392b; --y: #fff; }
  .f100 { --r: #2e6bd1; --y: #fff; }
  .f500 { --r: #7b3fb8; --y: #fff; }
  .f1000 { --r: #1d1d1d; --y: #f0d878; }
  .f5000 { --r: #d4a73a; --y: #1b1608; }

  .kontrol { position: relative; display: flex; align-items: center; justify-content: center; gap: 12px 14px; flex-wrap: wrap; min-height: 64px; padding: 6px 130px 0; }
  .oner { position: absolute; right: 0; top: 50%; translate: 0 -50%; display: flex; align-items: center; gap: 7px; font-size: 13px; color: var(--muted); cursor: pointer; }
  .oner input { accent-color: var(--gold); }
  .fis-sec, .dugmeler { display: flex; gap: 9px; flex-wrap: wrap; justify-content: center; }
  .kasa { display: inline-flex; align-items: center; gap: 7px; padding: 6px 14px; border-radius: 999px; background: rgba(0, 0, 0, 0.4); color: var(--gold-glow); }
  .b { display: inline-flex; align-items: center; gap: 9px; height: 50px; padding: 0 22px; border: 0; border-radius: 15px; font-family: var(--f-display); font-size: 15.5px; font-weight: 800; color: #fff; box-shadow: 0 8px 18px rgba(0, 0, 0, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.25); }
  .b:hover:not(:disabled) { filter: brightness(1.12); }
  .b:disabled { opacity: 0.55; cursor: default; }
  .b kbd { font: 700 12px var(--f-body); padding: 1px 6px; border-radius: 5px; background: rgba(0, 0, 0, 0.28); }
  .cek { background: linear-gradient(180deg, #3fa56e, #237046); }
  .dur { background: linear-gradient(180deg, #c84a45, #8d2623); }
  .ikiye { background: linear-gradient(180deg, #7d52b0, #533080); }
  .dagit { height: 46px; background: linear-gradient(180deg, #ffe9a8, #e3b64f 55%, #b8842a); color: #3a1f07; padding: 0 28px; }
  .onerilen { position: relative; outline: 3px solid var(--gold-glow); outline-offset: 3px; }
  .onerilen::before { content: "öneri"; position: absolute; left: 50%; bottom: calc(100% + 7px); translate: -50% 0; padding: 1px 9px; border-radius: 999px; font: 700 12px var(--f-body); color: #1b1608; background: var(--gold-glow); }

  @keyframes bel { from { transform: scale(0.6); opacity: 0; } }
  @media (max-width: 1000px) {
    .kontrol { padding-inline: 0; }
    .oner { position: static; translate: none; }
    .fis.bahis:not(.ortada) { right: -14px; width: 40px; height: 40px; font-size: 12px; }
    .kisi { min-width: 0; padding-right: 10px; }
  }
  @media (max-height: 700px) { .koltuk.k0, .koltuk.k3 { translate: 0 -26px; } .masa { height: clamp(372px, calc(100vh - 176px), 820px); } }
</style>
