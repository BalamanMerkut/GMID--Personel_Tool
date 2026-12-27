<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Poker: oyuna girince doğrudan masa açılır (açık masa varsa izleyerek, yoksa boş masa); oturmaya orada karar
  // verilir. Masa ayarları ve açık masalar yandaki paneldedir, masanın üstünü kapatmaz. Arkadaşlarla Texas Hold'em, öğretici. Hepsi sunucuda oynanır;
  // masa açıkken 1,5 saniyede bir yenilenir.
  import { onMount, untrack } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Kart from "./Kart.svelte";
  import Bilgi from "../Bilgi.svelte";
  import Switch from "../Switch.svelte";
  import Cagir from "./Cagir.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import MasaYani from "./MasaYani.svelte";
  import PokerOgretici from "./PokerOgretici.svelte";
  import { kisa, type LobiOda } from "../../salon-oda";
  import { istek } from "../../social.svelte";
  import { getJson, setJson } from "../../settings.svelte";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";
  import { masadayim } from "../../siram";

  let { altin = $bindable(0), masaNo = null }: { altin: number; masaNo?: number | null } = $props();

  type Oyuncu = {
    ad: string; avatar: string | null; bot: boolean; kullanici: string | null; yigin: number; bu_tur: number;
    cekildi: boolean; hepsi: boolean; son: string | null; kartlar: (number | null)[]; dagitici: boolean; sira: boolean; ben: boolean;
  };
  type Masa = {
    oyuncular: Oyuncu[]; ortak: number[]; pot: number; asama: number; kucuk: number; buyuk: number; en_yuksek: number;
    odenecek: number; min_artis: number; maks: number; olaylar: string[]; sonuc: { ad: string; miktar: number; el: string | null }[];
    el_no: number; siram: boolean; kalan_sure: number; sonraki_el: number;
    /** Masayı açan ipuçlarını kapattıysa false. */
    ipucu_acik?: boolean;
    ipucu: { sans: number; oneri: string; ton: "iyi" | "orta" | "kotu"; el: string } | null;
  };
  type Liste = { id: number; sahip: string; kucuk: number; buyuk: number; oyuncular: { ad: string; avatar: string | null; bot: boolean; kullanici?: string | null }[]; oynaniyor: boolean; ipucu?: boolean };

  const KORLER = [5, 25, 100, 500];
  const ASAMA = ["Kartlar dağıtıldı", "Flop", "Turn", "River", "El bitti"];
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let masalar = $state<Liste[]>([]);
  let masaId = $state<number | null>(null);
  /** Ekran kapandıktan sonra gelen son cevap "masaya bakıyor" saydırmasın. */
  let ekranda = true;
  let masa = $state<Masa | null>(null);
  let sahip = $state(false);
  let ogretici = $state(false);
  let ipuclari = $state(getJson("poker.ipucu", true));
  let mesgul = $state(false);
  let kor = $state(5);
  let alis = $state(1000);
  /** Açacağım masada ipuçları olsun mu. */
  let ipucuAcik = $state(getJson("poker.masaIpucu", true));
  /** Başkasının masasına getireceğim fiş. */
  let otururken = $state(0);
  let artis = $state(0);
  let zaman = $state(Date.now());
  let alindi = $state(Date.now());
  let ilk = $state(true);
  /** Otururken açılan masalar listesi (ayaktayken hep görünür). */
  let listeAcik = $state(false);
  /** Masa kendisi seçilsin mi (ilk açılış, masadan kalkınca). */
  let sec = true;
  /** Davetten ya da "Açık masalar"dan gelinen masa. */
  let istenen = untrack(() => masaNo);

  const ben = $derived(masa?.oyuncular.find((o) => o.ben) ?? null);
  // Liste satırları: 6 koltuk, boşlar kesik çizgi.
  const lobi = $derived<LobiOda[]>(
    masalar.map((m) => ({
      id: m.id, sahip: m.sahip, alt: `Körler ${sayi(m.kucuk)}/${sayi(m.buyuk)}`, not: m.ipucu === false ? "İpuçları kapalı" : undefined,
      durum: m.oynaniyor ? "El oynanıyor" : "Bekliyor", oynaniyor: m.oynaniyor,
      koltuklar: Array.from({ length: 6 }, (_, i) => m.oyuncular[i] ?? null),
    })),
  );
  const kalan = $derived(masa ? Math.max(0, masa.kalan_sure - (zaman - alindi)) : 0);
  const sonrakiEl = $derived(masa && masa.sonraki_el >= 0 ? Math.max(0, masa.sonraki_el - (zaman - alindi)) : -1);

  /** Koltuğun oval masadaki yeri (yüzde): ben hep altta ortada, ötekiler sıra yönünde; `f`: önündeki fişler. */
  function yer(i: number, hepsi: Oyuncu[]) {
    const n = hepsi.length;
    const a = Math.PI / 2 + ((i - Math.max(0, hepsi.findIndex((o) => o.ben)) + n) % n) * ((2 * Math.PI) / n);
    const [c, s] = [Math.cos(a), Math.sin(a)];
    // Hediye çuhanın üstünde, oyuncunun solunda durur (tepede fişin öbür yanında).
    const h = a + (s < 0 && Math.abs(c) < 0.2 ? -0.36 : 0.36);
    const [hc, hs] = [Math.cos(h), Math.sin(h)];
    return { hx: 50 + 29 * hc, hy: 46 + 27 * hs, x: 50 + 39 * c, y: 47 + (s > 0 ? 39 : 36) * s, fx: 50 + 24 * c + (Math.abs(c) < 0.2 ? 11 : 0), fy: 46 + 20 * s };
  }

  function hataGoster(e: unknown) {
    notify(String((e as Error).message ?? e), "coin");
  }

  async function listeYukle() {
    try {
      const v = await istek<{ masalar: Liste[]; benim: number | null }>("GET", "/api/poker");
      masalar = v.masalar;
      if (v.benim && masaId === null) masaId = v.benim;
      else if (istenen !== null && v.masalar.some((m) => m.id === istenen)) masaId = istenen;
      else if (istenen !== null) notify("O masa kapanmış", "users");
      istenen = null;
      if (masaId !== null) sec = false;
      if (masaId === null && sec) masaId = v.masalar.find((m) => m.oyuncular.length < 6)?.id ?? null;
      sec = false;
    } catch (e) {
      if (ilk) hataGoster(e);
    } finally {
      ilk = false;
    }
  }

  function yaz(v: { id: number; masa: Masa | null; sahip?: boolean; altin: number }) {
    altin = v.altin;
    if (!v.masa) {
      masa = null;
      masaId = null;
      sec = true;
      void listeYukle();
      return;
    }
    const yeniSira = v.masa.siram && !masa?.siram;
    if (masa) {
      const [o, y] = [masa, v.masa];
      if (y.ortak.length > o.ortak.length || (y.el_no !== o.el_no && y.asama === 0)) [0, 110, 220].forEach((t) => ses("kart", t));
      else if (y.pot > o.pot) ses("fis");
      if (y.asama === 4 && o.asama !== 4 && y.sonuc.some((s) => s.ad === y.oyuncular.find((k) => k.ben)?.ad)) ses("kazan", 300);
      else if (yeniSira) ses("sira", 250);
    }
    masa = v.masa;
    if (ekranda) masadayim(`poker-${v.id}`);
    sahip = !!v.sahip;
    alindi = Date.now();
    if (yeniSira) artis = v.masa.min_artis;
  }

  async function masaYukle() {
    const id = masaId;
    if (id === null) return;
    try {
      const v = await istek<Parameters<typeof yaz>[0]>("GET", `/api/poker/${id}`);
      if (id === masaId && !mesgul) yaz(v);
    } catch (e) {
      if (id !== masaId) return;
      if (ben) hataGoster(e);
      masa = null;
      masaId = null;
      sec = true;
      void listeYukle();
    }
  }

  async function hamle(eylem: string, miktar = 0) {
    if (masaId === null) return;
    mesgul = true;
    try {
      yaz(await istek("POST", `/api/poker/${masaId}`, { eylem, miktar }));
    } catch (e) {
      hataGoster(e);
    } finally {
      mesgul = false;
    }
  }

  async function masaAc(pratik = false) {
    mesgul = true;
    try {
      const v = await istek<{ id: number; masa: Masa; sahip: boolean; altin: number }>("POST", "/api/poker", { kucuk: kor, alis, ipucu: pratik || ipucuAcik });
      bak(v.id);
      yaz(v);
      if (pratik) {
        for (let i = 0; i < 3; i++) await hamle("bot_ekle");
        await hamle("basla");
        ipuclari = true;
      }
    } catch (e) {
      hataGoster(e);
    } finally {
      mesgul = false;
    }
  }

  function bak(id: number | null) {
    masa = null;
    masaId = id;
    sec = false;
    listeAcik = false;
    otururken = 0;
  }

  async function otur(m: { id: number; buyuk: number }) {
    if (masaId !== m.id) bak(m.id);
    const [en_az, en_cok] = alisSinir(m.buyuk);
    if (en_cok < en_az) {
      return notify(`Bu masaya oturmak için en az ${sayi(en_az)} altın gerekli`, "coin");
    }
    await hamle("otur", Math.min(Math.max(en_az, otururken || m.buyuk * 100), en_cok));
    listeAcik = false;
  }

  function pratikAc() {
    ogretici = false;
    kor = 5;
    alis = Math.min(1000, Math.max(400, altin));
    void masaAc(true);
  }

  function kalk() {
    if (masa && masa.asama < 4 && ben && !ben.cekildi && !confirm("El sürüyor: kalkarsan bu ele koyduğun fişler gider. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  // Masaya göre alış sınırları (40-200 büyük kör, altınınla sınırlı).
  const alisSinir = (buyuk: number) => [buyuk * 40, Math.min(buyuk * 200, altin)] as const;

  const yeniMasa = () =>
    alis >= kor * 80 && alis <= kor * 400 && alis <= altin ? void masaAc(false) : notify(alis > altin ? `Altının yetmiyor (${sayi(altin)})` : "Fiş miktarı sınırların dışında", "coin");
  const korFisi: Record<number, string> = { 5: "beyaz", 25: "kirmizi", 100: "mavi", 500: "mor" };

  onMount(() => {
    let tur = 0;
    void listeYukle();
    const t = setInterval(() => {
      zaman = Date.now();
    }, 250);
    const y = setInterval(() => {
      if (masaId !== null && !mesgul) void masaYukle();
      if (masaId === null || ((listeAcik || !ben) && ++tur % 2 === 0)) void listeYukle();
    }, 1500);
    return () => {
      ekranda = false;
      masadayim(null);
      clearInterval(t);
      clearInterval(y);
    };
  });

  $effect(() => {
    if (masaId !== null && !masa) void masaYukle();
  });
  $effect(() => {
    // Kör değişince alışı 100 büyük köre çek.
    alis = Math.min(kor * 200, Math.max(kor * 80, Math.min(altin, kor * 200)));
  });
</script>

{#if ogretici}<PokerOgretici kapat={() => (ogretici = false)} pratik={pratikAc} />{/if}

{#snippet fisSecimi(deger: number, enAz: number, enCok: number, adim: number, degis: (n: number) => void)}
  {@const ust = Math.min(enCok, Math.max(altin, enAz))}
  <div class="ayar">
    <span class="ayar-ad">Masaya getireceğin fiş<Bilgi>Altınından alınır; masadan kalkınca kalan fişin altınına döner.</Bilgi></span>
    <div class="fis-kutu">
      <span class="yiginlar" aria-hidden="true">{#each ["kirmizi", "mavi", "beyaz"] as r, i (r)}<span class="kule">{#each Array(Math.max(1, Math.round(((deger - enAz) / Math.max(1, enCok - enAz)) * (6 - i)) + 2 - (i > 1 ? 1 : 0))) as _, j (j)}<i class={r}></i>{/each}</span>{/each}</span>
      <span class="fis-tx"><b class="tnum">{sayi(deger)}</b><small>Altının {sayi(altin)}</small></span>
    </div>
    <input class="kaydirac" type="range" min={enAz} max={ust} step={adim} value={deger} disabled={altin < enAz} oninput={(e) => degis(Number(e.currentTarget.value))} aria-label="Masaya getireceğin fiş" />
    <span class="uclar"><span>{sayi(enAz)}</span><span>{sayi(ust)}</span></span>
    {#if altin < enAz}<AltinAz gerek={enAz} {altin} />{/if}
  </div>
{/snippet}

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Masa büyüklüğü<Bilgi>Körler: her elde iki kişinin sırayla koyduğu zorunlu küçük bahis. Yeni başlıyorsan en küçüğünü seç.</Bilgi></span>
    <div class="korler">
      {#each KORLER as k (k)}<button aria-pressed={kor === k} onclick={() => (kor = k)} title="Körler {sayi(k)}/{sayi(k * 2)}"><span class="kor-fis {korFisi[k]}">{kisa(k)}</span><small>{sayi(k)}/{sayi(k * 2)}</small></button>{/each}
    </div>
  </div>
  {@render fisSecimi(alis, kor * 80, kor * 400, kor * 2, (n) => (alis = n))}
  <div class="ayar satir">
    <span class="ayar-ad">İpuçları<Bilgi>Kapatırsan bu masada kimse kazanma şansını ve öneriyi görmez. Sonradan el aralarında değiştirebilirsin.</Bilgi></span>
    <Switch checked={ipucuAcik} label="Bu masada ipuçları" onchange={(v) => { ipucuAcik = v; void setJson("poker.masaIpucu", v); }} />
  </div>
{/snippet}

{#snippet oturAyari()}
  {#if masa}
    {@const [enAz] = alisSinir(masa.buyuk)}
    {@render fisSecimi(Math.min(Math.max(enAz, otururken || masa.buyuk * 100), Math.max(enAz, Math.min(altin, masa.buyuk * 200))), enAz, masa.buyuk * 200, masa.buyuk, (n) => (otururken = n))}
    {#if masa.ipucu_acik === false}<span class="ipucu-yok"><Icon name="eyeoff" size={14} />Bu masada ipuçları kapalı</span>{/if}
  {/if}
{/snippet}

{#snippet ek()}
  <button class="btn ghost" disabled={mesgul || altin < 400} onclick={pratikAc} title="3 bilgisayar oyuncusuyla, ipuçları açık"><Icon name="play" size={14} />Bilgisayarla pratik yap</button>
{/snippet}

<div class="masa-duzen" class:yanli={!ben || listeAcik}>
  <div class="masa-ana">
{#if !masa && (ilk || masaId !== null)}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else if !masa}
  <div class="ust">
    <span class="sub">Texas Hold'em · 2-6 kişi</span>
    <button class="btn ghost sm" onclick={() => (ogretici = true)}><Icon name="book" size={14} />Nasıl oynanır?</button>
  </div>
  <section class="salon-masa">
    <div class="cuha"></div>
    {#each Array(6) as _, i (i)}
      {@const a = Math.PI / 2 + (i * Math.PI) / 3}
      <button class="koltuk bos-koltuk" style:left="{50 + 39 * Math.cos(a)}%" style:top="{47 + (Math.sin(a) > 0 ? 39 : 36) * Math.sin(a)}%" disabled={mesgul} onclick={yeniMasa} aria-label="Masayı aç, bu koltuğa otur" title="Masayı aç, bu koltuğa otur"><Icon name="plus" size={20} /></button>
    {/each}
    <div class="orta">
      <div class="kartlar">{#each [0, 1, 2, 3, 4] as i (i)}<span class="bos-kart"></span>{/each}</div>
      <span class="bos-yazi">Boş bir koltuğa bas ya da açık bir masa seç</span>
    </div>
  </section>
{:else}
  {@const m = masa}
  <div class="ust">
    <span class="sub">Körler {sayi(m.kucuk)}/{sayi(m.buyuk)} · {m.el_no > 0 ? `${m.el_no}. el · ${ASAMA[m.asama]}` : "Başlamadı"}</span>
    <div class="acts">
      {#if m.ipucu_acik === false}<span class="ipucu-yok"><Icon name="eyeoff" size={14} />Bu masada ipuçları kapalı</span>
      {:else if ben}<label class="ipucu-anahtar"><input type="checkbox" bind:checked={ipuclari} onchange={() => void setJson("poker.ipucu", ipuclari)} />İpuçları</label>{/if}
      <button class="btn ghost sm" onclick={() => (ogretici = true)}><Icon name="book" size={14} />Kurallar</button>
      {#if ben}
        {#if masaId !== null && m.oyuncular.length < 6}<Cagir oyun="poker" id={masaId} oturan={m.oyuncular.map((x) => x.kullanici)} />{/if}
        {#if masaId !== null}<Hediyeler oyun="poker" id={masaId} oturan={m.oyuncular} bind:altin />{/if}
        {#if masaId !== null}<Tepkiler oyun="poker" id={masaId} oturan={m.oyuncular.map((x) => x.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={listeAcik} onclick={() => { listeAcik = !listeAcik; if (listeAcik) void listeYukle(); }}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <section class="salon-masa">
    <div class="cuha"></div>
    {#each m.oyuncular as o, i (i)}
      {@const y = yer(i, m.oyuncular)}
      <MasaHediye kisi={o.kullanici} ad={o.ad} boy={48} stil="position:absolute;translate:-50% -50%;left:{y.hx}%;top:{y.hy}%" />
      {#if o.bu_tur > 0}<span class="fis" style:left="{y.fx}%" style:top="{y.fy}%"><i></i>{sayi(o.bu_tur)}</span>{/if}
      <div class="koltuk" data-koltuk={o.kullanici ?? undefined} class:sira={o.sira} class:cekildi={o.cekildi} class:ben={o.ben} class:kazandi={m.asama === 4 && m.sonuc.some((x) => x.ad === o.ad)} style:left="{y.x}%" style:top="{y.y}%">
        <div class="kk">{#each o.kartlar as k, j (j)}<Kart kart={k} boy={o.ben ? 54 : 36} soluk={o.cekildi} />{/each}</div>
        <div class="kim">
          <span class="yuz" style:--p="{o.sira ? Math.min(100, (kalan / 30000) * 100) : 0}%">
            {#if o.bot}<span class="bot-yuz">🤖</span>{:else}<Avatar kisi={{ id: o.kullanici ?? String(i), ad: o.ad, avatar: o.avatar }} boy={38} nokta={false} />{/if}
            {#if o.dagitici}<span class="d" title="Dağıtıcı">D</span>{/if}
          </span>
          <div class="kim-tx"><b>{o.ad}</b><span class="tnum">{o.hepsi ? "Hepsi ortada" : `${sayi(o.yigin)} fiş`}</span></div>
        </div>
        {#if o.son}<span class="balon">{o.son}</span>{/if}
      </div>
    {/each}
    <div class="orta">
      <b class="pot tnum"><Icon name="coin" size={16} />Pot {sayi(m.pot)}</b>
      <div class="kartlar">
        {#each [0, 1, 2, 3, 4] as i (i)}
          {#if m.ortak[i] !== undefined}<Kart kart={m.ortak[i]} boy={58} />{:else}<span class="bos-kart"></span>{/if}
        {/each}
      </div>
      {#if m.asama === 4 && m.sonuc.length}
        <div class="sonuc">{#each m.sonuc as s (s.ad)}<span><b>{s.ad}</b> +{sayi(s.miktar)}{s.el ? ` · ${s.el}` : ""}</span>{/each}</div>
      {/if}
    </div>
    <div class="olaylar">{#each m.olaylar.slice(-5) as o, i (i)}<span>{o}</span>{/each}</div>
    {#if ipuclari && m.ipucu}
      <div class="ipucu {m.ipucu.ton}">
        <span class="sub small">{m.ipucu.el}</span>
        <b class="yuzde">%{m.ipucu.sans}</b>
        <p>{m.ipucu.oneri}</p>
      </div>
    {/if}
  </section>

  {#if m.siram && ben}
    <section class="panel kontroller">
      {#if m.odenecek > 0}
        <button class="btn ghost" disabled={mesgul} onclick={() => hamle("cekil")}>Çekil</button>
        <button class="btn" disabled={mesgul} onclick={() => hamle("gor")}>Gör {sayi(m.odenecek)}</button>
      {:else}
        <button class="btn" disabled={mesgul} onclick={() => hamle("gor")}>Kontrol</button>
      {/if}
      {#if m.maks > m.en_yuksek && m.maks > m.odenecek + ben.bu_tur}
        <div class="artir">
          <input type="range" min={m.min_artis} max={m.maks} step={m.buyuk} bind:value={artis} />
          <div class="seg">
            <button onclick={() => (artis = Math.min(m.maks, Math.max(m.min_artis, m.en_yuksek + Math.floor(m.pot / 2))))}>½ pot</button>
            <button onclick={() => (artis = Math.min(m.maks, Math.max(m.min_artis, m.en_yuksek + m.pot)))}>Pot</button>
          </div>
          <button class="btn" disabled={mesgul || artis < m.min_artis} onclick={() => hamle("artir", artis)}>{m.en_yuksek > 0 ? "Artır" : "Bahis"} {sayi(Math.max(artis, m.min_artis))}</button>
        </div>
      {/if}
      <button class="btn ghost" disabled={mesgul} onclick={() => hamle("hepsi")}>Hepsi ({sayi(m.maks)})</button>
      <span class="sub small">{Math.ceil(kalan / 1000)} sn</span>
    </section>
  {:else if m.asama === 4}
    <section class="panel kontroller">
      {#if ben && ben.yigin === 0}
        <span class="sub">Fişin bitti.</span>
        <button class="btn" disabled={mesgul || altin < m.buyuk * 40} onclick={() => hamle("otur", Math.min(altin, m.buyuk * 100))}>Yeniden {sayi(Math.min(altin, m.buyuk * 100))} fiş al</button>
      {/if}
      {#if sonrakiEl >= 0 && m.el_no > 0}
        <span class="sub">Sonraki el {Math.ceil(sonrakiEl / 1000)} sn içinde…</span>
      {:else if sahip}
        <button class="btn" disabled={mesgul} onclick={() => hamle("basla")}><Icon name="play" size={15} />Eli başlat</button>
      {:else}
        <span class="sub">Masayı açan kişinin eli başlatması bekleniyor (en az 2 oyuncu).</span>
      {/if}
      {#if sahip}
        <button class="btn ghost sm" disabled={mesgul || m.oyuncular.length >= 6} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !m.oyuncular.some((o) => o.bot)} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={() => hamle("ipucu", m.ipucu_acik === false ? 1 : 0)} title="Masadaki herkes için geçerli">{m.ipucu_acik === false ? "İpuçlarını aç" : "İpuçlarını kapat"}</button>
      {/if}
    </section>
  {:else}
    <section class="panel kontroller"><span class="sub">{!ben ? "İzliyorsun; istediğin an oturabilirsin." : ben.cekildi ? "Bu eli izliyorsun." : "Sıra başkasında…"}</span></section>
  {/if}
{/if}
  </div>
  {#if !ben || listeAcik}
    <MasaYani
      simge="poker"
      odalar={lobi}
      secili={masaId}
      oturuyor={!!ben}
      {mesgul}
      oturulur={(o) => o.koltuklar.some((k) => !k)}
      yeni={yeniMasa}
      acilir={alis <= altin && altin >= kor * 80}
      otur={(id) => {
        const l = masalar.find((x) => x.id === id);
        if (l) void otur(l);
      }}
      izle={bak}
      bosMasa={() => bak(null)}
      kapat={() => (listeAcik = false)}
      {ayarlar}
      {oturAyari}
      {ek}
    />
  {/if}
</div>

<style>
  .small { font-size: 12px; }
  .err { color: var(--bad); }
  .korler { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; }
  .korler button { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 9px 2px 7px; border-radius: 14px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); color: rgba(255, 255, 255, 0.75); transition: border-color 0.15s, background 0.15s, transform 0.15s; }
  .korler button:hover { transform: translateY(-2px); border-color: var(--gold-dim); }
  .korler button[aria-pressed="true"] { border-color: var(--gold); background: rgba(227, 194, 112, 0.14); color: var(--gold-glow); }
  .korler small { font-size: 12px; font-weight: 700; }
  .kor-fis, .kule i { --r: #e9e4d8; }
  .kirmizi { --r: #b8322f !important; }
  .mavi { --r: #2e6bd1 !important; }
  .mor { --r: #7b3fb8 !important; }
  .kor-fis { width: 42px; height: 42px; display: grid; place-items: center; border-radius: 50%; font: 800 13px var(--f-display); color: #fff; background: radial-gradient(circle, var(--r) 0 56%, transparent 57%), repeating-conic-gradient(var(--r) 0 20deg, #fff 20deg 40deg); box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.35), 0 4px 8px rgba(0, 0, 0, 0.5); }
  .kor-fis.beyaz { color: #2a2a2a; background: radial-gradient(circle, var(--r) 0 56%, transparent 57%), repeating-conic-gradient(var(--r) 0 20deg, #8d8674 20deg 40deg); }
  .fis-kutu { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 16px; border-radius: 14px; background: radial-gradient(ellipse at 30% 50%, #22664a, #123626); box-shadow: inset 0 0 22px rgba(0, 0, 0, 0.4); }
  .yiginlar { display: flex; align-items: flex-end; gap: 5px; height: 54px; }
  .kule { display: flex; flex-direction: column-reverse; }
  .kule i { width: 27px; height: 9px; margin-top: -3px; border-radius: 5px; background: repeating-linear-gradient(90deg, var(--r) 0 6px, #fff 6px 9px); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.6), inset 0 0 0 1px rgba(0, 0, 0, 0.18); }
  .kule i:nth-child(2n) { background-position: 5px 0; }
  .kule i:nth-child(3n) { background-position: 2px 0; }
  .fis-tx { display: flex; flex-direction: column; align-items: flex-end; }
  .fis-tx b { font: 800 25px/1.1 var(--f-display); color: var(--gold-glow); }
  .fis-tx small { font-size: 12px; color: rgba(255, 255, 255, 0.7); }
  .kaydirac { width: 100%; accent-color: var(--gold); }
  .uclar { display: flex; justify-content: space-between; font-size: 12px; color: rgba(255, 255, 255, 0.55); margin-top: -4px; }
  .ipucu-yok { display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; color: rgba(255, 255, 255, 0.72); }
  .bos-yazi { padding: 5px 16px; border-radius: 999px; font-size: 13.5px; color: rgba(255, 255, 255, 0.85); background: rgba(0, 0, 0, 0.32); }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .ipucu-anahtar { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; cursor: pointer; }
  .ipucu-anahtar input { accent-color: var(--gold); }
  .salon-masa { position: relative; width: 100%; height: clamp(430px, calc(100vh - 220px), 880px); container-type: size; }
  .cuha { position: absolute; inset: 11% 13% 15%; border-radius: 50% / 50%; border: 16px solid transparent; display: grid; place-items: center;
    background: radial-gradient(ellipse at 50% 38%, #2f8a5d, #1b5a3b 55%, #0f3626) padding-box, linear-gradient(180deg, #7d5026, #4b2c12 55%, #2d1908) border-box;
    box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.45), 0 34px 60px rgba(0, 0, 0, 0.6), inset 0 0 80px rgba(0, 0, 0, 0.45); }
  .koltuk { position: absolute; transform: translate(-50%, -50%); display: flex; flex-direction: column; align-items: center; transition: opacity 0.2s; }
  .koltuk.cekildi { opacity: 0.5; }
  .kk { display: flex; min-height: 34px; margin-bottom: -10px; }
  .kk > :global(* + *) { margin-left: -10px; transform: rotate(5deg); }
  .kim { position: relative; display: flex; align-items: center; gap: 9px; padding: 5px 16px 5px 5px; border-radius: 999px; background: rgba(12, 13, 16, 0.9); border: 1px solid rgba(255, 255, 255, 0.12); box-shadow: 0 8px 18px rgba(0, 0, 0, 0.45); }
  .sira .kim { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold), 0 0 24px rgba(227, 194, 112, 0.45); }
  .kazandi .kim { border-color: var(--good); box-shadow: 0 0 0 1px var(--good), 0 0 26px rgba(92, 192, 138, 0.5); }
  /* Sıradakinin süresi resmin çevresindeki halkada azalır. */
  .yuz { position: relative; width: 46px; height: 46px; flex: none; display: grid; place-items: center; border-radius: 50%; background: conic-gradient(var(--gold) var(--p), rgba(255, 255, 255, 0.1) 0); }
  .yuz > :global(*) { background-color: #22252a; border-radius: 50%; }
  .bot-yuz { width: 38px; height: 38px; display: grid; place-items: center; font-size: 21px; }
  .kim-tx { display: flex; flex-direction: column; line-height: 1.25; }
  .kim-tx b { max-width: 110px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #f6f1e4; font-size: 14px; }
  .kim-tx span { font-size: 12px; color: var(--gold-glow); }
  .d { position: absolute; right: -4px; bottom: -2px; display: grid; place-items: center; width: 19px; height: 19px; background: #f6f3ea !important; color: #1d1f22; font-size: 12px; font-weight: 800; box-shadow: 0 2px 5px rgba(0, 0, 0, 0.5); }
  .balon { position: absolute; top: calc(100% + 5px); white-space: nowrap; font-size: 12px; font-weight: 700; padding: 2px 10px; border-radius: 999px; background: #f6efdc; color: #2a2114; box-shadow: 0 4px 10px rgba(0, 0, 0, 0.4); }
  .ben .balon { top: auto; bottom: 8px; left: calc(100% + 8px); }
  .fis { position: absolute; z-index: 1; transform: translate(-50%, -50%); display: flex; align-items: center; gap: 6px; padding: 2px 10px 2px 2px; border-radius: 999px; font-size: 13px; font-weight: 800; color: #fff; background: rgba(0, 0, 0, 0.45); animation: kay 0.3s ease-out; }
  .fis i { width: 24px; height: 24px; border-radius: 50%; background: radial-gradient(circle, #b8322f 0 50%, transparent 52%), repeating-conic-gradient(#fff 0 14deg, #b8322f 14deg 45deg); box-shadow: 0 2px 0 #6d1a18, 0 4px 0 #ddd6c6, 0 6px 8px rgba(0, 0, 0, 0.5); }
  @keyframes kay { from { opacity: 0; scale: 0.6; } }
  .orta { position: absolute; left: 50%; top: 45%; transform: translate(-50%, -50%); display: flex; flex-direction: column; align-items: center; gap: 10px; }
  .kartlar { display: flex; gap: 8px; }
  .yukleniyor { align-self: center; }
  .bos-koltuk { width: 62px; height: 62px; display: grid; place-items: center; padding: 0; border-radius: 50%; color: rgba(255, 255, 255, 0.55); background: rgba(12, 13, 16, 0.55); border: 2px dashed rgba(255, 255, 255, 0.35); }
  .bos-koltuk:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); background: rgba(227, 194, 112, 0.16); }
  .bos-kart { width: 58px; height: 82px; border-radius: 8px; border: 2px dashed rgba(255, 255, 255, 0.16); }
  .pot { display: flex; align-items: center; gap: 7px; padding: 4px 16px; border-radius: 999px; background: rgba(0, 0, 0, 0.35); color: var(--gold-glow); font-size: 18px; font-family: var(--f-display); }
  .sonuc { position: absolute; top: calc(100% + 10px); white-space: nowrap; display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 6px 18px; border-radius: 14px; color: #b6f3cd; background: rgba(0, 0, 0, 0.6); z-index: 2; }
  .olaylar { position: absolute; left: 0; bottom: 0; width: 200px; display: flex; flex-direction: column; gap: 2px; font-size: 12.5px; color: rgba(255, 255, 255, 0.55); }
  .olaylar span:last-child { color: rgba(255, 255, 255, 0.9); }
  .ipucu { position: absolute; right: 0; bottom: 0; width: 210px; display: flex; flex-direction: column; padding: 12px 14px; border-radius: 16px; background: rgba(12, 13, 16, 0.78); border: 1px solid var(--line-2); border-top: 3px solid var(--gold); }
  .ipucu.iyi { border-top-color: var(--good); }
  .ipucu.kotu { border-top-color: var(--bad); }
  .ipucu p { margin: 2px 0 0; font-size: 13px; line-height: 1.4; }
  .yuzde { font-size: 26px; font-family: var(--f-display); line-height: 1.2; }
  @media (max-width: 1050px) { .cuha { inset: 11% 3% 15%; } .olaylar { display: none; } .ipucu { width: 170px; } .ipucu p { display: none; } }
  .kontroller { display: flex; align-self: center; align-items: center; justify-content: center; gap: 8px; flex-wrap: wrap; }
  .artir { display: flex; align-items: center; gap: 8px; flex: 1 1 320px; }
  .artir input { flex: 1; min-width: 100px; }
</style>
