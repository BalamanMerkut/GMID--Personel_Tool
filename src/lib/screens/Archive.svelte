<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Puanlarım: üstte vitrin (en yüksek puanın ve özet), altında üç görünüm: kapaklar, künyeli liste, stüdyolar.
  // "Filtrele" sağdaki kutuyu açar (tür, puan, stüdyo ve kişi, tavsiye, mağaza; her seçeneğin yanında kaç oyun kalacağı).
  import { pencere } from "../pencere";
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount, untrack } from "svelte";
  import { focus, takeFocus } from "../focus.svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Kunye from "../components/Kunye.svelte";
  import Sekmeler from "../components/Sekmeler.svelte";
  import { gelistiriciler, kisiler, kunyeAdlari, yayimcilar } from "../kunye";
  import RatingCard from "../components/RatingCard.svelte";
  import ToplulukPuani from "../components/ToplulukPuani.svelte";
  import { topluluk, toplulukYukle } from "../topluluk-puan.svelte";
  import Icon from "../Icon.svelte";
  import { QUESTIONS, RECOMMEND, STATUS, fmtScore, recommendOf, scoreTone, spoilerParts, statusLabel } from "../review";
  import { getJson, setJson } from "../settings.svelte";
  import { ago, playtime } from "../time";
  import { notify } from "../toast.svelte";
  import type { Game, Review, StoreHit } from "../types";

  type Sort = "score" | "recent" | "played" | "year" | "rated";
  const SORTS: [Sort, string][] = [
    ["score", "Puana göre"],
    ["recent", "Son oynanan"],
    ["played", "Oynama süresi"],
    ["year", "Çıkış yılı"],
    ["rated", "Son puanlanan"],
  ];
  const SCORES = [6, 7, 8, 9];
  const STORES: [string, string][] = [["steam", "Steam"], ["epic", "Epic"], ["riot", "Riot"], ["other", "Diğer"]];
  const storeOf = (g: Game) => (g.source === "steam" || g.source === "epic" || g.source === "riot" ? g.source : "other");

  interface Item {
    g: Game;
    r: Review;
  }

  let games: Game[] = $state([]);
  let reviews: Review[] = $state([]);
  let loaded = $state(false);
  let now = $state(Date.now());

  // Filtreler
  let search = $state("");
  let tags: string[] = $state([]);
  let minScore = $state(0);
  let statuses: string[] = $state([]);
  let recs: string[] = $state([]);
  let stores: string[] = $state([]);
  let allTags = $state(false);
  let drawer = $state(false);
  /** Geniş pencerede filtre kutusu açık mı (hatırlanır). */
  let kutu = $state(getJson("archive.filtre", false));
  /** Künyeden seçilen ad (kişi ya da firma). */
  let kunye: string[] = $state([]);
  type Gorunum = "kapak" | "liste" | "studyo";
  let gorunum: Gorunum = $state(getJson<Gorunum>("archive.gorunum", "kapak"));
  let sort: Sort = $state(getJson<Sort>("archive.sort", "score"));

  // Pencereler
  let rating: { game: Game; review: Review | null } | null = $state(null);
  let detail: Item | null = $state(null);
  let revealed: number[] = $state([]);
  let adding = $state(false);
  let addTab: "library" | "steam" = $state("library");
  let addSearch = $state("");
  let hits: StoreHit[] = $state([]);
  let searching = $state(false);
  let pick: Item | null = $state(null);
  let rolling = $state(false);

  async function load() {
    const [g, r] = await Promise.all([api.games.list().catch(() => []), api.reviews.list().catch(() => [])]);
    games = g;
    reviews = r;
    loaded = true;
    if (detail) {
      const d = items.find((i) => i.r.id === detail?.r.id);
      detail = d ?? null;
    }
  }

  onMount(() => {
    void load();
    void toplulukYukle();
    const stops = [on("games-changed", () => void load()), on("reviews-changed", () => void load())];
    const timer = setInterval(() => (now = Date.now()), 60_000);
    return () => {
      clearInterval(timer);
      for (const s of stops) void s.then((f) => f());
    };
  });

  const byId = $derived(new Map(games.map((g) => [g.id, g])));
  const items: Item[] = $derived(reviews.flatMap((r) => (byId.has(r.subjectId) ? [{ g: byId.get(r.subjectId)!, r }] : [])));

  // Aramadan gelen istek: o oyunun puan kartını göster.
  $effect(() => {
    void focus.n;
    if (!loaded) return;
    const id = untrack(() => takeFocus("game"));
    const it = id ? untrack(() => items.find((x) => x.g.id === id)) : null;
    if (it) detail = it;
  });
  const reviewed = $derived(new Set(reviews.map((r) => r.subjectId)));
  const labelsOf = (g: Game) => [...new Set([...g.genres, ...g.tags])];

  type Group = "kunye" | "search" | "tags" | "score" | "status" | "rec" | "store";
  function passes(i: Item, skip?: Group): boolean {
    const q = search.trim().toLocaleLowerCase("tr-TR");
    if (skip !== "search" && q && !`${i.g.name} ${kunyeAdlari(i.g).join(" ")} ${i.r.oneLiner ?? ""}`.toLocaleLowerCase("tr-TR").includes(q)) return false;
    if (skip !== "tags" && tags.length) {
      const l = labelsOf(i.g);
      if (!tags.every((t) => l.includes(t))) return false;
    }
    if (skip !== "kunye" && kunye.length && !kunyeAdlari(i.g).some((x) => kunye.includes(x))) return false;
    if (skip !== "score" && minScore && (i.r.overall ?? 0) < minScore) return false;
    if (skip !== "status" && statuses.length && !statuses.includes(i.r.status ?? "")) return false;
    if (skip !== "rec" && recs.length && !recs.includes(i.r.recommend ?? "")) return false;
    if (skip !== "store" && stores.length && !stores.includes(storeOf(i.g))) return false;
    return true;
  }

  const playedOf = (g: Game) => Math.max(g.playedSeconds, g.platformMinutes * 60);
  const shown = $derived.by(() => {
    const list = items.filter((i) => passes(i));
    const by: Record<Sort, (a: Item, b: Item) => number> = {
      score: (a, b) => (b.r.overall ?? -1) - (a.r.overall ?? -1) || a.g.name.localeCompare(b.g.name, "tr"),
      recent: (a, b) => (b.g.lastPlayed ?? 0) - (a.g.lastPlayed ?? 0),
      played: (a, b) => playedOf(b.g) - playedOf(a.g),
      year: (a, b) => (b.g.year ?? 0) - (a.g.year ?? 0),
      rated: (a, b) => b.r.updatedAt - a.r.updatedAt,
    };
    return list.sort(by[sort]);
  });

  // Her seçeneğin yanında: seçersen kaç oyun kalır.
  const tagCounts = $derived.by(() => {
    const base = items.filter((i) => passes(i, "tags"));
    const all = new Map<string, number>();
    for (const i of items) for (const t of labelsOf(i.g)) all.set(t, all.get(t) ?? 0);
    for (const i of base) {
      const l = labelsOf(i.g);
      if (!tags.every((t) => l.includes(t))) continue;
      for (const t of l) all.set(t, (all.get(t) ?? 0) + 1);
    }
    // Sıra: arşivde en çok geçenler önce (filtre değişince yer değiştirmesin).
    const freq = new Map<string, number>();
    for (const i of items) for (const t of labelsOf(i.g)) freq.set(t, (freq.get(t) ?? 0) + 1);
    return [...all.entries()].sort((a, b) => (freq.get(b[0]) ?? 0) - (freq.get(a[0]) ?? 0) || a[0].localeCompare(b[0], "tr"));
  });
  const tagList = $derived(allTags ? tagCounts : tagCounts.filter(([t], i) => i < 8 || tags.includes(t)));
  const countFor = (skip: Group, test: (i: Item) => boolean) => items.filter((i) => passes(i, skip) && test(i)).length;
  const active = $derived(tags.length + (minScore ? 1 : 0) + statuses.length + recs.length + stores.length + kunye.length + (search.trim() ? 1 : 0));

  function clearAll() {
    tags = [];
    minScore = 0;
    statuses = [];
    recs = [];
    stores = [];
    kunye = [];
    search = "";
  }
  /** Bir adı seçer: ayrıntı kapanır, o adın puanladığın bütün oyunları kalır. */
  function kunyeSec(ad: string) {
    clearAll();
    kunye = [ad];
    detail = null;
  }

  // Künye süzgeci: iki kutu (stüdyolar, kişiler), en çok oyunu olanlar önce.
  const say = (al: (g: Game) => string[]) => {
    const m = new Map<string, number>();
    for (const i of items) for (const x of new Set(al(i.g))) m.set(x, (m.get(x) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0], "tr"));
  };
  const studyoSayi = $derived(say((g) => [...gelistiriciler(g), ...yayimcilar(g)]));
  const kisiSayi = $derived(say(kisiler));
  const kunyeListe = (l: [string, number][]) => l.filter(([ad], i) => i < 8 || kunye.includes(ad));

  // ---- Vitrin ----
  const puanli = $derived(items.filter((i) => i.r.overall != null).sort((a, b) => b.r.overall! - a.r.overall! || b.r.updatedAt - a.r.updatedAt));
  const vitrin = $derived(puanli[0] ?? null);
  const ort = $derived(puanli.length ? puanli.reduce((t, i) => t + i.r.overall!, 0) / puanli.length : null);
  const toplamSure = $derived(items.reduce((t, i) => t + playedOf(i.g), 0));
  const arkaResim = (g: Game) => g.header ?? cover(g);

  interface Studyo { ad: string; ort: number | null; oyunlar: Item[] }
  const studyolar = $derived.by((): Studyo[] => {
    const m = new Map<string, Item[]>();
    for (const i of shown) for (const ad of gelistiriciler(i.g).length ? gelistiriciler(i.g) : ["Bilinmiyor"]) m.set(ad, [...(m.get(ad) ?? []), i]);
    return [...m.entries()]
      .map(([ad, oyunlar]) => {
        const p = oyunlar.flatMap((o) => (o.r.overall == null ? [] : [o.r.overall]));
        return { ad, oyunlar, ort: p.length ? p.reduce((a, b) => a + b, 0) / p.length : null };
      })
      .sort((a, b) => Number(a.ad === "Bilinmiyor") - Number(b.ad === "Bilinmiyor") || b.oyunlar.length - a.oyunlar.length || (b.ort ?? 0) - (a.ort ?? 0));
  });
  /** Favori stüdyo: en az iki oyunu olanlar içinde ortalaması en yüksek; yoksa en iyi oyununki. */
  const favori = $derived.by(() => {
    const m = new Map<string, number[]>();
    for (const i of puanli) for (const ad of gelistiriciler(i.g)) m.set(ad, [...(m.get(ad) ?? []), i.r.overall!]);
    const l = [...m.entries()].map(([ad, p]) => ({ ad, n: p.length, o: p.reduce((a, b) => a + b, 0) / p.length }));
    const cok = l.filter((x) => x.n > 1);
    return (cok.length ? cok : l).sort((a, b) => b.o - a.o || b.n - a.n)[0]?.ad ?? null;
  });
  const durumSay = (id: string) => countFor("status", (i) => i.r.status === id);

  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

  // Puanlanmayı bekleyenler: son 30 günde oynanan, puanı olmayan kütüphane oyunları.
  const waiting = $derived(
    games
      .filter((g) => g.inLibrary && !g.hidden && !reviewed.has(g.id) && g.lastPlayed && now - g.lastPlayed < 30 * 86_400_000)
      .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))
      .slice(0, 6),
  );
  const unratedLibrary = $derived(
    games
      .filter((g) => g.inLibrary && !g.hidden && !reviewed.has(g.id))
      .filter((g) => !addSearch.trim() || g.name.toLocaleLowerCase("tr-TR").includes(addSearch.trim().toLocaleLowerCase("tr-TR")))
      .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) || a.name.localeCompare(b.name, "tr")),
  );

  const cover = (g: { cover: string | null }) => (!g.cover ? null : /^(https?:|data:)/.test(g.cover) ? g.cover : api.fileSrc(g.cover));

  // ---- Oyun ekleme ----
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onAddSearch() {
    if (addTab !== "steam") return;
    clearTimeout(searchTimer);
    const term = addSearch.trim();
    if (term.length < 2) {
      hits = [];
      return;
    }
    searchTimer = setTimeout(async () => {
      searching = true;
      try {
        hits = await api.games.storeSearch(term);
      } catch (e) {
        hits = [];
        notify(`Steam'e ulaşılamadı: ${e}`, "info");
      } finally {
        searching = false;
      }
    }, 400);
  }

  function openAdd() {
    adding = true;
    addSearch = "";
    hits = [];
    addTab = games.some((g) => g.inLibrary && !reviewed.has(g.id)) ? "library" : "steam";
  }

  async function addFromStore(appid: number | null, name: string) {
    try {
      const id = await api.games.addArchive(appid, name);
      await load();
      const g = games.find((x) => x.id === id);
      adding = false;
      if (g) rating = { game: g, review: reviews.find((r) => r.subjectId === g.id) ?? null };
    } catch (e) {
      notify(String(e), "info");
    }
  }

  // ---- Bana bir oyun seç ----
  function roll() {
    const pool = shown.filter((i) => i.r.status !== "dropped" && i.r.recommend !== "no");
    const list = pool.length ? pool : shown;
    if (!list.length) return notify("Bu filtrede oyun yok; birkaç filtreyi kaldır", "info");
    rolling = true;
    let step = 0;
    const steps = Math.min(12, list.length * 3);
    const spin = () => {
      // Dönerken kapatıldıysa geri açılmasın.
      if (step && !pick) return void (rolling = false);
      const others = list.length > 1 ? list.filter((i) => i !== pick) : list;
      pick = others[Math.floor(Math.random() * others.length)];
      step++;
      if (step < steps) setTimeout(spin, 50 + step * 12);
      else rolling = false;
    };
    spin();
  }

  async function launch(g: Game) {
    try {
      await api.games.launch(g.id);
    } catch (e) {
      notify(String(e), "info");
    }
  }

  function openDetail(i: Item) {
    detail = i;
    revealed = [];
  }

  const fmtDay = (ms: number) => new Date(ms).toLocaleDateString("tr-TR", { day: "numeric", month: "long", year: "numeric" });
</script>

{#snippet puan(v: number | null, boy: "kucuk" | "buyuk")}
  <span class="halka {boy} tone-{scoreTone(v)}" style:--p={v == null ? 0 : v * 10}><b>{fmtScore(v)}</b></span>
{/snippet}

{#snippet kart(i: Item)}
  {@const rec = recommendOf(i.r.recommend)}
  {@const tp = topluluk.puanlar[`${i.r.subjectKind}:${i.r.subjectId}`]}
  <button class="card tembel" class:picked={pick === i && !rolling} onclick={() => openDetail(i)} title={i.g.name}>
    <span class="cv">
      {#if cover(i.g)}<img src={cover(i.g)} alt="" loading="lazy" />{:else}<span class="ph">{i.g.name}</span>{/if}
      {#if i.r.overall == null}<span class="istek">İstiyorum</span>{:else}<span class="pn">{@render puan(i.r.overall, "kucuk")}</span>{/if}
      <span class="alt">
        {#if i.r.oneLiner}<span class="soz">“{i.r.oneLiner}”</span>{/if}
        <span class="ikon">{#if rec}<span title={rec.label}>{rec.icon}</span>{/if}{#if i.r.status}<span>{statusLabel(i.r.status)}</span>{/if}{#if tp}<span title={`Topluluk ortalaması · ${tp.sayi} kişi`}><Icon name="users" size={12} /> {fmtScore(tp.ort)}</span>{/if}</span>
      </span>
    </span>
    <b class="nm">{i.g.name}</b>
    <span class="st">{gelistiriciler(i.g)[0] ?? "\u00a0"}</span>
    <span class="yl tnum">{[i.g.year, playedOf(i.g) ? playtime(playedOf(i.g)) : null].filter(Boolean).join(" · ")}</span>
  </button>
{/snippet}

<div class="arc" class:acik={kutu}>
  {#if vitrin}
    {@const v = vitrin}
    <section class="vitrin">
      {#if arkaResim(v.g)}<img class="arka" src={arkaResim(v.g)} alt="" />{/if}
      <button class="on" onclick={() => openDetail(v)} title="{v.g.name}: ayrıntılar">
        {#if cover(v.g)}<img class="vk" src={cover(v.g)} alt="" />{:else}<span class="vk bos">{v.g.name}</span>{/if}
        <span class="vy">
          <span class="ust">En yüksek puanın</span>
          <b class="vad">{v.g.name}</b>
          <span class="vkunye">{[gelistiriciler(v.g).join(", "), v.g.year].filter(Boolean).join(" · ")}</span>
          {#if kisiler(v.g).length}<span class="vkunye"><i>Tasarım:</i> {kisiler(v.g).slice(0, 3).join(", ")}</span>{/if}
          {#if v.r.oneLiner}<span class="vsoz">“{v.r.oneLiner}”</span>{/if}
        </span>
        {@render puan(v.r.overall, "buyuk")}
      </button>
      <dl class="ozet">
        <div><dt>Puanladığın</dt><dd class="tnum">{puanli.length} oyun</dd></div>
        <div><dt>Ortalaman</dt><dd class="tnum">{fmtScore(ort == null ? null : Math.round(ort * 10) / 10)}</dd></div>
        <div><dt>Bu oyunlarda</dt><dd class="tnum">{toplamSure ? playtime(toplamSure) : "—"}</dd></div>
        {#if favori}<div class="fav"><dt>En sevdiğin stüdyo</dt><dd><button onclick={() => kunyeSec(favori)}>{favori}</button></dd></div>{/if}
      </dl>
    </section>
  {/if}

  {#if waiting.length}
    <section class="wait">
      <b>Puanını bekliyor</b>
      <div class="wlist">
        {#each waiting as g (g.id)}
          <button class="wg" onclick={() => (rating = { game: g, review: null })} title={`${g.name} puanla`}>
            {#if cover(g)}<img src={cover(g)} alt="" />{:else}<span class="wph">{g.name.slice(0, 2)}</span>{/if}
            <span class="small">{g.name}</span><Icon name="star" size={14} />
          </button>
        {/each}
      </div>
    </section>
  {/if}

  <div class="layout">
    <section class="main">
      {#if items.length}
      <div class="bar">
        <Sekmeler
          sekmeler={[{ id: "kapak", ad: "Kapaklar", simge: "grid" }, { id: "liste", ad: "Liste", simge: "list" }, { id: "studyo", ad: "Stüdyolar", simge: "users" }]}
          secili={gorunum}
          sec={(g) => ((gorunum = g), void setJson("archive.gorunum", g))}
          boy="kucuk"
          etiket="Görünüm"
        />
        <div class="durumlar" role="group" aria-label="Durum">
          <button aria-pressed={!statuses.length} onclick={() => (statuses = [])}>Hepsi</button>
          {#each STATUS as st (st.id)}
            {@const n = durumSay(st.id)}
            {#if n || statuses.includes(st.id)}<button aria-pressed={statuses.includes(st.id)} onclick={() => (statuses = statuses.includes(st.id) ? [] : [st.id])}>{st.label} <span class="tnum">{n}</span></button>{/if}
          {/each}
        </div>
        <div class="sag">
          <input class="search" type="search" placeholder="Oyun, stüdyo, tasarımcı…" bind:value={search} />
          <select bind:value={sort} onchange={() => void setJson("archive.sort", sort)} aria-label="Sırala">
            {#each SORTS as [s, label] (s)}<option value={s}>{label}</option>{/each}
          </select>
          <button class="btn ghost filt" class:var={active} aria-expanded={kutu} onclick={() => { if (window.innerWidth <= 1000) drawer = true; else { kutu = !kutu; void setJson("archive.filtre", kutu); } }}><Icon name="filter" size={16} />Filtrele{active ? ` · ${active}` : ""}</button>
          <button class="btn ghost kare" onclick={roll} disabled={!shown.length} title="Bana bir oyun seç" aria-label="Bana bir oyun seç"><Icon name="dice" size={17} /></button>
          <button class="btn" onclick={openAdd}><Icon name="plus" size={17} />Oyun puanla</button>
        </div>
      </div>
      {/if}

      {#if active}
        <div class="active">
          {#if search.trim()}<button class="ac" onclick={() => (search = "")}>“{search.trim()}” <Icon name="x" size={12} /></button>{/if}
          {#each tags as t (t)}<button class="ac" onclick={() => (tags = toggle(tags, t))}>{t} <Icon name="x" size={12} /></button>{/each}
          {#each kunye as k (k)}<button class="ac" onclick={() => (kunye = toggle(kunye, k))}>{k} <Icon name="x" size={12} /></button>{/each}
          {#if minScore}<button class="ac" onclick={() => (minScore = 0)}>Puan {minScore}+ <Icon name="x" size={12} /></button>{/if}
          {#each statuses as s (s)}<button class="ac" onclick={() => (statuses = toggle(statuses, s))}>{statusLabel(s as never)} <Icon name="x" size={12} /></button>{/each}
          {#each recs as r (r)}<button class="ac" onclick={() => (recs = toggle(recs, r))}>{recommendOf(r as never)?.label} <Icon name="x" size={12} /></button>{/each}
          {#each stores as s (s)}<button class="ac" onclick={() => (stores = toggle(stores, s))}>{STORES.find(([k]) => k === s)?.[1]} <Icon name="x" size={12} /></button>{/each}
          <button class="link" onclick={clearAll}>Temizle</button>
        </div>
      {/if}

      {#if loaded && !items.length}
        <div class="empty">
          <Icon name="star" size={40} />
          <h3>Arşivin boş</h3>
          <p class="sub">
            Oynadığın bir oyunu <b>5 kısa soruyla</b> puanla: oynanış, hikâye, keyif, görsellik, performans.<Bilgi>Genel puan
            kendiliğinden hesaplanır. Kütüphanende olmayan (konsolda oynadığın, sildiğin) oyunları Steam'den aratıp ekleyebilirsin.</Bilgi></p>
          <button class="btn" onclick={openAdd}><Icon name="plus" size={17} />İlk oyununu puanla</button>
        </div>
      {:else if !shown.length}
        {#if loaded}
          <div class="none">
            <p class="sub">Bu filtrelere uyan oyun yok.</p>
            <button class="link" onclick={clearAll}>Filtreleri temizle</button>
          </div>
        {/if}
      {:else if gorunum === "liste"}
        <div class="liste">
          <div class="ls bas"><span></span><span>Oyun</span><span>Tasarımcı</span><span>Geliştirici</span><span>Yayımcı</span><span class="sayi">Yıl</span><span class="sayi">Süre</span><span class="sayi">Puan</span></div>
          {#each shown as i (i.r.id)}
            <button class="ls tembel" onclick={() => openDetail(i)}>
              {#if cover(i.g)}<img src={cover(i.g)} alt="" loading="lazy" />{:else}<span class="lph"></span>{/if}
              <span class="lad"><b>{i.g.name}</b>{#if i.r.oneLiner}<span>{i.r.oneLiner}</span>{/if}</span>
              <span class="k">{kisiler(i.g).slice(0, 2).join(", ") || "—"}</span>
              <span class="k">{gelistiriciler(i.g).join(", ") || "—"}</span>
              <span class="k">{yayimcilar(i.g).join(", ") || "—"}</span>
              <span class="k sayi tnum">{i.g.year ?? "—"}</span>
              <span class="k sayi tnum">{playedOf(i.g) ? playtime(playedOf(i.g)) : "—"}</span>
              <span class="sayi">{@render puan(i.r.overall, "kucuk")}</span>
            </button>
          {/each}
        </div>
      {:else if gorunum === "studyo"}
        <div class="studyolar">
          {#each studyolar as s (s.ad)}
            <section class="studyo tembel">
              <div class="sbas">
                <b>{s.ad}</b>
                <span class="sub small tnum">{s.oyunlar.length} oyun</span>
                {@render puan(s.ort == null ? null : Math.round(s.ort * 10) / 10, "kucuk")}
              </div>
              <div class="skap">
                {#each s.oyunlar as i (i.r.id)}{@render kart(i)}{/each}
              </div>
            </section>
          {/each}
        </div>
      {:else}
        <div class="grid">
          {#each shown as i (i.r.id)}{@render kart(i)}{/each}
        </div>
      {/if}
    </section>

    {#if drawer}<div class="shade" role="presentation" use:pencere={() => (drawer = false)} onclick={() => (drawer = false)}></div>{/if}
    <aside class="panel filters" class:open={drawer} aria-label="Filtreler">
      <div class="spread fhead">
        <h3 class="fh"><Icon name="filter" size={17} />Filtrele</h3>
        {#if active}<button class="link sm" onclick={clearAll}>Temizle ({active})</button>{/if}
      </div>

      <div class="grp">
        <span class="gl">En az puan</span>
        <div class="seg" role="radiogroup" aria-label="En az puan">
          <button role="radio" aria-checked={!minScore} onclick={() => (minScore = 0)}>Hepsi</button>
          {#each SCORES as sc (sc)}
            <button role="radio" aria-checked={minScore === sc} onclick={() => (minScore = minScore === sc ? 0 : sc)}>{sc}+</button>
          {/each}
        </div>
        <span class="hint">{minScore ? `${minScore} ve üstü puan verdiklerin: ${countFor("score", (i) => (i.r.overall ?? 0) >= minScore)} oyun` : "Seçtiğin puan ve üstü görünür."}</span>
      </div>

      <div class="grp">
        <span class="gl">Stüdyo ve yayımcı</span>
        <div class="chips">
          {#each kunyeListe(studyoSayi) as [ad, n] (ad)}
            <button class="chip" aria-pressed={kunye.includes(ad)} onclick={() => (kunye = toggle(kunye, ad))}>{ad} <span class="tnum">{n}</span></button>
          {:else}
            <span class="hint">Bilgiler geldikçe burada çıkar.</span>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">Tasarımcı ve yönetmen</span>
        <div class="chips">
          {#each kunyeListe(kisiSayi) as [ad, n] (ad)}
            <button class="chip" aria-pressed={kunye.includes(ad)} onclick={() => (kunye = toggle(kunye, ad))}>{ad} <span class="tnum">{n}</span></button>
          {:else}
            <span class="hint">Bilgiler geldikçe burada çıkar.</span>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">Tavsiye</span>
        <div class="chips">
          {#each RECOMMEND as r (r.id)}
            {@const n = countFor("rec", (i) => i.r.recommend === r.id)}
            <button class="chip" aria-pressed={recs.includes(r.id)} disabled={!n && !recs.includes(r.id)} onclick={() => (recs = toggle(recs, r.id))}>{r.icon} {r.label} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">Tür ve etiket <em>birden çok seçilebilir</em></span>
        <div class="chips">
          {#each tagList as [t, n] (t)}
            <button class="chip" aria-pressed={tags.includes(t)} disabled={!n && !tags.includes(t)} onclick={() => (tags = toggle(tags, t))}>{t} <span class="tnum">{n}</span></button>
          {:else}
            <span class="hint">Puanladıkça türler burada çıkar.</span>
          {/each}
        </div>
        {#if tagCounts.length > 8}
          <button class="link sm" onclick={() => (allTags = !allTags)}>{allTags ? "Daha az göster" : `Tümünü göster (${tagCounts.length})`}</button>
        {/if}
      </div>

      <div class="grp">
        <span class="gl">Mağaza</span>
        <div class="chips">
          {#each STORES as [k, label] (k)}
            {@const n = countFor("store", (i) => storeOf(i.g) === k)}
            <button class="chip" aria-pressed={stores.includes(k)} disabled={!n && !stores.includes(k)} onclick={() => (stores = toggle(stores, k))}>{label} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      </div>

      <button class="btn show" onclick={() => (drawer = false)}>{shown.length} oyunu göster</button>
    </aside>
  </div>
</div>

{#if pick}
  {@const p = pick}
  <div class="back" role="presentation" use:pencere={() => (pick = null)} onclick={(e) => e.target === e.currentTarget && (pick = null)}>
    <div class="dlg panel pickd" role="dialog" aria-label="Bana bir oyun seç">
      <span class="sub small up">🎲 {rolling ? "Seçiliyor…" : "Bugün bunu oyna"}</span>
      <div class="pcv" class:spin={rolling}>
        {#if cover(p.g)}<img src={cover(p.g)} alt="" />{:else}<span class="ph">{p.g.name}</span>{/if}
      </div>
      <h3>{p.g.name}</h3>
      {#if !rolling}
        {#if p.r.overall != null}<span class={`pscore tone-${scoreTone(p.r.overall)}`}>{fmtScore(p.r.overall)} / 10</span>{:else}<span class="pscore tone-none">İstek listende</span>{/if}
        {#if p.r.oneLiner}<span class="one">“{p.r.oneLiner}”</span>{/if}
      {/if}
      <div class="row center">
        <button class="btn ghost" onclick={roll} disabled={rolling}><Icon name="shuffle" size={16} />Başka seç</button>
        <button class="btn ghost" disabled={rolling} onclick={() => { const it = p; openDetail(it); pick = null; }}>Ayrıntılar</button>
        {#if p.g.inLibrary && p.g.launch}<button class="btn" disabled={rolling} onclick={() => launch(p.g)}><Icon name="play" size={16} />Oyna</button>{/if}
      </div>
    </div>
  </div>
{/if}

{#if detail}
  {@const d = detail}
  {@const rec = recommendOf(d.r.recommend)}
  <div class="back" role="presentation" use:pencere={() => (detail = null)} onclick={(e) => e.target === e.currentTarget && (detail = null)}>
    <div class="dlg panel det" role="dialog" aria-label={d.g.name}>
      <div class="dhead">
        {#if arkaResim(d.g)}<img class="arka" src={arkaResim(d.g)} alt="" />{/if}
        {#if cover(d.g)}<img class="dcover" src={cover(d.g)} alt="" />{/if}
        <div class="dtx">
          <h3>{d.g.name}</h3>
          <span class="dalt">{[d.g.year, d.g.inLibrary ? "Kütüphanede" : null, d.r.status ? statusLabel(d.r.status) : null].filter(Boolean).join(" · ")}</span>
          {#if rec}<span class="drec">{rec.icon} {rec.label}</span>{/if}
          {#if d.r.oneLiner}<span class="one big1">“{d.r.oneLiner}”</span>{/if}
        </div>
        {#if d.r.overall != null}{@render puan(d.r.overall, "buyuk")}{/if}
        <button class="x" onclick={() => (detail = null)} title="Kapat"><Icon name="x" size={18} /></button>
      </div>

      <Kunye oyun={d.g} onsec={kunyeSec} />

      {#if d.r.overall != null}
      <div class="bars">
        {#each QUESTIONS as q (q.key)}
          {@const v = d.r.scores[q.key]}
          <div class="br">
            <span class="small">{q.icon} {q.label}</span>
            <span class="track"><span class="fill" style={`width:${v == null ? 0 : v * 10}%`}></span></span>
            <span class="tnum bv">{v ?? "Yok"}</span>
          </div>
        {/each}
      </div>
      {/if}

      {#if labelsOf(d.g).length}<div class="tags">{#each labelsOf(d.g) as t (t)}<span class="chip">{t}</span>{/each}</div>{/if}

      <ToplulukPuani anahtar={`${d.r.subjectKind}:${d.r.subjectId}`} />

      <div class="meta small sub">
        {#if playedOf(d.g)}<span>Oynama: <b>{playtime(playedOf(d.g))}</b></span>{/if}
        {#if d.g.lastPlayed}<span>Son oynama: {ago(d.g.lastPlayed, now)}</span>{/if}
        {#if d.r.finishedAt}<span>Bitirme: {fmtDay(d.r.finishedAt)}</span>{/if}
        <span>Puan: {fmtDay(d.r.updatedAt)}</span>
      </div>

      {#if d.r.notes}
        <div class="notes">
          {#each spoilerParts(d.r.notes) as part, k (k)}
            {#if part.spoiler && !revealed.includes(k)}
              <button class="spoil" onclick={() => (revealed = [...revealed, k])} title="Spoiler: göstermek için tıkla">{part.text}</button>
            {:else}
              <span class:sp={part.spoiler}>{part.text}</span>
            {/if}
          {/each}
        </div>
      {/if}

      <div class="foot">
        <span></span>
        <div class="row">
          {#if d.g.inLibrary && d.g.launch}<button class="btn ghost" onclick={() => launch(d.g)}><Icon name="play" size={16} />Oyna</button>{/if}
          <button class="btn" onclick={() => (rating = { game: d.g, review: d.r })}><Icon name="edit" size={16} />Düzenle</button>
        </div>
      </div>
    </div>
  </div>
{/if}

{#if adding}
  <div class="back" role="presentation" use:pencere={() => (adding = false)} onclick={(e) => e.target === e.currentTarget && (adding = false)}>
    <div class="dlg panel" role="dialog" aria-label="Oyun puanla">
      <div class="spread">
        <h3 class="h2"><Icon name="star" />Hangi oyunu puanlıyorsun?</h3>
        <button class="x" onclick={() => (adding = false)} title="Kapat"><Icon name="x" size={18} /></button>
      </div>
      <div class="seg">
        <button aria-pressed={addTab === "library"} onclick={() => (addTab = "library")}>Kütüphaneden</button>
        <button aria-pressed={addTab === "steam"} onclick={() => ((addTab = "steam"), onAddSearch())}>Steam'de ara</button>
      </div>
      <input class="search wide" data-odak type="search" placeholder={addTab === "library" ? "Kütüphanede ara…" : "Oyunun adı (ör. Hollow Knight)"} bind:value={addSearch} oninput={onAddSearch} />
      <div class="flist">
        {#if addTab === "library"}
          {#each unratedLibrary as g (g.id)}
            <button class="hit" onclick={() => ((adding = false), (rating = { game: g, review: null }))}>
              {#if cover(g)}<img src={cover(g)} alt="" />{:else}<span class="hph"></span>{/if}
              <span class="htx"><b>{g.name}</b><span class="sub small">{g.lastPlayed ? `son oynama ${ago(g.lastPlayed, now)}` : "henüz oynanmadı"}</span></span>
            </button>
          {:else}
            <p class="sub small pad">Kütüphanende puanlanmamış oyun kalmadı. Başka bir oyun için “Steam'de ara”.</p>
          {/each}
        {:else}
          {#if searching}<p class="sub small pad">Aranıyor…</p>{/if}
          {#each hits as h (h.appid)}
            {@const have = games.find((g) => g.steamAppid === h.appid)}
            <button class="hit" onclick={() => (have ? ((adding = false), (rating = { game: have, review: reviews.find((r) => r.subjectId === have.id) ?? null })) : addFromStore(h.appid, h.name))}>
              {#if h.image}<img class="wide" src={h.image} alt="" />{:else}<span class="hph wide"></span>{/if}
              <span class="htx"><b>{h.name}</b><span class="sub small">{have ? (reviewed.has(have.id) ? "Puanlı · düzenle" : "Kütüphanende") : "Steam"}</span></span>
            </button>
          {/each}
          {#if addSearch.trim().length >= 2 && !searching}
            <button class="hit" onclick={() => addFromStore(null, addSearch.trim())}>
              <span class="hph"><Icon name="plus" size={16} /></span>
              <span class="htx"><b>“{addSearch.trim()}” adıyla ekle</b><span class="sub small">Steam'de yoksa (konsol, Battle.net…): bilgiler aranır, bulunamazsa yalnızca adıyla</span></span>
            </button>
          {:else}
            {#if !hits.length && !searching}<p class="sub small pad">Kütüphanende olmayan bir oyun mu? Adını yaz: kapak ve türler Steam'den gelir.</p>{/if}
          {/if}
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if rating}
  <RatingCard game={rating.game} review={rating.review} onclose={() => (rating = null)} onsaved={() => void load()} ondeleted={() => ((detail = null), void load())} />
{/if}

<style>
  .arc { display: flex; flex-direction: column; gap: 18px; max-width: 1600px; margin: 0 auto; }
  .panel { display: flex; flex-direction: column; gap: 14px; }

  /* Puan halkası: dolan altın çember, ortada sayı. */
  .halka { --kal: 3px; position: relative; flex: none; display: grid; place-items: center; width: 40px; height: 40px; border-radius: 50%; background: #0d0f12; }
  .halka::before { content: ""; position: absolute; inset: 0; border-radius: 50%; background: conic-gradient(currentColor calc(var(--p) * 1%), rgba(255, 255, 255, 0.14) 0);
    mask: radial-gradient(farthest-side, transparent calc(100% - var(--kal)), #000 calc(100% - var(--kal) + 0.5px)); }
  .halka b { font: 800 14px/1 var(--f-display); }
  .halka.buyuk { --kal: 6px; width: 104px; height: 104px; }
  .halka.buyuk b { font-size: 36px; }

  /* Vitrin */
  .vitrin { position: relative; display: flex; align-items: stretch; gap: 0; border-radius: var(--r-lg); overflow: hidden; border: 1px solid var(--line); background: var(--night-2); isolation: isolate; }
  .arka { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 30%; opacity: 0.34; z-index: -1; }
  .vitrin::before, .dhead::before { content: ""; position: absolute; inset: 0; z-index: -1; background: linear-gradient(90deg, rgba(14, 16, 19, 0.95) 12%, rgba(14, 16, 19, 0.62) 55%, rgba(14, 16, 19, 0.92)); }
  .on { flex: 1; min-width: 0; display: flex; align-items: center; gap: 22px; padding: 20px 26px 20px 20px; border: 0; background: none; color: var(--text); text-align: left; cursor: pointer; }
  .on:hover .vad { color: var(--gold-glow); }
  .vk { width: 122px; aspect-ratio: 2 / 3; object-fit: cover; border-radius: 10px; flex: none; box-shadow: 0 14px 34px rgba(0, 0, 0, 0.6), 0 0 0 1px rgba(227, 194, 112, 0.35); }
  .vk.bos { display: grid; place-items: center; padding: 10px; text-align: center; background: var(--coal-2); font: 700 14px/1.3 var(--f-display); color: var(--muted); }
  .vy { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .ust { font-size: 13px; font-weight: 600; color: var(--gold); }
  .vad { font: 800 clamp(24px, 2.6vw, 36px)/1.12 var(--f-display); overflow-wrap: anywhere; transition: color 0.15s; }
  .vkunye { font-size: 14px; color: #c4c6c9; }
  .vkunye i { font-style: normal; color: var(--dim); }
  .vsoz { margin-top: 6px; font-size: 15px; font-style: italic; color: var(--text); }
  .ozet { margin: 0; flex: none; width: 250px; display: grid; grid-template-columns: 1fr 1fr; gap: 14px 16px; align-content: center; padding: 18px 22px; border-left: 1px solid rgba(255, 255, 255, 0.09); }
  .ozet dt { font-size: 12px; color: var(--muted); }
  .ozet dd { margin: 2px 0 0; font: 700 18px/1.2 var(--f-display); }
  .ozet .fav { grid-column: 1 / -1; }
  .ozet > div:nth-child(3) { grid-column: 1 / -1; }
  .ozet button { border: 0; background: none; padding: 0; font: inherit; color: var(--gold-glow); text-align: left; cursor: pointer; }
  .ozet button:hover { text-decoration: underline; text-underline-offset: 4px; }

  .wait { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; font-size: 14px; }
  .wlist { display: flex; gap: 8px; flex-wrap: wrap; flex: 1; }
  .wg { display: flex; align-items: center; gap: 8px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); color: var(--text); border-radius: 999px; padding: 4px 12px 4px 4px; max-width: 230px; }
  .wg :global(svg) { color: var(--gold-dim); flex: none; }
  .wg:hover { border-color: var(--gold); }
  .wg:hover :global(svg) { color: var(--gold); }
  .wg img, .wph { width: 28px; height: 28px; object-fit: cover; border-radius: 50%; flex: none; background: var(--coal-2); display: grid; place-items: center; font-size: 12px; color: var(--muted); }
  .wg .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }

  .layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: 18px; align-items: start; }
  .acik .layout { grid-template-columns: minmax(0, 1fr) 280px; }
  .main { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .bar { display: flex; align-items: center; gap: 10px 14px; flex-wrap: wrap; }
  .sag { display: flex; align-items: center; gap: 8px; margin-left: auto; flex-wrap: wrap; }
  .durumlar { display: flex; flex-wrap: wrap; gap: 2px; }
  .durumlar button { border: 0; background: none; color: var(--muted); font: inherit; font-size: 13.5px; font-weight: 600; padding: 6px 9px; border-radius: 8px; cursor: pointer; }
  .durumlar button span { color: var(--dim); font-size: 12px; }
  .durumlar button:hover { color: var(--text); background: rgba(255, 255, 255, 0.05); }
  .durumlar button[aria-pressed="true"] { color: var(--gold-glow); }
  .kare { padding-inline: 10px; }
  .search { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; width: 200px; color: var(--text); }
  .search.wide { width: 100%; }
  select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; color: var(--text); }
  .filt.var, .filt[aria-expanded="true"] { border-color: var(--gold-dim); color: var(--gold-glow); }
  .active { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .ac { display: inline-flex; align-items: center; gap: 5px; border: 1px solid var(--gold-dim); background: rgba(227, 194, 112, 0.12); color: var(--gold-glow); border-radius: 999px; padding: 4px 10px; font-size: 13px; font-weight: 600; }
  .ac:hover { border-color: var(--gold); }

  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(158px, 1fr)); gap: 24px 18px; }
  .card { display: flex; flex-direction: column; text-align: left; border: 0; background: none; padding: 0; color: var(--text); min-width: 0; }
  .cv { position: relative; display: block; aspect-ratio: 2 / 3; border-radius: 10px; overflow: hidden; background: linear-gradient(160deg, var(--coal), var(--coal-2)); box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35), 0 0 0 1px rgba(255, 255, 255, 0.06); transition: transform 0.18s, box-shadow 0.18s; }
  .card:hover .cv, .card:focus-visible .cv { transform: translateY(-4px); box-shadow: 0 18px 34px rgba(0, 0, 0, 0.5), 0 0 0 1.5px var(--gold); }
  .card.picked .cv { box-shadow: 0 0 0 2px var(--gold), 0 0 24px rgba(227, 194, 112, 0.35); }
  .cv img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ph { position: absolute; inset: 0; display: grid; place-items: center; padding: 12px; text-align: center; font-family: var(--f-display); font-weight: 700; color: var(--muted); }
  .pn { position: absolute; top: 8px; right: 8px; box-shadow: 0 4px 12px rgba(0, 0, 0, 0.5); border-radius: 50%; }
  .istek { position: absolute; top: 8px; right: 8px; padding: 4px 9px; border-radius: 999px; background: #0d0f12; color: var(--neon); font-size: 12px; font-weight: 700; }
  /* Söz ve durum üzerine gelince kapağın altından çıkar: kapak temiz kalır. */
  .alt { position: absolute; inset: auto 0 0; display: flex; flex-direction: column; gap: 6px; padding: 44px 12px 12px; background: linear-gradient(transparent, rgba(8, 9, 11, 0.94) 45%); opacity: 0; transform: translateY(8px); transition: opacity 0.18s, transform 0.18s; }
  .card:hover .alt, .card:focus-visible .alt { opacity: 1; transform: none; }
  .soz { font-size: 13px; line-height: 1.4; font-style: italic; }
  .ikon { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; font-size: 12px; font-weight: 600; color: #c4c6c9; }
  .ikon span { display: inline-flex; align-items: center; gap: 3px; }
  .nm { font-weight: 700; font-size: 14.5px; margin-top: 10px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .card .st { font-size: 13px; color: var(--gold); opacity: 0.85; margin-top: 2px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .yl { font-size: 12px; color: var(--dim); margin-top: 1px; }

  /* Liste: oyunun künyesi bir bakışta. */
  .liste { display: flex; flex-direction: column; container-type: inline-size; }
  .ls { display: grid; grid-template-columns: 38px minmax(150px, 1.6fr) minmax(0, 1.2fr) minmax(0, 1fr) minmax(0, 1fr) 48px 70px 48px; gap: 14px; align-items: center; padding: 8px 10px; border: 0; border-top: 1px solid var(--line); background: none; color: var(--text); text-align: left; font: inherit; }
  .ls:not(.bas):hover { background: rgba(227, 194, 112, 0.06); }
  .bas { border-top: 0; font-size: 12px; font-weight: 600; color: var(--dim); padding-block: 0 8px; }
  .ls.tembel { --boy: 74px; }
  .ls img, .lph { width: 38px; height: 57px; object-fit: cover; border-radius: 6px; background: var(--coal-2); }
  .lad { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .lad b { font-size: 15px; }
  .lad span { font-size: 13px; font-style: italic; color: var(--muted); }
  .lad b, .lad span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .k { font-size: 13.5px; color: #c4c6c9; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .sayi { text-align: right; justify-self: end; }
  @container (max-width: 760px) {
    .ls { grid-template-columns: 38px minmax(120px, 1.4fr) minmax(0, 1fr) minmax(0, 1fr) 48px; }
    .ls > :nth-child(5), .ls > :nth-child(6), .ls > :nth-child(7) { display: none; }
  }

  .studyolar { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 270px), 1fr)); gap: 16px; }
  .studyo { --boy: 330px; border: 1px solid var(--line); border-radius: var(--r-lg); padding: 14px 16px 16px; background: rgba(255, 255, 255, 0.02); min-width: 0; }
  .sbas { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .sbas b:first-child { font: 700 17px/1.2 var(--f-display); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sbas .halka { margin-left: auto; }
  .skap { display: grid; grid-template-columns: repeat(auto-fill, minmax(112px, 1fr)); gap: 14px 12px; }
  .skap .st { display: none; }
  .one { font-style: italic; color: var(--muted); font-size: 13px; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .tone-gold { color: var(--gold-glow); }
  .tone-good { color: var(--good); }
  .tone-mid { color: #e0a84a; }
  .tone-low { color: var(--bad); }
  .tone-none { color: var(--teal); }
  .none { grid-column: 1 / -1; display: flex; flex-direction: column; gap: 6px; padding: 24px 0; }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; padding: 40px 20px; color: var(--muted); }
  .empty h3 { margin: 0; color: var(--text); font-family: var(--f-display); }
  .empty p { max-width: 580px; margin: 0; }
  .link { border: 0; background: none; padding: 0; color: var(--teal); font-weight: 600; align-self: flex-start; }
  .link:hover { color: var(--neon); }
  .link.sm { font-size: 13px; }

  .filters { display: none; position: sticky; top: 0; gap: 18px; max-height: calc(100vh - 140px); overflow: auto; }
  .acik .filters { display: flex; }
  .fhead { padding-bottom: 12px; border-bottom: 1px solid var(--line); }
  .fh { margin: 0; font-family: var(--f-display); font-size: 17px; display: inline-flex; align-items: center; gap: 8px; }
  .grp { display: flex; flex-direction: column; gap: 8px; }
  .gl { font-size: 12px; font-weight: 700; letter-spacing: 0.07em; text-transform: uppercase; color: var(--dim); }
  .gl em { font-style: normal; text-transform: none; letter-spacing: 0; font-weight: 500; margin-left: 4px; }
  .hint { font-size: 12px; color: var(--dim); line-height: 1.4; }
  .seg { display: flex; padding: 3px; gap: 2px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); }
  .seg button { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--muted); font: inherit; font-size: 13px; font-weight: 600; padding: 6px 4px; border-radius: 7px; cursor: pointer; white-space: nowrap; }
  .seg button:hover:not(:disabled) { color: var(--text); }
  .seg button[aria-checked="true"] { background: var(--gold); color: #1a1408; }
  .seg button:disabled { opacity: 0.35; cursor: default; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { display: inline-flex; align-items: center; gap: 5px; max-width: 100%; padding: 5px 10px; border-radius: 999px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--muted); font: inherit; font-size: 13px; font-weight: 500; cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chip span { font-size: 12px; color: var(--dim); font-weight: 700; }
  .chip:hover:not(:disabled) { color: var(--text); border-color: var(--gold-dim); }
  .chip[aria-pressed="true"] { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.12); }
  .chip[aria-pressed="true"] span { color: var(--gold-dim); }
  .chip:disabled { opacity: 0.35; cursor: default; }
  .show { display: none; }
  .shade { display: none; }

  .back { position: fixed; inset: 0; z-index: 60; background: rgba(0, 0, 0, 0.55); display: grid; place-items: center; padding: 24px; }
  .dlg { width: min(640px, 100%); max-height: min(780px, 100%); overflow: hidden; background: var(--night-2); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); }
  .x { border: 0; background: none; color: var(--muted); padding: 6px; border-radius: 8px; display: grid; }
  .x:hover { color: var(--text); background: rgba(255, 255, 255, 0.07); }
  .up { text-transform: uppercase; letter-spacing: 0.08em; font-weight: 700; }
  .pickd { width: min(380px, 100%); align-items: center; text-align: center; }
  .pickd h3 { margin: 0; font-family: var(--f-display); font-size: 22px; }
  .pcv { position: relative; width: 190px; aspect-ratio: 2 / 3; border-radius: 14px; overflow: hidden; border: 1px solid var(--gold-dim); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5); background: var(--coal-2); }
  .pcv img { width: 100%; height: 100%; object-fit: cover; }
  .pcv.spin { filter: blur(1px) brightness(0.85); }
  .pscore { font-family: var(--f-display); font-weight: 800; font-size: 20px; }
  .center { justify-content: center; flex-wrap: wrap; }

  .det { overflow: auto; width: min(720px, 100%); }
  .det { gap: 16px; }
  .det .foot { position: sticky; bottom: -18px; margin: 0 -18px -18px; padding: 12px 18px; background: var(--night-2); border-top: 1px solid var(--line); }
  .dhead { position: relative; isolation: isolate; display: flex; align-items: center; gap: 20px; margin: -18px -18px 0; padding: 22px 60px 22px 22px; overflow: hidden; border-radius: 14px 14px 0 0; flex: none; }
  .dhead .x { position: absolute; top: 12px; right: 12px; }
  .dcover { width: 118px; aspect-ratio: 2 / 3; object-fit: cover; border-radius: 10px; flex: none; box-shadow: 0 14px 34px rgba(0, 0, 0, 0.6); }
  .dtx { flex: 1; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .dtx h3 { margin: 0; font: 800 26px/1.15 var(--f-display); overflow-wrap: anywhere; }
  .dalt { font-size: 14px; color: #c4c6c9; }
  .drec { font-size: 14px; font-weight: 600; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
  .tags .chip { cursor: default; }
  .big1 { font-size: 15px; color: var(--text); -webkit-line-clamp: 4; line-clamp: 4; }
  .bars { display: flex; flex-direction: column; gap: 6px; padding: 12px 14px; border-radius: 12px; background: rgba(255, 255, 255, 0.025); border: 1px solid var(--line); }
  .br { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) 36px; gap: 12px; align-items: center; }
  .track { height: 8px; border-radius: 4px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 4px; background: var(--gold); }
  .bv { text-align: right; font-weight: 700; color: var(--gold-glow); }
  .meta { display: flex; flex-wrap: wrap; gap: 6px 16px; }
  .meta b { color: var(--text); }
  .notes { white-space: pre-wrap; line-height: 1.55; padding: 12px 14px; border-radius: 12px; background: rgba(255, 255, 255, 0.025); border: 1px solid var(--line); }
  .spoil { border: 0; padding: 0 4px; border-radius: 4px; background: var(--coal-2); color: transparent; text-shadow: 0 0 8px rgba(255, 255, 255, 0.5); cursor: pointer; font: inherit; }
  .sp { background: rgba(255, 255, 255, 0.06); border-radius: 4px; padding: 0 4px; }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }

  .flist { overflow: auto; display: flex; flex-direction: column; gap: 2px; border: 1px solid var(--line); border-radius: 12px; padding: 6px; min-height: 120px; max-height: 420px; }
  .hit { display: flex; align-items: center; gap: 12px; text-align: left; border: 0; background: transparent; color: var(--text); padding: 6px 8px; border-radius: 9px; }
  .hit:hover { background: rgba(255, 255, 255, 0.05); }
  .hit img, .hph { width: 30px; height: 45px; object-fit: cover; border-radius: 6px; flex: none; background: var(--coal-2); display: grid; place-items: center; color: var(--muted); }
  .hit img.wide, .hph.wide { width: 92px; height: 34px; }
  .htx { display: flex; flex-direction: column; min-width: 0; }
  .htx b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pad { padding: 10px; margin: 0; }

  @media (max-width: 1000px) {
    .acik .layout { grid-template-columns: minmax(0, 1fr); }
    .vitrin { flex-direction: column; }
    .ozet { width: auto; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); background: rgba(14, 16, 19, 0.78); border-left: 0; border-top: 1px solid rgba(255, 255, 255, 0.09); }
    .ozet > div:nth-child(n) { grid-column: auto; }
    .filters, .acik .filters { display: flex; position: fixed; top: 0; right: 0; bottom: 0; z-index: 65; width: min(320px, 88vw); max-height: none; border-radius: 16px 0 0 16px; transform: translateX(105%); transition: transform 0.2s ease; background: var(--night-2); }
    .filters.open { transform: none; box-shadow: -20px 0 60px rgba(0, 0, 0, 0.5); }
    .show { display: inline-flex; justify-content: center; position: sticky; bottom: 0; }
    .shade { display: block; position: fixed; inset: 0; z-index: 64; background: rgba(0, 0, 0, 0.45); }
  }
  @media (max-width: 640px) {
    .dhead { flex-wrap: wrap; }
    .on { flex-wrap: wrap; }
  }
</style>
