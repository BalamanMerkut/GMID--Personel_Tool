<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // 101 Okey masası: ortada yere açılan perler, üstte deste ve gösterge, köşelerde atılan taşlar, altta ıstaka. El kendiliğinden
  // dizilir ("Seri diz" / "Çift diz" hangisi basılıysa), dizilen perlerin toplamı baraja karşı canlı yazar; yettiği an "El aç" parlar.
  // Taş masadaki pere sürüklenerek işlenir. Kurallar, puan ve en iyi diziliş sunucuda (okey101.rs).
  import { onMount, untrack } from "svelte";
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Cagir from "./Cagir.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import Switch from "../Switch.svelte";
  import OkeyTas from "./OkeyTas.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { Istaka } from "../../istaka.svelte";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { RENK_ADI, renk, sayi as tasSayi } from "../../okey";
  import { biriKalsin, islenir, rafCiftleri, rafPerleri, yerlestir, yuz } from "../../okey101";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Oyuncu = {
    koltuk: Kol; tas: number; yer: number | null; yer_sayisi: number; acti: "seri" | "cift" | null; ceza: number; toplam: number; net: number;
  };
  type Oda = {
    asama: "bekliyor" | "oyun" | "ara" | "bitti"; giris: number; katlamali: boolean; el_sayisi: number; el_no: number; el_sira: number; sira: number;
    cekti: boolean; alinan: number | null; kalan: number; sure: number; ben: number | null; elim: number[];
    oneri: { seri: number[][]; puan: number; cift: number[][]; islek: number[] } | null; cift_olur: boolean;
    gosterge: number | null; okey: number | null; deste: number; baraj: number; cift_baraj: number;
    perler: { tur: "seri" | "grup" | "cift"; taslar: number[]; kim: number }[]; oyuncular: Oyuncu[]; puanlar: number[][];
    el_sonu: { biten: number | null; bicim: string[]; puan: number[]; bos: boolean } | null; oyun_sonu: { kazananlar: number[]; kazanc: number } | null;
    olaylar: string[]; bot_var: boolean; bos_var: boolean; otomatik_bot: boolean;
  };

  const GIRISLER = [0, 50, 100, 250, 500, 1000];
  const ELLER = [1, 3, 5, 7];
  const EN = 17;
  /** Koltukların rengi: açılan perin altındaki çizgi kiminse onun renginde. */
  const KOLTUK_RENK = ["#e3c270", "#6fb7e8", "#e58a8a", "#8fd6a3"];
  const BICIM: Record<string, string> = { okey: "okey atarak", cift: "çiftten", elden: "elden" };
  const sayiYaz = (n: number) => n.toLocaleString("tr-TR");

  let giris = $state(100);
  let el = $state(3);
  let katlamali = $state(false);
  let botlu = $state(true);
  const m = new OdaMasasi<Oda>("okey101", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris, el, katlamali, bot: botlu }) });
  const oda = $derived(m.oda);
  const sahip = $derived(m.sahip);
  const mesgul = $derived(m.mesgul);
  const hamle = m.hamle;

  /** Otomatik diziliş; taşı elle taşıyınca kapanır, düğmeye basınca geri gelir. */
  let oto = $state<"seri" | "cift" | null>("seri");
  let dizilenEl = -1;
  let sonEl: number[] = [];
  /** Az önce çekilen taş: ıstakada parlar. */
  let yeniTas = $state<number | null>(null);
  /** 101 ceza yazacak taşı atmak iki kez istenir. */
  let onay: number | null = null;
  let tablo = $state(false);

  const ist = new Istaka(EN, {
    kilitli: () => mesgul,
    birakildi: (t, yer) => {
      if (!atabilir) notify(siram ? "Önce bir taş çek" : "Sıra sende değil", "info");
      else if (yer === "at") at(t);
      else isle(t, Number(yer.slice(4)));
    },
    cekildi: (kaynak) => hamle(kaynak === "deste" ? "cek" : "al"),
    elle: () => (oto = null),
  });

  const ben = $derived(oda?.ben ?? null);
  const taban = $derived(ben ?? 0);
  // Göreli yer: 0 ben (alt), 1 sağ, 2 karşı, 3 sol.
  /** Hediyeler köşedeki taş yığınlarının iç yanında, herkesin sol elinin tarafında durur (`--yan`: yan sütunun eni). */
  const HEDIYE_YERI = ["left:calc(var(--yan) + 34px);bottom:16px", "right:calc(var(--yan) + 34px);bottom:16px", "right:calc(var(--yan) + 34px);top:16px", "left:calc(var(--yan) + 34px);top:16px"];
  const kim = (rel: number) => (oda ? oda.oyuncular[(taban + rel) % 4] : null);
  const suruyor = $derived(oda?.asama === "oyun" || oda?.asama === "ara");
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const cekebilir = $derived(siram && !oda!.cekti);
  const atabilir = $derived(siram && oda!.cekti);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  const acti = $derived(ben !== null && oda ? oda.oyuncular[ben].acti : null);
  const islek = $derived(new Set(oda?.asama === "oyun" ? (oda.oneri?.islek ?? []) : []));

  // Istakada dizili olan.
  const raf = $derived(oda?.okey != null ? rafPerleri(ist.yuva, EN, oda.okey) : { perler: [], puan: 0 });
  const rafCift = $derived(oda?.okey != null ? rafCiftleri(ist.yuva, EN, oda.okey) : []);
  const seriYeter = $derived(!!oda && raf.puan >= oda.baraj);
  const ciftYeter = $derived(!!oda && rafCift.length >= oda.cift_baraj);
  /** "El aç" ne açar. */
  const acilacak = $derived(acti ? null : ciftYeter && (oto === "cift" || !seriYeter) ? "cift" : seriYeter ? "seri" : null);
  /** Istakadaki diziliş yetmiyor ama otomatik diziliş yetiyor. */
  const dizilseAcar = $derived(!!oda?.oneri && !acti && !acilacak && (oda.oneri.puan >= oda.baraj ? "seri" : oda.oneri.cift.length >= oda.cift_baraj ? "cift" : null));
  const inecek = $derived(acti === "seri" ? (raf.perler.length ? raf.perler : oda?.cift_olur && oto === "cift" ? rafCift : []) : acti === "cift" ? rafCift : []);
  /** Tutulan ya da seçili taşın olduğu masadaki perler. */
  const isaretli = $derived(ist.elde?.tasindi && ist.elde.kaynak === "istaka" ? ist.elde.tas : ist.secili);
  const uygunPer = $derived(new Set(acti && atabilir && isaretli !== null && oda?.okey != null ? oda.perler.flatMap((p, i) => (islenir(p.taslar, isaretli, oda!.okey!) ? [i] : [])) : []));

  function otomatikDiz(o: Oda) {
    if (!oto || !o.oneri || o.okey === null) return false;
    ist.yerlestir(yerlestir(oto === "seri" ? o.oneri.seri : o.oneri.cift, o.elim, EN, o.okey));
    return true;
  }
  function esitle(o: Oda) {
    if (o.okey === null || !o.elim.length) {
      if (!o.elim.length) ist.yerlestir(Array(EN * 2).fill(null));
      return;
    }
    const once = new Set(sonEl);
    const gelen = o.elim.filter((t) => !once.has(t));
    const ayni = gelen.length === 0 && sonEl.length === o.elim.length;
    sonEl = o.elim;
    if (o.el_sira !== dizilenEl) {
      dizilenEl = o.el_sira;
      yeniTas = null;
      oto ??= "seri";
      if (!otomatikDiz(o)) ist.yerlestir(yerlestir([], o.elim, EN, o.okey));
      return;
    }
    if (ayni) return;
    if (gelen.length === 1) yeniTas = gelen[0];
    // Kimsenin sırası beklenmezken (el sonu) öneri gelmez: taşlar olduğu yerde kalır.
    if (!otomatikDiz(o)) ist.esitle(o.elim);
  }

  function geldi(y: Oda, o: Oda | null) {
    if (o) {
      if (y.asama === "oyun" && (y.deste !== o.deste || y.sira !== o.sira)) ses("tas");
      if (y.asama === "oyun" && y.perler.length > o.perler.length) ses("fis", 60);
      if (y.asama === "oyun" && y.ben !== null && y.sira === y.ben && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 200);
      if (o.asama === "oyun" && y.asama !== "oyun") {
        tablo = false;
        if (y.ben !== null) ses(y.asama === "bitti" ? (y.oyun_sonu?.kazananlar.includes(y.ben) ? "buyuk" : "kaybet") : y.el_sonu?.biten === y.ben ? "kazan" : "dur", 200);
      }
      if (y.sira !== o.sira) onay = null;
    } else {
      dizilenEl = -1;
      sonEl = [];
    }
    if (y.sira !== y.ben) yeniTas = null;
    esitle(y);
  }

  function diz(tip: "seri" | "cift") {
    oto = tip;
    if (oda) otomatikDiz(oda);
  }
  function at(t: number) {
    const o = oda!;
    if (o.alinan !== null) return notify("Soldan aldığın taşı yere koy ya da geri bırak", "info");
    const cezali = o.elim.length > 1 && (!yuz(t, o.okey!) || islek.has(t));
    if (cezali && onay !== t) {
      onay = t;
      return notify(`${yuz(t, o.okey!) ? "Bu taş masaya işleniyor" : "Bu okey"}: atarsan 101 ceza yazılır. Yine de atacaksan bir daha at.`, "info");
    }
    onay = null;
    ist.secili = null;
    void hamle("at", { tas: t });
  }
  function isle(t: number, per: number) {
    if (!acti) return notify("Taş işlemek için önce elini aç", "info");
    ist.secili = null;
    void hamle("isle", { tas: t, per });
  }
  function ac() {
    if (!acilacak || !oda) return;
    void hamle("ac", { perler: biriKalsin(acilacak === "cift" ? rafCift : raf.perler, oda.elim.length, oda.okey!) });
  }
  function indir() {
    if (!oda) return;
    const l = biriKalsin(inecek, oda.elim.length, oda.okey!);
    if (l.length) void hamle("indir", { perler: l });
    else notify("Atmak için elinde bir taş kalmalı", "info");
  }
  function kalk() {
    if (suruyor && !confirm("Oyun sürüyor: kalkarsan yerine bilgisayar oynar, girişin geri gelmez. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  const siraliPuan = $derived(oda ? [0, 1, 2, 3].sort((a, b) => oda.oyuncular[a].toplam - oda.oyuncular[b].toplam) : []);
  const tabloAcik = $derived(!!oda && oda.el_no > 0 && (oda.asama === "ara" || oda.asama === "bitti" || tablo) && oda.puanlar.length > 0);

  onMount(() => m.baslat());
</script>

{#snippet koltukKarti(rel: number)}
  {@const o = kim(rel)}
  {@const i = (taban + rel) % 4}
  <div class="kisi r{rel}" data-koltuk={o?.koltuk?.kullanici ?? undefined} class:sira={oda?.asama === "oyun" && oda.sira === i} style:--kr={KOLTUK_RENK[i]}>
    {#if o?.koltuk}
      <span class="kisi-av">{#if o.koltuk.bot}<span class="bot">🤖</span>{:else}<Avatar kisi={{ id: o.koltuk.kullanici ?? `k${i}`, ad: o.koltuk.ad, avatar: o.koltuk.avatar }} boy={42} nokta={false} />{/if}</span>
      <div class="kisi-tx">
        <b>{o.koltuk.ad}</b>
        {#if oda?.el_no}<span><strong title="Toplam puan (az olan kazanır)">{sayiYaz(o.toplam)}</strong> puan{#if oda.asama === "oyun" && rel !== 0}&nbsp;· {o.tas} taş{/if}</span>{/if}
      </div>
      {#if oda?.asama === "oyun" && (o.acti || o.ceza)}
        <span class="rozetler">
          {#if o.acti}<span class="roz ac">{o.acti === "cift" ? "Çift açtı" : "Açtı"}</span>{/if}
          {#if o.ceza}<span class="roz ceza" title="Bu eldeki cezası">+{o.ceza}</span>{/if}
        </span>
      {/if}
      {#if oda?.asama === "oyun" && oda.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / oda.sure) * 100)}%"></span>{/if}
    {:else}
      <button class="kisi-av bos" disabled={mesgul || ben !== null || suruyor} onclick={() => m.otur(i)} aria-label="Bu koltuğa otur" title={ben === null ? "Bu koltuğa otur" : ""}><Icon name="plus" size={14} /></button>
      <div class="kisi-tx"><b class="soluk">Boş koltuk</b><span>{ben === null ? "Oturmak için + bas" : oda?.otomatik_bot ? "Bilgisayar oturacak" : "Arkadaşını bekliyor"}</span></div>
    {/if}
  </div>
{/snippet}

{#snippet yigin(rel: number)}
  {@const o = kim(rel)}
  {@const alinir = rel === 3 && cekebilir && o?.yer != null}
  {@const atilir = rel === 0 && atabilir}
  <div
    class="yigin"
    class:alinir
    class:atilir
    class:ustunde={atilir && ist.hedef === "at"}
    class:tutuldu={rel === 3 && ist.elde?.tasindi && ist.elde.kaynak === "sol"}
    data-birak={rel === 0 ? "at" : undefined}
    role="button"
    tabindex="-1"
    onpointerdown={(e) => alinir && ist.tut(e, "sol", o!.yer)}
    onclick={() => (ist.tikYut ? undefined : alinir ? void hamle("al") : atilir && ist.secili !== null ? at(ist.secili) : undefined)}
    onkeydown={() => {}}
    title={alinir ? "Bu taşı al: bu tur yere koyman gerekir" : atilir ? "Atmak için taşı buraya bırak" : ""}
  >
    {#if o?.yer != null}
      {#if o.yer_sayisi > 1}<span class="alt-tas"></span>{/if}
      <OkeyTas tas={o.yer} okey={oda?.okey ?? null} boy={50} />
      {#if o.yer_sayisi > 1}<span class="adet">{o.yer_sayisi}</span>{/if}
    {:else}
      <span class="bos-yer">{atilir ? "Buraya at" : ""}</span>
    {/if}
    {#if alinir}<span class="etiket">Al</span>{/if}
  </div>
{/snippet}

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Açma kuralı<Bilgi>Katlamalıda her açan bir öncekinden en az 1 fazla sayıyla (çift açıyorsa bir fazla çiftle) açar. Katlamasızda herkese 101 sayı ya da 5 çift yeter.</Bilgi></span>
    <div class="secenekler" style:grid-template-columns="1fr 1fr"><button aria-pressed={!katlamali} onclick={() => (katlamali = false)}>Katlamasız</button><button aria-pressed={katlamali} onclick={() => (katlamali = true)}>Katlamalı</button></div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Kaç el</span>
    <div class="secenekler" style:grid-template-columns="repeat(4, 1fr)">{#each ELLER as n (n)}<button aria-pressed={el === n} onclick={() => (el = n)}>{n}</button>{/each}</div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Oyun girişi<Bilgi>Oyunun başında bir kez alınır; bütün eller bitince puanı en az olan ortadakini alır.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayiYaz(g)}</button>{/each}</div>
    {#if giris > altin}<AltinAz gerek={giris} {altin} />{/if}
  </div>
  <div class="ayar satir"><span class="ayar-ad">Boş yerlere bilgisayar otursun</span><Switch checked={botlu} label="Boş yerlere bilgisayar otursun" onchange={(v) => (botlu = v)} /></div>
{/snippet}

{#snippet puanTablosu(o: Oda)}
  {@const s = o.asama === "oyun" ? null : o.el_sonu}
  <div class="tablo-kart">
    {#if o.asama === "bitti" && o.oyun_sonu}
      <span class="tac">👑</span>
      <b class="buyuk">{o.oyun_sonu.kazananlar.map((i) => o.oyuncular[i].koltuk?.ad ?? "Boş koltuk").join(" ve ")} kazandı</b>
      {#if o.oyun_sonu.kazanc > 0}<span class="kazanc">+{sayiYaz(o.oyun_sonu.kazanc)} altın</span>{/if}
    {:else if s}
      <b class="buyuk">{s.biten !== null ? `${o.oyuncular[s.biten].koltuk?.ad} bitirdi` : s.bos ? "Kimse açamadı" : "Taşlar bitti"}</b>
      <span class="bicim">{s.bicim.length ? `${s.bicim.map((b) => BICIM[b]).join(", ")} · puanlar ${2 ** s.bicim.length} kat` : s.bos ? "Bu el sayılmadı" : s.biten === null ? "Elde kalanlar sayıldı" : `${o.el_no}. el`}</span>
    {:else}<b class="buyuk">Puan tablosu</b>{/if}
    <div class="tablo-kay">
      <table>
        <thead><tr><th></th>{#each o.puanlar as _, i (i)}<th>{i + 1}. el</th>{/each}<th>Toplam</th></tr></thead>
        <tbody>
          {#each siraliPuan as i, s (i)}
            {@const p = o.oyuncular[i]}
            <tr class:onde={s === 0} class:benim={i === ben}>
              <td><i style:background={KOLTUK_RENK[i]}></i>{p.koltuk?.ad ?? "Boş koltuk"}</td>
              {#each o.puanlar as l, j (j)}<td class:eksi={l[i] < 0} class:cok={l[i] >= 202}>{sayiYaz(l[i])}</td>{/each}
              <td class="top">{sayiYaz(p.toplam)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <span class="sub small">Puanı en az olan kazanır</span>
    {#if o.asama === "ara" && kalan >= 0}<span class="sonraki">Sonraki el {Math.ceil(kalan / 1000)} sn içinde</span>
    {:else if o.asama === "bitti" && sahip}
      <button class="btn" disabled={mesgul || (o.bos_var && !o.otomatik_bot)} onclick={() => hamle("basla")}><Icon name="play" size={15} />Yeni oyun{o.giris ? ` · ${sayiYaz(o.giris)} altın` : ""}</button>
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
    <span class="sub">{m.onizleme ? "101 Okey · 4 kişi" : `${o.katlamali ? "Katlamalı" : "Katlamasız"} · ${o.el_no ? `${o.el_no}/${o.el_sayisi}. el` : `${o.el_sayisi} el`}${o.giris ? ` · giriş ${sayiYaz(o.giris)}` : ""}`}</span>
    <NasilOynanir oyun="okey101" />
    <div class="acts">
      {#if sahip && !suruyor}
        <button class="btn ghost sm" disabled={mesgul || !o.bos_var} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !o.bot_var} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
      {/if}
      {#if o.asama === "oyun" && o.puanlar.length}<button class="btn ghost sm" aria-pressed={tablo} title="Puan tablosu" onclick={() => (tablo = !tablo)}><Icon name="chart" size={14} /><span class="genis">Puanlar</span></button>{/if}
      {#if ben !== null}
        {#if m.odaId !== null && !suruyor && (o.bos_var || o.bot_var)}<Cagir oyun="okey101" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        {#if m.odaId !== null}
          <Hediyeler oyun="okey101" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk)} bind:altin />
          <Tepkiler oyun="okey101" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />
        {/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <section class="masa101" class:ayakta={ben === null || o.asama !== "oyun"}>
    {@render yigin(2)}
    <div class="ust-orta">
      {@render koltukKarti(2)}
      {#if o.gosterge !== null && o.okey !== null}
        <button class="deste" class:cekilir={cekebilir} disabled={!cekebilir || mesgul} onpointerdown={(e) => cekebilir && ist.tut(e, "deste", null)} onclick={() => !ist.tikYut && hamle("cek")} title={cekebilir ? "Ortadan taş çek: tıkla ya da ıstakana sürükle" : `Ortada ${o.deste} taş`}>
          <span class="katman k3"></span><span class="katman k2"></span>
          <OkeyTas tas={null} boy={50} />
          <span class="adet">{o.deste}</span>
          {#if cekebilir}<span class="etiket">Çek</span>{/if}
        </button>
        <div class="gosterge" title="Gösterge: okey bunun bir üstüdür"><OkeyTas tas={o.gosterge} boy={46} /><span><small>Okey</small><b>{RENK_ADI[renk(o.okey)]} {tasSayi(o.okey)}</b></span></div>
      {/if}
    </div>
    {@render yigin(1)}

    {@render koltukKarti(3)}
    <div class="orta">
      {#if !o.el_no || o.asama === "bekliyor"}
        <div class="bekle">
          <OyunSimge ad="okey101" boy={46} />
          {#if ben === null}
            <b>{m.onizleme ? "Masa boş" : `${m.bakilan?.sahip ?? "Arkadaş"} masası`}</b><span class="sub">Boş bir koltuğa bas ya da açık bir masa seç</span>
          {:else}
            <b>Masa hazırlanıyor</b>
            {#if sahip}
              <span class="sub small">{o.bos_var && !o.otomatik_bot ? "4 kişi olunca başlat (boş yerlere bilgisayar ekleyebilirsin)" : "Hazır olunca başlat"}</span>
              <button class="btn" disabled={mesgul || (o.bos_var && !o.otomatik_bot)} onclick={() => hamle("basla")}><Icon name="play" size={15} />Oyunu başlat</button>
            {:else}<span class="sub small">Masayı açan kişinin başlatması bekleniyor</span>{/if}
          {/if}
        </div>
      {:else if !o.perler.length}
        <div class="bekle soluk-yazi"><b>Henüz kimse açmadı</b><span>Açmak için perlerin toplamı en az <strong>{o.baraj}</strong>, ya da <strong>{o.cift_baraj}</strong> çift</span></div>
      {:else}
        <div class="perler">
          {#each o.perler as p, i (i)}
            <button
              class="per" class:cift={p.tur === "cift"} class:uygun={uygunPer.has(i)} class:ustunde={ist.hedef === `per-${i}` && uygunPer.has(i)}
              style:--kr={KOLTUK_RENK[p.kim]} data-birak={p.tur === "cift" ? undefined : `per-${i}`} title="{o.oyuncular[p.kim].koltuk?.ad ?? ''} açtı"
              onclick={() => ist.secili !== null && uygunPer.has(i) && isle(ist.secili, i)}
            >{#each p.taslar as t (t)}<OkeyTas tas={t} okey={o.okey} boy={38} />{/each}</button>
          {/each}
        </div>
      {/if}
      {#if o.el_no && o.asama === "oyun" && o.katlamali && o.perler.length}<span class="baraj">Sıradaki açış: en az <b>{o.baraj}</b> ya da <b>{o.cift_baraj}</b> çift</span>{/if}
    </div>
    {@render koltukKarti(1)}

    {@render yigin(3)}
    {@render koltukKarti(0)}
    {@render yigin(0)}
    {#each HEDIYE_YERI as y, rel (rel)}{@const h = kim(rel)?.koltuk}{#if h}<MasaHediye kisi={h.kullanici} ad={h.ad} boy={52} stil="position:absolute;z-index:2;{y}" />{/if}{/each}
    {#if tabloAcik}{@render puanTablosu(o)}{/if}
  </section>

  {#if ben !== null && o.asama === "oyun"}
    <section class="istaka-alan">
      <div class="istaka" class:tasiniyor={ist.elde?.tasindi} bind:this={ist.kutu}>
        {#each [0, 1] as satir (satir)}
          <div class="raf">
            {#each ist.yuva.slice(satir * EN, satir * EN + EN) as t, j (j)}
              {@const i = satir * EN + j}
              <div class="yuva" class:ustunde={ist.hedef === i} role="button" tabindex="-1" onclick={() => ist.tik(i)} onkeydown={() => {}}>
                {#if t !== null}
                  <span
                    class="tutamak"
                    class:yeni={yeniTas === t}
                    class:islek={islek.has(t)}
                    class:tutuldu={ist.elde?.tasindi && ist.elde.tas === t}
                    role="button"
                    tabindex="-1"
                    title={islek.has(t) ? "Masadaki bir pere işlenir; atarsan 101 ceza" : undefined}
                    onpointerdown={(e) => ist.tut(e, "istaka", t)}
                    ondblclick={() => atabilir && at(t)}
                    onkeydown={() => {}}
                  ><OkeyTas tas={t} okey={o.okey} boy={48} secili={ist.secili === t} /></span>
                {/if}
              </div>
            {/each}
          </div>
        {/each}
      </div>
      <div class="kontrol">
        <div class="acts">
          <button class="btn ghost sm" aria-pressed={oto === "seri"} class:parla={dizilseAcar === "seri"} onclick={() => diz("seri")} title="Elin en çok puan eden perlere göre dizilir; taş çektikçe kendiliğinden yenilenir"><Icon name="grid" size={14} />Seri diz</button>
          <button class="btn ghost sm" aria-pressed={oto === "cift"} class:parla={dizilseAcar === "cift"} onclick={() => diz("cift")} title="Aynı taşlar yan yana dizilir"><Icon name="copy" size={14} />Çift diz</button>
        </div>
        <div class="durum-yazi">
          {#if siram}<span><b class="sende">Sıra sende</b> · {!o.cekti ? "ortadan ya da solundan çek" : o.alinan !== null ? "aldığın taşı yere koy" : "bir taş at"} · {Math.ceil(kalan / 1000)} sn</span>
          {:else}<span>Sırada {kim((o.sira - taban + 4) % 4)?.koltuk?.ad ?? "…"}</span>{/if}
          {#if !acti}
            <span class="olcer" class:tamam={!!acilacak} title="Istakanda dizili perlerin toplamı">
              <i style:width="{Math.min(100, Math.max(raf.puan / o.baraj, rafCift.length / o.cift_baraj) * 100)}%"></i>
              <span><b>{raf.puan}</b>/{o.baraj} sayı · <b>{rafCift.length}</b>/{o.cift_baraj} çift</span>
            </span>
          {/if}
        </div>
        <div class="acts sag">
          {#if atabilir}
            {#if o.alinan !== null}<button class="btn ghost sm" disabled={mesgul} onclick={() => hamle("geri")}><Icon name="back" size={14} />Taşı geri bırak</button>
            {:else if ist.secili !== null}<button class="btn ghost sm" disabled={mesgul} onclick={() => at(ist.secili!)}>Seçili taşı at</button>{/if}
            {#if !acti}<button class="btn sm" class:parla={!!acilacak} disabled={mesgul || !acilacak} onclick={ac}><Icon name="trophy" size={14} />{acilacak === "cift" ? `${rafCift.length} çiftle aç` : acilacak ? `${raf.puan} ile aç` : "El aç"}</button>
            {:else}
              {#if islek.size && o.elim.length > 1}<button class="btn sm" disabled={mesgul} onclick={() => hamle("hepsini_isle")} title="Masadaki perlere olan bütün taşların işlenir">Hepsini işle ({islek.size})</button>{/if}
              {#if inecek.length}<button class="btn sm parla" disabled={mesgul} onclick={indir}>{acti === "cift" || inecek === rafCift ? "Çiftleri indir" : "Perleri indir"}</button>{/if}
            {/if}
          {/if}
        </div>
      </div>
    </section>
  {/if}

  {#if o.olaylar.length}
    <section class="panel olaylar">{#each o.olaylar as y, i (i)}<span>{y}</span>{/each}</section>
  {/if}
{:else}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{/if}
  </div>
  {#if !m.oturuyor || m.listeAcik}
    <MasaYani simge="okey101" kece="yesil" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("okey101", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} />
  {/if}
</div>
{/if}

<svelte:window onpointermove={ist.kaydir} onpointerup={ist.birak} onpointercancel={ist.vazgec} />
{#if ist.elde?.tasindi}<span class="eldeki" style:left="{ist.elde.x}px" style:top="{ist.elde.y}px" aria-hidden="true"><OkeyTas tas={ist.elde.tas} okey={oda?.okey ?? null} boy={58} /></span>{/if}

<style>
  .yukleniyor { align-self: center; }
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }

  .masa101 {
    position: relative; display: grid; --yan: 132px; grid-template-columns: var(--yan) minmax(0, 1fr) var(--yan); grid-template-rows: auto minmax(90px, 1fr) auto; gap: 10px;
    padding: 14px; border-radius: 28px; height: clamp(322px, calc(100vh - 318px), 760px);
    background: radial-gradient(ellipse at 50% 45%, #2a8656 0%, #1b6440 45%, #0f3d27 100%);
    border: 10px solid #5a3b1e;
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.35), inset 0 0 70px rgba(0, 0, 0, 0.5), 0 0 0 2px #2b1c0e, 0 14px 34px rgba(0, 0, 0, 0.45);
  }
  .masa101.ayakta { height: clamp(420px, calc(100vh - 118px), 820px); }
  .masa101::before { content: ""; position: absolute; inset: 0; border-radius: 18px; pointer-events: none; opacity: 0.18; background-image: repeating-linear-gradient(45deg, rgba(0, 0, 0, 0.25) 0 1px, transparent 1px 4px); }

  .ust-orta { display: flex; align-items: center; justify-content: center; gap: 26px; min-width: 0; }
  .kisi { position: relative; display: flex; align-items: center; gap: 10px; padding: 7px 12px; border-radius: 16px; background: rgba(0, 0, 0, 0.3); border: 2px solid transparent; align-self: center; justify-self: center; min-width: 170px; }
  .kisi.r3, .kisi.r1 { flex-direction: column; text-align: center; min-width: 0; width: 128px; }
  .kisi.sira { border-color: var(--gold); box-shadow: 0 0 18px rgba(227, 194, 112, 0.45); }
  .kisi-av { position: relative; display: grid; place-items: center; width: 46px; height: 46px; border-radius: 50%; box-shadow: 0 0 0 2.5px var(--kr); flex: none; }
  .kisi-av.bos { padding: 0; background: none; border: 2px dashed rgba(255, 255, 255, 0.3); box-shadow: none; color: rgba(255, 255, 255, 0.45); }
  .kisi-av.bos:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .bot { font-size: 24px; }
  .kisi-tx { display: flex; flex-direction: column; min-width: 0; }
  .kisi-tx b { color: #f6f1e4; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 116px; }
  .kisi-tx b.soluk { color: rgba(255, 255, 255, 0.5); }
  .kisi-tx > span { font-size: 12px; color: #c4d4c9; white-space: nowrap; }
  .kisi-tx strong { font-size: 14px; color: var(--gold-glow); }
  .kisi.r3 .kisi-tx > span, .kisi.r1 .kisi-tx > span { white-space: normal; }
  .rozetler { display: flex; gap: 5px; flex-wrap: wrap; justify-content: center; }
  .roz { padding: 2px 8px; border-radius: 999px; font-size: 12px; font-weight: 800; }
  .roz.ac { color: #0f2a1b; background: #8fe0b4; }
  .roz.ceza { color: #fff; background: #b8433c; }
  .sure { position: absolute; left: 12px; bottom: 0; max-width: calc(100% - 24px); height: 3px; border-radius: 3px; background: var(--gold); transition: width 0.25s linear; }

  .yigin { position: relative; display: grid; place-items: center; width: 74px; height: 82px; border-radius: 14px; align-self: center; justify-self: center; border: 2px dashed rgba(255, 255, 255, 0.12); transition: border-color 0.15s, background 0.15s, transform 0.15s; }
  .yigin.atilir { border-color: rgba(240, 216, 120, 0.55); background: rgba(240, 216, 120, 0.06); cursor: pointer; }
  .yigin.ustunde { border-color: var(--gold-glow); background: rgba(240, 216, 120, 0.18); transform: scale(1.05); }
  .yigin.alinir { border-color: var(--gold-glow); cursor: pointer; animation: cagir 1.2s ease-in-out infinite; }
  .alt-tas { position: absolute; width: 37px; height: 50px; border-radius: 6px; background: #d9caa2; transform: translate(4px, 4px) rotate(4deg); box-shadow: 0 2px 4px rgba(0, 0, 0, 0.4); }
  .yigin :global(.tas) { position: relative; }
  .adet { position: absolute; bottom: -8px; right: -8px; min-width: 22px; height: 22px; padding: 0 6px; border-radius: 999px; display: grid; place-items: center; font-size: 12px; font-weight: 800; background: #1b1d22; color: var(--gold-glow); box-shadow: 0 0 0 2px var(--gold-dim); z-index: 2; }
  .bos-yer { font-size: 12px; color: rgba(255, 255, 255, 0.55); text-align: center; padding: 4px; }
  .etiket { position: absolute; top: -10px; left: 50%; transform: translateX(-50%); padding: 2px 10px; border-radius: 999px; background: var(--gold); color: #1b1608; font-size: 12px; font-weight: 800; z-index: 3; }
  .deste { position: relative; display: grid; place-items: center; background: none; border: none; padding: 6px; cursor: default; }
  .deste.cekilir { cursor: pointer; animation: cagir 1.2s ease-in-out infinite; border-radius: 12px; }
  .deste .katman { position: absolute; width: 37px; height: 50px; border-radius: 6px; background: #c9b88d; box-shadow: 0 2px 3px rgba(0, 0, 0, 0.35); }
  .katman.k3 { transform: translate(-5px, 6px); }
  .katman.k2 { transform: translate(-2.5px, 3px); background: #d6c69c; }
  .gosterge { display: flex; align-items: center; gap: 10px; padding: 6px 14px 6px 8px; border-radius: 12px; background: rgba(0, 0, 0, 0.3); border: 1px solid rgba(227, 194, 112, 0.4); }
  .gosterge > span { display: flex; flex-direction: column; }
  .gosterge small { font-size: 12px; color: rgba(255, 255, 255, 0.7); }
  .gosterge b { font-family: var(--f-display); font-size: 14px; color: var(--gold-glow); white-space: nowrap; }

  .orta { position: relative; min-height: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; }
  .bekle { display: flex; flex-direction: column; align-items: center; gap: 8px; color: #f6f1e4; text-align: center; }
  .soluk-yazi { gap: 4px; font-size: 14px; color: rgba(255, 255, 255, 0.72); }
  .soluk-yazi b { font: 700 18px var(--f-display); color: #f6f1e4; }
  .soluk-yazi strong { color: var(--gold-glow); }
  .perler { display: flex; flex-wrap: wrap; align-content: safe center; justify-content: center; gap: 8px 10px; width: 100%; min-height: 0; overflow-y: auto; padding: 4px; }
  .per { display: flex; gap: 2px; padding: 5px 5px 8px; border: 0; border-bottom: 3px solid var(--kr); border-radius: 9px 9px 6px 6px; background: rgba(0, 0, 0, 0.24); cursor: default; animation: belir 0.3s ease-out; }
  .per.cift { background: rgba(0, 0, 0, 0.36); }
  .per.uygun { cursor: pointer; box-shadow: 0 0 0 2px var(--gold-glow), 0 0 16px rgba(240, 216, 120, 0.6); }
  .per.ustunde { background: rgba(240, 216, 120, 0.34); }
  .baraj { flex: none; padding: 3px 12px; border-radius: 999px; font-size: 12.5px; color: rgba(255, 255, 255, 0.8); background: rgba(0, 0, 0, 0.35); }
  .baraj b { color: var(--gold-glow); }

  .tablo-kart { position: absolute; inset: 0; margin: auto; z-index: 6; width: fit-content; height: fit-content; min-width: 380px; max-width: 96%; max-height: 96%; display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 16px 24px 18px; border-radius: 20px; background: rgba(12, 28, 19, 0.985); border: 1px solid rgba(227, 194, 112, 0.55); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.6); animation: belir 0.35s ease-out; }
  .tac { font-size: 28px; line-height: 1; }
  .buyuk { font: 800 21px var(--f-display); color: var(--gold-glow); text-align: center; }
  .bicim { font-size: 13.5px; color: #dfe9e2; }
  .kazanc { font-weight: 800; color: #8fe0b4; font-size: 17px; }
  .tablo-kay { max-width: 100%; min-height: 0; overflow: auto; margin: 6px 0; }
  table { border-collapse: collapse; font-size: 14px; color: #f6f1e4; }
  th { padding: 4px 12px; font-size: 12px; font-weight: 600; color: rgba(255, 255, 255, 0.6); text-align: right; white-space: nowrap; }
  td { padding: 7px 12px; text-align: right; font-variant-numeric: tabular-nums; border-top: 1px solid rgba(255, 255, 255, 0.09); }
  td:first-child { text-align: left; font-weight: 700; white-space: nowrap; }
  td i { display: inline-block; width: 9px; height: 9px; margin-right: 8px; border-radius: 50%; }
  td.eksi { color: #8fe0b4; }
  td.cok { color: #f0a0a0; }
  .top { font: 800 16px var(--f-display); }
  .onde .top { color: var(--gold-glow); }
  .benim { background: rgba(227, 194, 112, 0.1); }
  .sonraki { font-size: 13px; color: rgba(255, 255, 255, 0.78); }

  .istaka-alan { display: flex; flex-direction: column; gap: 8px; }
  .istaka { align-self: center; display: flex; flex-direction: column; gap: 5px; padding: 8px 12px 12px; border-radius: 14px; background: linear-gradient(180deg, #8a5a2b 0%, #6b4220 55%, #4a2d14 100%); box-shadow: inset 0 2px 0 rgba(255, 220, 160, 0.35), inset 0 -3px 0 rgba(0, 0, 0, 0.35), 0 12px 26px rgba(0, 0, 0, 0.5); max-width: 100%; overflow-x: auto; }
  .raf { display: flex; gap: 3px; padding: 4px 6px 8px; border-radius: 8px; background: linear-gradient(180deg, rgba(0, 0, 0, 0.35), rgba(0, 0, 0, 0.1)); box-shadow: inset 0 -2px 0 rgba(255, 220, 160, 0.25); }
  .yuva { width: 38px; height: 54px; display: grid; place-items: end center; border-radius: 6px; flex: none; }
  .yuva:hover { background: rgba(255, 255, 255, 0.05); }
  .yuva.ustunde { background: rgba(240, 216, 120, 0.28); box-shadow: inset 0 0 0 2px var(--gold-glow); }
  .tutamak { position: relative; cursor: grab; display: inline-flex; touch-action: none; }
  .istaka.tasiniyor, .istaka.tasiniyor .tutamak { cursor: grabbing; }
  .tutamak.yeni :global(.tas) { box-shadow: 0 3px 0 #c9b88d, 0 0 0 2px #7cc7f0, 0 0 14px rgba(124, 199, 240, 0.8); }
  .tutamak.islek::after { content: "+"; position: absolute; right: -4px; bottom: -5px; width: 16px; height: 16px; display: grid; place-items: center; border-radius: 50%; font: 800 13px/1 var(--f-display); color: #0f2a1b; background: #8fe0b4; box-shadow: 0 0 0 2px #4a2d14; }
  .tutuldu { opacity: 0.22; }
  .eldeki { position: fixed; z-index: 90; transform: translate(-50%, -60%) rotate(-5deg); pointer-events: none; filter: drop-shadow(0 16px 14px rgba(0, 0, 0, 0.5)); }
  .kontrol { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 10px; min-height: 36px; }
  .kontrol .sag { justify-content: flex-end; }
  .kontrol [aria-pressed="true"] { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.14); }
  .durum-yazi { display: flex; align-items: center; justify-content: center; gap: 8px 14px; flex-wrap: wrap; font-size: 13px; color: var(--muted); }
  .sende { color: var(--gold-glow); }
  .olcer { position: relative; display: grid; place-items: center; width: 210px; height: 26px; border-radius: 999px; overflow: hidden; background: rgba(255, 255, 255, 0.07); border: 1px solid var(--line-2); }
  .olcer i { position: absolute; inset: 0 auto 0 0; background: rgba(227, 194, 112, 0.26); transition: width 0.3s; }
  .olcer.tamam { border-color: #6fcf97; }
  .olcer.tamam i { background: rgba(111, 207, 151, 0.4); }
  .olcer span { position: relative; font-size: 12.5px; color: #f6f1e4; }
  .parla { animation: cagir 1.2s ease-in-out infinite; }
  .olaylar { display: flex; flex-direction: column; gap: 2px; font-size: 13px; color: var(--muted); }

  @keyframes cagir { 50% { box-shadow: 0 0 0 3px rgba(240, 216, 120, 0.55), 0 0 22px rgba(240, 216, 120, 0.55); } }
  @keyframes belir { from { opacity: 0; transform: scale(0.96); } }
  @media (max-width: 1240px) { .genis { display: none; } }
  /* Alçak pencere: masa ve ıstaka birlikte küçülür, düğmeler ekranda kalır. */
  @media (max-height: 700px) {
    .istaka { zoom: 0.84; }
    .yigin { zoom: 0.8; }
    .masa101 { gap: 6px; padding: 8px; height: clamp(300px, calc(100vh - 288px), 760px); }
    .kisi { padding-block: 4px; }
    .kisi.r3 .kisi-av, .kisi.r1 .kisi-av { zoom: 0.8; }
    .kisi.r3, .kisi.r1 { gap: 3px; }
  }
  @media (max-width: 1000px) {
    .masa101 { --yan: 96px; padding: 8px; }
    .kisi.r3, .kisi.r1 { width: 94px; padding: 7px 4px; }
    .kisi-tx b { max-width: 84px; }
    .ust-orta { gap: 12px; }
    .kontrol { grid-template-columns: auto 1fr auto; }
    .durum-yazi { gap: 4px 12px; font-size: 12.5px; }
    .olcer { width: 190px; }
  }
</style>
