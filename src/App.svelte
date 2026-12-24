<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, type AppInfo } from "./lib/api";
  import Background from "./lib/components/Background.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import AgendaTabs from "./lib/components/AgendaTabs.svelte";
  import SayfaSekmeleri from "./lib/components/SayfaSekmeleri.svelte";
  import Sekmeler from "./lib/components/Sekmeler.svelte";
  import YenilikKarti from "./lib/components/YenilikKarti.svelte";
  import KurtarmaKarti from "./lib/components/KurtarmaKarti.svelte";
  import Yenilikler from "./lib/screens/Yenilikler.svelte";
  import Dosya from "./lib/screens/Dosya.svelte";
  import Splash from "./lib/components/Splash.svelte";
  import Toast from "./lib/components/Toast.svelte";
  import { findScreen, groupOf, NAV_ORDER, roomOf, SCREENS, tabOf } from "./lib/nav";
  import { menu, menuYukle } from "./lib/menu.svelte";
  import { requestFocus } from "./lib/focus.svelte";
  import { yenilikYukle } from "./lib/yenilik.svelte";
  import { yilbasiYukle } from "./lib/yilbasi.svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { isMini, side } from "./lib/sidebar.svelte";
  import Soundpad from "./lib/screens/Soundpad.svelte";
  import Voice from "./lib/screens/Voice.svelte";
  import Follow from "./lib/screens/Follow.svelte";
  import Lecture from "./lib/screens/Lecture.svelte";
  import Home from "./lib/screens/Home.svelte";
  import Placeholder from "./lib/screens/Placeholder.svelte";
  import Reminders from "./lib/screens/Reminders.svelte";
  import Servers from "./lib/screens/Servers.svelte";
  import Videos from "./lib/screens/Videos.svelte";
  import Media from "./lib/screens/Media.svelte";
  import Library from "./lib/screens/Library.svelte";
  import Sessions from "./lib/screens/Sessions.svelte";
  import Archive from "./lib/screens/Archive.svelte";
  import Clips from "./lib/screens/Clips.svelte";
  import GameMode from "./lib/screens/GameMode.svelte";
  import Films from "./lib/screens/Films.svelte";
  import Football from "./lib/screens/Football.svelte";
  import Community from "./lib/screens/Community.svelte";
  import Feed from "./lib/screens/Feed.svelte";
  import Profile from "./lib/screens/Profile.svelte";
  import DavetOnay from "./lib/components/social/DavetOnay.svelte";
  import { davetAc, sosyal } from "./lib/social.svelte";
  import { notify } from "./lib/toast.svelte";
  import FriendsDock from "./lib/components/social/FriendsDock.svelte";
  import BirlikteCubuk from "./lib/components/social/BirlikteCubuk.svelte";
  import OdaPanel from "./lib/components/social/OdaPanel.svelte";
  import Fun from "./lib/screens/Fun.svelte";
  import Salon from "./lib/screens/Salon.svelte";
  import OzurCezasi from "./lib/components/salon/OzurCezasi.svelte";
  import Draw from "./lib/screens/Draw.svelte";
  import Ping from "./lib/screens/Ping.svelte";
  import Convert from "./lib/screens/Convert.svelte";
  import Belge from "./lib/screens/Belge.svelte";
  import Ses from "./lib/screens/Ses.svelte";
  import Photo from "./lib/screens/Photo.svelte";
  import Install from "./lib/screens/Install.svelte";
  import Uninstall from "./lib/screens/Uninstall.svelte";
  import Deals from "./lib/screens/Deals.svelte";
  import WrappedScreen from "./lib/screens/Wrapped.svelte";
  import SearchPalette from "./lib/components/SearchPalette.svelte";
  import SagMenu from "./lib/components/SagMenu.svelte";
  import Zil from "./lib/components/Zil.svelte";
  import BirlikteSec from "./lib/components/social/BirlikteSec.svelte";
  import { sec, secAc } from "./lib/sec.svelte";
  import Welcome from "./lib/components/Welcome.svelte";
  import DictationToggle from "./lib/components/DictationToggle.svelte";
  import { maybeShowWelcome, welcome } from "./lib/welcome.svelte";
  import Player from "./lib/components/Player.svelte";
  import { nav, player, stopPlayer } from "./lib/player.svelte";
  import { activeSummary, downloads, startDownloadsSync } from "./lib/downloads.svelte";
  import Icon from "./lib/Icon.svelte";
  import Settings from "./lib/screens/Settings.svelte";
  import Timer from "./lib/screens/Timer.svelte";
  import { effectiveQuality, getJson, loadSettings, settings } from "./lib/settings.svelte";

  let route = $state("home");
  let ready = $state(false);
  let kurtarma = $state<{ yedek: string | null } | null>(null);
  let showSplash = $state(false);
  /** Uygulama görünür mü (açılış animasyonu karardıysa). */
  let revealed = $state(false);
  /** Pencere görünür ve odakta mı; değilse hareketli şeyler durur. */
  let active = $state(true);
  let info: AppInfo | null = $state(null);
  let main: HTMLElement | undefined = $state();

  // Çalan kayıt silinirse oynatıcı kapanır.
  $effect(() => {
    const id = player.item?.id;
    if (id && downloads.loaded && !downloads.list.some((d) => d.id === id)) stopPlayer();
  });

  const quality = $derived(effectiveQuality(settings.quality));
  const screen = $derived(findScreen(route) ?? SCREENS[0]);
  /** Ekranın yan menüdeki girişi; birkaç bölümlüyse sekmeleri sayfanın üstünde durur (eski menüde yan menüde). */
  const group = $derived(groupOf(route, menu.eski));
  const ajanda = $derived(group?.id === "agenda");
  let ustGenis = $state(1200);
  const parcalar = $derived(menu.eski ? [] : (tabOf(route, group)?.parts ?? []));
  const baslik = $derived(!menu.eski && group ? group.label : screen.label);
  /** Son gidilen yerler (aramada en üstte). */
  let son = $state<string[]>([]);
  /** Sayfa geçişinin yönü: menüde aşağıdaki ekrana geçince içerik alttan, yukarıdakine geçince üstten gelir. */
  let dir = $state(1);
  // Yan menü daralınca oynatıcı gibi her şey yeni genişliğe uyar.
  $effect(() => {
    document.documentElement.style.setProperty("--side-w", isMini() ? "72px" : "250px");
  });
  const dl = $derived(activeSummary());

  /** Ayarlar ekranında açık bölüm ("settings/kisayollar" gibi adreslerle de seçilir). */
  let settingsTab = $state("genel");
  let searchOpen = $state(false);

  // Her yerden Ctrl+K: genel arama.
  function globalKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      searchOpen = !searchOpen;
    }
  }

  nav.go = (r) => navigate(r);

  function navigate(target: string) {
    // Davet bağlantısı (gmid://…): ekran değişmez, onay penceresi açılır.
    if (target.startsWith("gmid://")) {
      if (!davetAc(target)) notify("Bu davet bağlantısı geçersiz", "info");
      return;
    }
    // Ses & Mikrofon Ayarlar'a taşındı; eski bağlantılar oraya gider.
    if (target === "audio") target = "settings/ses";
    if (target === "ara") {
      searchOpen = true;
      return;
    }
    if (target === "sec-oyun" || target === "sec-film") return secAc(target === "sec-film" ? "film" : "oyun");
    if (target === "tanitim") {
      welcome.open = true;
      return;
    }
    // "salon:rulet", "photo:sticker": ekranın içindeki yer.
    const [ekran, ic] = target.split(":");
    if (ic) requestFocus(ekran, ic);
    const [id, sub] = ekran.split("/");
    const next = findScreen(id) ? id : "home";
    dir = NAV_ORDER.indexOf(next) >= NAV_ORDER.indexOf(route) ? 1 : -1;
    route = next;
    if (next !== "home") son = [next, ...son.filter((x) => x !== next)].slice(0, 5);
    // Açık oynatıcı menüden başka ekrana geçince küçülür (çalmaya devam eder).
    if (player.item && player.open) player.open = false;
    if (route === "settings" && sub) settingsTab = sub;
    try {
      history.replaceState(null, "", `#${route === "settings" ? `settings/${settingsTab}` : route}`);
    } catch {
      /* önemsiz */
    }
    main?.scrollTo(0, 0);
  }

  async function refreshInfo() {
    try {
      info = await api.appInfo();
    } catch (e) {
      console.error(e);
    }
  }

  function replaySplash() {
    revealed = false;
    showSplash = true;
  }

  onMount(() => {
    const fromHash = location.hash.slice(1);
    if (findScreen(fromHash.split("/")[0])) navigate(fromHash);

    let unlisten = () => {};
    (async () => {
      try {
        await loadSettings();
      } catch (e) {
        console.error("Ayarlar okunamadı", e);
      }
      kurtarma = getJson("veri.kurtarma", null);
      menuYukle();
      yilbasiYukle();
      yenilikYukle(!getJson("ui.welcomed", false));
      const splash = await api.takeSplash().catch(() => false);
      showSplash = splash && settings.splash;
      revealed = !showSplash;
      ready = true;
      maybeShowWelcome();

      const pending = await api.takePendingRoute().catch(() => null);
      if (pending) navigate(pending);
      unlisten = await api.onNavigate((r) => {
        navigate(r);
        void api.takePendingRoute();
      });
      void refreshInfo();
    })();
    const stopDownloads = startDownloadsSync();
    // Dar pencerede menü kendiliğinden daralır.
    const narrow = window.matchMedia("(max-width: 1100px)");
    const onNarrow = () => (side.narrow = narrow.matches);
    onNarrow();
    narrow.addEventListener("change", onNarrow);

    const update = () => (active = document.visibilityState === "visible" && document.hasFocus());
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    document.addEventListener("visibilitychange", update);
    return () => {
      stopDownloads();
      unlisten();
      narrow.removeEventListener("change", onNarrow);
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      document.removeEventListener("visibilitychange", update);
    };
  });
</script>

<svelte:window onkeydown={globalKey} />

{#if ready}
  <Background active={active && revealed} {quality} />

  <div class="app" class:pre={!revealed} class:withmini={player.item && !player.open} data-quality={quality}>
    <Sidebar current={route} version={info?.version ?? ""} onnavigate={navigate} />
    <div class="content">
      <header class="ust">
        <div class="topbar" class:dar={ajanda && ustGenis < 1000} class:cokdar={ajanda && ustGenis < 800} bind:clientWidth={ustGenis}>
        <div class="titles">
          {#if menu.eski}<span class="crumb">{group && group.tabs.length > 1 ? group.label : (roomOf(route) ?? "GMID Tool")}</span>{/if}
          <h1>{baslik}</h1>
        </div>
        {#if ajanda && group}<AgendaTabs tabs={group.tabs} current={route} onnavigate={navigate} />{/if}
        <button class="find" onclick={() => (searchOpen = true)} title="Her şeyde ara (Ctrl+K)">
          <Icon name="search" size={15} /><span>Ara</span><kbd>Ctrl K</kbd>
        </button>
        <DictationToggle onnavigate={navigate} />
        {#if dl.count}
          <button class="dlind" onclick={() => navigate("videos")} title="İndirici · {dl.count} indiriliyor · %{dl.percent}">
            <Icon name="download" size={17} />
            <span class="tnum"><span class="uz">{dl.count} indiriliyor ·{" "}</span>%{dl.percent}</span>
            <span class="ibar"><i style:width="{dl.percent}%"></i></span>
          </button>
        {/if}
        <Zil onnavigate={navigate} />
        </div>
        {#if group && !menu.eski && group.id !== "agenda"}<SayfaSekmeleri {group} current={route} onnavigate={navigate} />{/if}
      </header>
      <main bind:this={main}>
        {#key route}
        {#if parcalar.length > 1}
          <div class="parca"><Sekmeler sekmeler={parcalar.map((p) => ({ id: p.id, ad: p.label, simge: p.icon }))} secili={route} sec={navigate} boy="kucuk" etiket="Bölümler" /></div>
        {/if}
        <div class="pg" in:fly={{ y: 14 * dir, duration: 260, easing: cubicOut }}>
        {#if route === "home"}
          <Home {info} onnavigate={navigate} />
        {:else if route === "settings"}
          <Settings {info} {refreshInfo} onreplay={replaySplash} onnavigate={navigate} bind:tab={settingsTab} />
        {:else if route === "yenilikler"}
          <Yenilikler onnavigate={navigate} />
        {:else if route === "dosya"}
          <Dosya onnavigate={navigate} />
        {:else if route === "soundpad"}
          <Soundpad onnavigate={navigate} />
        {:else if route === "follow"}
          <Follow />
        {:else if route === "voice"}
          <Voice onnavigate={navigate} />
        {:else if route === "lecture"}
          <Lecture onnavigate={navigate} />
        {:else if route === "reminders"}
          <Reminders />
        {:else if route === "videos"}
          <Videos onnavigate={navigate} />
        {:else if route === "media" || route === "mvideos"}
          <Media section={route === "mvideos" ? "video" : "music"} onnavigate={navigate} />
        {:else if route === "library"}
          <Library onnavigate={navigate} />
        {:else if route === "films"}
          <Films />
        {:else if route === "football"}
          <Football />
        {:else if route === "social"}
          <Community />
        {:else if route === "feed"}
          <Feed />
        {:else if route === "profile"}
          <Profile />
        {:else if route === "fun"}
          <Fun />
        {:else if route === "salon"}
          <Salon />
        {:else if route === "draw"}
          <Draw />
        {:else if route === "photo"}
          <Photo />
        {:else if route === "belge"}
          <Belge />
        {:else if route === "ses"}
          <Ses />
        {:else if route === "convert"}
          <Convert />
        {:else if route === "ping"}
          <Ping />
        {:else if route === "wrapped"}
          <WrappedScreen />
        {:else if route === "deals"}
          <Deals onnavigate={navigate} />
        {:else if route === "install"}
          <Install />
        {:else if route === "uninstall"}
          <Uninstall />
        {:else if route === "gamemode"}
          <GameMode />
        {:else if route === "clips"}
          <Clips onnavigate={navigate} />
        {:else if route === "archive"}
          <Archive />
        {:else if route === "sessions"}
          <Sessions onnavigate={navigate} />
        {:else if route === "servers"}
          <Servers />
        {:else if route === "timer"}
          <Timer />
        {:else if route === "notes"}
          <!-- Not editörü büyük olduğu için sadece Notlar açılınca yüklenir. -->
          {#await import("./lib/screens/Notes.svelte") then m}
            <m.default onnavigate={navigate} />
          {/await}
        {:else}
          <Placeholder {screen} onnavigate={navigate} />
        {/if}
        </div>
        {/key}
      </main>
    </div>
  </div>

  <SearchPalette bind:open={searchOpen} onnavigate={navigate} {son} />

  <!-- Steam'deki gibi: arkadaş listesi ve sohbet her ekranda sağ altta. -->
  <FriendsDock />
  {#if sosyal.davet && revealed}<DavetOnay davet={sosyal.davet} />{/if}
  <!-- Birlikte dinleme: kiminle dinlediğin / yayındaysan kaç kişinin dinlediği. -->
  <BirlikteCubuk />
  <OdaPanel />
  {#if sec.kur || sec.id}<BirlikteSec />{/if}

  {#if player.item}
    <!-- Ekran değişse de çalmaya devam eder; küçültülünce altta çalma çubuğu. -->
    <Player
      item={player.item}
      queue={player.queue}
      mini={!player.open}
      onclose={() => (player.open = false)}
      onexpand={() => (player.open = true)}
      onstop={stopPlayer}
      onpick={(d) => (player.item = d)}
    />
  {/if}

  <SagMenu />
{#if welcome.open && !showSplash && !sosyal.davet}
    <Welcome onnavigate={navigate} />
  {/if}

  {#if revealed && kurtarma}<KurtarmaKarti yedek={kurtarma.yedek} onkapat={() => (kurtarma = null)} />
  {:else if revealed && route === "home" && !welcome.open && !sosyal.davet}<YenilikKarti onnavigate={navigate} />{/if}

  {#if showSplash}
    <Splash onleave={() => (revealed = true)} ondone={() => (showSplash = false)} />
  {/if}
  <!-- Altın Salonu özür cezası: yasaklıysa her şeyin üstünde, kapatılamaz. -->
  <OzurCezasi />
  <Toast />
{/if}

<style>
  .app {
    position: relative;
    z-index: 1;
    height: 100%;
    display: grid;
    grid-template-columns: var(--side-w) minmax(0, 1fr);
    transition: opacity 0.6s ease, transform 0.6s ease, grid-template-columns 0.3s cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .app.pre { opacity: 0; transform: scale(0.99); }
  .app.withmini main { padding-bottom: calc(var(--mini-h, 140px) + 24px); scroll-padding-bottom: var(--mini-h, 140px); }
  .content { display: grid; grid-template-rows: auto minmax(0, 1fr); min-width: 0; min-height: 0; }
  .ust { border-bottom: 1px solid var(--line); background: rgba(18, 20, 23, 0.55); min-width: 0; }
  .topbar { display: flex; justify-content: space-between; align-items: center; gap: 16px; padding: 14px 28px; }
  .topbar:not(:last-child) { padding-bottom: 6px; }
  .parca { display: flex; justify-content: center; margin-bottom: 18px; }
  .titles { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: none; }
  .find {
    display: inline-flex; align-items: center; gap: 8px; margin-left: auto; flex: none;
    border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); color: var(--muted);
    border-radius: 999px; padding: 6px 8px 6px 12px; font-size: 13px;
  }
  .find:hover { border-color: var(--gold-dim); color: var(--text); }
  .find kbd { font: 600 12px var(--f-body); padding: 1px 6px; border-radius: 5px; border: 1px solid var(--line-2); color: var(--dim); }
  .dlind {
    display: inline-flex; align-items: center; gap: 8px; flex: none;
    border: 1px solid rgba(53, 160, 162, 0.55); background: rgba(53, 160, 162, 0.1); color: var(--neon);
    border-radius: 999px; padding: 6px 12px; font-size: 12.5px; font-weight: 600;
  }
  .dlind:hover { background: rgba(53, 160, 162, 0.18); }
  .ibar { width: 60px; height: 5px; border-radius: 999px; background: rgba(255, 255, 255, 0.1); overflow: hidden; }
  .ibar i { display: block; height: 100%; background: var(--neon); transition: width 0.4s; }
  .crumb {
    font-family: var(--f-display); font-size: 12px; font-weight: 700;
    letter-spacing: 0.14em; text-transform: uppercase; color: var(--gold-dim);
  }
  /* Ajanda'nın kısayolları başlığın yanında durur: menü genişken kalan yere göre sağdakiler kısalır. */
  .dar .find span, .dar .find kbd, .dar .ibar, .cokdar .uz, .cokdar :global(.dt span) { display: none; }
  .dar .find { padding: 7px 9px; }
  .cokdar { gap: 9px; }
  .cokdar :global(.atabs .tab:not(.on)) { padding: 7px 8px; }
  h1 { font-family: var(--f-display); font-size: 20px; font-weight: 700; margin: 0; }
  main { overflow: auto; padding: 24px 28px 40px; min-width: 0; }
  @media (max-width: 1100px) {
    main { padding: 20px; }
    .topbar { padding: 12px 20px; }
  }
  @media (max-width: 1000px) {
    .find span, .find kbd, .ibar { display: none; }
    .find { padding: 7px 9px; }
  }
</style>
