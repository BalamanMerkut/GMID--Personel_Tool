<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikâne Emlak: oyuna girince doğrudan tahta açılır. 28 kare parşömen kart (8×8 çerçeve), ortada lacivert keçede
  // büyük tapu / Kâhya kartı, zarlar ve hamle düğmeleri; sağda oyuncular ve mülkleri. Piyonlar kare kare yürür.
  // Kurallar sunucuda.
  import Bilgi from "../Bilgi.svelte";
  import { onMount, untrack } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import EmlakResim from "./EmlakResim.svelte";
  import Cagir from "./Cagir.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import EmlakTakas, { type Takas } from "./EmlakTakas.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import kahyaResmi from "../../../../assets/marka/gmid-bot-kahya.svg";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Kare = { ad: string; tur: string; fiyat: number; grup: number; sahip: number | null; seviye: number; kira: number; kiralar: number[]; insa: number };
  type Oyuncu = { koltuk: Kol; para: number; konum: number; mahzen: number; anahtar: boolean; iflas: boolean; oyunda: boolean; servet: number; mulk: number };
  type Oda = {
    asama: "bekliyor" | "oyun" | "bitti"; faz: "zar" | "karar" | "son"; giris: number; tur_no: number; tur_siniri: number; sira: number;
    zar: [number, number]; hamle_no: number; kalan: number; ben: number | null; tahta: Kare[]; oyuncular: Oyuncu[];
    kumbara: number; kart: string | null; kazanan: number | null; olaylar: string[]; insa_edilebilir: number[]; satilabilir: number[];
    bot_var: boolean; bos_var: boolean;
    /** Takas (sunucu 0.73.13 ve sonrası). */
    teklif?: Takas | null; takas_no?: number; takas_olur?: number[]; teklif_hakki?: number;
  };

  const GIRISLER = [0, 100, 250, 500, 1000];
  const TURLAR = [15, 25, 40];
  const RENK = ["#e05d5d", "#4f9de0", "#5cc08a", "#e3a13a", "#b07ce0", "#d9d4c7"];
  const GRUP: Record<number, [string, string]> = {
    1: ["#a89f91", "Taş Konaklar"], 2: ["#8e7cc3", "Lavanta"], 3: ["#7d8b3a", "Zeytinlik"], 4: ["#b8673a", "Bakırcılar"],
    5: ["#2a9d8f", "Turkuaz Kıyı"], 6: ["#8e2a3b", "Bağ Evleri"], 7: ["#34508f", "Boğaz"], 8: ["#d4a73a", "Altın Tepe"], 9: ["#6b5a45", "Kervansaray"],
  };
  const PIP: Record<number, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let giris = $state(0);
  let turSiniri = $state(25);
  const m = new OdaMasasi<Oda>("emlak", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris, tur: turSiniri }) });
  const oda = $derived(m.oda);
  const sahip = $derived(m.sahip);
  const mesgul = $derived(m.mesgul);
  /** Son gelinen kare: tapusu ortada açık durur ki kim nereye geldi, ne ödedi görülsün. */
  let sonGelen = $state<{ kare: number; kim: number } | null>(null);
  /** Kâhya kartı: bilgisayar hemen devam etse de okunacak kadar ekranda kalır. */
  let kahyaYazi = $state<string | null>(null);
  let kahyaZaman: ReturnType<typeof setTimeout> | undefined;
  let secKare = $state<number | null>(null);
  /** Hazırladığım takas (henüz teklif edilmedi). */
  let takas = $state<Takas | null>(null);
  // Piyonların ekrandaki yeri (kare kare yürütülür) ve zar sallanması.
  let gorsel = $state<number[]>([0, 0, 0, 0, 0, 0]);
  let zarGorsel = $state<[number, number]>([1, 1]);
  let salla = $state(false);
  let yuruyor = $state(false);
  let sonHamle = -1;
  let oncekiKonum: number[] = [];

  const ben = $derived(oda?.ben ?? null);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  const benimO = $derived(ben !== null && oda ? oda.oyuncular[ben] : null);
  const durduguKare = $derived(oda ? oda.tahta[oda.oyuncular[oda.sira].konum] : null);
  /** Karar beklenen mülk (zar ve yürüyüş bitince) her şeyin önündedir; sonra seçilen kare, sonra son gelinen. */
  const kararKare = $derived(oda?.asama === "oyun" && oda.faz === "karar" && !salla && !yuruyor ? oda.oyuncular[oda.sira].konum : null);
  const tapuNo = $derived(secKare ?? kararKare ?? (oda?.asama === "oyun" && !salla ? (sonGelen?.kare ?? null) : null));
  const tapu = $derived(oda && tapuNo !== null ? oda.tahta[tapuNo] : null);
  const kimGeldi = $derived(secKare === null && sonGelen && oda && sonGelen.kare === tapuNo ? oda.oyuncular[sonGelen.kim].koltuk : null);
  const mulkleri = (kim: number) => (oda?.tahta ?? []).map((k, i) => ({ ...k, i })).filter((k) => k.sahip === kim).sort((a, b) => a.grup - b.grup);

  function yer(i: number) {
    if (i <= 7) return { r: 7, c: 7 - i };
    if (i <= 14) return { r: 14 - i, c: 0 };
    if (i <= 21) return { r: 0, c: i - 14 };
    return { r: i - 21, c: 7 };
  }
  // Karenin ortası (tahtada; köşe sütunları 1.35 kat geniş, aralık 3px, kenar 8px).
  const GEN = [1.35, 1, 1, 1, 1, 1, 1, 1.35];
  function orta(n: number) {
    const once = GEN.slice(0, n).reduce((a, b) => a + b, 0);
    return `calc(8px + ${((once + GEN[n] / 2) / 8.7).toFixed(4)} * (100% - 37px) + ${n * 3}px)`;
  }
  const koseMi = (i: number) => i % 7 === 0;
  /** Grubun ikinci mülkü (resmi aynı yerin akşamı). */
  const ikinci = (i: number) => {
    const g = oda?.tahta[i].grup;
    return !!g && !!oda && oda.tahta.findIndex((k) => k.grup === g) < i;
  };

  let yuruZaman: ReturnType<typeof setInterval> | null = null;
  function piyonlariYurut(o: Oda) {
    const hedef = o.oyuncular.map((x) => x.konum);
    if (yuruZaman) clearInterval(yuruZaman);
    // Uzak (geri gitme, Mahzen) sıçramalar anında; ileri 12 kareye kadar adım adım.
    gorsel = gorsel.map((g, i) => {
      const fark = (hedef[i] - g + 28) % 28;
      return fark > 12 ? hedef[i] : g;
    });
    const kim = gorsel.findIndex((g, i) => g !== hedef[i] || o.oyuncular[i].konum !== oncekiKonum[i]);
    oncekiKonum = hedef;
    yuruyor = true;
    yuruZaman = setInterval(() => {
      let bitti = true;
      gorsel = gorsel.map((g, i) => {
        if (g === hedef[i]) return g;
        bitti = false;
        return (g + 1) % 28;
      });
      if (bitti && yuruZaman) {
        clearInterval(yuruZaman);
        yuruZaman = null;
        yuruyor = false;
        if (kim >= 0) sonGelen = { kare: hedef[kim], kim };
      }
    }, 150);
  }

  function geldi(y: Oda, o: Oda | null) {
    if (!o) {
      gorsel = oncekiKonum = y.oyuncular.map((x) => x.konum);
      zarGorsel = y.zar[0] ? y.zar : [1, 1];
      sonHamle = y.hamle_no;
      sonGelen = secKare = kahyaYazi = null;
      return;
    }
    if (y.asama === "oyun" && y.ben !== null && y.sira === y.ben && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 200);
    if (y.asama === "bitti" && o.asama === "oyun" && y.ben !== null) ses(y.kazanan === y.ben ? "buyuk" : "kaybet", 200);
    if (y.teklif && !o.teklif && y.teklif.kime === y.ben) ses("sira");
    if ((y.takas_no ?? 0) > (o.takas_no ?? 0)) ses("fis");
    if (y.kart && (y.kart !== o.kart || y.hamle_no !== o.hamle_no)) {
      kahyaYazi = y.kart;
      clearTimeout(kahyaZaman);
      kahyaZaman = setTimeout(() => (kahyaYazi = null), 5500);
    }
    // Yeni zar: önce atan sonra gelinen kare görünsün diye açık tapu kapanır.
    if (y.hamle_no !== sonHamle) {
      sonHamle = y.hamle_no;
      secKare = null;
      salla = true;
      ses("zar");
      let n = 0;
      const t = setInterval(() => {
        zarGorsel = [1 + Math.floor(Math.random() * 6), 1 + Math.floor(Math.random() * 6)];
        if (++n >= 7) {
          clearInterval(t);
          zarGorsel = y.zar;
          salla = false;
          if (oda) piyonlariYurut(oda);
        }
      }, 70);
    } else if (!yuruZaman && !salla && y.oyuncular.some((x, i) => x.konum !== gorsel[i])) piyonlariYurut(y);
  }

  const hamle = m.hamle;
  /** Takası açar; `al` verilirse o mülk istenenlerde hazır gelir. */
  function takasAc(al: number | null = null) {
    if (!oda || ben === null) return;
    const kime = al !== null ? oda.tahta[al].sahip : oda.oyuncular.findIndex((x, i) => i !== ben && x.oyunda && !x.iflas && x.mulk > 0);
    if (kime === null || kime < 0 || kime === ben) return;
    takas = { kimden: ben, kime, ver: [], al: al !== null && oda.takas_olur?.includes(al) ? [al] : [], para: 0 };
    secKare = null;
    // Hazırlarken süre bitmesin (sırada bir kez ek süre).
    void hamle("takas_dusun");
  }
  async function teklifEt() {
    if (!takas) return;
    const { kime, ver, al, para } = takas;
    if (await hamle("teklif", { kime, ver, al, para })) takas = null;
  }
  /** Tahtadaki kareye tıklama: takas açıkken mülkü ekler/çıkarır, değilse tapusunu gösterir. */
  function kareTikla(i: number) {
    if (!takas || !oda) return void (secKare = secKare === i ? null : i);
    if (!oda.takas_olur?.includes(i)) return;
    const s = oda.tahta[i].sahip;
    const degis = (l: number[]) => (l.includes(i) ? l.filter((x) => x !== i) : [...l, i]);
    if (s === takas.kimden) takas = { ...takas, ver: degis(takas.ver) };
    else if (s !== null) takas = { ...takas, kime: s, al: s === takas.kime ? degis(takas.al) : [i], para: s === takas.kime ? takas.para : 0 };
  }
  // Sıra geçtiyse hazırlanan takas kapanır.
  $effect(() => {
    if (takas && !siram) takas = null;
  });
  const takasVar = $derived(!!oda && oda.asama === "oyun" && (oda.teklif_hakki ?? 0) > 0 && oda.faz !== "karar" && oda.oyuncular.some((x, i) => i !== ben && x.oyunda && !x.iflas && x.mulk > 0));
  /** Tapusuna bakılan mülk başkasınınsa takasta o istenir. */
  const istenen = $derived(secKare !== null && oda && oda.tahta[secKare].sahip !== null && oda.tahta[secKare].sahip !== ben && oda.takas_olur?.includes(secKare) ? secKare : null);
  function kalk() {
    if (oda?.asama === "oyun" && benimO && !benimO.iflas && !confirm("Oyun sürüyor: kalkarsan yerine bilgisayar oynar, girişin geri gelmez. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  onMount(() => {
    const dur = m.baslat();
    return () => {
      dur();
      clearTimeout(kahyaZaman);
      if (yuruZaman) clearInterval(yuruZaman);
    };
  });
</script>

{#snippet zarYuzu(n: number)}
  <span class="zar" class:salla>{#each Array(9) as _, i (i)}<i class:var={PIP[n]?.includes(i)}></i>{/each}</span>
{/snippet}

{#snippet evler(seviye: number)}
  {#if seviye === 4}<svg viewBox="0 0 20 16" class="konak"><path d="M1 16V7L4 3l3 4V6h6v1l3-4 3 4v9z" fill="#c2323f" stroke="#fff" stroke-width="0.8" /><path d="M8 16v-4h4v4z" fill="#ffe07a" /></svg>
  {:else}{#each Array(seviye) as _, i (i)}<svg viewBox="0 0 12 12" class="kosk"><path d="M1 12V6l5-5 5 5v6z" fill="#2f8f57" stroke="#fff" stroke-width="0.8" /></svg>{/each}{/if}
{/snippet}

{#snippet yuz(k: NonNullable<Kol>, i: number, boy: number)}
  {#if k.bot}<b class="harf" style:font-size="{boy * 0.55}px">{k.ad[0]}</b>{:else}<Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} {boy} nokta={false} />{/if}
{/snippet}

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Masaya giriş<Bilgi>Kazanan bütün girişleri alır. Vergiler Şömine Başı'ndaki kumbarada birikir; oraya gelen hepsini alır.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayi(g)}</button>{/each}</div>
    {#if giris > altin}<AltinAz gerek={giris} {altin} />{/if}
  </div>
  <div class="ayar">
    <span class="ayar-ad">Oyun uzunluğu<Bilgi>Tur sınırı dolunca en zengin kazanır.</Bilgi></span>
    <div class="secenekler uc">{#each TURLAR as t (t)}<button aria-pressed={turSiniri === t} onclick={() => (turSiniri = t)}>{t} tur<small>{t === 15 ? "kısa" : t === 40 ? "uzun" : "orta"}</small></button>{/each}</div>
  </div>
{/snippet}

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else if !oda}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{:else}
  {@const o = oda}
  <div class="ust">
    <span class="sub">{m.onizleme ? "Malikâne Emlak · 2-6 kişi" : `${o.giris ? `Giriş ${sayi(o.giris)} altın` : "Altınsız masa"} · ${o.asama === "oyun" ? `${o.tur_no}/${o.tur_siniri}. tur` : `${o.tur_siniri} tur`}`}</span>
    <NasilOynanir oyun="emlak" />
    <div class="acts">
      {#if sahip && ben !== null && o.asama !== "oyun"}
        <button class="btn ghost sm" disabled={mesgul || !o.bos_var} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !o.bot_var} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
      {/if}
      {#if ben !== null}
        {#if m.odaId !== null && o.asama !== "oyun" && o.bos_var}<Cagir oyun="emlak" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        {#if m.odaId !== null}<Hediyeler oyun="emlak" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk)} bind:altin />{/if}
        {#if m.odaId !== null}<Tepkiler oyun="emlak" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <div class="duzen">
    <section class="tahta">
      {#each o.tahta as k, i (i)}
        {@const p = yer(i)}
        {@const g = GRUP[k.grup]}
        <button
          class="kare {k.tur}"
          class:kose={koseMi(i)}
          class:yandan={!koseMi(i) && (p.c === 0 || p.c === 7)}
          class:sahipli={k.sahip !== null}
          class:secili={tapuNo === i}
          class:insa={siram && o.insa_edilebilir.includes(i)}
          class:burada={o.asama === "oyun" && o.oyuncular[o.sira].konum === i}
          style:grid-row={p.r + 1}
          style:grid-column={p.c + 1}
          style:--g={g?.[0] ?? "transparent"}
          style:--sahip={k.sahip !== null ? RENK[k.sahip] : "transparent"}
          class:takasta={takas ? takas.ver.includes(i) || takas.al.includes(i) : (o.teklif?.ver.includes(i) || o.teklif?.al.includes(i))}
          onclick={() => kareTikla(i)}
          title={k.sahip !== null ? `${k.ad} · ${o.oyuncular[k.sahip].koltuk?.ad}` : k.ad}
        >
          <span class="resim"><EmlakResim tur={k.tur} grup={k.grup} aksam={ikinci(i)} />{#if k.seviye > 0}<span class="koskler">{@render evler(k.seviye)}</span>{/if}</span>
          <span class="yazi">
            <span class="kad">{k.ad}</span>
            {#if k.tur === "mulk" || k.tur === "kervansaray"}
              {#if k.sahip === null}<span class="fiyat">{sayi(k.fiyat)}</span>{:else}<span class="fiyat kira">Kira {sayi(k.kira)}</span>{/if}
            {:else if k.tur === "vergi"}<span class="fiyat eksi">−{k.fiyat}</span>
            {:else if k.tur === "somine"}<span class="fiyat arti">Kumbara {sayi(o.kumbara)}</span>
            {:else if k.tur === "kapi"}<span class="fiyat arti">Geçen +200</span>
            {:else if k.tur === "muhafiz"}<span class="fiyat eksi">Mahzen'e</span>{/if}
          </span>
        </button>
      {/each}

      {#each o.oyuncular as x, i (i)}
        {#if x.oyunda && !x.iflas && x.koltuk}
          {@const p = yer(gorsel[i])}
          {@const ayni = o.oyuncular.filter((y, j) => y.oyunda && !y.iflas && j !== i && gorsel[j] === gorsel[i]).length + 1}
          {@const no = o.oyuncular.filter((y, j) => j < i && y.oyunda && !y.iflas && gorsel[j] === gorsel[i]).length}
          <span
            class="piyon"
            class:sirada={o.asama === "oyun" && o.sira === i}
            style:left="calc({orta(p.c)} - {!koseMi(gorsel[i]) && p.c % 7 === 0 ? 0.38 : 0} * (100% - 37px) / 8.7 + {(no - (ayni - 1) / 2) * (ayni > 3 ? 13 : 22)}px)"
            style:top="calc({orta(p.r)} - {koseMi(gorsel[i]) ? 0.12 : p.c % 7 === 0 ? 0 : 0.2} * (100% - 37px) / 8.7)"
            style:--renk={RENK[i]}
            title={x.koltuk.ad}>{@render yuz(x.koltuk, i, 26)}</span>
        {/if}
      {/each}

      {#if o.teklif}
        <EmlakTakas t={o.teklif} kur={false} tahta={o.tahta} oyuncular={o.oyuncular} olur={o.takas_olur ?? []} {ben} renk={RENK} grup={GRUP} kalan={Math.ceil(kalan / 1000)} {mesgul} teklifEt={() => {}} vazgec={() => void hamle("geri_cek")} yanit={(k) => void hamle(k ? "kabul" : "reddet")} />
      {:else if takas}
        <EmlakTakas bind:t={takas} kur tahta={o.tahta} oyuncular={o.oyuncular} olur={o.takas_olur ?? []} {ben} renk={RENK} grup={GRUP} kalan={Math.ceil(kalan / 1000)} {mesgul} hak={o.teklif_hakki} {teklifEt} vazgec={() => (takas = null)} yanit={() => {}} />
      {/if}

      <div class="orta" class:kartli={o.asama === "oyun"} class:arkada={!!o.teklif || !!takas}>
        {#if o.asama === "oyun"}
          <div class="kart-yeri">
            {#if kahyaYazi && secKare === null}
              {#key kahyaYazi}
                <article class="kahya-kart">
                  <img src={kahyaResmi} alt="" />
                  <span>Kâhya</span>
                  <p>{kahyaYazi}</p>
                </article>
              {/key}
            {:else if tapu && tapuNo !== null}
              {#key tapuNo}{@render tapuKarti(o, tapu, tapuNo)}{/key}
            {:else}
              <div class="arma"><OyunSimge ad="emlak" boy={64} /><b class="baslik">Malikâne Emlak</b><span class="sub">Kareye tıkla, tapusunu gör</span></div>
            {/if}
          </div>
        {/if}

        <div class="hamle">
          {#if o.asama !== "oyun"}<div class="arma"><OyunSimge ad="emlak" boy={56} /><b class="baslik">Malikâne Emlak</b></div>{/if}
          {#if o.asama === "oyun"}<div class="zarlar">{@render zarYuzu(zarGorsel[0])}{@render zarYuzu(zarGorsel[1])}</div>{/if}

          {#if o.asama === "bekliyor"}
            <div class="eylem">
                <div class="koltuklar">
                  {#each o.oyuncular as x, i (i)}<button class="yer-k" class:dolu={x.koltuk} disabled={!!x.koltuk || ben !== null || mesgul} onclick={() => m.otur(i)} style:--renk={RENK[i]} title={x.koltuk?.ad ?? (ben === null ? "Bu koltuğa otur" : "Boş koltuk")}>{#if x.koltuk}{@render yuz(x.koltuk, i, 38)}{:else}<Icon name="plus" size={14} />{/if}</button>{/each}
                </div>
                {#if ben === null}<span class="sub">Semtleri topla, köşk dik, kirayı topla. Boş bir koltuğa bas ya da açık bir masa seç.</span>
                {:else if sahip}
                  <span class="sub">En az 2 oyuncu gerekir; boş yerlere bilgisayar ekleyebilirsin.</span>
                  <div class="acts">
                    {#if o.bos_var}<button class="btn ghost" disabled={mesgul} onclick={() => hamle("bot_ekle")}><Icon name="plus" size={15} />Bilgisayar ekle</button>{/if}
                    <button class="btn buyuk" disabled={mesgul || o.oyuncular.filter((x) => x.koltuk).length < 2} onclick={() => hamle("basla")}><Icon name="play" size={16} />Oyunu başlat</button>
                  </div>
                {:else}<span class="sub">Masayı açan kişinin başlatması bekleniyor</span>{/if}
            </div>
          {:else if o.asama === "bitti"}
            <div class="eylem bitis">
              <span class="tac">👑</span>
              <b>{o.kazanan !== null ? o.oyuncular[o.kazanan].koltuk?.ad : "—"} kazandı</b>
              {#if o.kazanan !== null && o.giris}<span class="kazanc">+{sayi(o.giris * o.oyuncular.filter((x) => x.oyunda).length)} altın</span>{/if}
              {#if sahip}<button class="btn" disabled={mesgul} onclick={() => hamle("basla")}><Icon name="replay" size={14} />Yeni oyun</button>{/if}
            </div>
          {:else if siram}
            <div class="eylem">
              <span class="sende">Sıra sende<i>{Math.ceil(kalan / 1000)} sn</i></span>
              {#if o.faz === "zar"}
                {#if benimO && benimO.mahzen > 0}
                  <span class="sub">Mahzen'desin ({benimO.mahzen}. deneme): çift at, kefalet öde ya da anahtarı kullan.</span>
                  <div class="acts">
                    <button class="btn ghost" disabled={mesgul || benimO.para < 50} onclick={() => hamle("kefalet")}>Kefalet (50)</button>
                    {#if benimO.anahtar}<button class="btn ghost" disabled={mesgul} onclick={() => hamle("anahtar")}>🗝️ Anahtar</button>{/if}
                  </div>
                {/if}
                <button class="btn buyuk" disabled={mesgul || salla || yuruyor} onclick={() => hamle("zar")}>🎲 Zar at</button>
                {#if takasVar && istenen !== null}<button class="btn ghost" disabled={mesgul} onclick={() => takasAc(istenen)}>🤝 Bunun için takas</button>{/if}
              {:else if salla || yuruyor}
                <span class="sub">Piyonun yürüyor…</span>
              {:else if o.faz === "karar" && durduguKare}
                <span class="soru"><b>{durduguKare.ad}</b> boşta, alınsın mı?</span>
                <button class="btn buyuk" disabled={mesgul || (benimO?.para ?? 0) < durduguKare.fiyat} onclick={() => hamle("al")}><Icon name="check" size={16} />Satın al · {sayi(durduguKare.fiyat)}</button>
                <button class="btn ghost" disabled={mesgul} onclick={() => hamle("gec")}>Geç</button>
              {:else}
                <span class="sub">{o.insa_edilebilir.length ? "Grubunu tamamladın: köşk dikmek için parlayan kareye tıkla." : "İstersen mülklerine bak, sonra sırayı bitir."}</span>
                <button class="btn buyuk" disabled={mesgul} onclick={() => hamle("bitir")}><Icon name="next" size={16} />Sırayı bitir</button>
                {#if takasVar}<button class="btn ghost" disabled={mesgul} onclick={() => takasAc(istenen)}>🤝 {istenen !== null ? "Bunun için takas" : "Takas teklif et"}</button>{/if}
              {/if}
            </div>
          {:else}
            <div class="eylem">
              <span class="sirada-k" style:--renk={RENK[o.sira]}>{#if o.oyuncular[o.sira].koltuk}{@render yuz(o.oyuncular[o.sira].koltuk!, o.sira, 34)}{/if}<b>{o.oyuncular[o.sira].koltuk?.ad}</b></span>
              <span class="sub">{o.faz === "karar" && durduguKare && !yuruyor && !salla ? `${durduguKare.ad} için düşünüyor` : "oynuyor"}</span>
            </div>
          {/if}
          {#if o.asama === "oyun" && o.olaylar.length}<div class="olay-son">{#each o.olaylar.slice(0, 3) as y, i (y + i)}<span>{y}</span>{/each}</div>{/if}
        </div>
      </div>
    </section>

    <aside class="yan">
      {#if !m.oturuyor || m.listeAcik}
    <MasaYani simge="emlak" kece="lacivert" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("emlak", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} />
  {/if}
      {#if ben !== null || o.asama !== "bekliyor"}
      <section class="panel oyuncular">
        {#each o.oyuncular as x, i (i)}
          {#if x.koltuk && (x.oyunda || o.asama !== "oyun")}
            <div class="oyuncu" data-koltuk={x.koltuk.kullanici ?? undefined} class:sirada={o.asama === "oyun" && o.sira === i} class:iflas={x.iflas} style:--renk={RENK[i]}>
              <div class="o-ust">
                <span class="o-yuz">{@render yuz(x.koltuk, i, 34)}</span>
                <div class="o-tx">
                  <b>{x.koltuk.ad}{x.koltuk.ben ? " (sen)" : ""}</b>
                  <span>{#if x.iflas}İflas etti{:else if o.asama === "bekliyor"}Hazır{:else}{x.mahzen ? "Mahzen'de · " : ""}{x.anahtar ? "🗝️ · " : ""}servet {sayi(x.servet)}{/if}</span>
                </div>
                <MasaHediye kisi={x.koltuk.kullanici} boy={38} />
                {#if o.asama !== "bekliyor" && !x.iflas}<b class="para" title="Eldeki para (akçe)">{sayi(x.para)}</b>{/if}
              </div>
              {#if x.mulk}<div class="mulkler">{#each mulkleri(i) as k (k.i)}<button style:--g={GRUP[k.grup]?.[0]} class:secili={tapuNo === k.i} onclick={() => (secKare = k.i)} title="{k.ad} · kira {sayi(k.kira)}" aria-label={k.ad}>{#if k.seviye}{k.seviye === 4 ? "★" : k.seviye}{/if}</button>{/each}</div>{/if}
              {#if o.asama === "oyun" && o.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / (x.koltuk.bot ? 1300 : 30000)) * 100)}%"></span>{/if}
            </div>
          {:else if o.asama === "bekliyor"}
            <button class="oyuncu bos-k" disabled={mesgul || ben !== null} onclick={() => m.otur(i)}><Icon name="plus" size={15} />Boş koltuk</button>
          {/if}
        {/each}
      </section>
      {/if}
      {#if o.olaylar.length > 3}
        <section class="panel olaylar">{#each o.olaylar.slice(3) as y, i (i)}<span>{y}</span>{/each}</section>
      {/if}
    </aside>
  </div>
{/if}

{#snippet tapuKarti(o: Oda, t: Kare, no: number)}
  {@const g = GRUP[t.grup]}
  {@const mal = t.tur === "mulk" || t.tur === "kervansaray"}
  <!-- Satış yalnız kareyi bilerek açana gösterilir; gelinen kartta yanlışlıkla basılmasın. -->
  {@const satilir = secKare === no && o.satilabilir.includes(no)}
  <article class="tapu" class:simgeli={!mal} style:--g={g?.[0] ?? "#7a5a24"}>
    <header><small>{g?.[1] ?? "Tahta karesi"}</small><b>{t.ad}</b></header>
    <div class="manzara"><EmlakResim tur={t.tur} grup={t.grup} aksam={ikinci(no)} />
      {#if t.sahip !== null}<span class="kurdele" style:--renk={RENK[t.sahip]}>{o.oyuncular[t.sahip].koltuk?.ad}</span>
      {:else if mal}<span class="kurdele satilik">Satılık</span>{/if}
      {#if t.seviye > 0}<span class="koskler">{@render evler(t.seviye)}</span>{/if}
    </div>
    {#if kimGeldi}<div class="geldi">{kimGeldi.ben ? "Buradasın" : `${kimGeldi.ad} buraya geldi`}</div>{/if}
    <div class="satirlar">
      {#if t.tur === "mulk"}
        {#each ["Kira", "Grup tamsa", "1 köşk", "2 köşk", "3 köşk", "Konak"] as ad, j (j)}
          {@const deger = j === 0 ? t.kiralar[0] : j === 1 ? t.kiralar[0] * 2 : t.kiralar[j - 1]}
          <div class="satir" class:aktif={t.sahip !== null && t.kira === deger}><span>{ad}</span><b>{sayi(deger)}</b></div>
        {/each}
      {:else if t.tur === "kervansaray"}
        <div class="satir" class:aktif={t.sahip !== null && t.kira === 40}><span>Bir kervansaray</span><b>40</b></div>
        <div class="satir" class:aktif={t.sahip !== null && t.kira === 100}><span>İkisi de aynı kişide</span><b>100</b></div>
      {:else}
        <p>{t.tur === "kahya" ? "Kâhya kartı çekilir: ödül, ceza ya da yolculuk." : t.tur === "vergi" ? `${t.fiyat} akçe ödenir; para Şömine Başı'ndaki kumbaraya gider.` : t.tur === "somine" ? `Gelen kumbarayı alır (şu an ${sayi(o.kumbara)}).` : t.tur === "muhafiz" ? "Muhafız seni Mahzen'e gönderir." : t.tur === "mahzen" ? "Mahzen: çift atarak, 50 kefaletle ya da anahtarla çıkılır." : "Buradan her geçişte 200 akçe."}</p>
      {/if}
    </div>
    {#if mal}<footer><span>Fiyat <b>{sayi(t.fiyat)}</b></span>{#if t.insa}<span>Köşk <b>{sayi(t.insa)}</b></span>{/if}</footer>{/if}
    {#if siram && (o.insa_edilebilir.includes(no) || satilir)}
      <div class="tapu-acts">
        {#if o.insa_edilebilir.includes(no)}<button class="btn sm" disabled={mesgul} onclick={() => hamle("insa", { kare: no })}>Köşk dik ({sayi(t.insa)})</button>{/if}
        {#if satilir}<button class="btn sm sat" disabled={mesgul} onclick={() => hamle("sat", { kare: no })}>{t.seviye > 0 ? `Köşk sat (+${sayi(Math.floor(t.insa / 2))})` : `Bankaya sat (+${sayi(Math.floor(t.fiyat / 2))})`}</button>{/if}
      </div>
    {/if}
    {#if secKare !== null}<button class="kapat" onclick={() => (secKare = null)} aria-label="Tapuyu kapat"><Icon name="x" size={16} /></button>{/if}
  </article>
{/snippet}

<style>
  .yukleniyor { align-self: center; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .duzen { --boy: clamp(560px, calc(100vh - 92px), 1040px); display: grid; justify-content: center; grid-template-columns: minmax(0, calc(var(--boy) * 1.42)) minmax(250px, 320px); gap: 16px; align-items: start; }

  /* Ahşap çerçeveli tahta; kareler parşömen kart. */
  .tahta {
    position: relative; display: grid; grid-template-columns: minmax(0, 1.35fr) repeat(6, minmax(0, 1fr)) minmax(0, 1.35fr); grid-template-rows: minmax(0, 1.35fr) repeat(6, minmax(0, 1fr)) minmax(0, 1.35fr);
    gap: 3px; height: var(--boy); padding: 8px; border-radius: 20px; width: 100%;
    background: linear-gradient(135deg, #7a4f28, #4a2c12 55%, #6b4422); box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.55), inset 0 0 0 6px rgba(40, 20, 6, 0.45), 0 20px 44px rgba(0, 0, 0, 0.6);
  }
  .kare {
    container-type: size; position: relative; display: flex; flex-direction: column; padding: 0; min-width: 0; overflow: hidden; border: none; border-radius: 6px; cursor: pointer; color: #2b2214;
    background: linear-gradient(180deg, #fbf3dd, #ecdfbd); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.5); transition: transform 0.14s, box-shadow 0.15s;
  }
  .kare:hover { transform: scale(1.06); z-index: 5; box-shadow: 0 8px 20px rgba(0, 0, 0, 0.55); }
  .kare.secili { z-index: 4; box-shadow: 0 0 0 3px var(--gold-glow), 0 0 22px rgba(240, 216, 120, 0.7); }
  .orta.arkada > * { opacity: 0.2; }
  .kare.takasta { z-index: 4; box-shadow: 0 0 0 3px #7fd6a4, 0 0 18px rgba(127, 214, 164, 0.65); }
  .kare.insa { z-index: 3; animation: insa 1s ease-in-out infinite alternate; }
  .kare.burada::after { content: ""; position: absolute; inset: 0; border-radius: 6px; box-shadow: inset 0 0 0 3px #fff; animation: nabiz 1.1s ease-in-out infinite alternate; pointer-events: none; }
  .resim { position: relative; flex: 1 1 0; min-height: 0; overflow: hidden; }
  .mulk .resim, .kervansaray .resim { border-top: clamp(5px, 9cqh, 10px) solid var(--g); }
  .kare:not(.mulk, .kervansaray) .resim { padding: 5cqh 0 0; }
  .yazi { flex: none; display: flex; flex-direction: column; align-items: center; gap: 1px; padding: 3px 3px 5px; }
  /* Yan kenarlardaki kareler basık: resim solda, yazı yanında. */
  .yandan { flex-direction: row; align-items: stretch; }
  .yandan .resim { flex: 0 0 41%; }
  .yandan.mulk .resim, .yandan.kervansaray .resim { border-top: 0; border-left: clamp(5px, 4.5cqw, 9px) solid var(--g); }
  .yandan .yazi { flex: 1 1 0; min-width: 0; justify-content: center; padding: 3px 2px; }
  .yandan .kad { font-size: clamp(10px, min(8.3cqw, 21cqh), 17px); }
  .kad { font-size: clamp(10px, min(14.5cqw, 19cqh), 16px); font-weight: 800; line-height: 1.08; text-align: center; letter-spacing: -0.01em; }
  .kose .kad { font-size: clamp(11px, 12cqw, 18px); }
  .fiyat { font-size: clamp(10px, min(13cqw, 17cqh), 14px); font-weight: 700; line-height: 1.15; color: #6b552c; }
  .fiyat.kira { padding: 0 7px; border-radius: 999px; color: #fff; background: rgba(43, 34, 20, 0.78); }
  .fiyat.arti { color: #1f7a45; }
  .fiyat.eksi { color: #a8281f; }
  .kose { background: radial-gradient(circle at 50% 35%, #fff7e0, #e8d6a6); }
  /* Sahibi olan mülkün çerçevesi sahibinin renginde. */
  .sahipli { background: linear-gradient(180deg, #fbf3dd, color-mix(in srgb, var(--sahip) 34%, #ecdfbd)); }
  .sahipli::before { content: ""; position: absolute; inset: 0; z-index: 1; border: 3px solid var(--sahip); border-radius: 6px; pointer-events: none; }
  .koskler { position: absolute; left: 0; right: 0; bottom: 2px; display: flex; justify-content: center; gap: 2px; filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6)); }
  .kosk { width: 15px; height: 15px; }
  .konak { width: 28px; height: 22px; }

  .piyon {
    position: absolute; z-index: 6; width: 32px; height: 32px; margin: -16px 0 0 -16px; border-radius: 50%; display: grid; place-items: center; pointer-events: none;
    background: var(--renk); box-shadow: 0 0 0 2px #fff, 0 3px 0 2px color-mix(in srgb, var(--renk) 55%, #000), 0 9px 12px rgba(0, 0, 0, 0.55); transition: left 0.14s ease-out, top 0.14s ease-out;
  }
  .harf { color: #14161a; font-family: var(--f-display); line-height: 1; }
  .piyon.sirada { z-index: 7; animation: zipla 0.9s ease-in-out infinite; }

  .orta {
    container-type: size; grid-row: 2 / 8; grid-column: 2 / 8; position: relative; display: grid; place-items: center; border-radius: 12px; overflow: hidden; text-align: center;
    background: radial-gradient(ellipse at 50% 35%, #2c5596, #173159 65%, #0c1c39); box-shadow: inset 0 0 60px rgba(0, 0, 0, 0.55), inset 0 0 0 2px rgba(227, 194, 112, 0.45);
  }
  .orta.kartli { grid-template-columns: minmax(0, 1fr) minmax(0, 0.92fr); }
  .kart-yeri, .hamle { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; min-width: 0; max-width: 100%; }
  .hamle { padding: 10px 16px 10px 6px; }
  .arma { display: flex; flex-direction: column; align-items: center; gap: 6px; }
  .baslik { font: 800 clamp(20px, 5.4cqw, 34px) var(--f-display); color: var(--gold-glow); text-shadow: 0 2px 10px rgba(0, 0, 0, 0.6); }
  .orta .sub { font-size: 14px; color: rgba(233, 238, 247, 0.8); }

  /* Ortadaki büyük tapu. */
  .tapu {
    position: relative; display: flex; flex-direction: column; width: min(44cqw, 74cqh, 370px); max-height: 95cqh; overflow: hidden; border-radius: 16px; color: #2b2214; text-align: left;
    background: linear-gradient(180deg, #fdf6e2, #efe2c0); box-shadow: 0 0 0 3px #fff8e4, 0 0 0 4px rgba(90, 60, 20, 0.5), 0 22px 44px rgba(0, 0, 0, 0.6); animation: cevir 0.42s cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  .tapu header { display: flex; flex-direction: column; align-items: center; padding: 1.6cqh 34px; color: #fff; background: linear-gradient(180deg, color-mix(in srgb, var(--g) 88%, #fff), var(--g)); text-shadow: 0 1px 3px rgba(0, 0, 0, 0.55); }
  .tapu header small { font-size: 12px; font-weight: 700; letter-spacing: 0.04em; }
  .tapu header b { font: 800 clamp(19px, 4.6cqw, 27px) / 1.15 var(--f-display); text-align: center; }
  .manzara { position: relative; flex: none; height: clamp(74px, 25cqh, 190px); overflow: hidden; }
  .simgeli .manzara { height: 34cqh; padding: 2cqh; }
  .manzara .kosk { width: 26px; height: 26px; }
  .manzara .konak { width: 50px; height: 40px; }
  .kurdele { position: absolute; right: 0; top: 10px; max-width: 70%; padding: 4px 12px 4px 18px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; font-weight: 800; color: #14161a; background: var(--renk); clip-path: polygon(0 0, 100% 0, 100% 100%, 0 100%, 9px 50%); }
  .kurdele.satilik { color: #fff; background: #1f7a45; }
  .geldi { padding: 3px 14px; font-size: 13px; font-weight: 700; text-align: center; color: #5a3f12; background: rgba(227, 194, 112, 0.45); }
  .satirlar { padding: 1cqh 10px; }
  .satir { display: flex; justify-content: space-between; padding: 0.35cqh 10px; border-radius: 7px; font-size: clamp(13px, 3.1cqh, 17px); }
  .satir b { font-family: var(--f-display); }
  .satir.aktif { color: #fff; background: #2b2214; }
  .satirlar p { margin: 6px 8px 10px; font-size: 16px; line-height: 1.4; text-align: center; }
  .tapu footer { display: flex; justify-content: center; gap: 18px; padding: 1.1cqh 10px; font-size: 14px; border-top: 1px dashed rgba(90, 60, 20, 0.4); }
  .tapu footer b { font: 800 17px var(--f-display); }
  .tapu-acts { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; padding: 0 12px 12px; }
  .tapu-acts .sat { color: #fff; background: #7a4a20; }
  .kapat { position: absolute; right: 6px; top: 6px; width: 30px; height: 30px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 50%; color: #fff; background: rgba(0, 0, 0, 0.35); }
  .kapat:hover { background: rgba(0, 0, 0, 0.6); }

  .kahya-kart {
    display: flex; flex-direction: column; align-items: center; gap: 8px; width: min(44cqw, 74cqh, 370px); padding: 18px 20px 22px; border-radius: 18px; color: #2b2214;
    background: linear-gradient(180deg, #fdf6e2, #ecdcb2); box-shadow: inset 0 0 0 2px #b8862f, inset 0 0 0 6px #fdf6e2, inset 0 0 0 7px rgba(184, 134, 47, 0.5), 0 22px 44px rgba(0, 0, 0, 0.6); animation: cevir 0.5s cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  .kahya-kart img { width: min(24cqh, 140px); border-radius: 50%; box-shadow: 0 0 0 3px #b8862f; }
  .kahya-kart span { font: 800 15px var(--f-display); color: #7a5a24; }
  .kahya-kart p { margin: 0; font-size: clamp(16px, 4cqh, 21px); font-weight: 600; line-height: 1.35; }

  .zarlar { display: flex; gap: 14px; }
  .zar {
    width: clamp(48px, 13cqh, 72px); height: clamp(48px, 13cqh, 72px); padding: 14%; border-radius: 22%; display: grid; grid-template-columns: repeat(3, 1fr); grid-template-rows: repeat(3, 1fr);
    background: linear-gradient(145deg, #fffdf7, #e9e2cf); box-shadow: 0 5px 0 #bfb59b, 0 12px 18px rgba(0, 0, 0, 0.5);
  }
  .zarlar .zar { padding: clamp(7px, 1.9cqh, 10px); }
  .zar.salla { animation: salla 0.14s linear infinite; }
  .zar i { width: 82%; aspect-ratio: 1; border-radius: 50%; place-self: center; }
  .zar i.var { background: #1b1d22; box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.3); }
  .eylem { display: flex; flex-direction: column; align-items: center; gap: 10px; max-width: 420px; }
  .sende { display: flex; align-items: center; gap: 10px; font: 800 21px var(--f-display); color: var(--gold-glow); }
  .sende i { padding: 2px 10px; border-radius: 999px; font: 700 13px var(--f-body); color: #1b1608; background: var(--gold); }
  .soru { font-size: 16px; color: #e9eef7; }
  .btn.buyuk { padding: 13px 28px; font-size: 17px; }
  .koltuklar { display: flex; gap: 10px; }
  .yer-k { width: 46px; height: 46px; display: grid; place-items: center; border-radius: 50%; color: rgba(255, 255, 255, 0.4); border: 2px dashed rgba(255, 255, 255, 0.3); }
  .yer-k.dolu { border: 3px solid var(--renk); background: var(--renk); }
  .sirada-k { display: flex; align-items: center; gap: 10px; padding: 5px 16px 5px 5px; border-radius: 999px; font-size: 17px; background: rgba(0, 0, 0, 0.35); box-shadow: 0 0 0 2px var(--renk); }
  .sirada-k .harf { width: 34px; height: 34px; display: grid; place-items: center; border-radius: 50%; background: var(--renk); }
  .bitis b { font: 800 28px var(--f-display); color: var(--gold-glow); }
  .tac { font-size: 52px; line-height: 1; }
  .kazanc { font-size: 19px; color: #8fe0b4; font-weight: 800; }
  .olay-son { display: flex; flex-direction: column; gap: 3px; font-size: 13.5px; line-height: 1.3; color: rgba(233, 238, 247, 0.55); }
  .olay-son span:first-child { font-size: 15px; font-weight: 600; color: #fff; }

  .yan { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .oyuncular { display: flex; flex-direction: column; gap: 8px; padding: 10px; }
  .oyuncu { position: relative; display: flex; flex-direction: column; gap: 8px; padding: 10px 12px 10px 16px; border-radius: 14px; background: var(--coal-2); overflow: hidden; border: 1px solid transparent; box-shadow: inset 5px 0 0 var(--renk); }
  .oyuncu.sirada { border-color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .oyuncu.iflas { opacity: 0.45; filter: grayscale(0.8); }
  .bos-k { flex-direction: row; align-items: center; gap: 8px; box-shadow: none; border: 1px dashed var(--line-2); color: var(--muted); font-size: 13.5px; }
  .bos-k:hover:not(:disabled) { border-color: var(--gold); color: var(--gold-glow); }
  .o-ust { display: flex; align-items: center; gap: 10px; }
  .o-yuz { flex: none; width: 38px; height: 38px; display: grid; place-items: center; border-radius: 50%; background: var(--renk); }
  .o-tx { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .o-tx b { font-size: 14.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .o-tx span { font-size: 12px; color: var(--muted); }
  .para { font: 800 20px var(--f-display); color: var(--gold-glow); }
  .mulkler { display: flex; flex-wrap: wrap; gap: 4px; }
  .mulkler button { width: 24px; height: 17px; padding: 0; border: 0; border-radius: 4px; font-size: 12px; font-weight: 800; line-height: 17px; color: #fff; background: var(--g); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.35); transition: transform 0.12s; }
  .mulkler button:hover, .mulkler button.secili { transform: translateY(-2px) scale(1.15); box-shadow: 0 0 0 2px var(--gold-glow); }
  .sure { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--gold); transition: width 0.25s linear; }
  .olaylar { display: flex; flex-direction: column; gap: 3px; font-size: 12.5px; color: var(--muted); max-height: 160px; overflow: auto; }

  @keyframes zipla { 50% { transform: translateY(-6px); } }
  @keyframes insa { from { box-shadow: 0 0 0 2px #2f8f57; } to { box-shadow: 0 0 0 4px #7fe0a8, 0 0 20px rgba(127, 224, 168, 0.8); } }
  @keyframes nabiz { from { opacity: 0.35; } }
  @keyframes salla { 25% { transform: rotate(-12deg) translateY(-2px); } 75% { transform: rotate(12deg) translateY(1px); } }
  @keyframes cevir { from { opacity: 0; transform: perspective(900px) rotateY(-70deg) scale(0.9); } }
  @media (max-width: 1000px) { .duzen { grid-template-columns: minmax(0, 1fr); } }
</style>
