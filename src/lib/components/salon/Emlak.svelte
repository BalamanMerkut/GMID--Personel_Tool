<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikâne Emlak: lobi → 28 karelik tahta (8×8 çerçeve), ortada lacivert keçe, zarlar, Kâhya kartı ve sıradaki
  // hamle düğmeleri; sağda oyuncular ve seçilen mülkün tapusu. Piyonlar kare kare yürür. Kurallar sunucuda.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import MasaLobisi, { type LobiOda, type LobiKoltuk } from "./MasaLobisi.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import { odaListe, odaAc, odaGetir, odaHamle, type OdaCevap, type OdaOyunu } from "../../salon-oda";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), git }: { altin: number; git: (oyun: OdaOyunu) => void } = $props();
  /** Başka oyunun masasında oturuyorsa o masa (burada oturmadan önce kalkması gerekir). */
  let baska = $state<{ id: number; oyun: OdaOyunu } | null>(null);

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Kare = { ad: string; tur: string; fiyat: number; grup: number; sahip: number | null; seviye: number; kira: number; kiralar: number[]; insa: number };
  type Oyuncu = { koltuk: Kol; para: number; konum: number; mahzen: number; anahtar: boolean; iflas: boolean; oyunda: boolean; servet: number; mulk: number };
  type Oda = {
    asama: "bekliyor" | "oyun" | "bitti"; faz: "zar" | "karar" | "son"; giris: number; tur_no: number; tur_siniri: number; sira: number;
    zar: [number, number]; hamle_no: number; kalan: number; ben: number | null; tahta: Kare[]; oyuncular: Oyuncu[];
    kumbara: number; kart: string | null; kazanan: number | null; olaylar: string[]; insa_edilebilir: number[]; satilabilir: number[];
    bot_var: boolean; bos_var: boolean;
  };

  const GIRISLER = [0, 100, 250, 500, 1000];
  const TURLAR = [15, 25, 40];
  const RENK = ["#e05d5d", "#4f9de0", "#5cc08a", "#e3a13a", "#b07ce0", "#d9d4c7"];
  const GRUP: Record<number, [string, string]> = {
    1: ["#a89f91", "Taş Konaklar"], 2: ["#8e7cc3", "Lavanta"], 3: ["#7d8b3a", "Zeytinlik"], 4: ["#b8673a", "Bakırcılar"],
    5: ["#2a9d8f", "Turkuaz Kıyı"], 6: ["#8e2a3b", "Bağ Evleri"], 7: ["#34508f", "Boğaz"], 8: ["#d4a73a", "Altın Tepe"], 9: ["#6b5a45", "Kervansaray"],
  };
  const SIMGE: Record<string, string> = { kapi: "🏰", kahya: "🎩", vergi: "📜", mahzen: "🗝️", somine: "🔥", muhafiz: "💂", kervansaray: "🐪" };
  const PIP: Record<number, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let odalar = $state<LobiOda[]>([]);
  let odaId = $state<number | null>(null);
  let oda = $state<Oda | null>(null);
  let sahip = $state(false);
  let mesgul = $state(false);
  let giris = $state(0);
  let turSiniri = $state(25);
  let zaman = $state(Date.now());
  let alindi = $state(Date.now());
  let secKare = $state<number | null>(null);
  // Piyonların ekrandaki yeri (kare kare yürütülür) ve zar sallanması.
  let gorsel = $state<number[]>([0, 0, 0, 0, 0, 0]);
  let zarGorsel = $state<[number, number]>([1, 1]);
  let salla = $state(false);
  let sonHamle = -1;

  const ben = $derived(oda?.ben ?? null);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (zaman - alindi)) : -1);
  const benimO = $derived(ben !== null && oda ? oda.oyuncular[ben] : null);
  const durduguKare = $derived(oda ? oda.tahta[oda.oyuncular[oda.sira].konum] : null);
  const tapu = $derived(oda && secKare !== null ? oda.tahta[secKare] : null);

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
  // Piyon karenin tahta ortasına bakan kenarında dursun (yazıyı kapatmasın); köşede alt yarıda.
  function kaydir(i: number): [number, number] {
    if (i % 7 === 0) return [0.42, 0.44];
    if (i < 7) return [0, -0.3];
    if (i < 14) return [0.3, 0];
    if (i < 21) return [0, 0.3];
    return [-0.3, 0];
  }
  const kenar = (i: number) => (i < 7 ? "alt" : i < 14 ? "sol" : i < 21 ? "ust" : "sag");
  const koseMi = (i: number) => i % 7 === 0;

  function hataGoster(e: unknown) {
    notify(String((e as Error).message ?? e), "coin");
  }

  let yuruZaman: ReturnType<typeof setInterval> | null = null;
  function piyonlariYurut(o: Oda) {
    const hedef = o.oyuncular.map((x) => x.konum);
    if (yuruZaman) clearInterval(yuruZaman);
    // Uzak (geri gitme, Mahzen) sıçramalar anında; ileri 12 kareye kadar adım adım.
    gorsel = gorsel.map((g, i) => {
      const fark = (hedef[i] - g + 28) % 28;
      return fark > 12 ? hedef[i] : g;
    });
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
      }
    }, 150);
  }

  function cevir(v: OdaCevap<Oda>) {
    altin = v.altin;
    if (!v.oda) {
      oda = null;
      odaId = null;
      sonHamle = -1;
      void listeYukle();
      return;
    }
    const ilk = oda === null;
    if (oda) {
      const [o, y] = [oda, v.oda];
      if (y.asama === "oyun" && y.ben !== null && y.sira === y.ben && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 200);
      if (y.asama === "bitti" && o.asama === "oyun" && y.ben !== null) ses(y.kazanan === y.ben ? "buyuk" : "kaybet", 200);
    }
    oda = v.oda;
    sahip = !!v.sahip;
    alindi = Date.now();
    if (ilk) {
      gorsel = v.oda.oyuncular.map((x) => x.konum);
      zarGorsel = v.oda.zar[0] ? v.oda.zar : [1, 1];
      sonHamle = v.oda.hamle_no;
      return;
    }
    if (v.oda.hamle_no !== sonHamle) {
      sonHamle = v.oda.hamle_no;
      salla = true;
      ses("zar");
      const son = v.oda.zar;
      let n = 0;
      const t = setInterval(() => {
        zarGorsel = [1 + Math.floor(Math.random() * 6), 1 + Math.floor(Math.random() * 6)];
        if (++n >= 7) {
          clearInterval(t);
          zarGorsel = son;
          salla = false;
          if (oda) piyonlariYurut(oda);
        }
      }, 70);
    } else if (!yuruZaman) {
      piyonlariYurut(v.oda);
    }
  }

  async function listeYukle() {
    try {
      const v = await odaListe("emlak");
      odalar = v.odalar;
      altin = v.altin;
      if (v.benim && v.benim_oyun === "emlak" && odaId === null) odaId = v.benim;
      baska = v.benim && v.benim_oyun && v.benim_oyun !== "emlak" ? { id: v.benim, oyun: v.benim_oyun } : null;
    } catch (e) {
      hataGoster(e);
    }
  }

  async function odaYukle() {
    if (odaId === null) return;
    try {
      cevir(await odaGetir<Oda>(odaId));
    } catch (e) {
      odaId = null;
      oda = null;
      hataGoster(e);
    }
  }

  async function yap(f: () => Promise<OdaCevap<Oda>>) {
    if (mesgul) return;
    mesgul = true;
    try {
      const v = await f();
      odaId = v.oda ? v.id : null;
      cevir(v);
    } catch (e) {
      hataGoster(e);
    } finally {
      mesgul = false;
    }
  }

  const yeni = () => yap(() => odaAc<Oda>("emlak", { giris, tur: turSiniri }));
  const katil = (id: number, yer: number | null) => yap(() => odaHamle<Oda>(id, "otur", yer === null ? {} : { yer }));
  const hamle = (eylem: string, ek: Record<string, unknown> = {}) => (odaId !== null ? yap(() => odaHamle<Oda>(odaId!, eylem, ek)) : undefined);
  function kalk() {
    if (oda?.asama === "oyun" && benimO && !benimO.iflas && !confirm("Oyun sürüyor: kalkarsan yerine bilgisayar oynar, girişin geri gelmez. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  onMount(() => {
    void listeYukle();
    const t = setInterval(() => (zaman = Date.now()), 250);
    const y = setInterval(() => {
      if (mesgul) return;
      if (odaId !== null) void odaYukle();
      else void listeYukle();
    }, 1000);
    return () => {
      clearInterval(t);
      clearInterval(y);
      if (yuruZaman) clearInterval(yuruZaman);
    };
  });

  $effect(() => {
    if (odaId !== null && !oda) void odaYukle();
  });
</script>

{#snippet zarYuzu(n: number)}
  <span class="zar" class:salla>{#each Array(9) as _, i (i)}<i class:var={PIP[n]?.includes(i)}></i>{/each}</span>
{/snippet}

{#if !oda}
  <section class="panel giris">
    <div class="tx">
      <h3 class="h2"><OyunSimge ad="emlak" boy={20} />Malikâne Emlak</h3>
      <span class="sub">2-6 kişilik mülk oyunu, kendi tahtamız ve kurallarımızla. Semtleri topla, grubu tamamlayınca köşk dik, kirayı topla. Vergiler Şömine Başı'ndaki kumbarada birikir; oraya gelen hepsini alır. Kâhya kartları sürpriz getirir. Tur sınırı dolunca en zengin kazanır.</span>
    </div>
  </section>
  <MasaLobisi {odalar} {baska} {git} kalkti={listeYukle} kece="lacivert" simge="emlak" {mesgul} yeniYazi="Emlak masası aç" yeniAlt="Giriş ve oyun uzunluğu" {yeni} {katil}>
    {#snippet ayarlar()}
      <div class="seg kucuk-seg">
        {#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayi(g)}</button>{/each}
      </div>
      <div class="seg kucuk-seg">
        {#each TURLAR as t (t)}<button aria-pressed={turSiniri === t} onclick={() => (turSiniri = t)}>{t} tur{t === 15 ? " · kısa" : t === 40 ? " · uzun" : ""}</button>{/each}
      </div>
    {/snippet}
  </MasaLobisi>
{:else}
  {@const o = oda}
  <div class="ust">
    <span class="sub">{o.giris ? `Giriş ${sayi(o.giris)} altın` : "Altınsız masa"} · {o.asama === "oyun" ? `${o.tur_no}/${o.tur_siniri}. tur` : `${o.tur_siniri} tur`}</span>
    <div class="acts">
      {#if sahip && o.asama !== "oyun"}
        <button class="btn ghost sm" disabled={mesgul || !o.bos_var} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !o.bot_var} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
      {/if}
      <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
    </div>
  </div>

  <div class="duzen">
    <section class="tahta">
      {#each o.tahta as k, i (i)}
        {@const p = yer(i)}
        {@const g = GRUP[k.grup]}
        <button
          class="kare {kenar(i)} {k.tur}"
          class:kose={koseMi(i)}
          class:secili={secKare === i}
          class:burada={o.asama === "oyun" && o.oyuncular[o.sira].konum === i}
          style:grid-row={p.r + 1}
          style:grid-column={p.c + 1}
          style:--g={g?.[0] ?? "transparent"}
          style:--sahip={k.sahip !== null ? RENK[k.sahip] : "transparent"}
          onclick={() => (secKare = secKare === i ? null : i)}
          title={k.ad}
        >
          {#if k.tur === "mulk"}<span class="serit"></span>{/if}
          {#if SIMGE[k.tur]}<span class="simge">{SIMGE[k.tur]}</span>{/if}
          <span class="kad">{k.ad}</span>
          {#if k.tur === "mulk" || k.tur === "kervansaray"}
            {#if k.sahip === null}<span class="fiyat">{sayi(k.fiyat)}</span>{:else}<span class="kira-yazi">Kira {sayi(k.kira)}</span>{/if}
          {:else if k.tur === "vergi"}<span class="fiyat">−{k.fiyat}</span>
          {:else if k.tur === "somine"}<span class="fiyat altin-y">{sayi(o.kumbara)}</span>
          {:else if k.tur === "kapi"}<span class="fiyat altin-y">+200</span>{/if}
          {#if k.seviye > 0}<span class="koskler">{k.seviye === 4 ? "🏯" : "⌂".repeat(k.seviye)}</span>{/if}
          {#if k.sahip !== null}<span class="bayrak"></span>{/if}
        </button>
      {/each}

      {#each o.oyuncular as x, i (i)}
        {#if x.oyunda && !x.iflas && x.koltuk}
          {@const p = yer(gorsel[i])}
          {@const ayni = o.oyuncular.filter((y, j) => j < i && y.oyunda && !y.iflas && gorsel[j] === gorsel[i]).length}
          {@const [dx, dy] = kaydir(gorsel[i])}
          <span class="piyon" class:sirada={o.sira === i} style:left="calc({orta(p.c)} - 12px + {dx} * (100% - 37px) / 8.7 + {(ayni % 3) * 10 - 10}px)" style:top="calc({orta(p.r)} - 12px + {dy} * (100% - 37px) / 8.7 + {Math.floor(ayni / 3) * 11}px)" style:--renk={RENK[i]} title={x.koltuk.ad}>
            {#if x.koltuk.bot}<b>{x.koltuk.ad[0]}</b>{:else}<Avatar kisi={{ id: x.koltuk.kullanici ?? `k${i}`, ad: x.koltuk.ad, avatar: x.koltuk.avatar }} boy={20} nokta={false} />{/if}
          </span>
        {/if}
      {/each}

      <div class="orta">
        <div class="arma">
          <svg viewBox="0 0 120 60" class="kale" aria-hidden="true"><path d="M5 58 V30 h8 v-8 h6 v8 h8 V18 h6 v-8 h6 v8 h6 V30 h8 v-8 h6 v8 h8 V14 l6 -8 l6 8 V30 h8 v-8 h6 v8 h8 V58 Z" /></svg>
          <b class="baslik">Malikâne Emlak</b>
        </div>
        <div class="zarlar">{@render zarYuzu(zarGorsel[0])}{@render zarYuzu(zarGorsel[1])}</div>
        {#if o.kart}<div class="kahya-kart"><span>🎩 Kâhya</span><p>{o.kart}</p></div>{/if}

        {#if o.asama === "bekliyor"}
          <div class="eylem">
            {#if sahip}
              <span class="sub small">En az 2 oyuncu; boş yerlere bilgisayar ekleyebilirsin.</span>
              <button class="btn" disabled={mesgul} onclick={() => hamle("basla")}><Icon name="play" size={15} />Oyunu başlat</button>
            {:else}<span class="sub small">Masayı açan kişinin başlatması bekleniyor</span>{/if}
          </div>
        {:else if o.asama === "bitti"}
          <div class="eylem bitis">
            <span class="taç">👑</span>
            <b>{o.kazanan !== null ? o.oyuncular[o.kazanan].koltuk?.ad : "—"} kazandı</b>
            {#if o.kazanan !== null && o.giris}<span class="kazanc">+{sayi(o.giris * o.oyuncular.filter((x) => x.oyunda).length)} altın</span>{/if}
            {#if sahip}<button class="btn sm" disabled={mesgul} onclick={() => hamle("basla")}><Icon name="replay" size={14} />Yeni oyun</button>{/if}
          </div>
        {:else if siram}
          <div class="eylem">
            <span class="sende">Sıra sende · {Math.ceil(kalan / 1000)} sn</span>
            {#if o.faz === "zar"}
              {#if benimO && benimO.mahzen > 0}
                <span class="sub small">Mahzen'desin ({benimO.mahzen}. deneme): çift at, kefalet öde ya da anahtarı kullan.</span>
                <div class="acts">
                  <button class="btn ghost sm" disabled={mesgul || benimO.para < 50} onclick={() => hamle("kefalet")}>Kefalet (50)</button>
                  {#if benimO.anahtar}<button class="btn ghost sm" disabled={mesgul} onclick={() => hamle("anahtar")}>🗝️ Anahtar</button>{/if}
                </div>
              {/if}
              <button class="btn buyuk" disabled={mesgul || salla} onclick={() => hamle("zar")}>🎲 Zar at</button>
            {:else if o.faz === "karar" && durduguKare}
              <span class="soru"><b>{durduguKare.ad}</b> boşta: {sayi(durduguKare.fiyat)} akçeye alınsın mı?</span>
              <div class="acts">
                <button class="btn" disabled={mesgul || (benimO?.para ?? 0) < durduguKare.fiyat} onclick={() => hamle("al")}><Icon name="check" size={14} />Satın al</button>
                <button class="btn ghost" disabled={mesgul} onclick={() => hamle("gec")}>Geç</button>
              </div>
            {:else}
              <span class="sub small">{o.insa_edilebilir.length ? "Grubu tamamladığın semtlere köşk dikebilirsin (kareye tıkla)." : "İstersen mülklerine bak; sonra sırayı bitir."}</span>
              <button class="btn" disabled={mesgul} onclick={() => hamle("bitir")}><Icon name="next" size={14} />Sırayı bitir</button>
            {/if}
          </div>
        {:else}
          <div class="eylem">
            <span class="sub">Sırada <b>{o.oyuncular[o.sira].koltuk?.ad}</b>{o.faz === "karar" && durduguKare ? ` · ${durduguKare.ad} için düşünüyor` : ""}</span>
          </div>
        {/if}
        {#if o.olaylar.length}<div class="olay-son">{o.olaylar[0]}</div>{/if}
      </div>
    </section>

    <aside class="yan">
      <section class="panel oyuncular">
        {#each o.oyuncular as x, i (i)}
          {#if x.koltuk && (x.oyunda || o.asama !== "oyun")}
            <div class="oyuncu" class:sirada={o.asama === "oyun" && o.sira === i} class:iflas={x.iflas} style:--renk={RENK[i]}>
              <span class="tas-renk"></span>
              {#if x.koltuk.bot}<span class="bot">🤖</span>{:else}<Avatar kisi={{ id: x.koltuk.kullanici ?? `k${i}`, ad: x.koltuk.ad, avatar: x.koltuk.avatar }} boy={30} nokta={false} />{/if}
              <div class="o-tx">
                <b>{x.koltuk.ad}{x.koltuk.ben ? " (sen)" : ""}</b>
                <span>{#if x.iflas}İflas{:else if o.asama === "bekliyor"}Hazır{:else}{sayi(x.para)} akçe · {x.mulk} mülk{x.mahzen ? " · Mahzen" : ""}{x.anahtar ? " · 🗝️" : ""}{/if}</span>
              </div>
              {#if o.asama !== "bekliyor"}<b class="servet" title="Servet (para + mülk + köşk)">{sayi(x.servet)}</b>{/if}
              {#if o.asama === "oyun" && o.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / (x.koltuk.bot ? 1300 : 30000)) * 100)}%"></span>{/if}
            </div>
          {/if}
        {/each}
      </section>

      {#if tapu && secKare !== null}
        {@const g = GRUP[tapu.grup]}
        <section class="panel tapu" style:--g={g?.[0] ?? "var(--gold-dim)"}>
          <header><small>{g?.[1] ?? "Tahta karesi"}</small><b>{tapu.ad}</b></header>
          {#if tapu.tur === "mulk"}
            <div class="satir"><span>Fiyat</span><b>{sayi(tapu.fiyat)}</b></div>
            {#each ["Kira", "Grup tamsa", "1 köşk", "2 köşk", "3 köşk", "Konak"] as ad, j (j)}
              {@const deger = j === 0 ? tapu.kiralar[0] : j === 1 ? tapu.kiralar[0] * 2 : tapu.kiralar[j - 1]}
              <div class="satir" class:aktif={tapu.sahip !== null && tapu.kira === deger}><span>{ad}</span><b>{sayi(deger)}</b></div>
            {/each}
            <div class="satir"><span>Köşk bedeli</span><b>{sayi(tapu.insa)}</b></div>
          {:else if tapu.tur === "kervansaray"}
            <div class="satir"><span>Fiyat</span><b>{sayi(tapu.fiyat)}</b></div>
            <div class="satir"><span>Bir kervansaray</span><b>40</b></div>
            <div class="satir"><span>İkisi de</span><b>100</b></div>
          {:else}
            <p class="sub small">{tapu.tur === "kahya" ? "Kâhya kartı çekilir: ödül, ceza ya da yolculuk." : tapu.tur === "vergi" ? `${tapu.fiyat} akçe ödenir; para Şömine Başı'ndaki kumbaraya gider.` : tapu.tur === "somine" ? `Gelen kumbarayı alır (şu an ${sayi(o.kumbara)}).` : tapu.tur === "muhafiz" ? "Muhafız seni Mahzen'e gönderir." : tapu.tur === "mahzen" ? "Mahzen: çift atarak, 50 kefaletle ya da anahtarla çıkılır." : "Buradan her geçişte 200 akçe."}</p>
          {/if}
          {#if tapu.sahip !== null}<div class="satir"><span>Sahibi</span><b style:color={RENK[tapu.sahip]}>{o.oyuncular[tapu.sahip].koltuk?.ad}</b></div>{/if}
          {#if siram}
            <div class="acts">
              {#if o.insa_edilebilir.includes(secKare)}<button class="btn sm" disabled={mesgul} onclick={() => hamle("insa", { kare: secKare })}>🏰 Köşk dik ({sayi(tapu.insa)})</button>{/if}
              {#if o.satilabilir.includes(secKare)}<button class="btn ghost sm" disabled={mesgul} onclick={() => hamle("sat", { kare: secKare })}>{tapu.seviye > 0 ? `Köşk sat (+${sayi(Math.floor(tapu.insa / 2))})` : `Bankaya sat (+${sayi(Math.floor(tapu.fiyat / 2))})`}</button>{/if}
            </div>
          {/if}
        </section>
      {:else}
        <section class="panel ipucu-k"><span class="sub small">Bir kareye tıkla: tapusunu, kiralarını ve (sıra sendeyse) köşk dikme / satma seçeneklerini gör.</span></section>
      {/if}

      {#if o.olaylar.length > 1}
        <section class="panel olaylar">{#each o.olaylar.slice(1) as y, i (i)}<span>{y}</span>{/each}</section>
      {/if}
    </aside>
  </div>
{/if}

<style>
  .giris { display: flex; align-items: center; gap: 14px; }
  .giris .tx { display: flex; flex-direction: column; gap: 4px; }
  .h2 { display: flex; align-items: center; gap: 8px; }
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: center; }
  .kucuk-seg { justify-content: center; flex-wrap: wrap; }
  .kucuk-seg button { padding: 4px 9px; font-size: 12px; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .duzen { display: grid; justify-content: center; grid-template-columns: minmax(0, clamp(460px, calc(100vh - 100px), 860px)) minmax(240px, 420px); gap: 16px; align-items: start; }

  .tahta {
    position: relative; display: grid; grid-template-columns: minmax(0, 1.35fr) repeat(6, minmax(0, 1fr)) minmax(0, 1.35fr); grid-template-rows: minmax(0, 1.35fr) repeat(6, minmax(0, 1fr)) minmax(0, 1.35fr);
    gap: 3px; aspect-ratio: 1; padding: 8px; border-radius: 22px; width: 100%;
    background: linear-gradient(135deg, #5a3b1e, #3d2510); box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.35), 0 16px 36px rgba(0, 0, 0, 0.5);
  }
  .kare {
    position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; padding: 4px 3px; min-width: 0; overflow: hidden;
    border: none; border-radius: 6px; cursor: pointer; color: var(--text);
    background: linear-gradient(180deg, #2d3137, #23262b); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.05);
    transition: transform 0.12s, box-shadow 0.15s;
  }
  .kare:hover { box-shadow: inset 0 0 0 1.5px var(--gold-dim); z-index: 2; }
  .kare.secili { box-shadow: inset 0 0 0 2px var(--gold-glow), 0 0 14px rgba(240, 216, 120, 0.4); z-index: 3; }
  .kare.burada { box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.5); }
  .kare.kose { background: radial-gradient(circle at 50% 40%, #3a3022, #24201a); }
  .serit { position: absolute; background: var(--g); }
  .kare.alt:not(.kose) { padding-top: 22%; }
  .kare.ust:not(.kose) { padding-bottom: 22%; }
  .kare.sol:not(.kose) { padding-right: 20%; }
  .kare.sag:not(.kose) { padding-left: 20%; }
  .alt .serit { top: 0; left: 0; right: 0; height: 22%; }
  .ust .serit { bottom: 0; left: 0; right: 0; height: 22%; }
  .sol .serit { right: 0; top: 0; bottom: 0; width: 18%; }
  .sag .serit { left: 0; top: 0; bottom: 0; width: 18%; }
  .simge { font-size: clamp(14px, 2.2vw, 24px); line-height: 1; }
  .kose .simge { font-size: clamp(20px, 3vw, 32px); }
  .kad { font-size: clamp(8.5px, 1.05vw, 11.5px); font-weight: 700; line-height: 1.1; text-align: center; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .fiyat, .kira-yazi { font-size: clamp(8px, 0.95vw, 10.5px); color: var(--muted); font-weight: 600; }
  .kira-yazi { color: #cfe3d5; }
  .altin-y { color: var(--gold-glow); font-weight: 800; }
  .koskler { position: absolute; top: 24%; right: 4px; font-size: 11px; color: #9be0b5; letter-spacing: -1px; }
  .bayrak { position: absolute; bottom: 0; left: 0; right: 0; height: 4px; background: var(--sahip); box-shadow: 0 0 6px var(--sahip); }
  .ust .bayrak { top: 0; bottom: auto; }

  .piyon {
    position: absolute; z-index: 6; width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; pointer-events: none;
    background: var(--renk); box-shadow: 0 0 0 2px #14161a, 0 0 0 4px var(--renk), 0 4px 8px rgba(0, 0, 0, 0.6);
    transition: left 0.14s ease-out, top 0.14s ease-out;
  }
  .piyon b { font-size: 12px; color: #14161a; }
  .piyon.sirada { animation: zipla 0.9s ease-in-out infinite; z-index: 7; }

  .orta {
    grid-row: 2 / 8; grid-column: 2 / 8; position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
    border-radius: 14px; padding: 12px; overflow: hidden; text-align: center;
    background: radial-gradient(ellipse at 50% 40%, #24477e, #142a4d 70%, #0c1a33); box-shadow: inset 0 0 40px rgba(0, 0, 0, 0.5), inset 0 0 0 1.5px rgba(227, 194, 112, 0.3);
  }
  .arma { display: flex; flex-direction: column; align-items: center; gap: 2px; }
  .kale { width: 110px; fill: rgba(227, 194, 112, 0.22); }
  .baslik { font: 800 clamp(16px, 2.4vw, 26px) var(--f-display); color: var(--gold-glow); letter-spacing: 0.04em; text-shadow: 0 2px 8px rgba(0, 0, 0, 0.6); }
  .zarlar { display: flex; gap: 12px; }
  .zar {
    width: 44px; height: 44px; padding: 6px; border-radius: 10px; display: grid; grid-template-columns: repeat(3, 1fr); grid-template-rows: repeat(3, 1fr);
    background: linear-gradient(145deg, #fffdf7, #e9e2cf); box-shadow: 0 4px 0 #bfb59b, 0 8px 14px rgba(0, 0, 0, 0.5);
  }
  .zar.salla { animation: salla 0.14s linear infinite; }
  .zar i { width: 8px; height: 8px; border-radius: 50%; place-self: center; }
  .zar i.var { background: #1b1d22; box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.3); }
  .kahya-kart {
    max-width: 320px; padding: 10px 14px; border-radius: 12px; background: linear-gradient(180deg, #f6eed8, #e8dcbc); color: #2b2214;
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.5); transform: rotate(-1.5deg); animation: belir 0.35s ease-out;
  }
  .kahya-kart span { font: 800 11px var(--f-display); letter-spacing: 0.08em; text-transform: uppercase; color: #7a5a24; }
  .kahya-kart p { margin: 4px 0 0; font-size: 13px; line-height: 1.35; }
  .eylem { display: flex; flex-direction: column; align-items: center; gap: 8px; max-width: 360px; }
  .sende { color: var(--gold-glow); font-weight: 800; }
  .soru { color: #e9eef7; }
  .btn.buyuk { padding: 12px 26px; font-size: 16px; }
  .bitis b { font: 800 20px var(--f-display); color: var(--gold-glow); }
  .taç { font-size: 32px; }
  .kazanc { color: #8fe0b4; font-weight: 800; }
  .olay-son { font-size: 12px; color: rgba(233, 238, 247, 0.75); max-width: 90%; }

  .yan { display: flex; flex-direction: column; gap: 12px; }
  .oyuncular { display: flex; flex-direction: column; gap: 6px; padding: 10px; }
  .oyuncu { position: relative; display: flex; align-items: center; gap: 9px; padding: 8px 10px 8px 14px; border-radius: 12px; background: var(--coal-2); overflow: hidden; border: 1px solid transparent; }
  .oyuncu.sirada { border-color: var(--gold); box-shadow: 0 0 12px rgba(227, 194, 112, 0.3); }
  .oyuncu.iflas { opacity: 0.45; filter: grayscale(0.8); }
  .tas-renk { position: absolute; left: 0; top: 0; bottom: 0; width: 5px; background: var(--renk); }
  .bot { font-size: 22px; width: 30px; text-align: center; }
  .o-tx { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .o-tx b { font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .o-tx span { font-size: 12px; color: var(--muted); }
  .servet { color: var(--gold-glow); font-family: var(--f-display); }
  .sure { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--gold); transition: width 0.25s linear; }
  .tapu { display: flex; flex-direction: column; gap: 4px; padding: 0 0 12px; overflow: hidden; }
  .tapu header { display: flex; flex-direction: column; align-items: center; padding: 10px; background: var(--g); color: #fff; text-shadow: 0 1px 3px rgba(0, 0, 0, 0.5); margin-bottom: 6px; }
  .tapu header small { font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; opacity: 0.9; }
  .tapu header b { font: 800 17px var(--f-display); }
  .tapu .satir { display: flex; justify-content: space-between; padding: 2px 14px; font-size: 13px; }
  .tapu .satir span { color: var(--muted); }
  .tapu .satir.aktif { background: rgba(227, 194, 112, 0.12); }
  .tapu .satir.aktif b { color: var(--gold-glow); }
  .tapu p { padding: 0 14px; }
  .tapu .acts { margin-top: 6px; padding: 0 12px; }
  .olaylar { display: flex; flex-direction: column; gap: 3px; font-size: 12.5px; color: var(--muted); max-height: 220px; overflow: auto; }

  @keyframes zipla { 50% { transform: translateY(-5px); } }
  @keyframes salla { 25% { transform: rotate(-12deg) translateY(-2px); } 75% { transform: rotate(12deg) translateY(1px); } }
  @keyframes belir { from { opacity: 0; transform: rotate(-1.5deg) scale(0.94); } }
  @media (max-width: 1000px) {
    .duzen { grid-template-columns: 1fr; }
  }
</style>
