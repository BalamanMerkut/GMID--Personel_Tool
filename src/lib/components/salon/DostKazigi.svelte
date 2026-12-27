<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Dost Kazığı masası: ortada açık kartlar, herkesin önünde yediği kazıklar, altta el. Eşi olan kart parlar; seçilince
  // toplanacak kartlar ve atılabilecek rakipler aydınlanır, rakibe tıklayınca kazık gider. Kurallar sunucuda (kazik.rs).
  import { onMount, untrack } from "svelte";
  import { cubicOut } from "svelte/easing";
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Cagir from "./Cagir.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import IskambilKart from "./IskambilKart.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import Switch from "../Switch.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Oyuncu = { koltuk: (NonNullable<LobiKoltuk> & { ben?: boolean }) | null; kart: number; tepe: number[]; yigin: number; puan: number; toplam: number };
  /** Kazığın alındığı yer: ortadaki açık kartlar, ıskarta ya da bir oyuncunun önü (koltuk numarası). */
  type Yer = "yer" | "iskarta" | number;
  type Secenek = { nereden: Yer; hedef: number; puan: number };
  type Oda = {
    asama: "bekliyor" | "oyun" | "ara" | "bitti"; giris: number; el_sayisi: number; iskarta?: boolean; esli?: boolean; el_no: number; sira: number; kalan: number; sure: number; ben: number | null;
    elim: number[]; eslesen: number[]; secenekler?: Record<string, Secenek[]>; yer: number[]; atik?: number[]; atik_sayi?: number; yedi?: boolean[]; deste: number; son: { no: number; kim: number; kart: number; hedef: number | null; kartlar: number[] } | null;
    oyuncular: Oyuncu[]; puanlar: number[][]; oyun_sonu: { kazananlar: number[]; kazanc: number } | null; olaylar: string[]; bot_var: boolean; bos_var: boolean; baslar: boolean;
  };

  const GIRISLER = [0, 50, 100, 250, 500, 1000];
  const ELLER = [1, 3, 5, 7, 9, 11];
  const sayi = (n: number) => n.toLocaleString("tr-TR");
  /** Kartın puanı (kazik.rs `puan` ile aynı). */
  const puan = (k: number) => [10, 2, 30, 4, 5, 6, 7, 8, 9, 10, 20, 10, 10][k % 13];

  let giris = $state(100);
  let el = $state(3);
  let botlu = $state(true);
  let iskarta = $state(false);
  let esli = $state(false);
  const m = new OdaMasasi<Oda>("kazik", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris, el, bot: botlu, iskarta, esli }) });
  const oda = $derived(m.oda);
  const mesgul = $derived(m.mesgul);
  const hamle = m.hamle;
  const ben = $derived(oda?.ben ?? null);
  const suruyor = $derived(oda?.asama === "oyun" || oda?.asama === "ara");
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);

  let secili = $state<number | null>(null);
  /** Iskartalıda kartın eşi birkaç yerdeyse seçilen yer. */
  let kaynak = $state<Yer | null>(null);
  let ustunde = $state<number | null>(null);
  let tablo = $state(false);
  /** El bitince tablo, son kart yerine varınca açılır. */
  let tabloHazir = $state(true);
  /** Iskartada yeni kart uçarken altında duran önceki kart. */
  let altta = $state<number | null>(null);
  let vurus = $state<{ no: number; kim: number; hedef: number; puan: number } | null>(null);
  let sil: ReturnType<typeof setTimeout> | undefined;
  let bekle: ReturnType<typeof setTimeout> | undefined;

  const eslesen = $derived(new Set(siram ? oda!.eslesen : []));
  const parlayan = $derived(siram ? (secili ?? (ustunde !== null && eslesen.has(ustunde) ? ustunde : null)) : null);
  const ayni = (k: number) => parlayan !== null && k % 13 === parlayan % 13;
  const kazik = $derived(parlayan === null || !oda ? 0 : puan(parlayan) * (1 + oda.yer.filter(ayni).length + oda.oyuncular.reduce((t, o) => t + o.tepe.filter(ayni).length, 0)));
  /** Iskartalıda seçili kartla yapılabilecekler: önce nereden alınacağı, sonra kime atılacağı seçilir. */
  const secenek = $derived((secili !== null && siram && oda?.secenekler?.[secili]) || []);
  const kaynaklar = $derived([...new Set(secenek.map((x) => x.nereden))]);
  const yerSec = $derived(kaynak === null && kaynaklar.length > 1);
  const hedefPuan = (i: number) => (oda?.secenekler ? (yerSec ? undefined : secenek.find((x) => x.hedef === i && x.nereden === kaynak)?.puan) : secili !== null && i !== ben && i !== esim ? kazik : undefined);

  /** Koltuklar benden başlayarak dizilir; oyunda boş koltuk gösterilmez. Yerler: alt, sağ, üst, sol. */
  const yerler = $derived.by(() => {
    if (!oda) return [];
    const l = [0, 1, 2, 3].map((n) => ((ben ?? 0) + n) % 4).filter((i) => !oda.el_no || !suruyor || oda.oyuncular[i].koltuk);
    const ad = l.length === 2 ? ["alt", "ust"] : l.length === 3 ? ["alt", "sag", "sol"] : ["alt", "sag", "ust", "sol"];
    return l.map((i, n) => ({ i, yer: ad[n] }));
  });
  /** Eşlide karşımda oturan takım arkadaşım. */
  const esim = $derived(oda?.esli && ben !== null ? (ben + 2) % 4 : null);
  const rakipler = $derived(yerler.filter((x) => x.i !== ben && x.i !== esim && oda!.oyuncular[x.i].koltuk));
  /** Puanı en az olan rakip (o an önde olan). */
  const onde = $derived.by(() => {
    const p = (i: number) => (oda!.esli ? [i, (i + 2) % 4] : [i]).reduce((t, j) => t + oda!.oyuncular[j].toplam + oda!.oyuncular[j].puan, 0);
    const l = rakipler.map((x) => [x.i, p(x.i)]).sort((a, b) => a[1] - b[1]);
    return l.length > 1 && l[0][1] < l[1][1] ? l[0][0] : null;
  });

  // Kart bir yerden ötekine uçar: yeni hâl gelince kartların ekrandaki eski yerleri not edilir, yeni yerine oradan gelir.
  const eskiYer = new Map<number, DOMRect>();
  let kutu = $state<HTMLElement>();
  let gelis: { kart: number; kim: number } | null = null;
  function uc(node: HTMLElement, { k, i = 0 }: { k: number; i?: number }) {
    const son = node.getBoundingClientRect();
    const kaynak = eskiYer.get(k) ?? kutu?.querySelector(gelis?.kart === k ? `[data-kisi="${gelis.kim}"]` : ".deste")?.getBoundingClientRect();
    if (!kaynak || !son.width) return { duration: 0 };
    const x = kaynak.left + kaynak.width / 2 - son.left - son.width / 2;
    const y = kaynak.top + kaynak.height / 2 - son.top - son.height / 2;
    const b = Math.min(1.6, eskiYer.has(k) ? kaynak.width / son.width : 0.6);
    return { duration: 460, delay: eskiYer.has(k) ? 0 : i * 70, easing: cubicOut, css: (_: number, u: number) => `transform:translate(${x * u}px,${y * u}px) scale(${1 + (b - 1) * u}) rotate(${u * 14}deg);z-index:9` };
  }

  function geldi(y: Oda, o: Oda | null) {
    eskiYer.clear();
    kutu?.querySelectorAll<HTMLElement>("[data-k]").forEach((n) => eskiYer.set(Number(n.dataset.k), n.getBoundingClientRect()));
    const yeniSon = y.son && y.son.no !== o?.son?.no ? y.son : null;
    gelis = yeniSon && { kart: yeniSon.kart, kim: yeniSon.kim };
    if (!o) {
      tabloHazir = true;
      vurus = null;
      altta = null;
      return;
    }
    if (y.atik_sayi !== o.atik_sayi) altta = (y.atik_sayi ?? 0) > (o.atik_sayi ?? 0) && y.el_no === o.el_no ? (o.atik?.at(-1) ?? null) : null;
    if (yeniSon) {
      ses("kart");
      if (yeniSon.hedef !== null) {
        vurus = { no: yeniSon.no, kim: yeniSon.kim, hedef: yeniSon.hedef, puan: yeniSon.kartlar.reduce((t, k) => t + puan(k), 0) };
        ses(yeniSon.hedef === y.ben ? "dur" : "fis", 330);
        clearTimeout(sil);
        sil = setTimeout(() => (vurus = null), 2400);
      }
    } else if (y.elim.length > o.elim.length) for (let i = 0; i < 4; i++) ses("kart", i * 80);
    if (y.asama === "oyun" && y.ben !== null && y.sira === y.ben && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 450);
    if (y.sira !== o.sira || y.asama !== "oyun") secili = kaynak = null;
    if (o.asama === "oyun" && y.asama !== "oyun") {
      tablo = tabloHazir = false;
      clearTimeout(bekle);
      bekle = setTimeout(() => {
        tabloHazir = true;
        if (y.asama === "bitti" && y.ben !== null) ses(y.oyun_sonu?.kazananlar.includes(y.ben) ? "buyuk" : "kaybet");
      }, 1900);
    }
  }

  function sec(k: number) {
    if (!siram || mesgul) return;
    if (!eslesen.has(k)) return void hamle("oyna", { kart: k });
    if (oda?.secenekler) {
      secili = secili === k ? null : k;
      kaynak = null;
      if (secili !== null && kaynaklar.length === 1) yerdenAl(kaynaklar[0]);
      return;
    }
    if (rakipler.length === 1) return void hamle("oyna", { kart: k, hedef: rakipler[0].i });
    secili = secili === k ? null : k;
  }
  /** Kazığın alınacağı yer seçildi; atılacak tek kişi varsa hemen oynanır. */
  function yerdenAl(y: Yer) {
    kaynak = y;
    const l = secenek.filter((x) => x.nereden === y);
    if (l.length === 1) at(l[0].hedef);
  }
  function at(i: number) {
    const k = secili;
    if (k === null || mesgul) return;
    const nereden = kaynak;
    secili = kaynak = null;
    void hamle("oyna", { kart: k, hedef: i, ...(nereden === null ? {} : { nereden }) });
  }
  function kalk() {
    if (suruyor && !confirm("Oyun sürüyor: kalkarsan yerine bilgisayar oynar, girişin geri gelmez. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  /** Puan tablosunun satırları: eşlide iki takım, yoksa oyuncular; az puanlı üstte. */
  const satirlar = $derived.by(() => {
    if (!oda) return [];
    const l = oda.esli ? [[0, 2], [1, 3]] : [0, 1, 2, 3].filter((i) => oda.oyuncular[i].koltuk).map((i) => [i]);
    return l.map((k) => ({ k, ad: k.map((i) => oda.oyuncular[i].koltuk?.ad ?? "Boş").join(" ve "), benim: ben !== null && k.includes(ben), toplam: k.reduce((t, i) => t + oda.oyuncular[i].toplam, 0), simdi: k.reduce((t, i) => t + oda.oyuncular[i].toplam + (oda.asama === "oyun" ? oda.oyuncular[i].puan : 0), 0) })).sort((a, b) => a.toplam - b.toplam);
  });
  const tabloAcik = $derived(!!oda && oda.puanlar.length > 0 && (oda.asama === "ara" || oda.asama === "bitti" ? tabloHazir : tablo));
  onMount(() => {
    const dur = m.baslat();
    return () => {
      clearTimeout(sil);
      clearTimeout(bekle);
      dur();
    };
  });
</script>

<svelte:window onkeydowncapture={(e) => e.key === "Escape" && secili !== null && (e.preventDefault(), e.stopPropagation(), (secili = kaynak = null))} />

{#snippet kart(k: number, i = 0, yer: Yer | null = null)}
  <span class="k" class:toplanir={ayni(k) && (kaynak === null || kaynak === yer)} data-k={k} in:uc={{ k, i }}><IskambilKart kart={k} /></span>
{/snippet}

{#snippet buradan(y: Yer)}
  {#if yerSec && kaynaklar.includes(y)}<button class="buradan" disabled={mesgul} onclick={() => yerdenAl(y)}><span>Buradan al</span></button>{/if}
{/snippet}

{#snippet yigin(o: Oyuncu, i: number)}
  {@const kilit = o.tepe.length === 4}
  <div class="yigin" class:kilit title={kilit ? `Kilitli: dördü de burada, artık alınamaz · ${o.puan} puan` : o.yigin ? `${o.yigin} kart, ${o.puan} puan` : ""}>
    {#if o.yigin > o.tepe.length}<span class="alt-kart a2"></span><span class="alt-kart"></span>{/if}
    {#each o.tepe as k (k)}{@render kart(k, 0, i)}{:else}<span class="bos-yigin">{#if oda!.yedi && oda!.iskarta && !oda!.yedi[i]}Temiz<b>−100</b>{:else}Önü temiz{/if}</span>{/each}
    {#if kilit}<span class="kilit-im"><Icon name="lock" size={14} /></span>{/if}
    {@render buradan(i)}
  </div>
{/snippet}

{#snippet kisi(i: number)}
  {@const o = oda!.oyuncular[i]}
  <div class="kisi" data-kisi={i} class:vuruldu={vurus?.hedef === i} class:es={i === esim}>
    {#if o.koltuk}
      <span class="av">{#if o.koltuk.bot}{#if oda!.esli && ben !== null && !suruyor}<button class="bot" disabled={mesgul} title="Bu yere geç" aria-label="Bilgisayarın yerine geç" onclick={() => m.otur(i)}>🤖</button>{:else}<span class="bot">🤖</span>{/if}{:else}<Avatar kisi={{ id: o.koltuk.kullanici ?? `k${i}`, ad: o.koltuk.ad, avatar: o.koltuk.avatar }} boy={40} nokta={false} />{/if}</span>
      {#if i === esim}<em class="es-roz">Eşin</em>{/if}
      <span class="kisi-tx"><b>{o.koltuk.ad}</b>{#if oda!.el_no}<span><strong>{sayi(o.puan)}</strong> puan{#if oda!.el_no > 1}&nbsp;· toplam {sayi(o.toplam + (oda!.asama === "oyun" ? o.puan : 0))}{/if}</span>{/if}</span>
      {#if oda!.asama === "oyun" && oda!.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / oda!.sure) * 100)}%"></span>{/if}
    {:else}
      <button class="av bos" disabled={mesgul || suruyor} onclick={() => m.otur(i)} aria-label="Bu koltuğa otur" title={ben === null ? "Bu koltuğa otur" : "Bu yere geç"}><Icon name="plus" size={14} /></button>
      <span class="kisi-tx"><b class="soluk">{i === esim ? "Eşinin yeri" : "Boş koltuk"}</b><span>{ben === null ? "Oturmak için + bas" : oda!.esli ? "Geçmek için + bas" : "Arkadaşını bekliyor"}</span></span>
    {/if}
    {#if vurus?.hedef === i}{#key vurus.no}<em class="arti">+{vurus.puan}</em>{/key}{/if}
  </div>
{/snippet}

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Ortadaki kartlar<Bilgi>Iskartalıda ortada 4 açık kart durur, eşi olmayan kart ayrı yığına (ıskartaya) atılır. Kazığı tek yerden alırsın: ortadan, ıskartanın üstünden ya da birinin önünden. Elde hiç kazık yemeyen −100 alır.</Bilgi></span>
    <div class="secenekler" style:grid-template-columns="1fr 1fr"><button aria-pressed={!iskarta} onclick={() => (iskarta = false)}>Hepsi açık</button><button aria-pressed={iskarta} onclick={() => (iskarta = true)}>Iskartalı</button></div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Takım<Bilgi>Eşlide karşılıklı oturanlar takımdır. Kazık yalnız rakiplere atılır, iki eşin puanı toplanır, kazanan takım ortadakini bölüşür. 4 kişiyle oynanır.</Bilgi></span>
    <div class="secenekler" style:grid-template-columns="1fr 1fr"><button aria-pressed={!esli} onclick={() => (esli = false)}>Herkes tek</button><button aria-pressed={esli} onclick={() => (esli = true)}>Eşli 2'ye 2</button></div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Kaç el</span>
    <div class="secenekler" style:grid-template-columns="repeat({ELLER.length}, 1fr)">{#each ELLER as n (n)}<button aria-pressed={el === n} onclick={() => (el = n)}>{n}</button>{/each}</div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Oyun girişi<Bilgi>Oyunun başında bir kez alınır; bütün eller bitince puanı en az olan ortadakini alır.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayi(g)}</button>{/each}</div>
    {#if giris > altin}<AltinAz gerek={giris} {altin} />{/if}
  </div>
  <div class="ayar satir"><span class="ayar-ad">Boş yerlere bilgisayar otursun</span><Switch checked={botlu} label="Boş yerlere bilgisayar otursun" onchange={(v) => (botlu = v)} /></div>
{/snippet}

{#snippet puanTablosu(o: Oda)}
  <div class="tablo-kart">
    {#if o.asama === "bitti" && o.oyun_sonu}
      <span class="tac">👑</span>
      <b class="buyuk">{o.oyun_sonu.kazananlar.map((i) => o.oyuncular[i].koltuk?.ad ?? "Kalkan oyuncu").join(" ve ")} kazandı</b>
      {#if o.oyun_sonu.kazanc > 0}<span class="kazanc">+{sayi(o.oyun_sonu.kazanc)} altın</span>{/if}
    {:else}<b class="buyuk">{o.asama === "ara" ? `${o.el_no}. el bitti` : "Puan tablosu"}</b>{/if}
    <div class="tablo-kay">
      <table>
        <thead><tr><th></th>{#each o.puanlar as _, i (i)}<th>{i + 1}. el</th>{/each}<th>Toplam</th></tr></thead>
        <tbody>
          {#each satirlar as t, s (t.k[0])}
            <tr class:onde={s === 0} class:benim={t.benim}><td>{t.ad}</td>{#each o.puanlar as l, j (j)}<td>{sayi(t.k.reduce((a, i) => a + l[i], 0))}</td>{/each}<td class="top">{sayi(t.toplam)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <span class="sub small">Puanı en az olan {o.esli ? "takım " : ""}kazanır</span>
    {#if o.asama === "ara" && kalan >= 0}<span class="sonraki">Sonraki el {Math.ceil(kalan / 1000)} sn içinde</span>
    {:else if o.asama === "bitti" && m.sahip}<button class="btn" disabled={mesgul || !o.baslar} onclick={() => hamle("basla")}><Icon name="play" size={15} />Yeni oyun{o.giris ? ` · ${sayi(o.giris)} altın` : ""}</button>
    {:else if o.asama === "bitti" && ben !== null}<span class="sonraki">Yeni oyunu masayı açan başlatır</span>
    {:else if o.asama === "oyun"}<button class="btn ghost sm" onclick={() => (tablo = false)}>Kapat</button>{/if}
  </div>
{/snippet}

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else}
<div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
  <div class="masa-ana">
{#if oda}
  {@const o = oda}
  <div class="ust">
    <span class="sub">{m.onizleme ? "Dost Kazığı · 2-4 kişi" : `${o.esli ? "Eşli · " : ""}${o.iskarta ? "Iskartalı · " : ""}${o.el_no ? `${o.el_no}/${o.el_sayisi}. el` : `${o.el_sayisi} el`}${o.giris ? ` · giriş ${sayi(o.giris)}` : ""}`}</span>
    <NasilOynanir oyun="kazik" />
    <div class="acts">
      {#if m.sahip && !suruyor}
        <button class="btn ghost sm" disabled={mesgul || !o.bos_var} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !o.bot_var} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
      {/if}
      {#if o.asama === "oyun" && o.puanlar.length}<button class="btn ghost sm" aria-pressed={tablo} title="Puan tablosu" onclick={() => (tablo = !tablo)}><Icon name="chart" size={14} /><span class="genis">Puanlar</span></button>{/if}
      {#if ben !== null}
        {#if m.odaId !== null && !suruyor && (o.bos_var || o.bot_var)}<Cagir oyun="kazik" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        {#if m.odaId !== null}
          <Hediyeler oyun="kazik" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk)} bind:altin />
          <Tepkiler oyun="kazik" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />
        {/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <section class="masa" class:takimli={o.esli && !!o.el_no && ben !== null} bind:this={kutu}>
    {#each yerler as { i, yer } (i)}
      {@const x = o.oyuncular[i]}
      {@const p = x.koltuk ? hedefPuan(i) : undefined}
      {@const hedef = p !== undefined}
      <div class="oyuncu {yer}" data-koltuk={x.koltuk?.kullanici ?? undefined} class:sira={o.asama === "oyun" && o.sira === i} class:hedef>
        {@render kisi(i)}
        {#if o.el_no && x.koltuk}
          {#if i !== ben && x.kart}<span class="gizli" title="{x.kart} kartı var">{#each Array(x.kart) as _, j (j)}<IskambilKart kart={null} />{/each}</span>{/if}
          {@render yigin(x, i)}
          {#if i === ben}
            <div class="elim">
              {#each o.elim as k, j (k)}
                <button class="el-kart" class:esli={eslesen.has(k)} class:secili={secili === k} class:soluk={siram && secili !== null && secili !== k} disabled={!siram || mesgul} aria-label="Kartı oyna, {puan(k)} puan"
                  title={!siram ? "" : eslesen.has(k) ? "Aynısı masada: tıkla, kime atacağını seç" : "Aynısı yok: tıklarsan ortaya bırakılır"}
                  onclick={() => sec(k)} onpointerenter={() => (ustunde = k)} onpointerleave={() => (ustunde = null)}>
                  {@render kart(k, j)}<i class="pn">{puan(k)}</i>
                </button>
              {:else}{#if o.asama === "oyun"}<span class="bos-el">Yeni kartlar geliyor</span>{/if}{/each}
            </div>
          {/if}
        {/if}
        {#if hedef}<button class="at" disabled={mesgul} onclick={() => at(i)}><span>{kaynak === i ? "Buraya işle" : "Buraya at"} · {p} puan</span>{#if i === onde}<em>Önde</em>{/if}</button>{/if}
      </div>
      {#if x.koltuk}<div class="hediye-yer {yer}"><MasaHediye kisi={x.koltuk.kullanici} ad={x.koltuk.ad} boy={60} /></div>{/if}
    {/each}

    <div class="orta">
      {#if !o.el_no || o.asama === "bekliyor"}
        <div class="bekle">
          <OyunSimge ad="kazik" boy={54} />
          {#if ben === null}
            <b>{m.onizleme ? "Masa boş" : `${m.bakilan?.sahip ?? "Arkadaş"} masası`}</b><span class="sub">Boş bir koltuğa bas ya da açık bir masa seç</span>
          {:else}
            <b>Masa hazırlanıyor</b>
            {#if m.sahip}
              <span class="sub small">{o.baslar ? "Hazır olunca başlat" : o.esli ? "Eşli oyun 4 kişiyle başlar" : "En az 2 kişi olunca başlat"}</span>
              <button class="btn" disabled={mesgul || !o.baslar} onclick={() => hamle("basla")}><Icon name="play" size={15} />Oyunu başlat</button>
            {:else}<span class="sub small">Masayı açan kişinin başlatması bekleniyor</span>{/if}
          {/if}
        </div>
      {:else}
        <div class="deste" title="Destede {o.deste} kart">{#if o.deste}<IskambilKart kart={null} /><IskambilKart kart={null} /><IskambilKart kart={null} /><b>{o.deste}</b>{:else}<span class="son-el">Son kartlar</span>{/if}</div>
        {#if o.iskarta}
          {@const atik = o.atik ?? []}
          {@const alt = (o.atik_sayi ?? 0) - atik.length}
          {#if o.yer.length}<div class="yer acik">{#each o.yer as k, j (k)}{@render kart(k, j, "yer")}{/each}{@render buradan("yer")}</div>{/if}
          {#if o.atik}<div class="iskarta">
            <div class="yigin" title="Iskartada {o.atik_sayi} kart, yalnız üstteki alınır">
              {#if alt > 1}<span class="alt-kart a2"></span>{/if}{#if alt > 0}<span class="alt-kart"></span>{/if}
              {#if altta !== null && alt > 0}<span class="k onceki"><IskambilKart kart={altta} /></span>{/if}
              {#each atik as k, j (k)}{@render kart(k, j, "iskarta")}{:else}<span class="bos-yigin">Boş</span>{/each}
              {@render buradan("iskarta")}
            </div>
            <span style:visibility={yerSec ? "hidden" : null}>Iskarta{#if o.atik_sayi}&nbsp;· {o.atik_sayi} kart{/if}</span>
          </div>{/if}
        {:else}<div class="yer" class:cok={o.yer.length > 10}>{#each o.yer as k, j (k)}{@render kart(k, j)}{:else}<span class="bos-el">Ortada kart kalmadı</span>{/each}</div>{/if}
      {/if}
    </div>
    {#if o.esli && o.el_no && ben !== null}
      <div class="takimlar" title="Takımların toplam puanı (az olan kazanır)">{#each [...satirlar].sort((a, b) => Number(b.benim) - Number(a.benim)) as t (t.k[0])}<span class:benim={t.benim}>{t.benim ? "Siz" : "Rakipler"}<b>{sayi(t.simdi)}</b></span>{/each}</div>
    {/if}
    {#if vurus && o.oyuncular[vurus.hedef].koltuk}
      {#key vurus.no}<div class="duyuru" class:bana={vurus.hedef === ben} role="status">
        {vurus.kim === ben ? `${o.oyuncular[vurus.hedef].koltuk?.ad} kazığı yedi` : vurus.hedef === ben ? `${o.oyuncular[vurus.kim].koltuk?.ad} sana kazık attı` : `${o.oyuncular[vurus.kim].koltuk?.ad} → ${o.oyuncular[vurus.hedef].koltuk?.ad}`}<b>+{vurus.puan}</b>
      </div>{/key}
    {/if}
    {#if tabloAcik}{@render puanTablosu(o)}{/if}
  </section>

  {#if o.asama === "oyun"}
    <p class="durum">
      {#if siram}<b class="sende">Sıra sende</b>
        <span>{yerSec ? "Aynısı birkaç yerde: hangisini alıyorsun?" : secili !== null ? "Kazığı kime atıyorsun?" : eslesen.size ? "Parlayan kartın aynısı masada: kazık atabilirsin" : `Aynısı olan kartın yok, birini ${oda.iskarta ? "ıskartaya" : "ortaya"} bırak`} · {Math.ceil(kalan / 1000)} sn</span>
      {:else}<span>Sırada {o.oyuncular[o.sira].koltuk?.ad ?? "…"}</span>{/if}
    </p>
  {/if}
  {#if o.olaylar.length}<section class="panel olaylar">{#each o.olaylar as y, i (i)}<span>{y}</span>{/each}</section>{/if}
{:else}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{/if}
  </div>
  {#if !m.oturuyor || m.listeAcik}
    <MasaYani simge="kazik" kece="bordo" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("kazik", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} />
  {/if}
</div>
{/if}

<style>
  .yukleniyor { align-self: center; }
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }

  .masa {
    --k: clamp(42px, 7.4vh, 70px);
    position: relative; display: grid; grid-template: "ust ust ust" auto "sol orta sag" minmax(0, 1fr) "alt alt alt" auto / 214px minmax(0, 1fr) 214px; gap: 8px;
    height: clamp(430px, calc(100vh - 176px), 860px); padding: 14px 18px; border-radius: 34px; border: 13px solid #54301a;
    background: radial-gradient(ellipse at 50% 46%, #94354a 0%, #6a2031 46%, #38101a 100%);
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.5), inset 0 0 90px rgba(0, 0, 0, 0.5), 0 0 0 2px #2b1709, 0 18px 40px rgba(0, 0, 0, 0.5);
  }
  .masa::before { content: ""; position: absolute; inset: 12px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.22); pointer-events: none; }
  .masa :global(.kart) { animation: none; }

  .oyuncu { position: relative; display: flex; align-items: center; justify-content: center; gap: 14px; min-width: 0; border-radius: 20px; }
  .oyuncu.ust { grid-area: ust; justify-self: center; padding: 0 16px; }
  .oyuncu.sol { grid-area: sol; flex-direction: column; }
  .oyuncu.sag { grid-area: sag; flex-direction: column; }
  .oyuncu.alt { grid-area: alt; gap: 22px; padding-bottom: 8px; }
  .kisi { position: relative; display: flex; align-items: center; gap: 10px; padding: 6px 14px 6px 8px; border-radius: 16px; background: rgba(0, 0, 0, 0.36); border: 2px solid transparent; min-width: 160px; max-width: 210px; }
  .sira .kisi { border-color: var(--gold); box-shadow: 0 0 20px rgba(227, 194, 112, 0.5); }
  .kisi.vuruldu { animation: sars 0.5s 0.32s; }
  .av { position: relative; display: grid; place-items: center; width: 42px; height: 42px; border-radius: 50%; flex: none; }
  .av.bos { padding: 0; background: none; border: 2px dashed rgba(255, 255, 255, 0.32); color: rgba(255, 255, 255, 0.5); }
  .av.bos:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .bot { font-size: 24px; }
  .kisi-tx { display: flex; flex-direction: column; min-width: 0; }
  .kisi-tx b { color: #f6f1e4; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .kisi-tx b.soluk { color: rgba(255, 255, 255, 0.55); }
  .kisi-tx > span { font-size: 12px; color: #e2cfd0; white-space: nowrap; }
  .kisi-tx strong { font: 800 15px var(--f-display); color: var(--gold-glow); }
  .sure { position: absolute; left: 12px; bottom: 0; max-width: calc(100% - 24px); height: 3px; border-radius: 3px; background: var(--gold); transition: width 0.25s linear; }
  .arti { position: absolute; right: -10px; top: -12px; padding: 3px 11px; border-radius: 999px; font: 800 16px var(--f-display); font-style: normal; color: #fff; background: #b8433c; box-shadow: 0 6px 14px rgba(0, 0, 0, 0.5); z-index: 5; animation: patla 0.4s 0.3s cubic-bezier(0.2, 1.5, 0.4, 1) backwards; }

  .kisi.es { border-color: rgba(227, 194, 112, 0.5); }
  .es-roz { position: absolute; left: 50%; top: -11px; transform: translateX(-50%); padding: 1px 10px; border-radius: 999px; font: 800 12px var(--f-display); font-style: normal; color: #1b1608; background: var(--gold); }
  button.bot { padding: 0; border: 0; background: none; line-height: 1; cursor: pointer; }
  button.bot:hover { transform: scale(1.15); }
  .takimlar { position: absolute; left: 24px; top: 22px; display: flex; flex-direction: column; gap: 4px; padding: 8px 14px; border-radius: 14px; font-size: 13px; color: #e2cfd0; background: rgba(0, 0, 0, 0.42); }
  .takimlar span { display: flex; align-items: baseline; justify-content: space-between; gap: 16px; }
  .takimlar b { font: 800 17px var(--f-display); color: #f6f1e4; }
  .takimlar .benim { background: none; }
  .takimlar .benim, .takimlar .benim b { color: var(--gold-glow); }

  .gizli { --k: 26px; display: flex; }
  .gizli :global(.kart) { box-shadow: inset 0 0 0 2px #f3ecda, -2px 2px 5px rgba(0, 0, 0, 0.4); }
  .gizli :global(.kart + .kart) { margin-left: -11px; }
  .yigin { position: relative; display: flex; align-items: center; justify-content: center; min-width: calc(var(--k) + 14px); min-height: calc(var(--k) * 1.42 + 6px); }
  .yigin .k + .k { margin-left: calc(var(--k) * -0.62); }
  .alt-kart { position: absolute; width: var(--k); height: calc(var(--k) * 1.42); border-radius: calc(var(--k) * 0.12); background: linear-gradient(160deg, #e6dfcd, #cfc6b0); box-shadow: 0 3px 8px rgba(0, 0, 0, 0.4); transform: translate(-4px, 4px) rotate(-5deg); }
  .alt-kart.a2 { transform: translate(-8px, 7px) rotate(-11deg); }
  .bos-yigin { display: grid; place-items: center; width: var(--k); height: calc(var(--k) * 1.42); padding: 4px; border-radius: 9px; border: 2px dashed rgba(255, 255, 255, 0.2); font-size: 12px; line-height: 1.2; text-align: center; color: rgba(255, 255, 255, 0.55); }
  .bos-yigin b { display: block; font-size: 13px; color: #8fe0b4; }
  .yigin.kilit .k { filter: brightness(0.5); }
  .kilit-im { position: absolute; display: grid; place-items: center; width: 30px; height: 30px; border-radius: 50%; color: var(--gold-glow); background: rgba(20, 9, 12, 0.92); box-shadow: 0 0 0 1.5px var(--gold-dim); }
  .buradan { position: absolute; inset: -8px -10px; z-index: 5; display: flex; align-items: flex-end; justify-content: center; padding: 0; border: 2px dashed var(--gold-glow); border-radius: 14px; background: rgba(240, 216, 120, 0.1); cursor: pointer; animation: cagir 1.2s ease-in-out infinite; }
  .buradan:hover { background: rgba(240, 216, 120, 0.26); }
  .buradan span { margin-bottom: -13px; padding: 3px 12px; border-radius: 999px; font: 800 13px var(--f-display); color: #1b1608; background: var(--gold-glow); box-shadow: 0 6px 14px rgba(0, 0, 0, 0.45); white-space: nowrap; }
  /* Hediyeler masanın boş köşelerinde, herkesin sol elinin tarafında durur. */
  .hediye-yer { position: absolute; z-index: 2; }
  .hediye-yer.sol { left: 26px; top: 22px; }
  .hediye-yer.ust { right: 26px; top: 22px; }
  .hediye-yer.sag { right: 26px; bottom: 22px; }
  .hediye-yer.alt { left: 26px; bottom: 22px; }
  .takimli .hediye-yer.sol { left: 205px; }
  .k { position: relative; display: inline-flex; border-radius: calc(var(--k) * 0.12); }
  .k.toplanir { box-shadow: 0 0 0 3px var(--gold-glow), 0 0 22px rgba(240, 216, 120, 0.8); }

  .at { position: absolute; inset: -6px; z-index: 4; display: flex; align-items: flex-end; justify-content: center; padding: 0 0 4px; border: 2px dashed var(--gold-glow); border-radius: 20px; background: rgba(240, 216, 120, 0.12); cursor: pointer; animation: cagir 1.2s ease-in-out infinite; }
  .at span { padding: 5px 16px; border-radius: 999px; font: 800 14px var(--f-display); color: #1b1608; background: var(--gold-glow); box-shadow: 0 6px 14px rgba(0, 0, 0, 0.45); white-space: nowrap; }
  .at em { position: absolute; left: 50%; top: -11px; transform: translateX(-50%); padding: 2px 12px; border-radius: 999px; font: 800 12px var(--f-display); font-style: normal; color: var(--gold-glow); background: #1b1608; box-shadow: 0 0 0 1.5px var(--gold-dim); }
  .at:hover { background: rgba(240, 216, 120, 0.26); }
  .oyuncu.ust .at { align-items: center; justify-content: flex-end; padding: 0 12px; }
  .oyuncu.ust.hedef { padding: 0 200px; }

  .elim { --k: clamp(58px, 11.4vh, 104px); display: flex; gap: 10px; min-height: calc(var(--k) * 1.42 + 14px); align-items: flex-end; }
  .el-kart { position: relative; padding: 0; border: 0; background: none; cursor: default; transition: transform 0.16s; }
  .el-kart:not(:disabled) { cursor: pointer; }
  .el-kart:hover:not(:disabled) { transform: translateY(-10px); }
  .el-kart.secili { transform: translateY(-18px); }
  .el-kart.esli { border-radius: calc(var(--k) * 0.12); animation: cagir 1.4s ease-in-out infinite; }
  .el-kart.soluk { opacity: 0.6; }
  .pn { position: absolute; left: 50%; bottom: -9px; transform: translateX(-50%); min-width: 30px; padding: 1px 8px; border-radius: 999px; font: 800 12.5px var(--f-display); font-style: normal; text-align: center; color: var(--gold-glow); background: #1c0f12; box-shadow: 0 0 0 1.5px var(--gold-dim); }
  .bos-el { align-self: center; font-size: 13px; color: rgba(255, 255, 255, 0.6); }

  .orta { grid-area: orta; position: relative; display: flex; align-items: center; justify-content: center; gap: 28px; min-width: 0; min-height: 0; }
  .deste { position: relative; width: var(--k); height: calc(var(--k) * 1.42); flex: none; display: grid; place-items: center; }
  .deste :global(.kart) { position: absolute; inset: 0; }
  .deste :global(.kart:nth-child(2)) { transform: translate(-3px, -3px); }
  .deste :global(.kart:nth-child(3)) { transform: translate(-6px, -6px); }
  .deste b { position: absolute; right: -8px; bottom: -8px; min-width: 26px; height: 24px; padding: 0 7px; display: grid; place-items: center; border-radius: 999px; font-size: 12.5px; background: #1b1012; color: var(--gold-glow); box-shadow: 0 0 0 2px var(--gold-dim); }
  .son-el { font-size: 12px; text-align: center; color: rgba(255, 255, 255, 0.6); }
  .yer { display: flex; flex-wrap: wrap; align-content: center; justify-content: center; gap: 9px; min-width: 0; max-width: 620px; }
  .yer.acik { position: relative; flex-wrap: nowrap; }
  .iskarta { display: flex; flex-direction: column; align-items: center; gap: 8px; font-size: 13px; color: rgba(255, 255, 255, 0.72); }
  .k.onceki { position: absolute; }
  .yer.cok { --k: clamp(36px, 5.8vh, 54px); gap: 6px; }
  .bekle { display: flex; flex-direction: column; align-items: center; gap: 8px; color: #f6f1e4; text-align: center; }

  .duyuru { position: absolute; left: 50%; top: 27%; translate: -50% -50%; z-index: 7; display: flex; align-items: center; gap: 14px; padding: 9px 12px 9px 22px; border-radius: 999px; font: 800 18px var(--f-display); white-space: nowrap; color: #f8efd8; background: rgba(18, 8, 10, 0.92); border: 1px solid rgba(227, 194, 112, 0.55); box-shadow: 0 14px 34px rgba(0, 0, 0, 0.55); pointer-events: none; animation: duyur 2.4s ease-out forwards; }
  .duyuru b { padding: 3px 13px; border-radius: 999px; color: #1b1608; background: var(--gold-glow); }
  .duyuru.bana b { color: #fff; background: #b8433c; }

  .tablo-kart { position: absolute; inset: 0; margin: auto; z-index: 8; width: fit-content; height: fit-content; min-width: 360px; max-width: 96%; max-height: 96%; display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 16px 24px 18px; border-radius: 20px; background: rgba(32, 13, 18, 0.985); border: 1px solid rgba(227, 194, 112, 0.55); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.6); animation: belir 0.35s ease-out; }
  .tac { font-size: 28px; line-height: 1; }
  .buyuk { font: 800 21px var(--f-display); color: var(--gold-glow); text-align: center; }
  .kazanc { font-weight: 800; color: #8fe0b4; font-size: 17px; }
  .tablo-kay { max-width: 100%; min-height: 0; overflow: auto; margin: 6px 0; }
  table { border-collapse: collapse; font-size: 14px; color: #f6f1e4; }
  th { padding: 4px 12px; font-size: 12px; font-weight: 600; color: rgba(255, 255, 255, 0.6); text-align: right; white-space: nowrap; }
  td { padding: 7px 12px; text-align: right; font-variant-numeric: tabular-nums; border-top: 1px solid rgba(255, 255, 255, 0.09); }
  td:first-child { text-align: left; font-weight: 700; white-space: nowrap; }
  .top { font: 800 16px var(--f-display); }
  .onde .top { color: var(--gold-glow); }
  .benim { background: rgba(227, 194, 112, 0.1); }
  .sonraki { font-size: 13px; color: rgba(255, 255, 255, 0.78); }

  .durum { display: flex; align-items: center; justify-content: center; gap: 10px; margin: 0; min-height: 24px; font-size: 14px; color: rgba(255, 255, 255, 0.78); }
  .sende { padding: 3px 13px; border-radius: 999px; color: #1b1608; background: var(--gold-glow); }
  .olaylar { display: flex; flex-direction: column; gap: 2px; font-size: 13px; color: var(--muted); }

  @keyframes cagir { 50% { box-shadow: 0 0 0 3px rgba(240, 216, 120, 0.75), 0 0 24px rgba(240, 216, 120, 0.6); } }
  @keyframes belir { from { opacity: 0; transform: scale(0.96); } }
  @keyframes patla { from { opacity: 0; transform: scale(0.3); } }
  @keyframes sars { 20%, 60% { transform: translateX(-6px); } 40%, 80% { transform: translateX(6px); } }
  @keyframes duyur { 0% { opacity: 0; transform: scale(0.8); } 14%, 84% { opacity: 1; transform: none; } 100% { opacity: 0; } }
  @media (max-width: 1000px), (max-height: 660px) { .hediye-yer { --boy: 46px; } }
  @media (max-width: 1240px) { .genis { display: none; } }
  @media (max-width: 1000px) { .masa { grid-template-columns: 172px minmax(0, 1fr) 172px; padding: 10px; } .kisi { min-width: 0; max-width: 172px; } .oyuncu.alt { gap: 14px; } .orta { gap: 16px; } .elim { gap: 7px; } }
  @media (max-height: 700px) { .masa { height: clamp(400px, calc(100vh - 150px), 860px); gap: 4px; } .oyuncu.sol, .oyuncu.sag { gap: 8px; } }
</style>
