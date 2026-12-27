<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Tavla: iki kişi ya da bilgisayara karşı. Ceviz tahta çizimdir (SVG); pul tutulup sürüklenir ya da tıklanıp gideceği
  // yere tıklanır. Oynayabileceğin pullar ve gidebilecekleri yerler parlar; kuralların denetimi sunucuda. Tahta her zaman
  // oturanın gözünden görünür: evi sağ altta. Masa saniyede bir ve rakip oynadığı an yenilenir.
  import { onMount, untrack } from "svelte";
  import { fade, scale } from "svelte/transition";
  import Bilgi from "../Bilgi.svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Cagir from "./Cagir.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import TavlaZar from "./TavlaZar.svelte";
  import AltinAz from "./AltinAz.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Oda = {
    asama: "bekliyor" | "oyun" | "ara" | "bitti"; faz: "acilis" | "zar" | "oyna" | "onay" | "gele";
    giris: number; hedef: number; ben: number | null; sira: number; el_no: number; skor: [number, number];
    kapi: number[]; kirik: [number, number]; toplanan: [number, number]; uzaklik: [number, number];
    zar: [number, number]; kalan_zar: number[]; hamleler: [number, number][]; gidis: [number, number][]; geri_al: boolean;
    kalan: number; sure: number; oyuncular: Kol[]; galibiyet: [number, number]; hazir: [boolean, boolean];
    sonuc: { kazanan: number; mars: boolean; hukmen: boolean; mac: boolean; kazanc: number } | null;
    aramizda?: [number, number]; olaylar: string[]; bot_var: boolean; bos_var: boolean;
  };

  const GIRISLER = [0, 50, 100, 250, 500, 1000];
  const HEDEFLER: [number, string][] = [[1, "Tek el"], [3, "3 sayı"], [5, "5 sayı"]];
  const RENK = ["Fildişi", "Abanoz"];
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let giris = $state(100);
  let hedef = $state(3);
  const m = new OdaMasasi<Oda>("tavla", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris, hedef }) });
  const oda = $derived(m.oda);
  const mesgul = $derived(m.mesgul);
  const ben = $derived(oda?.ben ?? null);
  /** Tahta kimin gözünden (izleyen, fildişi tarafından bakar). */
  const bakan = $derived(ben ?? 0);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  const ad = (i: number) => (i === ben ? "Sen" : (oda?.oyuncular[i]?.ad ?? "Rakip"));

  // ---------------------------------------------------------------- Tahta ölçüleri (viewBox 940 × 640)
  const EN = 62;
  const R = 26.5;
  const UST = 30;
  const ALT = 610;
  const ORTA = 320;
  const kolonX = (c: number) => (c < 6 ? 32 : 460) + EN * (c % 6) + EN / 2;
  /** Bakanın gözünden yer (1-24) → sütun ve üst/alt. */
  const kapiYeri = (p: number) => (p <= 12 ? { x: kolonX(12 - p), alt: true } : { x: kolonX(p - 13), alt: false });
  /** Oyuncunun gözünden yer: tahtadaki sıradan (0-23) ve tersi aynı işlem. */
  const gozden = (i: number, sira: number) => (i === 0 ? sira + 1 : 24 - sira);
  const ucgen = (p: number) => {
    const { x, alt } = kapiYeri(p);
    return alt ? `M${x - 30} ${ALT}h60L${x} ${ALT - 236}Z` : `M${x - 30} ${UST}h60L${x} ${UST + 236}Z`;
  };

  // ---------------------------------------------------------------- Pullar
  /** `yer`: bakanın gözünden 1-24; 25 kırık, 0 toplanan (sahibinin). `no`: yığındaki sırası. */
  type Pul = { id: number; kim: 0 | 1; yer: number; no: number };
  let pullar = $state.raw<Pul[]>([]);
  const yigin = $derived.by(() => {
    const s = new Map<string, number>();
    for (const p of pullar) s.set(anahtar(p.kim, p.yer), (s.get(anahtar(p.kim, p.yer)) ?? 0) + 1);
    return s;
  });
  const anahtar = (kim: number, yer: number) => `${kim}.${yer}`;
  const boyu = (kim: number, yer: number) => yigin.get(anahtar(kim, yer)) ?? 0;

  function konum(kim: number, yer: number, no: number, n: number): { x: number; y: number; yatik?: boolean } {
    const bende = kim === bakan;
    if (yer === 0) return { x: 879, y: bende ? ALT - 14 - no * 15.5 : UST + 14 + no * 15.5, yatik: true };
    if (yer === 25) return { x: 432, y: ORTA + (bende ? -1 : 1) * (64 + no * Math.min(46, 170 / Math.max(1, n - 1))) };
    const k = kapiYeri(yer);
    const aralik = n > 5 ? (4 * R * 2) / (n - 1) : R * 2;
    return { x: k.x, y: k.alt ? ALT - R - 2 - no * aralik : UST + R + 2 + no * aralik };
  }

  /** Pulları masanın yeni hâline getirir: fazla olan yığından eksik olana en az pul kayar. */
  function diz(o: Oda) {
    const goz = o.ben ?? 0;
    const olmali = new Map<string, number>();
    o.kapi.forEach((n, i) => n && olmali.set(anahtar(n > 0 ? 0 : 1, gozden(goz, i)), Math.abs(n)));
    for (const k of [0, 1]) {
      if (o.kirik[k]) olmali.set(anahtar(k, 25), o.kirik[k]);
      if (o.toplanan[k]) olmali.set(anahtar(k, 0), o.toplanan[k]);
    }
    let eski = pullar;
    if (eski.length !== 30) eski = Array.from({ length: 30 }, (_, id) => ({ id, kim: (id < 15 ? 0 : 1) as 0 | 1, yer: -1, no: 0 }));
    const yer = new Map<string, Pul[]>();
    const bosta: Pul[] = [];
    for (const p of [...eski].sort((a, b) => a.no - b.no)) {
      const a = anahtar(p.kim, p.yer);
      const l = yer.get(a) ?? [];
      if (l.length < (olmali.get(a) ?? 0)) yer.set(a, [...l, p]);
      else bosta.push(p);
    }
    const yeni: Pul[] = [];
    for (const [a, n] of olmali) {
      const [kim, y] = a.split(".").map(Number);
      const l = yer.get(a) ?? [];
      while (l.length < n) {
        const j = bosta.findIndex((p) => p.kim === kim);
        if (j < 0) break;
        l.push(bosta.splice(j, 1)[0]);
      }
      // Üst üste binen yığında çizim sırası (kimlik) ile yığın sırası aynı olsun.
      if (n > 5) l.sort((a, b) => a.id - b.id);
      l.forEach((p, no) => yeni.push(p.yer === y && p.no === no ? p : { ...p, yer: y, no }));
    }
    // Sıra değişmesin ki pullar yerinden kopmadan kaysın.
    pullar = yeni.sort((a, b) => a.id - b.id);
  }

  // Boş masanın önizlemesinde de pullar dizili dursun.
  $effect(() => {
    if (m.onizleme && oda) {
      const o = oda;
      untrack(() => diz(o));
    }
  });

  function geldi(y: Oda, o: Oda | null) {
    const once = pullar;
    diz(y);
    if (!o) return;
    if (y.asama === "oyun" && pullar.some((p, i) => p.yer !== once[i]?.yer)) ses("tas");
    if ((y.faz === "oyna" || y.faz === "gele") && (o.faz === "zar" || o.faz === "acilis")) ses("zar");
    if (y.faz === "acilis" && o.faz !== "acilis") ses("zar");
    if (y.asama === "oyun" && y.faz === "zar" && y.ben === y.sira && (o.sira !== y.sira || o.faz !== "zar")) ses("sira", 150);
    if (y.sonuc && !o.sonuc && y.ben !== null) ses(y.sonuc.kazanan === y.ben ? (y.sonuc.mac ? "buyuk" : "kazan") : "kaybet", 200);
  }

  // ---------------------------------------------------------------- Oynama
  const gidis = $derived(siram && oda ? oda.gidis : []);
  const nereden = $derived(new Set(gidis.map((g) => g[0])));
  let secili = $state<number | null>(null);
  let elde = $state<{ id: number; x: number; y: number; bx: number; by: number; tasindi: boolean; zatenSecili: boolean } | null>(null);
  let ustunde = $state<number | null>(null);
  let svg: SVGSVGElement | undefined = $state();
  const hedefler = $derived(secili === null ? [] : gidis.filter((g) => g[0] === secili).map((g) => g[1]));
  $effect(() => {
    if (secili !== null && !nereden.has(secili)) secili = null;
  });

  const nokta = (e: PointerEvent) => new DOMPoint(e.clientX, e.clientY).matrixTransform(svg!.getScreenCTM()!.inverse());
  /** Noktadaki yer (bakanın gözünden): 0 toplama kutusu, 25 kırık, 1-24 kapı. */
  function yeri(x: number, y: number): number | null {
    if (x > 838) return 0;
    if (x > 404 && x < 460) return 25;
    if (x < 32 || x > 832) return null;
    const c = x < 460 ? Math.floor((x - 32) / EN) : 6 + Math.floor((x - 460) / EN);
    return y > ORTA ? 12 - c : 13 + c;
  }
  function bas(e: PointerEvent) {
    if (e.button !== 0 || !siram || mesgul || !oda || oda.faz !== "oyna") return;
    const n = nokta(e);
    const y = yeri(n.x, n.y);
    if (y === null) return;
    if (secili !== null && hedefler.includes(y)) return void oyna(secili, y);
    if (!nereden.has(y)) return void (secili = null);
    const p = pullar.filter((p) => p.kim === ben && p.yer === y).sort((a, b) => b.no - a.no)[0];
    if (!p) return;
    elde = { id: p.id, x: n.x, y: n.y, bx: n.x, by: n.y, tasindi: false, zatenSecili: secili === y };
    secili = y;
  }
  function kaydir(e: PointerEvent) {
    if (!svg) return;
    const n = nokta(e);
    if (elde) {
      const tasindi = elde.tasindi || Math.hypot(n.x - elde.bx, n.y - elde.by) > 7;
      elde = { ...elde, x: n.x, y: n.y, tasindi };
      if (!tasindi) return;
    }
    const y = siram ? yeri(n.x, n.y) : null;
    ustunde = y !== null && (hedefler.includes(y) || (!elde && nereden.has(y))) ? y : null;
  }
  function birak(e: PointerEvent) {
    const f = elde;
    elde = null;
    if (!f || secili === null) return;
    if (!f.tasindi) {
      if (f.zatenSecili) secili = null;
      return;
    }
    const n = nokta(e);
    const y = yeri(n.x, n.y);
    if (y !== null && hedefler.includes(y)) void oyna(secili, y);
    else secili = null;
  }
  async function oyna(nerden: number, nereye: number) {
    secili = null;
    ustunde = null;
    // Pul hemen gider; sunucu kabul etmezse yerine döner.
    const p = pullar.filter((p) => p.kim === ben && p.yer === nerden).sort((a, b) => b.no - a.no)[0];
    if (p) {
      const no = boyu(p.kim, nereye);
      pullar = pullar.map((x) => (x.id === p.id ? { ...x, yer: nereye, no } : x));
      ses("tas");
    }
    if (!(await m.hamle("oyna", { nerden, nereye })) && m.oda) diz(m.oda);
  }
  function tus(e: KeyboardEvent) {
    if (e.code !== "Space" || !siram || mesgul || !oda || (e.target as HTMLElement).closest?.("button, input, textarea")) return;
    e.preventDefault();
    if (oda.faz === "zar") void m.hamle("zar");
    else if (oda.faz === "onay") void m.hamle("tamam");
  }

  function kalk() {
    const suruyor = oda?.asama === "oyun" || oda?.asama === "ara";
    if (suruyor && !confirm(oda?.giris ? "Oyun sürüyor: kalkarsan kaybedersin, girişin rakibine kalır. Kalkılsın mı?" : "Oyun sürüyor: kalkarsan kaybedersin. Kalkılsın mı?")) return;
    void m.hamle("kalk");
  }
  async function bilgisayarla() {
    if (m.odaId === null && !(await m.yeni())) return;
    void m.hamle("bot_ekle");
  }

  // ---------------------------------------------------------------- Görünenler
  /** Son sıradaki hamlelerin izi: rakibin ne oynadığı görünsün. */
  const izler = $derived.by(() => {
    if (!oda || oda.asama !== "oyun" || !oda.hamleler.length) return [];
    const kim = oda.faz === "zar" ? 1 - oda.sira : oda.sira;
    if (kim === ben) return [];
    const yer = (p: number) => (p === 0 || p === 25 ? p : kim === bakan ? p : 25 - p);
    const orta = (p: number) => {
      const k = konum(kim, yer(p), 0, 1);
      return p === 0 || p === 25 ? k : { x: k.x, y: yer(p) <= 12 ? k.y - 40 : k.y + 40 };
    };
    return oda.hamleler.map(([a, b]) => ({ a: orta(a), b: orta(b) }));
  });
  /** Zarlar: oynayanınki kendi yarısında; açılışta birer tane. */
  const zarlar = $derived.by(() => {
    if (!oda || oda.asama !== "oyun" || oda.faz === "zar" || !oda.zar[0]) return [];
    const x = (i: number) => (i === bakan ? 646 : 218);
    if (oda.faz === "acilis") return [0, 1].map((i) => ({ k: `a${i}`, x: x(i), n: oda.zar[i], kim: i, sonuk: i !== oda.sira }));
    const cift = oda.zar[0] === oda.zar[1];
    const l = cift ? Array(4).fill(oda.zar[0]) : oda.zar;
    const kalanlar = [...oda.kalan_zar];
    return l.map((n: number, j: number) => {
      const k = kalanlar.indexOf(n);
      if (k >= 0) kalanlar.splice(k, 1);
      return { k: `${oda.el_no}.${oda.sira}.${j}`, x: x(oda.sira) + (j - (l.length - 1) / 2) * 62, n, kim: oda.sira, sonuk: k < 0 && oda.faz !== "gele" };
    });
  });
  const durum = $derived.by(() => {
    if (!oda || oda.asama !== "oyun") return "";
    if (oda.faz === "acilis") return siram ? "Büyük attın, sen başlıyorsun" : `Büyük atan başlar: ${ad(oda.sira)}`;
    if (oda.faz === "gele") return siram ? "Gele! Oynayacak yerin yok" : `${ad(oda.sira)}: gele`;
    if (!siram) return `${ad(oda.sira)} ${oda.faz === "zar" ? "zar atıyor" : "oynuyor"}`;
    if (oda.faz === "zar") return "Sıra sende";
    if (oda.faz === "onay") return "Hamlen tamam";
    return oda.kirik[ben!] ? "Önce kırık pulunu sok" : secili !== null ? "Parlayan yere bırak" : "Parlayan pullarını oyna";
  });

  onMount(() => m.baslat());
</script>

<svelte:window onkeydown={tus} onpointermove={kaydir} onpointerup={birak} onpointercancel={() => (elde = null)} />

{#snippet ayarlar()}
  <div class="ayar">
    <span class="ayar-ad">Kaç sayıya<Bilgi>Her el bir sayı, mars iki sayı eder. Rakip hiç pul toplayamadan bitirirsen marstır.</Bilgi></span>
    <div class="secenekler">{#each HEDEFLER as [h, y] (h)}<button aria-pressed={hedef === h} onclick={() => (hedef = h)}>{y}</button>{/each}</div>
  </div>
  <div class="ayar">
    <span class="ayar-ad">Masaya giriş<Bilgi>İki oyuncu da girişi oyun başında öder, kazanan ikisini de alır.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayi(g)}</button>{/each}</div>
    {#if giris > altin}<AltinAz gerek={giris} {altin} />{/if}
  </div>
{/snippet}
{#snippet ek()}<button class="btn ghost" disabled={mesgul} onclick={bilgisayarla}>🤖 Bilgisayara karşı oyna</button>{/snippet}

{#snippet oyuncu(i: number)}
  {@const o = oda!}
  {@const k = o.oyuncular[i]}
  {@const sirada = o.asama === "oyun" && o.sira === i && o.faz !== "acilis"}
  <section class="oyuncu" data-koltuk={k?.kullanici ?? undefined} class:sirada>
    {#if k}
      <div class="kim">
        <span class="yuz r{i}">{#if k.bot}🤖{:else}<Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={44} nokta={false} />{/if}</span>
        <div class="kim-tx"><b>{k.ad}{i === ben ? " (sen)" : ""}</b><span>{RENK[i]}{o.galibiyet[i] ? ` · ${o.galibiyet[i]} galibiyet` : ""}</span></div>
        <MasaHediye kisi={k.kullanici} />
      </div>
      {#if o.hedef > 1}<div class="puanlar" title="{o.skor[i]} sayı">{#each Array(o.hedef) as _, j (j)}<i class:dolu={j < o.skor[i]}></i>{/each}</div>{/if}
      <div class="sayilar">
        <span><b>{o.uzaklik[i]}</b>Kalan yol</span>
        <span><b>{o.toplanan[i]}/15</b>Topladı</span>
      </div>
      {#if sirada && kalan >= 0 && !k.bot}<span class="sure"><i style:width="{Math.min(100, (kalan / o.sure) * 100)}%"></i></span>{/if}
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
    <span class="sub">{m.onizleme ? "Tavla · 2 kişi" : `${o.giris ? `Giriş ${sayi(o.giris)} altın` : "Altınsız"} · ${o.hedef === 1 ? "tek el" : `${o.hedef} sayılık oyun${o.el_no ? `, ${o.el_no}. el` : ""}`}`}</span>
    <NasilOynanir oyun="tavla" />
    <div class="acts">
      {#if ben !== null}
        {#if m.odaId !== null && (o.asama === "bekliyor" || o.asama === "bitti") && (o.bos_var || o.bot_var)}<Cagir oyun="tavla" id={m.odaId} oturan={o.oyuncular.map((x) => x?.kullanici)} />{/if}
        {#if m.odaId !== null}<Hediyeler oyun="tavla" id={m.odaId} oturan={o.oyuncular} bind:altin />{/if}
        {#if m.odaId !== null}<Tepkiler oyun="tavla" id={m.odaId} oturan={o.oyuncular.map((x) => x?.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
    <div class="alan" class:dar={!m.oturuyor || m.listeAcik}>
      <div class="tahta">
        <svg bind:this={svg} viewBox="0 0 940 640" class="cizim" class:tutulur={ustunde !== null && !elde} class:tutuyor={elde?.tasindi} onpointerdown={bas} role="application" aria-label="Tavla tahtası">
          <defs>
            <linearGradient id="tv-cerceve" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8a5a30" /><stop offset="0.5" stop-color="#5e3a1b" /><stop offset="1" stop-color="#3c230e" /></linearGradient>
            <linearGradient id="tv-zemin" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#3f2716" /><stop offset="0.5" stop-color="#2e1b0e" /><stop offset="1" stop-color="#3a2313" /></linearGradient>
            <linearGradient id="tv-a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f1dfb4" /><stop offset="1" stop-color="#cba869" /></linearGradient>
            <linearGradient id="tv-b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a33b42" /><stop offset="1" stop-color="#6d2028" /></linearGradient>
            <radialGradient id="tv-p0" cx="0.36" cy="0.3" r="0.8"><stop offset="0" stop-color="#fffdf4" /><stop offset="0.55" stop-color="#f0e2bf" /><stop offset="1" stop-color="#b99a62" /></radialGradient>
            <radialGradient id="tv-p1" cx="0.36" cy="0.3" r="0.8"><stop offset="0" stop-color="#6b625c" /><stop offset="0.5" stop-color="#2e2926" /><stop offset="1" stop-color="#0d0b0a" /></radialGradient>
          </defs>
          <rect width="940" height="640" rx="24" fill="url(#tv-cerceve)" />
          <rect x="7" y="7" width="926" height="626" rx="18" fill="none" stroke="#e3c270" stroke-width="1.6" opacity="0.6" />
          <rect x="26" y="24" width="384" height="592" rx="6" fill="url(#tv-zemin)" stroke="#1c0f06" stroke-width="3" />
          <rect x="454" y="24" width="384" height="592" rx="6" fill="url(#tv-zemin)" stroke="#1c0f06" stroke-width="3" />
          {#each [218, 646] as x (x)}
            <g transform="translate({x} 320)" fill="none" stroke="#e3c270" opacity="0.28"><rect x="-32" y="-32" width="64" height="64" stroke-width="2" /><rect x="-32" y="-32" width="64" height="64" stroke-width="2" transform="rotate(45)" /><circle r="20" stroke-width="1.5" /></g>
          {/each}
          {#each Array(24) as _, i (i)}
            {@const p = i + 1}
            <path d={ucgen(p)} fill={(p <= 12 ? p : p + 1) % 2 ? "url(#tv-a)" : "url(#tv-b)"} stroke="#1c0f06" stroke-width="1.4" stroke-opacity="0.7" />
          {/each}
          <!-- Ortadaki menteşe ve toplama kutusu -->
          <rect x="410" y="24" width="44" height="592" fill="#4a2c14" /><path d="M432 24V616" stroke="#1c0f06" stroke-width="2.5" />
          {#each [110, 530] as y (y)}<rect x="418" y={y - 22} width="28" height="44" rx="4" fill="#d9b65e" stroke="#7a5a1e" /><circle cx="432" cy={y - 12} r="2.6" fill="#7a5a1e" /><circle cx="432" cy={y + 12} r="2.6" fill="#7a5a1e" />{/each}
          {#each [24, 326] as y (y)}<rect x="848" y={y} width="62" height="290" rx="7" fill="#1f1108" stroke="#1c0f06" stroke-width="2" />{/each}

          {#each hedefler as h (h)}
            {#if h === 0}<rect class="hedef" x="848" y="326" width="62" height="290" rx="7" class:ustunde={ustunde === 0} />
            {:else}<path class="hedef" d={ucgen(h)} class:ustunde={ustunde === h} />{/if}
          {/each}

          {#each izler as z, i (i)}<path class="iz" d="M{z.a.x} {z.a.y}Q{(z.a.x + z.b.x) / 2} {(z.a.y + z.b.y) / 2 + (Math.abs(z.a.y - z.b.y) < 60 ? (z.a.y > ORTA ? -70 : 70) : 0)} {z.b.x} {z.b.y}" />{/each}

          {#each pullar as p (p.id)}
            {@const tasinan = elde?.tasindi && elde.id === p.id}
            {@const n = boyu(p.kim, p.yer)}
            {@const k = tasinan ? { x: elde!.x, y: elde!.y, yatik: false } : konum(p.kim, p.yer, p.no, n)}
            {@const oynar = p.kim === ben && p.no === n - 1 && nereden.has(p.yer) && !elde?.tasindi}
            <g class="pul" class:tasinan class:oynar class:secili={oynar && secili === p.yer} style:transform="translate({k.x}px, {k.y}px)">
              <g class="ic-pul" class:yatik={k.yatik}>
                <circle cy="3" r={R} fill="#000" opacity="0.4" />
                <circle r={R} fill="url(#tv-p{p.kim})" stroke={p.kim ? "#050404" : "#8b6d3a"} stroke-width="1.2" />
                <circle r="19" fill="none" stroke={p.kim ? "#d9b65e" : "#a07a3a"} stroke-width="1.6" opacity="0.8" />
                <path d="M-9 8V-3h4v3h3v-7h4v7h3v-3h4V8Z" fill={p.kim ? "#d9b65e" : "#a07a3a"} opacity="0.75" />
                <circle class="hale" r={R + 2.5} />
              </g>
            </g>
          {/each}

          {#each yigin as [a, n] (a)}
            {@const [kim, y] = a.split(".").map(Number)}
            {#if n > 5 && y > 0}
              {@const k = konum(kim, y, n - 1, n)}
              <g class="adet" transform="translate({k.x} {k.y})"><circle r="13" fill={kim ? "#d9b65e" : "#5a3b1e"} /><text y="5.5" text-anchor="middle" fill={kim ? "#1b1608" : "#fff6dc"}>{n}</text></g>
            {/if}
          {/each}

          {#each hedefler.filter((h) => h > 0) as h (h)}
            {@const n = boyu(bakan, h) + boyu(1 - bakan, h)}
            {@const k = konum(bakan, h, Math.min(n, 4), Math.min(n + 1, 5))}
            <circle class="konacak" cx={k.x} cy={k.y} r="12" />
          {/each}

          {#each zarlar as z (z.k)}<TavlaZar x={z.x} y={ORTA} n={z.n} koyu={z.kim === 1} sonuk={z.sonuk} />{/each}
        </svg>

        {#if o.asama === "oyun"}
          {#if siram && o.faz === "zar"}
            <div class="kat sag" transition:scale={{ start: 0.85, duration: 150 }}><button class="btn zar-at" disabled={mesgul} onclick={() => m.hamle("zar")}>🎲 Zar at</button></div>
          {/if}
          <div class="kat sol">
            {#if siram && (o.geri_al || o.faz === "onay")}
              <div class="acts">
                <button class="btn ghost koyu" disabled={mesgul || !o.geri_al} onclick={() => m.hamle("geri_al")}>↶ Geri al</button>
                {#if o.faz === "onay"}<button class="btn" disabled={mesgul} onclick={() => m.hamle("tamam")}><Icon name="check" size={16} />Tamam ({Math.ceil(kalan / 1000)})</button>{/if}
              </div>
            {/if}
          </div>
          {#if o.faz === "gele"}<div class="kat gele" class:sagda={o.sira === bakan} transition:scale={{ duration: 200, start: 0.6 }}><b>Gele!</b></div>{/if}
        {:else}
          <div class="ortu" transition:fade={{ duration: 160 }}>
            <div class="kart">
              {#if o.asama === "bekliyor"}
                {#if ben === null}
                  <b class="buyuk">{m.onizleme ? "Tavla" : `${m.bakilan?.sahip ?? "Arkadaş"} rakip arıyor`}</b>
                  <span>{m.onizleme ? "Arkadaşınla ya da bilgisayara karşı" : m.bakilan?.alt}</span>
                  {#if !m.onizleme && o.bos_var}<button class="btn" disabled={mesgul} onclick={() => m.otur()}><Icon name="users" size={16} />Karşısına otur</button>{/if}
                {:else if o.bos_var}
                  <b class="buyuk">Rakip bekleniyor</b>
                  <span>Yukarıdan arkadaşını çağır ya da bilgisayarla oyna.</span>
                  <button class="btn" disabled={mesgul} onclick={bilgisayarla}>🤖 Bilgisayarla oyna</button>
                {:else}
                  <b class="buyuk">{ad(0)} – {ad(1)}</b>
                  <span>Oyun {Math.ceil(Math.max(0, kalan) / 1000)} sn içinde başlıyor</span>
                  <button class="btn" disabled={mesgul} onclick={() => m.hamle("basla")}><Icon name="play" size={15} />Hemen başla</button>
                {/if}
              {:else if o.sonuc}
                {@const s = o.sonuc}
                <b class="buyuk">{s.mac ? "👑 " : ""}{s.kazanan === ben ? (s.mac ? "Kazandın!" : "Eli sen aldın") : `${o.oyuncular[s.kazanan]?.ad ?? "Rakip"} ${s.mac ? "kazandı" : "eli aldı"}`}</b>
                {#if s.mars}<span class="mars">{o.hedef > 1 ? "Mars! İki sayı" : "Mars!"}</span>{:else if s.hukmen}<span>Rakip oyunu bıraktı</span>{/if}
                {#if o.hedef > 1}<span class="skor">{o.skor[bakan]} – {o.skor[1 - bakan]}</span>{/if}
                {#if s.mac && o.aramizda}<span>Aranızda: <b>{o.aramizda[0]} – {o.aramizda[1]}</b></span>{/if}
                {#if s.kazanc > 0}<span class="kazanc">{s.kazanan === ben || ben === null ? `+${sayi(s.kazanc)} altın` : `−${sayi(o.giris)} altın`}</span>{/if}
                {#if o.asama === "ara"}<span>Sonraki el {Math.ceil(Math.max(0, kalan) / 1000)} sn içinde</span>
                {:else if ben !== null}
                  {#if o.bos_var}<button class="btn" disabled={mesgul} onclick={() => m.hamle("yeni_rakip")}><Icon name="users" size={16} />Yeni rakip bekle</button>
                  {:else if o.hazir[ben]}<span>{ad(1 - ben)} bekleniyor…</span>
                  {:else}
                    {#if o.hazir[1 - ben] && !o.oyuncular[1 - ben]?.bot}<span>{ad(1 - ben)} bir daha oynamak istiyor</span>{/if}
                    <button class="btn" disabled={mesgul} onclick={() => m.hamle("tekrar")}><Icon name="refresh" size={16} />Bir daha oyna</button>
                  {/if}
                {/if}
              {/if}
            </div>
          </div>
        {/if}
      </div>

      <aside class="yan">
        {@render oyuncu(1 - bakan)}
        <div class="orta-yazi">
          {#if o.aramizda && o.aramizda[0] + o.aramizda[1] > 0}<em title="Bugüne kadar bu rakibe karşı kazandığın ve kaybettiğin tavla">Aranızda {o.aramizda[0]} – {o.aramizda[1]}</em>{/if}
          {#if durum}<b class:sende={siram}>{durum}</b>{#if siram && o.faz !== "gele" && o.faz !== "acilis"}<span>{Math.ceil(Math.max(0, kalan) / 1000)} sn</span>{/if}{/if}
          {#each o.olaylar.slice(0, 4) as y, i (i)}<small>{y}</small>{/each}
        </div>
        {@render oyuncu(bakan)}
      </aside>
    </div>

    {#if !m.oturuyor || m.listeAcik}
      <MasaYani simge="tavla" kece="bordo" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(x) => oturulur("tavla", x)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} {ek} />
    {/if}
  </div>
{/if}

<style>
  .yukleniyor { align-self: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: center; }
  .alan { --yan: 236px; min-width: 0; display: grid; grid-template-columns: minmax(0, calc((100vh - 92px) * 940 / 640)) var(--yan); justify-content: center; gap: 16px; }
  .alan.dar { --yan: 196px; gap: 12px; }
  .tahta { position: relative; aspect-ratio: 940 / 640; border-radius: 2.6%; box-shadow: 0 24px 50px rgba(0, 0, 0, 0.6); align-self: start; }
  .cizim { display: block; width: 100%; height: 100%; touch-action: none; }
  .cizim.tutulur { cursor: pointer; }
  .cizim.tutuyor { cursor: grabbing; }
  .pul { transition: transform 0.34s cubic-bezier(0.3, 0.75, 0.3, 1); pointer-events: none; }
  .pul.tasinan { transition: none; }
  .ic-pul { transition: transform 0.34s; }
  .tasinan .ic-pul { transform: scale(1.12); }
  .ic-pul.yatik { transform: scale(1, 0.27); }
  .hale { fill: none; stroke: #ffe08a; stroke-width: 4; opacity: 0; }
  .oynar .hale { opacity: 0.95; animation: nabiz 1.3s ease-in-out infinite alternate; }
  .secili .hale { stroke: #7fe0a8; animation: none; opacity: 1; }
  @keyframes nabiz { from { opacity: 0.35; } }
  .adet { font: 800 16px var(--f-display); pointer-events: none; }
  .hedef { fill: rgba(98, 214, 150, 0.6); stroke: #7fe0a8; stroke-width: 3; animation: nabiz 0.9s ease-in-out infinite alternate; }
  .hedef.ustunde { fill: rgba(127, 224, 168, 0.8); animation: none; }
  .konacak { fill: #7fe0a8; stroke: #0f3a22; stroke-width: 2; pointer-events: none; }
  .iz { fill: none; stroke: #ffe08a; stroke-width: 4; stroke-dasharray: 3 9; stroke-linecap: round; opacity: 0.75; pointer-events: none; }

  .kat { position: absolute; top: 50%; transform: translate(-50%, -50%); }
  .kat.sag { left: 68.7%; }
  .kat.sol { left: 23.2%; }
  .zar-at { padding: 13px 28px; font-size: 18px; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.55); }
  .btn.koyu { background: rgba(20, 12, 6, 0.86); }
  .gele { left: 23.2%; margin-top: -11%; }
  .gele.sagda { left: 68.7%; }
  .gele b { display: block; padding: 6px 20px; border-radius: 999px; font: 800 22px var(--f-display); color: #1b1608; background: linear-gradient(180deg, #fff0bd, var(--gold)); box-shadow: 0 8px 22px rgba(0, 0, 0, 0.6); }

  .ortu { position: absolute; inset: 0; display: grid; place-items: center; border-radius: 2.6%; background: rgba(12, 7, 3, 0.5); }
  .kart { display: flex; flex-direction: column; align-items: center; gap: 9px; min-width: 280px; max-width: 86%; padding: 20px 28px; border-radius: 20px; text-align: center; color: #f6efd9; border: 1px solid rgba(227, 194, 112, 0.6); background: linear-gradient(180deg, #2a2118, #15110d); box-shadow: 0 20px 50px rgba(0, 0, 0, 0.65); }
  .kart span { font-size: 14px; color: rgba(255, 255, 255, 0.78); }
  .kart .btn { margin-top: 5px; }
  .buyuk { font: 800 23px var(--f-display); color: var(--gold-glow); }
  .kart .mars { padding: 3px 13px; border-radius: 999px; font-weight: 800; color: #1b1608; background: var(--gold); }
  .kart .skor { font: 800 30px var(--f-display); color: #fff; }
  .kart .kazanc { font-size: 17px; font-weight: 800; color: var(--gold-glow); }

  .yan { min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .oyuncu { position: relative; display: flex; flex-direction: column; gap: 11px; padding: 14px; border-radius: 18px; overflow: hidden; border: 1.5px solid rgba(227, 194, 112, 0.22); background: rgba(16, 11, 7, 0.78); transition: border-color 0.2s, box-shadow 0.2s; }
  .oyuncu.sirada { border-color: var(--gold); box-shadow: 0 0 22px rgba(227, 194, 112, 0.3); }
  .kim { display: flex; align-items: center; gap: 11px; }
  .yuz { flex: none; display: grid; place-items: center; width: 52px; height: 52px; border-radius: 50%; font-size: 26px; border: 4px solid; }
  .yuz.r0 { border-color: #f0e2bf; }
  .yuz.r1 { border-color: #0f0d0c; box-shadow: 0 0 0 1.5px #d9b65e; background: #1d1916; }
  .kim-tx { min-width: 0; display: flex; flex-direction: column; }
  .kim-tx b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; color: #f6f1e4; }
  .kim-tx span { font-size: 12.5px; color: rgba(255, 255, 255, 0.66); }
  .puanlar { display: flex; gap: 6px; }
  .puanlar i { flex: 1; height: 9px; border-radius: 5px; background: rgba(255, 255, 255, 0.12); }
  .puanlar i.dolu { background: linear-gradient(180deg, #f7e2a0, var(--gold)); }
  .sayilar { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .sayilar span { display: flex; flex-direction: column; padding: 7px 10px; border-radius: 11px; font-size: 12px; color: rgba(255, 255, 255, 0.66); background: rgba(255, 255, 255, 0.05); }
  .sayilar b { font: 800 18px var(--f-display); color: #fff; font-variant-numeric: tabular-nums; }
  .sure { position: absolute; left: 0; right: 0; bottom: 0; height: 4px; }
  .sure i { display: block; height: 100%; background: var(--gold); transition: width 0.25s linear; }
  .bos { display: flex; align-items: center; justify-content: center; gap: 8px; min-height: 92px; border: 2px dashed rgba(255, 255, 255, 0.24); border-radius: 13px; font-weight: 600; color: rgba(255, 255, 255, 0.72); background: none; }
  .bos:hover:not(:disabled) { border-color: var(--gold); color: var(--gold-glow); }
  .orta-yazi { flex: 1; display: flex; flex-direction: column; justify-content: center; gap: 5px; min-height: 110px; padding: 0 6px; text-align: center; }
  .orta-yazi b { font: 700 16px var(--f-display); color: #f6efd9; }
  .orta-yazi b.sende { color: var(--gold-glow); }
  .orta-yazi span { font-size: 14px; font-weight: 800; color: var(--gold); font-variant-numeric: tabular-nums; }
  .orta-yazi em { align-self: center; margin-bottom: 6px; padding: 4px 14px; border-radius: 999px; font: 700 13px var(--f-display); font-variant-numeric: tabular-nums; color: var(--gold-glow); background: rgba(227, 194, 112, 0.13); }
  .orta-yazi small { font-size: 12px; line-height: 1.4; color: rgba(255, 255, 255, 0.55); }
  .alan.dar .kim { gap: 8px; }
  .alan.dar .yuz { width: 40px; height: 40px; font-size: 20px; }
  @media (max-width: 1240px) { .alan.dar { grid-template-columns: minmax(0, 1fr); } .alan.dar .yan { display: grid; grid-template-columns: 1fr 1fr; } .alan.dar .orta-yazi { display: none; } }
  @media (max-width: 860px) { .alan { grid-template-columns: minmax(0, 1fr); } .yan { display: grid; grid-template-columns: 1fr 1fr; } .orta-yazi { grid-column: 1 / -1; grid-row: 1; min-height: 0; } .orta-yazi small { display: none; } }
</style>
