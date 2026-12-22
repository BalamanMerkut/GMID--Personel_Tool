<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Rulet (Avrupa, tek sıfır): lobi (yuvarlak masalar) → oda: ahşap çerçeveli çark, yeşil keçe bahis tablosu,
  // fişler. Herkes aynı çarkı görür; sonuç sunucuda belirlenir, çark o sayıya döner. Oda açıkken saniyede bir yenilenir.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import MasaLobisi, { type LobiOda, type LobiKoltuk } from "./MasaLobisi.svelte";
  import { odaListe, odaAc, odaGetir, odaHamle, kisa, type OdaCevap, type OdaOyunu } from "../../salon-oda";
  import { notify } from "../../toast.svelte";
  import { ses, tikirti } from "../../oyunSes";

  let { altin = $bindable(0), git }: { altin: number; git: (oyun: OdaOyunu) => void } = $props();
  /** Başka oyunun masasında oturuyorsa o masa (burada oturmadan önce kalkması gerekir). */
  let baska = $state<{ id: number; oyun: OdaOyunu } | null>(null);

  type Alan = { alan: string; toplam: number; benim: number; kisiler: string[] };
  type Oda = {
    asama: "bahis" | "donuyor" | "sonuc"; kalan: number; sonuc: number | null; gecmis: number[];
    istatistik: { kirmizi: number; siyah: number; sifir: number; toplam: number };
    bahisler: Alan[]; benim_toplam: number; onceki_var: boolean; kazananlar: { ad: string; net: number }[];
    koltuklar: (LobiKoltuk & { ben?: boolean })[]; oturdum: boolean; tur: number;
  };

  const SIRA = [0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29, 7, 28, 12, 35, 3, 26];
  const KIRMIZI = new Set([1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36]);
  const FISLER = [10, 50, 100, 500, 1000, 5000];
  const ACI = 360 / 37;
  const renk = (n: number) => (n === 0 ? "yesil" : KIRMIZI.has(n) ? "kirmizi" : "siyah");
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let odalar = $state<LobiOda[]>([]);
  let odaId = $state<number | null>(null);
  let oda = $state<Oda | null>(null);
  let mesgul = $state(false);
  let fis = $state(100);
  let zaman = $state(Date.now());
  let alindi = $state(Date.now());

  // Çark ve top açıları (derece); geçiş süresi ms (0 = anında).
  let cark = $state(0);
  let top = $state(0);
  let gecis = $state(0);
  let donenTur = -1;

  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (zaman - alindi)) : -1);
  const alanlar = $derived(Object.fromEntries((oda?.bahisler ?? []).map((a) => [a.alan, a])) as Record<string, Alan>);

  function hataGoster(e: unknown) {
    notify(String((e as Error).message ?? e), "coin");
  }

  function kazanir(alan: string, n: number): boolean {
    if (alan.startsWith("s:")) return Number(alan.slice(2)) === n;
    if (n === 0) return false;
    switch (alan) {
      case "kirmizi": return KIRMIZI.has(n);
      case "siyah": return !KIRMIZI.has(n);
      case "tek": return n % 2 === 1;
      case "cift": return n % 2 === 0;
      case "dusuk": return n <= 18;
      case "yuksek": return n >= 19;
      case "d1": return n <= 12;
      case "d2": return n >= 13 && n <= 24;
      case "d3": return n >= 25;
      case "k1": return n % 3 === 1;
      case "k2": return n % 3 === 2;
      case "k3": return n % 3 === 0;
    }
    return false;
  }

  function cevir(v: OdaCevap<Oda>) {
    altin = v.altin;
    if (!v.oda) {
      oda = null;
      odaId = null;
      void listeYukle();
      return;
    }
    const onceki = oda;
    oda = v.oda;
    if (onceki) {
      if (v.oda.benim_toplam > onceki.benim_toplam) ses("fis");
      if (v.oda.asama === "sonuc" && onceki.asama !== "sonuc" && onceki.benim_toplam > 0) {
        const ben = v.oda.koltuklar.find((k) => k?.ben)?.ad;
        const net = v.oda.kazananlar.find((k) => k.ad === ben)?.net ?? 0;
        if (net) ses(net > 0 ? "kazan" : "kaybet");
      }
    }
    alindi = Date.now();
    carkAyarla(v.oda, onceki === null);
  }

  // Çark dönüşü: sonuç belli olunca (dönüş aşaması) çarkı o cebe, topu tepeye getirir.
  function carkAyarla(o: Oda, ilk: boolean) {
    if (o.sonuc === null) return;
    const i = SIRA.indexOf(o.sonuc);
    const hedef = -i * ACI;
    if (o.asama === "donuyor" && donenTur !== o.tur && !ilk) {
      donenTur = o.tur;
      const sure = Math.max(1500, o.kalan - 400);
      gecis = sure;
      tikirti(sure, 45, 420);
      cark = cark + 360 * 4 + ((((hedef - cark) % 360) + 360) % 360);
      top = top - 360 * 7 - (((top % 360) + 360) % 360);
    } else if (ilk || donenTur !== o.tur) {
      donenTur = o.tur;
      gecis = 0;
      cark = hedef;
      top = 0;
    }
  }

  async function listeYukle() {
    try {
      const v = await odaListe("rulet");
      odalar = v.odalar;
      altin = v.altin;
      if (v.benim && v.benim_oyun === "rulet" && odaId === null) odaId = v.benim;
      baska = v.benim && v.benim_oyun && v.benim_oyun !== "rulet" ? { id: v.benim, oyun: v.benim_oyun } : null;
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

  const yeni = () => yap(() => odaAc<Oda>("rulet"));
  const katil = (id: number, yer: number | null) => yap(() => odaHamle<Oda>(id, "otur", yer === null ? {} : { yer }));
  const hamle = (eylem: string, ek: Record<string, unknown> = {}) => odaId !== null && yap(() => odaHamle<Oda>(odaId!, eylem, ek));
  const bahis = (alan: string) => {
    if (oda?.asama !== "bahis") return;
    if (fis > altin) return notify("Altının bu fişe yetmiyor", "coin");
    void hamle("bahis", { alan, miktar: fis });
  };

  onMount(() => {
    void listeYukle();
    const t = setInterval(() => (zaman = Date.now()), 200);
    const y = setInterval(() => {
      if (mesgul) return;
      if (odaId !== null) void odaYukle();
      else void listeYukle();
    }, 1000);
    return () => {
      clearInterval(t);
      clearInterval(y);
    };
  });

  $effect(() => {
    if (odaId !== null && !oda) void odaYukle();
  });

  // Çark dilimi (SVG yolu).
  function dilim(i: number, r0: number, r1: number) {
    const a0 = ((i - 0.5) * ACI - 90) * (Math.PI / 180);
    const a1 = ((i + 0.5) * ACI - 90) * (Math.PI / 180);
    const p = (r: number, a: number) => `${(r * Math.cos(a)).toFixed(2)} ${(r * Math.sin(a)).toFixed(2)}`;
    return `M${p(r1, a0)} A${r1} ${r1} 0 0 1 ${p(r1, a1)} L${p(r0, a1)} A${r0} ${r0} 0 0 0 ${p(r0, a0)}Z`;
  }
  const izgara = Array.from({ length: 36 }, (_, k) => k + 1).map((n) => ({ n, sutun: Math.ceil(n / 3) + 1, satir: 3 - ((n - 1) % 3) }));
  const DIS: [string, string, number, number][] = [
    ["dusuk", "1–18", 2, 4], ["cift", "ÇİFT", 4, 6], ["kirmizi", "", 6, 8], ["siyah", "", 8, 10], ["tek", "TEK", 10, 12], ["yuksek", "19–36", 12, 14],
  ];
</script>

{#snippet fisler(a: Alan | undefined)}
  {#if a}
    {#if a.benim > 0}<span class="fis-ust benim" title="Senin bahsin">{kisa(a.benim)}</span>{/if}
    {#if a.toplam - a.benim > 0}<span class="fis-ust baskasi" title={a.kisiler.join(", ")}>{a.kisiler.length > 1 ? `${a.kisiler.length} kişi` : (a.kisiler[0] ?? "").split(" ")[0]}</span>{/if}
  {/if}
{/snippet}

{#if !oda}
  <section class="panel giris">
    <div class="tx">
      <h3 class="h2"><OyunSimge ad="rulet" boy={20} />Rulet</h3>
      <span class="sub">Avrupa ruleti (tek sıfır). Aynı masadakiler birlikte bahis koyar, çark herkes için aynı anda döner. Sayı 36 kat, düzine ve sütun 3 kat, renk / tek-çift / yarı 2 kat öder.</span>
    </div>
  </section>
  <MasaLobisi {odalar} {baska} {git} kalkti={listeYukle} kece="bordo" simge="rulet" {mesgul} yeniAlt="8 kişilik çark masası" {yeni} {katil} />
{:else}
  {@const o = oda}
  {@const son = o.sonuc}
  <div class="ust">
    <div class="oyuncular">
      {#each o.koltuklar as k, i (i)}
        {#if k}<span class="oyuncu" class:ben={k.ben} title={k.ad}><Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={30} nokta={false} /></span>
        {:else}<button class="oyuncu bos" disabled title="Boş koltuk: arkadaşın lobiden + ile oturur" aria-label="Boş koltuk"><Icon name="plus" size={12} /></button>{/if}
      {/each}
    </div>
    <div class="acts">
      <span class="sub small">Tur {o.tur} · masadaki bahsin <b class="altin-yazi">{sayi(o.benim_toplam)}</b></span>
      <button class="btn ghost sm" disabled={mesgul} onclick={() => hamle("kalk")}>Masadan kalk</button>
    </div>
  </div>

  <div class="duzen">
    <section class="cark-alan">
      <div class="cark-cerceve">
        <svg viewBox="-160 -160 320 320" class="cark-svg" role="img" aria-label="Rulet çarkı">
          <defs>
            <radialGradient id="rt-ahsap" cx="50%" cy="40%" r="60%"><stop offset="0" stop-color="#8a5a2b" /><stop offset="1" stop-color="#3d2510" /></radialGradient>
            <radialGradient id="rt-koni" cx="45%" cy="40%" r="60%"><stop offset="0" stop-color="#6b4422" /><stop offset="0.7" stop-color="#3a230f" /><stop offset="1" stop-color="#22140a" /></radialGradient>
            <linearGradient id="rt-altin" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6e3a4" /><stop offset="0.5" stop-color="#c99a3c" /><stop offset="1" stop-color="#f0d878" /></linearGradient>
          </defs>
          <circle r="158" fill="url(#rt-ahsap)" />
          <circle r="147" fill="#1a120a" stroke="url(#rt-altin)" stroke-width="3" />
          <g class="donen" style:transform="rotate({cark}deg)" style:transition-duration="{gecis}ms">
            {#each SIRA as n, i (n)}
              <path d={dilim(i, 92, 142)} class="cep {renk(n)}" class:kazanan={o.asama === "sonuc" && son === n} />
              <text
                class="no"
                x={(127 * Math.cos(((i * ACI - 90) * Math.PI) / 180)).toFixed(2)}
                y={(127 * Math.sin(((i * ACI - 90) * Math.PI) / 180)).toFixed(2)}
                transform="rotate({i * ACI} {(127 * Math.cos(((i * ACI - 90) * Math.PI) / 180)).toFixed(2)} {(127 * Math.sin(((i * ACI - 90) * Math.PI) / 180)).toFixed(2)})">{n}</text>
            {/each}
            <circle r="112" fill="none" stroke="url(#rt-altin)" stroke-width="1.5" opacity="0.8" />
            <circle r="92" fill="url(#rt-koni)" stroke="url(#rt-altin)" stroke-width="2.5" />
            {#each [0, 90, 180, 270] as a (a)}
              <g transform="rotate({a})"><rect x="-3" y="-62" width="6" height="52" rx="3" fill="url(#rt-altin)" /><circle cy="-64" r="6" fill="url(#rt-altin)" /></g>
            {/each}
            <circle r="16" fill="url(#rt-altin)" stroke="#5b4214" stroke-width="1.5" />
          </g>
          <g class="donen top" style:transform="rotate({top}deg)" style:transition-duration="{gecis}ms">
            <circle cy="-101" r="6" fill="#fbfaf6" stroke="#9c9a92" stroke-width="0.8" />
            <circle cy="-102.5" cx="-1.8" r="1.8" fill="#fff" />
          </g>
          <path d="M0 -146 L-8 -160 L8 -160 Z" fill="url(#rt-altin)" stroke="#5b4214" stroke-width="1" />
        </svg>
      </div>
      <div class="durum-satir">
        {#if o.asama === "bahis"}
          <span class="pill-dur bahis">{kalan >= 0 ? `Bahisler açık · ${Math.ceil(kalan / 1000)} sn` : "İlk fiş konunca 20 sn sayılır"}</span>
        {:else if o.asama === "donuyor"}
          <span class="pill-dur doner">Bahisler kapandı · çark dönüyor…</span>
        {:else if son !== null}
          <span class="sonuc-top {renk(son)}">{son}</span>
          <span class="sonuc-yazi">{son === 0 ? "Sıfır" : `${KIRMIZI.has(son) ? "Kırmızı" : "Siyah"} · ${son % 2 ? "Tek" : "Çift"} · ${son <= 18 ? "1–18" : "19–36"}`}</span>
        {/if}
      </div>
      {#if o.asama === "bahis" && kalan >= 0}<div class="sure-cubuk"><i style:width="{(kalan / 20000) * 100}%"></i></div>{/if}
      {#if o.asama === "sonuc" && o.kazananlar.length}
        <div class="kazananlar">
          {#each o.kazananlar as k (k.ad)}<span class:arti={k.net > 0} class:eksi={k.net < 0}><b>{k.ad}</b>{k.net > 0 ? "+" : ""}{sayi(k.net)}</span>{/each}
        </div>
      {/if}
      <div class="gecmis" title="Son sayılar (en yenisi solda)">
        {#each o.gecmis as n, i (i)}<span class="top-kucuk {renk(n)}" class:yeni={i === 0}>{n}</span>{/each}
        {#if !o.gecmis.length}<span class="sub small">Henüz tur oynanmadı</span>{/if}
      </div>
      {#if o.istatistik.toplam > 0}
        {@const s = o.istatistik}
        <div class="istat" title="Son {s.toplam} turda renklerin payı">
          <span class="kirmizi" style:flex={s.kirmizi || 0.0001}>{Math.round((s.kirmizi / s.toplam) * 100)}%</span>
          {#if s.sifir}<span class="yesil" style:flex={s.sifir}></span>{/if}
          <span class="siyah" style:flex={s.siyah || 0.0001}>{Math.round((s.siyah / s.toplam) * 100)}%</span>
        </div>
      {/if}
    </section>

    <section class="kece-alan">
      <div class="tablo" class:kapali={o.asama !== "bahis"}>
        <button class="hucre sifir yesil" class:isik={o.asama === "sonuc" && son === 0} style:grid-row="1 / 4" style:grid-column="1" onclick={() => bahis("s:0")}>0{@render fisler(alanlar["s:0"])}</button>
        {#each izgara as h (h.n)}
          <button class="hucre {renk(h.n)}" class:isik={o.asama === "sonuc" && son === h.n} style:grid-row={h.satir} style:grid-column={h.sutun} onclick={() => bahis(`s:${h.n}`)}><span class="no-yazi">{h.n}</span>{@render fisler(alanlar[`s:${h.n}`])}</button>
        {/each}
        {#each [["k3", 1], ["k2", 2], ["k1", 3]] as [k, satir] (k)}
          <button class="hucre dis" class:isik={o.asama === "sonuc" && son !== null && kazanir(String(k), son)} style:grid-row={satir} style:grid-column="14" onclick={() => bahis(String(k))}>2:1{@render fisler(alanlar[String(k)])}</button>
        {/each}
        {#each [["d1", "1. düzine", 2], ["d2", "2. düzine", 6], ["d3", "3. düzine", 10]] as [d, yazi, bas] (d)}
          <button class="hucre dis" class:isik={o.asama === "sonuc" && son !== null && kazanir(String(d), son)} style:grid-row="4" style:grid-column="{bas} / {Number(bas) + 4}" onclick={() => bahis(String(d))}>{yazi}{@render fisler(alanlar[String(d)])}</button>
        {/each}
        {#each DIS as [a, yazi, b, s] (a)}
          <button class="hucre dis" class:isik={o.asama === "sonuc" && son !== null && kazanir(a, son)} style:grid-row="5" style:grid-column="{b} / {s}" onclick={() => bahis(a)}>
            {#if a === "kirmizi"}<i class="elmas kirmizi"></i>{:else if a === "siyah"}<i class="elmas siyah"></i>{:else}{yazi}{/if}{@render fisler(alanlar[a])}
          </button>
        {/each}
      </div>

      <div class="fis-satir">
        <div class="fis-sec" role="radiogroup" aria-label="Fiş değeri">
          {#each FISLER as f (f)}
            <button class="fis f{f}" class:secili={fis === f} disabled={f > altin} role="radio" aria-checked={fis === f} onclick={() => (fis = f)}>{kisa(f)}</button>
          {/each}
        </div>
        <div class="acts">
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || !o.onceki_var} onclick={() => hamle("tekrarla")} title="Önceki turdaki bahislerini yeniden koy"><Icon name="replay" size={14} />Tekrarla</button>
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || o.benim_toplam === 0 || o.benim_toplam > altin} onclick={() => hamle("ikiye")} title="Masadaki bütün fişlerini ikiye katla">×2</button>
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || o.benim_toplam === 0} onclick={() => hamle("geri_al")}><Icon name="undo" size={14} />Geri al</button>
        </div>
      </div>
      <p class="sub small ipucu">Fiş seç, tablodaki bir alana tıkla. Aynı alana tekrar tıklamak fişi büyütür. Çark dönmeden "Geri al" ile altının geri gelir.</p>
    </section>
  </div>
{/if}

<style>
  .giris { display: flex; align-items: center; gap: 14px; }
  .giris .tx { display: flex; flex-direction: column; gap: 4px; }
  .h2 { display: flex; align-items: center; gap: 8px; }
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .altin-yazi { color: var(--gold-glow); }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .oyuncular { display: flex; gap: 6px; align-items: center; }
  .oyuncu { display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; box-shadow: 0 0 0 2px var(--line-2); }
  .oyuncu.ben { box-shadow: 0 0 0 2px var(--gold); }
  .oyuncu.bos { border: 2px dashed #5c6168; box-shadow: none; background: transparent; color: #6b7077; padding: 0; }

  .duzen { display: grid; grid-template-columns: minmax(260px, 340px) 1fr; gap: 16px; align-items: start; }
  .cark-alan {
    display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 18px; border-radius: 24px;
    background: radial-gradient(circle at 50% 30%, #4a1620, #2a0c12 70%); border: 1px solid #5a2430;
    box-shadow: inset 0 0 50px rgba(0, 0, 0, 0.5);
  }
  .cark-cerceve { position: relative; width: 100%; max-width: 300px; aspect-ratio: 1; filter: drop-shadow(0 14px 24px rgba(0, 0, 0, 0.55)); }
  .cark-svg { width: 100%; height: 100%; display: block; }
  .donen { transform-box: view-box; transform-origin: 0 0; transition-property: transform; transition-timing-function: cubic-bezier(0.12, 0.62, 0.16, 1); }
  .cep { stroke: #c9a24e; stroke-width: 0.8; }
  .cep.kirmizi { fill: #b3202b; }
  .cep.siyah { fill: #17181b; }
  .cep.yesil { fill: #12814a; }
  .cep.kazanan { filter: brightness(1.6); }
  .no { fill: #fbf6e8; font: 700 11px var(--f-display); text-anchor: middle; dominant-baseline: central; }
  .sure-cubuk { width: 100%; height: 4px; border-radius: 999px; background: rgba(0, 0, 0, 0.35); overflow: hidden; }
  .sure-cubuk i { display: block; height: 100%; background: linear-gradient(90deg, var(--gold-dim), var(--gold-glow)); transition: width 0.2s linear; }
  .durum-satir { display: flex; align-items: center; gap: 10px; min-height: 40px; }
  .pill-dur { padding: 6px 14px; border-radius: 999px; font-size: 13px; font-weight: 700; }
  .pill-dur.bahis { background: rgba(92, 192, 138, 0.16); color: #8fe0b4; }
  .pill-dur.doner { background: rgba(227, 194, 112, 0.16); color: var(--gold-glow); }
  .sonuc-top { width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center; font: 800 18px var(--f-display); color: #fff; box-shadow: 0 0 0 3px rgba(255, 255, 255, 0.85), 0 0 18px rgba(255, 255, 255, 0.35); animation: patla 0.5s ease-out; }
  .sonuc-yazi { font-weight: 700; color: #f3e9d2; }
  .kazananlar { display: flex; flex-wrap: wrap; justify-content: center; gap: 6px; }
  .kazananlar span { display: inline-flex; gap: 6px; padding: 4px 10px; border-radius: 999px; background: rgba(0, 0, 0, 0.3); font-size: 12.5px; color: #ddd; }
  .kazananlar .arti { color: #8fe0b4; }
  .kazananlar .eksi { color: #f0a0a0; }
  .gecmis { display: flex; flex-wrap: wrap; justify-content: center; gap: 4px; }
  .top-kucuk { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; font-size: 11px; font-weight: 800; color: #fff; opacity: 0.8; }
  .top-kucuk.yeni { opacity: 1; box-shadow: 0 0 0 2px var(--gold); }
  .kirmizi { background: #b3202b; }
  .siyah { background: #1c1d21; }
  .yesil { background: #12814a; }
  .istat { display: flex; width: 100%; height: 18px; border-radius: 999px; overflow: hidden; font-size: 10.5px; font-weight: 800; color: #fff; }
  .istat span { display: grid; place-items: center; min-width: 0; }

  .kece-alan {
    display: flex; flex-direction: column; gap: 12px; padding: 18px; border-radius: 24px;
    background: radial-gradient(ellipse at 50% 35%, #23794d, #0f3d27 80%); border: 8px solid #4a2f17;
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.3), inset 0 0 50px rgba(0, 0, 0, 0.45), 0 10px 26px rgba(0, 0, 0, 0.4);
  }
  .tablo { display: grid; grid-template-columns: 1.1fr repeat(12, 1fr) 1.15fr; grid-template-rows: repeat(3, minmax(44px, 1fr)) 40px 40px; gap: 3px; }
  .tablo.kapali .hucre { cursor: not-allowed; filter: saturate(0.7) brightness(0.8); }
  .tablo.kapali .hucre.isik { filter: none; }
  .hucre {
    position: relative; display: grid; place-items: center; border: 1.5px solid rgba(255, 255, 255, 0.55); border-radius: 6px; padding: 0;
    color: #fff; font: 800 14px var(--f-display); cursor: pointer; transition: transform 0.12s, box-shadow 0.12s, filter 0.2s;
  }
  .hucre:hover { box-shadow: 0 0 0 2px var(--gold-glow), 0 0 14px rgba(240, 216, 120, 0.5); z-index: 2; }
  .hucre:active { transform: scale(0.96); }
  .hucre.dis { background: rgba(255, 255, 255, 0.04); font-size: 12px; letter-spacing: 0.03em; }
  .hucre.sifir { font-size: 18px; border-radius: 22px 6px 6px 22px; }
  .hucre.isik { animation: isik 0.9s ease-in-out infinite alternate; z-index: 3; }
  .no-yazi { text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6); }
  .elmas { width: 26px; height: 16px; clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%); border: none; }
  .elmas.kirmizi { background: #d1323d; }
  .elmas.siyah { background: #0c0c0e; outline: 1px solid #fff; }
  .fis-ust {
    position: absolute; z-index: 1; display: grid; place-items: center; min-width: 26px; height: 26px; padding: 0 4px; border-radius: 999px;
    font-size: 10px; font-weight: 800; pointer-events: none;
  }
  .fis-ust.benim { top: 50%; left: 50%; transform: translate(-50%, -50%); background: repeating-conic-gradient(#e3c270 0 15deg, #f6efd9 15deg 30deg); color: #1b1608; box-shadow: 0 0 0 2px #1b1608 inset, 0 0 0 3px #e3c270 inset, 0 3px 6px rgba(0, 0, 0, 0.6); animation: dus 0.25s ease-out; }
  .fis-ust.baskasi { right: -4px; top: -6px; min-width: 0; height: 17px; padding: 0 6px; font-size: 9.5px; background: #e9e6df; color: #2a2a2a; box-shadow: 0 2px 4px rgba(0, 0, 0, 0.5); max-width: 70px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .fis-satir { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .fis-sec { display: flex; gap: 8px; flex-wrap: wrap; }
  .fis {
    --r: #e9e4d8; --y: #2a2a2a;
    width: 46px; height: 46px; border-radius: 50%; border: none; cursor: pointer; font: 800 12px var(--f-display); color: var(--y);
    background: radial-gradient(circle, var(--r) 0 54%, transparent 55%), repeating-conic-gradient(var(--r) 0 20deg, #fff 20deg 40deg);
    box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.35), 0 4px 8px rgba(0, 0, 0, 0.5), inset 0 0 0 4px rgba(0, 0, 0, 0.12);
    transition: transform 0.15s, box-shadow 0.15s;
  }
  .fis:hover:not(:disabled) { transform: translateY(-3px); }
  .fis.secili { transform: translateY(-5px) scale(1.06); box-shadow: 0 0 0 3px var(--gold-glow), 0 8px 16px rgba(0, 0, 0, 0.55); }
  .fis:disabled { opacity: 0.35; cursor: not-allowed; }
  .f50 { --r: #c0392b; --y: #fff; }
  .f100 { --r: #2e6bd1; --y: #fff; }
  .f500 { --r: #7b3fb8; --y: #fff; }
  .f1000 { --r: #1d1d1d; --y: #f0d878; }
  .f5000 { --r: #d4a73a; --y: #1b1608; }
  .ipucu { color: rgba(236, 231, 218, 0.7); }

  @keyframes isik { from { box-shadow: 0 0 0 2px var(--gold-glow), 0 0 10px rgba(240, 216, 120, 0.5); } to { box-shadow: 0 0 0 3px #fff, 0 0 26px rgba(240, 216, 120, 0.95); } }
  @keyframes dus { from { transform: translate(-50%, -90%) scale(1.3); opacity: 0; } }
  @keyframes patla { from { transform: scale(0.4); opacity: 0; } }
  @media (max-width: 900px) {
    .duzen { grid-template-columns: 1fr; }
  }
</style>
