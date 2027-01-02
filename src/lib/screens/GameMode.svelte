<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyun Modu: tek tıkla (ya da oyun açılınca kendiliğinden) oyuna hazırlan; kapanınca her şey geri alınır.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import FpsEtki from "../components/FpsEtki.svelte";
  import Hekim from "../components/Hekim.svelte";
  import Oyunda from "../components/Oyunda.svelte";
  import SesModelleri from "../components/SesModelleri.svelte";
  import Switch from "../components/Switch.svelte";
  import Icon from "../Icon.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import type { Device, FpsStatus, Game, GameModeNamed, GameModeProfile, GameModeStatus, OyundaDurum, RunningApp } from "../types";

  const DEFAULT: GameModeProfile = { auto: false, power: true, output: null, micLock: true, quiet: true, stopBackground: true, modeller: true, closeApps: [] };

  let status: GameModeStatus = $state({ active: false, reason: null, since: null, quiet: true, stopBackground: true, modeller: true });
  let profile: GameModeProfile = $state({ ...DEFAULT, ...getJson<Partial<GameModeProfile>>("gamemode.profile", {}) });
  /** Oyuna özel profiller (ör. "Valorant": Steam kapanmasın). */
  let named: GameModeNamed[] = $state(getJson<GameModeNamed[]>("gamemode.profiles", []).map((n) => ({ ...n, profile: { ...DEFAULT, ...n.profile } })));
  /** Düzenlenen profil ("default" = Genel). */
  let sel = $state("default");
  /** Elle açınca hangi profil: "auto" = açık oyuna göre. */
  let use = $state(getJson<string>("gamemode.use", "auto"));
  let games: Game[] = $state([]);
  const selNamed = $derived(named.find((n) => n.id === sel) ?? null);
  /** Ekrandaki ayarların bağlı olduğu profil. */
  const cur = $derived(selNamed ? selNamed.profile : profile);
  const gameName = (id: string) => games.find((g) => g.id === id)?.name ?? "Silinmiş oyun";
  let outputs: Device[] = $state([]);
  let apps: RunningApp[] = $state([]);
  let newApp = $state("");
  let busy = $state(false);
  let now = $state(Date.now());
  let fps = $state<FpsStatus | null>(null);
  let fpsTest = $state<import("../types").FpsTest | null>(null);
  let fpsTesting = $state(false);

  /** "FPS'i dene": 6 sn ölçer, nerede takıldığını gösterir (oyun açıkken dene). */
  async function testFps() {
    fpsTesting = true;
    fpsTest = null;
    try {
      fpsTest = await api.fps.test();
      fps = await api.fps.status();
    } catch (e) {
      notify(String(e), "info");
    } finally {
      fpsTesting = false;
    }
  }

  /** Testin sonucunu tek cümleyle: sorun nerede. */
  function teshisYazisi(t: import("../types").FpsTest): string {
    if (!t.kurulu) return "Ölçüm aracı (PresentMon) kurulu değil: \"FPS ölçümünü aç\"a bas.";
    if (!t.grupta && !t.gorev) return "Windows izni yok: \"FPS ölçümünü aç\"a bas ve yönetici iznini onayla.";
    if (t.kare === 0)
      return t.ayrinti
        ? `Ölçüm başladı ama hiç kare gelmedi. Ayrıntı: ${t.ayrinti}`
        : `Ölçüm başladı ama hiç kare gelmedi${t.message ? ` (${t.message})` : ""}. Bilgisayarı yeniden başlatıp tekrar dene.`;
    const oyun = t.programlar[0];
    return `Çalışıyor: ${t.kare} kare geldi. En çok kare gönderen: ${oyun[0]} (${Math.round(oyun[1])} FPS).`;
  }
  let fpsBusy = $state(false);
  let oyunda = $state<OyundaDurum | null>(null);
  let borderless = $state<string[]>([]);
  let hatirlat = $state(getJson("gamemode.hatirlat", true));
  /** Panel açılınca: auto (oyuna göre) | interactive (fare hemen panelde) | glance (fare oyunda kalır). */
  let panelMode = $state(getJson<string>("panel.mode", "auto") === "interactive" ? "interactive" : "auto");
  /** Fare oyundayken panele geçiren tuş. */
  let panelGrab = $state(getJson<string>("panel.grab", "middle"));

  async function setBorderless(exe: string, on: boolean) {
    if (!exe) return;
    try {
      borderless = await api.borderless.set(exe, on);
      if (on) notify(`${exe}: oyunu Pencereli modda aç, GMID kenarlıksız tam ekran yapar`, "check");
    } catch (e) {
      notify(String(e), "info");
    }
  }

  async function setupFps() {
    fpsBusy = true;
    try {
      fps = await api.fps.setup();
      notify(fps.relogin ? "İzin verildi · Windows oturumunu bir kez kapatıp aç" : "FPS ölçümü hazır: panelde FPS görünür", "check");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      fpsBusy = false;
    }
  }

  onMount(() => {
    void api.gamemode.status().then((s) => (status = s)).catch(() => {});
    void api.audio.state().then((s) => (outputs = s.outputs)).catch(() => {});
    void api.games.runningApps().then((a) => (apps = a)).catch(() => {});
    void api.games.list().then((g) => (games = g.filter((x) => x.source !== "archive"))).catch(() => {});
    void api.fps.status().then((s) => (fps = s)).catch(() => {});
    void api.borderless.list().then((b) => (borderless = b)).catch(() => {});
    const stop = on<GameModeStatus>("gamemode", (s) => (status = s));
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => {
      clearInterval(timer);
      void stop.then((f) => f());
    };
  });

  function save() {
    void setJson("gamemode.profile", $state.snapshot(profile));
    void setJson("gamemode.profiles", $state.snapshot(named));
  }
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  const saveSoon = () => (clearTimeout(saveTimer), (saveTimer = setTimeout(save, 400)));

  function addProfile() {
    const id = `p${Date.now().toString(36)}`;
    // Yeni profil Genel'in ayarlarıyla başlar; kendiliğinden açma Genel'den bağımsız açık gelir.
    named = [...named, { id, name: `Profil ${named.length + 1}`, games: [], profile: { ...$state.snapshot(profile), auto: true } }];
    sel = id;
    save();
  }
  function delProfile() {
    if (!selNamed) return;
    notify(`"${selNamed.name}" profili silindi`, "check");
    named = named.filter((n) => n.id !== sel);
    if (use === sel) void setJson("gamemode.use", (use = "auto"));
    sel = "default";
    save();
  }
  function addGame(id: string) {
    if (!selNamed || !id || selNamed.games.includes(id)) return;
    selNamed.games = [...selNamed.games, id];
    save();
  }

  async function toggle() {
    busy = true;
    try {
      status = await api.gamemode.set(!status.active, use === "auto" ? undefined : use);
    } catch (e) {
      notify(String(e), "info");
    } finally {
      busy = false;
    }
  }

  function addApp(exe: string) {
    const x = exe.trim().toLowerCase();
    if (!x) return;
    const name = x.endsWith(".exe") ? x : `${x}.exe`;
    if (!cur.closeApps.includes(name)) cur.closeApps = [...cur.closeApps, name];
    newApp = "";
    save();
  }

  const reasonText = $derived(status.reason === "auto" ? "oyun açıldığı için kendiliğinden" : "elle açıldı");
</script>

<div class="gm">
  <section class="panel hero" class:on={status.active}>
    <div class="htx">
      <span class="badge">{status.active ? "Açık" : "Kapalı"}</span>
      <h2>Oyun Modu</h2>
      <p class="sub">
        {#if status.active}
          {reasonText}{status.profile ? ` · ${status.profile} profili` : ""}{status.since ? ` · ${ago(status.since, now)}` : ""}. Kapatınca güç planı, ses çıkışı ve mikrofon kilidi
          eski haline döner.
        {:else}
          Tek tıkla oyuna hazırlan: güç planı yüksek performansa geçer, kulaklığa geçilir, mikrofon kilitlenir, ses modelleri bellekten çıkar.
          Kısayol: <b>Ctrl+Alt+O</b>.
        {/if}
      </p>
      {#if named.length && !status.active}
        <label class="use">
          <span class="sub small">Elle açınca</span>
          <select value={use} onchange={(e) => void setJson("gamemode.use", (use = e.currentTarget.value))} aria-label="Elle açınca profil">
            <option value="auto">Açık oyuna göre</option>
            <option value="default">Genel</option>
            {#each named as n (n.id)}<option value={n.id}>{n.name}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
    <!-- Araba çalıştırma düğmesi: çevresinde devir göstergesi; açılınca çizgiler sırayla yanar. -->
    <div class="kadran" class:on={status.active}>
      <svg viewBox="0 0 200 200" aria-hidden="true">
        {#each Array(31) as _, i (i)}
          <line x1="100" y1="8" x2="100" y2={i % 5 ? 16 : 22} transform="rotate({-135 + i * 9} 100 100)" class:kirmizi={i > 24} style:--i={i} />
        {/each}
      </svg>
      <button class="big" class:on={status.active} onclick={toggle} disabled={busy}>
        <Icon name="bolt" size={26} />{status.active ? "Kapat" : "Çalıştır"}
        <span class="lamba"></span>
      </button>
    </div>
  </section>

  <SesModelleri mod={status} />

  <Oyunda bind:d={oyunda} />

  <Hekim />

  <FpsEtki onkuruldu={(s) => (fps = s)} onhafif={(d) => (oyunda = d)} />

  <section class="panel">
    <h3 class="h2"><Icon name="gear" />Açılınca ne olsun?</h3>
    <div class="profs" role="tablist" aria-label="Profiller">
      <button class="prof" role="tab" aria-selected={sel === "default"} class:on={sel === "default"} onclick={() => (sel = "default")}>Genel</button>
      {#each named as n (n.id)}
        <button class="prof" role="tab" aria-selected={sel === n.id} class:on={sel === n.id} onclick={() => (sel = n.id)}>{n.name || "Adsız"}</button>
      {/each}
      <button class="prof add" onclick={addProfile}><Icon name="plus" size={13} />Yeni profil</button>
    </div>
    {#if selNamed}
      <div class="line">
        <div><b>Profil adı</b><span class="sub small">Ör. "Valorant" ya da "Steam oyunları".</span></div>
        <div class="row">
          <input value={selNamed.name} maxlength="40" aria-label="Profil adı" oninput={(e) => selNamed && ((selNamed.name = e.currentTarget.value), saveSoon())} />
          <button class="btn ghost sm del" onclick={delProfile}><Icon name="trash" size={14} />Sil</button>
        </div>
      </div>
      <div class="line col">
        <div><b>Hangi oyunlarda?</b><span class="sub small">Bu oyunlardan biri açıkken Oyun Modu bu profille açılır; diğer oyunlarda Genel kullanılır.</span></div>
        <div class="chips">
          {#each selNamed.games as g (g)}
            <span class="chip">{gameName(g)}<button title="Çıkar" onclick={() => selNamed && ((selNamed.games = selNamed.games.filter((x) => x !== g)), save())}><Icon name="x" size={12} /></button></span>
          {:else}
            <span class="sub small">Henüz oyun yok</span>
          {/each}
        </div>
        <div class="row">
          <select onchange={(e) => (addGame(e.currentTarget.value), (e.currentTarget.value = ""))} aria-label="Kütüphaneden oyun ekle">
            <option value="">Kütüphaneden oyun ekle…</option>
            {#each games.filter((g) => !selNamed?.games.includes(g.id)) as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
          </select>
        </div>
      </div>
    {:else}
      <p class="sub small">Genel ayarlar: profili olmayan oyunlarda kullanılır.<Bilgi>Bir oyunda farklı davranması için (ör. Steam oyununda Steam kapanmasın) yeni profil ekle.</Bilgi></p>
    {/if}
    <div class="line">
      <div><b>{selNamed ? "Bu oyunlar açılınca kendiliğinden" : "Oyun açılınca kendiliğinden"}</b><span class="sub small">{selNamed ? "Profildeki oyunlardan biri açılınca Oyun Modu bu profille açılır, oyun kapanınca kapanır." : "Kütüphanendeki bir oyun açılınca Oyun Modu açılır, son oyun kapanınca kapanır."}</span></div>
      <Switch label="Kendiliğinden" checked={cur.auto} onchange={(v) => ((cur.auto = v), save())} />
    </div>
    <div class="line">
      <div><b>Güç planı: Yüksek performans</b><span class="sub small">İşlemci hız düşürmez. Önceki planın hatırlanır, kapatınca geri döner.</span></div>
      <Switch label="Güç planı" checked={cur.power} onchange={(v) => ((cur.power = v), save())} />
    </div>
    <div class="line">
      <div><b>Ses çıkışı</b><span class="sub small">Oyunda bu cihaza geç (ör. kulaklık); kapatınca önceki cihaza döner.</span></div>
      <select value={cur.output ?? ""} onchange={(e) => ((cur.output = e.currentTarget.value || null), save())} aria-label="Ses çıkışı">
        <option value="">Değiştirme</option>
        {#each outputs as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
      </select>
    </div>
    <div class="line">
      <div><b>Mikrofon seviyesi kilidi</b><span class="sub small">Discord ya da oyun mikrofonunu kısamasın.</span></div>
      <Switch label="Mikrofon kilidi" checked={cur.micLock} onchange={(v) => ((cur.micLock = v), save())} />
    </div>
    <div class="line">
      <div><b>Sessiz</b><span class="sub small">GMID'in uyarı sesleri ve Windows bildirimleri susar; ekran göstergesi kalır.</span></div>
      <Switch label="Sessiz" checked={cur.quiet} onchange={(v) => ((cur.quiet = v), save())} />
    </div>
    <div class="line">
      <div><b>Hareketli arka planı durdur</b><span class="sub small">GMID'in video/GIF arka planı ekran kartını yormasın.</span></div>
      <Switch label="Arka plan" checked={cur.stopBackground} onchange={(v) => ((cur.stopBackground = v), save())} />
    </div>
    <div class="line">
      <div><b>Ses modellerini bellekten çıkar</b><span class="sub small">Ekran kartının belleği oyuna kalır; oyunda ilk sesle yazma birkaç saniye bekletir.</span></div>
      <Switch label="Ses modelleri" checked={cur.modeller} onchange={(v) => ((cur.modeller = v), save())} />
    </div>
    <div class="line col">
      <div><b>Kapatılacak uygulamalar</b><span class="sub small">Oyun Modu açılınca kapanır (kaydetmen gereken bir şey varsa sorarlar). Kapatınca yeniden açılmaz.</span></div>
      <div class="chips">
        {#each cur.closeApps as x (x)}
          <span class="chip">{x}<button title="Çıkar" onclick={() => ((cur.closeApps = cur.closeApps.filter((y) => y !== x)), save())}><Icon name="x" size={12} /></button></span>
        {:else}
          <span class="sub small">Hiçbiri</span>
        {/each}
      </div>
      <div class="row">
        <select onchange={(e) => (addApp(e.currentTarget.value), (e.currentTarget.value = ""))} aria-label="Açık uygulamalardan ekle">
          <option value="">Açık uygulamalardan seç…</option>
          {#each apps as a (a.path)}<option value={a.name}>{a.title} ({a.name})</option>{/each}
        </select>
        <input bind:value={newApp} placeholder="ya da adı: chrome.exe" onkeydown={(e) => e.key === "Enter" && addApp(newApp)} />
        <button class="btn ghost sm" onclick={() => addApp(newApp)}><Icon name="plus" size={14} />Ekle</button>
      </div>
    </div>
  </section>

  <section class="panel">
    <h3 class="h2"><Icon name="stage" />Oyun İçi Panel</h3>
    <p class="sub">
      Oyundayken <b>Ctrl+Shift+G</b>: Steam'deki Shift+Tab gibi oyunun üstünde yarı saydam bir panel açılır.<Bilgi>FPS, ses,
      uygulama sesleri, mikrofon, Oyun Modu, sayaç, oyuna not ve son klibin elinin altında. Oyuna hiçbir şey eklenmez
      (anti-cheat güvenli). Panelin oyunun üstünde görünmesi için oyun <b>kenarlıksız</b> ya da <b>pencereli</b>
      olmalı: “Tam ekran (özel)” modunda Windows hiçbir pencereyi oyunun üstünde göstermez ve oyun odak gidince küçülür.</Bilgi></p>
    <div class="line">
      <div><b>Oyuna girince hatırlat</b><span class="sub small">Oyun Modu kapalıysa sağ altta kısa bir bildirim, panelden nasıl açacağını söyler.</span></div>
      <Switch label="Oyuna girince hatırlat" checked={hatirlat} onchange={(v) => void setJson("gamemode.hatirlat", (hatirlat = v))} />
    </div>
    <div class="line">
      <div>
        <b>Panel açılınca fare</b>
        <span class="sub small">
          Odak gidince küçülen (özel tam ekran) oyunlarda fare oyunda kalır; panele geçmek için seçtiğin tuşa bas.
        </span>
      </div>
      <div class="row">
        <select value={panelMode} onchange={(e) => void setJson("panel.mode", (panelMode = e.currentTarget.value))} aria-label="Panel açılınca">
          <option value="auto">Kendiliğinden (önerilen)</option>
          <option value="interactive">Hemen panele geçsin</option>
        </select>
        <select value={panelGrab} onchange={(e) => void setJson("panel.grab", (panelGrab = e.currentTarget.value))} aria-label="Panele geçiren tuş">
          <option value="middle">Orta tuşla panele geç</option>
          <option value="left">Sol tıkla panele geç</option>
          <option value="off">Kapalı</option>
        </select>
      </div>
    </div>
    <div class="line col">
      <div>
        <b>Kenarlıksız tam ekran</b>
        <span class="sub small">
          Kendi kenarlıksız ayarı olmayan oyunlar (ör. Call of Duty 2, CS 1.6) için: oyunu <b>Pencereli</b> modda aç, GMID
          çerçevesini kaldırıp ekranı kaplatır.<Bilgi>Görüntü tam ekran gibi olur, panel Steam'deki gibi açılır. Panel bir oyunda
          açılamazsa o oyun buraya kendiliğinden eklenir.</Bilgi></span>
      </div>
      <div class="chips">
        {#each borderless as x (x)}
          <span class="chip">{x}<button title="Çıkar" onclick={() => setBorderless(x, false)}><Icon name="x" size={12} /></button></span>
        {:else}
          <span class="sub small">Henüz oyun yok</span>
        {/each}
      </div>
      <div class="row">
        <select onchange={(e) => (setBorderless(e.currentTarget.value, true), (e.currentTarget.value = ""))} aria-label="Açık oyunlardan ekle">
          <option value="">Açık oyunlardan seç…</option>
          {#each apps as a (a.path)}<option value={a.name}>{a.title} ({a.name})</option>{/each}
        </select>
      </div>
    </div>
    <div class="line">
      <div>
        <b>FPS ölçümü</b>
        <span class="sub small">
          {#if !fps}…
          {:else if fps.state === "ready" || fps.state === "running"}Hazır: panelde FPS görünür (Intel PresentMon, oyuna dokunmaz).
          {:else if fps.relogin}İzin verildi. Windows oturumunu bir kez <b>kapatıp aç</b> (ya da yeniden başlat), sonra FPS görünür.
          {:else if fps.state === "permission"}PresentMon kurulu ama Windows izni yok: bir kez yönetici izni gerekiyor.
          {:else if fps.state === "error"}{fps.message ?? "Ölçüm başlatılamadı"}. Yeniden kurmayı dene.
          {:else}Panelde FPS için küçük bir ölçüm aracı (Intel PresentMon, ~1 MB) kurulur ve bir kez yönetici izni istenir;
            oturumu kapatıp açmak gerekmez.
            RivaTuner (RTSS) açıksa ona gerek kalmaz.{/if}
        </span>
      </div>
      <div class="fps-dugmeler">
        {#if fps && fps.state !== "ready" && fps.state !== "running"}
          <button class="btn sm" disabled={fpsBusy} onclick={setupFps}><Icon name="bolt" size={14} />{fpsBusy ? "Kuruluyor…" : fps.relogin ? "Yeniden dene" : "FPS ölçümünü aç"}</button>
        {/if}
        <button class="btn ghost sm" disabled={fpsTesting} onclick={testFps} title="Oyun açıkken bas: 6 saniye ölçer, sorun nerede gösterir">{fpsTesting ? "Ölçülüyor… (6 sn)" : "FPS'i dene"}</button>
      </div>
    </div>
    {#if fpsTest}
      <div class="fps-sonuc" class:iyi={fpsTest.kare > 0}>
        <b>{teshisYazisi(fpsTest)}</b>
        {#if fpsTest.programlar.length}
          <ul>{#each fpsTest.programlar as [ad, f] (ad)}<li><span>{ad}</span><span class="tnum">{Math.round(f)} FPS</span></li>{/each}</ul>
        {/if}
        <span class="sub small">Araç: {fpsTest.kurulu ? "kurulu" : "yok"} · İzin: {fpsTest.grupta ? "grup (doğrudan)" : fpsTest.gorev ? "görev (yönetici)" : "yok"} · Durum: {fpsTest.state}. Çözemezsen bu kutunun ekran görüntüsünü at.</span>
      </div>
    {/if}
  </section>
</div>

<style>
  .fps-dugmeler { display: flex; gap: 8px; flex-wrap: wrap; justify-content: flex-end; }
  .fps-sonuc { display: flex; flex-direction: column; gap: 8px; padding: 12px 14px; border-radius: 12px; border: 1px solid rgba(224, 106, 106, 0.4); background: rgba(224, 106, 106, 0.06); }
  .fps-sonuc.iyi { border-color: rgba(80, 200, 120, 0.45); background: rgba(80, 200, 120, 0.06); }
  .fps-sonuc ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 3px; font-size: 13px; }
  .fps-sonuc li { display: flex; justify-content: space-between; gap: 10px; max-width: 360px; }
  .gm { display: flex; flex-direction: column; gap: 16px; max-width: 980px; margin: 0 auto; }
  .panel { display: flex; flex-direction: column; gap: 14px; }
  .hero { flex-direction: row; align-items: center; gap: 24px; padding: 24px; }
  .hero.on { border-color: var(--gold); background: linear-gradient(110deg, rgba(227, 194, 112, 0.14), transparent 60%); }
  .htx { flex: 1; display: flex; flex-direction: column; gap: 6px; }
  .htx h2 { margin: 0; font-family: var(--f-display); font-size: 26px; }
  .htx p { margin: 0; max-width: 620px; }
  .badge { align-self: flex-start; font-size: 12px; font-weight: 800; letter-spacing: 0.08em; text-transform: uppercase; padding: 3px 9px; border-radius: 999px; background: rgba(255, 255, 255, 0.07); color: var(--muted); }
  .hero.on .badge { background: var(--gold); color: #1b1608; }
  .kadran { position: relative; width: 190px; height: 190px; flex: none; display: grid; place-items: center; }
  .kadran > svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .kadran line { stroke: rgba(255, 255, 255, 0.16); stroke-width: 3; stroke-linecap: round; transition: stroke 0.12s calc(var(--i) * 22ms); }
  .kadran.on line { stroke: var(--gold); }
  .kadran.on line.kirmizi { stroke: #e0594a; }
  .lamba { width: 26px; height: 4px; border-radius: 4px; margin-top: 5px; background: rgba(255, 255, 255, 0.15); }
  .big.on .lamba { background: #3fae6a; box-shadow: 0 0 8px #3fae6a; }
  @media (prefers-reduced-motion: reduce) { .kadran line { transition: none; } }
  .big { position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; width: 124px; height: 124px; border-radius: 50%; border: 3px solid #5a5e66; box-shadow: inset 0 3px 10px rgba(255, 255, 255, 0.07), inset 0 -8px 16px rgba(0, 0, 0, 0.45), 0 0 0 6px #17191d, 0 8px 22px rgba(0, 0, 0, 0.5); background: radial-gradient(circle at 40% 30%, #30343b, #16181c); color: var(--text); font-weight: 800; font-size: 15px; transition: transform 0.15s, box-shadow 0.15s, background 0.15s; }
  .big:hover:not(:disabled) { transform: scale(1.04); border-color: var(--gold); }
  .big.on { color: var(--gold-glow); border-color: var(--gold); box-shadow: inset 0 -8px 16px rgba(0, 0, 0, 0.45), 0 0 0 6px #17191d, 0 0 38px rgba(227, 194, 112, 0.5); }
  .line { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .line > div:first-child { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1 1 260px; }
  .line.col { flex-direction: column; align-items: stretch; }
  .line.col > div:first-child { flex: none; }
  select, input { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; color: var(--text); max-width: 320px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .profs { display: flex; flex-wrap: wrap; gap: 6px; padding-bottom: 12px; border-bottom: 1px solid var(--line); }
  .prof { display: inline-flex; align-items: center; gap: 5px; padding: 7px 14px; border-radius: 999px; border: 1px solid var(--line-2); background: transparent; color: var(--muted); font-weight: 600; font-size: 13px; }
  .prof:hover { color: var(--text); border-color: var(--gold-dim); }
  .prof.on { background: rgba(227, 194, 112, 0.14); border-color: var(--gold); color: var(--gold-glow); }
  .prof.add { border-style: dashed; }
  .del:hover { color: var(--bad); border-color: var(--bad); }
  .use { display: flex; align-items: center; gap: 8px; margin-top: 4px; }
  .chip { display: inline-flex; align-items: center; gap: 6px; }
  .chip button { border: 0; background: none; color: var(--muted); padding: 7px; margin: -7px -9px -7px -5px; display: grid; }
  .chip button:hover { color: var(--bad); }
  @media (max-width: 640px) {
    .hero { flex-direction: column; align-items: stretch; }
    .big { align-self: center; }
  }
</style>
