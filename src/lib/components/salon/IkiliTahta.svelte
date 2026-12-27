<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Satranç ve dama: iki kişi ya da bilgisayara karşı. Taş tutulup sürüklenir ya da tıklanıp gideceği kareye tıklanır;
  // gidebileceği kareler parlar. Kurallar sunucuda; damada art arda taş alırken her sıçrama ayrı seçilir (tek yol
  // kaldıysa gerisi kendiliğinden oynanır). Tahta oturanın gözünden görünür. Kare numarası 0 = a8 … 63 = h1.
  import { onMount, untrack } from "svelte";
  import { fade, scale } from "svelte/transition";
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Cagir from "./Cagir.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import TahtaBoya from "./TahtaBoya.svelte";
  import TahtaTas from "./TahtaTas.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { ses } from "../../oyunSes";

  let { oyun, altin = $bindable(0), masaNo = null, git }: { oyun: "satranc" | "dama"; altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  /** Kareler ve sırayla alınan taşların yeri. */
  type Yol = { y: number[]; a: number[] };
  type Oda = {
    asama: "bekliyor" | "oyun" | "bitti"; giris: number; dakika: number; seviye: number; ben: number | null; sira: number; beyaz: number;
    tahta: string; yasal: Yol[]; son: Yol | null; sah: number | null; hamle_no: number; notlar: string[]; saat: [number, number];
    teklif: number | null; geri_al: boolean; kalan: number; oyuncular: Kol[]; galibiyet: [number, number]; hazir: [boolean, boolean];
    sonuc: { kazanan: number | null; neden: string; kazanc: number } | null;
    aramizda?: [number, number]; bot_var: boolean; bos_var: boolean;
  };

  // Oyun, bu ekranın ömrü boyunca değişmez (Salon her oyunda ekranı yeniden kurar).
  const satranc = untrack(() => oyun === "satranc");
  const OYUN = satranc ? "Satranç" : "Dama";
  const GIRISLER = [0, 50, 100, 250, 500, 1000];
  const SURELER = [5, 10, 20, 60];
  const SEVIYELER = ["Kolay", "Orta", "Zor"];
  const TAKIM = "QRBNP";
  const DEGER: Record<string, number> = { Q: 9, R: 5, B: 3, N: 3, P: 1 };
  const ILK: Record<string, number> = { Q: 1, R: 2, B: 2, N: 2, P: 8 };
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let giris = $state(100);
  let dakika = $state(10);
  let seviye = $state(1);
  let botla = false;
  const m = new OdaMasasi<Oda>(untrack(() => oyun), { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris: botla ? 0 : giris, dakika, seviye }) });
  const oda = $derived(m.oda);
  const mesgul = $derived(m.mesgul);
  const ben = $derived(oda?.ben ?? null);
  /** Tahta kimin gözünden (izleyen, fildişi tarafından bakar). */
  const bakan = $derived(ben ?? oda?.beyaz ?? 0);
  const ters = $derived(!!oda && bakan !== oda.beyaz);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const gecen = $derived(m.zaman - m.alindi);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - gecen) : -1);
  const ad = (i: number) => (i === ben ? "Sen" : (oda?.oyuncular[i]?.ad ?? "Rakip"));
  const saati = (i: number) => {
    const o = oda!;
    const ms = Math.max(0, o.saat[i] - (o.asama === "oyun" && o.sira === i && !o.oyuncular[i]?.bot ? gecen : 0));
    const s = Math.ceil(ms / 1000);
    return { s, yazi: `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}` };
  };

  // ---------------------------------------------------------------- Tahta (viewBox 708: 34 çerçeve + 8 × 80)
  const B = 80;
  const KENAR = 34;
  const kareler = Array.from({ length: 64 }, (_, i) => i);
  const gozden = (k: number, t: boolean) => (t ? 63 - k : k);
  const kx = (k: number, t = ters) => KENAR + (gozden(k, t) % 8) * B;
  const ky = (k: number, t = ters) => KENAR + Math.floor(gozden(k, t) / 8) * B;
  const beyazMi = (h: string) => h !== h.toLowerCase();

  // ---------------------------------------------------------------- Taşlar
  type Tas = { id: number; h: string; k: number };
  let taslar = $state.raw<Tas[]>([]);
  let sonId = 0;
  /** Yürüyüş animasyonu sürerken gelen yenileme onu geçersiz kılar. */
  let yuruyus = 0;

  /** Taşları tahtanın yeni hâline getirir; aynı taş yerinden kayarak gider. Bir şey değiştiyse true. */
  function diz(t: string, son: Yol | null): boolean {
    const eksik = new Map<number, string>();
    [...t].forEach((h, k) => h !== "." && eksik.set(k, h));
    const yeni: Tas[] = [];
    const bosta: Tas[] = [];
    for (const x of taslar) {
      if (eksik.get(x.k) === x.h) {
        eksik.delete(x.k);
        yeni.push(x);
      } else bosta.push(x);
    }
    if (!eksik.size && !bosta.length) return false;
    const al = (f: (x: Tas) => boolean) => {
      const j = bosta.findIndex(f);
      return j < 0 ? undefined : bosta.splice(j, 1)[0];
    };
    for (const [k, h] of eksik) {
      // Önce son hamlenin taşı (terfide harfi de değişir), sonra aynı cins başka taş.
      const oynayan = son?.y.at(-1) === k ? al((x) => x.k === son.y[0] && beyazMi(x.h) === beyazMi(h)) : undefined;
      const x = oynayan ?? al((x) => x.k === k && beyazMi(x.h) === beyazMi(h)) ?? al((x) => x.h === h);
      yeni.push(x ? { ...x, h, k } : { id: sonId++, h, k });
    }
    taslar = yeni.sort((a, b) => a.id - b.id);
    return true;
  }
  const oyna = (id: number, k: number, alinan: number | undefined) => (taslar = taslar.filter((x) => x.id === id || (x.k !== alinan && x.k !== k)).map((x) => (x.id === id ? { ...x, k } : x)));
  const bekle = (ms: number) => new Promise((r) => setTimeout(r, ms));
  /** Damada art arda sıçrama: taş her durakta durur, aldığı taş o anda kalkar. */
  async function yuru(id: number, y: Yol, bas: number) {
    const no = ++yuruyus;
    for (let i = bas; i < y.y.length; i++) {
      if (no !== yuruyus) return;
      oyna(id, y.y[i], y.a[i - 1]);
      ses("tas");
      await bekle(260);
    }
  }

  // Boş masanın önizlemesinde de taşlar dizili dursun.
  $effect(() => {
    if (m.onizleme && oda) {
      const t = oda.tahta;
      untrack(() => diz(t, null));
    }
  });

  let kartGizli = $state(false);
  let sonucVar = $state(false);
  function geldi(y: Oda, o: Oda | null) {
    const ayni = !!o && o.hamle_no === y.hamle_no && o.tahta === y.tahta;
    // Yarım kalmış sıçramam ya da süren yürüyüş bozulmasın.
    if (!ayni || !yol.length) {
      if (!ayni) birakSecim(false);
      const s = y.son;
      const t = s && s.y.length > 2 && o && y.hamle_no > o.hamle_no ? taslar.find((x) => x.k === s.y[0]) : undefined;
      if (s && t) {
        void yuru(t.id, s, 1).then(() => m.oda?.hamle_no === y.hamle_no && diz(y.tahta, s));
      } else if (!ayni || !o) {
        yuruyus++;
        if (diz(y.tahta, s) && o) ses("tas");
      }
    }
    if (y.asama !== "bitti") {
      kartGizli = false;
      sonucVar = false;
    } else if (!sonucVar) {
      // Son hamle görülsün, sonuç ondan sonra gelsin.
      setTimeout(() => (sonucVar = true), o && o.asama === "oyun" ? 1100 : 0);
      if (o?.asama === "oyun" && y.ben !== null) ses(y.sonuc?.kazanan === y.ben ? "buyuk" : y.sonuc?.kazanan === null ? "sira" : "kaybet", 700);
    }
    if (y.teklif !== null && y.teklif !== o?.teklif && y.teklif !== y.ben) ses("sira");
  }

  // ---------------------------------------------------------------- Oynama
  /** Seçili taşın karesi ve (damada) şimdiye kadar indiği kareler. */
  let yol = $state<number[]>([]);
  let secId = $state(-1);
  let elde = $state<{ x: number; y: number; bx: number; by: number; tasindi: boolean; zatenSecili: boolean } | null>(null);
  let ustunde = $state<number | null>(null);
  let terfi = $state<number[] | null>(null);
  let svg: SVGSVGElement | undefined = $state();
  const yasal = $derived(siram && oda ? oda.yasal : []);
  const nereden = $derived(new Set(yasal.map((h) => h.y[0])));
  const uygun = (l: number[]) => yasal.filter((h) => l.every((k, i) => h.y[i] === k));
  const hedefler = $derived(yol.length ? new Set(uygun(yol).map((h) => h.y[yol.length])) : new Set<number>());
  const zorunlu = $derived(!satranc && siram && (oda?.yasal[0]?.a.length ?? 0) > 0);
  const dolu = $derived(new Set(taslar.map((x) => x.k)));

  /** Seçimi bırakır; yarım kalan sıçramada taşlar geri dizilir. */
  function birakSecim(geri = true) {
    const yarim = yol.length > 1;
    yol = [];
    secId = -1;
    ustunde = null;
    terfi = null;
    elde = null;
    if (geri && yarim && m.oda) diz(m.oda.tahta, null);
  }
  const nokta = (e: PointerEvent) => new DOMPoint(e.clientX, e.clientY).matrixTransform(svg!.getScreenCTM()!.inverse());
  function karesi(x: number, y: number): number | null {
    const c = Math.floor((x - KENAR) / B);
    const r = Math.floor((y - KENAR) / B);
    return c < 0 || c > 7 || r < 0 || r > 7 ? null : gozden(r * 8 + c, ters);
  }
  function bas(e: PointerEvent) {
    if (e.button !== 0 || !siram || mesgul || terfi) return;
    const n = nokta(e);
    const k = karesi(n.x, n.y);
    if (k === null) return;
    if (hedefler.has(k)) return void adim(k);
    const ayni = yol.at(-1) === k;
    if (!ayni) {
      birakSecim();
      if (!nereden.has(k)) return;
      yol = [k];
      secId = taslar.find((x) => x.k === k)?.id ?? -1;
    }
    elde = { x: n.x, y: n.y, bx: n.x, by: n.y, tasindi: false, zatenSecili: ayni };
  }
  function kaydir(e: PointerEvent) {
    if (!svg) return;
    const n = nokta(e);
    if (elde) {
      elde = { ...elde, x: n.x, y: n.y, tasindi: elde.tasindi || Math.hypot(n.x - elde.bx, n.y - elde.by) > 8 };
    }
    const k = siram && !terfi ? karesi(n.x, n.y) : null;
    ustunde = k !== null && (hedefler.has(k) || (!elde?.tasindi && nereden.has(k))) ? k : null;
  }
  function birak(e: PointerEvent) {
    const f = elde;
    elde = null;
    if (!f || !yol.length) return;
    if (!f.tasindi) {
      if (f.zatenSecili) birakSecim();
      return;
    }
    const n = nokta(e);
    const k = karesi(n.x, n.y);
    if (k !== null && hedefler.has(k)) adim(k);
  }
  function adim(k: number) {
    const once = yol.length;
    const yeni = [...yol, k];
    const l = uygun(yeni);
    const tas = taslar.find((x) => x.id === secId);
    if (!l.length || !tas) return birakSecim();
    if (satranc && tas.h.toUpperCase() === "P" && (k < 8 || k > 55)) {
      terfi = yeni;
      return;
    }
    if (satranc || l.length === 1) {
      const h = l[0];
      if (h.y.length > once + 1) void yuru(secId, h, once);
      else {
        yuruyus++;
        oyna(secId, k, h.a[once - 1]);
        ses("tas");
      }
      return void gonder(h.y, 0);
    }
    oyna(secId, k, l[0].a[once - 1]);
    ses("tas");
    yol = yeni;
  }
  function terfiSec(t: number) {
    const y = terfi!;
    oyna(secId, y[1], y[1]);
    ses("tas");
    void gonder(y, t);
  }
  async function gonder(y: number[], t: number) {
    yol = [];
    terfi = null;
    ustunde = null;
    if (!(await m.hamle("oyna", { yol: y, terfi: t })) && m.oda) {
      yuruyus++;
      diz(m.oda.tahta, null);
    }
  }
  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || !yol.length) return;
    e.preventDefault();
    birakSecim();
  }

  function kalk() {
    if (oda?.asama === "oyun" && !confirm(oda.giris ? "Oyun sürüyor: kalkarsan kaybedersin, girişin rakibine kalır. Kalkılsın mı?" : "Oyun sürüyor: kalkarsan kaybedersin. Kalkılsın mı?")) return;
    void m.hamle("kalk");
  }
  function pes() {
    if (confirm(oda?.giris ? "Pes edersen girişin rakibine kalır. Pes edilsin mi?" : "Pes edilsin mi?")) void m.hamle("pes");
  }
  async function bilgisayarla() {
    // Bilgisayarla oyun altınsızdır: altını girişe yetmeyen de oynayabilsin.
    botla = true;
    const olur = m.odaId !== null || (await m.yeni());
    botla = false;
    if (olur) void m.hamle("bot_ekle", { seviye });
  }

  // ---------------------------------------------------------------- Görünenler
  const durum = $derived.by(() => {
    if (!oda || oda.asama !== "oyun") return "";
    if (!siram) return `${ad(oda.sira)} ${oda.oyuncular[oda.sira]?.bot ? "düşünüyor" : "oynuyor"}`;
    if (oda.sah !== null) return "Şah! Şahını koru";
    if (yol.length > 1) return "Almaya devam et";
    return zorunlu ? "Taş alman gerekiyor" : "Sıra sende";
  });
  const sonucYazi = $derived.by(() => {
    const s = oda?.sonuc;
    if (!s) return "";
    const kaybeden = s.kazanan === null ? "" : ad(1 - s.kazanan);
    const sen = kaybeden === "Sen";
    return {
      mat: "Şah mat",
      pat: "Pat: oynanacak hamle kalmadı",
      elli: "50 hamledir taş alınmadı, piyon oynanmadı",
      malzeme: "Kalan taşlarla mat edilemiyor",
      kapandi: sen ? "Oynayacak yerin kalmadı" : `${kaybeden} oynayacak yer bulamadı`,
      tukendi: sen ? "Taşların bitti" : `${kaybeden} taşsız kaldı`,
      teketek: "İki tarafta da tek taş kaldı",
      sessiz: "Uzun süredir taş alınmadı",
      tekrar: "Aynı konum üç kez tekrarlandı",
      pes: sen ? "Pes ettin" : `${kaybeden} pes etti`,
      sure: s.kazanan === null ? "Süre bitti, rakipte mat edecek taş yok" : sen ? "Süren bitti" : `${kaybeden} süresini bitirdi`,
      anlasma: "Anlaşarak berabere",
      kalkti: "Rakip oyunu bıraktı",
    }[s.neden] ?? "";
  });
  /** Satrançta oyuncunun aldığı taşlar ve taş üstünlüğü. */
  const aldigi = $derived.by(() => {
    const t = oda?.tahta ?? "";
    const say = (h: string) => t.split(h).length - 1;
    const guc = (b: boolean) => [...TAKIM].reduce((n, h) => n + DEGER[h] * say(b ? h : h.toLowerCase()), 0);
    const fark = guc(true) - guc(false);
    return (b: boolean) => ({ l: [...TAKIM].flatMap((h) => Array(Math.max(0, ILK[h] - say(b ? h.toLowerCase() : h))).fill(b ? h.toLowerCase() : h) as string[]), fark: b ? fark : -fark });
  });
  const ciftler = $derived(Array.from({ length: Math.ceil((oda?.notlar.length ?? 0) / 2) }, (_, i) => [oda!.notlar[i * 2], oda!.notlar[i * 2 + 1] ?? ""]));
  let liste: HTMLElement | undefined = $state();
  $effect(() => {
    void oda?.notlar.length;
    if (liste) liste.scrollTop = liste.scrollHeight;
  });

  onMount(() => m.baslat());
</script>

<svelte:window onkeydowncapture={tus} onpointermove={kaydir} onpointerup={birak} onpointercancel={() => (elde = null)} />

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Oyuncu başına süre<Bilgi>Saatin yalnız sıra sendeyken işler; süresi biten kaybeder.</Bilgi></span>
    <div class="secenekler dort">{#each SURELER as d (d)}<button aria-pressed={dakika === d} onclick={() => (dakika = d)}>{d} dk</button>{/each}</div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Masaya giriş<Bilgi>İki oyuncu da girişi oyun başında öder, kazanan ikisini de alır. Berabere biterse geri döner. Bilgisayarla oyun altınsızdır.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayi(g)}</button>{/each}</div>
    {#if giris > altin}<AltinAz gerek={giris} {altin} />{/if}
  </div>
  <div class="ayar">
    <span class="ayar-ad">Bilgisayarın seviyesi</span>
    <div class="secenekler">{#each SEVIYELER as s, i (s)}<button aria-pressed={seviye === i} onclick={() => (seviye = i)}>{s}</button>{/each}</div>
  </div>
{/snippet}
{#snippet ek()}<button class="btn ghost" disabled={mesgul} onclick={bilgisayarla}>🤖 Bilgisayara karşı oyna</button>{/snippet}

{#snippet oyuncu(i: number)}
  {@const o = oda!}
  {@const k = o.oyuncular[i]}
  {@const beyaz = i === o.beyaz}
  {@const sirada = o.asama === "oyun" && o.sira === i}
  {@const st = saati(i)}
  <section class="oyuncu" data-koltuk={k?.kullanici ?? undefined} class:sirada>
    {#if k}
      <div class="kim">
        <span class="yuz" class:koyu={!beyaz}>{#if k.bot}🤖{:else}<Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={38} nokta={false} />{/if}</span>
        <div class="kim-tx"><b>{k.ad}{i === ben ? " (sen)" : ""}</b><span>{beyaz ? "Fildişi" : "Abanoz"}{k.bot ? ` · ${SEVIYELER[o.seviye].toLowerCase()}` : ""}{o.galibiyet[i] ? ` · ${o.galibiyet[i]} galibiyet` : ""}</span></div>
        {#if !k.bot}<span class="saat" class:az={sirada && st.s <= 30}>{st.yazi}</span>{/if}
      </div>
      {#if satranc}
        {@const al = aldigi(beyaz)}
        <div class="aldi">{#if al.l.length}<svg viewBox="0 0 {(al.l.length + 1) * 40} 80" aria-label="{al.l.length} taş aldı"><TahtaBoya />{#each al.l as h, j (j)}<g transform="translate({40 + j * 40} 40)"><TahtaTas harf={h} /></g>{/each}</svg>{#if al.fark > 0}<em title="Taş üstünlüğü">+{al.fark}</em>{/if}{:else}<small>Aldığı taşlar burada durur</small>{/if}</div>
      {:else}
        {@const t = o.tahta.split(beyaz ? "M" : "m").length - 1}
        {@const d = o.tahta.split(beyaz ? "D" : "d").length - 1}
        <div class="sayilar"><span><b>{t}</b> taş</span><span class:var={d > 0}><b>{d}</b> dama</span></div>
      {/if}
      <MasaHediye kisi={k.kullanici} boy={42} stil="position:absolute;right:8px;bottom:6px" />
    {:else}
      <button class="bos" disabled={mesgul || ben !== null} onclick={() => m.otur(i)}><Icon name="plus" size={18} />{ben === null ? "Bu tarafa otur" : "Rakip bekleniyor"}</button>
    {/if}
  </section>
{/snippet}

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else if !oda}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{:else}
  {@const o = oda}
  <div class="ust">
    <span class="sub">{m.onizleme ? `${OYUN} · 2 kişi` : `${o.giris ? `Giriş ${sayi(o.giris)} altın` : "Altınsız"} · ${o.dakika} dakika`}</span>
    <NasilOynanir {oyun} />
    <div class="acts">
      {#if ben !== null}
        {#if m.odaId !== null && o.asama !== "oyun" && (o.bos_var || o.bot_var)}<Cagir {oyun} id={m.odaId} oturan={o.oyuncular.map((x) => x?.kullanici)} />{/if}
        {#if m.odaId !== null}<Hediyeler {oyun} id={m.odaId} oturan={o.oyuncular} bind:altin />{/if}
        {#if m.odaId !== null}<Tepkiler {oyun} id={m.odaId} oturan={o.oyuncular.map((x) => x?.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
    <div class="alan">
      <div class="tahta">
        <svg viewBox="0 0 708 708" class="cizim zemin" aria-hidden="true">
          <defs>
            <linearGradient id="ik-cerceve" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7a4b26" /><stop offset="0.5" stop-color="#4d2c14" /><stop offset="1" stop-color="#321b0b" /></linearGradient>
            <linearGradient id="ik-acik" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#efdcb2" /><stop offset="1" stop-color="#dcc08a" /></linearGradient>
            <linearGradient id="ik-koyu" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#8a5530" /><stop offset="1" stop-color="#6b3d20" /></linearGradient>
            <linearGradient id="ik-dama" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b98650" /><stop offset="0.5" stop-color="#a06f3d" /><stop offset="1" stop-color="#8d5d31" /></linearGradient>
            <!-- Ağacın damarı -->
            <pattern id="ik-damar" width="160" height="80" patternUnits="userSpaceOnUse" x={KENAR} y={KENAR}><g fill="none" stroke="#3a1d08" opacity="0.17"><path d="M0 9Q40 3 80 10T160 9M0 22Q34 29 80 21T160 22M0 37Q50 30 80 38T160 37M0 63Q30 57 80 64T160 63" /><path d="M0 50Q44 57 80 49T160 50M0 73Q40 78 80 72T160 73" stroke-width="2" /></g></pattern>
          </defs>
          <rect width="708" height="708" rx="20" fill="url(#ik-cerceve)" />
          <rect x="6" y="6" width="696" height="696" rx="15" fill="none" stroke="#e3c270" stroke-width="1.5" opacity="0.55" />
          <rect x={KENAR - 4} y={KENAR - 4} width="648" height="648" rx="3" fill="#1c0f06" stroke="#e3c270" stroke-width="2" />
          {#if satranc}
            {#each kareler as k (k)}<rect x={KENAR + (k % 8) * B} y={KENAR + Math.floor(k / 8) * B} width={B} height={B} fill="url(#ik-{(k + Math.floor(k / 8)) % 2 ? 'koyu' : 'acik'})" />{/each}
          {:else}
            <rect x={KENAR} y={KENAR} width="640" height="640" fill="url(#ik-dama)" />
          {/if}
          <rect x={KENAR} y={KENAR} width="640" height="640" fill="url(#ik-damar)" />
          {#if !satranc}
            <path d={[1, 2, 3, 4, 5, 6, 7].map((i) => `M${KENAR + i * B} ${KENAR}v640M${KENAR} ${KENAR + i * B}h640`).join("")} stroke="#3b200d" stroke-width="3" /><path d={[1, 2, 3, 4, 5, 6, 7].map((i) => `M${KENAR + i * B} ${KENAR}v640M${KENAR} ${KENAR + i * B}h640`).join("")} stroke="#e3c270" stroke-width="1" opacity="0.6" />
            {#each [2, 6] as x (x)}{#each [2, 6] as y (y)}<path d="M0-8L8 0 0 8-8 0Z" transform="translate({KENAR + x * B} {KENAR + y * B})" fill="#e3c270" stroke="#3b200d" />{/each}{/each}
          {/if}
          {#each kareler.slice(0, 8) as i (i)}
            {@const c = ters ? 7 - i : i}
            <text x={KENAR + i * B + 40} y="693" text-anchor="middle">{"abcdefgh"[c]}</text><text x="17" y={KENAR + i * B + 46} text-anchor="middle">{8 - c}</text>
          {/each}
          {#each [[17, 17], [691, 17], [17, 691], [691, 691]] as [x, y] (`${x}.${y}`)}<circle cx={x} cy={y} r="5" fill="#d9b65e" stroke="#6b4a12" />{/each}
        </svg>
        <svg bind:this={svg} viewBox="0 0 708 708" class="cizim ustu" class:tutulur={ustunde !== null && !elde?.tasindi} class:tutuyor={elde?.tasindi} onpointerdown={bas} role="application" aria-label="{OYUN} tahtası">
          <TahtaBoya />
          <defs><radialGradient id="ik-sah"><stop offset="0" stop-color="#ff7a2a" /><stop offset="0.6" stop-color="#ff7a2a" stop-opacity="0.75" /><stop offset="1" stop-color="#ff7a2a" stop-opacity="0" /></radialGradient></defs>
          {#if o.son && yol.length < 2}{#each o.son.y as k, i (i)}<rect class="iz" x={kx(k)} y={ky(k)} width={B} height={B} />{/each}{/if}
          {#if o.sah !== null}<rect class="sah" x={kx(o.sah) - 8} y={ky(o.sah) - 8} width={B + 16} height={B + 16} fill="url(#ik-sah)" />{/if}
          {#if yol.length}<rect class="sec" x={kx(yol.at(-1)!) + 2} y={ky(yol.at(-1)!) + 2} width={B - 4} height={B - 4} />{/if}
          {#if zorunlu && !yol.length}{#each [...nereden] as k (k)}<rect class="sec alir" x={kx(k) + 2} y={ky(k) + 2} width={B - 4} height={B - 4} />{/each}{/if}

          {#each taslar as x (x.id)}
            <g class="tas" class:elde={elde?.tasindi && x.id === secId} style:transform="translate({kx(x.k) + 40}px, {ky(x.k) + 40}px)" out:fade={{ duration: 200 }}><g transform="scale({satranc ? 0.94 : 1.1})"><TahtaTas harf={x.h} /></g></g>
          {/each}

          {#each [...hedefler] as k (k)}
            {#if dolu.has(k)}<circle class="hedef halka" cx={kx(k) + 40} cy={ky(k) + 40} r="35" class:ustunde={ustunde === k} />
            {:else}<circle class="hedef" cx={kx(k) + 40} cy={ky(k) + 40} r={ustunde === k ? 18 : 12} />{/if}
          {/each}
          {#if elde?.tasindi}{@const x = taslar.find((x) => x.id === secId)}{#if x}<g transform="translate({elde.x} {elde.y}) scale({satranc ? 1.12 : 1.25})" class="havada"><TahtaTas harf={x.h} /></g>{/if}{/if}
        </svg>

        {#if terfi}
          <div class="ortu hafif" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && birakSecim()} transition:fade={{ duration: 120 }}>
            <div class="kart">
              <span>Piyonun neye dönüşsün?</span>
              <div class="terfiler">{#each [[5, "Q", "Vezir"], [4, "R", "Kale"], [3, "B", "Fil"], [2, "N", "At"]] as const as [t, h, a] (t)}<button onclick={() => terfiSec(t)}><svg viewBox="-40 -40 80 80"><TahtaBoya /><TahtaTas harf={ters ? h.toLowerCase() : h} /></svg>{a}</button>{/each}</div>
            </div>
          </div>
        {/if}
        {#if o.asama === "bekliyor" || (o.asama === "bitti" && sonucVar && !kartGizli)}
          <div class="ortu" class:hafif={o.asama === "bitti"} transition:fade={{ duration: 160 }}>
            <div class="kart" transition:scale={{ start: 0.94, duration: 160 }}>
              {#if o.asama === "bekliyor"}
                {#if ben === null}
                  <b class="buyuk">{m.onizleme ? OYUN : `${m.bakilan?.sahip ?? "Arkadaş"} rakip arıyor`}</b>
                  <span>{m.onizleme ? "Arkadaşınla ya da bilgisayara karşı" : m.bakilan?.alt}</span>
                  {#if !m.onizleme && o.bos_var}<button class="btn" disabled={mesgul} onclick={() => m.otur()}><Icon name="users" size={16} />Karşısına otur</button>{/if}
                {:else if o.bos_var}
                  <b class="buyuk">Rakip bekleniyor</b>
                  <span>Yukarıdan arkadaşını çağır ya da bilgisayarla oyna.</span>
                  <button class="btn" disabled={mesgul} onclick={bilgisayarla}>🤖 Bilgisayarla oyna</button>
                {:else}
                  <b class="buyuk">{ad(0)} – {ad(1)}</b>
                  <span>Sen {ben === o.beyaz ? "fildişisin, ilk hamle senin" : "abanozsun, rakibin başlıyor"}</span>
                  <button class="btn" disabled={mesgul} onclick={() => m.hamle("basla")}><Icon name="play" size={15} />Hemen başla ({Math.ceil(Math.max(0, kalan) / 1000)})</button>
                {/if}
              {:else if o.sonuc}
                {@const s = o.sonuc}
                <b class="buyuk">{s.kazanan === null ? "Berabere" : s.kazanan === ben ? "👑 Kazandın!" : `${o.oyuncular[s.kazanan]?.ad ?? "Rakip"} kazandı`}</b>
                <span>{sonucYazi}</span>
                {#if o.aramizda && o.aramizda[0] + o.aramizda[1] > 0}<span>Aranızda: <b>{o.aramizda[0]} – {o.aramizda[1]}</b></span>{/if}
                {#if s.kazanc > 0}<span class="kazanc">{s.kazanan === ben || ben === null ? `+${sayi(s.kazanc)} altın` : `−${sayi(o.giris)} altın`}</span>{/if}
                {#if ben !== null}
                  {#if o.bos_var}<button class="btn" disabled={mesgul} onclick={() => m.hamle("yeni_rakip")}><Icon name="users" size={16} />Yeni rakip bekle</button>
                  {:else if o.hazir[ben]}<span>{ad(1 - ben)} bekleniyor…</span>
                  {:else}
                    {#if o.oyuncular[1 - ben]?.bot}<div class="seviyeler" role="group" aria-label="Bilgisayarın seviyesi">{#each SEVIYELER as sv, i (sv)}<button aria-pressed={seviye === i} onclick={() => (seviye = i)}>{sv}</button>{/each}</div>
                    {:else if o.hazir[1 - ben]}<span>{ad(1 - ben)} bir daha oynamak istiyor</span>{/if}
                    <button class="btn" disabled={mesgul} onclick={() => m.hamle("tekrar", { seviye })}><Icon name="refresh" size={16} />Bir daha oyna</button>
                  {/if}
                {/if}
                <button class="link" onclick={() => (kartGizli = true)}>Tahtaya bak</button>
              {/if}
            </div>
          </div>
        {/if}
      </div>

      <aside class="yan">
        {@render oyuncu(1 - bakan)}
        <div class="orta">
          <div class="durum">
            {#if durum}<b class:sende={siram}>{durum}</b>
            {:else if kartGizli}<button class="btn ghost sm" onclick={() => (kartGizli = false)}>Sonucu göster</button>
            {:else if o.aramizda && o.aramizda[0] + o.aramizda[1] > 0}<em title="Bugüne kadar bu rakibe karşı kazandığın ve kaybettiğin oyunlar">Aranızda {o.aramizda[0]} – {o.aramizda[1]}</em>{/if}
          </div>
          <ol class="notlar" bind:this={liste} aria-label="Hamleler">
            {#each ciftler as [a, b], i (i)}<li><i>{i + 1}.</i><span class:son={i * 2 + 1 === o.notlar.length}>{a}</span><span class:son={i * 2 + 2 === o.notlar.length}>{b}</span></li>{:else}<li class="yok">Hamleler burada görünür</li>{/each}
          </ol>
          {#if o.asama === "oyun" && ben !== null}
            {#if o.teklif === 1 - ben}
              <div class="teklif" transition:scale={{ start: 0.94, duration: 140 }}><span>{ad(1 - ben)} beraberlik istiyor</span><div class="acts"><button class="btn sm" disabled={mesgul} onclick={() => m.hamle("berabere")}>Kabul et</button><button class="btn ghost sm" disabled={mesgul} onclick={() => m.hamle("ret")}>Hayır</button></div></div>
            {:else}
              <div class="acts">
                {#if o.oyuncular[1 - ben]?.bot}<button class="btn ghost sm" disabled={mesgul || !o.geri_al} onclick={() => m.hamle("geri_al")}>↶ Geri al</button>
                {:else}<button class="btn ghost sm" disabled={mesgul || o.teklif === ben} onclick={() => m.hamle("berabere")}>{o.teklif === ben ? "Teklif edildi" : "½ Berabere"}</button>{/if}
                <button class="btn ghost sm" disabled={mesgul} onclick={pes}>Pes et</button>
              </div>
            {/if}
          {/if}
        </div>
        {@render oyuncu(bakan)}
      </aside>
    </div>

    {#if !m.oturuyor || m.listeAcik}
      <MasaYani simge={oyun} kece={satranc ? "lacivert" : "bordo"} odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(x) => oturulur(oyun, x)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} {ek} />
    {/if}
  </div>
{/if}

<style>
  .yukleniyor { align-self: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: center; }
  :global(.sahne-tam .ic .yan-panel) .secenekler.dort { grid-template-columns: repeat(4, 1fr); }
  .alan { min-width: 0; display: grid; grid-template-columns: minmax(0, calc(100vh - 92px)) minmax(210px, 270px); justify-content: center; gap: 16px; }
  .tahta { position: relative; aspect-ratio: 1; align-self: start; border-radius: 2.8%; box-shadow: 0 24px 50px rgba(0, 0, 0, 0.6); }
  .cizim { position: absolute; inset: 0; display: block; width: 100%; height: 100%; }
  .zemin text { font: 700 17px var(--f-display); fill: #e3c270; opacity: 0.85; }
  .ustu { touch-action: none; }
  .ustu.tutulur { cursor: pointer; }
  .ustu.tutuyor { cursor: grabbing; }
  .tas { transition: transform 0.26s cubic-bezier(0.3, 0.75, 0.3, 1); pointer-events: none; }
  .tas.elde { opacity: 0.3; }
  .havada { pointer-events: none; }
  .iz { fill: rgba(255, 214, 92, 0.38); }
  .sah { animation: nabiz 0.9s ease-in-out infinite alternate; }
  .sec { fill: rgba(127, 224, 168, 0.3); stroke: #7fe0a8; stroke-width: 4; }
  .sec.alir { fill: rgba(255, 224, 138, 0.2); stroke: #ffe08a; animation: nabiz 1.1s ease-in-out infinite alternate; }
  .hedef { fill: #6fdca0; stroke: #0f3a22; stroke-width: 2; opacity: 0.92; pointer-events: none; }
  .hedef.halka { fill: none; stroke: #6fdca0; stroke-width: 6; }
  .hedef.halka.ustunde { fill: rgba(111, 220, 160, 0.35); }
  @keyframes nabiz { from { opacity: 0.45; } }

  .ortu { position: absolute; inset: 0; display: grid; place-items: center; border-radius: 2.8%; background: rgba(12, 7, 3, 0.5); }
  .ortu.hafif { background: rgba(12, 7, 3, 0.28); }
  .kart { display: flex; flex-direction: column; align-items: center; gap: 9px; min-width: 260px; max-width: 86%; padding: 20px 28px; border-radius: 20px; text-align: center; color: #f6efd9; border: 1px solid rgba(227, 194, 112, 0.6); background: linear-gradient(180deg, #2a2118, #15110d); box-shadow: 0 20px 50px rgba(0, 0, 0, 0.65); }
  .kart span { font-size: 14px; color: rgba(255, 255, 255, 0.78); }
  .kart .btn { margin-top: 5px; }
  .buyuk { font: 800 23px var(--f-display); color: var(--gold-glow); }
  .kart .kazanc { font-size: 17px; font-weight: 800; color: var(--gold-glow); }
  .link { padding: 2px 8px; border: 0; font-size: 13px; color: rgba(255, 255, 255, 0.66); text-decoration: underline; text-underline-offset: 3px; background: none; }
  .link:hover { color: var(--gold-glow); }
  .seviyeler { display: flex; gap: 6px; }
  .seviyeler button { padding: 6px 14px; border-radius: 10px; font-size: 13px; font-weight: 700; color: rgba(255, 255, 255, 0.8); border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.05); }
  .seviyeler button[aria-pressed="true"] { color: #1b1608; border-color: var(--gold); background: var(--gold); }
  .terfiler { display: flex; gap: 8px; }
  .terfiler button { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 6px 8px 8px; border-radius: 14px; font-size: 13px; font-weight: 700; color: #f6efd9; border: 1px solid rgba(227, 194, 112, 0.35); background: rgba(227, 194, 112, 0.14); }
  .terfiler button:hover { border-color: var(--gold); background: rgba(227, 194, 112, 0.32); }
  .terfiler svg { width: 66px; height: 66px; }

  .yan { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 10px; }
  .oyuncu { position: relative; display: flex; flex-direction: column; gap: 9px; padding: 12px; border-radius: 18px; border: 1.5px solid rgba(227, 194, 112, 0.22); background: rgba(16, 11, 7, 0.78); transition: border-color 0.2s, box-shadow 0.2s; }
  .oyuncu.sirada { border-color: var(--gold); box-shadow: 0 0 22px rgba(227, 194, 112, 0.3); }
  .kim { display: flex; align-items: center; gap: 10px; }
  .yuz { flex: none; display: grid; place-items: center; width: 46px; height: 46px; border-radius: 50%; font-size: 23px; border: 4px solid #f0e2bf; }
  .yuz.koyu { border-color: #0f0d0c; box-shadow: 0 0 0 1.5px #d9b65e; background: #1d1916; }
  .kim-tx { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .kim-tx b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; color: #f6f1e4; }
  .kim-tx span { font-size: 12.5px; color: rgba(255, 255, 255, 0.66); }
  .saat { padding: 5px 9px; border-radius: 10px; font: 800 18px var(--f-display); font-variant-numeric: tabular-nums; color: rgba(255, 255, 255, 0.72); background: rgba(255, 255, 255, 0.07); }
  .sirada .saat { color: #1b1608; background: linear-gradient(180deg, #f3dc9a, var(--gold)); }
  .saat.az { animation: nabiz 0.5s ease-in-out infinite alternate; }
  .aldi { display: flex; align-items: center; gap: 6px; height: 26px; }
  .oyuncu:has(:global(.hediye)) .aldi { margin-right: 46px; }
  .aldi svg { height: 26px; min-width: 0; flex: 0 1 auto; }
  .aldi em { font: 800 13px var(--f-display); color: var(--gold-glow); }
  .aldi small { font-size: 12px; color: rgba(255, 255, 255, 0.45); }
  .sayilar { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .sayilar span { padding: 5px 10px; border-radius: 10px; font-size: 13px; color: rgba(255, 255, 255, 0.66); background: rgba(255, 255, 255, 0.05); }
  .sayilar span.var { color: var(--gold-glow); background: rgba(227, 194, 112, 0.16); }
  .sayilar b { font: 800 17px var(--f-display); color: #fff; font-variant-numeric: tabular-nums; }
  .bos { display: flex; align-items: center; justify-content: center; gap: 8px; min-height: 78px; border: 2px dashed rgba(255, 255, 255, 0.24); border-radius: 13px; font-weight: 600; color: rgba(255, 255, 255, 0.72); background: none; }
  .bos:hover:not(:disabled) { border-color: var(--gold); color: var(--gold-glow); }
  .orta { flex: 1 1 0; min-height: 150px; display: flex; flex-direction: column; gap: 9px; }
  .durum { min-height: 24px; text-align: center; }
  .durum b { font: 700 16px var(--f-display); color: #f6efd9; }
  .durum b.sende { color: var(--gold-glow); }
  .durum em { padding: 4px 14px; border-radius: 999px; font: 700 13px var(--f-display); color: var(--gold-glow); background: rgba(227, 194, 112, 0.13); }
  .notlar { flex: 1 1 0; min-height: 0; overflow-y: auto; margin: 0; padding: 8px 10px; list-style: none; border-radius: 14px; font-size: 14px; background: rgba(16, 11, 7, 0.6); }
  .notlar li { display: grid; grid-template-columns: 30px 1fr 1fr; align-items: center; padding: 1px 0; font-variant-numeric: tabular-nums; }
  .notlar i { font-style: normal; font-size: 12px; color: rgba(255, 255, 255, 0.45); }
  .notlar span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding: 1px 6px; border-radius: 6px; color: #efe6d0; }
  .notlar span.son { font-weight: 800; color: #1b1608; background: var(--gold); }
  .notlar li.yok { display: block; font-size: 13px; text-align: center; color: rgba(255, 255, 255, 0.45); }
  .teklif { display: flex; flex-direction: column; gap: 7px; padding: 9px; border-radius: 14px; font-size: 14px; font-weight: 700; text-align: center; color: var(--gold-glow); border: 1px solid var(--gold); background: rgba(227, 194, 112, 0.12); }
  @media (max-width: 760px) { .alan { grid-template-columns: minmax(0, 1fr); } }
</style>
