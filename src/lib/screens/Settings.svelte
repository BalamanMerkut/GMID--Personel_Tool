<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import { onMount } from "svelte";
  import gmidLogo from "../../assets/gmid-logo.webp";
  import merkutLogo from "../../assets/merkut-studios.jpg";
  import { api, inTauri, type AppInfo } from "../api";
  import Hotkeys from "../components/Hotkeys.svelte";
  import DnsCard from "../components/DnsCard.svelte";
  import Audio from "./Audio.svelte";
  import Switch from "../components/Switch.svelte";
  import Bilgi from "../components/Bilgi.svelte";
  import Gelismis from "../components/Gelismis.svelte";
  import Sekmeler from "../components/Sekmeler.svelte";
  import ClipsSettings from "../settings/ClipsSettings.svelte";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import Appearance from "../settings/Appearance.svelte";
  import Data from "../settings/Data.svelte";
  import Dictation from "../settings/Dictation.svelte";
  import Usak from "../settings/Usak.svelte";
  import CommunitySettings from "../settings/Community.svelte";
  import Downloader from "../settings/Downloader.svelte";
  import Update from "../settings/Update.svelte";
  import Report from "../settings/Report.svelte";
  import { community, joinDiscord } from "../community.svelte";
  import ServersList from "../settings/ServersList.svelte";
  import SystemInfo from "../settings/SystemInfo.svelte";
  import PowerTimer from "../components/PowerTimer.svelte";
  import ReplayCard from "../components/ReplayCard.svelte";
  import { getJson, save, setJson, settings } from "../settings.svelte";
  import { notify } from "../toast.svelte";

  let {
    info,
    refreshInfo,
    onreplay,
    onnavigate,
    tab = $bindable("genel"),
  }: {
    info: AppInfo | null;
    refreshInfo: () => Promise<void>;
    onreplay: () => void;
    onnavigate: (id: string) => void;
    tab?: string;
  } = $props();

  interface Tab {
    id: string;
    label: string;
    /** Aramada eşleşecek sözcükler. */
    keys: string;
  }
  interface Baslik {
    label: string;
    alt: string;
    icon: IconName;
    bolum: Tab[];
  }
  /** Yedi başlık; her birinin bölümleri sayfanın üstünde sekme olur. Bölüm adresleri değişmez (`settings/<id>`). */
  const BASLIKLAR: Baslik[] = [
    { label: "Genel", alt: "Açılış, görünüm, bildirimler", icon: "gear", bolum: [
      { id: "genel", label: "Açılış", keys: "başlangıç windows açılış tepsi pencere kapat çıkış bilgisayarı kapat zamanla kapat yeniden başlat uyku uyut" },
      { id: "gorunum", label: "Görünüm", keys: "arka plan resim gif video renk bulanık karartma kalite animasyon açılış tema menü düzenle eski menü yılbaşı kar" },
      { id: "bildirimler", label: "Bildirimler", keys: "bildirim ses uyarı hatırlatıcı windows sayaç indirme bitti kart gösterge osd" },
    ] },
    { label: "Hesap ve paylaşım", alt: "Discord girişi, neyi kim görür", icon: "users", bolum: [
      { id: "topluluk", label: "Hesap", keys: "topluluk discord giriş hesap paylaşım profil arkadaş sosyal akış gizlilik çıkış davet sunucu" },
    ] },
    { label: "Ses ve mikrofon", alt: "Cihazlar, sesle yazma, uşak", icon: "mic", bolum: [
      { id: "ses", label: "Cihazlar", keys: "mikrofon kilit seviye kulaklık hoparlör cihaz varsayılan uygulama ses düzeyi karıştırıcı" },
      { id: "dikte", label: "Sesle yazma", keys: "sesle yazma dikte konuş konuşarak yaz mikrofon whisper wispr ctrl alt nvidia yapay zeka toparla" },
      { id: "usak", label: "Uşak ve komutlar", keys: "uşak edgar jarvis asistan sesli komut bilgisayarı kapat hesap makinesi çizim tahtası kendi komutum" },
    ] },
    { label: "Oyun ve klip", alt: "Oyun algılama, klip, sunucular", icon: "library", bolum: [
      { id: "oyunlar", label: "Oyun algılama", keys: "oyun kütüphane algılama oturum süre steam epic oynama takip klip kayıt nvidia xbox obs medal ekran görüntüsü" },
      { id: "klip", label: "Klip kaydı", keys: "klip kayıt kaydet son dakika replay medal shadowplay fps 144 kalite ses mikrofon discord ctrl alt k ekran sesli komut kaset getirdim hz otomatik" },
      { id: "sunucular", label: "Sunucular", keys: "sunucu topluluk liste adres github" },
    ] },
    { label: "İndirme ve internet", alt: "İndirici, eklenti, DNS", icon: "download", bolum: [
      { id: "indirici", label: "İndirici", keys: "video indirme yt-dlp ffmpeg deno araç güncelle eklenti chrome opera aynı anda klasör reklam engelleyici" },
      { id: "ag", label: "DNS ve hız", keys: "dns internet ağ cloudflare google adguard hız ölç sağlayıcı" },
    ] },
    { label: "Kısayollar", alt: "Her yerden çalışan tuşlar", icon: "keyboard", bolum: [
      { id: "kisayollar", label: "Kısayollar", keys: "kısayol tuş atama klavye ctrl alt hotkey mikrofon ses not pano indir" },
    ] },
    { label: "Bilgisayar ve yedek", alt: "Sistem, yedekler, güncelleme", icon: "monitor", bolum: [
      { id: "sistem", label: "Sistem", keys: "sistem özellik donanım işlemci cpu ekran kartı gpu ram bellek anakart disk ssd monitör fare klavye ses ağ windows sürücü" },
      { id: "veri", label: "Yedekler", keys: "veri klasör yedek yedekle günlük log sorun geri yükle format zip" },
      { id: "hakkinda", label: "Güncelleme ve hakkında", keys: "sürüm hakkında merkut gmid güncelle güncelleme yeni sürüm sorun bildir hata rapor discord" },
    ] },
  ];
  const TABS = BASLIKLAR.flatMap((b) => b.bolum);

  let search = $state("");
  const sade = (x: string) => x.toLocaleLowerCase("tr-TR");
  /** Aramada: içinde eşleşen bölümü olan başlıklar. */
  const shown = $derived.by(() => {
    const q = sade(search.trim());
    if (!q) return BASLIKLAR;
    return BASLIKLAR.map((b) => ({ ...b, bolum: b.bolum.filter((t) => sade(`${b.label} ${t.label} ${t.keys}`).includes(q)) })).filter((b) => b.bolum.length);
  });
  const current = $derived(BASLIKLAR.find((b) => b.bolum.some((t) => t.id === tab)) ?? BASLIKLAR[0]);

  function pick(id: string) {
    tab = id;
    try {
      history.replaceState(null, "", `#settings/${id}`);
    } catch {
      /* önemsiz */
    }
  }

  // Aramada tek bölüm kalırsa ona geç.
  $effect(() => {
    if (search.trim() && shown.length && !shown.some((b) => b.bolum.some((t) => t.id === tab)) && TABS.length) pick(shown[0].bolum[0].id);
  });

  // ---- Genel ----
  /** Kullanıcının gördüğü sürüm numarası (yan menüdekiyle aynı; her güncellemede artar). */
  let build = $state<number | null>(null);
  void api.update.status().then((s) => (build = s.current)).catch(() => {});
  let autostart = $state(false);
  let autostartReady = $state(false);
  onMount(async () => {
    try {
      autostart = await api.autostart.isEnabled();
      autostartReady = inTauri;
    } catch {
      autostartReady = false;
    }
  });

  async function toggleAutostart(on: boolean) {
    try {
      await api.autostart.set(on);
      autostart = on;
      notify(on ? "Windows açılınca tepside başlayacak" : "Windows açılışında başlamayacak", "power");
    } catch (e) {
      notify(`Ayarlanamadı: ${e}`, "info");
    }
  }

  // ---- Ses & Mikrofon / Bildirimler ----
  let lockLevel = $state(getJson<number>("audio.micLockLevel", 1));
  let osd = $state(getJson("ui.osd", true));
  let micSound = $state(getJson("audio.micSound", true));
  let reminderSound = $state(getJson("reminders.sound", true));
  let reminderToast = $state(getJson("reminders.toast", true));
  let reminderPopup = $state(getJson("reminders.popup", true));
  let reminderMusic = $state(getJson("reminders.music", true));
  let reminderVolume = $state(getJson("reminders.volume", 40));
  let reminderInGame = $state(getJson("reminders.inGame", true));
  let videosNotify = $state(getJson("videos.notify", true));
  let driversNotify = $state(getJson("drivers.notify", true));
  let gamesTrack = $state(getJson("games.track", true));
  let gamesAsk = $state(getJson("games.ask", true));

  let lockTimer: ReturnType<typeof setTimeout> | undefined;
  function setLockLevel(v: number) {
    lockLevel = v;
    clearTimeout(lockTimer);
    lockTimer = setTimeout(async () => {
      await setJson("audio.micLockLevel", v);
      // Kilit açıksa yeni seviyeyi hemen uygula.
      const s = await api.audio.state().catch(() => null);
      if (s?.lock != null) await api.audio.setLock(v).catch(() => {});
    }, 150);
  }

  function toggle<T>(key: string, v: T, set: (v: T) => void) {
    set(v);
    void setJson(key, v);
  }

  async function testAlert() {
    try {
      await api.reminders.save({ id: null, title: "Deneme uyarısı", note: "Bunu görüyorsan uyarılar çalışıyor 🎉", dueAt: Date.now(), repeat: "none" });
      notify("Birkaç saniye içinde sağ altta kart ve Windows bildirimi çıkmalı", "bell");
    } catch (e) {
      notify(String(e), "info");
    }
  }
</script>

<div class="cc">
  <nav class="tabs" aria-label="Ayar bölümleri">
    <label class="search">
      <Icon name="search" size={16} />
      <input type="search" placeholder="Ayarlarda ara…" bind:value={search} aria-label="Ayarlarda ara" />
    </label>
    {#each shown as b (b.label)}
      <button aria-current={current.label === b.label ? "page" : undefined} onclick={() => current.label !== b.label && pick(b.bolum[0].id)}>
        <Icon name={b.icon} size={20} /><span class="nt"><b>{b.label}</b><small>{b.alt}</small></span>
      </button>
    {:else}
      <p class="sub small none">"{search}" ile eşleşen ayar yok.</p>
    {/each}
  </nav>

  <div class="pane">
    <header class="phead">
      <h2><Icon name={current.icon} size={22} />{current.label}</h2>
      {#if current.bolum.length > 1}
        <Sekmeler sekmeler={current.bolum.map((t) => ({ id: t.id, ad: t.label }))} secili={tab} sec={pick} boy="kucuk" etiket="{current.label} bölümleri" />
      {/if}
    </header>

    {#if tab === "genel"}
      <section class="panel">
        <h3 class="h2"><Icon name="power" />Başlangıç ve pencere</h3>
        <div class="line">
          <div>
            <b>Windows açılınca başlat</b>
            <span class="sub small">Sessizce, pencere açmadan başlar.<Bilgi>Saatin yanındaki simgeye yerleşir. Hatırlatıcıların her zaman çalması için önerilir.</Bilgi></span>
          </div>
          <Switch label="Windows açılınca başlat" checked={autostart} disabled={!autostartReady} onchange={toggleAutostart} />
        </div>
        <div class="line">
          <div>
            <b>Kapatınca tepside çalışmaya devam et</b>
            <span class="sub small">Hatırlatıcılar ve indirmeler sürer.<Bilgi>Kapalıysa pencereyi kapatmak uygulamadan tamamen çıkar; hatırlatıcılar ve indirmeler durur.</Bilgi></span>
          </div>
          <Switch label="Kapatınca tepside çalış" checked={settings.closeToTray} onchange={(v) => save("closeToTray", v)} />
        </div>
        <div class="line">
          <div>
            <b>Pencereyi her yerden aç</b>
            <span class="sub small">Kısayolla (varsayılan <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>G</kbd>) ya da tepsideki simgeye tıklayarak.</span>
          </div>
          <button class="btn ghost" onclick={() => pick("kisayollar")}><Icon name="keyboard" />Kısayollar</button>
        </div>
      </section>
      <PowerTimer />
    {:else if tab === "gorunum"}
      <Appearance {onreplay} />
    {:else if tab === "kisayollar"}
      <section class="panel">
        <p class="sub">Oyunun içinde de çalışır. Değiştirmek için kaleme bas, sonra yeni tuşlara.<Bilgi>En az bir Ctrl, Alt ya da Shift gerekir (F tuşları hariç). GMID Tool saatin yanındayken de çalışır.</Bilgi></p>
        <Hotkeys />
        <p class="sub small">"Başka bir program kullanıyor" yazarsa farklı bir birleşim seç.</p>
      </section>
    {:else if tab === "ag"}
      <DnsCard />
    {:else if tab === "ses"}
      <div class="embed"><Audio {onnavigate} /></div>
      <section class="panel">
        <h3 class="h2"><Icon name="lock" />Mikrofon seviye kilidi</h3>
        <label class="field">
          <span class="label">Kilit seviyesi <b class="tnum">%{Math.round(lockLevel * 100)}</b></span>
          <input type="range" min="10" max="100" value={Math.round(lockLevel * 100)} oninput={(e) => setLockLevel(+e.currentTarget.value / 100)} />
        </label>
        <span class="sub small">Kilit açıkken programlar mikrofonunu kısamaz.<Bilgi>Kısan olursa hemen bu seviyeye geri çekilir. Kilidi yukarıdaki mikrofon kartından ya da kısayolla açıp kapatırsın.</Bilgi></span>
      </section>
    {:else if tab === "bildirimler"}
      <section class="panel">
        <h3 class="h2"><Icon name="monitor" />Bildirim kartları</h3>
        <div class="line">
          <div>
            <b>Sağ alttan kayan kısa bildirimler</b>
            <span class="sub small">"Mikrofon kapalı" gibi; birkaç saniyede gider.<Bilgi>Mikrofon, sesle yazma, favori takımın golü gibi haberler. Oyunun üstünde de görünür, oyundan çıkarmaz. Kapalıysa futbol haberleri Windows bildirimiyle gelir.</Bilgi></span>
          </div>
          <Switch label="Bildirim kartları" checked={osd} onchange={(v) => toggle("ui.osd", v, (x) => (osd = x))} />
        </div>
        <div class="line">
          <div>
            <b>Mikrofon açılıp kapanınca kısa ses</b>
            <span class="sub small">İki kısık nota.</span>
          </div>
          <Switch label="Mikrofon sesi" checked={micSound} onchange={(v) => toggle("audio.micSound", v, (x) => (micSound = x))} />
        </div>
      </section>
      <section class="panel">
        <h3 class="h2"><Icon name="bell" />Hatırlatıcılar ve sayaçlar</h3>
        <div class="line">
          <div>
            <b>Ekranın ortasında aç</b>
            <span class="sub small">Ertele ya da kapat. Kapalıysa sağ altta küçük kart çıkar.</span>
          </div>
          <Switch label="Açılır pencere" checked={reminderPopup} onchange={(v) => toggle("reminders.popup", v, (x) => (reminderPopup = x))} />
        </div>
        <div class="line">
          <div>
            <b>Oyundaysan oyun panelinde göster</b>
            <span class="sub small">Alt-tab yapmadan kapatırsın.<Bilgi>Oyun açıkken pencere yerine oyun içi panel açılır, uyarı en üstte durur. Panel kapanınca oyuna dönersin.</Bilgi></span>
          </div>
          <Switch label="Oyunda panel" checked={reminderInGame} onchange={(v) => toggle("reminders.inGame", v, (x) => (reminderInGame = x))} />
        </div>
        <div class="line">
          <div>
            <b>Sakin melodi</b>
            <span class="sub small">En geç 90 saniyede susar.</span>
          </div>
          <div class="vol">
            <input type="range" min="5" max="100" step="5" value={reminderVolume} disabled={!reminderMusic} aria-label="Melodi sesi"
              onchange={(e) => toggle("reminders.volume", Number(e.currentTarget.value), (x) => (reminderVolume = x))} />
            <button class="btn ghost sm" disabled={!reminderMusic} onclick={() => api.alarm.preview()}><Icon name="play" size={13} />Dinle</button>
            <Switch label="Melodi" checked={reminderMusic} onchange={(v) => toggle("reminders.music", v, (x) => (reminderMusic = x))} />
          </div>
        </div>
        <div class="line">
          <div>
            <b>Windows bildirimi gönder</b>
            <span class="sub small">Bildirim merkezinde de kalır.</span>
          </div>
          <Switch label="Windows bildirimi" checked={reminderToast} onchange={(v) => toggle("reminders.toast", v, (x) => (reminderToast = x))} />
        </div>
        <div class="line">
          <div>
            <b>Sağ alt kartta ses çal</b>
            <span class="sub small">Windows'un bildirim sesi.</span>
          </div>
          <Switch label="Uyarıda ses" checked={reminderSound} onchange={(v) => toggle("reminders.sound", v, (x) => (reminderSound = x))} />
        </div>
        <div class="line">
          <div>
            <b>Uyarıları dene</b>
            <span class="sub small">Birkaç saniyede çalar.</span>
          </div>
          <button class="btn ghost" onclick={testAlert}><Icon name="bell" />Uyarıyı dene</button>
        </div>
      </section>
      <section class="panel">
        <h3 class="h2"><Icon name="download" />İndirici</h3>
        <div class="line">
          <div>
            <b>İndirme bitince bildir</b>
            <span class="sub small">Windows bildirimiyle videonun adı.</span>
          </div>
          <Switch label="İndirme bildirimi" checked={videosNotify} onchange={(v) => toggle("videos.notify", v, (x) => (videosNotify = x))} />
        </div>
      </section>
      <section class="panel">
        <h3 class="h2"><Icon name="gpu" />Ekran kartı sürücüsü</h3>
        <div class="line">
          <div>
            <b>Yeni NVIDIA sürücüsü çıkınca bildir</b>
            <span class="sub small">Her yeni sürüm için bir kez.<Bilgi>Günde iki kez NVIDIA'nın sitesine bakılır. İndirme sayfası: Bilgisayar ve yedek → Sistem.</Bilgi></span>
          </div>
          <Switch label="Sürücü bildirimi" checked={driversNotify} onchange={(v) => toggle("drivers.notify", v, (x) => (driversNotify = x))} />
        </div>
      </section>
      <p class="sub small">Bildirim gelmiyor mu?<Bilgi>Windows Ayarları → Sistem → Bildirimler'de GMID Tool açık, "Rahatsız etmeyin" kapalı olmalı.</Bilgi></p>
    {:else if tab === "dikte"}
      <Dictation />
    {:else if tab === "usak"}
      <Usak />
    {:else if tab === "indirici"}
      <Downloader {onnavigate} />
    {:else if tab === "klip"}
      <ReplayCard onshortcuts={() => pick("kisayollar")} />
    {:else if tab === "oyunlar"}
      <section class="panel">
        <h3 class="h2"><Icon name="library" />Oyun algılama</h3>
        <div class="line">
          <div>
            <b>Oynadığım oyunları algıla</b>
            <span class="sub small">Ne kadar oynadığın Oturumlar'a yazılır.<Bilgi>Oyun açılınca oturum başlar, kapanınca biter. Yalnız çalışan programların listesine bakılır; oyuna dokunulmaz.</Bilgi></span>
          </div>
          <Switch label="Oyun algılama" checked={gamesTrack} onchange={(v) => toggle("games.track", v, (x) => (gamesTrack = x))} />
        </div>
        <div class="line">
          <div>
            <b>Açtığın yeni oyunları kendiliğinden ekle</b>
            <span class="sub small">Yanlış ekleneni kaldırırsan bir daha eklenmez.<Bilgi>Bilinen bir oyun açılınca ya da bir program bir dakikadan uzun tam ekran çalışınca kütüphaneye eklenir, süresi hemen işler.</Bilgi></span>
          </div>
          <Switch label="Açtığın yeni oyunları kendiliğinden ekle" checked={gamesAsk} onchange={(v) => toggle("games.ask", v, (x) => (gamesAsk = x))} />
        </div>
      </section>
      <ClipsSettings />
    {:else if tab === "topluluk"}
      <CommunitySettings />
    {:else if tab === "sunucular"}
      <Gelismis alt="Sunucu listesinin adresi"><ServersList /></Gelismis>
    {:else if tab === "veri"}
      <Data {info} {refreshInfo} />
    {:else if tab === "sistem"}
      <SystemInfo />
    {:else if tab === "hakkinda"}
      <section class="panel about">
        <img class="gmid" src={gmidLogo} alt="GMID" />
        <div class="abouttext">
          <b>GMID Tool <span class="tnum">{build ? `Sürüm ${build}` : (info?.version ?? "")}</span></b>
          <span class="sub">Game Mansion In Discord'un alet çantası. Oyunların, film ve dizilerin, notların, kliplerin ve indirdiğin videolar tek bir pencerede.</span>
          <span class="sub small">© 2025-2026 Merkut Studios · Tüm hakları saklıdır.</span>
          {#if community.discord}
            <button class="btn ghost sm join" onclick={joinDiscord}><Icon name="discord" size={15} />GMID Discord'a katıl · {community.discord.replace("https://", "")}</button>
          {/if}
        </div>
        <img class="merkut" src={merkutLogo} alt="Merkut Studios" />
      </section>
      <Update />
      <Report />
    {/if}
  </div>
</div>

<style>
  /* Ayarlar → Ses ve mikrofon burada gömülü: dar alanda kartlar alt alta/ikişer dizilir, taşmaz. */
  .embed { min-width: 0; }
  .embed :global(.audio) { grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); max-width: none; }
  .vol { display: flex; align-items: center; gap: 10px; }
  .vol input { width: 120px; }
  .cc { display: grid; grid-template-columns: 250px minmax(0, 1fr); gap: 20px; max-width: 1300px; margin: 0 auto; align-items: start; }
  .tabs { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; }
  .search { display: flex; align-items: center; gap: 8px; padding: 7px 10px; margin-bottom: 8px; border-radius: 10px; background: var(--coal-2); border: 1px solid var(--line); color: var(--dim); }
  .search:focus-within { border-color: var(--gold-dim); }
  .search input { flex: 1; min-width: 0; border: 0; background: transparent; outline: none; }
  .nt { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .nt b { font-weight: 600; font-size: 14.5px; }
  .nt small { font-size: 12.5px; color: var(--dim); }
  .tabs button { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border: 0; border-radius: 10px; background: transparent; color: var(--muted); text-align: left; font-weight: 500; }
  .tabs button:hover { background: rgba(255, 255, 255, 0.04); color: var(--text); }
  .tabs button[aria-current="page"] { background: linear-gradient(90deg, rgba(227, 194, 112, 0.16), rgba(227, 194, 112, 0.03)); color: var(--gold-glow); }
  .none { padding: 8px 12px; margin: 0; }
  .pane { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .phead { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .phead h2 { display: flex; align-items: center; gap: 10px; margin: 0; font-family: var(--f-display); font-size: 20px; color: var(--gold); }
  .panel { display: flex; flex-direction: column; gap: 14px; }
  .panel p { margin: 0; }
  .field { display: flex; flex-direction: column; gap: 8px; }
  .field input { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 10px; padding: 9px 12px; max-width: 360px; }
  .label { font-size: 12px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: var(--dim); }
  .label b { color: var(--gold); margin-left: 6px; }
  .line { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .line > div:first-child { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1 1 260px; }
  kbd { font-family: var(--f-body); font-size: 12px; font-weight: 600; padding: 1px 6px; border-radius: 5px; background: var(--coal); border: 1px solid var(--line-2); color: var(--text); }
  .join { align-self: flex-start; margin-top: 6px; }
  .about { flex-direction: row; align-items: center; gap: 18px; }
  .gmid { width: 64px; height: 64px; border-radius: 50%; box-shadow: 0 0 20px rgba(227, 194, 112, 0.2); flex: none; }
  .abouttext { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 0; }
  .abouttext b { font-family: var(--f-display); font-size: 17px; }
  .merkut { width: 64px; height: auto; border-radius: 8px; flex: none; }
  @media (max-width: 900px) {
    .cc { grid-template-columns: minmax(0, 1fr); }
    .tabs { position: static; display: grid; grid-template-columns: repeat(auto-fill, minmax(215px, 1fr)); gap: 4px; }
    .search { grid-column: 1 / -1; }
  }
</style>
