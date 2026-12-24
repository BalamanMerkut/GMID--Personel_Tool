<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Okey: oyuna girince doğrudan masa açılır, oturup oturmamaya orada karar verilir. Masa: yeşil keçe, köşelerde atılan taşlar, ortada deste ve gösterge,
  // altta ahşap ıstaka (taş tutulup sürüklenir: ıstakada dizme, atma, ortadan / soldan çekme, bitirme; tıklayarak da olur). "Seri diz" ve "Çift diz" eli otomatik dizer,
  // eli bitirebileceğin an "Bitir" parlar. Kurallar ve denetim sunucuda; masa açıkken saniyede bir yenilenir.
  import Bilgi from "../Bilgi.svelte";
  import { onMount, untrack } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Cagir from "./Cagir.svelte";
  import Tepkiler from "./Tepkiler.svelte";
  import MasaYani from "./MasaYani.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";
  import Switch from "../Switch.svelte";
  import OkeyTas from "./OkeyTas.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import type { LobiKoltuk, OdaOyunu } from "../../salon-oda";
  import { OdaMasasi, oturulur } from "../../salon-masa.svelte";
  import { seriDiz, ciftDiz, istakayaYerlestir, yerlesen, bitisAtisi, tur, sayi as tasSayi, renk, RENK_ADI } from "../../okey";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";

  let { altin = $bindable(0), masaNo = null, git }: { altin: number; masaNo?: number | null; git: (oyun: OdaOyunu) => void } = $props();

  type Kol = (NonNullable<LobiKoltuk> & { ben?: boolean }) | null;
  type Oyuncu = { koltuk: Kol; tas: number; yer: number | null; yer_sayisi: number; net: number };
  type Oda = {
    asama: "bekliyor" | "oyun" | "bitti"; giris: number; el_no: number; sira: number; cekti: boolean; kalan: number;
    ben: number | null; elim: number[]; gosterge: number | null; okey: number | null; deste: number; oyuncular: Oyuncu[];
    sonuc: { kazanan: number | null; ad: string | null; bicim: string; el: number[]; kazanc: number } | null;
    olaylar: string[]; gosterebilir: boolean; bot_var: boolean; bos_var: boolean; otomatik_bot: boolean;
  };

  const GIRISLER = [0, 50, 100, 250, 500, 1000];
  const EN = 15;
  const BICIM: Record<string, string> = {
    normal: "perleri tamamladı", cift: "çiftten bitirdi · iki kat", okey: "okey atarak bitirdi · iki kat",
    cift_okey: "çiftten, okey atarak bitirdi · iki kat", deste_bitti: "Ortada taş kalmadı, el berabere",
  };
  const sayiYaz = (n: number) => n.toLocaleString("tr-TR");

  let giris = $state(100);
  let botlu = $state(true);
  const m = new OdaMasasi<Oda>("okey", { masa: untrack(() => masaNo), altin: (n) => (altin = n), geldi, ayar: () => ({ giris, bot: botlu }) });
  const oda = $derived(m.oda);
  const sahip = $derived(m.sahip);
  const mesgul = $derived(m.mesgul);
  let yuva = $state<(number | null)[]>(Array(EN * 2).fill(null));
  let yuvaEl = -1;
  let secili = $state<number | null>(null);
  /** Fareyle tutulan taş. `tas` null: ortadan çekiliyor (kapalı). HTML5 sürükleme uygulama penceresinde çalışmadığı
      için işaretçi olaylarıyla yapılır. */
  let elde = $state<{ tas: number | null; kaynak: "istaka" | "deste" | "sol"; x: number; y: number; bx: number; by: number; tasindi: boolean } | null>(null);
  /** Bırakılınca ne olacağı: ıstakada yuva numarası, taş atma yeri ya da orta (bitirme). */
  let hedef = $state<"at" | "bitir" | number | null>(null);
  let istaka = $state<HTMLDivElement>();
  /** Çekilen taşın konacağı yuva (sürükleyip bıraktığın yer). */
  let gelecekYuva: number | null = null;
  let tikYut = false;

  const ben = $derived(oda?.ben ?? null);
  const taban = $derived(ben ?? 0);
  // Göreli yer: 0 ben (alt), 1 sağ, 2 karşı, 3 sol.
  const kim = (rel: number) => (oda ? oda.oyuncular[(taban + rel) % 4] : null);
  const siram = $derived(!!oda && oda.asama === "oyun" && ben !== null && oda.sira === ben);
  const cekebilir = $derived(siram && !oda!.cekti);
  const atabilir = $derived(siram && oda!.cekti);
  const kalan = $derived(oda && oda.kalan >= 0 ? Math.max(0, oda.kalan - (m.zaman - m.alindi)) : -1);
  const dizili = $derived(oda?.okey != null && oda.elim.length ? yerlesen(oda.elim, oda.okey) : 0);
  const bitisTasi = $derived(atabilir && oda?.okey != null ? bitisAtisi(oda.elim, oda.okey) : null);
  const kazananDizi = $derived(oda?.sonuc?.el.length && oda.okey != null ? seriDiz(oda.sonuc.el, oda.okey) : null);

  // Istakayı sunucudaki elle eşitler: giden taşlar kalkar, gelen taş sağ uca konur; yeni elde otomatik seri diz.
  function esitle(o: Oda) {
    if (o.okey === null || !o.elim.length) return;
    if (o.el_no !== yuvaEl) {
      yuva = istakayaYerlestir(seriDiz(o.elim, o.okey), EN);
      yuvaEl = o.el_no;
      secili = null;
      return;
    }
    const var_ = new Set(o.elim);
    const y = yuva.map((t) => (t !== null && var_.has(t) ? t : null));
    const yerde = new Set(y);
    for (const t of o.elim) {
      if (yerde.has(t)) continue;
      let i = -1;
      if (gelecekYuva !== null) {
        yerAc(y, gelecekYuva);
        if (y[gelecekYuva] === null) i = gelecekYuva;
        gelecekYuva = null;
      }
      for (let j = EN - 1; j >= 0 && i < 0; j--) if (y[j] === null) i = j;
      for (let j = EN * 2 - 1; j >= EN && i < 0; j--) if (y[j] === null) i = j;
      if (i >= 0) y[i] = t;
    }
    if (secili !== null && !var_.has(secili)) secili = null;
    yuva = y;
  }

  function geldi(y: Oda, o: Oda | null) {
    if (o) {
      if (y.asama === "oyun" && (y.deste !== o.deste || y.sira !== o.sira)) ses("tas");
      if (y.asama === "oyun" && y.ben !== null && y.sira === y.ben && (o.sira !== o.ben || o.asama !== "oyun")) ses("sira", 200);
      if (y.asama === "bitti" && o.asama === "oyun" && y.ben !== null) ses(y.sonuc?.kazanan === y.ben ? "buyuk" : "kaybet", 200);
    } else yuvaEl = -1;
    esitle(y);
  }

  const hamle = m.hamle;
  const at = (t: number) => {
    secili = null;
    void hamle("at", { tas: t });
  };
  const bitir = (t: number) => {
    secili = null;
    void hamle("bitir", { tas: t });
  };
  function kalk() {
    if (oda?.asama === "oyun" && !confirm("El sürüyor: kalkarsan eli bilgisayar sürdürür, girişin geri gelmez. Kalkılsın mı?")) return;
    void hamle("kalk");
  }

  function diz(tip: "seri" | "cift") {
    if (!oda || oda.okey === null) return;
    yuva = istakayaYerlestir(tip === "seri" ? seriDiz(oda.elim, oda.okey) : ciftDiz(oda.elim, oda.okey), EN);
    secili = null;
  }

  /** Dolu yuvayı boşaltır: aynı raftaki taşları en yakın boşluğa doğru birer kaydırır (gerçek ıstakadaki gibi). */
  function yerAc(y: (number | null)[], i: number) {
    if (y[i] === null) return;
    const [bas, son] = i < EN ? [0, EN - 1] : [EN, EN * 2 - 1];
    let [sag, sol] = [i, i];
    while (sag <= son && y[sag] !== null) sag++;
    while (sol >= bas && y[sol] !== null) sol--;
    if (sag <= son && (sol < bas || sag - i <= i - sol)) for (let j = sag; j > i; j--) [y[j], y[j - 1]] = [y[j - 1], null];
    else if (sol >= bas) for (let j = sol; j < i; j++) [y[j], y[j + 1]] = [y[j + 1], null];
  }
  // Istakada taşı yuvaya taşı; yuva doluysa araya girer.
  function tasi(t: number, i: number) {
    const j = yuva.indexOf(t);
    if (j < 0 || j === i) return;
    const y = [...yuva];
    y[j] = null;
    yerAc(y, i);
    if (y[i] !== null) y[j] = y[i];
    y[i] = t;
    yuva = y;
    ses("tas");
  }
  function yuvaTik(i: number) {
    if (tikYut) return;
    const t = yuva[i];
    if (t === null) {
      if (secili !== null) {
        tasi(secili, i);
        secili = null;
      }
      return;
    }
    secili = secili === t ? null : t;
  }
  function tut(e: PointerEvent, kaynak: "istaka" | "deste" | "sol", tas: number | null) {
    if (e.button !== 0 || mesgul) return;
    (e.target as HTMLElement).releasePointerCapture?.(e.pointerId);
    elde = { tas, kaynak, x: e.clientX, y: e.clientY, bx: e.clientX, by: e.clientY, tasindi: false };
  }
  /** Noktanın altındaki bırakma yeri; ıstakada en yakın yuva. */
  function yerBul(x: number, y: number): "at" | "bitir" | number | null {
    const k = istaka?.getBoundingClientRect();
    if (k && x > k.left - 12 && x < k.right + 12 && y > k.top - 24 && y < k.bottom + 12) {
      let [en, uzak] = [0, Infinity];
      istaka!.querySelectorAll(".yuva").forEach((el, i) => {
        const r = el.getBoundingClientRect();
        const d = Math.hypot(x - (r.left + r.right) / 2, y - (r.top + r.bottom) / 2);
        if (d < uzak) [en, uzak] = [i, d];
      });
      return en;
    }
    if (elde?.kaynak !== "istaka") return null;
    return (document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-birak]")?.dataset.birak as "at" | "bitir" | undefined) ?? null;
  }
  function kaydir(e: PointerEvent) {
    if (!elde || (!elde.tasindi && Math.hypot(e.clientX - elde.bx, e.clientY - elde.by) < 6)) return;
    elde = { ...elde, x: e.clientX, y: e.clientY, tasindi: true };
    hedef = yerBul(e.clientX, e.clientY);
  }
  function birak(e: PointerEvent) {
    const f = elde;
    const ne = f?.tasindi ? yerBul(e.clientX, e.clientY) : null;
    elde = hedef = null;
    if (!f?.tasindi) return;
    tikYut = true;
    setTimeout(() => (tikYut = false));
    if (ne === null) return;
    if (f.kaynak !== "istaka") {
      if (typeof ne !== "number") return;
      gelecekYuva = ne;
      void hamle(f.kaynak === "deste" ? "cek" : "al").then((oldu) => !oldu && (gelecekYuva = null));
    } else if (typeof ne === "number") tasi(f.tas!, ne);
    else if (!atabilir) notify(siram ? "Önce bir taş çek" : "Sıra sende değil", "info");
    else if (ne === "at") at(f.tas!);
    else bitir(f.tas!);
  }

  onMount(() => m.baslat());
</script>

{#snippet koltukKarti(rel: number)}
  {@const o = kim(rel)}
  {@const i = (taban + rel) % 4}
  <div class="kisi r{rel}" class:sira={oda?.asama === "oyun" && oda.sira === i}>
    {#if o?.koltuk}
      <span class="kisi-av">{#if o.koltuk.bot}<span class="bot">🤖</span>{:else}<Avatar kisi={{ id: o.koltuk.kullanici ?? `k${i}`, ad: o.koltuk.ad, avatar: o.koltuk.avatar }} boy={42} nokta={false} />{/if}</span>
      <div class="kisi-tx">
        <b>{o.koltuk.ad}</b>
        <span>{#if oda?.giris}<span class:arti={o.net > 0} class:eksi={o.net < 0}>{o.net > 0 ? "+" : ""}{sayiYaz(o.net)}</span>{/if}{#if oda?.asama === "oyun" && rel !== 0}{oda?.giris ? " · " : ""}{o.tas} taş{/if}</span>
      </div>
      {#if rel !== 0 && oda?.asama === "oyun"}
        <div class="sirt">{#each Array(Math.min(o.tas, 8)) as _, j (j)}<span style:--j={j}></span>{/each}</div>
      {/if}
      {#if oda?.asama === "oyun" && oda.sira === i && kalan >= 0}<span class="sure" style:width="{Math.min(100, (kalan / (o.koltuk.bot ? 1500 : 30000)) * 100)}%"></span>{/if}
    {:else}
      <button class="kisi-av bos" disabled={mesgul || ben !== null || oda?.asama === "oyun"} onclick={() => m.otur(i)} aria-label="Bu koltuğa otur" title={ben === null ? "Bu koltuğa otur" : ""}><Icon name="plus" size={14} /></button>
      <div class="kisi-tx"><b class="soluk">Boş koltuk</b><span>{ben === null ? "Oturmak için + bas" : oda?.otomatik_bot ? "Bilgisayar oturacak" : "Arkadaşını bekliyor"}</span></div>
    {/if}
  </div>
{/snippet}

{#snippet yigin(rel: number, kose: string)}
  {@const o = kim(rel)}
  {@const alinir = rel === 3 && cekebilir && o?.yer != null}
  {@const atilir = rel === 0 && atabilir}
  <div
    class="yigin {kose}"
    class:alinir
    class:atilir
    class:ustunde={atilir && hedef === "at"}
    class:tutuldu={rel === 3 && elde?.tasindi && elde.kaynak === "sol"}
    data-birak={rel === 0 ? "at" : undefined}
    role="button"
    tabindex="-1"
    onpointerdown={(e) => alinir && tut(e, "sol", o!.yer)}
    onclick={() => (tikYut ? undefined : alinir ? void hamle("al") : atilir && secili !== null ? at(secili) : undefined)}
    onkeydown={() => {}}
    title={alinir ? "Bu taşı al: tıkla ya da ıstakana sürükle" : atilir ? "Atmak için taşı buraya bırak" : ""}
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
    <span class="ayar-ad">El başına giriş<Bilgi>El başında herkesten alınır, biten hepsini alır; çiftten ya da okey atarak bitirmek iki kat öder.</Bilgi></span>
    <div class="secenekler">{#each GIRISLER as g (g)}<button aria-pressed={giris === g} onclick={() => (giris = g)}>{g === 0 ? "Altınsız" : sayiYaz(g)}</button>{/each}</div>
  </div>
  <div class="ayar satir"><span class="ayar-ad">Boş yerlere bilgisayar otursun</span><Switch checked={botlu} label="Boş yerlere bilgisayar otursun" onchange={(v) => (botlu = v)} /></div>
{/snippet}

{#if !m.yuklendi && !oda}
  <p class="sub yukleniyor">Masa hazırlanıyor…</p>
{:else}
<div class="masa-duzen" class:yanli={!m.oturuyor || m.listeAcik}>
  <div class="masa-ana">
{#if oda}
  {@const o = oda}
  <div class="ust">
    <span class="sub">{m.onizleme ? "Okey · 4 kişi" : o.giris ? `Giriş ${sayiYaz(o.giris)} altın / el` : "Altınsız masa"} · {o.el_no ? `${o.el_no}. el` : "başlamadı"}</span>
    <NasilOynanir oyun="okey" />
    <div class="acts">
      {#if sahip && o.asama !== "oyun"}
        <button class="btn ghost sm" disabled={mesgul || !o.bos_var} onclick={() => hamle("bot_ekle")}>+ Bilgisayar</button>
        <button class="btn ghost sm" disabled={mesgul || !o.bot_var} onclick={() => hamle("bot_cikar")}>− Bilgisayar</button>
      {/if}
      {#if ben !== null}
        {#if m.odaId !== null && o.asama !== "oyun" && (o.bos_var || o.bot_var)}<Cagir oyun="okey" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        {#if m.odaId !== null}<Tepkiler oyun="okey" id={m.odaId} oturan={o.oyuncular.map((x) => x.koltuk?.kullanici)} />{/if}
        <button class="btn ghost sm" aria-pressed={m.listeAcik} onclick={() => (m.listeAcik = !m.listeAcik)}><Icon name="grid" size={14} />Masalar</button>
        <button class="btn ghost sm" disabled={mesgul} onclick={kalk}>Masadan kalk</button>
      {/if}
    </div>
  </div>

  <section class="okey-masa" class:ayakta={ben === null}>
    {@render yigin(2, "sol-ust")}
    {@render koltukKarti(2)}
    {@render yigin(1, "sag-ust")}
    {@render koltukKarti(3)}

    <div
      class="orta"
      class:ustunde={hedef === "bitir"}
      role="region"
      aria-label="Orta"
      data-birak="bitir"
    >
      {#if o.asama === "oyun" || (o.asama === "bitti" && o.gosterge !== null)}
        <button class="deste" class:cekilir={cekebilir} disabled={!cekebilir || mesgul} onpointerdown={(e) => cekebilir && tut(e, "deste", null)} onclick={() => !tikYut && hamle("cek")} title={cekebilir ? "Ortadan taş çek: tıkla ya da ıstakana sürükle" : `Ortada ${o.deste} taş`}>
          <span class="katman k3"></span><span class="katman k2"></span>
          <OkeyTas tas={null} boy={54} />
          <span class="adet">{o.deste}</span>
          {#if cekebilir}<span class="etiket">Çek</span>{/if}
        </button>
        {#if o.gosterge !== null && o.okey !== null}
          <div class="gosterge">
            <OkeyTas tas={o.gosterge} boy={54} />
            <small>Gösterge</small>
          </div>
          <div class="okey-bilgi">
            <small>Okey</small>
            <b>{RENK_ADI[renk(o.okey)]} {tasSayi(o.okey)}</b>
          </div>
        {/if}
        {#if atabilir}<span class="orta-ipucu">{hedef === "bitir" ? "Bırak: eli bitir" : "Bitirmek için son taşı buraya sürükle"}</span>{/if}
      {:else if ben === null}
        <div class="bekle"><OyunSimge ad="okey" boy={46} /><b>{m.onizleme ? "Masa boş" : `${m.bakilan?.sahip ?? "Arkadaş"} masası`}</b><span class="sub">Boş bir koltuğa bas ya da açık bir masa seç</span></div>
      {:else}
        <div class="bekle">
          <OyunSimge ad="okey" boy={40} />
          <b>Masa hazırlanıyor</b>
          {#if sahip}
            <span class="sub small">{o.bos_var && !o.otomatik_bot ? "4 kişi olunca başlat (boş yerlere bilgisayar ekleyebilirsin)" : "Hazır olunca başlat"}</span>
            <button class="btn" disabled={mesgul || (o.bos_var && !o.otomatik_bot)} onclick={() => hamle("basla")}><Icon name="play" size={15} />Eli başlat</button>
          {:else}
            <span class="sub small">Masayı açan kişinin başlatması bekleniyor</span>
          {/if}
        </div>
      {/if}

      {#if o.asama === "bitti" && o.sonuc}
        {@const s = o.sonuc}
        <div class="sonuc-kart">
          {#if s.kazanan !== null}
            <span class="taç">👑</span>
            <b class="kazanan">{s.ad}</b>
            <span class="bicim">{BICIM[s.bicim] ?? s.bicim}</span>
            {#if s.kazanc > 0}<span class="kazanc">+{sayiYaz(s.kazanc)} altın</span>{/if}
            {#if kazananDizi}
              <div class="kazanan-el">
                {#each kazananDizi.perler as g, gi (gi)}<span class="per">{#each g as t (t)}<OkeyTas tas={t} okey={o.okey} boy={34} />{/each}</span>{/each}
                {#if kazananDizi.kalan.length}<span class="per">{#each kazananDizi.kalan as t (t)}<OkeyTas tas={t} okey={o.okey} boy={34} />{/each}</span>{/if}
              </div>
            {/if}
          {:else}
            <b class="kazanan">Berabere</b>
            <span class="bicim">{BICIM.deste_bitti}</span>
          {/if}
          {#if kalan >= 0}<span class="sub small">Sonraki el {Math.ceil(kalan / 1000)} sn içinde</span>{/if}
        </div>
      {/if}
    </div>

    {@render koltukKarti(1)}
    {@render yigin(3, "sol-alt")}
    {@render koltukKarti(0)}
    {@render yigin(0, "sag-alt")}
  </section>

  {#if ben !== null && o.elim.length}
    <section class="istaka-alan">
      <div class="istaka" class:tasiniyor={elde?.tasindi} bind:this={istaka}>
        {#each [0, 1] as satir (satir)}
          <div class="raf">
            {#each yuva.slice(satir * EN, satir * EN + EN) as t, j (j)}
              {@const i = satir * EN + j}
              <div
                class="yuva"
                class:ustunde={hedef === i}
                role="button"
                tabindex="-1"
                onclick={() => yuvaTik(i)}
                onkeydown={() => {}}
              >
                {#if t !== null}
                  <span
                    class="tutamak"
                    class:bitiren={bitisTasi === t}
                    class:tutuldu={elde?.tasindi && elde.tas === t}
                    role="button"
                    tabindex="-1"
                    onpointerdown={(e) => tut(e, "istaka", t)}
                    ondblclick={() => atabilir && at(t)}
                    onkeydown={() => {}}
                  ><OkeyTas tas={t} okey={o.okey} boy={48} secili={secili === t} /></span>
                {/if}
              </div>
            {/each}
          </div>
        {/each}
      </div>
      <div class="kontrol">
        <div class="acts">
          <button class="btn ghost sm" onclick={() => diz("seri")} title="Elini perlere göre otomatik diz"><Icon name="grid" size={14} />Seri diz</button>
          <button class="btn ghost sm" onclick={() => diz("cift")} title="Aynı taşları yan yana diz"><Icon name="copy" size={14} />Çift diz</button>
          {#if o.gosterebilir}<button class="btn sm" disabled={mesgul} onclick={() => hamle("goster")} title="Göstergenin eşi elinde: göster, ödülü al">Göstergeyi göster</button>{/if}
        </div>
        <span class="durum-yazi">
          {#if siram}
            <b class="sende">Sıra sende</b> · {o.cekti ? "bir taş at" : "ortadan ya da solundan çek"} · {Math.ceil(kalan / 1000)} sn ·
          {:else if o.asama === "oyun"}
            Sırada {kim((o.sira - taban + 4) % 4)?.koltuk?.ad ?? "…"} ·
          {/if}
          Pere dizili <b>{dizili}</b>/{o.elim.length}
        </span>
        <div class="acts">
          {#if atabilir}
            <button class="btn ghost sm" disabled={mesgul || secili === null} onclick={() => secili !== null && at(secili)}>Seçili taşı at</button>
            <button class="btn sm" class:parla={bitisTasi !== null} disabled={mesgul || (secili === null && bitisTasi === null)} onclick={() => bitir(secili ?? bitisTasi!)} title={bitisTasi !== null ? "Bu elle bitirebilirsin" : "Seçili taşı atıp bitir"}>
              <Icon name="trophy" size={14} />Bitir
            </button>
          {/if}
        </div>
      </div>
      {#if bitisTasi !== null}
        <p class="bitir-ipucu">Elin bitmeye hazır! <b>{tur(bitisTasi) === o.okey ? "Okeyi" : `${RENK_ADI[renk(tur(bitisTasi) === 52 ? o.okey! : tur(bitisTasi))]} ${tasSayi(tur(bitisTasi) === 52 ? o.okey! : tur(bitisTasi))}`}</b> taşını atarak bitir (parlayan taş).</p>
      {/if}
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
    <MasaYani simge="okey" kece="yesil" odalar={m.odalar} secili={m.odaId} oturuyor={m.oturuyor} {mesgul} oturulur={(o) => oturulur("okey", o)} yeni={m.yeni} otur={m.katil} izle={(id) => m.git(id)} bosMasa={() => m.bosMasa()} kapat={() => (m.listeAcik = false)} baska={m.baska} {git} kalkti={() => m.liste()} {ayarlar} />
  {/if}
</div>
{/if}

<svelte:window onpointermove={kaydir} onpointerup={birak} onpointercancel={() => (elde = hedef = null)} />
{#if elde?.tasindi}<span class="eldeki" style:left="{elde.x}px" style:top="{elde.y}px" aria-hidden="true"><OkeyTas tas={elde.tas} okey={oda?.okey ?? null} boy={58} /></span>{/if}

<style>
  .yukleniyor { align-self: center; }
  .small { font-size: 12px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }

  .okey-masa {
    position: relative; display: grid; grid-template-columns: 150px 1fr 150px; grid-template-rows: auto minmax(110px, 1fr) auto; gap: 12px;
    padding: 18px; border-radius: 28px; min-height: clamp(360px, calc(100vh - 372px), 680px);
    background: radial-gradient(ellipse at 50% 45%, #2a8656 0%, #1b6440 45%, #0f3d27 100%);
    border: 10px solid #5a3b1e;
    box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.35), inset 0 0 70px rgba(0, 0, 0, 0.5), 0 0 0 2px #2b1c0e, 0 14px 34px rgba(0, 0, 0, 0.45);
  }
  .okey-masa.ayakta { min-height: clamp(420px, calc(100vh - 118px), 820px); }
  .okey-masa::before {
    content: ""; position: absolute; inset: 0; border-radius: 18px; pointer-events: none; opacity: 0.18;
    background-image: repeating-linear-gradient(45deg, rgba(0, 0, 0, 0.25) 0 1px, transparent 1px 4px);
  }
  .kisi {
    position: relative; display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-radius: 16px; overflow: hidden;
    background: rgba(0, 0, 0, 0.28); border: 2px solid transparent; align-self: center; justify-self: center; min-width: 170px;
  }
  .kisi.r3, .kisi.r1 { flex-direction: column; text-align: center; min-width: 0; width: 140px; }
  .kisi.sira { border-color: var(--gold); box-shadow: 0 0 18px rgba(227, 194, 112, 0.45); }
  .kisi-av { position: relative; display: grid; place-items: center; width: 46px; height: 46px; border-radius: 50%; box-shadow: 0 0 0 2px var(--gold-dim); flex: none; }
  .kisi-av.bos { padding: 0; background: none; border: 2px dashed rgba(255, 255, 255, 0.3); box-shadow: none; color: rgba(255, 255, 255, 0.45); }
  .kisi-av.bos:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .bot { font-size: 24px; }
  .kisi-tx { display: flex; flex-direction: column; min-width: 0; }
  .kisi-tx b { color: #f6f1e4; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 130px; }
  .kisi-tx b.soluk { color: rgba(255, 255, 255, 0.5); }
  .kisi-tx > span { font-size: 12px; color: #c4d4c9; }
  .arti { color: #8fe0b4; }
  .eksi { color: #f0a0a0; }
  .sirt { display: flex; height: 22px; padding-left: 6px; }
  .sirt span { width: 15px; height: 22px; margin-left: -6px; border-radius: 3px; background: linear-gradient(180deg, #e8dcbc, #cfbf94); box-shadow: 0 2px 0 #b09d6c, 0 2px 4px rgba(0, 0, 0, 0.4); }
  .sure { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--gold); transition: width 0.25s linear; }

  .yigin {
    position: relative; display: grid; place-items: center; width: 78px; height: 92px; border-radius: 14px; align-self: center; justify-self: center;
    border: 2px dashed rgba(255, 255, 255, 0.12); transition: border-color 0.15s, background 0.15s, transform 0.15s;
  }
  .yigin.atilir { border-color: rgba(240, 216, 120, 0.55); background: rgba(240, 216, 120, 0.06); cursor: pointer; }
  .yigin.ustunde { border-color: var(--gold-glow); background: rgba(240, 216, 120, 0.18); transform: scale(1.05); }
  .yigin.alinir { border-color: var(--gold-glow); cursor: pointer; animation: cagir 1.2s ease-in-out infinite; }
  .alt-tas { position: absolute; width: 37px; height: 50px; border-radius: 6px; background: #d9caa2; transform: translate(4px, 4px) rotate(4deg); box-shadow: 0 2px 4px rgba(0, 0, 0, 0.4); }
  .yigin :global(.tas) { position: relative; }
  .adet { position: absolute; bottom: -8px; right: -8px; min-width: 22px; height: 22px; padding: 0 6px; border-radius: 999px; display: grid; place-items: center; font-size: 12px; font-weight: 800; background: #1b1d22; color: var(--gold-glow); box-shadow: 0 0 0 2px var(--gold-dim); z-index: 2; }
  .bos-yer { font-size: 12px; color: rgba(255, 255, 255, 0.55); text-align: center; padding: 4px; }
  .etiket { position: absolute; top: -10px; left: 50%; transform: translateX(-50%); padding: 2px 10px; border-radius: 999px; background: var(--gold); color: #1b1608; font-size: 12px; font-weight: 800; z-index: 3; }

  .orta {
    position: relative; display: flex; align-items: center; justify-content: center; gap: 26px; flex-wrap: wrap; border-radius: 20px;
    border: 2px dashed transparent; transition: border-color 0.15s, background 0.15s; padding: 12px;
  }
  .orta.ustunde { border-color: var(--gold-glow); background: rgba(240, 216, 120, 0.1); }
  .deste { position: relative; display: grid; place-items: center; background: none; border: none; padding: 6px; cursor: default; }
  .deste.cekilir { cursor: pointer; animation: cagir 1.2s ease-in-out infinite; border-radius: 12px; }
  .deste .katman { position: absolute; width: 40px; height: 54px; border-radius: 6px; background: #c9b88d; box-shadow: 0 2px 3px rgba(0, 0, 0, 0.35); }
  .katman.k3 { transform: translate(-5px, 6px); }
  .katman.k2 { transform: translate(-2.5px, 3px); background: #d6c69c; }
  .gosterge { display: flex; flex-direction: column; align-items: center; gap: 6px; transform: rotate(-6deg); }
  .gosterge small, .okey-bilgi small { color: rgba(255, 255, 255, 0.7); font-size: 12px; text-transform: uppercase; letter-spacing: 0.08em; }
  .okey-bilgi { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 8px 14px; border-radius: 12px; background: rgba(0, 0, 0, 0.3); border: 1px solid rgba(227, 194, 112, 0.4); }
  .okey-bilgi b { color: var(--gold-glow); font-family: var(--f-display); }
  .orta-ipucu { position: absolute; bottom: 4px; left: 0; right: 0; text-align: center; font-size: 12px; color: rgba(255, 255, 255, 0.6); }
  .bekle { display: flex; flex-direction: column; align-items: center; gap: 8px; color: #f6f1e4; text-align: center; }

  .sonuc-kart {
    position: absolute; inset: -6px; z-index: 5; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; padding: 14px;
    border-radius: 20px; background: rgba(12, 30, 20, 0.94); border: 1px solid rgba(227, 194, 112, 0.5); animation: belir 0.35s ease-out;
  }
  .taç { font-size: 30px; filter: drop-shadow(0 2px 6px rgba(227, 194, 112, 0.6)); }
  .kazanan { font: 800 22px var(--f-display); color: var(--gold-glow); }
  .bicim { color: #dfe9e2; }
  .kazanc { font-weight: 800; color: #8fe0b4; font-size: 17px; }
  .kazanan-el { display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; margin: 6px 0; }
  .per { display: flex; gap: 3px; padding: 5px; border-radius: 8px; background: rgba(255, 255, 255, 0.06); }

  .istaka-alan { display: flex; flex-direction: column; gap: 10px; }
  .istaka {
    align-self: center; display: flex; flex-direction: column; gap: 6px; padding: 10px 14px 14px; border-radius: 14px;
    background: linear-gradient(180deg, #8a5a2b 0%, #6b4220 55%, #4a2d14 100%);
    box-shadow: inset 0 2px 0 rgba(255, 220, 160, 0.35), inset 0 -3px 0 rgba(0, 0, 0, 0.35), 0 12px 26px rgba(0, 0, 0, 0.5);
    max-width: 100%; overflow-x: auto;
  }
  .raf { display: flex; gap: 3px; padding: 4px 6px 8px; border-radius: 8px; background: linear-gradient(180deg, rgba(0, 0, 0, 0.35), rgba(0, 0, 0, 0.1)); box-shadow: inset 0 -2px 0 rgba(255, 220, 160, 0.25); }
  .yuva { width: 38px; height: 54px; display: grid; place-items: end center; border-radius: 6px; flex: none; }
  .yuva:hover { background: rgba(255, 255, 255, 0.05); }
  .yuva.ustunde { background: rgba(240, 216, 120, 0.28); box-shadow: inset 0 0 0 2px var(--gold-glow); }
  .tutamak { cursor: grab; display: inline-flex; touch-action: none; }
  .istaka.tasiniyor, .istaka.tasiniyor .tutamak { cursor: grabbing; }
  .tutuldu { opacity: 0.22; }
  .eldeki { position: fixed; z-index: 90; transform: translate(-50%, -60%) rotate(-5deg); pointer-events: none; filter: drop-shadow(0 16px 14px rgba(0, 0, 0, 0.5)); }
  .tutamak.bitiren :global(.tas) { box-shadow: 0 3px 0 #c9b88d, 0 0 0 2px var(--gold-glow), 0 0 16px rgba(240, 216, 120, 0.9); }
  .kontrol { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .durum-yazi { font-size: 13px; color: var(--muted); }
  .sende { color: var(--gold-glow); }
  .parla { animation: cagir 1.2s ease-in-out infinite; }
  .bitir-ipucu { margin: 0; text-align: center; color: var(--gold-glow); font-size: 13.5px; }
  .olaylar { display: flex; flex-direction: column; gap: 2px; font-size: 13px; color: var(--muted); }

  @keyframes cagir { 50% { box-shadow: 0 0 0 3px rgba(240, 216, 120, 0.55), 0 0 22px rgba(240, 216, 120, 0.55); } }
  @keyframes belir { from { opacity: 0; transform: scale(0.96); } }
  @media (max-width: 860px) {
    .okey-masa { grid-template-columns: 96px 1fr 96px; padding: 10px; }
    .kisi.r3, .kisi.r1 { width: 92px; }
  }
</style>
