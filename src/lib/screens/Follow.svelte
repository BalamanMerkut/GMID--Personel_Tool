<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Takip ettiğim oyunlar: her oyunun son 3 resmi duyurusu (Steam; LoL ve VALORANT Riot'tan, Fortnite oyun içinden).
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount, tick } from "svelte";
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

  /** Steam'de olmayanlar (kimlikler `follow.rs` ile aynı). */
  const OZEL = [
    { appid: 2, name: "VALORANT", renk: "#ff4655", zemin: "#2a0f16", keys: "valorant valo riot" },
    { appid: 1, name: "League of Legends", renk: "#c8a45d", zemin: "#0c1a2b", keys: "lol league of legends riot" },
    { appid: 3, name: "Fortnite", renk: "#8f6bff", zemin: "#1b1236", keys: "fortnite epic battle royale" },
  ];
  const ozelMi = (appid: number) => OZEL.find((o) => o.appid === appid);
  const ozelOneri = $derived(
    OZEL.filter((o) => !list.some((f) => f.appid === o.appid) && (term.trim().length < 2 || o.keys.includes(term.trim().toLocaleLowerCase("tr").replace("ı", "i")))),
  );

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
      // Yeni kart listenin sonunda: görünür yere kaydırılır.
      await tick();
      document.querySelector(`[data-oyun="${appid}"]`)?.scrollIntoView({ behavior: "smooth", block: "nearest" });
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

  const kapak = (f: Followed) => {
    const o = ozelMi(f.appid);
    if (!o) return `url(https://cdn.cloudflare.steamstatic.com/steam/apps/${f.appid}/header.jpg)`;
    const g = f.updates.find((u) => u.image)?.image;
    return `${g ? `url("${g}"), ` : ""}linear-gradient(120deg, ${o.zemin}, ${o.renk}55)`;
  };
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
      <input bind:value={term} oninput={() => search(term)} placeholder="Oyun ara: Rust, Counter-Strike 2, Valorant…" aria-label="Oyun ara" />
      {#if searching}<span class="sub small">aranıyor…</span>{/if}
    </div>
    {#if loaded && ozelOneri.length}
      <div class="ozel">
        {#each ozelOneri as o (o.appid)}
          <button style:--r={o.renk} style:--z={o.zemin} disabled={adding !== null} onclick={() => add(o.appid, o.name)}>
            <b>{o.name}</b><span><Icon name={adding === o.appid ? "refresh" : "plus"} size={13} />{adding === o.appid ? "Getiriliyor" : "Takip et"}</span>
          </button>
        {/each}
      </div>
    {/if}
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
      başına son 3 duyuru tutulur (biri hep en son yama notu); yenisi gelince Windows bildirimi çıkar, 4 saatte bir denetlenir.
      Steam oyunları Steam'den, Valorant ve LoL Riot'un Türkçe haber sayfasından (espor hariç) gelir. Fortnite'ta oyunun içindeki
      duyurular gösterilir; bunları resmî olmayan fortnite-api.com sitesi veriyor.</Bilgi></p>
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
      <article class="game" data-oyun={f.appid}>
        <header style:background-image={kapak(f)}>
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
  .ozel { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 10px; }
  .ozel button { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 14px 16px; border-radius: 12px; color: var(--text); text-align: left;
    border: 1px solid color-mix(in srgb, var(--r) 45%, transparent); background: linear-gradient(110deg, var(--z) 35%, color-mix(in srgb, var(--r) 34%, var(--z))); transition: border-color 0.15s, transform 0.15s; }
  .ozel button:hover:not(:disabled) { border-color: var(--r); transform: translateY(-1px); }
  .ozel b { font: 800 15px var(--f-display); letter-spacing: 0.02em; }
  .ozel span { display: inline-flex; align-items: center; gap: 5px; font-size: 12.5px; font-weight: 700; white-space: nowrap; }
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
