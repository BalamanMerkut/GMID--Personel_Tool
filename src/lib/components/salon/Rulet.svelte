<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Rulet: solda dönen ahşap çark ve son sayılar, sağda keçe bahis tablosu, altta fişler. Fiş sürüklenip bırakılır ya
  // da seçilip tıklanır; sayıların arasına konan fiş ikisine (köşede dördüne) birden oynar. Masadaki fiş de
  // sürüklenir, tablonun dışına bırakılınca geri alınır. Sonucu sunucu belirler; çark o sayıya döndürülür.
  import Bilgi from "../Bilgi.svelte";
  import { onMount, untrack } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Cagir from "./Cagir.svelte";
  import Hediyeler from "./Hediyeler.svelte";
  import MasaHediye from "./MasaHediye.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import { kisa, type LobiKoltuk, type OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { notify } from "../../toast.svelte";
  import { ses, tikirti } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Alan = { alan: string; toplam: number; benim: number; kisiler: string[] };
  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Oda = {
    asama: "bahis" | "donuyor" | "sonuc"; kalan: number; sonuc: number | null; gecmis: number[];
    istatistik: { kirmizi: number; siyah: number; sifir: number; toplam: number };
    bahisler: Alan[]; benim_toplam: number; onceki_var: boolean; kazananlar: { ad: string; net: number }[];
    koltuklar: Kol[]; oturdum: boolean; tur: number;
  };

  const SIRA = [0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29, 7, 28, 12, 35, 3, 26];
  const KIRMIZI = new Set([1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36]);
  const FISLER = [10, 50, 100, 500, 1000, 5000];
  const ACI = 360 / 37;
  const renk = (n: number) => (n === 0 ? "yesil" : KIRMIZI.has(n) ? "kirmizi" : "siyah");
  /** Yığının rengi: içindeki en büyük fişinki. */
  const fisRengi = (n: number) => `f${[...FISLER].reverse().find((f) => f <= n) ?? 10}`;
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  const m = new OdaMasasi<Oda>("rulet", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi });
  const oda = $derived(m.oda);
  const mesgul = $derived(m.mesgul);
  let fis = $state(100);

  // Çark ve top açıları (derece); geçiş süresi ms (0 = anında).
  let cark = $state(0);
  let top = $state(0);
  let gecis = $state(0);
  let donenTur = -1;

  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  const alanlar = $derived(Object.fromEntries((oda?.bahisler ?? []).map((a) => [a.alan, a])) as Record<string, Alan>);
  const araFisler = $derived((oda?.bahisler ?? []).filter((a) => a.alan.startsWith("n:")));

  const sayilari = (alan: string) => alan.slice(2).split("-").map(Number);
  function kazanir(alan: string, n: number): boolean {
    if (alan[1] === ":") return sayilari(alan).includes(n);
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

  function geldi(yeni: Oda, onceki: Oda | null) {
    if (onceki) {
      if (yeni.benim_toplam > onceki.benim_toplam) ses("fis");
      if (yeni.asama === "sonuc" && onceki.asama !== "sonuc" && onceki.benim_toplam > 0) {
        const ben = yeni.koltuklar.find((k) => k?.ben)?.ad;
        const net = yeni.kazananlar.find((k) => k.ad === ben)?.net ?? 0;
        if (net) ses(net > 0 ? "kazan" : "kaybet");
      }
    }
    carkAyarla(yeni, onceki === null);
  }

  // Çark dönüşü: dönüş aşaması görülünce (masaya o sırada girilse de) çarkı çıkan cebe, topu tepeye getirir. Bahis açıkken `sonuc`
  // hâlâ bir önceki turundur: tur yalnız gerçekten dönünce "döndü" sayılır.
  function carkAyarla(o: Oda, ilk: boolean) {
    if (o.sonuc === null) return;
    const hedefAci = -SIRA.indexOf(o.sonuc) * ACI;
    if (o.asama === "donuyor") {
      if (donenTur === o.tur) return;
      donenTur = o.tur;
      const dondur = () => {
        const sure = Math.max(1500, o.kalan - 400);
        gecis = sure;
        tikirti(sure, 45, 420);
        cark = cark + 360 * 4 + ((((hedefAci - cark) % 360) + 360) % 360);
        top = top - 360 * 7 - (((top % 360) + 360) % 360);
      };
      // Masa yeni açıldıysa çark daha çizilmedi: çizilmeden verilen dönüş görünmez, doğrudan sonuca atlar.
      if (ilk) requestAnimationFrame(() => requestAnimationFrame(dondur));
      else dondur();
    } else if (ilk || (o.asama === "sonuc" && donenTur !== o.tur)) {
      // Dönüşü kaçıran (pencere kapalıydı, internet koptu) doğrudan sonucu görür.
      if (o.asama === "sonuc") donenTur = o.tur;
      gecis = 0;
      cark = hedefAci;
      top = 0;
    }
  }

  onMount(() => m.baslat(200));

  // ---- Bahis koyma: tıkla ya da fişi sürükle bırak
  let tablo = $state<HTMLDivElement>();
  /** Farenin (ya da sürüklenen fişin) altındaki bahis alanı. */
  let hedef = $state<string | null>(null);
  /** Elde tutulan fiş; `alan` doluysa masadan alınmış. */
  let elde = $state<{ miktar: number; alan: string | null; x: number; y: number; bx: number; by: number; tasindi: boolean } | null>(null);
  let tikYut = false;

  const sayiAlani = (n: number[]) => (n.length === 1 ? `s:${n[0]}` : `n:${n.join("-")}`);

  /** Ekrandaki noktanın bahis alanı: hücrenin ortası tek sayı, kenarı iki sayının arası, köşesi dört sayı. */
  function alanBul(x: number, y: number): string | null {
    for (const el of tablo?.querySelectorAll<HTMLElement>("[data-alan]") ?? []) {
      const r = el.getBoundingClientRect();
      if (x < r.left - 2 || x > r.right + 2 || y < r.top - 2 || y > r.bottom + 2) continue;
      const alan = el.dataset.alan!;
      let [fx, fy] = [(x - r.left) / r.width, (y - r.top) / r.height];
      let n: number;
      if (alan === "s:0") {
        // Sıfırın sağ kenarı 1-2-3'ün sol kenarıdır.
        if (fx < 0.78) return alan;
        const satir = Math.max(0, Math.min(2, Math.floor(fy * 3)));
        [n, fx, fy] = [3 - satir, 0, fy * 3 - satir];
      } else if (/^d[123]$/.test(alan)) {
        // Düzinelerin üst kenarı alt sıradaki sayıların alt kenarıdır (üçlü, altılı).
        if (fy > 0.24) return alan;
        const k = Math.max(0, Math.min(3, Math.floor(fx * 4)));
        [n, fx, fy] = [(Number(alan[1]) - 1) * 12 + k * 3 + 1, fx * 4 - k, 1];
      } else if (alan.startsWith("s:")) n = Number(alan.slice(2));
      else return alan;

      const [sol, sag, ust, alt] = [fx < 0.25, fx > 0.75, fy < 0.25, fy > 0.75];
      // Üst üste iki sayının alttaki (tabloda 1 altta, 3 üstte).
      const cift = ust && n % 3 !== 0 ? n : alt && n % 3 !== 1 ? n - 1 : null;
      const sira = alt && n % 3 === 1;
      if (sol && n <= 3) return sayiAlani(cift !== null ? [0, cift, cift + 1] : sira ? [0, 1, 2, 3] : [0, n]);
      const h = sol ? n - 3 : sag && n <= 33 ? n : null;
      if (h !== null && cift !== null) {
        const k = h + cift - n;
        return sayiAlani([k, k + 1, k + 3, k + 4]);
      }
      if (h !== null) return sayiAlani(sira ? [h, h + 1, h + 2, h + 3, h + 4, h + 5] : [h, h + 3]);
      if (cift !== null) return sayiAlani([cift, cift + 1]);
      return sayiAlani(sira ? [n, n + 1, n + 2] : [n]);
    }
    return null;
  }

  const sutunu = (n: number) => Math.ceil(n / 3) + 1;
  const satiri = (n: number) => 3 - ((n - 1) % 3);
  /** Araya konan fişin tablodaki yeri. */
  function araYeri(alan: string): string {
    const n = sayilari(alan).filter((x) => x > 0);
    const sifirli = alan.startsWith("n:0-");
    const [a, z] = [n[0], n[n.length - 1]];
    const altta = n.length === 3 || n.length === 6;
    const satir = altta ? "3" : `${Math.min(...n.map(satiri))} / ${Math.max(...n.map(satiri)) + 1}`;
    const kay = `translate(${sifirli ? "-50%" : "0"}, ${altta ? "50%" : "0"})`;
    return `grid-row:${satir};grid-column:${sutunu(a)} / ${sutunu(z) + 1};justify-self:${sifirli ? "start" : "center"};align-self:${altta ? "end" : "center"};translate:${kay.slice(10, -1).replace(",", "")}`;
  }

  const ARA_ADI: Record<number, string> = { 2: "İkili", 3: "Üçlü", 4: "Dörtlü", 6: "Altılı" };
  const AD: Record<string, string> = {
    kirmizi: "Kırmızı", siyah: "Siyah", tek: "Tek sayılar", cift: "Çift sayılar", dusuk: "1–18", yuksek: "19–36",
    d1: "1. düzine", d2: "2. düzine", d3: "3. düzine", k1: "Alt sütun", k2: "Orta sütun", k3: "Üst sütun",
  };
  function alanAdi(alan: string): string {
    if (alan[1] !== ":") return `${AD[alan]} · ${/^[dk]\d$/.test(alan) ? 3 : 2} kat öder`;
    const n = sayilari(alan);
    return `${n.length === 1 ? "Tek sayı" : ARA_ADI[n.length]}: ${n.join(", ")} · ${36 / n.length} kat öder`;
  }

  // Hızlı art arda konan fişler sıraya girer; hiçbiri kaybolmaz.
  let sirada: [string, number][] = [];
  let isleniyor = false;
  async function koy(alan: string, miktar: number) {
    if (oda?.asama !== "bahis") return notify("Bahisler kapandı, çark dönüyor", "coin");
    if (miktar > altin) return notify("Altının bu fişe yetmiyor", "coin");
    sirada.push([alan, miktar]);
    if (isleniyor) return;
    isleniyor = true;
    try {
      // Oturmadan fiş koyan masaya oturmuş olur.
      if (!m.oturuyor) {
        if (!(await m.otur())) return;
        // Yandaki liste kapanıp tablo büyümesin: sıradaki fiş yanlış sayıya düşerdi.
        m.listeAcik = true;
      }
      while (sirada.length) {
        const [a, n] = sirada.shift()!;
        if (!(await m.hamle("bahis", { alan: a, miktar: n }))) return;
      }
    } finally {
      sirada = [];
      isleniyor = false;
    }
  }

  function tikla(e: MouseEvent) {
    if (tikYut) return;
    const alan = e.detail === 0 ? (e.target as HTMLElement).closest<HTMLElement>("[data-alan]")?.dataset.alan : alanBul(e.clientX, e.clientY);
    if (alan) void koy(alan, fis);
  }
  function tut(e: PointerEvent, miktar: number, alan: string | null = null) {
    if (e.button !== 0) return;
    // Dokunmatikte işaretçi basılan düğmeye kilitlenmesin.
    (e.target as HTMLElement).releasePointerCapture?.(e.pointerId);
    elde = { miktar, alan, x: e.clientX, y: e.clientY, bx: e.clientX, by: e.clientY, tasindi: false };
  }
  function masadanTut(e: PointerEvent) {
    const alan = alanBul(e.clientX, e.clientY);
    const benim = alan && oda?.asama === "bahis" ? alanlar[alan]?.benim : 0;
    if (alan && benim) tut(e, benim, alan);
  }
  function kaydir(e: PointerEvent) {
    if (!elde) return;
    if (!elde.tasindi && Math.hypot(e.clientX - elde.bx, e.clientY - elde.by) < 7) return;
    elde = { ...elde, x: e.clientX, y: e.clientY, tasindi: true };
    hedef = alanBul(e.clientX, e.clientY);
  }
  function birak(e: PointerEvent) {
    const f = elde;
    elde = null;
    if (!f?.tasindi) return;
    tikYut = true;
    setTimeout(() => (tikYut = false));
    const alan = alanBul(e.clientX, e.clientY);
    hedef = null;
    if (f.alan === null) {
      if (alan) void koy(alan, f.miktar);
    } else if (alan !== f.alan) void m.hamle("tasi", { alan: f.alan, yeni: alan });
  }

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

{#snippet fisler(a: Alan | undefined, tutulan: string | null = null)}
  {#if a}
    {#if a.benim > 0}<span class="fis-ust benim {fisRengi(a.benim)}" class:kalkti={tutulan === a.alan} title="Senin bahsin">{kisa(a.benim)}</span>{/if}
    {#if a.toplam - a.benim > 0}<span class="fis-ust baskasi" title={a.kisiler.join(", ")}>{a.kisiler.length > 1 ? `${a.kisiler.length} kişi` : (a.kisiler[0] ?? "").split(" ")[0]}</span>{/if}
  {/if}
{/snippet}

<svelte:window onpointermove={kaydir} onpointerup={birak} onpointercancel={() => (elde = hedef = null)} />

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else}
<div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
  <div class="masa-ana">
{#if oda}
  {@const o = oda}
  {@const son = o.sonuc}
  <div class="ust">
    <div class="oyuncular">
      {#each o.koltuklar as k, i (i)}
        {#if k}<span class="oyuncu" data-koltuk={k.kullanici ?? undefined} class:ben={k.ben} title={k.ad}><Avatar kisi={{ id: k.kullanici ?? `k${i}`, ad: k.ad, avatar: k.avatar }} boy={30} nokta={false} /></span><MasaHediye kisi={k.kullanici} boy={34} />
        {:else}<button class="oyuncu bos" disabled={mesgul || o.oturdum} onclick={() => m.otur(i)} title={o.oturdum ? "Boş koltuk: arkadaşın masayı açıp oturabilir" : "Bu koltuğa otur"} aria-label="Boş koltuk"><Icon name="plus" size={12} /></button>{/if}
      {/each}
    </div>
    <NasilOynanir oyun="rulet" />
    {#if m.oturuyor}
      <div class="acts">
        {#if m.odaId !== null && o.koltuklar.some((x) => !x)}<Cagir oyun="rulet" id={m.odaId} oturan={o.koltuklar.map((x) => x?.kullanici)} />{/if}
        {#if m.odaId !== null}<Hediyeler oyun="rulet" id={m.odaId} oturan={o.koltuklar} bind:altin />{/if}
        {#if m.odaId !== null}<Tepkiler oyun="rulet" id={m.odaId} oturan={o.koltuklar.map((x) => x?.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <span class="sub small">Tur {o.tur} · masadaki bahsin <b class="altin-yazi">{sayi(o.benim_toplam)}</b></span>
        <button class="btn ghost sm" disabled={mesgul} onclick={() => m.hamle("kalk")}>Masadan kalk</button>
      </div>
    {:else}
      <span class="sub">Fişini tabloya bırakman da yeter, masaya oturmuş olursun</span>
    {/if}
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
          <g class="donen" style:transform="rotate({cark}deg)" style:transition-duration|important="{gecis}ms">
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
          <g class="donen top" style:transform="rotate({top}deg)" style:transition-duration|important="{gecis}ms">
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
      <!-- Fare olayları hücre düğmelerinden gelir; tablo yalnız araları (iki sayının ortası, köşe) hesaplar. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div
        class="tablo"
        class:kapali={o.asama !== "bahis"}
        class:tasiniyor={elde?.tasindi}
        bind:this={tablo}
        onclick={tikla}
        onpointerdown={masadanTut}
        onpointermove={(e) => !elde && e.pointerType === "mouse" && (hedef = o.asama === "bahis" ? alanBul(e.clientX, e.clientY) : null)}
        onpointerleave={() => !elde && (hedef = null)}
      >
        {#snippet hucre(alan: string, sinif: string, satir: string, sutun: string, yazi: string, elmas = "")}
          {@const n = alan.startsWith("s:") ? Number(alan.slice(2)) : null}
          <button
            class="hucre {sinif}"
            class:isik={o.asama === "sonuc" && son !== null && kazanir(alan, son)}
            class:vurgu={hedef !== null && (hedef === alan || (n !== null && kazanir(hedef, n)))}
            style:grid-row={satir}
            style:grid-column={sutun}
            data-alan={alan}
            aria-label={alanAdi(alan)}
          >
            {#if elmas}<i class="elmas {elmas}"></i>{:else}<span class="no-yazi">{yazi}</span>{/if}
            {@render fisler(alanlar[alan], elde?.tasindi ? elde.alan : null)}
          </button>
        {/snippet}
        {@render hucre("s:0", "sifir yesil", "1 / 4", "1", "0")}
        {#each izgara as h (h.n)}{@render hucre(`s:${h.n}`, renk(h.n), String(h.satir), String(h.sutun), String(h.n))}{/each}
        {#each ["k3", "k2", "k1"] as k, i (k)}{@render hucre(k, "dis", String(i + 1), "14", "2:1")}{/each}
        {#each ["d1", "d2", "d3"] as d, i (d)}{@render hucre(d, "dis", "4", `${2 + i * 4} / ${6 + i * 4}`, `${i + 1}. düzine`)}{/each}
        {#each DIS as [a, yazi, b, z] (a)}{@render hucre(a, "dis", "5", `${b} / ${z}`, yazi, a === "kirmizi" || a === "siyah" ? a : "")}{/each}

        {#each araFisler as a (a.alan)}<span class="ara" style={araYeri(a.alan)}>{@render fisler(a, elde?.tasindi ? elde.alan : null)}</span>{/each}
        {#if hedef?.startsWith("n:") && !alanlar[hedef]}<span class="ara golge" style={araYeri(hedef)}><span class="fis-ust benim {fisRengi(elde?.miktar ?? fis)}">{kisa(elde?.miktar ?? fis)}</span></span>{/if}
      </div>

      <div class="fis-satir">
        <div class="fis-sec" role="radiogroup" aria-label="Fiş değeri">
          {#each FISLER as f (f)}
            <button class="fis f{f}" class:secili={fis === f} disabled={f > altin} role="radio" aria-checked={fis === f} onpointerdown={(e) => tut(e, f)} onclick={() => (fis = f)} title="{sayi(f)} altınlık fiş: tabloya sürükle">{kisa(f)}</button>
          {/each}
        </div>
        <span class="kasa" title="Kasandaki altın"><Icon name="coin" size={16} /><b class="tnum">{sayi(altin)}</b></span>
        <div class="acts">
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || !o.onceki_var} onclick={() => m.hamle("tekrarla")} title="Önceki turdaki bahislerini yeniden koy"><Icon name="replay" size={14} />Tekrarla</button>
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || o.benim_toplam === 0 || o.benim_toplam > altin} onclick={() => m.hamle("ikiye")} title="Masadaki bütün fişlerini ikiye katla">×2</button>
          <button class="btn ghost sm" disabled={mesgul || o.asama !== "bahis" || o.benim_toplam === 0} onclick={() => m.hamle("geri_al")} title="Son koyduğunu geri al. Tek bir fişi almak için onu tablonun dışına sürükle"><Icon name="undo" size={14} />Geri al</button>
        </div>
      </div>
      <p class="ipucu" class:var={hedef}>
        {#if hedef}{elde?.alan ? "Buraya taşı · " : ""}{alanAdi(hedef)}
        {:else if elde?.tasindi && elde.alan}Tablonun dışına bırakırsan fişin geri gelir
        {:else}Fişi sürükleyip bırak ya da seçip tıkla. İki sayının ortasına koyarsan ikisine birden oynar.{/if}
      </p>
    </section>
  </div>
{:else}
  <p class="sub yukleniyor">Masa açılamadı. Sunucuya ulaşılamıyor olabilir.</p>
{/if}
  </div>
  {#if !m.oturuyor || m.listeAcik}
    <MasaYani simge="rulet" kece="bordo" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("rulet", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} />
  {/if}
</div>
{/if}

{#if elde?.tasindi}
  <span class="fis eldeki {fisRengi(elde.miktar)}" style:left="{elde.x}px" style:top="{elde.y}px" aria-hidden="true">{kisa(elde.miktar)}</span>
{/if}

<style>
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .altin-yazi { color: var(--gold-glow); }
  .kasa { display: inline-flex; align-items: center; gap: 6px; margin-right: auto; padding: 6px 12px; border-radius: 999px; background: rgba(0, 0, 0, 0.32); color: var(--gold-glow); font-family: var(--f-display); font-size: 15px; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .oyuncular { display: flex; gap: 6px; align-items: center; }
  .oyuncu { display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; box-shadow: 0 0 0 2px var(--line-2); }
  .oyuncu.ben { box-shadow: 0 0 0 2px var(--gold); }
  .oyuncu.bos { border: 2px dashed #5c6168; box-shadow: none; background: transparent; color: #6b7077; padding: 0; }

  .duzen { display: grid; grid-template-columns: clamp(220px, 27%, 340px) minmax(0, 1fr); gap: 16px; align-items: start; }
  .cark-alan {
    display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 18px; border-radius: 24px;
    background: radial-gradient(circle at 50% 30%, #4a1620, #2a0c12 70%); border: 1px solid #5a2430;
    box-shadow: inset 0 0 50px rgba(0, 0, 0, 0.5);
  }
  .cark-cerceve { position: relative; width: 100%; max-width: 300px; aspect-ratio: 1; filter: drop-shadow(0 14px 24px rgba(0, 0, 0, 0.55)); }
  .cark-svg { width: 100%; height: 100%; display: block; }
  /* Süre satırda !important: Windows'ta animasyonlar kapalıyken de çark döner (süs değil, oyunun kendisi). */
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
  .top-kucuk { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; font-size: 12px; font-weight: 800; color: #fff; opacity: 0.8; }
  .top-kucuk.yeni { opacity: 1; box-shadow: 0 0 0 2px var(--gold); }
  .kirmizi { background: #b3202b; }
  .siyah { background: #1c1d21; }
  .yesil { background: #12814a; }
  .istat { display: flex; width: 100%; height: 18px; border-radius: 999px; overflow: hidden; font-size: 12px; font-weight: 800; color: #fff; }
  .istat span { display: grid; place-items: center; min-width: 0; }

  .kece-alan {
    display: flex; flex-direction: column; gap: 12px; padding: 18px; border-radius: 24px;
    background: radial-gradient(ellipse at 50% 35%, #23794d, #0f3d27 80%); border: 8px solid #4a2f17;
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.3), inset 0 0 50px rgba(0, 0, 0, 0.45), 0 10px 26px rgba(0, 0, 0, 0.4);
  }
  .tablo { display: grid; grid-template-columns: 1.1fr repeat(12, 1fr) 1.15fr; grid-template-rows: repeat(3, clamp(54px, 10.5vh, 100px)) 46px 46px; gap: 3px; }
  .tablo.kapali .hucre { cursor: not-allowed; filter: saturate(0.7) brightness(0.8); }
  .tablo.kapali .hucre.isik { filter: none; }
  .hucre {
    position: relative; display: grid; place-items: center; border: 1.5px solid rgba(255, 255, 255, 0.55); border-radius: 6px; padding: 0;
    color: #fff; font: 800 17px var(--f-display); cursor: pointer; transition: transform 0.12s, box-shadow 0.12s, filter 0.2s;
  }
  .hucre.vurgu, .hucre:focus-visible { box-shadow: 0 0 0 2px var(--gold-glow), 0 0 16px rgba(240, 216, 120, 0.55); filter: brightness(1.25); z-index: 2; }
  .tablo { touch-action: manipulation; user-select: none; }
  .tablo.tasiniyor .hucre { cursor: grabbing; }
  /* Sayıların arasına konan fiş: hücrelerin üstünde, araya ortalanmış. */
  .ara { position: relative; z-index: 4; width: 36px; height: 36px; pointer-events: none; }
  .golge { opacity: 0.6; }
  .kalkti { opacity: 0.25; }
  .hucre.dis { background: rgba(255, 255, 255, 0.04); font-size: 13.5px; letter-spacing: 0.03em; }
  .hucre.sifir { font-size: 18px; border-radius: 22px 6px 6px 22px; }
  .hucre.isik { animation: isik 0.9s ease-in-out infinite alternate; z-index: 3; }
  .no-yazi { text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6); }
  .elmas { width: 26px; height: 16px; clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%); border: none; }
  .elmas.kirmizi { background: #d1323d; }
  .elmas.siyah { background: #0c0c0e; outline: 1px solid #fff; }
  .fis-ust {
    position: absolute; z-index: 1; display: grid; place-items: center; --r: #e9e4d8; --y: #2a2a2a; min-width: 36px; height: 36px; padding: 0 4px; border-radius: 999px;
    font-size: 12px; font-weight: 800; pointer-events: none;
  }
  .fis-ust.benim { top: 50%; left: 50%; transform: translate(-50%, -50%); color: var(--y); background: radial-gradient(circle, var(--r) 0 54%, transparent 55%), repeating-conic-gradient(var(--r) 0 20deg, #fff 20deg 40deg); box-shadow: 0 0 0 1.5px rgba(0, 0, 0, 0.45), 0 2px 0 1px color-mix(in srgb, var(--r) 60%, #000), 0 6px 9px rgba(0, 0, 0, 0.6); animation: dus 0.25s ease-out; }
  .fis-ust.baskasi { right: -4px; top: -6px; min-width: 0; height: 17px; padding: 0 6px; font-size: 12px; background: #e9e6df; color: #2a2a2a; box-shadow: 0 2px 4px rgba(0, 0, 0, 0.5); max-width: 70px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .fis-satir { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .fis-sec { display: flex; gap: 8px; flex-wrap: wrap; }
  .fis {
    --r: #e9e4d8; --y: #2a2a2a;
    width: 56px; height: 56px; border-radius: 50%; border: none; cursor: grab; touch-action: none; user-select: none; font: 800 14px var(--f-display); color: var(--y);
    background: radial-gradient(circle, var(--r) 0 54%, transparent 55%), repeating-conic-gradient(var(--r) 0 20deg, #fff 20deg 40deg);
    box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.35), 0 4px 8px rgba(0, 0, 0, 0.5), inset 0 0 0 4px rgba(0, 0, 0, 0.12);
    transition: transform 0.15s, box-shadow 0.15s;
  }
  .fis:hover:not(:disabled) { transform: translateY(-3px); }
  .fis.secili { transform: translateY(-5px) scale(1.06); box-shadow: 0 0 0 3px var(--gold-glow), 0 8px 16px rgba(0, 0, 0, 0.55); }
  .fis:disabled { opacity: 0.35; cursor: not-allowed; }
  .fis.eldeki { position: fixed; z-index: 90; margin: -28px 0 0 -28px; pointer-events: none; display: grid; place-items: center; rotate: -8deg; box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.35), 0 18px 24px rgba(0, 0, 0, 0.55); }
  .f50 { --r: #c0392b; --y: #fff; }
  .f100 { --r: #2e6bd1; --y: #fff; }
  .f500 { --r: #7b3fb8; --y: #fff; }
  .f1000 { --r: #1d1d1d; --y: #f0d878; }
  .f5000 { --r: #d4a73a; --y: #1b1608; }
  .ipucu { margin: 0; min-height: 22px; font-size: 13px; color: rgba(236, 231, 218, 0.75); }
  .ipucu.var { color: var(--gold-glow); font-weight: 700; }
  .yukleniyor { align-self: center; }

  @keyframes isik { from { box-shadow: 0 0 0 2px var(--gold-glow), 0 0 10px rgba(240, 216, 120, 0.5); } to { box-shadow: 0 0 0 3px #fff, 0 0 26px rgba(240, 216, 120, 0.95); } }
  @keyframes dus { from { transform: translate(-50%, -90%) scale(1.3); opacity: 0; } }
  @keyframes patla { from { transform: scale(0.4); opacity: 0; } }
  @media (max-width: 900px) {
    .duzen { grid-template-columns: 1fr; }
  }
</style>
