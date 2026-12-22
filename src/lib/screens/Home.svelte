<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, formatSize, type AppInfo } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import { community, joinDiscord } from "../community.svelte";
  import type { IconName } from "../icons";
  import { ago, relative, when } from "../time";
  import type { NoteSummary, Reminder, Server, ServerStatus } from "../types";
  import { downloads, isActive } from "../downloads.svelte";

  let { info, onnavigate }: { info: AppInfo | null; onnavigate: (id: string) => void } = $props();

  const now = new Date();
  const hour = now.getHours();
  const greeting = hour < 6 ? "İyi geceler" : hour < 12 ? "Günaydın" : hour < 18 ? "İyi günler" : "İyi akşamlar";
  const today = now.toLocaleDateString("tr-TR", { weekday: "long", day: "numeric", month: "long" });

  // Malikânenin odaları: uygulamanın keyif bölümlerine büyük kapılar (her biri bir oda gibi).
  const ODALAR: { id: string; ad: string; alt: string; simge: IconName; renk: string }[] = [
    { id: "salon", ad: "Oyun Masaları", alt: "Poker, okey, emlak, Malikânem", simge: "dice", renk: "#1f6b46" },
    { id: "films", ad: "Sinema Odası", alt: "Film & dizi arşivi, puanlar", simge: "film", renk: "#7a2433" },
    { id: "media", ad: "Müzik Odası", alt: "Şarkıların ve listelerin", simge: "headphones", renk: "#4b3a8c" },
    { id: "feed", ad: "Şömine Başı", alt: "Arkadaşlar ne oynuyor, ne izliyor", simge: "sparkle", renk: "#9a5a1c" },
    { id: "library", ad: "Kütüphane", alt: "Oyunların, oturumların", simge: "library", renk: "#2b4f86" },
    { id: "football", ad: "Futbol Kulübü", alt: "Maçlar, canlı skor", simge: "trophy", renk: "#1d7a72" },
  ];
  const lastBackup = $derived(info?.backups[0]);

  let reminders: Reminder[] = $state([]);
  let notes: NoteSummary[] = $state([]);
  let servers: Server[] = $state([]);
  let statuses: Record<string, ServerStatus> = $state({});
  const dlRecent = $derived(
    downloads.list.filter((d) => isActive(d) || (d.status === "done" && d.finishedAt && Date.now() - d.finishedAt < 86_400_000)).slice(0, 4),
  );
  const liveServers = $derived(
    servers
      .filter((s) => s.remote || statuses[s.id]?.state === "online")
      .sort((a, b) => (statuses[b.id]?.info?.players ?? -1) - (statuses[a.id]?.info?.players ?? -1))
      .slice(0, 4),
  );

  const oyunda = $derived(Object.values(statuses).reduce((a, x) => a + (x.state === "online" ? (x.info?.players ?? 0) : 0), 0));
  const oda_bilgi = $derived<Record<string, string>>({
    library: oyunda ? `${oyunda} kişi sunucularda oyunda` : "",
  });

  async function load() {
    const [r, n] = await Promise.all([api.reminders.list(), api.notes.list(false)]);
    reminders = r.filter((x) => !x.done).slice(0, 3);
    notes = n.slice(0, 3);
  }

  async function loadServers() {
    servers = await api.servers.list();
    // Topluluk listesi ilk açılışta da gelsin (kısa sürede tekrar indirilmez).
    servers = (await api.servers.sync(false)).servers;
    let list = await api.servers.cached();
    // Sunucular ekranına hiç girilmediyse bir kez sor.
    if (!list.length && servers.length) list = await api.servers.query();
    statuses = Object.fromEntries(list.map((s) => [s.id, s]));
  }

  onMount(() => {
    void load();
    void loadServers().catch(console.error);
    const stops = [on("reminders-changed", load), on("notes-changed", load)];
    return () => stops.forEach((s) => void s.then((f) => f()));
  });
</script>

<div class="home">
  <div class="hello">
    <svg class="kale" viewBox="0 0 240 120" aria-hidden="true"><path d="M10 118V62h14V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h12V26l14-16 14 16v36h12V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h14v56Z" /><path class="kapi" d="M108 118V92a12 12 0 0 1 24 0v26Z" /></svg>
    <div class="selam">
      <p class="sub date">{today}</p>
      <h2>{greeting}, <em>malikâne sakini</em>.</h2>
      <p class="sub small">Kapılar açık, şömine yanıyor. Bugün ne yapalım?</p>
    </div>
    <div class="row">
      {#if community.discord}<button class="btn ghost" onclick={joinDiscord}><Icon name="discord" />GMID Discord</button>{/if}
      <button class="btn ghost" onclick={() => api.notes.openQuick()}><Icon name="note" />Hızlı not</button>
      <button class="btn" onclick={() => onnavigate("reminders")}><Icon name="bell" />Hatırlatıcı kur</button>
    </div>
  </div>

  <nav class="odalar" aria-label="Malikânenin odaları">
    {#each ODALAR as o (o.id)}
      <button class="oda" style:--renk={o.renk} onclick={() => onnavigate(o.id)}>
        <span class="simge"><Icon name={o.simge} size={26} /></span>
        <span class="tx"><b>{o.ad}</b><span>{oda_bilgi[o.id] || o.alt}</span></span>
        <span class="ok"><Icon name="chevr" size={16} /></span>
      </button>
    {/each}
  </nav>

  <div class="grid">
    <div class="col">
      <section class="panel">
        <div class="spread">
          <h3 class="h2"><Icon name="bell" />Yaklaşan hatırlatıcılar</h3>
          <button class="link" onclick={() => onnavigate("reminders")}>Tümü</button>
        </div>
        {#each reminders as r (r.id)}
          <div class="li" class:hot={r.notified}>
            <span class="t">{r.title}</span>
            <span class="m tnum">{when(r.dueAt)} · {relative(r.dueAt)}</span>
          </div>
        {:else}
          <p class="sub small">Yaklaşan hatırlatıcı yok.</p>
        {/each}
      </section>

      <section class="panel">
        <div class="spread">
          <h3 class="h2"><Icon name="note" />Son notlar</h3>
          <button class="link" onclick={() => onnavigate("notes")}>Tümü</button>
        </div>
        {#each notes as n (n.id)}
          <button class="li note" onclick={() => onnavigate("notes")}>
            <span class="t">{n.title || "Başlıksız not"}</span>
            <span class="m">{ago(n.updatedAt)}</span>
          </button>
        {:else}
          <p class="sub small">Henüz not yok. <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>N</kbd> ile her yerden yazabilirsin.</p>
        {/each}
      </section>
    </div>

    <div class="col">
      <section class="panel">
        <div class="spread">
          <h3 class="h2"><Icon name="download" />İndirmeler</h3>
          <button class="link" onclick={() => onnavigate("videos")}>Video İndirici</button>
        </div>
        {#each dlRecent as d (d.id)}
          {@const pct = Math.round((downloads.live[d.id]?.progress ?? d.progress) * 100)}
          <button class="li note" onclick={() => onnavigate("videos")}>
            <span class="t">{d.title}</span>
            <span class="m tnum">{d.status === "done" ? "indi ✓" : d.status === "queued" ? "sırada" : d.status === "error" ? "hata" : d.status === "paused" ? "duraklatıldı" : `%${pct}`}</span>
          </button>
        {:else}
          <p class="sub small">Devam eden indirme yok. Bir video bağlantısını <button class="link inl" onclick={() => onnavigate("videos")}>Video İndirici</button>'ye yapıştır.</p>
        {/each}
      </section>

      {#if servers.length}
        <section class="panel">
          <div class="spread">
            <h3 class="h2"><Icon name="server" />Sunucular</h3>
            <button class="link" onclick={() => onnavigate("servers")}>Tümü</button>
          </div>
          {#each liveServers as s (s.id)}
            {@const st = statuses[s.id]}
            <button class="li note" onclick={() => onnavigate("servers")}>
              <span class="dot {st?.state ?? ''}"></span>
              <span class="t">{s.name}</span>
              <span class="m tnum">
                {#if st?.state === "online" && st.info}{st.info.players}/{st.info.maxPlayers} oyuncu{:else if st?.state === "offline"}kapalı{:else}…{/if}
              </span>
            </button>
          {:else}
            <p class="sub small">Şu an açık sunucu yok.</p>
          {/each}
        </section>
      {/if}

      <section class="panel">
        <h3 class="h2"><Icon name="keyboard" />Her yerden çalışan kısayollar</h3>
        <ul class="keys">
          <li><span>Kulaklık ↔ hoparlör</span><span><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>A</kbd></span></li>
          <li><span>Mikrofonu sessize al</span><span><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>M</kbd></span></li>
          <li><span>Mikrofon kilidi</span><span><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>L</kbd></span></li>
          <li><span>Hızlı not</span><span><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>N</kbd></span></li>
        </ul>
        <button class="link" onclick={() => onnavigate("settings/kisayollar")}>Kısayolları değiştir →</button>
      </section>

      <section class="panel">
        <h3 class="h2"><Icon name="folder" />Veri klasörün</h3>
        <div class="path">{info?.dataDir ?? "…"}</div>
        <div class="spread">
          <span class="sub small tnum">
            Veritabanı {info ? formatSize(info.dbSize) : "…"}{#if lastBackup} · son yedek {lastBackup.created}{/if}
          </span>
          <button class="btn ghost" onclick={() => api.openDataFolder()}><Icon name="folder" />Aç</button>
        </div>
      </section>

      <section class="panel">
        <h3 class="h2"><Icon name="info" />Bilmekte fayda var</h3>
        <ul class="tips">
          <li>Pencereyi kapatınca GMID Tool <b>tepside</b> (saatin yanında) çalışmaya devam eder; hatırlatıcılar ve sayaçlar yine çalar.</li>
          <li>Bir notu <b>masaüstüne yapıştırabilirsin</b>: her zaman üstte duran küçük bir not olur.</li>
          <li>Windows açılınca kendiliğinden başlaması için: <button class="link" onclick={() => onnavigate("settings")}>Kontrol Odası → Başlangıç</button></li>
        </ul>
      </section>
    </div>
  </div>
</div>

<style>
  .home { display: flex; flex-direction: column; gap: 20px; max-width: 1400px; margin: 0 auto; }
  .hello {
    position: relative; overflow: hidden; display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap;
    padding: 26px 28px; border-radius: 20px; border: 1px solid rgba(227, 194, 112, 0.28);
    background: radial-gradient(ellipse at 12% 120%, rgba(227, 150, 60, 0.22), transparent 55%), linear-gradient(120deg, #1a2742, #15181e 60%);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04), 0 14px 34px rgba(0, 0, 0, 0.35);
  }
  .hello .kale { position: absolute; right: 30%; bottom: -6px; width: min(300px, 32%); fill: rgba(227, 194, 112, 0.05); pointer-events: none; }
  .hello .kale .kapi { fill: rgba(240, 180, 90, 0.09); }
  .selam, .hello .row { position: relative; }
  .selam { display: flex; flex-direction: column; gap: 4px; }
  .odalar { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  @media (max-width: 1000px) { .odalar { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .oda {
    position: relative; overflow: hidden; display: flex; align-items: center; gap: 12px; padding: 16px; border-radius: 16px; text-align: left; cursor: pointer;
    border: 1px solid rgba(255, 255, 255, 0.07); color: var(--text);
    background: linear-gradient(135deg, color-mix(in srgb, var(--renk) 55%, #14161a), #16181d 75%);
    transition: transform 0.16s, border-color 0.16s, box-shadow 0.16s;
  }
  .oda::after { content: ""; position: absolute; inset: 0; background: radial-gradient(circle at 0% 0%, rgba(255, 255, 255, 0.09), transparent 55%); pointer-events: none; }
  .oda:hover { transform: translateY(-2px); border-color: rgba(227, 194, 112, 0.55); box-shadow: 0 10px 24px rgba(0, 0, 0, 0.4), 0 0 0 1px rgba(227, 194, 112, 0.2); }
  .oda .simge { width: 48px; height: 48px; flex: none; display: grid; place-items: center; border-radius: 14px; color: var(--gold-glow); background: rgba(0, 0, 0, 0.28); box-shadow: inset 0 0 0 1px rgba(227, 194, 112, 0.25); }
  .oda .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .oda b { font-family: var(--f-display); font-size: 15.5px; }
  .oda .tx span { font-size: 12.5px; color: rgba(233, 236, 241, 0.7); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .oda .ok { color: var(--muted); opacity: 0; transform: translateX(-4px); transition: opacity 0.16s, transform 0.16s; }
  .oda:hover .ok { opacity: 1; transform: none; color: var(--gold); }
  .date { text-transform: capitalize; }
  h2 { font-family: var(--f-display); font-weight: 800; font-size: clamp(22px, 2.6vw, 30px); margin: 0; text-wrap: balance; }
  h2 em { font-style: normal; color: var(--gold); }
  .grid { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(300px, 1fr); gap: 16px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .panel { display: flex; flex-direction: column; gap: 10px; }
  .li { display: flex; justify-content: space-between; gap: 12px; padding: 9px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); border: 1px solid transparent; text-align: left; width: 100%; }
  .li.note:hover { border-color: var(--gold-dim); }
  .li.hot { border-color: rgba(227, 194, 112, 0.45); background: rgba(227, 194, 112, 0.07); }
  .li .t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--dim); align-self: center; flex: none; }
  .dot.online { background: var(--good); box-shadow: 0 0 8px rgba(92, 192, 138, 0.6); }
  .dot.offline { background: var(--bad); }
  .li .m { color: var(--muted); font-size: 12px; white-space: nowrap; }
  .keys { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .keys li { display: flex; justify-content: space-between; align-items: center; gap: 10px; color: var(--muted); }
  .keys li span:last-child { display: flex; gap: 3px; }
  kbd { font-family: var(--f-body); font-size: 11px; font-weight: 600; padding: 1px 6px; border-radius: 5px; background: var(--coal); border: 1px solid var(--line-2); color: var(--text); }
  .tips { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 8px; color: var(--muted); }
  .tips b { color: var(--text); font-weight: 600; }
  .link { border: 0; background: none; padding: 0; color: var(--teal); font-weight: 600; align-self: flex-start; }
  .link:hover { color: var(--neon); }
  .link.inl { display: inline; }
  @media (max-width: 1100px) { .grid { grid-template-columns: minmax(0, 1fr); } }
</style>
