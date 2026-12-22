<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import KapiGiris from "../components/KapiGiris.svelte";
  import Sekmeler from "../components/Sekmeler.svelte";
  // Altın Salonu (Faz 12): altın (gerçek para değil), saatlik/günlük/haftalık ödül, yazı tura, slot, blackjack.
  // Her şey GMID sunucusunda hesaplanır; burası yalnız gösterir.
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import Masalar from "../components/salon/Masalar.svelte";
  import Malikanem from "../components/salon/Malikanem.svelte";
  import Istatistik from "../components/salon/Istatistik.svelte";
  import Kupalar from "../components/salon/Kupalar.svelte";
  import SalonYonetim from "../components/salon/SalonYonetim.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { istek, sosyal, type Kisi } from "../social.svelte";
  import { notify } from "../toast.svelte";

  type Odul = { ad: "saatlik" | "gunluk" | "haftalik"; kalan: number; miktar: number };
  type El = {
    oyuncu: number[];
    kurpiyer: (number | null)[];
    oyuncu_deger: number;
    kurpiyer_deger: number;
    bahis: number;
    sonuc: string | null;
    odeme: number;
    ikiye: boolean;
  };
  type Hareket = { zaman: number; miktar: number; neden: string };
  type Ozet = { altin: number; oduller: Odul[]; el: El | null; hareketler: Hareket[]; liderler: { kisi: Kisi; altin: number }[]; basarim_hazir?: number };

  const ODUL_ADI = { saatlik: "Saatlik", gunluk: "Günlük", haftalik: "Haftalık" } as const;
  const SONUC: Record<string, [string, "iyi" | "kotu" | "esit"]> = {
    blackjack: ["Blackjack! 3:2 kazandın", "iyi"],
    kazandi: ["Kazandın", "iyi"],
    krupiye_batti: ["Krupiye battı, kazandın", "iyi"],
    berabere: ["Berabere, bahsin geri döndü", "esit"],
    kaybetti: ["Kaybettin", "kotu"],
    batti: ["21'i geçtin, battın", "kotu"],
  };
  const TAKIM = ["♠", "♥", "♦", "♣"];
  const DEGER = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];

  let o = $state<Ozet | null>(null);
  let hata = $state("");
  let mesgul = $state(false);
  let simdi = $state(Date.now());
  let alindi = $state(0);
  let hazirKupa = $state(0);
  let bahis = $state(100);
  let ytSonuc = $state<{ sonuc: string; kazandi: boolean } | null>(null);
  let donuyor = $state(false);
  let ytGecmis = $state<{ sonuc: string; kazandi: boolean }[]>([]);
  // Malikâne slotu: sembol, adı, üçlü çarpanı (sunucudaki SLOT ile aynı sıra).
  const SEMBOL = [
    ["🏰", "Kale", 50],
    ["👑", "Taç", 20],
    ["🔥", "Şömine", 10],
    ["🍷", "Şarap", 6],
    ["🎲", "Zar", 4],
    ["🃏", "Kart", 3],
  ] as const;
  let makara = $state<number[]>([0, 1, 2]);
  let duran = $state<boolean[]>([true, true, true]);
  let slotSonuc = $state<{ odeme: number; net: number } | null>(null);
  const bekle = (ms: number) => new Promise((r) => setTimeout(r, ms));
  let sekme = $state<"altin" | "masalar" | "malikane" | "istatistik" | "kupalar" | "yonetim">(((s: string) => (s === "poker" ? "masalar" : s))(getJson("salon.sekme", "altin")) as "altin" | "masalar" | "malikane" | "kupalar" | "yonetim");
  function sekmeSec(s: typeof sekme) {
    sekme = s;
    void setJson("salon.sekme", s);
    // Oynarken tamamlanan kupa sekmede sayı olarak görünsün.
    if (!mesgul) void yukle();
  }

  const altin = (n: number) => n.toLocaleString("tr-TR");
  const kalanYazi = (ms: number) => {
    const dk = Math.ceil(ms / 60000);
    if (dk >= 1440) return `${Math.floor(dk / 1440)} g ${Math.floor((dk % 1440) / 60)} sa`;
    if (dk >= 60) return `${Math.floor(dk / 60)} sa ${dk % 60} dk`;
    return `${dk} dk`;
  };
  const kartYazi = (k: number) => DEGER[k % 13] + TAKIM[Math.floor(k / 13)];
  const kirmizi = (k: number) => Math.floor(k / 13) === 1 || Math.floor(k / 13) === 2;
  const zamanYazi = (t: number) => new Date(t).toLocaleString("tr-TR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  const bahisGecerli = $derived(!!o && Number.isInteger(bahis) && bahis >= 10 && bahis <= Math.min(o.altin, 100000));

  async function yukle() {
    if (!sosyal.anahtar) return;
    try {
      o = await istek<Ozet>("GET", "/api/salon");
      hazirKupa = o.basarim_hazir ?? 0;
      alindi = simdi = Date.now();
      hata = "";
    } catch (e) {
      hata = String((e as Error).message ?? e);
      // Uzaklaştırıldıysa özür cezası ekranı (varsa) hemen açılsın.
      if (hata.includes("uzaklaştırıldın")) window.dispatchEvent(new Event("gmid-ozur-kontrol"));
    }
  }

  function kalan(od: Odul) {
    // Sayaç saati (15 sn'de bir) yanıttan geride kalabilir: geçen süre eksiye düşmesin, yoksa hazır ödül
    // bir an "1 dk" görünüp kilitleniyordu.
    return Math.max(0, od.kalan - Math.max(0, simdi - alindi));
  }

  async function odulAl(od: Odul) {
    mesgul = true;
    try {
      const v = await istek<Ozet & { kazanilan: number }>("POST", "/api/salon/odul", { tur: od.ad });
      o = v;
      alindi = simdi = Date.now();
      notify(`+${altin(v.kazanilan)} altın`, "coin");
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      mesgul = false;
    }
  }

  async function yaziTura(secim: "yazi" | "tura") {
    if (!o || !bahisGecerli) return;
    mesgul = true;
    donuyor = true;
    ytSonuc = null;
    try {
      const [v] = await Promise.all([
        istek<{ sonuc: string; kazandi: boolean; altin: number }>("POST", "/api/salon/yazitura", { bahis, secim }),
        new Promise((r) => setTimeout(r, 700)),
      ]);
      ytSonuc = v;
      ytGecmis = [v, ...ytGecmis].slice(0, 12);
      o.altin = v.altin;
      void yukle();
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      donuyor = false;
      mesgul = false;
    }
  }

  async function slotCevir() {
    if (!o || !bahisGecerli) return;
    mesgul = true;
    slotSonuc = null;
    duran = [false, false, false];
    const b = bahis;
    const t = setInterval(() => (makara = makara.map((m, i) => (duran[i] ? m : Math.floor(Math.random() * SEMBOL.length)))), 70);
    try {
      const [v] = await Promise.all([istek<{ makara: number[]; odeme: number; altin: number }>("POST", "/api/salon/slot", { bahis: b }), bekle(550)]);
      for (let i = 0; i < 3; i++) {
        await bekle(i === 0 ? 80 : 380);
        duran[i] = true;
        makara[i] = v.makara[i];
      }
      slotSonuc = { odeme: v.odeme, net: v.odeme - b };
      o.altin = v.altin;
      void yukle();
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      clearInterval(t);
      duran = [true, true, true];
      mesgul = false;
    }
  }

  async function bj(eylem: "basla" | "kart" | "dur" | "ikiye") {
    if (!o) return;
    mesgul = true;
    try {
      const v = await istek<{ el: El; altin: number }>("POST", "/api/salon/blackjack", { eylem, bahis });
      o.el = v.el;
      o.altin = v.altin;
      if (v.el.sonuc) void yukle().then(() => o && (o.el = v.el));
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      mesgul = false;
    }
  }

  onMount(() => {
    void yukle();
    const t = setInterval(() => (simdi = Date.now()), 15000);
    return () => clearInterval(t);
  });

  $effect(() => {
    if (sosyal.anahtar && !o) void yukle();
  });
</script>

{#if !sosyal.anahtar}
  <KapiGiris
    simge="coin"
    baslik="Altın Salonu'na buyur"
    aciklama="Altın biriktir, şansını dene, arkadaşlarla aynı masaya otur. Altın oyun parasıdır; gerçek para değildir."
    ozellikler={["Saatlik, günlük ve haftalık altın ödülü", "Yazı tura, Malikâne Slotu, blackjack", "Arkadaşlarla poker, okey, rulet ve emlak masaları"]}
  />
{:else}
  <div class="salon">
    <section class="panel kasa">
      <span class="para"><Icon name="coin" size={30} /></span>
      <div class="tx">
        <span class="sub small">Altının</span>
        <b class="miktar">{o ? altin(o.altin) : "…"}</b>
        <span class="sub small">Oyun parası: gerçek para değildir, satılmaz, alınmaz.</span>
      </div>
      <div class="oduller">
        {#each o?.oduller ?? [] as od (od.ad)}
          {@const k = kalan(od)}
          <button class="odul" class:hazir={k === 0} disabled={k > 0 || mesgul} onclick={() => odulAl(od)} title={od.ad === "gunluk" ? "Her gün üst üste alınca büyür (7. günde 1.100)" : ""}>
            <span>{ODUL_ADI[od.ad]}</span>
            <b>+{altin(od.miktar)}</b>
            <small>{k === 0 ? "Al" : kalanYazi(k)}</small>
          </button>
        {/each}
      </div>
    </section>
    {#if hata}<p class="err">{hata}</p>{/if}

    <nav class="sekme-sira">
      <Sekmeler
        sekmeler={[
          { id: "altin" as const, ad: "Şans Oyunları", simge: "coin" as const },
          { id: "masalar" as const, ad: "Oyun Masaları", simge: "grid" as const },
          { id: "malikane" as const, ad: "Malikânem", simge: "castle" as const },
          { id: "istatistik" as const, ad: "İstatistik", simge: "chart" as const },
          { id: "kupalar" as const, ad: "Kupalar", simge: "trophy" as const, sayi: hazirKupa || undefined },
          ...(sosyal.yonetici ? [{ id: "yonetim" as const, ad: "Yönetim", simge: "shield" as const }] : []),
        ]}
        secili={sekme}
        sec={sekmeSec}
        etiket="Salon bölümleri"
      />
    </nav>

    {#if sekme === "masalar" && o}
      <Masalar bind:altin={o.altin} />
    {:else if sekme === "malikane" && o}
      <Malikanem bind:altin={o.altin} />
    {:else if sekme === "istatistik" && o}
      <Istatistik />
    {:else if sekme === "kupalar" && o}
      <Kupalar bind:altin={o.altin} bind:hazir={hazirKupa} />
    {:else if sekme === "yonetim" && sosyal.yonetici}
      <SalonYonetim />
    {:else}
    <section class="panel bahis">
      <span class="sub">Bahis</span>
      <input type="number" min="10" max="100000" step="10" bind:value={bahis} disabled={mesgul || !!o?.el} />
      <div class="seg">
        {#each [50, 100, 500, 1000] as b (b)}
          <button aria-pressed={bahis === b} disabled={mesgul || !!o?.el} onclick={() => (bahis = b)}>{altin(b)}</button>
        {/each}
        <button disabled={mesgul || !!o?.el || !o} onclick={() => o && (bahis = Math.max(10, Math.floor(o.altin / 2)))}>Yarısı</button>
        <button disabled={mesgul || !!o?.el || !o} onclick={() => o && (bahis = Math.min(o.altin, 100000))}>Hepsi</button>
      </div>
      {#if o && !bahisGecerli && !o.el}<span class="err small">Bahis 10 ile {altin(Math.min(o.altin, 100000))} arasında olmalı.</span>{/if}
    </section>

    <div class="oyunlar">
      <section class="panel oyun">
        <h3 class="h2"><Icon name="coin" size={18} />Yazı Tura</h3>
        <div class="sahne">
          {#key ytSonuc}
            <div class="para3d" class:doner={donuyor} class:indi={!!ytSonuc && !donuyor} class:iyi={ytSonuc?.kazandi} class:kotu={ytSonuc && !ytSonuc.kazandi} style:--son={ytSonuc?.sonuc === "tura" ? "180deg" : "0deg"}>
              <div class="yuz on"><b>1</b><small>ALTIN</small><span>YAZI</span></div>
              <div class="yuz arka">
                <svg viewBox="0 0 240 120" aria-hidden="true"><path d="M10 118V62h14V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h12V26l14-16 14 16v36h12V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h14v56Z" /></svg>
                <span>TURA</span>
              </div>
            </div>
          {/key}
          <span class="golge" class:doner={donuyor}></span>
        </div>
        <p class="sonuc" class:iyi={ytSonuc?.kazandi} class:kotu={ytSonuc && !ytSonuc.kazandi}>
          {#if donuyor}Para havada…{:else if ytSonuc}{ytSonuc.kazandi ? `${ytSonuc.sonuc === "yazi" ? "Yazı" : "Tura"}! Kazandın, +${altin(bahis)}` : `${ytSonuc.sonuc === "yazi" ? "Yazı" : "Tura"} geldi. −${altin(bahis)}`}{:else}Seçimini yap: bilirsen bahsin ikiye katlanır.{/if}
        </p>
        <div class="acts">
          <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => yaziTura("yazi")}>Yazı</button>
          <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => yaziTura("tura")}>Tura</button>
        </div>
        {#if ytGecmis.length}
          <div class="gecmis" aria-label="Son atışlar">
            {#each ytGecmis as g, i (ytGecmis.length - i)}<span class:iyi={g.kazandi} title={g.kazandi ? "Kazandın" : "Kaybettin"}>{g.sonuc === "yazi" ? "Y" : "T"}</span>{/each}
          </div>
        {/if}
      </section>

      <section class="panel oyun">
        <h3 class="h2"><Icon name="sparkle" size={18} />Malikâne Slotu</h3>
        <div class="slot" class:kazandi={!!slotSonuc && slotSonuc.odeme > 0} class:buyuk={!!slotSonuc && slotSonuc.odeme >= bahis * 10}>
          <div class="lambalar" aria-hidden="true">{#each Array(11) as _, i (i)}<i style:--i={i}></i>{/each}</div>
          <div class="pencere">
            {#each makara as m, i (i)}
              <div class="makara" class:doner={!duran[i]}>
                <span class="kenar">{SEMBOL[(m + SEMBOL.length - 1) % SEMBOL.length][0]}</span>
                <span class="orta">{SEMBOL[m][0]}</span>
                <span class="kenar">{SEMBOL[(m + 1) % SEMBOL.length][0]}</span>
              </div>
            {/each}
            <span class="cizgi" aria-hidden="true"></span>
          </div>
        </div>
        <p class="sonuc" class:iyi={!!slotSonuc && slotSonuc.net > 0} class:esit={!!slotSonuc && slotSonuc.net === 0} class:kotu={!!slotSonuc && slotSonuc.odeme === 0}>
          {#if slotSonuc}{slotSonuc.odeme === 0 ? `Bu sefer olmadı. −${altin(bahis)}` : slotSonuc.odeme >= bahis * 10 ? `BÜYÜK İKRAMİYE! +${altin(slotSonuc.odeme)}` : `Kazandın! +${altin(slotSonuc.odeme)}`}{:else}Üç aynı sembol büyük öder; herhangi iki aynı 1,5×.{/if}
        </p>
        <div class="acts">
          <button class="btn" disabled={mesgul || !bahisGecerli} onclick={slotCevir}>Çevir ({altin(bahis)})</button>
        </div>
        <div class="tablo" aria-label="Ödeme tablosu">
          {#each SEMBOL as [e, ad, x] (ad)}<span title={`Üç ${ad}`}><i>{e}{e}{e}</i>{x}×</span>{/each}
        </div>
      </section>

      <section class="panel oyun bj">
        <h3 class="h2"><Icon name="grid" size={18} />Blackjack</h3>
        <div class="masa">
          {#if o?.el}
            {@const el = o.el}
            <span class="yazi-masa" aria-hidden="true">BLACKJACK 3:2 ÖDER · KRUPİYE 17'DE DURUR</span>
            <div class="taraf">
              <span class="etiket">Krupiye · {el.kurpiyer_deger}{el.sonuc ? "" : "+"}</span>
              <div class="kartlar">
                {#each el.kurpiyer as k, i (i)}
                  {#if k === null}<span class="kart arka"></span>{:else}<span class="kart" class:kirmizi={kirmizi(k)}><i>{DEGER[k % 13]}<br />{TAKIM[Math.floor(k / 13)]}</i><b>{TAKIM[Math.floor(k / 13)]}</b></span>{/if}
                {/each}
              </div>
            </div>
            <div class="taraf">
              <div class="kartlar">
                {#each el.oyuncu as k, i (i)}<span class="kart" class:kirmizi={kirmizi(k)}><i>{DEGER[k % 13]}<br />{TAKIM[Math.floor(k / 13)]}</i><b>{TAKIM[Math.floor(k / 13)]}</b></span>{/each}
              </div>
              <span class="etiket">Sen · {el.oyuncu_deger}</span>
              <span class="fis" title="Bahis">{altin(el.bahis)}</span>
            </div>
          {:else}
            <div class="bos-masa">
              <span class="kart arka"></span><span class="kart arka"></span>
              <p>21'e en yakın sen ol, ama geçme.</p>
              <small>BLACKJACK 3:2 ÖDER · KRUPİYE 17'DE DURUR</small>
            </div>
          {/if}
        </div>
        {#if o?.el}
          {@const el = o.el}
          {#if el.sonuc}
            {@const [yazi, tur] = SONUC[el.sonuc] ?? [el.sonuc, "esit"]}
            <p class="sonuc {tur}">{yazi}{el.odeme > 0 ? ` · +${altin(el.odeme)}` : ""}</p>
            <div class="acts">
              <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => bj("basla")}>Yeni el ({altin(bahis)})</button>
              <button class="btn ghost" disabled={mesgul} onclick={() => o && (o.el = null)}>Kapat</button>
            </div>
          {:else}
            <div class="acts">
              <button class="btn" disabled={mesgul} onclick={() => bj("kart")}>Kart çek</button>
              <button class="btn" disabled={mesgul} onclick={() => bj("dur")}>Dur</button>
              {#if el.ikiye}<button class="btn ghost" disabled={mesgul || (o?.altin ?? 0) < el.bahis} onclick={() => bj("ikiye")} title="Bahsi ikiye katla, tek kart al, dur">İkiye katla</button>{/if}
            </div>
          {/if}
        {:else}
          <div class="acts">
            <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => bj("basla")}>Dağıt ({altin(bahis)})</button>
          </div>
        {/if}
      </section>
    </div>

    <div class="alt">
      <section class="panel">
        <h3 class="h2"><Icon name="trophy" size={18} />En zenginler</h3>
        {#each o?.liderler ?? [] as l, i (l.kisi.id)}
          <div class="satir" class:ben={l.kisi.id === sosyal.ben?.id}>
            <span class="sira">{i + 1}</span><Avatar kisi={l.kisi} boy={26} nokta={false} /><span class="ad">{l.kisi.ad}</span><b>{altin(l.altin)}</b>
          </div>
        {/each}
      </section>
      <section class="panel">
        <h3 class="h2"><Icon name="clock" size={18} />Son hareketler</h3>
        {#each o?.hareketler ?? [] as h, i (i)}
          <div class="satir">
            <span class="ad">{h.neden}<small>{zamanYazi(h.zaman)}</small></span><b class:iyi={h.miktar > 0} class:kotu={h.miktar < 0}>{h.miktar > 0 ? "+" : ""}{altin(h.miktar)}</b>
          </div>
        {/each}
      </section>
    </div>
    {/if}
  </div>
{/if}

<style>
  .salon { display: flex; flex-direction: column; gap: 14px; max-width: 1100px; margin: 0 auto; }
  .kasa { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; border-color: rgba(227, 194, 112, 0.45); background: linear-gradient(120deg, rgba(227, 194, 112, 0.1), rgba(34, 37, 42, 0.72) 60%); }
  .para { width: 60px; height: 60px; border-radius: 18px; display: grid; place-items: center; color: var(--gold); background: rgba(227, 194, 112, 0.14); flex: none; }
  .tx { flex: 1 1 220px; display: flex; flex-direction: column; gap: 2px; }
  .miktar { font-family: var(--f-display); font-size: 34px; color: var(--gold-glow); line-height: 1.1; }
  .small { font-size: 12px; }
  .oduller { display: flex; gap: 8px; flex-wrap: wrap; }
  .odul { display: flex; flex-direction: column; align-items: center; gap: 2px; min-width: 92px; padding: 10px 12px; border-radius: 14px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); color: var(--muted); cursor: pointer; }
  .odul b { color: var(--text); font-size: 16px; }
  .odul small { font-size: 11.5px; }
  .odul.hazir { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.12); }
  .odul.hazir small { font-weight: 700; }
  .odul:disabled { cursor: default; opacity: 0.75; }
  .err { color: var(--bad); margin: 0; }
  .bahis { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .bahis input { width: 120px; background: var(--coal-2); border: 1px solid var(--line); border-radius: 12px; padding: 9px 12px; color: var(--text); font-weight: 700; }
  .oyunlar { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .oyunlar .bj { grid-column: 1 / -1; }
  .oyun { display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; }
  .oyun .h2 { align-self: flex-start; display: flex; align-items: center; gap: 8px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .sonuc { margin: 0; color: var(--muted); min-height: 1.4em; }
  .sonuc.iyi { color: var(--good); font-weight: 700; }
  .sonuc.kotu { color: var(--bad); font-weight: 700; }
  .sonuc.esit { color: var(--gold); font-weight: 700; }

  /* Yazı tura: iki yüzlü altın para; havada döner, inişte sonuç yüzüne oturur. */
  .sahne { position: relative; height: 150px; width: 100%; display: grid; place-items: center; perspective: 700px; }
  .para3d { position: relative; width: 116px; height: 116px; transform-style: preserve-3d; transform: rotateY(var(--son)); }
  .para3d.doner { animation: havada 0.5s linear infinite; }
  .para3d.indi { animation: inis 0.7s cubic-bezier(0.2, 0.8, 0.25, 1); }
  @keyframes havada { 0% { transform: translateY(0) rotateX(0); } 50% { transform: translateY(-26px) rotateX(180deg); } 100% { transform: translateY(0) rotateX(360deg); } }
  @keyframes inis { from { transform: translateY(-30px) rotateY(calc(var(--son) + 720deg)) scale(1.1); } to { transform: rotateY(var(--son)); } }
  .yuz { position: absolute; inset: 0; border-radius: 50%; backface-visibility: hidden; display: flex; flex-direction: column; align-items: center; justify-content: center; color: #4a3608;
    background: radial-gradient(circle at 35% 28%, #fff2c2, #e7bf5c 45%, #b8892a 80%, #8d651a);
    box-shadow: inset 0 0 0 5px rgba(120, 84, 20, 0.55), inset 0 0 0 9px rgba(255, 240, 190, 0.35), inset 0 -6px 14px rgba(90, 60, 10, 0.4), 0 8px 20px rgba(0, 0, 0, 0.4); }
  .yuz b { font-family: var(--f-display); font-size: 40px; line-height: 1; }
  .yuz small { font-size: 10px; font-weight: 800; letter-spacing: 0.2em; }
  .yuz span { position: absolute; bottom: 14px; font-size: 9px; font-weight: 800; letter-spacing: 0.24em; opacity: 0.7; }
  .yuz.arka { transform: rotateY(180deg); }
  .yuz.arka svg { width: 72px; fill: rgba(74, 54, 8, 0.85); margin-top: -10px; }
  .para3d.iyi .yuz { box-shadow: inset 0 0 0 5px rgba(120, 84, 20, 0.55), inset 0 0 0 9px rgba(255, 240, 190, 0.35), 0 0 0 4px var(--good), 0 0 26px rgba(92, 192, 138, 0.45); }
  .para3d.kotu .yuz { box-shadow: inset 0 0 0 5px rgba(120, 84, 20, 0.55), inset 0 0 0 9px rgba(255, 240, 190, 0.35), 0 0 0 4px var(--bad); }
  .golge { position: absolute; bottom: 4px; width: 90px; height: 12px; border-radius: 50%; background: radial-gradient(rgba(0, 0, 0, 0.5), transparent 70%); }
  .golge.doner { animation: golge 0.5s linear infinite; }
  @keyframes golge { 50% { transform: scale(0.65); opacity: 0.5; } }
  .gecmis { display: flex; gap: 5px; flex-wrap: wrap; justify-content: center; }
  .gecmis span { width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; font-size: 10.5px; font-weight: 800; color: var(--bad); border: 1px solid rgba(224, 93, 93, 0.45); background: rgba(224, 93, 93, 0.08); }
  .gecmis span.iyi { color: var(--good); border-color: rgba(92, 192, 138, 0.5); background: rgba(92, 192, 138, 0.1); }
  .gecmis span:first-child { transform: scale(1.12); }

  /* Slot: bordo-ahşap dolap, altın kenar, lambalar, üç makara ve kazanç çizgisi. */
  .slot { position: relative; width: min(100%, 330px); padding: 30px 16px 18px; border-radius: 22px 22px 16px 16px;
    background: linear-gradient(180deg, #5b1f2a, #3a1219 70%, #2a0d12); box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.55), inset 0 0 0 6px #2a0d12, inset 0 0 0 7px rgba(227, 194, 112, 0.3), 0 12px 28px rgba(0, 0, 0, 0.45); }
  .lambalar { position: absolute; top: 10px; left: 22px; right: 22px; display: flex; justify-content: space-between; }
  .lambalar i { width: 8px; height: 8px; border-radius: 50%; background: #8a6a2a; box-shadow: 0 0 4px rgba(255, 200, 100, 0.3); }
  .slot.kazandi .lambalar i { animation: lamba 0.5s calc(var(--i) * 45ms) ease-in-out infinite alternate; }
  @keyframes lamba { from { background: #8a6a2a; } to { background: #ffe9a8; box-shadow: 0 0 10px #ffd36b; } }
  .pencere { position: relative; display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; padding: 8px; border-radius: 12px; background: #1a0a0d; box-shadow: inset 0 4px 12px rgba(0, 0, 0, 0.7); }
  .makara { display: flex; flex-direction: column; align-items: center; height: 132px; justify-content: center; border-radius: 8px; overflow: hidden;
    background: linear-gradient(180deg, #9d9585, #f5f0e4 28%, #fffdf6 50%, #f5f0e4 72%, #9d9585); }
  .makara span { line-height: 1; user-select: none; }
  .makara .orta { font-size: 40px; padding: 6px 0; }
  .makara .kenar { font-size: 26px; opacity: 0.35; filter: grayscale(0.4); }
  .makara.doner span { animation: titre 0.07s linear infinite; filter: blur(1.5px); }
  @keyframes titre { from { transform: translateY(-6px); } to { transform: translateY(6px); } }
  .cizgi { position: absolute; left: 4px; right: 4px; top: 50%; height: 2px; margin-top: -1px; background: rgba(192, 57, 43, 0.55); pointer-events: none; }
  .slot.kazandi .cizgi { background: var(--gold-glow); box-shadow: 0 0 12px var(--gold); height: 3px; }
  .slot.buyuk { animation: sars 0.4s ease-in-out 2; }
  @keyframes sars { 25% { transform: rotate(-1deg) scale(1.02); } 75% { transform: rotate(1deg) scale(1.02); } }
  .tablo { display: flex; flex-wrap: wrap; gap: 4px 12px; justify-content: center; font-size: 12px; color: var(--muted); }
  .tablo span { display: inline-flex; align-items: center; gap: 4px; font-weight: 700; }
  .tablo i { font-style: normal; font-size: 11px; letter-spacing: -2px; }

  /* Blackjack masası: ahşap kenarlı yeşil çuha, krupiye tarafı düz, oyuncu tarafı kavisli. */
  .masa { position: relative; display: flex; flex-direction: column; justify-content: space-between; gap: 18px; width: 100%; min-height: 400px; padding: 22px 18px 34px;
    border: 12px solid transparent; border-radius: 20px 20px 48% 48% / 20px 20px 26% 26%;
    background: radial-gradient(ellipse at 50% 30%, #2f7a50, #1d5236 60%, #143b27) padding-box, linear-gradient(180deg, #7a4e26, #4a2c14) border-box;
    box-shadow: 0 0 0 1px rgba(227, 194, 112, 0.35), 0 14px 30px rgba(0, 0, 0, 0.45), inset 0 0 40px rgba(0, 0, 0, 0.35); }
  .yazi-masa { position: absolute; left: 0; right: 0; top: 50%; transform: translateY(-50%); font-family: var(--f-display); font-size: 12px; font-weight: 800; letter-spacing: 0.22em; color: rgba(227, 194, 112, 0.28); pointer-events: none; }
  .taraf { position: relative; display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .etiket { font-size: 12.5px; font-weight: 700; color: rgba(255, 255, 255, 0.82); padding: 2px 10px; border-radius: 999px; background: rgba(0, 0, 0, 0.25); }
  .kartlar { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .kart { position: relative; width: 60px; height: 86px; border-radius: 8px; background: linear-gradient(160deg, #fffdf7, #efe9da); color: #1d1f22; display: grid; place-items: center; box-shadow: 0 4px 10px rgba(0, 0, 0, 0.4); animation: dagit 0.35s cubic-bezier(0.2, 0.8, 0.3, 1); }
  .kart i { position: absolute; top: 5px; left: 6px; font-style: normal; font-weight: 800; font-size: 13px; line-height: 1; text-align: center; }
  .kart b { font-size: 30px; }
  .kart.kirmizi { color: #c0392b; }
  .kart.arka { background: radial-gradient(circle, rgba(227, 194, 112, 0.35) 0 9px, transparent 10px), repeating-linear-gradient(45deg, #5b1f2a 0 5px, #7a2a38 5px 10px); box-shadow: inset 0 0 0 3px #f3ecda, 0 4px 10px rgba(0, 0, 0, 0.4); }
  @keyframes dagit { from { transform: translate(40px, -60px) rotate(-12deg); opacity: 0; } }
  .fis { position: absolute; right: 8%; bottom: 4px; width: 50px; height: 50px; border-radius: 50%; display: grid; place-items: center; font-size: 11px; font-weight: 800; color: #fff;
    background: radial-gradient(circle, #b8322f 0 54%, transparent 55%), repeating-conic-gradient(#fff 0 12deg, #b8322f 12deg 36deg); box-shadow: 0 3px 8px rgba(0, 0, 0, 0.45); }
  .bos-masa { flex: 1; display: flex; flex-wrap: wrap; align-items: center; align-content: center; justify-content: center; gap: 8px; }
  .bos-masa small { flex-basis: 100%; font-family: var(--f-display); font-size: 11.5px; font-weight: 800; letter-spacing: 0.22em; color: rgba(227, 194, 112, 0.45); }
  .bos-masa .kart { animation: none; }
  .bos-masa .kart:first-child { transform: rotate(-8deg); }
  .bos-masa .kart:nth-child(2) { transform: rotate(6deg); margin-left: -26px; }
  .bos-masa p { flex-basis: 100%; margin: 6px 0 0; color: rgba(255, 255, 255, 0.75); font-size: 13px; }
  .alt { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .alt .h2 { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .satir { display: flex; align-items: center; gap: 10px; padding: 7px 0; border-top: 1px solid rgba(68, 74, 81, 0.45); }
  .satir.ben .ad { color: var(--gold-glow); font-weight: 700; }
  .sira { width: 18px; color: var(--dim); font-weight: 700; text-align: right; }
  .ad { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: flex; flex-direction: column; }
  .ad small { color: var(--dim); font-size: 11px; }
  b.iyi { color: var(--good); }
  b.kotu { color: var(--bad); }
  @media (max-width: 860px) {
    .oyunlar, .alt { grid-template-columns: 1fr; }
    .yazi-masa { display: none; }
  }
</style>
