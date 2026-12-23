<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<!--
  Altın Salonu özür cezası: yönetici "özür dileyince kalksın" seçtiyse uzaklaştırılan kişide tüm uygulamayı
  kaplayan, kapatılamayan ekran. Mikrofonda (sesli komut dinleyicisi, tamamen bilgisayarda) "özür dilerim"
  sayılır; sunucu sayacı tutar, hedefe varınca yasak kalkar ve ekran kapanır. Yönetici yasağı kaldırırsa
  ekran sayacı beklemeden kapanır.
-->
<script lang="ts">
  import Bilgi from "../Bilgi.svelte";
  import { onDestroy } from "svelte";
  import Icon from "../../Icon.svelte";
  import { api } from "../../api";
  import { istek, sosyal } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  type Yasak = { sebep: string; bitis: number; ozur_hedef: number; ozur_sayi: number; zaman: number };
  type OzurCevap = { sayi: number; hedef: number; bitti: boolean; uyari: string | null };

  let yasak = $state<Yasak | null>(null);
  let durum = $state<string | null>(null);
  let vurgu = $state(false);
  /** Dinleyicinin sayacından sunucuya bildirilen kısım. */
  let bildirilen = 0;
  let dinliyor = false;
  let mesgul = false;
  let sonKontrol = 0;

  const acik = $derived(!!yasak && yasak.ozur_hedef > 0);
  const oran = $derived(yasak ? Math.min(1, yasak.ozur_sayi / Math.max(1, yasak.ozur_hedef)) : 0);
  const sure = $derived.by(() => {
    if (!yasak) return "";
    if (yasak.bitis === 0) return "Süresiz";
    const gun = Math.ceil((yasak.bitis - Date.now()) / 86_400_000);
    return `${gun} gün daha`;
  });

  async function kontrol() {
    sonKontrol = Date.now();
    if (!sosyal.anahtar) {
      bitir(false);
      return;
    }
    try {
      const v = await istek<{ yasak: Yasak | null }>("GET", "/api/salon/ozur");
      if (yasak && yasak.ozur_hedef > 0 && !v.yasak) {
        bitir(true);
        return;
      }
      yasak = v.yasak;
    } catch {
      // Sunucu eski ya da ulaşılamıyor: ekran açılmaz, bir dahaki kontrolde yeniden denenir.
    }
  }

  async function bitir(kalkti: boolean) {
    yasak = null;
    if (dinliyor) {
      dinliyor = false;
      await api.ozur.dinle(false).catch(() => {});
    }
    if (kalkti) notify("Uzaklaştırman kalktı, Altın Salonu'na dönebilirsin", "check");
  }

  async function adim() {
    if (!acik || mesgul) return;
    mesgul = true;
    try {
      if (!dinliyor) {
        await api.ozur.dinle(true);
        dinliyor = true;
        bildirilen = 0;
      }
      const s = await api.ozur.sayac();
      durum = s.durum;
      const yeni = s.sayi - bildirilen;
      if (yeni > 0) {
        bildirilen = s.sayi;
        const c = await istek<OzurCevap>("POST", "/api/salon/ozur", { adet: yeni });
        if (yasak && c.sayi > yasak.ozur_sayi) {
          vurgu = true;
          setTimeout(() => (vurgu = false), 350);
        }
        if (c.uyari) notify(c.uyari, "info");
        if (c.bitti) {
          await bitir(true);
          return;
        }
        if (yasak) yasak = { ...yasak, ozur_sayi: c.sayi, ozur_hedef: c.hedef };
      }
      // Yönetici kaldırdı mı: 8 sn'de bir sor.
      if (Date.now() - sonKontrol > 8_000) await kontrol();
    } catch {
      // Geçici hata: bir sonraki adımda yeniden.
    } finally {
      mesgul = false;
    }
  }

  // Giriş yapınca ve sonra 3 dakikada bir; açıkken saniyede bir sayaç.
  $effect(() => {
    void sosyal.anahtar;
    kontrol();
  });
  const yavas = setInterval(() => {
    if (!acik && Date.now() - sonKontrol > 180_000) kontrol();
  }, 30_000);
  const hizli = setInterval(adim, 1_000);
  const istendi = () => kontrol();
  window.addEventListener("gmid-ozur-kontrol", istendi);
  onDestroy(() => {
    clearInterval(yavas);
    clearInterval(hizli);
    window.removeEventListener("gmid-ozur-kontrol", istendi);
    if (dinliyor) api.ozur.dinle(false).catch(() => {});
  });

  /** Açıkken kısayollar (arama, Esc) arkadaki uygulamaya ulaşmasın. */
  function tus(e: KeyboardEvent) {
    if (!acik) return;
    e.stopPropagation();
    e.preventDefault();
  }
</script>

<svelte:window onkeydowncapture={tus} />

{#if acik && yasak}
  <div class="ceza" role="alertdialog" aria-modal="true" aria-labelledby="ceza-baslik">
    <div class="kart">
      <div class="rozet"><Icon name="shield" size={34} /></div>
      <h2 id="ceza-baslik">Altın Salonu'ndan uzaklaştırıldın</h2>
      <dl>
        <div><dt>Sebep</dt><dd>{yasak.sebep}</dd></div>
        <div><dt>Süre</dt><dd>{sure}</dd></div>
      </dl>

      <p class="gorev">
        Bu bir hafif ceza. Yasağın kalkması için mikrofona<br />
        <b>{yasak.ozur_hedef} kez “özür dilerim”</b> de.
      </p>

      <div class="sayac" class:vurgu>
        <span class="tnum"><b>{yasak.ozur_sayi}</b> / {yasak.ozur_hedef}</span>
      </div>
      <div class="cubuk" role="progressbar" aria-valuemin={0} aria-valuemax={yasak.ozur_hedef} aria-valuenow={yasak.ozur_sayi}>
        <i style:width="{oran * 100}%"></i>
      </div>

      <p class="mik"><Icon name="mic" size={15} /><span>{durum ?? "Mikrofon hazırlanıyor…"}</span></p>
      <p class="not">
        Her söyleyişte sayaç bir artar; acele etmek işe yaramaz, saniyede birden hızlı sayılmaz. Ses bilgisayarından
        çıkmaz.<Bilgi>Yönetici yasağı kaldırırsa bu ekran kendiliğinden kapanır.</Bilgi></p>
    </div>
  </div>
{/if}

<style>
  .ceza {
    position: fixed;
    inset: 0;
    z-index: 10000;
    display: grid;
    place-items: center;
    padding: 16px;
    background:
      radial-gradient(ellipse at center, rgba(224, 106, 106, 0.16), transparent 60%),
      rgba(8, 9, 11, 0.92);
    backdrop-filter: blur(10px) grayscale(0.6);
    animation: gir 0.4s ease-out;
  }
  .kart {
    width: min(520px, 100%);
    padding: 34px 32px 26px;
    border-radius: var(--r-lg);
    border: 1px solid rgba(224, 106, 106, 0.45);
    background: linear-gradient(180deg, var(--coal-2), var(--night-2));
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.4), 0 30px 80px rgba(0, 0, 0, 0.6), 0 0 60px rgba(224, 106, 106, 0.12);
    text-align: center;
  }
  .rozet {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    margin: 0 auto 14px;
    border-radius: 50%;
    color: var(--bad);
    background: rgba(224, 106, 106, 0.12);
    border: 1px solid rgba(224, 106, 106, 0.4);
  }
  h2 {
    margin: 0 0 16px;
    font: 700 21px/1.25 var(--f-display);
    color: var(--text);
  }
  dl {
    display: grid;
    gap: 8px;
    margin: 0 0 20px;
    padding: 12px 14px;
    border-radius: var(--r-md);
    background: rgba(0, 0, 0, 0.25);
    text-align: left;
  }
  dl div { display: flex; justify-content: space-between; align-items: baseline; gap: 14px; }
  dt { flex: none; color: var(--dim); font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; }
  dd { margin: 0; color: var(--text); text-align: right; overflow-wrap: anywhere; }
  .gorev { margin: 0 0 14px; color: var(--muted); line-height: 1.6; }
  .gorev b { color: var(--gold); }
  .sayac {
    font: 700 46px/1 var(--f-display);
    color: var(--dim);
    transition: transform 0.2s;
  }
  .sayac b { color: var(--text); }
  .sayac.vurgu { transform: scale(1.12); }
  .sayac.vurgu b { color: var(--gold-glow); }
  .cubuk {
    height: 8px;
    margin: 14px 0 16px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    overflow: hidden;
  }
  .cubuk i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--gold-dim), var(--gold));
    transition: width 0.3s ease-out;
  }
  .mik {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 12px;
    font-size: 13px;
    color: var(--neon);
  }
  .not { margin: 0; font-size: 12px; color: var(--dim); line-height: 1.5; }
  @keyframes gir { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) {
    .ceza { animation: none; }
    .sayac, .cubuk i { transition: none; }
  }
</style>
