<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Ayarlar → Hesap ve paylaşım: hesap (Discord ile giriş/çıkış) ve neyin paylaşılacağı.
  import Bilgi from "../components/Bilgi.svelte";
  import Icon from "../Icon.svelte";
  import Switch from "../components/Switch.svelte";
  import SunucuSurum from "../components/social/SunucuSurum.svelte";
  import SunucuAcilis from "../components/social/SunucuAcilis.svelte";
  import Raporlar from "../components/social/Raporlar.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import { discordlaGir } from "../community.svelte";
  import { nav } from "../player.svelte";
  import { cikis, digerlerindenCik, esitleSimdi, oyunHaberiDegistir, paylasimDegistir, profilGoster, sosyal } from "../social.svelte";
  import { profilAyar, profilAyarAc, profildenGetir } from "../profilAyar.svelte";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";

  let esitleniyor = $state(false);
  const hata = (e: unknown) => notify(String(e instanceof Error ? e.message : e), "info");

  let getiriliyor = $state(false);
  let sor = $state(false);
  async function getir() {
    getiriliyor = true;
    try {
      if (!(await profildenGetir())) notify("Bu bilgisayardaki ayarlar zaten profilindekiyle aynı", "check");
    } catch (e) {
      hata(e);
    } finally {
      getiriliyor = sor = false;
    }
  }

  let kapatiliyor = $state(false);
  async function digerleriniKapat() {
    kapatiliyor = true;
    try {
      const n = await digerlerindenCik();
      notify(n ? `Hesabın ${n} yerde daha açıktı, hepsi kapatıldı` : "Hesabın başka yerde açık değil", "shield");
    } catch (e) {
      hata(e);
    } finally {
      kapatiliyor = false;
    }
  }

  async function simdiEsitle() {
    esitleniyor = true;
    try {
      await esitleSimdi();
      notify("Profilin güncellendi", "check");
    } catch (e) {
      hata(e);
    } finally {
      esitleniyor = false;
    }
  }
</script>

<section class="panel">
  <h3 class="h2"><Icon name="users" />Hesap</h3>
  {#if sosyal.anahtar && sosyal.ben}
    <div class="hesap">
      <Avatar kisi={sosyal.ben} boy={52} />
      <div class="hesap-yazi"><b>{sosyal.ben.ad}</b><span class="sub small">Discord ile giriş yapıldı · {sosyal.bagli ? "sunucuya bağlı" : sosyal.ulasilamiyor ? "sunucuya ulaşılamıyor" : "bağlanıyor…"}</span></div>
      <button class="btn ghost sm" onclick={() => profilGoster(null)}>Profilimi gör</button>
      <button class="btn ghost sm" onclick={() => cikis()}>Çıkış yap</button>
    </div>
    <div class="line">
      <div>
        <b>{sosyal.acikYer > 1 ? `Hesabın son 3 günde ${sosyal.acikYer} yerde kullanıldı` : "Diğer cihazlar"}</b>
        <span class="sub small">Hesabını bu bilgisayar dışında her yerde kapatır.<Bilgi>Başka bir bilgisayarda açık unuttuysan
          buradan kapat; orada yeniden Discord ile giriş gerekir.</Bilgi></span>
      </div>
      <button class="btn ghost sm" disabled={kapatiliyor} onclick={digerleriniKapat}><Icon name="shield" size={15} />{kapatiliyor ? "Kapatılıyor…" : "Diğerlerinden çık"}</button>
    </div>
    <div class="line">
      <div style="flex: 1">
        <b>Ayarlarım profilimde dursun</b>
        <span class="sub small">{profilAyar.acik && profilAyar.son ? `${profilAyar.sayi} ayar profilinde · ${ago(profilAyar.son)}` : "Format atsan da Discord ile girince ayarların geri gelir."}<Bilgi>Menü düzenin,
          kısayolların, favori takımların, sesle yazma sözlüğün ve benzeri seçimlerin GMID sunucusunda, hesabında saklanır.
          Dosyaların, notların ve klasör yolların gönderilmez. Kapatınca sunucudaki kayıt silinir.</Bilgi></span>
      </div>
      {#if profilAyar.acik && profilAyar.sayi}
        {#if sor}
          <button class="btn sm" disabled={getiriliyor} onclick={getir}>Buradakileri değiştir</button>
          <button class="btn ghost sm" onclick={() => (sor = false)}>Vazgeç</button>
        {:else}
          <button class="btn ghost sm" onclick={() => (sor = true)} title="Profilindeki ayarları bu bilgisayara uygular"><Icon name="download" size={15} />Buraya getir</button>
        {/if}
      {/if}
      <Switch label="Ayarlarım profilimde dursun" checked={profilAyar.acik} onchange={(v) => profilAyarAc(v).catch(hata)} />
    </div>
  {:else}
    <div class="hesap">
      <span class="sub">GMID topluluğuna Discord hesabınla girersin; şifre yok.</span>
      <button class="btn" disabled={sosyal.giriliyor} onclick={() => void discordlaGir()}>
        <Icon name="discord" size={17} />{sosyal.giriliyor ? "Tarayıcıda onay bekleniyor…" : "Discord ile giriş yap"}
      </button>
      <button class="btn ghost sm" onclick={() => nav.go("social")}>Topluluk hakkında</button>
    </div>
  {/if}
</section>

{#if sosyal.anahtar && sosyal.yonetici}<SunucuAcilis /><SunucuSurum /><Raporlar />{/if}

<section class="panel">
  <h3 class="h2"><Icon name="shield" />Ne paylaşılsın?</h3>
  <p class="sub small">Kapalı olanlar sunucuya hiç gönderilmez; kapatınca profilinden de kalkar. Notların ve dosyaların hiçbir zaman paylaşılmaz.</p>
  <div class="line">
    <div><b>Oyun kütüphanem</b><span class="sub small">Oyunların ve ne kadar oynadığın (Kütüphane'de gizlediklerin hariç); profilde "En çok oynananlar" ve "Ortak oyunlar"</span></div>
    <Switch label="Oyun kütüphanem" checked={sosyal.paylas.oyunlar} onchange={(v) => paylasimDegistir({ oyunlar: v })} />
  </div>
  <div class="line">
    <div><b>Oyun puanlarım</b><span class="sub small">Puan, tek cümlelik yorum ve durum (oynuyor, bitirdi…); yeni puanlar akışa düşer</span></div>
    <Switch label="Oyun puanlarım" checked={sosyal.paylas.oyunPuan} onchange={(v) => paylasimDegistir({ oyunPuan: v })} />
  </div>
  <div class="line">
    <div><b>Film ve dizi puanlarım</b><span class="sub small">Film ve Dizi'deki puanların ve yorumların; profilde film ve dizi vitrini</span></div>
    <Switch label="Film ve dizi puanlarım" checked={sosyal.paylas.filmPuan} onchange={(v) => paylasimDegistir({ filmPuan: v })} />
  </div>
  <div class="line">
    <div><b>Şu an oynadığım oyun</b><span class="sub small">Arkadaş listesinde "CS2 oynuyor"; oyuna girince akışa düşer</span></div>
    <Switch label="Şu an oynadığım oyun" checked={sosyal.paylas.simdi} onchange={(v) => paylasimDegistir({ simdi: v })} />
  </div>
  <div class="row">
    <button class="btn ghost" disabled={esitleniyor || !sosyal.anahtar} onclick={simdiEsitle}><Icon name="refresh" size={16} />{esitleniyor ? "Güncelleniyor…" : "Profilimi şimdi güncelle"}</button>
    <span class="sub small">Puan verdiğinde ve oyun listesi değiştiğinde kendiliğinden güncellenir.</span>
  </div>
</section>

<section class="panel">
  <h3 class="h2"><Icon name="bell" />Bildirimler</h3>
  <div class="line">
    <div><b>Arkadaşım oyuna girince haber ver</b><span class="sub small">Sağ altta "Ali CS2 oynamaya başladı"</span></div>
    <Switch label="Arkadaşım oyuna girince haber ver" checked={sosyal.oyunHaberi} onchange={(v) => oyunHaberiDegistir(v)} />
  </div>
</section>

<style>
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .hesap { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .hesap-yazi { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 10px 0; border-top: 1px solid var(--line); }
  .line > div { display: flex; flex-direction: column; gap: 2px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .sm { padding: 6px 11px; font-size: 13px; }
</style>
