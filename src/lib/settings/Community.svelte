<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kontrol Odası → Topluluk: hesap (Discord ile giriş/çıkış) ve neyin paylaşılacağı.
  import Icon from "../Icon.svelte";
  import Switch from "../components/Switch.svelte";
  import DisariAc from "../components/social/DisariAc.svelte";
  import Raporlar from "../components/social/Raporlar.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import { nav } from "../player.svelte";
  import { cikis, esitleSimdi, girisYap, oyunHaberiDegistir, paylasimDegistir, profilGoster, sosyal, davetCoz, gecici, sunucuDegistir, VARSAYILAN_SUNUCU } from "../social.svelte";
  import { notify } from "../toast.svelte";

  let esitleniyor = $state(false);
  let gelismis = $state(false);
  let davet = $state("");
  function davetAc() {
    const d = davetCoz(davet);
    if (!d) return notify("Bu bir GMID daveti değil. Discord'daki karttan Bağlan'a basınca gelen bağlantıyı yapıştır", "info");
    davet = "";
    sosyal.davet = d;
  }
  let adres = $state(sosyal.sunucu);
  function adresKaydet() {
    const h = sunucuDegistir(adres);
    if (h) notify(h, "info");
    else {
      adres = sosyal.sunucu;
      notify(`Sunucu: ${sosyal.sunucu} · yeniden giriş yap`, "check");
    }
  }
  const hata = (e: unknown) => notify(String(e instanceof Error ? e.message : e), "info");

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
  {:else}
    <div class="hesap">
      <span class="sub">GMID topluluğuna Discord hesabınla girersin; şifre yok.</span>
      <button class="btn" disabled={sosyal.giriliyor} onclick={() => girisYap().catch(hata)}>
        <Icon name="discord" size={17} />{sosyal.giriliyor ? "Tarayıcıda onay bekleniyor…" : "Discord ile giriş yap"}
      </button>
      <button class="btn ghost sm" onclick={() => nav.go("social")}>Topluluk hakkında</button>
    </div>
  {/if}
</section>

{#if sosyal.anahtar && sosyal.yonetici}<DisariAc /><Raporlar />{/if}

<section class="panel">
  <h3 class="h2"><Icon name="link" />Davetle bağlan</h3>
  <p class="sub small">Arkadaşının bilgisayarındaki GMID sunucusuna bağlan: Discord'daki <b>Malikâneye bağlan</b> kartında <b>Bağlan</b>'a bas, GMID Tool kendiliğinden açılır. Açılmazsa gelen bağlantıyı buraya yapıştır.</p>
  <form class="row" onsubmit={(e) => { e.preventDefault(); davetAc(); }}>
    <input class="adres" bind:value={davet} placeholder="https://….trycloudflare.com/baglan#k=…" aria-label="Davet bağlantısı" spellcheck="false" autocomplete="off" />
    <button class="btn sm" disabled={!davet.trim()}>Bağlan</button>
  </form>
  {#if gecici(sosyal.sunucu)}
    <p class="sub small uyari">{sosyal.ulasilamiyor ? "Arkadaşının sunucusuna ulaşılamıyor: kapalı olabilir ya da adresi değişti. Discord'daki karttan yeniden Bağlan'a bas." : `Arkadaşının sunucusundasın: ${sosyal.sunucu.replace("https://", "")}`}</p>
  {/if}
</section>

<section class="panel">
  <h3 class="h2"><Icon name="shield" />Ne paylaşılsın?</h3>
  <p class="sub small">Kapalı olanlar sunucuya hiç gönderilmez; kapatınca profilinden de kalkar. Notların, ayarların ve dosyaların hiçbir zaman paylaşılmaz.</p>
  <div class="line">
    <div><b>Oyun kütüphanem</b><span class="sub small">Oyunların ve ne kadar oynadığın (Kütüphanem'de gizlediklerin hariç); profilde "En çok oynananlar" ve "Ortak oyunlar"</span></div>
    <Switch label="Oyun kütüphanem" checked={sosyal.paylas.oyunlar} onchange={(v) => paylasimDegistir({ oyunlar: v })} />
  </div>
  <div class="line">
    <div><b>Oyun puanlarım</b><span class="sub small">Puan, tek cümlelik yorum ve durum (oynuyor, bitirdi…); yeni puanlar akışa düşer</span></div>
    <Switch label="Oyun puanlarım" checked={sosyal.paylas.oyunPuan} onchange={(v) => paylasimDegistir({ oyunPuan: v })} />
  </div>
  <div class="line">
    <div><b>Film ve dizi puanlarım</b><span class="sub small">Film & Dizi Arşivi'ndeki puanların ve yorumların; profilde film ve dizi vitrini</span></div>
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

<section class="panel">
  <button class="gel" onclick={() => (gelismis = !gelismis)}><Icon name="server" size={16} />Gelişmiş: sunucu adresi<Icon name={gelismis ? "up" : "chevr"} size={14} /></button>
  {#if gelismis}
    <p class="sub small">Yalnız Discord botunu kendi bilgisayarında denerken değiştir: <code>http://127.0.0.1:8780</code>. Boş bırakıp kaydedince asıl GMID sunucusuna döner. Değiştirince oturum kapanır, yeniden giriş yaparsın.</p>
    <div class="row">
      <input class="adres" bind:value={adres} placeholder={VARSAYILAN_SUNUCU} spellcheck="false" />
      <button class="btn sm" onclick={adresKaydet}>Kaydet</button>
    </div>
    {#if sosyal.sunucu !== VARSAYILAN_SUNUCU}<p class="sub small uyari">Şu an deneme sunucusuna bağlısın: {sosyal.sunucu}</p>{/if}
  {/if}
</section>

<style>
  .gel { display: flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--muted); padding: 0; font-size: 13.5px; font-weight: 600; }
  .adres { flex: 1; min-width: 0; background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; color: var(--text); font-family: inherit; }
  .uyari { color: var(--gold); }
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .hesap { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .hesap-yazi { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 10px 0; border-top: 1px solid var(--line); }
  .line > div { display: flex; flex-direction: column; gap: 2px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .sm { padding: 6px 11px; font-size: 13px; }
</style>
