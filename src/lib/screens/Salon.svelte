<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import KapiGiris from "../components/KapiGiris.svelte";
  import Sekmeler from "../components/Sekmeler.svelte";
  // Altın Salonu (Faz 12): altın (gerçek para değil), saatlik/günlük/haftalık ödül, yazı tura, slot, blackjack.
  // Her şey GMID sunucusunda hesaplanır; burası yalnız gösterir.
  import { onMount, untrack } from "svelte";
  import Icon from "../Icon.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import BlackjackOyunu, { type El } from "../components/salon/BlackjackOyunu.svelte";
  import Emlak from "../components/salon/Emlak.svelte";
  import Okey from "../components/salon/Okey.svelte";
  import OyunMenusu, { OYUN_ADI, type OyunId } from "../components/salon/OyunMenusu.svelte";
  import OyunSahnesi from "../components/salon/OyunSahnesi.svelte";
  import Poker from "../components/salon/Poker.svelte";
  import Rulet from "../components/salon/Rulet.svelte";
  import SlotOyunu from "../components/salon/SlotOyunu.svelte";
  import YaziTuraOyunu from "../components/salon/YaziTuraOyunu.svelte";
  import Malikanem from "../components/salon/Malikanem.svelte";
  import Istatistik from "../components/salon/Istatistik.svelte";
  import Kupalar from "../components/salon/Kupalar.svelte";
  import SalonYonetim from "../components/salon/SalonYonetim.svelte";
  import { focus, takeFocus } from "../focus.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { istek, sosyal, type Kisi } from "../social.svelte";
  import { notify } from "../toast.svelte";

  type Odul = { ad: "saatlik" | "gunluk" | "haftalik"; kalan: number; miktar: number };
  type Hareket = { zaman: number; miktar: number; neden: string };
  type Ozet = { altin: number; oduller: Odul[]; el: El | null; hareketler: Hareket[]; liderler: { kisi: Kisi; altin: number }[]; basarim_hazir?: number };

  const ODUL_ADI = { saatlik: "Saatlik", gunluk: "Günlük", haftalik: "Haftalık", yilbasi: "Yılbaşı" } as const;
  let o = $state<Ozet | null>(null);
  let hata = $state("");
  let mesgul = $state(false);
  let simdi = $state(Date.now());
  let alindi = $state(0);
  let hazirKupa = $state(0);
  let bahis = $state(getJson("salon.bahis", 100));
  /** Tam ekran açık olan oyun (yoksa oyun menüsü). */
  let oyun = $state<OyunId | null>(null);
  type Sekme = "altin" | "malikane" | "istatistik" | "kupalar" | "yonetim";
  // Eski sürümün "Oyun Masaları" sekmesi oyun menüsüne katıldı.
  let sekme = $state<Sekme>(((x: string) => (x === "poker" || x === "masalar" ? "altin" : x))(getJson("salon.sekme", "altin")) as Sekme);
  function sekmeSec(s: Sekme) {
    sekme = s;
    void setJson("salon.sekme", s);
    // Oynarken tamamlanan kupa sekmede sayı olarak görünsün.
    if (!mesgul) void yukle();
  }

  // "salon:rulet", "salon:kupalar": arama ve Yenilikler doğrudan oyunu ya da bölümü açar.
  $effect(() => {
    void focus.n;
    const x = untrack(() => takeFocus("salon"));
    if (!x) return;
    if (x in OYUN_ADI) {
      sekme = "altin";
      oyun = x as OyunId;
    } else if (x === "malikane" || x === "istatistik" || x === "kupalar") {
      oyun = null;
      sekme = x;
    }
  });

  const altin = (n: number) => n.toLocaleString("tr-TR");
  const kalanYazi = (ms: number) => {
    const dk = Math.ceil(ms / 60000);
    if (dk >= 1440) return `${Math.floor(dk / 1440)} g ${Math.floor((dk % 1440) / 60)} sa`;
    if (dk >= 60) return `${Math.floor(dk / 60)} sa ${dk % 60} dk`;
    return `${dk} dk`;
  };
  const zamanYazi = (t: number) => new Date(t).toLocaleString("tr-TR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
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

  /** Oyundan menüye dönünce kasa, hareketler ve kupa sayısı tazelenir. */
  function menuye() {
    oyun = null;
    void yukle();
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
          { id: "altin" as const, ad: "Oyunlar", simge: "dice" as const },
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

    {#if sekme === "malikane" && o}
      <Malikanem bind:altin={o.altin} />
    {:else if sekme === "istatistik" && o}
      <Istatistik />
    {:else if sekme === "kupalar" && o}
      <Kupalar bind:altin={o.altin} bind:hazir={hazirKupa} />
    {:else if sekme === "yonetim" && sosyal.yonetici}
      <SalonYonetim />
    {:else}
    <OyunMenusu sec={(x) => (oyun = x)} />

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

  {#if oyun && o}
    {#key oyun}
      <OyunSahnesi ad={OYUN_ADI[oyun]} tema={oyun} kapat={menuye}>
        {#if oyun === "slot"}<SlotOyunu bind:altin={o.altin} bind:bahis />
        {:else if oyun === "yazitura"}<YaziTuraOyunu bind:altin={o.altin} bind:bahis />
        {:else if oyun === "blackjack"}<BlackjackOyunu bind:altin={o.altin} bind:bahis bind:el={o.el} />
        {:else if oyun === "poker"}<Poker bind:altin={o.altin} />
        {:else if oyun === "okey"}<Okey bind:altin={o.altin} git={(x) => (oyun = x)} />
        {:else if oyun === "rulet"}<Rulet bind:altin={o.altin} git={(x) => (oyun = x)} />
        {:else}<Emlak bind:altin={o.altin} git={(x) => (oyun = x)} />{/if}
      </OyunSahnesi>
    {/key}
  {/if}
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
    .alt { grid-template-columns: 1fr; }
  }
</style>
