<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Altın Salonu (Faz 12): altın (gerçek para değil), saatlik/günlük/haftalık ödül, yazı tura, blackjack.
  // Her şey GMID sunucusunda hesaplanır; burası yalnız gösterir.
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import Masalar from "../components/salon/Masalar.svelte";
  import SalonYonetim from "../components/salon/SalonYonetim.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { istek, sosyal, type Kisi } from "../social.svelte";
  import { nav } from "../player.svelte";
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
  type Ozet = { altin: number; oduller: Odul[]; el: El | null; hareketler: Hareket[]; liderler: { kisi: Kisi; altin: number }[] };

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
  let bahis = $state(100);
  let ytSonuc = $state<{ sonuc: string; kazandi: boolean } | null>(null);
  let donuyor = $state(false);
  let sekme = $state<"altin" | "masalar" | "yonetim">(((s: string) => (s === "poker" ? "masalar" : s))(getJson("salon.sekme", "altin")) as "altin" | "masalar" | "yonetim");
  function sekmeSec(s: typeof sekme) {
    sekme = s;
    void setJson("salon.sekme", s);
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
      o.altin = v.altin;
      void yukle();
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      donuyor = false;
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
  <section class="panel bos">
    <Icon name="coin" size={30} />
    <b>Altın Salonu</b>
    <span class="sub">Altın topla, yazı tura ve blackjack oyna. Altının sunucuda saklanır; bunun için Topluluk'tan Discord ile giriş yap.</span>
    <button class="btn" onclick={() => nav.go("social")}><Icon name="users" size={16} />Topluluk'a git</button>
  </section>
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

    <nav class="seg sekmeler">
      <button aria-pressed={sekme === "altin"} onclick={() => sekmeSec("altin")}><Icon name="coin" size={14} />Yazı Tura & Blackjack</button>
      <button aria-pressed={sekme === "masalar"} onclick={() => sekmeSec("masalar")}><Icon name="grid" size={14} />Oyun Masaları</button>
      {#if sosyal.yonetici}<button aria-pressed={sekme === "yonetim"} onclick={() => sekmeSec("yonetim")}><Icon name="shield" size={14} />Yönetim</button>{/if}
    </nav>

    {#if sekme === "masalar" && o}
      <Masalar bind:altin={o.altin} />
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
        <div class="madeni" class:doner={donuyor} class:iyi={ytSonuc?.kazandi} class:kotu={ytSonuc && !ytSonuc.kazandi}>
          {donuyor ? "?" : ytSonuc ? (ytSonuc.sonuc === "yazi" ? "YAZI" : "TURA") : "?"}
        </div>
        <p class="sonuc">
          {#if ytSonuc}{ytSonuc.kazandi ? `Kazandın! +${altin(bahis)}` : `Kaybettin, −${altin(bahis)}`}{:else}Seçimini yap: bilirsen bahsin ikiye katlanır.{/if}
        </p>
        <div class="acts">
          <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => yaziTura("yazi")}>Yazı</button>
          <button class="btn" disabled={mesgul || !bahisGecerli} onclick={() => yaziTura("tura")}>Tura</button>
        </div>
      </section>

      <section class="panel oyun bj">
        <h3 class="h2"><Icon name="grid" size={18} />Blackjack</h3>
        {#if o?.el}
          {@const el = o.el}
          <div class="masa">
            <div class="taraf">
              <span class="sub small">Krupiye · {el.kurpiyer_deger}{el.sonuc ? "" : "+"}</span>
              <div class="kartlar">
                {#each el.kurpiyer as k, i (i)}
                  {#if k === null}<span class="kart arka"></span>{:else}<span class="kart" class:kirmizi={kirmizi(k)}>{kartYazi(k)}</span>{/if}
                {/each}
              </div>
            </div>
            <div class="taraf">
              <span class="sub small">Sen · {el.oyuncu_deger} · bahis {altin(el.bahis)}</span>
              <div class="kartlar">
                {#each el.oyuncu as k, i (i)}<span class="kart" class:kirmizi={kirmizi(k)}>{kartYazi(k)}</span>{/each}
              </div>
            </div>
          </div>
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
          <p class="sonuc">21'e en yakın sen ol, ama geçme. Krupiye 17'de durur; blackjack 3:2 öder.</p>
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
  .sekmeler button { display: inline-flex; align-items: center; gap: 6px; }
  .salon { display: flex; flex-direction: column; gap: 14px; max-width: 1100px; margin: 0 auto; }
  .bos { display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; max-width: 520px; margin: 40px auto; color: var(--gold); }
  .bos b { color: var(--text); font-size: 18px; }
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
  .oyunlar { display: grid; grid-template-columns: minmax(260px, 1fr) minmax(320px, 1.6fr); gap: 14px; }
  .oyun { display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; }
  .oyun .h2 { align-self: flex-start; display: flex; align-items: center; gap: 8px; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .madeni { width: 110px; height: 110px; border-radius: 50%; display: grid; place-items: center; font-family: var(--f-display); font-size: 22px; font-weight: 800; color: #3a2c08;
    background: radial-gradient(circle at 35% 30%, #fbe7a8, #d9ae4b 60%, #a87c22); box-shadow: inset 0 0 0 6px rgba(0, 0, 0, 0.12), 0 6px 18px rgba(0, 0, 0, 0.35); }
  .madeni.doner { animation: don 0.35s linear infinite; }
  .madeni.iyi { box-shadow: inset 0 0 0 6px rgba(0, 0, 0, 0.12), 0 0 0 4px var(--good); }
  .madeni.kotu { box-shadow: inset 0 0 0 6px rgba(0, 0, 0, 0.12), 0 0 0 4px var(--bad); }
  @keyframes don { from { transform: rotateY(0); } to { transform: rotateY(360deg); } }
  .sonuc { margin: 0; color: var(--muted); min-height: 1.4em; }
  .sonuc.iyi { color: var(--good); font-weight: 700; }
  .sonuc.kotu { color: var(--bad); font-weight: 700; }
  .sonuc.esit { color: var(--gold); font-weight: 700; }
  .masa { display: flex; flex-direction: column; gap: 14px; width: 100%; padding: 14px; border-radius: 16px; background: radial-gradient(ellipse at center, rgba(40, 110, 70, 0.35), rgba(20, 50, 35, 0.35)); border: 1px solid rgba(92, 192, 138, 0.25); }
  .taraf { display: flex; flex-direction: column; align-items: center; gap: 6px; }
  .kartlar { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .kart { width: 52px; height: 74px; border-radius: 8px; background: #f6f3ea; color: #1d1f22; display: grid; place-items: center; font-weight: 800; font-size: 18px; box-shadow: 0 3px 8px rgba(0, 0, 0, 0.35); }
  .kart.kirmizi { color: #c0392b; }
  .kart.arka { background: repeating-linear-gradient(45deg, #7a5c1c 0 6px, #a87c22 6px 12px); }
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
  }
</style>
