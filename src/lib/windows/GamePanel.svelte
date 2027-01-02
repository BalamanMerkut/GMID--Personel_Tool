<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun İçi Panel (Ctrl+Shift+G): oyunun üstünde yarı saydam katman. Ses, mikrofon, Oyun Modu, sayaç,
  // bu oyuna not, son klip, yaklaşan hatırlatıcılar. Esc ya da aynı tuş kapatır; odak oyuna döner.
  import { klipAdi } from "../klipAdi";
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import { emitAll, on } from "../bus";
  import AppMixer from "../components/AppMixer.svelte";
  import NoteEditor from "../components/NoteEditor.svelte";
  import PowerWarn from "../components/PowerWarn.svelte";
  import ReplayCard from "../components/ReplayCard.svelte";
  import Icon from "../Icon.svelte";
  import { msText, summary, tone } from "../ping";
  import { clock, playtime } from "../time";
  import { oyunNotuAdi } from "../oyunNotu";
  import type { AppVolume, FootballMatch, GmidPlayerState, NetReport, NowPlaying, AudioState, Clip, Countdown, Game, GameModeStatus, NoteSummary, PanelOpen, PerfSample, Reminder, SoundpadStatus } from "../types";

  const KENAR = 20;
  const EN_KUCUK = 0.7;
  /** Panel, içindeki kartlarla birlikte ekrana sığana kadar küçülür: küçük monitörde notlar altta kalmasın. */
  let govde: HTMLElement | undefined = $state();
  let kat = $state(1);
  let genis = $state(false);
  function sigdir() {
    if (!govde) return;
    const yer = window.innerHeight - 2 * KENAR;
    const dene = (g: boolean, k: number) => {
      govde!.classList.toggle("genis", g);
      govde!.style.setProperty("--k", String(k));
      genis = g;
      kat = k;
      return govde!.getBoundingClientRect().height <= yer;
    };
    // Önce hafifçe küçülür; yetmezse kartlar yana yayılır (daha çok sütun), en son yazılar küçülür.
    for (const k of [1, 0.95, 0.9]) if (dene(false, k)) return;
    for (const k of [1, 0.95, 0.9, 0.85, 0.8, 0.75, EN_KUCUK]) if (dene(true, k)) return;
  }
  $effect(() => {
    if (!govde) return;
    const ro = new ResizeObserver(sigdir);
    ro.observe(govde);
    ro.observe(document.documentElement);
    return () => ro.disconnect();
  });

  let audio = $state<AudioState | null>(null);
  let game = $state<Game | null>(null);
  // Ping: tek tıkla kısa bağlantı testi (alt-tab yok).
  let ping = $state<NetReport | null>(null);
  let pinging = $state(false);
  async function runPing() {
    if (pinging) return;
    pinging = true;
    try {
      ping = await api.net.test(true);
    } catch (e) {
      flash(String(e));
    } finally {
      pinging = false;
    }
  }
  let gm: GameModeStatus = $state({ active: false, reason: null, since: null, quiet: true, stopBackground: true, modeller: true });
  let countdowns: Countdown[] = $state([]);
  let reminders: Reminder[] = $state([]);
  let clip = $state<Clip | null>(null);
  let noteId: string | null = $state(null);
  let noteText = $state("");
  let noteSaved = $state(true);
  /** Her yüklemede artar: düzenleyici yeni içeriği alsın. */
  let noteLoads = $state(0);
  let now = $state(Date.now());
  let msg = $state("");
  let perf = $state<PerfSample | null>(null);
  /** interactive: panel odakta (Shift+Tab gibi) · glance: oyun önde, panel yalnız gösteriyor. */
  const params = new URLSearchParams(location.search);
  let openInfo = $state<PanelOpen>({
    mode: params.has("glance") ? "glance" : "interactive",
    exclusive: params.has("exclusive"),
    minimizes: false,
    exe: params.has("exclusive") ? "hl.exe" : null,
    borderless: false,
  });
  let fpsBusy = $state(false);
  /** Zamanı gelen uyarılar (oyundayken pencere yerine panelde). */
  let alarmReminders: Reminder[] = $state([]);
  let alarmTimers: Countdown[] = $state([]);
  /** Panel uyarı için kendiliğinden açıldı: uyarılar bitince kapanır, oyuna dönülür. */
  let alarmAuto = $state(false);

  async function loadAlarms() {
    const a = await api.overlay.alerts().catch(() => null);
    alarmReminders = a?.reminders ?? [];
    alarmTimers = a?.timers ?? [];
    // Zamanlı kapatma uyarısı da paneli açık tutar (kapatılana ya da iptal edilene kadar).
    const plan = await api.power.status().catch(() => null);
    const powerSoon = !!plan && !plan.hidden && plan.at - Date.now() < 66_000;
    if (alarmAuto && !alarmReminders.length && !alarmTimers.length && !powerSoon) {
      alarmAuto = false;
      close();
    }
  }
  async function alarmAct(p: Promise<unknown>) {
    await p.catch(() => {});
    await loadAlarms();
  }
  let perfTimer: ReturnType<typeof setInterval> | undefined;

  // Ölçüm yalnız panel açıkken (saniyede bir).
  // Şimdi çalan (Spotify, YouTube…): panel açıkken 2 sn'de bir.
  let media = $state<NowPlaying | null>(null);
  /** Konumun okunduğu an (araya giren saniyeler çalıyorsa eklenir). */
  let mediaAt = $state(0);
  let mixApps = $state<AppVolume[]>([]);
  let mediaTimer: ReturnType<typeof setInterval> | undefined;
  const loadMedia = () => {
    void api.media.now().then((m) => ((media = m), (mediaAt = Date.now()))).catch(() => {});
    void api.audio.apps().then((a) => (mixApps = a)).catch(() => {});
  };
  // GMID'in kendi oynatıcısı çalıyorsa (son 3 sn'de durum geldiyse) onun bilgisi ve komutları kullanılır:
  // Windows'un medya oturumu karıştır/tekrar/ses bilgisini bu oynatıcı için vermiyor.
  let gmid = $state<GmidPlayerState | null>(null);
  let gmidAt = $state(0);
  onMount(() => {
    const stop = on<GmidPlayerState>("gmid-player", (st) => ((gmid = st), (gmidAt = Date.now())));
    return () => void stop.then((f) => f());
  });
  const ownPlayer = $derived(!!gmid && (gmid.playing ? now - gmidAt < 3000 : now - gmidAt < 60_000));
  /** Kartta gösterilen: GMID oynatıcısı ya da Windows'un medya oturumu. */
  const np = $derived<NowPlaying | null>(
    ownPlayer && gmid
      ? {
          app: "GMID Tool",
          title: gmid.title,
          artist: gmid.artist,
          playing: gmid.playing,
          thumb: gmid.thumb ? (/^(https?:|data:)/.test(gmid.thumb) ? gmid.thumb : api.fileSrc(gmid.thumb)) : null,
          source: "gmid",
          shuffle: gmid.shuffle,
          repeat: gmid.repeat,
          position: gmid.position,
          duration: gmid.duration || null,
        }
      : media,
  );
  async function mediaDo(action: string) {
    if (ownPlayer) {
      if (gmid && action === "toggle") gmid = { ...gmid, playing: !gmid.playing };
      if (gmid && action.startsWith("seek:")) ((gmid = { ...gmid, position: Number(action.slice(5)) }), (gmidAt = Date.now()));
      await emitAll("gmid-player-cmd", { action });
      return;
    }
    if (media && action === "toggle") media = { ...media, playing: !media.playing };
    if (media && action.startsWith("seek:")) ((media = { ...media, position: Number(action.slice(5)) }), (mediaAt = Date.now()));
    await api.media.control(action).catch((e) => flash(String(e)));
    setTimeout(loadMedia, action === "next" || action === "prev" ? 700 : 250);
  }
  const mediaPos = $derived(
    np?.position == null
      ? 0
      : Math.min(np.duration ?? Infinity, np.position + (np.playing ? Math.max(0, now - (ownPlayer ? gmidAt : mediaAt)) / 1000 : 0)),
  );
  /** Çalan programın ses karıştırıcısındaki karşılığı (ör. Spotify.exe, Chrome; GMID'in kendi oynatıcısı). */
  const mediaApp = $derived.by(() => {
    if (!media || ownPlayer) return null;
    const src = media.source.toLowerCase();
    const stem = (a: AppVolume) => a.exe.toLowerCase().replace(/\.exe$/, "");
    const key = src.replace(/\.exe$/, "").split(/[!\\._]/)[0];
    return (
      mixApps.find((a) => a.pid && stem(a) && src.includes(stem(a))) ??
      (key ? mixApps.find((a) => a.pid && stem(a).includes(key)) : undefined) ??
      null
    );
  });
  function setMediaVol(level: number) {
    const a = mediaApp;
    if (!a) return;
    mixApps = mixApps.map((x) => (x.pid === a.pid ? { ...x, level } : x));
    void api.audio.setAppVolume(a.pid, level).catch(() => {});
  }
  const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;

  /** Ses değiştirici kartı: Ses Paneli açık ve mikrofon kabloya gidiyorsa görünür. */
  let sp = $state<SoundpadStatus | null>(null);
  const loadVoice = () => void api.soundpad.status().then((s) => (sp = s)).catch(() => {});
  async function setVoice(id: string) {
    if (!sp) return;
    sp = { ...sp, config: { ...sp.config, voice: { ...sp.config.voice, preset: id } } };
    sp = await api.soundpad.voice(sp.config.voice).catch((e) => (flash(String(e)), sp));
  }
  onMount(() => {
    const stop = on("soundpad-changed", () => acik && loadVoice());
    return () => void stop.then((f) => f());
  });

  /** Panel ekranda: ölçümler ve ses karıştırıcısı yalnız bu sırada çalışır. */
  let acik = $state(false);
  function startPerf() {
    stopPerf();
    acik = true;
    const tick = () => void api.panel.perf().then((p) => (perf = p)).catch(() => {});
    tick();
    perfTimer = setInterval(tick, 1000);
    loadMedia();
    mediaTimer = setInterval(loadMedia, 2000);
    loadVoice();
  }
  function stopPerf() {
    acik = false;
    clearInterval(perfTimer);
    perfTimer = undefined;
    clearInterval(mediaTimer);
    mediaTimer = undefined;
  }

  // Kart düzeni: sırala, istemediğini gizle. Boş kartlar (çalan bir şey yok…) yer kaplamaz.
  type Kart = "ses" | "calan" | "uygulama" | "mikrofon" | "degistirici" | "mod" | "ping" | "sayac" | "not" | "klip" | "hatirlatici";
  const KARTLAR: [Kart, string][] = [
    ["ses", "Ses"], ["calan", "Şimdi çalan"], ["uygulama", "Uygulamalar"], ["mikrofon", "Mikrofon"], ["degistirici", "Ses Değiştirici"], ["mod", "Oyun Modu"],
    ["ping", "Ping"], ["sayac", "Sayaç"], ["not", "Not"], ["klip", "Klip"], ["hatirlatici", "Hatırlatıcılar"],
  ];
  let sira = $state<Kart[]>(KARTLAR.map((k) => k[0]));
  let gizli = $state<Kart[]>([]);
  let duzen = $state(false);
  let tutulan = $state<Kart | null>(null);
  async function duzenOku() {
    const m = await api.getSettings().catch(() => null);
    try {
      const d = JSON.parse(m?.["panel.kartlar"] ?? "{}") as { sira?: Kart[]; gizli?: Kart[] };
      const hepsi = KARTLAR.map((k) => k[0]);
      const eski = (d.sira ?? []).filter((x) => hepsi.includes(x));
      sira = [...eski, ...hepsi.filter((x) => !eski.includes(x))];
      gizli = (d.gizli ?? []).filter((x) => hepsi.includes(x));
    } catch {
      /* bozuk kayıt: varsayılan düzen */
    }
  }
  const duzenYaz = () => void api.setSetting("panel.kartlar", JSON.stringify({ sira, gizli })).catch(() => {});
  const dolu = (k: Kart) => (k === "calan" ? !!np : k === "uygulama" ? mixApps.length > 0 : k === "hatirlatici" ? reminders.length > 0 : true);
  const goster = (k: Kart) => duzen || (!gizli.includes(k) && dolu(k));
  const yer = (k: Kart) => sira.indexOf(k);
  function kartTasi(k: Kart, hedef: number) {
    const s = sira.filter((x) => x !== k);
    s.splice(Math.max(0, Math.min(s.length, hedef)), 0, k);
    sira = s;
  }
  function kartGizle(k: Kart) {
    gizli = gizli.includes(k) ? gizli.filter((x) => x !== k) : [...gizli, k];
    duzenYaz();
  }
  function kartTut(e: PointerEvent, k: Kart) {
    if (e.button !== 0) return;
    e.preventDefault();
    tutulan = k;
    let son: Kart | null = null;
    const oynat = (ev: PointerEvent) => {
      const h = (document.elementFromPoint(ev.clientX, ev.clientY)?.closest<HTMLElement>("[data-kart]")?.dataset.kart ?? null) as Kart | null;
      // Aynı kartın üstünde beklerken sürekli yer değiştirmesin.
      if (h && h !== k && h !== son) kartTasi(k, yer(h));
      son = h;
    };
    const birak = () => {
      tutulan = null;
      duzenYaz();
      window.removeEventListener("pointermove", oynat);
      window.removeEventListener("pointerup", birak);
      window.removeEventListener("pointercancel", birak);
    };
    window.addEventListener("pointermove", oynat);
    window.addEventListener("pointerup", birak);
    window.addEventListener("pointercancel", birak);
  }
  function kartTus(e: KeyboardEvent, k: Kart) {
    const d = e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : 0;
    if (!d) return;
    e.preventDefault();
    kartTasi(k, yer(k) + d);
    duzenYaz();
  }
  function duzenSifirla() {
    sira = KARTLAR.map((k) => k[0]);
    gizli = [];
    duzenYaz();
  }

  const out = $derived(audio?.outputs.find((d) => d.isDefault) ?? null);
  const mic = $derived(audio?.inputs.find((d) => d.isDefault) ?? null);
  const noteTitle = $derived(oyunNotuAdi(game?.name));

  async function refresh() {
    now = Date.now();
    const [a, games, g, t, r, c] = await Promise.all([
      api.audio.state().catch(() => null),
      api.games.list().catch(() => [] as Game[]),
      api.gamemode.status().catch(() => gm),
      api.timers.state().catch(() => null),
      api.reminders.list().catch(() => [] as Reminder[]),
      api.clips.list().catch(() => [] as Clip[]),
    ]);
    audio = a;
    game = games.find((x) => x.runningSince) ?? null;
    gm = g;
    countdowns = t?.countdowns ?? [];
    reminders = r.filter((x) => !x.done && x.dueAt > now - 3_600_000).sort((x, y) => x.dueAt - y.dueAt).slice(0, 3);
    clip = (game ? c.find((x) => x.gameId === game!.id) : null) ?? c[0] ?? null;
    await loadNote();
  }

  async function loadNote() {
    const list: NoteSummary[] = await api.notes.list().catch(() => []);
    const found = list.find((n) => n.title === noteTitle);
    noteId = found?.id ?? null;
    const body = found ? ((await api.notes.get(found.id).catch(() => null))?.body ?? "") : "";
    // Yazarken panel tazelenirse yazılan kaybolmasın.
    if (!noteSaved) return;
    noteText = body;
    noteSaved = true;
    noteLoads++;
  }

  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function onNote(v: string) {
    noteText = v;
    noteSaved = false;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(saveNote, 700);
  }
  async function saveNote() {
    if (noteSaved) return;
    if (!noteId && !noteText.trim()) return;
    const n = await api.notes
      .save({ id: noteId, title: noteTitle, body: noteText, color: "default", font: "inter", pinned: false })
      .catch(() => null);
    if (n) {
      noteId = n.id;
      noteSaved = true;
    }
  }

  /** Oyun notunu masaüstünde yapışkan not olarak açar (önce kaydeder). */
  async function stickNote() {
    clearTimeout(saveTimer);
    await saveNote();
    if (noteId) await api.notes.openSticky(noteId).catch(() => {});
  }

  function close() {
    void saveNote();
    void api.panel.hide();
  }

  async function run(p: Promise<unknown>, text?: string) {
    try {
      await p;
      if (text) flash(text);
    } catch (e) {
      flash(String(e));
    }
    audio = await api.audio.state().catch(() => audio);
  }
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  function flash(text: string) {
    msg = text;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (msg = ""), 2200);
  }

  // Favori takımların canlı / bugünkü maçları (Futbol ekranındaki ☆). "Oyun içi panelde skor" kapalıysa gizli.
  let fbShow = $state(false);
  let fbMatches = $state<FootballMatch[]>([]);
  async function loadFootball() {
    const r = await api.football.live().catch(() => null);
    fbShow = !!r?.show;
    fbMatches = r?.matches ?? [];
  }
  async function hideFootball() {
    fbShow = false;
    await api.setSetting("panel.football", "false").catch(() => {});
    flash("Skor gizlendi · Futbol ekranından yeniden açabilirsin");
  }
  const fbTime = (iso: string) => new Date(iso).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });

  async function addTimer(min: number) {
    const s = await api.timers.add(`${min} dk mola`, min * 60_000).catch(() => null);
    if (s) countdowns = s.countdowns;
    flash(`${min} dakikalık sayaç başladı`);
  }

  /** Bayt/sn → "2,4 MB/s". */
  const rate = (b: number) => (b >= 1e6 ? `${(b / 1e6).toFixed(1).replace(".", ",")} MB/s` : `${Math.round(b / 1e3)} KB/s`);

  /** FPS yoksa nedeni (panelde görünür). */
  const fpsWhy = $derived.by(() => {
    if (!perf || perf.fps != null) return null;
    if (perf.fpsNote) return perf.fpsNote;
    switch (perf.fpsState) {
      case "missing":
        return "FPS ölçümü kapalı.";
      case "permission":
        return "FPS için bir kez Windows izni gerekiyor.";
      case "error":
        return "FPS ölçümü başlatılamadı.";
      default:
        return null;
    }
  });
  const fpsCanSetup = $derived(!!perf && perf.fps == null && ["missing", "permission", "error"].includes(perf.fpsState));

  async function setupFps() {
    fpsBusy = true;
    flash("FPS ölçümü kuruluyor · Windows izin isterse Evet de");
    try {
      const st = await api.fps.setup();
      flash(st.relogin ? "İzin verildi · Windows oturumunu bir kez kapatıp aç" : "FPS ölçümü açıldı");
    } catch (e) {
      flash(String(e));
    } finally {
      fpsBusy = false;
    }
  }

  /** "GMID oyunu yavaşlatıyor mu?": panel kapanır, bir dakika sonra sonuç oyunun üstünde çıkar. */
  async function fpsTesti() {
    try {
      const st = await api.fps.status();
      if (st.state !== "ready" && st.state !== "running") return flash("Önce Oyun Modu'nda FPS ölçümünü aç");
      await api.fps.etkiBasla();
      close();
    } catch (e) {
      flash(String(e));
    }
  }

  async function makeBorderless() {
    if (!openInfo.exe) return;
    try {
      await api.borderless.set(openInfo.exe, true);
      openInfo = { ...openInfo, borderless: true };
      flash("Tamam · oyunu Pencereli moda al, GMID kenarlıksız tam ekran yapar");
    } catch (e) {
      flash(String(e));
    }
  }

  async function fit() {
    if (!clip) return;
    flash("Discord'a hazırlanıyor…");
    try {
      await api.clips.fitDiscord(clip.id);
      flash("Panoya kopyalandı · Discord'da Ctrl+V");
    } catch (e) {
      flash(String(e));
    }
  }

  onMount(() => {
    void refresh();
    void loadAlarms();
    void loadFootball();
    void duzenOku();
    // Panel açılışta gizli hazırlanır; ölçüm (FPS, işlemci, medya) yalnız panel görünürken yapılır.
    // Gizliyken de ölçüm sürünce bilgisayarı yoruyordu.
    if (inTauri)
      void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
        if (await getCurrentWindow().isVisible()) startPerf();
      });
    const stops = [
      on<PanelOpen | null>("panel-open", (info) => {
        if (info) openInfo = info;
        duzen = false;
        void refresh();
        void loadFootball();
        startPerf();
      }),
      on<FootballMatch[]>("football-live", (list) => (fbMatches = list)),
      on("panel-close", () => stopPerf()),
      // Orta tuşa (ya da seçilen tuşa) basılınca panel fareyi aldı.
      on("panel-grabbed", () => (openInfo = { ...openInfo, mode: "interactive" })),
      on("panel-alarm", () => {
        alarmAuto = true;
        void loadAlarms();
      }),
      on("alarm-changed", () => void loadAlarms()),
      on<GameModeStatus>("gamemode", (s) => (gm = s)),
      on("audio-changed", async () => (audio = await api.audio.state().catch(() => audio))),
    ];
    const timer = setInterval(() => (acik || alarmReminders.length || alarmTimers.length) && (now = Date.now()), 1000);
    const key = (e: KeyboardEvent) => e.key === "Escape" && (duzen ? (duzen = false) : close());
    window.addEventListener("keydown", key);
    return () => {
      clearInterval(timer);
      stopPerf();
      window.removeEventListener("keydown", key);
      for (const s of stops) void s.then((f) => f());
    };
  });

  const cover = (g: Game) => (!g.cover ? null : /^(https?:|data:)/.test(g.cover) ? g.cover : api.fileSrc(g.cover));
  const timeStr = $derived(new Date(now).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" }));
  const remaining = (c: Countdown) => (c.endsAt ? Math.max(0, c.endsAt - now) : c.remainingMs);
  const pct = (v: number) => `${Math.round(v * 100)}`;
</script>

<div class="shade" role="presentation" onclick={(e) => e.target === e.currentTarget && !duzen && close()}>
  <div class="wrap" class:genis bind:this={govde} style:--k={kat}>
    <header class="top">
      <div class="brand"><span class="logo">GMID</span><span class="sub small">Oyun Paneli</span></div>
      {#if game}
        <div class="game">
          {#if cover(game)}<img src={cover(game)} alt="" />{/if}
          <div>
            <b>{game.name}</b>
            <span class="sub small">Bu oturum {playtime(Math.max(0, (now - (game.runningSince ?? now)) / 1000))}</span>
          </div>
        </div>
      {:else}
        <span class="sub">Şu an algılanan bir oyun yok</span>
      {/if}
      {#if perf}
        <div class="perf tnum" title={perf.gpuName ?? ""}>
          <span class:dim={perf.fps == null} title={perf.fps != null ? `${perf.fpsSource === "rtss" ? "RivaTuner" : "PresentMon"} · ${perf.fpsApp ?? ""}` : (fpsWhy ?? "Ölçülüyor…")}>
            <b>{perf.fps != null ? Math.round(perf.fps) : "—"}</b><i>FPS</i>
            {#if game && perf.fps != null}<button class="testet" onclick={fpsTesti} aria-label="GMID oyunu yavaşlatıyor mu? Test et" title="GMID oyunu yavaşlatıyor mu? Panel kapanır; bir dakika sabit dur, sonuç oyunun üstünde çıkar.">Test et</button>{/if}
          </span>
          <span title={perf.cpuTemp != null ? "Sıcaklık ACPI sensöründen (yaklaşık)" : ""}>
            <b>{perf.cpu != null ? `%${Math.round(perf.cpu)}` : "—"}</b><i>CPU{perf.cpuMhz != null ? ` · ${(perf.cpuMhz / 1000).toFixed(1).replace(".", ",")} GHz` : ""}{perf.cpuTemp != null ? ` · ${Math.round(perf.cpuTemp)}°C` : ""}</i>
          </span>
          <span>
            <b>{perf.gpu != null ? `%${Math.round(perf.gpu)}` : "—"}</b><i>GPU{perf.gpuTemp != null ? ` · ${Math.round(perf.gpuTemp)}°C` : ""}</i>
          </span>
          {#if perf.ramUsed && perf.ramTotal}<span title="Kullanılan / toplam bellek"><b>{(perf.ramUsed / 1e9).toFixed(1).replace(".", ",")}</b><i>/ {Math.round(perf.ramTotal / 1e9)} GB RAM</i></span>{/if}
          {#if perf.vramUsed && perf.vramTotal}<span title="Ekran kartı belleği"><b>{(perf.vramUsed / 1e9).toFixed(1).replace(".", ",")}</b><i>/ {Math.round(perf.vramTotal / 1e9)} GB VRAM</i></span>{/if}
          {#if perf.disk != null}<span title="Disk etkinliği"><b>%{Math.round(perf.disk)}</b><i>DİSK</i></span>{/if}
          {#if perf.netRx != null}<span title="Ağ: indirme / yükleme"><b>{rate(perf.netRx)}</b><i>↓ · ↑ {rate(perf.netTx ?? 0)}</i></span>{/if}
        </div>
      {/if}
      <span class="clock tnum">{timeStr}</span>
      <button class="x" class:acik={duzen} onclick={() => (duzen = !duzen)} title={duzen ? "Bitti" : "Kartları düzenle: sırala, gizle"} aria-label={duzen ? "Bitti" : "Kartları düzenle"}><Icon name={duzen ? "check" : "edit"} size={20} /></button>
      <button class="x" onclick={close} title="Kapat (Ctrl+Shift+G)"><Icon name="x" size={20} /></button>
    </header>

    {#if acik}<PowerWarn />{/if}
    {#each alarmReminders as r (r.id)}
      <div class="alarm">
        <span class="ring"><Icon name="bell" size={20} /></span>
        <div class="atx"><span class="kind">Hatırlatıcı</span><b>{r.title}</b>{#if r.note}<span class="sub small">{r.note}</span>{/if}</div>
        <button class="dev" onclick={() => alarmAct(api.reminders.snooze(r.id, 10))}>10 dk ertele</button>
        <button class="dev" onclick={() => alarmAct(api.reminders.snooze(r.id, 30))}>30 dk</button>
        <button class="dev on" onclick={() => alarmAct(api.reminders.complete(r.id))}>Kapat</button>
        <button class="dev ic" onclick={() => api.alarm.mute()} title="Melodiyi sustur" aria-label="Melodiyi sustur"><Icon name="mute" size={16} /></button>
      </div>
    {/each}
    {#each alarmTimers as t (t.id)}
      <div class="alarm">
        <span class="ring"><Icon name="timer" size={20} /></span>
        <div class="atx"><span class="kind">Süre doldu</span><b>{t.label}</b></div>
        <button class="dev" onclick={() => alarmAct(api.timers.toggle(t.id))}>Yeniden başlat</button>
        <button class="dev on" onclick={() => alarmAct(api.timers.remove(t.id))}>Kapat</button>
        <button class="dev ic" onclick={() => api.alarm.mute()} title="Melodiyi sustur" aria-label="Melodiyi sustur"><Icon name="mute" size={16} /></button>
      </div>
    {/each}

    {#if fpsWhy}
      <div class="hint fpsbar">
        <Icon name="bolt" size={16} />
        <span>{fpsWhy}</span>
        {#if fpsCanSetup}
          <button class="btn sm" disabled={fpsBusy} onclick={setupFps}>{fpsBusy ? "Kuruluyor…" : "FPS ölçümünü aç"}</button>
        {/if}
      </div>
    {/if}

    {#if openInfo.exclusive || openInfo.minimizes}
      <div class="hint warn">
        <Icon name="info" size={16} />
        <span>
          Oyun <b>tam ekran (özel)</b> modda: Windows bu modda hiçbir pencereyi oyunun üstünde göstermez, odak gidince oyun
          küçülür.<Bilgi>Oyunun görüntü ayarından <b>Pencereli (Windowed)</b> seç: GMID onu kendiliğinden <b>kenarlıksız tam
          ekrana</b> çevirir, panel Steam'deki Shift+Tab gibi açılır.</Bilgi></span>
        {#if openInfo.exe && !openInfo.borderless}
          <button class="btn sm" onclick={makeBorderless}>Kenarlıksız yap</button>
        {:else if openInfo.borderless}
          <span class="ok"><Icon name="check" size={14} />Kenarlıksız listesinde</span>
        {/if}
      </div>
    {/if}

    {#if fbShow && fbMatches.length}
      <div class="fbbar">
        <span class="fbh"><Icon name="trophy" size={16} />Maç</span>
        <div class="fbl">
          {#each fbMatches as m (m.league + m.id)}
            <div class="fbm" class:live={m.state === "in"}>
              {#if m.home.team.logo}<img src={m.home.team.logo} alt="" />{/if}
              <b>{m.home.team.short}</b>
              <span class="fbs tnum">{m.home.score === null ? fbTime(m.date) : `${m.home.score} - ${m.away.score}`}</span>
              <b>{m.away.team.short}</b>
              {#if m.away.team.logo}<img src={m.away.team.logo} alt="" />{/if}
              {#if m.home.score !== null}<span class="fbst tnum">{#if m.state === "in"}<i class="dot"></i>{/if}{m.status}</span>{/if}
            </div>
          {/each}
        </div>
        <button class="x sm" onclick={hideFootball} title="Panelde skoru gizle"><Icon name="x" size={14} /></button>
      </div>
    {/if}

    {#if duzen}
      <div class="hint duzenle">
        <Icon name="tut" size={16} /><span>Kartı tutup istediğin yere sürükle, istemediğini gizle.</span>
        <button class="btn ghost sm" onclick={duzenSifirla}>Baştaki hâli</button>
        <button class="btn sm" onclick={() => (duzen = false)}><Icon name="check" size={14} />Bitti</button>
      </div>
    {/if}

    {#snippet ayar(k: Kart)}
      {#if duzen}
        <div class="ay" class:gz={gizli.includes(k)} role="presentation" onpointerdown={(e) => kartTut(e, k)}>
          <button class="tutac" aria-label="{KARTLAR.find((x) => x[0] === k)?.[1]}: ok tuşlarıyla taşı" onkeydown={(e) => kartTus(e, k)}><Icon name="tut" size={18} />{KARTLAR.find((x) => x[0] === k)?.[1]}</button>
          <button class="goz" onpointerdown={(e) => e.stopPropagation()} onclick={() => kartGizle(k)}><Icon name={gizli.includes(k) ? "eyeoff" : "eye"} size={17} />{gizli.includes(k) ? "Gizli" : "Görünür"}</button>
        </div>
      {/if}
    {/snippet}

    <div class="grid">
      <section data-kart="ses" style:order={yer("ses")} class:tutulan={tutulan === "ses"} class:yok={!goster("ses")} class="card">
        {@render ayar("ses")}
        <h3><Icon name="speaker" size={17} />Ses</h3>
        {#if audio?.supported}
          <div class="devs">
            {#each audio.outputs as d (d.id)}
              <button class="dev" class:on={d.isDefault} onclick={() => run(api.audio.setDefault(d.id), `${d.name} seçildi`)}>{d.name}</button>
            {/each}
          </div>
          {#if out}
            <label class="slider">
              <button class="ib" onclick={() => run(api.audio.setMute(out.id, !out.muted))} title={out.muted ? "Sesi aç" : "Sessize al"}><Icon name={out.muted ? "mute" : "speaker"} size={16} /></button>
              <input type="range" min="0" max="1" step="0.01" value={out.level} oninput={(e) => run(api.audio.setVolume(out.id, Number(e.currentTarget.value)))} />
              <span class="tnum">{pct(out.level)}</span>
            </label>
          {/if}
        {:else}
          <p class="sub small">Ses ayarları yalnızca Windows'ta.</p>
        {/if}
      </section>

      <section data-kart="calan" style:order={yer("calan")} class:tutulan={tutulan === "calan"} class:yok={!goster("calan")} class="card np" class:on={media?.playing}>
        {@render ayar("calan")}
        <h3><Icon name="headphones" size={17} />Şimdi çalan{#if np}<span class="sub small app">{np.app}</span>{/if}</h3>
        {#if np}
          <div class="track">
            {#if np.thumb}<img src={np.thumb} alt="" />{:else}<span class="art"><Icon name="headphones" size={22} /></span>{/if}
            <div class="tt"><b title={np.title}>{np.title}</b><span class="sub small">{np.artist}</span></div>
            {#if np.source !== "gmid"}
              <button class="dev ic" title="Bu şarkıyı GMID ile indir (MP3)" aria-label="İndir" onclick={() => void api.videos.downloadNowPlaying(np!.title, np!.artist).catch(() => {})}>
                <Icon name="download" size={16} />
              </button>
            {/if}
          </div>
          {#if np.duration}
            <div class="mprog">
              <span class="tnum">{mmss(mediaPos)}</span>
              <input type="range" min="0" max={np.duration} step="1" value={mediaPos} onchange={(e) => mediaDo(`seek:${e.currentTarget.value}`)} aria-label="Konum" />
              <span class="tnum">{mmss(np.duration)}</span>
            </div>
          {/if}
          <div class="mctl">
            <button class="ib sm" class:on={np.shuffle} disabled={np.shuffle === null} onclick={() => mediaDo("shuffle")} title={np.shuffle === null ? "Bu program karıştırmayı desteklemiyor" : np.shuffle ? "Karıştırma açık" : "Karıştır"}><Icon name="shuffle" size={15} /></button>
            <button class="ib" onclick={() => mediaDo("prev")} title="Önceki"><Icon name="prev" size={16} /></button>
            <button class="ib big" onclick={() => mediaDo("toggle")} title={np.playing ? "Duraklat" : "Oynat"}><Icon name={np.playing ? "pause" : "play"} size={18} /></button>
            <button class="ib" onclick={() => mediaDo("next")} title="Sonraki"><Icon name="next" size={16} /></button>
            <button class="ib sm rep" class:on={np.repeat === "list" || np.repeat === "track"} disabled={np.repeat === null} onclick={() => mediaDo("repeat")} title={np.repeat === null ? "Bu program tekrarı desteklemiyor" : np.repeat === "track" ? "Bu parçayı tekrarla" : np.repeat === "list" ? "Listeyi tekrarla" : "Tekrar kapalı"}>
              <Icon name="repeat" size={15} />{#if np.repeat === "track"}<i>1</i>{/if}
            </button>
          </div>
          {#if ownPlayer && gmid}
            <label class="slider" title="GMID oynatıcısının sesi">
              <button class="ib" class:bad={gmid.muted} onclick={(e) => (e.preventDefault(), void emitAll("gmid-player-cmd", { action: "mute" }))} title={gmid.muted ? "Sesi aç" : "Sessize al"}><Icon name={gmid.muted ? "mute" : "speaker"} size={15} /></button>
              <input type="range" min="0" max="1" step="0.01" value={gmid.volume} oninput={(e) => void emitAll("gmid-player-cmd", { action: `volume:${e.currentTarget.value}` })} />
              <span class="tnum">{pct(gmid.volume)}</span>
            </label>
          {:else if mediaApp}
            <label class="slider" title="{mediaApp.name} ses seviyesi">
              <button class="ib" class:bad={mediaApp.muted} onclick={(e) => (e.preventDefault(), void api.audio.setAppMute(mediaApp.pid, !mediaApp.muted).then(loadMedia))} title={mediaApp.muted ? "Sesi aç" : "Sessize al"}><Icon name={mediaApp.muted ? "mute" : "speaker"} size={15} /></button>
              <input type="range" min="0" max="1" step="0.01" value={mediaApp.level} oninput={(e) => setMediaVol(Number(e.currentTarget.value))} />
              <span class="tnum">{pct(mediaApp.level)}</span>
            </label>
          {/if}
        {:else}
          <p class="sub small">Spotify, YouTube ya da başka bir oynatıcıda bir şey çalınca burada görünür; oyundan çıkmadan durdur, geç.</p>
        {/if}
      </section>

      <section data-kart="uygulama" style:order={yer("uygulama")} class:tutulan={tutulan === "uygulama"} class:yok={!goster("uygulama")} class="card wide">
        {@render ayar("uygulama")}
        <h3><Icon name="headphones" size={17} />Uygulamalar</h3>
        {#if acik && goster("uygulama")}<AppMixer compact max={6} />{/if}
      </section>
      <section data-kart="mikrofon" style:order={yer("mikrofon")} class:tutulan={tutulan === "mikrofon"} class:yok={!goster("mikrofon")} class="card">
        {@render ayar("mikrofon")}
        <h3><Icon name="mic" size={17} />Mikrofon</h3>
        {#if mic}
          <label class="slider">
            <button class="ib" class:bad={mic.muted} onclick={() => run(api.audio.setMute(mic.id, !mic.muted), mic.muted ? "Mikrofon açık" : "Mikrofon kapalı")} title="Sessize al / aç"><Icon name={mic.muted ? "micoff" : "mic"} size={16} /></button>
            <input type="range" min="0" max="1" step="0.01" value={mic.level} oninput={(e) => run(api.audio.setVolume(mic.id, Number(e.currentTarget.value)))} />
            <span class="tnum">{pct(mic.level)}</span>
          </label>
          <button class="tog" class:on={audio?.lock != null} onclick={() => run(api.audio.setLock(audio?.lock != null ? null : 1), audio?.lock != null ? "Kilit kapalı" : "Seviye kilitlendi")}>
            <Icon name="lock" size={15} />{audio?.lock != null ? `Kilitli · %${pct(audio.lock)}` : "Seviyeyi kilitle"}
          </button>
        {:else}
          <p class="sub small">Mikrofon bulunamadı.</p>
        {/if}
      </section>

      {#if sp?.running && sp.config.passthrough}
        <section data-kart="degistirici" style:order={yer("degistirici")} class:tutulan={tutulan === "degistirici"} class:yok={!goster("degistirici")} class="card" class:lit={sp.config.voice.preset !== "off"}>
        {@render ayar("degistirici")}
          <h3><Icon name="wave" size={17} />Ses Değiştirici</h3>
          <div class="quick">
            {#each sp.voices as v (v.id)}
              <button class="dev" class:on={sp.config.voice.preset === v.id} onclick={() => setVoice(v.id)}>{v.name}</button>
            {/each}
          </div>
        </section>
      {/if}

      <section data-kart="mod" style:order={yer("mod")} class:tutulan={tutulan === "mod"} class:yok={!goster("mod")} class="card" class:lit={gm.active}>
        {@render ayar("mod")}
        <h3><Icon name="bolt" size={17} />Oyun Modu</h3>
        <p class="sub small">{gm.active ? "Açık: yüksek performans, sessiz, ses modelleri kapalı." : "Kapalı. Açınca oyuna göre ayarlanır, kapatınca geri alınır."}</p>
        <button class="tog big" class:on={gm.active} onclick={async () => (gm = await api.gamemode.set(!gm.active).catch(() => gm))}>
          <Icon name="bolt" size={16} />{gm.active ? "Kapat" : "Aç"}
        </button>
      </section>

      <section data-kart="ping" style:order={yer("ping")} class:tutulan={tutulan === "ping"} class:yok={!goster("ping")} class="card ping {ping && !pinging ? ping.verdict.level : ''}">
        {@render ayar("ping")}
        <h3><Icon name="network" size={17} />Ping
          <button class="dev on mini" disabled={pinging} onclick={runPing}>{pinging ? "Ölçülüyor…" : ping ? "Yenile" : "Ölç"}</button>
        </h3>
        {#if ping}
          <b class="verdict" class:fade={pinging}>{ping.verdict.title}</b>
          {#each summary(ping.probes) as p (p.id)}
            <div class="cd" class:fade={pinging}><span>{p.label}</span><b class="tnum {tone(p)}">{msText(p.avg)} ms{p.loss ? ` · %${p.loss}` : ""}</b></div>
          {/each}
        {:else}
          <p class="sub small">{pinging ? "Modem, internet ve sunuculara ping atılıyor…" : "Lag sende mi, sunucuda mı? Tek tıkla ölç (~1 sn)."}</p>
        {/if}
      </section>

      <section data-kart="sayac" style:order={yer("sayac")} class:tutulan={tutulan === "sayac"} class:yok={!goster("sayac")} class="card">
        {@render ayar("sayac")}
        <h3><Icon name="timer" size={17} />Sayaç</h3>
        {#each countdowns.slice(0, 3) as c (c.id)}
          <div class="cd"><span>{c.label}</span><b class="tnum">{c.finished ? "Bitti" : clock(remaining(c))}</b></div>
        {:else}
          <p class="sub small">Çalışan sayaç yok.</p>
        {/each}
        <div class="quick">
          {#each [5, 15, 30] as m (m)}<button class="dev" onclick={() => addTimer(m)}>{m} dk</button>{/each}
        </div>
      </section>

      <section data-kart="not" style:order={yer("not")} class:tutulan={tutulan === "not"} class:yok={!goster("not")} class="card wide">
        {@render ayar("not")}
        <h3><Icon name="note" size={17} />{game ? `${game.name} notu` : "Not"}<span class="sub small saved">{noteSaved ? "kaydedildi" : "yazılıyor…"}</span><button class="dev stick" title="Bu notu masaüstüne yapışkan not olarak aç (oyunun üstünde kalır)" disabled={!noteId && !noteText.trim()} onclick={stickNote}><Icon name="pin" size={14} />Masaüstüne yapıştır</button></h3>
        <!-- Zengin not: ekran görüntüsü Ctrl+V ile yapıştırılır (Notlar ekranındakiyle aynı düzenleyici). -->
        <div class="pnote" role="presentation" onpointerdown={() => api.panel.focus()} onfocusin={() => api.panel.focus()} onfocusout={saveNote}>
          <NoteEditor docKey={`${noteTitle}#${noteLoads}`} value={noteText} toolbar={false} placeholder="Build, kod, nerede kaldın… Ekran görüntüsünü Ctrl+V ile yapıştır (Notlar'da da görünür)" onchange={onNote} />
        </div>
      </section>

      <section data-kart="klip" style:order={yer("klip")} class:tutulan={tutulan === "klip"} class:yok={!goster("klip")} class="card">
        {@render ayar("klip")}
        <h3><Icon name="clip" size={17} />Klip</h3>
        {#if acik && goster("klip")}<ReplayCard compact />{/if}
        {#if clip}
          <div class="clip">
            {#if clip.thumb}<img src={api.fileSrc(clip.thumb)} alt="" />{/if}
            <span class="small">{klipAdi(clip.title, clip.name, clip.kind)}</span>
          </div>
          <div class="quick">
            {#if clip.kind === "clip"}<button class="dev discord" onclick={fit}>Discord'a sığdır</button>{/if}
            <button class="dev" onclick={() => api.clips.reveal(clip!.id)}>Klasör</button>
          </div>
        {:else}
          <p class="sub small">Henüz klip yok.</p>
        {/if}
      </section>

      <section data-kart="hatirlatici" style:order={yer("hatirlatici")} class:tutulan={tutulan === "hatirlatici"} class:yok={!goster("hatirlatici")} class="card">
        {@render ayar("hatirlatici")}
        <h3><Icon name="bell" size={17} />Hatırlatıcılar</h3>
        {#each reminders as r (r.id)}
          <div class="cd"><span>{r.title}</span><b class="tnum">{new Date(r.dueAt).toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" })}</b></div>
        {:else}
          <p class="sub small">Yaklaşan hatırlatıcı yok.</p>
        {/each}
      </section>
    </div>
    {#if msg}<div class="msg">{msg}</div>{/if}
    <p class="hint sub small">Esc ya da Ctrl+Shift+G ile kapat · boş yere tıklamak da kapatır</p>
  </div>
</div>

<style>
  :global(html), :global(body) { background: transparent !important; overflow: hidden; }
  .shade { position: fixed; inset: 0; background: rgba(6, 7, 9, 0.62); display: flex; overflow: auto; padding: 20px; animation: fade 0.16s ease-out; }
  .wrap { zoom: var(--k); width: min(calc(1180px / var(--k)), 100%); margin: auto; container-type: inline-size; display: flex; flex-direction: column; gap: 16px; }
  .wrap.genis { width: min(calc(1640px / var(--k)), 100%); gap: 12px; }
  .genis .grid { grid-template-columns: repeat(auto-fill, minmax(245px, 1fr)); gap: 12px; }
  .genis .clip img { max-height: 120px; }
  .top { display: flex; align-items: center; gap: 18px; padding: 12px 16px; border-radius: 16px; background: rgba(18, 20, 23, 0.92); border: 1px solid rgba(227, 194, 112, 0.35); }
  .brand { display: flex; flex-direction: column; }
  .logo { font-family: var(--f-display); font-weight: 800; color: var(--gold); letter-spacing: 0.08em; }
  .game { flex: 1; display: flex; align-items: center; gap: 12px; min-width: 0; }
  .game img { width: 32px; height: 48px; object-fit: cover; border-radius: 6px; }
  .game div { display: flex; flex-direction: column; min-width: 0; }
  .game div .sub { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .game b { font-size: 16px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .top > .sub { flex: 1; }
  .perf { display: flex; gap: 16px; padding: 4px 14px; border-left: 1px solid var(--line-2); border-right: 1px solid var(--line-2); }
  .perf span { display: flex; flex-direction: column; align-items: center; line-height: 1.1; }
  .perf b { font-family: var(--f-display); font-size: 18px; color: var(--text); }
  .perf i { font-style: normal; font-size: 12px; color: var(--muted); letter-spacing: 0.04em; }
  .testet { margin-top: 3px; border: 0; background: none; padding: 1px 4px; font-size: 12px; font-weight: 600; line-height: 1.2; color: var(--gold); cursor: pointer; white-space: nowrap; }
  .testet:hover { text-decoration: underline; }
  .perf .dim b { color: var(--dim); }
  .clock { font-family: var(--f-display); font-size: 22px; font-weight: 700; color: var(--gold-glow); }
  .x { border: 0; background: rgba(255, 255, 255, 0.06); color: var(--muted); padding: 8px; border-radius: 10px; display: grid; }
  .x:hover { color: var(--text); background: rgba(255, 255, 255, 0.12); }
  .hint { display: flex; align-items: center; gap: 10px; padding: 10px 14px; border-radius: 12px; background: rgba(18, 20, 23, 0.94); border: 1px solid var(--line-2); color: var(--muted); font-size: 13px; }
  .hint span { flex: 1; }
  div.hint { text-align: left; }
  /* Çalan uyarı göze çarpsın: çerçeve ve ışıltı kırmızı ile GMID sarısı arasında hızlı, yumuşak gidip gelir. */
  .alarm {
    display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 16px; background: rgba(18, 20, 23, 0.96);
    border: 2px solid var(--gold); box-shadow: 0 0 30px rgba(227, 194, 112, 0.25);
    animation: fade 0.25s ease-out, alarmPulse 0.9s ease-in-out infinite alternate;
  }
  .alarm .ring { animation: alarmRing 0.9s ease-in-out infinite alternate; }
  @keyframes alarmPulse {
    from { border-color: var(--gold); box-shadow: 0 0 26px rgba(227, 194, 112, 0.35); background: rgba(30, 27, 18, 0.96); }
    to { border-color: #e06a6a; box-shadow: 0 0 34px rgba(224, 106, 106, 0.5); background: rgba(34, 18, 18, 0.96); }
  }
  @keyframes alarmRing { from { color: var(--gold); background: rgba(227, 194, 112, 0.16); } to { color: #ff8a8a; background: rgba(224, 106, 106, 0.2); } }
  @media (prefers-reduced-motion: reduce) { .alarm, .alarm .ring { animation: none; border-color: #e06a6a; } }
  /* Düğmeler aynı yükseklikte ve ortalı; yalnız simgeli "sustur" kare. */
  .alarm .dev { height: 34px; display: inline-flex; align-items: center; justify-content: center; flex: none; }
  .alarm .dev.ic { width: 34px; padding: 0; }
  .alarm .ring { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 50%; color: var(--gold); background: rgba(227, 194, 112, 0.14); flex: none; }
  .atx { flex: 1; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .atx .kind { font-size: 12px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold-dim); }
  .atx b { font-size: 17px; }
  .hint.warn { border-color: rgba(227, 194, 112, 0.45); }
  .hint.warn > :global(svg), .fpsbar > :global(svg) { color: var(--gold); flex: none; }
  .hint .ok { flex: none; display: inline-flex; align-items: center; gap: 5px; color: var(--good); font-weight: 600; }
  .hint b { color: var(--text); }
  .grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-flow: dense; gap: 14px; }
  .yok { display: none !important; }
  .x.acik { color: #1b1608; background: var(--gold); }
  .duzenle { border-color: var(--gold-dim); }
  .ay { position: absolute; inset: 0; z-index: 2; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; border-radius: 15px; background: rgba(14, 16, 20, 0.84); cursor: grab; touch-action: none; }
  .ay.gz { background: rgba(14, 16, 20, 0.95); }
  .ay.gz .tutac { color: var(--dim); text-decoration: line-through; }
  .tutac, .goz { display: inline-flex; align-items: center; gap: 7px; border: 0; background: none; color: var(--gold-glow); font: inherit; font-weight: 700; cursor: inherit; }
  .goz { padding: 6px 12px; border-radius: 9px; border: 1px solid var(--line-2); color: var(--text); font-size: 13px; cursor: pointer; }
  .goz:hover { border-color: var(--gold-dim); }
  .tutulan { outline: 2px solid var(--gold); outline-offset: 2px; }
  .tutulan .ay { cursor: grabbing; }
  .fbbar { display: flex; align-items: center; gap: 14px; padding: 8px 10px 8px 16px; border-radius: 14px; background: rgba(18, 20, 23, 0.94); border: 1px solid var(--line-2); }
  .fbh { display: inline-flex; align-items: center; gap: 7px; font-weight: 700; font-size: 14px; color: var(--gold-glow); flex: none; }
  .fbl { flex: 1; display: flex; flex-wrap: wrap; gap: 8px; min-width: 0; }
  .fbm { display: inline-flex; align-items: center; gap: 8px; padding: 5px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); border: 1px solid transparent; font-size: 13.5px; }
  .fbm.live { border-color: rgba(224, 106, 106, 0.45); }
  .fbm img { width: 20px; height: 20px; object-fit: contain; }
  .fbm b { font-weight: 600; }
  .fbs { padding: 2px 8px; border-radius: 7px; background: rgba(0, 0, 0, 0.35); font-weight: 800; font-size: 15px; }
  .fbm.live .fbs { color: #ffd2d2; }
  .fbst { display: inline-flex; align-items: center; gap: 5px; font-size: 12px; font-weight: 700; color: var(--dim); }
  .fbm.live .fbst { color: #ff8a8a; }
  .fbst .dot { width: 7px; height: 7px; border-radius: 50%; background: #ff5a5a; }
  .x.sm { padding: 6px; flex: none; }
  .card { position: relative; display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; border-radius: 16px; background: rgba(18, 20, 23, 0.94); border: 1px solid var(--line-2); min-width: 0; }
  .card.wide { grid-column: span 2; }
  .card.lit { border-color: var(--gold); box-shadow: 0 0 24px rgba(227, 194, 112, 0.18); }
  h3 { display: flex; align-items: center; gap: 8px; margin: 0; font-size: 14px; font-weight: 700; color: var(--gold-glow); }
  .saved { margin-left: auto; font-weight: 500; }
  .stick { display: inline-flex; align-items: center; gap: 5px; padding: 4px 9px; font-size: 12px; color: var(--text); }
  .stick:disabled { opacity: 0.45; }
  .devs, .quick { display: flex; flex-wrap: wrap; gap: 6px; }
  .dev { border: 1px solid var(--line-2); background: transparent; color: var(--text); border-radius: 9px; padding: 6px 10px; font-size: 13px; font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dev:hover { border-color: var(--gold-dim); }
  .dev.on { background: rgba(227, 194, 112, 0.16); border-color: var(--gold); color: var(--gold-glow); }
  .dev.discord { background: #5865f2; border-color: #5865f2; color: #fff; }
  .slider { display: grid; grid-template-columns: auto minmax(0, 1fr) 30px; align-items: center; gap: 8px; }
  .slider input { accent-color: var(--gold); width: 100%; }
  .slider span { text-align: right; font-size: 13px; color: var(--muted); }
  .ib { border: 0; background: rgba(255, 255, 255, 0.06); color: var(--text); border-radius: 8px; padding: 6px; display: grid; }
  .ib.bad { color: #fff; background: var(--bad); }
  .tog { display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 1px solid var(--line-2); background: transparent; color: var(--text); border-radius: 10px; padding: 8px 12px; font-weight: 700; font-size: 13px; }
  .tog.on { background: var(--gold); border-color: var(--gold); color: #1b1608; }
  .tog.big { padding: 12px; font-size: 15px; }
  .cd { display: flex; justify-content: space-between; gap: 8px; font-size: 13.5px; }
  .np .app { margin-left: auto; font-weight: 600; }
  .np.on { border-color: rgba(92, 192, 138, 0.5); }
  .track { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .track .dev.ic { width: 34px; height: 34px; padding: 0; display: grid; place-items: center; flex: none; margin-left: auto; }
  .track img, .track .art { width: 52px; height: 52px; border-radius: 10px; object-fit: cover; flex: none; }
  .track .art { display: grid; place-items: center; background: var(--coal-2); color: var(--dim); }
  .tt { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .tt b, .tt span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mctl { display: flex; justify-content: center; align-items: center; gap: 10px; }
  .mctl .ib.sm { color: var(--muted); background: transparent; position: relative; }
  .mctl .ib.sm.on { color: var(--gold); }
  .mctl .ib.sm:disabled { opacity: 0.3; }
  .mctl .rep i { position: absolute; right: 1px; bottom: 0; font: 700 12px var(--f-body); font-style: normal; color: var(--gold); }
  .mprog { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 8px; font-size: 12px; color: var(--muted); }
  .mprog input { accent-color: var(--gold); width: 100%; }
  .mctl .ib.big { place-items: center; width: 42px; height: 42px; border-radius: 50%; background: var(--gold); color: #1b1608; }
  .ping h3 .mini { margin-left: auto; padding: 4px 10px; font-size: 12px; }
  .ping.good { border-color: rgba(92, 192, 138, 0.55); }
  .ping.warn { border-color: rgba(227, 194, 112, 0.6); }
  .ping.bad { border-color: rgba(224, 106, 106, 0.65); }
  .ping .verdict { font-size: 13.5px; }
  .ping.good .verdict { color: var(--good); }
  .ping.warn .verdict { color: var(--gold); }
  .ping.bad .verdict { color: var(--bad); }
  .ping .cd b.good { color: var(--good); }
  .ping .cd b.warn { color: var(--gold); }
  .ping .cd b.bad { color: var(--bad); }
  .ping .fade { opacity: 0.45; }
  .cd span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pnote { flex: 1; min-height: 120px; max-height: 340px; display: flex; flex-direction: column; background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); border-radius: 10px; padding: 10px; font-size: 14px; cursor: text; }
  .pnote :global(.editor) { font-size: 14px; }
  .pnote :global(.editor img) { max-height: 220px; }
  .clip { display: flex; flex-direction: column; gap: 6px; }
  .clip img { width: 100%; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 10px; }
  .clip span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .msg { align-self: center; padding: 8px 16px; border-radius: 999px; background: rgba(18, 20, 23, 0.96); border: 1px solid var(--gold-dim); font-weight: 600; }
  .hint { text-align: center; margin: 0; }
  @keyframes fade { from { opacity: 0; } }
  @container (max-width: 1000px) {
    .wrap:not(.genis) .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  }
</style>
