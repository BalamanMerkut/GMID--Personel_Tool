<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Takip ettiğim oyunlar: her oyunun son 3 resmi duyurusu (Steam). Yenisi gelince bildirim.
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount } from "svelte";
  import { api } from "../api";
  import { debounce, on } from "../bus";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import type { Followed, FollowUpdate, Game, StoreHit } from "../types";

  let list = $state<Followed[]>([]);
  let games = $state<Game[]>([]);
  let loaded = $state(false);
  let refreshing = $state(false);
  let adding = $state<number | null>(null);
  let term = $state("");
  let hits = $state<StoreHit[]>([]);
  let searching = $state(false);
  let now = $state(Date.now());

  const KINDS: Record<FollowUpdate["kind"], { label: string; icon: IconName }> = {
    patch: { label: "Güncelleme", icon: "refresh" },
    drops: { label: "Drops", icon: "gift" },
    season: { label: "Sezon", icon: "trophy" },
    news: { label: "Duyuru", icon: "bell" },
  };

  const load = () =>
    void api.games
      .follow()
      .then((l) => ((list = l), (loaded = true)))
      .catch(() => (loaded = true));
  onMount(() => {
    load();
    void api.games.list().then((g) => (games = g)).catch(() => {});
    const stop = on("follow-changed", debounce(load, 100));
    const t = setInterval(() => (now = Date.now()), 60_000);
    return () => {
      clearInterval(t);
      void stop.then((f) => f());
    };
  });

  /** Kütüphanedeki Steam oyunlarından henüz takip edilmeyenler. */
  const suggest = $derived(
    games
      .filter((g) => g.inLibrary && g.steamAppid && !list.some((f) => f.appid === g.steamAppid))
      .sort((a, b) => b.platformMinutes - a.platformMinutes)
      .slice(0, 8),
  );

  async function add(appid: number, name: string) {
    adding = appid;
    try {
      list = await api.games.followAdd(appid, name);
      term = "";
      hits = [];
      const f = list.find((x) => x.appid === appid);
      if (f?.error) notify(`Duyurular alınamadı: ${f.error}`, "info");
    } catch (e) {
      notify(String(e), "info");
    } finally {
      adding = null;
    }
  }
  async function remove(f: Followed) {
    list = await api.games.followRemove(f.appid).catch(() => list);
    notify(`${f.name} takipten çıkarıldı`, "check");
  }
  async function refresh() {
    refreshing = true;
    try {
      list = await api.games.followRefresh();
    } finally {
      refreshing = false;
    }
  }

  const search = debounce(async (q: string) => {
    if (q.trim().length < 2) {
      hits = [];
      return;
    }
    searching = true;
    try {
      hits = (await api.games.storeSearch(q)).filter((h) => !list.some((f) => f.appid === h.appid)).slice(0, 6);
    } catch {
      hits = [];
    } finally {
      searching = false;
    }
  }, 350);

  const header = (appid: number) => `https://cdn.cloudflare.steamstatic.com/steam/apps/${appid}/header.jpg`;
  const dateText = (s: number) => new Date(s * 1000).toLocaleDateString("tr-TR", { day: "numeric", month: "long" });
</script>

<div class="fw">
  <section class="panel add">
    <div class="spread">
      <h3 class="h2"><Icon name="plus" />Oyun takip et</h3>
      {#if list.length}
        <button class="btn ghost sm" disabled={refreshing} onclick={refresh}><Icon name="refresh" size={14} />{refreshing ? "Denetleniyor…" : "Şimdi denetle"}</button>
      {/if}
    </div>
    <div class="searchbox">
      <Icon name="search" size={16} />
      <input bind:value={term} oninput={() => search(term)} placeholder="Steam'de oyun ara: Rust, Counter-Strike 2, Apex Legends…" aria-label="Oyun ara" />
      {#if searching}<span class="sub small">aranıyor…</span>{/if}
    </div>
    {#if hits.length}
      <div class="hits">
        {#each hits as h (h.appid)}
          <button class="hit" disabled={adding !== null} onclick={() => add(h.appid, h.name)}>
            {#if h.image}<img src={h.image} alt="" loading="lazy" />{/if}
            <span>{h.name}</span>
            <Icon name={adding === h.appid ? "refresh" : "plus"} size={14} />
          </button>
        {/each}
      </div>
    {/if}
    {#if suggest.length}
      <div class="sugg">
        <span class="sub small">Kütüphanenden:</span>
        {#each suggest as g (g.id)}
          <button class="chip" disabled={adding !== null} onclick={() => g.steamAppid && add(g.steamAppid, g.name)}><Icon name="plus" size={12} />{g.name}</button>
        {/each}
      </div>
    {/if}
    <p class="sub small">
      Her oyunun yalnız geliştiricisinin kendi duyuruları gelir: yama notları, Twitch/Kick Drops, sezon ve battle pass.<Bilgi>Oyun
      başına son 3 duyuru tutulur; yenisi gelince Windows bildirimi çıkar (4 saatte bir denetlenir). Şimdilik yalnız Steam'de
      sayfası olan oyunlar (Valorant, Fortnite, LoL gibi Steam dışı oyunlar sonraki adımda).</Bilgi></p>
  </section>

  {#if loaded && !list.length}
    <section class="panel empty">
      <Icon name="bell" size={28} />
      <b>Henüz takip ettiğin oyun yok</b>
      <span class="sub small">Yukarıdan ara ya da kütüphanendeki bir oyuna bas.</span>
    </section>
  {/if}

  <div class="grid">
    {#each list as f (f.appid)}
      <article class="game">
        <header style:background-image={`url(${header(f.appid)})`}>
          <div class="shade">
            <b>{f.name}</b>
            <span class="sub small">{f.checked ? `denetlendi ${ago(f.checked, now)}` : "denetleniyor…"}</span>
          </div>
          <button class="rm" title="Takipten çıkar" onclick={() => remove(f)}><Icon name="x" size={14} /></button>
        </header>
        <div class="ups">
          {#each f.updates as u (u.gid)}
            {@const k = KINDS[u.kind] ?? KINDS.news}
            <button class="up" onclick={() => u.url && api.openUrl(u.url)} title="Duyurunun tamamını aç">
              <div class="uh">
                <span class="kind {u.kind}"><Icon name={k.icon} size={12} />{k.label}</span>
                <span class="sub small">{dateText(u.date)}</span>
              </div>
              <b class="ut">{u.title}</b>
              {#if u.summary}<span class="us sub small">{u.summary}</span>{/if}
            </button>
          {:else}
            <p class="sub small">{f.error ? `Duyurular alınamadı: ${f.error}` : f.checked ? "Duyuru bulunamadı." : "Duyurular getiriliyor…"}</p>
          {/each}
        </div>
      </article>
    {/each}
  </div>
</div>

<style>
  .fw { display: flex; flex-direction: column; gap: 16px; max-width: 1400px; margin: 0 auto; }
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .spread { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .searchbox { display: flex; align-items: center; gap: 10px; padding: 0 14px; border-radius: 12px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--muted); }
  .searchbox:focus-within { border-color: var(--gold-dim); }
  .searchbox input { flex: 1; min-width: 0; border: 0; background: none; padding: 11px 0; color: var(--text); outline: none; }
  .hits { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 8px; }
  .hit { display: flex; align-items: center; gap: 10px; padding: 6px 10px 6px 6px; border-radius: 10px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.02); color: var(--text); text-align: left; }
  .hit:hover:not(:disabled) { border-color: var(--gold); }
  .hit img { width: 72px; height: 27px; object-fit: cover; border-radius: 5px; flex: none; }
  .hit span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sugg { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .chip { display: inline-flex; align-items: center; gap: 5px; }
  .empty { align-items: center; text-align: center; padding: 36px; color: var(--muted); }

  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(360px, 1fr)); gap: 16px; align-items: start; }
  .game { border-radius: 16px; border: 1px solid var(--line-2); background: var(--coal); overflow: hidden; display: flex; flex-direction: column; }
  header { position: relative; aspect-ratio: 460 / 160; background: var(--coal-2) center / cover no-repeat; }
  .shade { position: absolute; inset: auto 0 0 0; padding: 30px 14px 10px; display: flex; flex-direction: column; gap: 2px; background: linear-gradient(transparent, rgba(10, 11, 13, 0.92)); }
  .shade b { font-size: 17px; text-shadow: 0 1px 6px rgba(0, 0, 0, 0.6); }
  .rm { position: absolute; top: 8px; right: 8px; width: 28px; height: 28px; display: grid; place-items: center; border-radius: 50%; border: 0; background: rgba(0, 0, 0, 0.55); color: #fff; opacity: 0; transition: opacity 0.15s; }
  .game:hover .rm, .rm:focus-visible { opacity: 1; }
  .rm:hover { background: var(--bad); }
  .ups { display: flex; flex-direction: column; padding: 6px; }
  .up { display: flex; flex-direction: column; gap: 4px; padding: 10px; border: 0; border-radius: 10px; background: none; text-align: left; color: var(--text); }
  .up:hover { background: rgba(255, 255, 255, 0.04); }
  .up + .up { border-top: 1px solid var(--line); border-radius: 0 0 10px 10px; }
  .uh { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .kind { display: inline-flex; align-items: center; gap: 4px; font-size: 12px; font-weight: 700; padding: 2px 8px; border-radius: 999px; background: rgba(255, 255, 255, 0.06); color: var(--muted); }
  .kind.patch { color: #8fb8ff; background: rgba(143, 184, 255, 0.12); }
  .kind.drops { color: #c79bff; background: rgba(169, 112, 255, 0.14); }
  .kind.season { color: var(--gold-glow); background: rgba(227, 194, 112, 0.14); }
  .ut { font-size: 14px; }
  .us { display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .ups > p { padding: 10px; margin: 0; }
</style>
