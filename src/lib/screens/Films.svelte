<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Film & Dizi: izlediğin film ve dizileri 5 kısa soruyla puanla (Puanlarım ile aynı düzen).
  // Bilgiler (Türkçe ad, afiş, özet, yönetmen, oyuncular, tür) Wikipedia ve Wikidata'dan kendiliğinden gelir.
  import { pencere } from "../pencere";
  import { secAc } from "../sec.svelte";
  import Bilgi from "../components/Bilgi.svelte";
  import { onMount, untrack } from "svelte";
  import { focus, takeFocus } from "../focus.svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import RatingCard from "../components/RatingCard.svelte";
  import ToplulukPuani from "../components/ToplulukPuani.svelte";
  import { topluluk, toplulukYukle } from "../topluluk-puan.svelte";
  import Icon from "../Icon.svelte";
  import { RECOMMEND, TITLE_QUESTIONS, TITLE_STATUS, fmtScore, recommendLabel, recommendOf, scoreTone, spoilerParts, statusLabel } from "../review";
  import { getJson, setJson } from "../settings.svelte";
  import { notify } from "../toast.svelte";
  import type { Review, Title, TitleHit } from "../types";

  type Sort = "score" | "rated" | "year" | "name";
  const SORTS: [Sort, string][] = [["score", "Puana göre"], ["rated", "Son eklenen"], ["year", "Çıkış yılı"], ["name", "Ada göre"]];
  const SCORES = [6, 7, 8, 9];
  const KINDS: [string, string][] = [["movie", "Film"], ["series", "Dizi"]];

  interface Item {
    t: Title;
    r: Review;
  }

  let titles: Title[] = $state([]);
  let reviews: Review[] = $state([]);
  let loaded = $state(false);

  let search = $state("");
  let genres: string[] = $state([]);
  let kinds: string[] = $state([]);
  let minScore = $state(0);
  let statuses: string[] = $state([]);
  let recs: string[] = $state([]);
  let people: string[] = $state([]);
  let allGenres = $state(false);
  let actorQ = $state("");
  let allActors = $state(false);
  let drawer = $state(false);
  let sort: Sort = $state(getJson<Sort>("films.sort", "score"));

  let rating: { title: Title; review: Review | null; fresh: boolean } | null = $state(null);
  let detail: Item | null = $state(null);
  let revealed: number[] = $state([]);
  let adding = $state(false);
  let addSearch = $state("");
  let hits: TitleHit[] = $state([]);
  let searching = $state(false);
  let manualKind: "movie" | "series" = $state("movie");
  let pick: Item | null = $state(null);
  let rolling = $state(false);

  /** Wikipedia'dan İngilizce gelen tür adları Türkçeleşir; aynı anlama gelenler birleşir ("Thriller" = "Gerilim"). */
  const GENRE_TR: Record<string, string> = {
    action: "Aksiyon", "action film": "Aksiyon", adventure: "Macera", animation: "Animasyon", animated: "Animasyon",
    biography: "Biyografi", biographical: "Biyografi", "black comedy": "Kara komedi", "dark comedy": "Kara komedi",
    comedy: "Komedi", "comedy film": "Komedi", "comedy-drama": "Komedi-dram", "comedy drama": "Komedi-dram", crime: "Suç",
    "crime film": "Suç", "crime drama": "Suç", "crime thriller": "Suç", documentary: "Belgesel", drama: "Dram",
    "drama film": "Dram", "televizyon draması": "Dram", "television drama": "Dram", family: "Aile", fantasy: "Fantastik",
    history: "Tarih", historical: "Tarih", horror: "Korku", "horror film": "Korku", musical: "Müzikal", music: "Müzik",
    mystery: "Gizem", romance: "Romantik", romantic: "Romantik", "romantic comedy": "Romantik komedi",
    "science fiction": "Bilimkurgu", "sci-fi": "Bilimkurgu", "bilim kurgu": "Bilimkurgu", sports: "Spor", sport: "Spor",
    thriller: "Gerilim", "psychological thriller": "Psikolojik gerilim", war: "Savaş", western: "Western",
    "contemporary western": "Modern western", "neo-western": "Modern western", superhero: "Süper kahraman",
    "superhero film": "Süper kahraman", heist: "Soygun", "heist film": "Soygun", disaster: "Felaket", spy: "Casus",
    satire: "Hiciv", sitcom: "Durum komedisi", "teen": "Gençlik", "coming-of-age": "Gençlik", "martial arts": "Dövüş",
    "neo-noir": "Kara film", "film noir": "Kara film", "war film": "Savaş", "dram": "Dram", "korku": "Korku",
  };
  const trGenre = (g: string) => GENRE_TR[g.trim().toLocaleLowerCase("tr-TR")] ?? GENRE_TR[g.trim().toLowerCase()] ?? g.trim().charAt(0).toLocaleUpperCase("tr-TR") + g.trim().slice(1);

  async function load() {
    const [t0, r] = await Promise.all([api.titles.list().catch(() => []), api.reviews.list("title").catch(() => [])]);
    const t = t0.map((x) => ({ ...x, genres: [...new Set(x.genres.map(trGenre))] }));
    titles = t;
    reviews = r;
    loaded = true;
    if (detail) detail = items.find((i) => i.r.id === detail?.r.id) ?? null;
  }

  /** İki tıkla kaldırma: puanla birlikte film/dizi de arşivden gider. */
  let armedRemove = $state(false);
  async function removeTitle(d: Item) {
    if (!armedRemove) {
      armedRemove = true;
      setTimeout(() => (armedRemove = false), 3500);
      return;
    }
    armedRemove = false;
    try {
      await api.reviews.remove(d.r.id);
      detail = null;
      notify(`${d.t.name} arşivden kaldırıldı`, "check");
      await load();
    } catch (e) {
      notify(String(e), "info");
    }
  }

  onMount(() => {
    void load();
    void toplulukYukle();
    const stops = [on("titles-changed", () => void load()), on("reviews-changed", () => void load())];
    return () => {
      for (const s of stops) void s.then((f) => f());
    };
  });

  const byId = $derived(new Map(titles.map((t) => [t.id, t])));
  const items: Item[] = $derived(reviews.flatMap((r) => (byId.has(r.subjectId) ? [{ t: byId.get(r.subjectId)!, r }] : [])));

  // Aramadan gelen istek: o film/dizinin ayrıntısını aç.
  $effect(() => {
    void focus.n;
    if (!loaded) return;
    const id = untrack(() => takeFocus("title"));
    const it = id ? untrack(() => items.find((x) => x.t.id === id)) : null;
    if (it) detail = it;
  });

  type Group = "search" | "genre" | "kind" | "score" | "status" | "rec" | "people";
  function passes(i: Item, skip?: Group): boolean {
    const q = search.trim().toLocaleLowerCase("tr-TR");
    if (skip !== "search" && q && !`${i.t.name} ${i.t.original ?? ""} ${i.t.directors.join(" ")} ${i.t.cast.join(" ")} ${i.r.oneLiner ?? ""}`.toLocaleLowerCase("tr-TR").includes(q)) return false;
    if (skip !== "genre" && genres.length && !genres.every((g) => i.t.genres.includes(g))) return false;
    if (skip !== "kind" && kinds.length && !kinds.includes(i.t.kind)) return false;
    if (skip !== "score" && minScore && (i.r.overall ?? 0) < minScore) return false;
    if (skip !== "status" && statuses.length && !statuses.includes(i.r.status ?? "")) return false;
    if (skip !== "rec" && recs.length && !recs.includes(i.r.recommend ?? "")) return false;
    if (skip !== "people" && people.length && !people.every((p) => i.t.directors.includes(p) || i.t.cast.includes(p))) return false;
    return true;
  }

  const shown = $derived.by(() => {
    const list = items.filter((i) => passes(i));
    const by: Record<Sort, (a: Item, b: Item) => number> = {
      score: (a, b) => (b.r.overall ?? -1) - (a.r.overall ?? -1) || a.t.name.localeCompare(b.t.name, "tr"),
      rated: (a, b) => b.r.updatedAt - a.r.updatedAt,
      year: (a, b) => (b.t.year ?? 0) - (a.t.year ?? 0),
      name: (a, b) => a.t.name.localeCompare(b.t.name, "tr"),
    };
    return list.sort(by[sort]);
  });

  const countFor = (skip: Group, test: (i: Item) => boolean) => items.filter((i) => passes(i, skip) && test(i)).length;
  const genreCounts = $derived.by(() => {
    const freq = new Map<string, number>();
    for (const i of items) for (const g of i.t.genres) freq.set(g, (freq.get(g) ?? 0) + 1);
    return [...freq.keys()]
      .sort((a, b) => (freq.get(b) ?? 0) - (freq.get(a) ?? 0) || a.localeCompare(b, "tr"))
      .map((g) => [g, countFor("genre", (i) => [...genres, g].every((x) => i.t.genres.includes(x)))] as [string, number]);
  });
  /** Üstteki tür sekmeleri: arşivdeki bütün türler, en çok kayıt olandan aza. */
  const genreTabs = $derived.by(() => {
    const freq = new Map<string, number>();
    for (const i of items) for (const g of i.t.genres) freq.set(g, (freq.get(g) ?? 0) + 1);
    return [...freq].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0], "tr"));
  });
  const genreList = $derived(allGenres ? genreCounts : genreCounts.filter(([g], i) => i < 8 || genres.includes(g)));
  // Yönetmenler: en az iki kayıtta geçenler ("Christopher Nolan filmleri").
  const directorList = $derived.by(() => {
    const freq = new Map<string, number>();
    for (const i of items) for (const d of i.t.directors) freq.set(d, (freq.get(d) ?? 0) + 1);
    return [...freq.entries()].filter(([d, n]) => n >= 2 || people.includes(d)).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([d]) => d);
  });
  // Oyuncular: arşivde en çok geçenler; arama kutusuyla tüm oyuncular arasında aranır.
  const actorCounts = $derived.by(() => {
    const freq = new Map<string, number>();
    for (const i of items) for (const a of i.t.cast) freq.set(a, (freq.get(a) ?? 0) + 1);
    return [...freq].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0], "tr"));
  });
  const actorList = $derived.by(() => {
    const q = actorQ.trim().toLocaleLowerCase("tr-TR");
    if (q) return actorCounts.filter(([a]) => a.toLocaleLowerCase("tr-TR").includes(q)).slice(0, 12).map(([a]) => a);
    const top = actorCounts.filter(([a, n]) => n >= 2 || people.includes(a));
    return (allActors ? top : top.slice(0, 8)).map(([a]) => a);
  });
  function showPerson(name: string) {
    detail = null;
    people = [name];
  }
  const active = $derived(genres.length + kinds.length + (minScore ? 1 : 0) + statuses.length + recs.length + people.length + (search.trim() ? 1 : 0));
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  function clearAll() {
    genres = [];
    kinds = [];
    minScore = 0;
    statuses = [];
    recs = [];
    people = [];
    search = "";
  }

  const src = (p: string | null) => (!p ? null : /^(https?:|data:)/.test(p) ? p : api.fileSrc(p));
  const metaLine = (t: Title) =>
    [t.year, t.kind === "series" ? (t.seasons ? `${t.seasons} sezon` : "Dizi") : t.runtime ? `${Math.floor(t.runtime / 60)} sa ${t.runtime % 60} dk` : "Film"]
      .filter(Boolean)
      .join(" · ");
  const progress = (r: Review) => (r.extra?.season ? `S${r.extra.season}${r.extra.episode ? ` · B${r.extra.episode}` : ""}` : null);

  // ---- ekleme ----
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onAddSearch() {
    clearTimeout(searchTimer);
    const term = addSearch.trim();
    if (term.length < 2) {
      hits = [];
      return;
    }
    searchTimer = setTimeout(async () => {
      searching = true;
      try {
        hits = await api.titles.search(term);
      } catch (e) {
        hits = [];
        notify(`Wikipedia'ya ulaşılamadı: ${e}`, "info");
      } finally {
        searching = false;
      }
    }, 450);
  }

  async function addHit(h: TitleHit | null) {
    try {
      const t = await api.titles.add(h, addSearch.trim(), manualKind);
      adding = false;
      const existing = reviews.find((r) => r.subjectId === t.id) ?? null;
      rating = { title: t, review: existing, fresh: !existing };
      await load();
    } catch (e) {
      notify(String(e), "info");
    }
  }

  function roll() {
    const pool = shown.filter((i) => i.r.status === "watchlist" || (i.r.recommend !== "no" && i.r.status !== "dropped"));
    const list = pool.length ? pool : shown;
    if (!list.length) return notify("Bu filtrede film yok", "info");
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

  function openDetail(i: Item) {
    detail = i;
    revealed = [];
  }

  const subjectOf = (t: Title) => ({
    id: t.id,
    name: t.name,
    cover: t.poster,
    line1: [t.genres.slice(0, 4).join(" · "), t.directors[0]].filter(Boolean).join(" — "),
    line2: metaLine(t),
    series: t.kind === "series",
  });
  // Sinema bandı: arşivin özeti ve şu an izlenenler.
  const ozet = $derived.by(() => {
    const puanli = items.filter((i) => i.r.overall != null);
    return {
      film: items.filter((i) => i.t.kind !== "series").length,
      dizi: items.filter((i) => i.t.kind === "series").length,
      ort: puanli.length ? puanli.reduce((a, i) => a + (i.r.overall ?? 0), 0) / puanli.length : null,
      sirada: items.filter((i) => i.r.status === "watchlist").length,
      izleniyor: items.filter((i) => i.r.status === "watching").slice(0, 3),
    };
  });
  const fmtDay = (ms: number) => new Date(ms).toLocaleDateString("tr-TR", { day: "numeric", month: "long", year: "numeric" });
</script>

<div class="arc">
  <header class="sinema">
    <span class="perde sol" aria-hidden="true"></span>
    <span class="perde sag" aria-hidden="true"></span>
    <div class="tabela">
      <div class="ampul" aria-hidden="true"></div>
      <b>SİNEMA ODASI</b>
      <button class="sor" onclick={roll} disabled={!shown.length} title="Arşivinden rastgele bir film ya da dizi seçer">🎲 Bu akşam ne izlesek?</button>
      <button class="sor" onclick={() => secAc("film")} title="Arkadaşlarını çağır, izleneceklerinizden birlikte oylayın">Arkadaşlarla seç</button>
      <div class="ampul ters" aria-hidden="true"></div>
    </div>
    <div class="bilet">
      <span><b class="tnum">{ozet.film}</b>film</span>
      <span><b class="tnum">{ozet.dizi}</b>dizi</span>
      <span><b class="tnum">{ozet.ort == null ? "–" : fmtScore(ozet.ort)}</b>ortalama</span>
      <span><b class="tnum">{ozet.sirada}</b>izlenecek</span>
    </div>
    {#if ozet.izleniyor.length}
      <div class="simdi">
        <small>Şu an izliyorsun</small>
        {#each ozet.izleniyor as i (i.r.id)}
          <button onclick={() => openDetail(i)} title={i.t.name}>
            {#if src(i.t.poster)}<img src={src(i.t.poster)} alt="" />{:else}<span class="ph-k">{i.t.name.slice(0, 1)}</span>{/if}
            <span>{i.t.name}{#if progress(i.r)}<em>{progress(i.r)}</em>{/if}</span>
          </button>
        {/each}
      </div>
    {/if}
  </header>

  <div class="layout">
    <section class="panel main">
      <div class="spread bar">
        <div class="row">
          <h2 class="h2"><Icon name="film" />Film ve Dizi</h2>
          <span class="sub tnum">{shown.length} kayıt</span>
        </div>
        <div class="row">
          <input class="search" type="search" placeholder="Ad, yönetmen, oyuncu…" bind:value={search} />
          <select bind:value={sort} onchange={() => void setJson("films.sort", sort)} aria-label="Sırala">
            {#each SORTS as [s, label] (s)}<option value={s}>{label}</option>{/each}
          </select>
          <button class="btn ghost filt" onclick={() => (drawer = true)}><Icon name="list" size={16} />Filtrele{active ? ` · ${active}` : ""}</button>
          <button class="btn" onclick={() => ((adding = true), (addSearch = ""), (hits = []))}><Icon name="plus" size={17} />Film / dizi ekle</button>
        </div>
      </div>

      {#if genreTabs.length}
        <div class="gtabs" role="tablist" aria-label="Türler">
          <button role="tab" aria-selected={!genres.length} onclick={() => (genres = [])}>Tümü <span class="tnum">{items.length}</span></button>
          {#each genreTabs as [g, n] (g)}
            <button role="tab" aria-selected={genres.length === 1 && genres[0] === g} onclick={() => (genres = genres.length === 1 && genres[0] === g ? [] : [g])}>{g} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      {/if}

      {#if active}
        <div class="active">
          {#if search.trim()}<button class="ac" onclick={() => (search = "")}>“{search.trim()}” <Icon name="x" size={12} /></button>{/if}
          {#each kinds as k (k)}<button class="ac" onclick={() => (kinds = toggle(kinds, k))}>{KINDS.find(([x]) => x === k)?.[1]} <Icon name="x" size={12} /></button>{/each}
          {#each genres as g (g)}<button class="ac" onclick={() => (genres = toggle(genres, g))}>{g} <Icon name="x" size={12} /></button>{/each}
          {#each people as p (p)}<button class="ac" onclick={() => (people = toggle(people, p))}>{p} <Icon name="x" size={12} /></button>{/each}
          {#if minScore}<button class="ac" onclick={() => (minScore = 0)}>Puan {minScore}+ <Icon name="x" size={12} /></button>{/if}
          {#each statuses as s (s)}<button class="ac" onclick={() => (statuses = toggle(statuses, s))}>{statusLabel(s as never)} <Icon name="x" size={12} /></button>{/each}
          {#each recs as r (r)}<button class="ac" onclick={() => (recs = toggle(recs, r))}>{recommendLabel(r as never, "title")} <Icon name="x" size={12} /></button>{/each}
          <button class="link" onclick={clearAll}>Temizle</button>
        </div>
      {/if}

      {#if loaded && !items.length}
        <div class="empty">
          <Icon name="film" size={40} />
          <h3>Arşivin boş</h3>
          <p class="sub">
            İzlediğin bir filmi ya da diziyi <b>5 kısa soruyla</b> puanla: hikâye, oyunculuk, yönetmenlik, tempo, keyif.<Bilgi>Afiş, Türkçe özet, yönetmen ve oyuncular kendiliğinden gelir. İzlemek istediklerini de "İzlenecek" olarak ekleyebilirsin.</Bilgi></p>
          <button class="btn" onclick={() => ((adding = true), (addSearch = ""), (hits = []))}><Icon name="plus" size={17} />İlk filmini ekle</button>
        </div>
      {:else}
        <div class="grid">
          {#each shown as i (i.r.id)}
            {@const rec = recommendOf(i.r.recommend)}
            <button class="card tembel" class:picked={pick === i && !rolling} onclick={() => openDetail(i)} title={i.t.name}>
              <div class="cv">
                {#if src(i.t.poster)}<img src={src(i.t.poster)} alt="" loading="lazy" />{:else}<span class="ph">{i.t.name}</span>{/if}
                <span class={`score tone-${scoreTone(i.r.overall)}`}>{i.r.overall == null ? "İzlenecek" : fmtScore(i.r.overall)}</span>
                {#if rec}<span class="rec" title={recommendLabel(rec.id, "title")}>{rec.icon}</span>{/if}
                <span class="st">{progress(i.r) ?? (i.t.kind === "series" ? "Dizi" : "Film")}</span>
                {#if topluluk.puanlar[`${i.r.subjectKind}:${i.r.subjectId}`]}{@const tp = topluluk.puanlar[`${i.r.subjectKind}:${i.r.subjectId}`]}<span class="tpr" title={`Topluluk ortalaması · ${tp.sayi} kişi`}><Icon name="users" size={12} />{fmtScore(tp.ort)}</span>{/if}
              </div>
              <b class="nm">{i.t.name}</b>
              {#if i.r.oneLiner}<span class="one">“{i.r.oneLiner}”</span>{/if}
              <span class="sub small tnum">{metaLine(i.t)}</span>
            </button>
          {:else}
            <div class="none">
              <p class="sub">Bu filtrelere uyan kayıt yok.</p>
              <button class="link" onclick={clearAll}>Filtreleri temizle</button>
            </div>
          {/each}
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
        <span class="gl">Ne izledin?</span>
        <div class="seg" role="radiogroup" aria-label="Film ya da dizi">
          <button role="radio" aria-checked={!kinds.length} onclick={() => (kinds = [])}>Hepsi</button>
          {#each KINDS as [k, label] (k)}
            {@const n = countFor("kind", (i) => i.t.kind === k)}
            <button role="radio" aria-checked={kinds.length === 1 && kinds[0] === k} disabled={!n && !kinds.includes(k)} onclick={() => (kinds = kinds.length === 1 && kinds[0] === k ? [] : [k])}>{label} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">En az puan</span>
        <div class="seg" role="radiogroup" aria-label="En az puan">
          <button role="radio" aria-checked={!minScore} onclick={() => (minScore = 0)}>Hepsi</button>
          {#each SCORES as sc (sc)}
            <button role="radio" aria-checked={minScore === sc} onclick={() => (minScore = minScore === sc ? 0 : sc)}>{sc}+</button>
          {/each}
        </div>
        <span class="hint">{minScore ? `${minScore} ve üstü puan verdiklerin: ${countFor("score", (i) => (i.r.overall ?? 0) >= minScore)} kayıt` : "Bir eşik seç: 9+ seçince 9 ve üstü, 7+ seçince 7 ve üstü hepsi görünür."}</span>
      </div>

      <div class="grp">
        <span class="gl">Durum</span>
        <div class="chips">
          {#each TITLE_STATUS as st (st.id)}
            {@const n = countFor("status", (i) => i.r.status === st.id)}
            <button class="chip" aria-pressed={statuses.includes(st.id)} disabled={!n && !statuses.includes(st.id)} onclick={() => (statuses = toggle(statuses, st.id))}>{st.label} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">Tavsiye</span>
        <div class="chips">
          {#each RECOMMEND as r (r.id)}
            {@const n = countFor("rec", (i) => i.r.recommend === r.id)}
            <button class="chip" aria-pressed={recs.includes(r.id)} disabled={!n && !recs.includes(r.id)} onclick={() => (recs = toggle(recs, r.id))}>{r.icon} {recommendLabel(r.id, "title")} <span class="tnum">{n}</span></button>
          {/each}
        </div>
      </div>

      <div class="grp">
        <span class="gl">Tür <em>birden çok seçilebilir</em></span>
        <div class="chips">
          {#each genreList as [g, n] (g)}
            <button class="chip" aria-pressed={genres.includes(g)} disabled={!n && !genres.includes(g)} onclick={() => (genres = toggle(genres, g))}>{g} <span class="tnum">{n}</span></button>
          {:else}
            <span class="hint">Ekledikçe türler burada çıkar.</span>
          {/each}
        </div>
        {#if genreCounts.length > 8}
          <button class="link sm" onclick={() => (allGenres = !allGenres)}>{allGenres ? "Daha az göster" : `Tümünü göster (${genreCounts.length})`}</button>
        {/if}
      </div>

      {#if directorList.length}
        <div class="grp">
          <span class="gl">Yönetmen</span>
          <div class="chips">
            {#each directorList as d (d)}
              {@const n = countFor("people", (i) => [...people, d].every((x) => i.t.directors.includes(x) || i.t.cast.includes(x)))}
              <button class="chip" aria-pressed={people.includes(d)} disabled={!n && !people.includes(d)} onclick={() => (people = toggle(people, d))}>{d} <span class="tnum">{n}</span></button>
            {/each}
          </div>
        </div>
      {/if}

      {#if actorCounts.length}
        <div class="grp">
          <span class="gl">Oyuncu</span>
          <input class="aq" type="search" placeholder="Oyuncu ara…" bind:value={actorQ} />
          <div class="chips">
            {#each actorList as a (a)}
              {@const n = countFor("people", (i) => [...people, a].every((x) => i.t.directors.includes(x) || i.t.cast.includes(x)))}
              <button class="chip" aria-pressed={people.includes(a)} disabled={!n && !people.includes(a)} onclick={() => (people = toggle(people, a))}>{a} <span class="tnum">{n}</span></button>
            {:else}
              <span class="hint">{actorQ.trim() ? "Bu adla oyuncu yok." : "Birden çok kayıtta geçen oyuncu yok; adını arayabilirsin."}</span>
            {/each}
          </div>
          {#if !actorQ.trim() && actorCounts.filter(([, n]) => n >= 2).length > 8}
            <button class="link sm" onclick={() => (allActors = !allActors)}>{allActors ? "Daha az göster" : "Tümünü göster"}</button>
          {/if}
        </div>
      {/if}
      <button class="btn show" onclick={() => (drawer = false)}>{shown.length} kaydı göster</button>
    </aside>
  </div>
</div>

{#if pick}
  {@const p = pick}
  <div class="back" role="presentation" use:pencere={() => (pick = null)} onclick={(e) => e.target === e.currentTarget && (pick = null)}>
    <div class="dlg panel pickd" role="dialog" aria-label="Bana bir film seç">
      <span class="sub small up">🎲 {rolling ? "Seçiliyor…" : "Bu akşam bunu izle"}</span>
      <div class="pcv" class:spin={rolling}>
        {#if src(p.t.poster)}<img src={src(p.t.poster)} alt="" />{:else}<span class="ph">{p.t.name}</span>{/if}
      </div>
      <h3>{p.t.name}</h3>
      {#if !rolling}
        <span class="sub small">{metaLine(p.t)}</span>
        {#if p.r.oneLiner}<span class="one">“{p.r.oneLiner}”</span>{/if}
      {/if}
      <div class="row center">
        <button class="btn ghost" onclick={roll} disabled={rolling}><Icon name="shuffle" size={16} />Başka seç</button>
        <button class="btn" disabled={rolling} onclick={() => { const it = p; openDetail(it); pick = null; }}>Ayrıntılar</button>
      </div>
    </div>
  </div>
{/if}

{#if detail}
  {@const d = detail}
  {@const rec = recommendOf(d.r.recommend)}
  <div class="back" role="presentation" use:pencere={() => (detail = null)} onclick={(e) => e.target === e.currentTarget && (detail = null)}>
    <div class="dlg panel det" role="dialog" aria-label={d.t.name}>
      <div class="dhead">
        {#if src(d.t.poster)}<img class="dcover" src={src(d.t.poster)} alt="" />{/if}
        <div class="dtx">
          <div class="spread">
            <h3>{d.t.name}</h3>
            <button class="x" onclick={() => (detail = null)} title="Kapat"><Icon name="x" size={18} /></button>
          </div>
          <span class="sub small">{[d.t.original, metaLine(d.t)].filter(Boolean).join(" · ")}</span>
          {#if d.t.genres.length}<div class="tags">{#each d.t.genres as g (g)}<span class="chip">{g}</span>{/each}</div>{/if}
          <div class="big">
            {#if d.r.overall != null}<b class={`tone-${scoreTone(d.r.overall)}`}>{fmtScore(d.r.overall)}</b><span class="sub">/ 10</span>{/if}
            {#if rec}<span class="chip">{rec.icon} {recommendLabel(rec.id, "title")}</span>{/if}
            {#if d.r.status}<span class="chip">{statusLabel(d.r.status)}</span>{/if}
            {#if progress(d.r)}<span class="chip">Kaldığın yer: {progress(d.r)}</span>{/if}
          </div>
          {#if d.r.oneLiner}<span class="one big1">“{d.r.oneLiner}”</span>{/if}
        </div>
      </div>
      {#if d.t.summary}<p class="summary">{d.t.summary}</p>{/if}
      <ToplulukPuani anahtar={`${d.r.subjectKind}:${d.r.subjectId}`} />

      <div class="meta small sub">
        {#if d.t.directors.length}
          <span>{d.t.kind === "series" ? "Yaratıcı" : "Yönetmen"}: {#each d.t.directors as p, i (p)}{#if i}, {/if}<button class="pn" title="Arşivdeki diğer yapımları" onclick={() => showPerson(p)}>{p}</button>{/each}</span>
        {/if}
        {#if d.t.cast.length}
          <span>Oyuncular: {#each d.t.cast as p, i (p)}{#if i}, {/if}<button class="pn" title="Arşivde oynadığı diğer filmler ve diziler" onclick={() => showPerson(p)}>{p}</button>{/each}</span>
        {/if}
        {#if d.r.extra?.where}<span>Nerede: <b>{d.r.extra.where}</b></span>{/if}
        {#if d.r.extra?.with}<span>Kiminle: <b>{d.r.extra.with}</b></span>{/if}
        {#if d.r.finishedAt}<span>İzleme: {fmtDay(d.r.finishedAt)}</span>{/if}
      </div>
      {#if d.r.overall != null}
        <div class="bars">
          {#each TITLE_QUESTIONS as q (q.key)}
            {@const v = d.r.scores[q.key]}
            <div class="br">
              <span class="small">{q.icon} {q.label}</span>
              <span class="track"><span class="fill" style={`width:${v == null ? 0 : v * 10}%`}></span></span>
              <span class="tnum bv">{v ?? "Yok"}</span>
            </div>
          {/each}
        </div>
      {/if}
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
        <button class="link sm" onclick={() => api.titles.pickPoster(d.t.id).then((ok) => ok && notify("Afiş değişti", "image")).catch((e) => notify(String(e), "info"))}>Afiş seç</button>
        <button class="link sm" onclick={() => api.titles.refresh(d.t.id).then(() => notify("Bilgiler yenileniyor", "check"))}>Bilgileri yenile</button>
        <span class="row">
          <button class="btn ghost danger" class:armed={armedRemove} onclick={() => removeTitle(d)} title="Puanı ve kaydı arşivden siler">
            <Icon name="trash" size={16} />{armedRemove ? "Emin misin? Tekrar bas" : "Arşivden kaldır"}
          </button>
          <button class="btn" onclick={() => (rating = { title: d.t, review: d.r, fresh: false })}><Icon name="edit" size={16} />Düzenle</button>
        </span>
      </div>
      <p class="sub small credit">Bilgiler: Wikipedia ve Wikidata · afiş: Wikipedia, iTunes ya da TVmaze</p>
    </div>
  </div>
{/if}

{#if adding}
  <div class="back" role="presentation" use:pencere={() => (adding = false)} onclick={(e) => e.target === e.currentTarget && (adding = false)}>
    <div class="dlg panel" role="dialog" aria-label="Film ya da dizi ekle">
      <div class="spread">
        <h3 class="h2"><Icon name="film" />Hangi film ya da dizi?</h3>
        <button class="x" onclick={() => (adding = false)} title="Kapat"><Icon name="x" size={18} /></button>
      </div>
      <input class="search wide" data-odak type="search" placeholder="Adı (Türkçe ya da orijinal): Inception, Breaking Bad…" bind:value={addSearch} oninput={onAddSearch} />
      <div class="flist">
        {#if searching}<p class="sub small pad">Aranıyor…</p>{/if}
        {#each hits as h (h.wikiTitle)}
          <button class="hit" onclick={() => addHit(h)}>
            {#if h.image}<img src={h.image} alt="" />{:else}<span class="hph"><Icon name="film" size={16} /></span>{/if}
            <span class="htx"><b>{h.name}</b><span class="sub small">{h.kind === "series" ? "Dizi" : "Film"} · {h.description}</span></span>
          </button>
        {/each}
        {#if addSearch.trim().length >= 2 && !searching}
          <div class="hit manual">
            <span class="hph"><Icon name="plus" size={16} /></span>
            <span class="htx"><b>“{addSearch.trim()}” adıyla ekle</b><span class="sub small">Bulunamadıysa: bilgisiz, yalnızca adıyla</span></span>
            <select bind:value={manualKind} aria-label="Tür"><option value="movie">Film</option><option value="series">Dizi</option></select>
            <button class="btn ghost sm" onclick={() => addHit(null)}>Ekle</button>
          </div>
        {:else}
          {#if !hits.length && !searching}<p class="sub small pad">Adını yaz; afiş, özet ve oyuncular Wikipedia'dan gelir. Türkçe adla bulunmazsa orijinal adını dene.</p>{/if}
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if rating}
  {@const rt = rating}
  <RatingCard
    kind="title"
    subject={subjectOf(rt.title)}
    review={rt.review}
    onclose={() => (rating = null)}
    onsaved={() => void load()}
    ondeleted={() => ((detail = null), void load())}
    ondismiss={() => rt.fresh && void api.titles.discard(rt.title.id).then(load)}
  />
{/if}

<style>
  .arc { display: flex; flex-direction: column; gap: 16px; max-width: 1600px; margin: 0 auto; }
  .panel { display: flex; flex-direction: column; gap: 14px; }

  .sinema {
    position: relative; overflow: hidden; display: flex; align-items: center; gap: 22px; flex-wrap: wrap; justify-content: center;
    padding: 22px 90px; margin-bottom: 16px; border-radius: 20px; border: 1px solid rgba(227, 194, 112, 0.28);
    background: radial-gradient(ellipse at 50% -20%, rgba(255, 214, 140, 0.18), transparent 60%), linear-gradient(180deg, #1d1418, #121014);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.4);
  }
  .perde { position: absolute; top: 0; bottom: 0; width: 78px; pointer-events: none;
    background: repeating-linear-gradient(90deg, #5a121d 0 9px, #8a1f2e 9px 15px, #6b1724 15px 22px); box-shadow: inset 0 -30px 40px rgba(0, 0, 0, 0.45); }
  .perde.sol { left: 0; border-radius: 0 0 60% 0 / 0 0 22% 0; }
  .perde.sag { right: 0; border-radius: 0 0 0 60% / 0 0 0 22%; }
  .perde::after { content: ""; position: absolute; left: 0; right: 0; top: 0; height: 16px; background: linear-gradient(180deg, #c9a14a, #8a6a2a); box-shadow: 0 3px 6px rgba(0, 0, 0, 0.4); }
  .tabela { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 10px 22px; border-radius: 12px; background: #0d0b0d; box-shadow: inset 0 0 0 2px rgba(227, 194, 112, 0.5), 0 0 30px rgba(227, 194, 112, 0.12); }
  .tabela b { font-family: var(--f-display); font-size: 26px; letter-spacing: 0.16em; color: var(--gold-glow); text-shadow: 0 0 14px rgba(227, 194, 112, 0.5); }
  .sor { border: 1px solid rgba(227, 194, 112, 0.35); background: rgba(227, 194, 112, 0.08); color: var(--text); font: inherit; font-size: 12.5px; font-weight: 600; padding: 3px 12px; border-radius: 999px; cursor: pointer; }
  .sor:hover:not(:disabled) { background: rgba(227, 194, 112, 0.2); border-color: var(--gold); }
  .sor:disabled { opacity: 0.5; cursor: default; }
  /* 14 ampul: üç grup sırayla yanar (tek tek değil, üç katman). */
  .ampul { position: relative; width: 210px; height: 14px; margin: -4px 0; background: radial-gradient(circle, rgba(255, 227, 160, 0.35) 2.6px, transparent 3.2px) 0 0 / 15px 14px; }
  .ampul::before, .ampul::after { content: ""; position: absolute; inset: 0; background: radial-gradient(circle at 7.5px 7px, #ffe3a0 2.6px, rgba(255, 207, 107, 0.42) 3.4px, transparent 7px) 0 0 / 45px 14px; animation: ampul 1.6s steps(8) infinite; }
  .ampul::after { background-position-x: 15px; animation-delay: -1.07s; }
  .ampul.ters::before { background-position-x: 30px; }
  @keyframes ampul { 0%, 100% { opacity: 1; } 50% { opacity: 0; } }
  .bilet { display: flex; gap: 0; border-radius: 12px; border: 1px dashed rgba(227, 194, 112, 0.4); background: rgba(227, 194, 112, 0.05); }
  .bilet span { display: flex; flex-direction: column; align-items: center; padding: 8px 14px; font-size: 12px; color: var(--muted); border-left: 1px dashed rgba(227, 194, 112, 0.3); }
  .bilet span:first-child { border-left: 0; }
  .bilet b { font-family: var(--f-display); font-size: 19px; color: var(--text); }
  .simdi { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .simdi small { font-size: 12px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.1em; }
  .simdi button { display: flex; align-items: center; gap: 8px; padding: 4px 10px 4px 4px; border-radius: 10px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.04); color: var(--text); font-size: 12.5px; cursor: pointer; max-width: 200px; }
  .simdi button:hover { border-color: var(--gold-dim); }
  .simdi img, .ph-k { width: 26px; height: 38px; border-radius: 5px; object-fit: cover; flex: none; }
  .ph-k { display: grid; place-items: center; background: #3a2030; font-weight: 800; }
  .simdi button > span { display: flex; flex-direction: column; text-align: left; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .simdi em { font-style: normal; font-size: 12px; color: var(--gold); }
  @media (max-width: 900px) { .sinema { padding: 18px 60px; } .perde { width: 48px; } }
  @media (prefers-reduced-motion: reduce) { .ampul::before, .ampul::after { animation: none; } }
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 270px; gap: 16px; align-items: start; }
  .bar { flex-wrap: wrap; row-gap: 10px; }
  .bar h2 { margin: 0; }
  .search { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; width: 200px; color: var(--text); }
  .search.wide { width: 100%; }
  select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; color: var(--text); }
  .filt { display: none; }
  .gtabs { display: flex; gap: 6px; overflow-x: auto; padding-bottom: 4px; scrollbar-width: thin; }
  .gtabs button { flex: none; display: inline-flex; align-items: center; gap: 6px; padding: 7px 14px; border-radius: 999px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--muted); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
  .gtabs button:hover { color: var(--text); }
  .gtabs button span { font-size: 12px; color: var(--dim); font-weight: 700; }
  .gtabs button[aria-selected="true"] { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.12); }
  .gtabs button[aria-selected="true"] span { color: var(--gold-dim); }
  .active { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .ac { display: inline-flex; align-items: center; gap: 5px; border: 1px solid var(--gold-dim); background: rgba(227, 194, 112, 0.12); color: var(--gold-glow); border-radius: 999px; padding: 4px 10px; font-size: 13px; font-weight: 600; }
  .ac:hover { border-color: var(--gold); }

  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 20px 14px; }
  .card { display: flex; flex-direction: column; gap: 3px; text-align: left; border: 0; background: none; padding: 0; color: var(--text); min-width: 0; }
  .cv { position: relative; aspect-ratio: 2 / 3; border-radius: 12px; overflow: hidden; background: linear-gradient(160deg, var(--coal), var(--coal-2)); border: 1px solid var(--line); transition: transform 0.15s, border-color 0.15s, box-shadow 0.15s; }
  .card:hover .cv { transform: translateY(-3px); border-color: var(--gold-dim); box-shadow: 0 12px 26px rgba(0, 0, 0, 0.4); }
  .card.picked .cv { border-color: var(--gold); box-shadow: 0 0 0 2px var(--gold), 0 0 24px rgba(227, 194, 112, 0.35); }
  .cv img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ph { position: absolute; inset: 0; display: grid; place-items: center; padding: 12px; text-align: center; font-family: var(--f-display); font-weight: 700; color: var(--muted); }
  .tpr { position: absolute; left: 8px; bottom: 8px; display: inline-flex; align-items: center; gap: 4px; padding: 3px 8px; border-radius: 999px;
    background: rgba(12, 14, 17, 0.86); border: 1px solid rgba(227, 194, 112, 0.45); color: var(--gold); font-family: var(--f-display); font-weight: 700; font-size: 12.5px; }
  .score { position: absolute; top: 8px; right: 8px; min-width: 38px; text-align: center; padding: 3px 8px; border-radius: 10px; background: rgba(12, 14, 17, 0.9); font-family: var(--f-display); font-weight: 800; font-size: 17px; border: 1px solid currentColor; }
  .rec { position: absolute; left: 8px; bottom: 8px; font-size: 18px; filter: drop-shadow(0 1px 3px rgba(0, 0, 0, 0.8)); }
  .st { position: absolute; right: 6px; bottom: 6px; background: rgba(12, 14, 17, 0.82); color: var(--muted); font-size: 12px; font-weight: 600; padding: 1px 7px; border-radius: 5px; }
  .nm { font-weight: 600; font-size: 14px; margin-top: 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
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

  .filters { position: sticky; top: 0; gap: 18px; max-height: calc(100vh - 140px); overflow: auto; }
  .fhead { padding-bottom: 12px; border-bottom: 1px solid var(--line); }
  .fh { margin: 0; font-family: var(--f-display); font-size: 17px; display: inline-flex; align-items: center; gap: 8px; }
  .grp { display: flex; flex-direction: column; gap: 8px; }
  .gl { font-size: 12px; font-weight: 700; letter-spacing: 0.07em; text-transform: uppercase; color: var(--dim); }
  .gl em { font-style: normal; text-transform: none; letter-spacing: 0; font-weight: 500; margin-left: 4px; }
  .hint { font-size: 12px; color: var(--dim); line-height: 1.4; }
  .seg { display: flex; padding: 3px; gap: 2px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); }
  .seg button { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--muted); font: inherit; font-size: 13px; font-weight: 600; padding: 6px 4px; border-radius: 7px; cursor: pointer; white-space: nowrap; }
  .seg button span { font-size: 12px; color: var(--dim); }
  .seg button:hover:not(:disabled) { color: var(--text); }
  .seg button[aria-checked="true"] { background: var(--gold); color: #1a1408; }
  .seg button[aria-checked="true"] span { color: rgba(26, 20, 8, 0.65); }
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
  .dhead { display: flex; gap: 18px; }
  .dcover { width: 140px; aspect-ratio: 2 / 3; object-fit: cover; border-radius: 12px; flex: none; }
  .dtx { flex: 1; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .dtx h3 { margin: 0; font-family: var(--f-display); font-size: 22px; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
  .big { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
  .big b { font-family: var(--f-display); font-size: 40px; line-height: 1; }
  .big1 { font-size: 15px; -webkit-line-clamp: 4; line-clamp: 4; }
  .bars { display: flex; flex-direction: column; gap: 6px; padding: 12px 14px; border-radius: 12px; background: rgba(255, 255, 255, 0.025); border: 1px solid var(--line); }
  .br { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) 36px; gap: 12px; align-items: center; }
  .track { height: 8px; border-radius: 4px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 4px; background: var(--gold); }
  .bv { text-align: right; font-weight: 700; color: var(--gold-glow); }
  .meta { display: flex; flex-wrap: wrap; gap: 6px 16px; }
  .meta b { color: var(--text); }
  .pn { all: unset; cursor: pointer; color: var(--text); font-weight: 600; }
  .pn:hover { color: var(--gold); text-decoration: underline; }
  .aq { margin: 2px 0 4px; padding: 6px 10px; border-radius: 8px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.03); color: var(--text); font: inherit; font-size: 13px; }
  .notes { white-space: pre-wrap; line-height: 1.55; padding: 12px 14px; border-radius: 12px; background: rgba(255, 255, 255, 0.025); border: 1px solid var(--line); }
  .spoil { border: 0; padding: 0 4px; border-radius: 4px; background: var(--coal-2); color: transparent; text-shadow: 0 0 8px rgba(255, 255, 255, 0.5); cursor: pointer; font: inherit; }
  .sp { background: rgba(255, 255, 255, 0.06); border-radius: 4px; padding: 0 4px; }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  .danger:hover { color: #ff9a9a; border-color: rgba(224, 106, 106, 0.6); }
  .danger.armed { color: #fff; background: var(--bad); border-color: var(--bad); }

  .flist { overflow: auto; display: flex; flex-direction: column; gap: 2px; border: 1px solid var(--line); border-radius: 12px; padding: 6px; min-height: 120px; max-height: 420px; }
  .hit { display: flex; align-items: center; gap: 12px; text-align: left; border: 0; background: transparent; color: var(--text); padding: 6px 8px; border-radius: 9px; }
  .hit:hover { background: rgba(255, 255, 255, 0.05); }
  .hit img, .hph { width: 30px; height: 45px; object-fit: cover; border-radius: 6px; flex: none; background: var(--coal-2); display: grid; place-items: center; color: var(--muted); }
  .htx { display: flex; flex-direction: column; min-width: 0; }
  .htx b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pad { padding: 10px; margin: 0; }
  .hit.manual { cursor: default; }
  .hit.manual .htx { flex: 1; }
  .hit.manual select { max-width: 90px; }
  .summary { margin: 0; line-height: 1.55; color: var(--muted); }
  .credit { margin: 0; text-align: right; font-size: 12px; }

  @media (max-width: 1000px) {
    .layout { grid-template-columns: 1fr; }
    .filt { display: inline-flex; }
    .filters { position: fixed; top: 0; right: 0; bottom: 0; z-index: 65; width: min(320px, 88vw); max-height: none; border-radius: 16px 0 0 16px; transform: translateX(105%); transition: transform 0.2s ease; background: var(--night-2); }
    .filters.open { transform: none; box-shadow: -20px 0 60px rgba(0, 0, 0, 0.5); }
    .show { display: inline-flex; justify-content: center; position: sticky; bottom: 0; }
    .shade { display: block; position: fixed; inset: 0; z-index: 64; background: rgba(0, 0, 0, 0.45); }
  }
  @media (max-width: 640px) {
    .dhead { flex-direction: column; }
  }
</style>
