<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Arkadaşının sunucusuna davet: adres gösterilir, onaylanınca bağlanır.
  import { pencere } from "../../pencere";
  import Bilgi from "../Bilgi.svelte";
  import { onMount } from "svelte";
  import { nav } from "../../player.svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "./Avatar.svelte";
  import { davetKimin, davetleBaglan, gecici, sosyal, type Davet, type Kisi } from "../../social.svelte";

  let { davet }: { davet: Davet } = $props();
  let baglaniyor = $state(false);
  let hata = $state("");
  let onay: HTMLButtonElement | undefined = $state();
  /** Bağlantı kimin hesabını açıyor: başkasınınki açılırsa onun adına girilir. */
  let kimin = $state<Kisi | null>(null);
  onMount(() => {
    onay?.focus();
    void davetKimin(davet).then((k) => (kimin = k));
  });

  /** Sunucunun sahibi kendi paylaştığı bağlantıyı açtı: bağlanırsa boşuna oturumu kapanırdı. */
  const evde = $derived(!!sosyal.anahtar && sosyal.bagli && !gecici(sosyal.sunucu) && gecici(davet.adres));

  const kapat = () => {
    if (!baglaniyor) sosyal.davet = null;
  };

  async function baglan() {
    baglaniyor = true;
    // Pencere kapanınca `davet` boşalır; masa önceden alınır.
    const { masa } = davet;
    hata = "";
    try {
      await davetleBaglan(davet);
      sosyal.davet = null;
      if (masa) nav.go(`salon:${masa}`);
    } catch (e) {
      hata = String(e instanceof Error ? e.message : e);
    } finally {
      baglaniyor = false;
    }
  }
</script>

<div class="perde" use:pencere={kapat}>
  <div class="kart" role="dialog" aria-modal="true" aria-labelledby="davet-baslik">
    <span class="muhur"><Icon name="link" size={26} /></span>
    <h3 id="davet-baslik">{davet.masa ? "Masaya davet" : "Malikâneye davet"}</h3>
    <p>{gecici(davet.adres) ? "Arkadaşının bilgisayarındaki GMID sunucusuna" : "Bu GMID sunucusuna"} bağlanılsın mı?</p>
    <code>{davet.adres.replace("https://", "")}</code>
    <p class="sub small">Sohbet, akış, dinleme odaları ve Altın Salonu bu sunucudan yürür. Profilinde paylaşmayı seçtiklerin ona gider. Tanımadığın birinin davetine bağlanma.<Bilgi>Neyin gideceğini Ayarlar → Hesap ve paylaşım'dan seçersin: oyunların, puanların.</Bilgi></p>
    {#if kimin}
      <div class="kimin">
        <Avatar kisi={kimin} boy={38} nokta={false} />
        <span><b>{kimin.ad}</b> olarak gireceksin.<small>Bu sen değilsen bağlanma: Discord'daki karttan <b>Bağlan</b>'a kendin bas.</small></span>
      </div>
    {:else if !davet.kod}
      <p class="sub small">{#if evde}Şu an bu bilgisayardaki sunucudasın; bağlantı kendi sunucununsa bağlanmana gerek yok.{:else}Tarayıcı açılır, kendi Discord hesabınla girersin.{/if}</p>
    {/if}
    {#if hata}<p class="hata" role="alert">{hata}</p>{/if}
    <div class="dugmeler">
      <button class="btn ghost" onclick={kapat} disabled={baglaniyor}>Vazgeç</button>
      <button class="btn" bind:this={onay} onclick={baglan} disabled={baglaniyor}>{baglaniyor ? "Bağlanıyor…" : "Bağlan"}</button>
    </div>
  </div>
</div>

<style>
  .perde { position: fixed; inset: 0; z-index: 400; display: grid; place-items: center; padding: 20px; background: rgba(8, 9, 12, 0.72); animation: belir 0.18s ease-out; }
  .kart { width: min(440px, 100%); display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; padding: 30px 28px 24px; border-radius: 22px;
    border: 1px solid rgba(227, 194, 112, 0.35); background: radial-gradient(ellipse at 50% 0%, rgba(227, 168, 74, 0.16), transparent 60%), linear-gradient(180deg, #1c2333, #15181e 70%); box-shadow: 0 30px 70px rgba(0, 0, 0, 0.55); }
  .muhur { width: 58px; height: 58px; border-radius: 50%; display: grid; place-items: center; color: #1b1608; background: radial-gradient(circle at 35% 30%, #fbe7a8, #e3c270 60%, #b8892a); box-shadow: 0 0 22px rgba(227, 194, 112, 0.4); }
  h3 { margin: 4px 0 0; font-family: var(--f-display); font-size: 21px; }
  p { margin: 0; line-height: 1.5; }
  code { max-width: 100%; overflow-wrap: anywhere; padding: 8px 14px; border-radius: 10px; border: 1px solid var(--line); background: rgba(0, 0, 0, 0.28); color: var(--gold); font-size: 13.5px; }
  .kimin { width: 100%; display: flex; align-items: center; gap: 12px; text-align: left; padding: 10px 14px; border-radius: 14px; border: 1px solid rgba(227, 194, 112, 0.3); background: rgba(227, 194, 112, 0.07); }
  .kimin small { display: block; margin-top: 2px; color: var(--muted); font-size: 12.5px; line-height: 1.4; }
  .hata { color: #ff9a8c; font-size: 13.5px; }
  .dugmeler { display: flex; gap: 10px; margin-top: 6px; }
  @keyframes belir { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .perde { animation: none; } }
</style>
