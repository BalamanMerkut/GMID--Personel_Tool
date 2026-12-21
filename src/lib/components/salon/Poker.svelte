<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Poker: masa listesi (aç / otur), masa (arkadaşlarla Texas Hold'em), öğretici. Hepsi sunucuda oynanır;
  // masa açıkken 1,5 saniyede bir yenilenir.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import Kart from "./Kart.svelte";
  import PokerOgretici from "./PokerOgretici.svelte";
  import { istek, sosyal } from "../../social.svelte";
  import { getJson, setJson } from "../../settings.svelte";
  import { notify } from "../../toast.svelte";

  let { altin = $bindable(0) }: { altin: number } = $props();

  type Oyuncu = {
    ad: string; avatar: string | null; bot: boolean; kullanici: string | null; yigin: number; bu_tur: number;
    cekildi: boolean; hepsi: boolean; son: string | null; kartlar: (number | null)[]; dagitici: boolean; sira: boolean; ben: boolean;
  };
  type Masa = {
    oyuncular: Oyuncu[]; ortak: number[]; pot: number; asama: number; kucuk: number; buyuk: number; en_yuksek: number;
    odenecek: number; min_artis: number; maks: number; olaylar: string[]; sonuc: { ad: string; miktar: number; el: string | null }[];
    el_no: number; siram: boolean; kalan_sure: number; sonraki_el: number;
    ipucu: { sans: number; oneri: string; ton: "iyi" | "orta" | "kotu"; el: string } | null;
  };
  type Liste = { id: number; sahip: string; kucuk: number; buyuk: number; oyuncular: { ad: string; avatar: string | null; bot: boolean }[]; oynaniyor: boolean };

  const KORLER = [5, 25, 100, 500];
  const ASAMA = ["Kartlar dağıtıldı", "Flop", "Turn", "River", "El bitti"];
  const sayi = (n: number) => n.toLocaleString("tr-TR");

  let masalar = $state<Liste[]>([]);
  let masaId = $state<number | null>(null);
  let masa = $state<Masa | null>(null);
  let sahip = $state(false);
  let ogretici = $state(false);
  let ipuclari = $state(getJson("poker.ipucu", true));
  let mesgul = $state(false);
  let kor = $state(5);
  let alis = $state(1000);
  let artis = $state(0);
  let alisOtur = $state<Record<number, number>>({});
  let zaman = $state(Date.now());
  let alindi = $state(Date.now());
  let ilk = $state(true);

  const ben = $derived(masa?.oyuncular.find((o) => o.ben) ?? null);
  const kalan = $derived(masa ? Math.max(0, masa.kalan_sure - (zaman - alindi)) : 0);
  const sonrakiEl = $derived(masa && masa.sonraki_el >= 0 ? Math.max(0, masa.sonraki_el - (zaman - alindi)) : -1);

  function hataGoster(e: unknown) {
    notify(String((e as Error).message ?? e), "coin");
  }

  async function listeYukle() {
    try {
      const v = await istek<{ masalar: Liste[]; benim: number | null }>("GET", "/api/poker");
      masalar = v.masalar;
      if (v.benim && masaId === null) masaId = v.benim;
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
      void listeYukle();
      return;
    }
    const yeniSira = v.masa.siram && !masa?.siram;
    masa = v.masa;
    sahip = !!v.sahip;
    alindi = Date.now();
    if (yeniSira) artis = v.masa.min_artis;
  }

  async function masaYukle() {
    if (masaId === null) return;
    try {
      yaz(await istek("GET", `/api/poker/${masaId}`));
    } catch (e) {
      masa = null;
      masaId = null;
      hataGoster(e);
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
      const v = await istek<{ id: number; masa: Masa; sahip: boolean; altin: number }>("POST", "/api/poker", { kucuk: kor, alis });
      masaId = v.id;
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

  async function otur(m: Liste) {
    masaId = m.id;
    await hamle("otur", alisOtur[m.id] ?? m.buyuk * 100);
    if (!masa) masaId = null;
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

  onMount(() => {
    void listeYukle();
    const t = setInterval(() => {
      zaman = Date.now();
    }, 250);
    const y = setInterval(() => {
      if (masaId !== null && !mesgul) void masaYukle();
      else if (masaId === null) void listeYukle();
    }, 1500);
    return () => {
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

{#if !masa}
  <section class="panel giris">
    <div class="tx">
      <h3 class="h2"><Icon name="grid" size={18} />Poker (Texas Hold'em)</h3>
      <span class="sub">Arkadaşlarınla aynı masada oyna. Masaya otururken altınından fiş alırsın; kalkınca kalan fişin altınına döner.</span>
    </div>
    <button class="btn ghost" onclick={() => (ogretici = true)}><Icon name="book" size={15} />Nasıl oynanır?</button>
  </section>

  <div class="lobi">
    <section class="panel">
      <h3 class="h2">Masa aç</h3>
      <span class="sub small">Körler (zorunlu bahis)</span>
      <div class="seg">
        {#each KORLER as k (k)}<button aria-pressed={kor === k} onclick={() => (kor = k)}>{sayi(k)}/{sayi(k * 2)}</button>{/each}
      </div>
      <label class="alis">
        <span class="sub small">Masaya getireceğin fiş ({sayi(kor * 2 * 40)} – {sayi(kor * 2 * 200)})</span>
        <input type="number" min={kor * 80} max={kor * 400} step={kor * 2} bind:value={alis} />
      </label>
      <div class="acts">
        <button class="btn" disabled={mesgul || alis < kor * 80 || alis > kor * 400 || alis > altin} onclick={() => masaAc(false)}><Icon name="users" size={15} />Arkadaş masası aç</button>
        <button class="btn ghost" disabled={mesgul || alis < kor * 80 || alis > kor * 400 || alis > altin} onclick={() => masaAc(true)} title="3 bilgisayar oyuncusuyla, ipuçları açık"><Icon name="play" size={15} />Pratik masası</button>
      </div>
      {#if alis > altin}<span class="err small">Altının yetmiyor ({sayi(altin)}).</span>{/if}
    </section>

    <section class="panel">
      <h3 class="h2">Açık masalar</h3>
      {#if masalar.length === 0}
        <p class="sub">Şu an açık masa yok. Bir masa aç, arkadaşlarına "Altın Salonu → Poker'e gel" de.</p>
      {/if}
      {#each masalar as m (m.id)}
        {@const [en_az, en_cok] = alisSinir(m.buyuk)}
        <div class="masa-satir">
          <div class="ms-tx">
            <b>{m.sahip} masası</b>
            <span class="sub small">Körler {sayi(m.kucuk)}/{sayi(m.buyuk)} · {m.oyuncular.length}/6 kişi{m.oynaniyor ? " · oynanıyor" : ""}</span>
            <div class="yuzler">{#each m.oyuncular as o, i (i)}<span title={o.ad}>{#if o.bot}🤖{:else}<Avatar kisi={{ id: String(i), ad: o.ad, avatar: o.avatar }} boy={22} nokta={false} />{/if}</span>{/each}</div>
          </div>
          <input type="number" min={en_az} max={en_cok} step={m.buyuk} value={alisOtur[m.id] ?? Math.min(m.buyuk * 100, en_cok)} oninput={(e) => (alisOtur[m.id] = Number((e.target as HTMLInputElement).value))} title="Getireceğin fiş" />
          <button class="btn" disabled={mesgul || m.oyuncular.length >= 6 || en_cok < en_az} onclick={() => otur(m)}>Otur</button>
        </div>
      {/each}
    </section>
  </div>
{:else}
  {@const m = masa}
  <div class="ust">
    <span class="sub">Körler {sayi(m.kucuk)}/{sayi(m.buyuk)} · {m.el_no > 0 ? `${m.el_no}. el · ${ASAMA[m.asama]}` : "Başlamadı"}</span>
    <div class="acts">
      <label class="ipucu-anahtar"><input type="checkbox" bind:checked={ipuclari} onchange={() => void setJson("poker.ipucu", ipuclari)} />İpuçları</label>
      <button class="btn ghost sm" onclick={() => (ogretici = true)}><Icon name="book" size={14} />Kurallar</button>
      <button class="btn ghost sm" disabled={mesgul} onclick={kalk}><Icon name="back" size={14} />Kalk</button>
    </div>
  </div>

  <section class="cuha">
    <div class="koltuklar">
      {#each m.oyuncular as o, i (i)}
        <div class="koltuk" class:sira={o.sira} class:cekildi={o.cekildi} class:ben={o.ben}>
          <div class="kim">
            {#if o.bot}<span class="bot-yuz">🤖</span>{:else}<Avatar kisi={{ id: o.kullanici ?? String(i), ad: o.ad, avatar: o.avatar }} boy={30} nokta={false} />{/if}
            <div class="kim-tx"><b>{o.ad}{#if o.dagitici}<span class="d" title="Dağıtıcı">D</span>{/if}</b><span>{sayi(o.yigin)} fiş{o.hepsi ? " · hepsi ortada" : ""}</span></div>
          </div>
          <div class="kk">
            {#each o.kartlar as k, j (j)}<Kart kart={k} boy={o.ben ? 44 : 30} soluk={o.cekildi} />{/each}
          </div>
          {#if o.son}<span class="balon">{o.son}</span>{/if}
          {#if o.bu_tur > 0}<span class="fis">{sayi(o.bu_tur)}</span>{/if}
          {#if o.sira && kalan > 0}<span class="sure" style:width="{(kalan / 30000) * 100}%"></span>{/if}
        </div>
      {/each}
    </div>
    <div class="orta">
      <div class="kartlar">
        {#each [0, 1, 2, 3, 4] as i (i)}
          {#if m.ortak[i] !== undefined}<Kart kart={m.ortak[i]} boy={50} />{:else}<span class="bos-kart"></span>{/if}
        {/each}
      </div>
      <b class="pot"><Icon name="coin" size={16} />Pot {sayi(m.pot)}</b>
      {#if m.asama === 4 && m.sonuc.length}
        <div class="sonuc">{#each m.sonuc as s (s.ad)}<span><b>{s.ad}</b> +{sayi(s.miktar)}{s.el ? ` · ${s.el}` : ""}</span>{/each}</div>
      {/if}
    </div>
  </section>

  {#if ipuclari && m.ipucu}
    <section class="panel ipucu {m.ipucu.ton}">
      <div><span class="sub small">Elin</span><b>{m.ipucu.el}</b></div>
      <div><span class="sub small">Kazanma şansın</span><b class="yuzde">%{m.ipucu.sans}</b></div>
      <p>{m.ipucu.oneri}</p>
    </section>
  {/if}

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
      {:else if !ben}
        <button class="btn" disabled={mesgul} onclick={() => hamle("otur", Math.min(altin, m.buyuk * 100))}>Otur ({sayi(Math.min(altin, m.buyuk * 100))} fiş)</button>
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
      {/if}
    </section>
  {:else}
    <section class="panel kontroller"><span class="sub">{ben?.cekildi ? "Bu eli izliyorsun." : "Sıra başkasında…"}</span></section>
  {/if}

  <section class="panel olaylar">
    {#each m.olaylar.slice(-8) as o, i (i)}<span>{o}</span>{/each}
  </section>
{/if}

<style>
  .giris { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; }
  .giris .tx { flex: 1 1 300px; display: flex; flex-direction: column; gap: 4px; }
  .h2 { display: flex; align-items: center; gap: 8px; }
  .small { font-size: 12px; }
  .err { color: var(--bad); }
  .lobi { display: grid; grid-template-columns: minmax(280px, 1fr) minmax(320px, 1.4fr); gap: 14px; }
  .lobi .panel { display: flex; flex-direction: column; gap: 10px; }
  .alis { display: flex; flex-direction: column; gap: 4px; }
  input[type="number"] { width: 140px; background: var(--coal-2); border: 1px solid var(--line); border-radius: 12px; padding: 8px 12px; color: var(--text); font-weight: 700; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .masa-satir { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-top: 1px solid rgba(68, 74, 81, 0.45); }
  .masa-satir input { width: 110px; }
  .ms-tx { flex: 1; display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .yuzler { display: flex; gap: 4px; }
  .ust { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .ipucu-anahtar { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; cursor: pointer; }
  .ipucu-anahtar input { accent-color: var(--gold); }
  .cuha { display: flex; flex-direction: column; gap: 14px; padding: 16px; border-radius: 24px; background: radial-gradient(ellipse at center, #1f6b45, #123a28 75%); border: 6px solid #3b2a17; box-shadow: inset 0 0 40px rgba(0, 0, 0, 0.45); }
  .koltuklar { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .koltuk { position: relative; display: flex; flex-direction: column; gap: 6px; padding: 10px; border-radius: 14px; background: rgba(0, 0, 0, 0.28); border: 2px solid transparent; overflow: hidden; }
  .koltuk.sira { border-color: var(--gold); box-shadow: 0 0 12px rgba(227, 194, 112, 0.4); }
  .koltuk.ben { background: rgba(0, 0, 0, 0.4); }
  .koltuk.cekildi { opacity: 0.55; }
  .kim { display: flex; align-items: center; gap: 8px; }
  .bot-yuz { font-size: 22px; width: 30px; text-align: center; }
  .kim-tx { display: flex; flex-direction: column; min-width: 0; }
  .kim-tx b { display: flex; align-items: center; gap: 5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #f2efe6; }
  .kim-tx span { font-size: 12px; color: #c9d6cc; }
  .d { display: inline-grid; place-items: center; width: 17px; height: 17px; border-radius: 50%; background: #f6f3ea; color: #1d1f22; font-size: 10px; font-weight: 800; }
  .kk { display: flex; gap: 4px; }
  .balon { align-self: flex-start; font-size: 11.5px; padding: 2px 8px; border-radius: 999px; background: rgba(255, 255, 255, 0.14); color: #f2efe6; }
  .fis { position: absolute; top: 8px; right: 8px; font-size: 12px; font-weight: 800; padding: 2px 8px; border-radius: 999px; background: var(--gold); color: #1d1f22; }
  .sure { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--gold); transition: width 0.25s linear; }
  .orta { display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .kartlar { display: flex; gap: 6px; }
  .bos-kart { width: 50px; height: 71px; border-radius: 8px; border: 2px dashed rgba(255, 255, 255, 0.18); }
  .pot { display: flex; align-items: center; gap: 6px; color: var(--gold-glow); font-size: 17px; }
  .sonuc { display: flex; flex-direction: column; align-items: center; gap: 2px; color: #f2efe6; }
  .ipucu { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; border-left: 4px solid var(--gold); }
  .ipucu.iyi { border-left-color: var(--good); }
  .ipucu.kotu { border-left-color: var(--bad); }
  .ipucu > div { display: flex; flex-direction: column; }
  .ipucu p { margin: 0; flex: 1 1 260px; }
  .yuzde { font-size: 22px; font-family: var(--f-display); }
  .kontroller { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .artir { display: flex; align-items: center; gap: 8px; flex: 1 1 320px; }
  .artir input { flex: 1; min-width: 100px; }
  .olaylar { display: flex; flex-direction: column; gap: 2px; font-size: 13px; color: var(--muted); }
  @media (max-width: 860px) {
    .lobi { grid-template-columns: 1fr; }
  }
</style>
