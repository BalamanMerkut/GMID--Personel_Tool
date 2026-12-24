<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import Sekmeler from "../components/Sekmeler.svelte";
  // Müzik: iki ayrı bölüm. Müzik (solda listeler, üstte "Şimdi çalan", şarkılar liste ya da kapak
  // görünümünde) ve Videolar (büyük kapaklı kartlar). Çalma, ekran değişse de sürer (alttaki mini oynatıcı).
  import { onMount, untrack } from "svelte";
  import { api, formatSize, inTauri } from "../api";
  import { dragOut } from "../dragout";
  import ClipTrim from "../components/ClipTrim.svelte";
  import PlaylistEditor from "../components/PlaylistEditor.svelte";
  import { downloadAsClip, downloads, formatDuration, siteLabel } from "../downloads.svelte";
  import { shuffle } from "../fun";
  import Icon from "../Icon.svelte";
  import HoverPreview from "../components/HoverPreview.svelte";
  import type { IconName } from "../icons";
  import { loadStats, stats, toggleFav } from "../library.svelte";
  import { controls, play, player, playQuiet } from "../player.svelte";
  import { getJson, setJson } from "../settings.svelte";
  import { birlikte, ekleListe } from "../birlikte.svelte";
  import { sosyal } from "../social.svelte";
  import { discordaCal, dm, durdur as dmDurdur, gec as dmGec, yenile as dmYenile } from "../discordMuzik.svelte";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import SanalListe from "../components/SanalListe.svelte";
  import type { Clip, Download, UserPlaylist } from "../types";

  let { section, onnavigate }: { section: Section; onnavigate: (id: string) => void } = $props();

  type Section = "music" | "video";
  type Site = "all" | "YouTube" | "X" | "Instagram" | "other";
  /** "auto": görünüme göre (listede liste sırası, "En çok dinlenenler"de dinlenme, yoksa eklenme). */
  type Sort = "auto" | "name" | "artist" | "duration" | "plays";
  type Layout = "list" | "covers";
  const SITES: [Site, string][] = [
    ["all", "Tümü"],
    ["YouTube", "YouTube"],
    ["X", "X"],
    ["Instagram", "Instagram"],
    ["other", "Diğer siteler"],
  ];
  /** "Son eklenenler": en yeni bu kadar şarkı. */
  const RECENT = 30;

  /** Müzikte seçili liste: "all" | "favs" | "recent" | "top" | "my:<id>" | "dl:<ad>". */
  let view = $state("all");
  let sort: Sort = $state(getJson<Sort>("media.sort", "auto"));
  let layout: Layout = $state(getJson<Layout>("media.layout", "list"));
  let site: Site = $state("all");
  let vlist: string | null = $state(null);
  let search = $state("");
  let armed: string | null = $state(null);
  let hovering: string | null = $state(null);
  let hoverT: ReturnType<typeof setTimeout> | undefined;
  /** Önizleme kısa bir gecikmeyle başlar; fare kartların üstünden geçerken her biri açılmasın. */
  function hoverIn(id: string) {
    clearTimeout(hoverT);
    hoverT = setTimeout(() => (hovering = id), 400);
  }
  function hoverOut() {
    clearTimeout(hoverT);
    hovering = null;
  }
  /** Kırpma / Discord'a hazırlama penceresi açık olan video. */
  let trimming: Clip | null = $state(null);

  /** İndirilen videoyu kırpma penceresinin anladığı biçime çevirir (kimlik "dl:…"). */
  /** Kendi çalma listelerim. */
  let myLists: UserPlaylist[] = $state([]);
  let editing: UserPlaylist | "new" | null = $state(null);
  /** Yeni liste açılırken önceden seçili gelecek şarkı. */
  let seed: string | null = $state(null);
  /** "Listeye ekle" menüsü açık olan şarkı. */
  let addFor: string | null = $state(null);
  let armedList = $state(false);

  async function loadLists() {
    myLists = await api.videos.playlists().catch(() => []);
    if (view.startsWith("my:") && !myLists.some((p) => `my:${p.id}` === view)) view = "all";
  }
  onMount(() => {
    loadStats();
    void loadLists();
    void dmYenile();
  });
  // Şarkı silinince listelerden de düşer: sayılar tazelensin.
  let seenCount = -1;
  $effect(() => {
    const n = library.length;
    if (seenCount !== -1 && n !== seenCount) void loadLists();
    seenCount = n;
  });
  const currentList = $derived(view.startsWith("my:") ? (myLists.find((p) => `my:${p.id}` === view) ?? null) : null);

  async function toggleInList(p: UserPlaylist, songId: string) {
    const items = p.items.includes(songId) ? p.items.filter((x) => x !== songId) : [...p.items, songId];
    try {
      const saved = await api.videos.savePlaylist(p.id, p.name, items);
      myLists = myLists.map((x) => (x.id === saved.id ? saved : x));
      notify(items.length > p.items.length ? `"${p.name}" listesine eklendi` : `"${p.name}" listesinden çıkarıldı`, "check");
    } catch (e) {
      notify(String(e), "info");
    }
  }

  async function deleteList() {
    if (!currentList) return;
    if (!armedList) {
      armedList = true;
      setTimeout(() => (armedList = false), 3000);
      return;
    }
    armedList = false;
    await api.videos.deletePlaylist(currentList.id);
    notify(`"${currentList.name}" silindi`, "trash");
    view = "all";
    await loadLists();
  }

  function onWindowClick(e: MouseEvent) {
    if (addFor && !(e.target as HTMLElement).closest(".addwrap")) addFor = null;
  }

  const library = $derived(downloads.list.filter((d) => d.status === "done"));
  const music = $derived(library.filter((d) => d.audioOnly));
  const videos = $derived(library.filter((d) => !d.audioOnly));
  const added = (d: Download) => d.finishedAt ?? d.createdAt;
  const plays = (d: Download) => stats.plays[d.id] ?? 0;
  const newest = (a: Download, b: Download) => added(b) - added(a);

  const inSite = (d: Download, t: Site): boolean => {
    if (t === "all") return true;
    const s = siteLabel(d.site);
    if (t === "other") return s !== "YouTube" && s !== "X" && s !== "Instagram";
    return s === t;
  };
  const siteCounts = $derived(Object.fromEntries(SITES.map(([t]) => [t, videos.filter((d) => inSite(d, t)).length])));

  const musicLists = $derived([...new Set(music.map((d) => d.playlist).filter((p): p is string => !!p))]);
  const videoLists = $derived([...new Set(videos.map((d) => d.playlist).filter((p): p is string => !!p))]);
  const listCounts = $derived.by(() => {
    const n = new Map<string, number>();
    for (const d of music) if (d.playlist) n.set(d.playlist, (n.get(d.playlist) ?? 0) + 1);
    return n;
  });
  const favSet = $derived(new Set(stats.favs));
  const favSongs = $derived(music.filter((d) => favSet.has(d.id)));
  const topSongs = $derived(
    music
      .filter((d) => plays(d) > 0)
      .sort((a, b) => plays(b) - plays(a))
      .slice(0, RECENT),
  );

  const shelf = $derived<[string, IconName, string, number][]>([
    ["all", "headphones", "Tüm şarkılar", music.length],
    ["favs", "heart", "Favoriler", favSongs.length],
    ["recent", "clock", "Son eklenenler", Math.min(RECENT, music.length)],
    ["top", "trophy", "En çok dinlenenler", topSongs.length],
  ]);

  /** Seçili görünümün şarkıları, kendi sırasıyla. */
  const base = $derived.by((): Download[] => {
    if (section === "video") return videos.filter((d) => inSite(d, site) && (!vlist || d.playlist === vlist));
    if (view === "favs") return favSongs;
    if (view === "recent") return [...music].sort(newest).slice(0, RECENT);
    if (view === "top") return topSongs;
    if (currentList) {
      const byId = new Map(music.map((d) => [d.id, d]));
      return currentList.items.flatMap((id) => byId.get(id) ?? []);
    }
    if (view.startsWith("dl:")) return music.filter((d) => d.playlist === view.slice(3));
    return music;
  });

  const collator = new Intl.Collator("tr-TR", { sensitivity: "base", numeric: true });
  const shown = $derived.by(() => {
    const q = search.trim().toLocaleLowerCase("tr-TR");
    const list = base.filter((d) => !q || `${d.title} ${d.uploader} ${d.playlist ?? ""}`.toLocaleLowerCase("tr-TR").includes(q));
    const s = section === "video" && (sort === "artist" || sort === "plays") ? "auto" : sort;
    if (s === "name") return list.sort((a, b) => collator.compare(a.title, b.title));
    if (s === "artist") return list.sort((a, b) => collator.compare(a.uploader, b.uploader) || collator.compare(a.title, b.title));
    if (s === "duration") return list.sort((a, b) => (b.duration ?? 0) - (a.duration ?? 0));
    if (s === "plays") return list.sort((a, b) => plays(b) - plays(a) || newest(a, b));
    // Kendi listemde ve "En çok dinlenenler"de kendi sırası; diğerlerinde en yeni üstte.
    return currentList || (section === "music" && view === "top") ? list : list.sort(newest);
  });

  const viewName = $derived.by(() => {
    if (view === "favs") return "Favoriler";
    if (view === "recent") return "Son eklenenler";
    if (view === "top") return "En çok dinlenenler";
    if (currentList) return currentList.name;
    if (view.startsWith("dl:")) return view.slice(3);
    return "Tüm şarkılar";
  });
  const autoLabel = $derived(currentList ? "Liste sırası" : section === "music" && view === "top" ? "Dinlenme" : "Eklenme (yeni)");
  const totalTime = (list: Download[]) => list.reduce((s, d) => s + (d.duration ?? 0), 0);
  const sectionSize = $derived((section === "music" ? music : videos).reduce((s, d) => s + (d.size ?? 0), 0));
  const musicTime = $derived(totalTime(music));

  // Müzikler ⇄ Videolar geçişinde video listesi süzgeci sıfırlanır.
  $effect(() => {
    void section;
    untrack(() => (vlist = null));
  });
  function pickView(v: string) {
    view = v;
    armedList = false;
  }
  function setSort(s: Sort) {
    sort = s;
    void setJson("media.sort", s);
  }
  function setLayout(l: Layout) {
    layout = l;
    void setJson("media.layout", l);
  }

  /** Şarkı: oynatıcı öne gelmeden çalar (alttaki çubuk + üstteki kart). Video: oynatıcı açılır. */
  function start(d: Download, queue: Download[]) {
    if (d.audioOnly) playQuiet(d, queue);
    else play(d, queue);
  }
  function startAll(mix: boolean) {
    const q = mix ? shuffle(shown) : shown;
    if (q.length) start(q[0], q);
  }
  const isOn = (d: Download) => player.item?.id === d.id;
  /** Kartın/satırın herhangi bir yerine tıklamak oynatır; içindeki düğmeler (kalp, ekle, sil…) kendi işini yapar. */
  function fromCard(e: MouseEvent, run: () => void) {
    if ((e.target as HTMLElement).closest("button, a, input, .addmenu")) return;
    run();
  }
  function clickSong(d: Download) {
    if (isOn(d)) controls.toggle();
    else start(d, shown);
  }

  async function act(p: Promise<unknown>) {
    try {
      await p;
    } catch (e) {
      notify(String(e), "info");
    }
  }

  function remove(d: Download) {
    if (armed !== d.id) {
      armed = d.id;
      setTimeout(() => armed === d.id && (armed = null), 3000);
      return;
    }
    armed = null;
    void act(api.videos.remove(d.id, true).then(() => notify("Geri Dönüşüm Kutusu'na gönderildi", "trash")));
  }

  const thumbSrc = (t: string | null) => (!t ? null : /^(https?:|data:)/.test(t) ? t : api.fileSrc(t));
  // Açılamayan küçük resim: bir kez onarmayı dene (siteden yeniden ya da videodan kare); olmazsa simge göster.
  let brokenThumbs: Record<string, boolean> = $state({});
  const repairing = new Set<string>();
  async function thumbFailed(d: Download) {
    if (repairing.has(d.id)) {
      brokenThumbs[d.id] = true;
      return;
    }
    repairing.add(d.id);
    const ok = await api.videos.repairThumb(d.id).catch(() => false);
    if (!ok) brokenThumbs[d.id] = true;
  }
  const thumbOf = (d: Download) => (brokenThumbs[d.id] ? null : thumbSrc(d.thumbnail));
  const previewable = (d: Download) => !!d.filePath && /\.(mp4|webm)$/i.test(d.filePath);

  /** Listedeki ayrı kapaklar (çalan yokken üst kartta 4'lü mozaik). */
  const covers = $derived([...new Set(shown.map(thumbOf).filter((t): t is string => !!t))]);
  /** Üst kartın arka planı: çalan şarkının kapağı, yoksa listedeki ilk kapak. */
  const heroThumb = $derived(player.item ? thumbSrc(player.item.thumbnail) : (covers[0] ?? null));
</script>

{#snippet songActions(d: Download)}
  <span class="sacts" class:open={addFor === d.id || armed === d.id}>
    <span class="addwrap">
      <button class="mini" title="Listeye ekle" onclick={() => (addFor = addFor === d.id ? null : d.id)}><Icon name="plus" size={16} /></button>
      {#if addFor === d.id}
        <div class="addmenu">
          <span class="mlabel">Listeye ekle</span>
          {#each myLists as p (p.id)}
            <button class:on={p.items.includes(d.id)} onclick={() => toggleInList(p, d.id)}>
              <span class="ck">{#if p.items.includes(d.id)}<Icon name="check" size={13} />{/if}</span>{p.name}
            </button>
          {/each}
          <button class="new" onclick={() => ((seed = d.id), (addFor = null), (editing = "new"))}><Icon name="plus" size={13} />Yeni liste…</button>
        </div>
      {/if}
    </span>
    {#if d.audioOnly && sosyal.anahtar}
      <button class="mini" title="Discord'da çal (bulunduğun ses kanalında GMID botu çalar)" disabled={dm.gonderiliyor === d.id} onclick={() => discordaCal(d)}><Icon name="discord" size={16} /></button>
    {/if}
    <button class="mini" title="Klasörde göster" onclick={() => act(api.videos.reveal(d.id))}><Icon name="folder" size={16} /></button>
    <button class="mini" class:armed={armed === d.id} title="Sil" onclick={() => remove(d)}>
      <Icon name="trash" size={16} />{#if armed === d.id}<span>Sil?</span>{/if}
    </button>
  </span>
{/snippet}

{#snippet fav(d: Download)}
  {@const f = favSet.has(d.id)}
  <button class="fav" class:on={f} title={f ? "Favorilerden çıkar" : "Favorilere ekle"} aria-pressed={f} onclick={() => toggleFav(d.id)}>
    <Icon name="heart" size={16} />
  </button>
{/snippet}

{#snippet eq(running: boolean)}
  <span class="eq" class:still={!running}><i></i><i></i><i></i></span>
{/snippet}

<div class="md">
  {#if section === "music"}
    <div class="mus">
      <aside class="side" aria-label="Listeler">
        <span class="glabel">Kitaplık</span>
        {#each shelf as [v, icon, label, n] (v)}
          <button class="li" class:on={view === v} onclick={() => pickView(v)}>
            <Icon name={icon} size={16} /><span class="lname">{label}</span><span class="n tnum">{n}</span>
          </button>
        {/each}

        <span class="glabel row2">Listelerim
          <button class="gadd" title="Yeni liste" onclick={() => ((seed = null), (editing = "new"))}><Icon name="plus" size={14} /></button>
        </span>
        {#each myLists as p (p.id)}
          <button class="li" class:on={view === `my:${p.id}`} onclick={() => pickView(`my:${p.id}`)}>
            <Icon name="list" size={16} /><span class="lname">{p.name}</span><span class="n tnum">{p.items.length}</span>
          </button>
        {:else}
          <button class="li ghostli" onclick={() => ((seed = null), (editing = "new"))}><Icon name="plus" size={16} /><span class="lname">Yeni liste</span></button>
        {/each}

        {#if musicLists.length}
          <span class="glabel">İndirilen listeler</span>
          {#each musicLists as p (p)}
            <button class="li" class:on={view === `dl:${p}`} onclick={() => pickView(`dl:${p}`)}>
              <Icon name="download" size={16} /><span class="lname">{p}</span><span class="n tnum">{listCounts.get(p) ?? 0}</span>
            </button>
          {/each}
        {/if}

        <div class="sfoot">
          <span class="sub small tnum">{formatSize(sectionSize)}</span>
          <button class="btn ghost sm" onclick={() => api.openDataFolder("Videolar")}><Icon name="folder" size={15} />Klasör</button>
        </div>
      </aside>

      <div class="main">
        <section class="hero" class:live={!!player.item}>
          {#if heroThumb}<div class="hbg" style:background-image={`url("${heroThumb}")`}></div>{/if}
          <div class="hshade"></div>
          {#if player.item}
            {@const it = player.item}
            <div class="plakli" class:doner={player.playing}>
              <span class="plak" aria-hidden="true"></span>
              <button class="hcover" title="Oynatıcıyı aç" onclick={() => (player.open = true)}>
                {#if thumbSrc(it.thumbnail)}<img src={thumbSrc(it.thumbnail)} alt="" />{:else}<Icon name="headphones" size={40} />{/if}
              </button>
            </div>
            <div class="htx">
              <span class="kicker">{#if player.playing}{@render eq(true)}Şimdi çalıyor{:else}Duraklatıldı{/if}</span>
              <h2 title={it.title}>{it.title}</h2>
              <span class="sub">{[it.uploader, it.playlist].filter(Boolean).join(" · ")}</span>
              {#key player.line}
                <p class="lyric" class:none={!player.line}>{player.line || " "}</p>
              {/key}
              <div class="hacts">
                <button class="bigplay" title={player.playing ? "Duraklat" : "Oynat"} onclick={() => controls.toggle()}>
                  <Icon name={player.playing ? "pause" : "play"} size={24} />
                </button>
                <button class="btn sm" disabled={!shown.length} onclick={() => startAll(true)}><Icon name="shuffle" size={16} />Karıştırarak çal</button>
                <button class="btn ghost sm" onclick={() => (player.open = true)}><Icon name="expand" size={16} />Oynatıcıyı aç</button>
              </div>
            </div>
          {:else}
            <div class="plakli">
              <span class="plak" aria-hidden="true"></span>
              <div class="hcover" class:mosaic={covers.length >= 4} aria-hidden="true">
                {#each covers.length >= 4 ? covers.slice(0, 4) : covers.slice(0, 1) as t (t)}
                  <img src={t} alt="" />
                {:else}
                  <Icon name="headphones" size={40} />
                {/each}
              </div>
            </div>
            <div class="htx">
              <span class="kicker">Liste</span>
              <h2>{viewName}</h2>
              <span class="sub tnum">{shown.length} şarkı{totalTime(shown) ? ` · ${formatDuration(totalTime(shown))}` : ""}</span>
              <div class="hacts">
                <button class="bigplay" title="Hepsini çal" disabled={!shown.length} onclick={() => startAll(false)}><Icon name="play" size={24} /></button>
                <button class="btn sm" disabled={!shown.length} onclick={() => startAll(true)}><Icon name="shuffle" size={16} />Karıştırarak çal</button>
              </div>
            </div>
          {/if}
        </section>
        {#if dm.durum?.kanal}
          {@const ilk = dm.durum.liste[0]}
          <div class="dstrip">
            <Icon name="discord" size={18} />
            <span class="dtx">
              <b>Discord'da çalıyor</b><span class="sub"> · {dm.durum.kanal}</span>
              {#if ilk}<span class="dsong" title={ilk.ad}>{ilk.ad}{#if ilk.isteyen}<span class="sub"> · {ilk.isteyen}</span>{/if}</span>{/if}
              {#if dm.durum.liste.length > 1}<span class="sub tnum">+{dm.durum.liste.length - 1} sırada</span>{/if}
            </span>
            {#if dm.durum.odada}
              <button class="btn ghost sm" onclick={dmGec}><Icon name="next" size={15} />Geç</button>
              <button class="btn ghost sm" onclick={dmDurdur}><Icon name="x" size={15} />Durdur</button>
            {/if}
          </div>
        {/if}

        <div class="bar">
          <div class="btitle">
            <b>{viewName}</b>
            <span class="sub small tnum">{shown.length} şarkı</span>
            {#if sosyal.anahtar && inTauri && shown.length}
              <button class="btn ghost sm" disabled={!!birlikte.asama} title="Bu listedeki şarkıları dinleme odasının sırasına ekle (oda yoksa açılır)" onclick={() => ekleListe(shown, viewName)}>
                <Icon name="headphones" size={15} />{birlikte.asama || (birlikte.odaId ? "Odaya ekle" : "Odada çal")}
              </button>
            {/if}
            {#if currentList}
              <button class="btn ghost sm" onclick={() => (editing = currentList)}><Icon name="edit" size={15} />Düzenle</button>
              <button class="btn ghost sm" class:danger={armedList} onclick={deleteList}><Icon name="trash" size={15} />{armedList ? "Emin misin?" : "Sil"}</button>
            {/if}
          </div>
          <div class="row">
            <input class="search" type="search" placeholder="Ara…" bind:value={search} aria-label="Ara" />
            <select value={sort} onchange={(e) => setSort(e.currentTarget.value as Sort)} aria-label="Sırala">
              <option value="auto">{autoLabel}</option>
              <option value="name">Ada göre</option>
              <option value="artist">Sanatçıya göre</option>
              <option value="duration">Süreye göre</option>
              <option value="plays">En çok dinlenen</option>
            </select>
            <div class="toggle" role="group" aria-label="Görünüm">
              <button aria-pressed={layout === "list"} title="Liste" onclick={() => setLayout("list")}><Icon name="list" size={16} /></button>
              <button aria-pressed={layout === "covers"} title="Kapak" onclick={() => setLayout("covers")}><Icon name="grid" size={16} /></button>
            </div>
          </div>
        </div>

        {#if layout === "list"}
          <div class="tracks" role="list">
            {#if shown.length}
              <div class="thead sub small" aria-hidden="true"><span>#</span><span></span><span>Başlık</span><span></span><span class="r"><Icon name="clock" size={14} /></span><span></span></div>
            {/if}
            {#if shown.length}
            <SanalListe ogeler={shown} anahtar={(d) => d.id} satir={58} satirBosluk={2}>
              {#snippet children(d: Download, i: number)}
              {@const on = isOn(d)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <div class="track" class:on role="listitem" use:dragOut={() => d.filePath} onclick={(e) => fromCard(e, () => clickSong(d))}>
                <span class="tn tnum">{#if on}{@render eq(player.playing)}{:else}{i + 1}{/if}</span>
                <button class="tthumb" title={on ? (player.playing ? "Duraklat" : "Oynat") : "Çal"} onclick={() => clickSong(d)}>
                  {#if thumbOf(d)}<img src={thumbOf(d)} alt="" decoding="async" onerror={() => thumbFailed(d)} />{:else}<Icon name="headphones" size={16} />{/if}
                  <span class="tplay"><Icon name={on && player.playing ? "pause" : "play"} size={18} /></span>
                </button>
                <span class="ttx">
                  <b title={d.title}>{d.title}</b>
                  <span class="sub small">{d.uploader}{#if view === "top" && plays(d)} · {plays(d)} kez{/if}</span>
                </span>
                {@render fav(d)}
                <span class="sub small tnum r">{formatDuration(d.duration ?? 0)}</span>
                {@render songActions(d)}
              </div>
              {/snippet}
            </SanalListe>
            {:else}
              {@render bos()}
            {/if}
          </div>
        {:else}
          <div class="covers">
            {#if shown.length}
            <SanalListe ogeler={shown} anahtar={(d) => d.id} satir={240} enAz={168} bosluk={14} satirBosluk={16}>
              {#snippet children(d: Download)}
              {@const on = isOn(d)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <article class="cover" class:on use:dragOut={() => d.filePath} onclick={(e) => fromCard(e, () => clickSong(d))}>
                <div class="cimg">
                  {#if thumbOf(d)}<img src={thumbOf(d)} alt="" decoding="async" onerror={() => thumbFailed(d)} />{:else}<span class="ph"><Icon name="headphones" size={30} /></span>{/if}
                  {#if on}<span class="badge">{@render eq(player.playing)}</span>{/if}
                  <span class="cfav">{@render fav(d)}</span>
                  <button class="round" title={on && player.playing ? "Duraklat" : "Çal"} onclick={() => clickSong(d)}>
                    <Icon name={on && player.playing ? "pause" : "play"} size={20} />
                  </button>
                </div>
                <b title={d.title}>{d.title}</b>
                <div class="cfoot">
                  <span class="sub small">{d.uploader}</span>
                  {@render songActions(d)}
                </div>
              </article>
              {/snippet}
            </SanalListe>
            {:else}
              {@render bos()}
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <section class="panel lib">
      <div class="spread">
        <h3 class="h2"><Icon name="film" />Videolar <span class="sub small tnum">{formatSize(sectionSize)}</span></h3>
        <div class="row">
          {#if shown.length}
            <button class="btn sm" onclick={() => play(shown[0], shown)}><Icon name="play" size={16} />Hepsini oynat</button>
          {/if}
          <input class="search" type="search" placeholder="Ara…" bind:value={search} aria-label="Ara" />
          <select value={sort === "artist" || sort === "plays" ? "auto" : sort} onchange={(e) => setSort(e.currentTarget.value as Sort)} aria-label="Sırala">
            <option value="auto">Eklenme (yeni)</option>
            <option value="name">Ada göre</option>
            <option value="duration">Süreye göre</option>
          </select>
          <button class="btn ghost sm" onclick={() => api.openDataFolder("Videolar")}><Icon name="folder" size={16} />Klasör</button>
        </div>
      </div>
      <Sekmeler sekmeler={SITES.filter(([t]) => t === "all" || siteCounts[t]).map(([id, ad]) => ({ id, ad, sayi: siteCounts[id] }))} secili={site} sec={(t) => (site = t)} etiket="Kaynak" />
      {#if videoLists.length}
        <div class="lists">
          <span class="sub small">Listeler:</span>
          <button class="chipbtn" aria-pressed={!vlist} onclick={() => (vlist = null)}>Hepsi</button>
          {#each videoLists as p (p)}
            <button class="chipbtn" aria-pressed={vlist === p} onclick={() => (vlist = vlist === p ? null : p)}><Icon name="list" size={13} />{p}</button>
          {/each}
        </div>
      {/if}

      <div class="grid">
        {#if shown.length}
        <SanalListe ogeler={shown} anahtar={(d) => d.id} satir={250} enAz={290} bosluk={18} satirBosluk={22} esik={30}>
          {#snippet children(d: Download)}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <article
            class="card"
            class:on={isOn(d)}
            onclick={(e) => fromCard(e, () => play(d, shown))}
            use:dragOut={() => d.filePath}
            onmouseenter={() => hoverIn(d.id)}
            onmouseleave={hoverOut}
            title="Oynat · sürükleyip Discord'a ya da bir klasöre bırakabilirsin"
          >
            <div class="cthumb">
              {#if thumbOf(d)}
                <img src={thumbOf(d)} alt="" decoding="async" onerror={() => thumbFailed(d)} />
              {:else}
                <span class="ph"><Icon name="film" size={34} /></span>
              {/if}
              {#if hovering === d.id && previewable(d) && inTauri}<HoverPreview src={api.fileSrc(d.filePath ?? "")} />{/if}
              <span class="qual">{d.quality}</span>
              {#if d.duration}<span class="dur tnum">{formatDuration(d.duration)}</span>{/if}
              <div class="hover" class:gone={hovering === d.id && previewable(d)}>
                <button class="round big" title="Oynat" onclick={() => play(d, shown)}><Icon name="play" size={24} /></button>
              </div>
            </div>
            <div class="cbody">
              <b class="ctitle" title={d.title}>{d.title}</b>
              <div class="spread">
                <span class="sub small">{[d.uploader, siteLabel(d.site)].filter(Boolean).join(" · ")}{d.finishedAt ? ` · ${ago(d.finishedAt)}` : ""}</span>
                <span class="sacts" class:open={armed === d.id}>
                  <button class="mini" title="Kırp / Discord'a hazırla" onclick={() => (trimming = downloadAsClip(d))}><Icon name="clip" size={16} /></button>
                  <button class="mini" title="Klasörde göster" onclick={() => act(api.videos.reveal(d.id))}><Icon name="folder" size={16} /></button>
                  <button class="mini" class:armed={armed === d.id} title="Videoyu sil" onclick={() => remove(d)}>
                    <Icon name="trash" size={16} />{#if armed === d.id}<span>Sil?</span>{/if}
                  </button>
                </span>
              </div>
            </div>
          </article>
          {/snippet}
        </SanalListe>
        {:else}
          {#if videos.length}
            <p class="sub nothing">Bu süzgeçte video yok.</p>
          {:else}
            <div class="bos">
              <Icon name="film" size={40} />
              <h3>Henüz video yok</h3>
              <p class="sub">YouTube, Instagram ya da başka bir siteden bağlantı yapıştır; inen videolar burada durur.</p>
              <button class="btn" onclick={() => onnavigate("videos")}><Icon name="download" size={16} />Video indir</button>
            </div>
          {/if}
        {/if}
      </div>
    </section>
  {/if}
</div>

{#snippet bos()}
  {#if music.length}
    <p class="sub nothing">{@render emptyText()}</p>
  {:else}
    <div class="bos">
      <Icon name="headphones" size={40} />
      <h3>Henüz şarkı yok</h3>
      <p class="sub">İndirici'de bir bağlantıyı <b>MP3</b> olarak indir; şarkılar ve çalma listeleri burada çalar.</p>
      <button class="btn" onclick={() => onnavigate("videos")}><Icon name="download" size={16} />Şarkı indir</button>
    </div>
  {/if}
{/snippet}

{#snippet emptyText()}
  {#if search.trim()}
    Aramaya uyan şarkı yok.
  {:else if view === "favs"}
    Henüz favori yok. Şarkının yanındaki kalbe dokun.
  {:else if view === "top"}
    Henüz dinlenen şarkı yok. Çaldıkça burada sıralanır.
  {:else}
    Bu liste boş. Şarkının yanındaki + ile ekleyebilirsin.
  {/if}
{/snippet}

<svelte:window onclick={onWindowClick} />

{#if trimming}
  <ClipTrim clip={trimming} onclose={() => (trimming = null)} onsaved={() => {}} />
{/if}

{#if editing}
  <PlaylistEditor
    songs={music}
    initial={editing === "new" ? (seed ? { id: "", name: "", createdAt: 0, items: [seed] } : null) : editing}
    onclose={() => (editing = null)}
    onsaved={(p) => {
      editing = null;
      void loadLists().then(() => (view = `my:${p.id}`));
    }}
  />
{/if}

<style>
  .md { display: flex; flex-direction: column; gap: 16px; max-width: 1500px; margin: 0 auto; }
  .sm { padding: 6px 11px; font-size: 13px; }
  .search { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 6px 10px; width: 180px; }
  .btn.danger { color: var(--bad); border-color: rgba(224, 106, 106, 0.5); }
  .nothing { grid-column: 1 / -1; margin: 10px 4px; }
  .bos { grid-column: 1 / -1; display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; padding: 40px 20px; color: var(--muted); }
  .bos h3 { margin: 0; color: var(--text); }
  .bos p { max-width: 520px; }
  .r { text-align: right; justify-self: end; }

  /* Müzik: solda listeler, sağda içerik */
  .mus { display: grid; grid-template-columns: 236px minmax(0, 1fr); gap: 16px; align-items: start; }
  .side { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; padding: 12px 10px; border-radius: 16px; border: 1px solid var(--line); background: rgba(23, 26, 30, 0.72); max-height: calc(100vh - 140px); overflow: auto; }
  .glabel { display: flex; align-items: center; justify-content: space-between; font-size: 12px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--dim); padding: 10px 8px 6px; }
  .glabel:first-child { padding-top: 2px; }
  .gadd { border: 0; background: transparent; color: var(--gold); border-radius: 6px; padding: 2px; display: inline-grid; }
  .gadd:hover { background: rgba(227, 194, 112, 0.14); }
  .li { display: flex; align-items: center; gap: 10px; width: 100%; border: 0; background: transparent; color: var(--muted); text-align: left; padding: 8px 10px; border-radius: 10px; font-size: 13.5px; transition: background 0.12s, color 0.12s; }
  .li:hover { background: rgba(255, 255, 255, 0.05); color: var(--text); }
  .li.on { background: rgba(227, 194, 112, 0.13); color: var(--gold-glow); box-shadow: inset 3px 0 0 var(--gold); }
  .li .lname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .li .n { color: var(--dim); font-size: 12px; }
  .li.on .n { color: var(--gold-dim); }
  .ghostli { color: var(--gold); }
  .sfoot { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 10px; padding: 10px 6px 0; border-top: 1px solid var(--line); }
  .main { display: flex; flex-direction: column; gap: 12px; min-width: 0; }

  /* Şimdi çalan */
  .hero { position: relative; overflow: hidden; display: flex; align-items: center; gap: 22px; padding: 22px; border-radius: 18px; border: 1px solid var(--line-2); background: var(--coal-2); min-height: 196px; }
  .hero.live { border-color: rgba(227, 194, 112, 0.4); }
  .hbg { position: absolute; inset: -40px; background-size: cover; background-position: center; filter: blur(38px) saturate(1.3); opacity: 0.55; transform: scale(1.1); }
  .hshade { position: absolute; inset: 0; background: linear-gradient(90deg, rgba(14, 16, 19, 0.82), rgba(14, 16, 19, 0.45)); }
  .hcover { position: relative; flex: none; width: 152px; height: 152px; border-radius: 14px; overflow: hidden; border: 0; padding: 0; background: rgba(0, 0, 0, 0.35); color: var(--dim); display: grid; place-items: center; box-shadow: 0 14px 34px rgba(0, 0, 0, 0.5); }
  .hcover img { width: 100%; height: 100%; object-fit: cover; display: block; }
  /* Kapağın arkasından taşan plak: çalarken biraz daha çıkar ve döner. */
  .plakli { position: relative; flex: none; margin-right: 76px; z-index: 1; }
  .plak { position: absolute; top: 8px; bottom: 8px; aspect-ratio: 1; left: 58px; border-radius: 50%; transition: left 0.6s cubic-bezier(0.2, 0.8, 0.25, 1);
    background:
      radial-gradient(circle, #15181e 0 3.5%, #e3c270 4% 17%, #a87c22 17.5% 18.5%, transparent 19%),
      conic-gradient(from 20deg, transparent, rgba(255, 255, 255, 0.09) 8%, transparent 18%, transparent 50%, rgba(255, 255, 255, 0.07) 58%, transparent 68%),
      repeating-radial-gradient(circle, #17181c 0 2px, #2a2c32 2px 3px);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16), inset 0 0 0 4px #121317, 0 10px 26px rgba(0, 0, 0, 0.55); }
  .plakli:hover .plak { left: 70px; }
  .plakli.doner .plak { left: 90px; animation: plak 2.6s linear infinite; }
  @keyframes plak { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .plakli.doner .plak { animation: none; } }
  .mosaic { grid-template-columns: 1fr 1fr; grid-template-rows: 1fr 1fr; }
  .htx { position: relative; flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .kicker { display: inline-flex; align-items: center; gap: 8px; font-size: 12px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--gold); }
  .htx h2 { margin: 0; font-family: var(--f-display); font-size: 26px; line-height: 1.2; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lyric { margin: 6px 0 0; min-height: 1.4em; font-size: 15px; font-style: italic; color: var(--gold-glow); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; animation: lyricIn 0.35s ease-out; }
  .lyric.none { animation: none; }
  @keyframes lyricIn { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: none; } }
  .hacts { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin-top: 10px; }
  .bigplay { width: 52px; height: 52px; border-radius: 50%; border: 0; background: var(--gold); color: #1b1608; display: grid; place-items: center; box-shadow: 0 8px 22px rgba(227, 194, 112, 0.3); transition: transform 0.12s, background 0.12s; }
  .bigplay:hover:not(:disabled) { transform: scale(1.06); background: var(--gold-glow); }
  .bigplay:disabled { opacity: 0.4; }

  /* Araç çubuğu */
  .bar { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  .btitle { display: flex; align-items: baseline; gap: 10px; min-width: 0; }
  .btitle b { font-family: var(--f-display); font-size: 17px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .toggle { display: inline-flex; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; }
  .toggle button { border: 0; background: transparent; color: var(--dim); padding: 6px 9px; display: grid; place-items: center; }
  .toggle button:hover { color: var(--text); }
  .toggle button[aria-pressed="true"] { background: rgba(227, 194, 112, 0.14); color: var(--gold-glow); }

  /* Şarkı satırları */
  .tracks { display: flex; flex-direction: column; gap: 2px; }
  .thead, .track { display: grid; grid-template-columns: 30px 46px minmax(0, 1fr) 34px 56px 104px; gap: 12px; align-items: center; }
  .thead { padding: 0 10px 6px; border-bottom: 1px solid var(--line); margin-bottom: 4px; text-transform: uppercase; letter-spacing: 0.06em; font-size: 12px; }
  .thead span:first-child { text-align: center; }
  .track { padding: 6px 10px; border-radius: 10px; transition: background 0.12s; cursor: pointer; }
  .track:hover { background: rgba(255, 255, 255, 0.045); }
  .track.on { background: rgba(227, 194, 112, 0.1); }
  .track.on .ttx b { color: var(--gold-glow); }
  .tn { color: var(--dim); font-size: 12.5px; text-align: center; display: grid; place-items: center; }
  .tthumb { position: relative; width: 46px; height: 46px; border-radius: 8px; overflow: hidden; border: 0; padding: 0; background: var(--coal-2); display: grid; place-items: center; color: var(--dim); }
  .tthumb img { width: 100%; height: 100%; object-fit: cover; }
  .tplay { position: absolute; inset: 0; display: grid; place-items: center; background: rgba(0, 0, 0, 0.55); color: var(--gold-glow); opacity: 0; transition: opacity 0.12s; }
  .track:hover .tplay, .tthumb:focus-visible .tplay { opacity: 1; }
  .ttx { display: flex; flex-direction: column; min-width: 0; }
  .ttx b, .ttx .sub { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ttx b { font-weight: 600; font-size: 14px; }
  .fav { border: 0; background: transparent; color: var(--dim); padding: 6px; border-radius: 8px; display: grid; place-items: center; opacity: 0; transition: opacity 0.12s, color 0.12s; }
  .fav:hover { color: var(--text); }
  .fav.on { color: var(--gold); opacity: 1; }
  .fav.on :global(svg) { fill: currentColor; }
  .track:hover .fav, .fav:focus-visible { opacity: 1; }
  .sacts { display: flex; justify-content: flex-end; opacity: 0; transition: opacity 0.12s; }
  .track:hover .sacts, .cover:hover .sacts, .card:hover .sacts, .sacts.open, .sacts:focus-within { opacity: 1; }
  .track:has(.addmenu), .cover:has(.addmenu) { position: relative; z-index: 5; }
  .mini { border: 0; background: transparent; color: var(--dim); padding: 6px; border-radius: 7px; display: inline-flex; align-items: center; gap: 4px; }
  .mini:hover { color: var(--text); background: rgba(255, 255, 255, 0.07); }
  .mini.armed { color: var(--bad); background: rgba(224, 106, 106, 0.12); font-size: 12px; font-weight: 700; }
  .eq { display: inline-flex; gap: 2px; align-items: flex-end; height: 12px; }
  .eq i { width: 3px; height: 12px; background: var(--gold); border-radius: 1px; transform-origin: 50% 100%; animation: gm-eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: 0.2s; }
  .eq i:nth-child(3) { animation-delay: 0.4s; }
  .eq.still i { animation: none; height: 5px; }
  .eq.still i:nth-child(2) { height: 9px; }

  /* Listeye ekle menüsü */
  .addwrap { position: relative; display: inline-flex; }
  .addmenu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 20; width: 220px; padding: 8px; border-radius: 12px; border: 1px solid var(--line-2); background: var(--coal-2); box-shadow: 0 18px 40px rgba(0, 0, 0, 0.5); display: flex; flex-direction: column; gap: 2px; }
  .addmenu .mlabel { font-size: 12px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--dim); padding: 2px 6px 6px; }
  .addmenu button { display: flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--text); text-align: left; padding: 7px 8px; border-radius: 8px; font-size: 13px; }
  .addmenu button:hover { background: rgba(255, 255, 255, 0.06); }
  .addmenu button.on { color: var(--gold); }
  .addmenu .ck { width: 16px; display: inline-grid; }
  .dstrip { display: flex; align-items: center; gap: 10px; margin-top: 10px; padding: 9px 12px; border-radius: 12px; border: 1px solid rgba(88, 101, 242, 0.45); background: rgba(88, 101, 242, 0.12); color: #c9cdfb; }
  .dtx { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 8px; white-space: nowrap; overflow: hidden; }
  .dsong { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--text); }
  .addmenu .new { color: var(--gold); border-top: 1px solid var(--line); border-radius: 0 0 8px 8px; margin-top: 4px; }

  /* Kapak görünümü */
  .cover { display: flex; flex-direction: column; gap: 6px; min-width: 0; padding: 8px; border-radius: 14px; transition: background 0.12s; cursor: pointer; }
  .cover:hover { background: rgba(255, 255, 255, 0.045); }
  .cover > b { font-weight: 600; font-size: 13.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cover.on > b { color: var(--gold-glow); }
  .cimg { position: relative; aspect-ratio: 1; border-radius: 12px; overflow: hidden; background: var(--coal-2); border: 1px solid var(--line); }
  .cover.on .cimg { border-color: var(--gold); box-shadow: 0 0 18px rgba(227, 194, 112, 0.25); }
  .cimg img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .cimg .round { position: absolute; right: 8px; bottom: 8px; opacity: 0; transform: translateY(6px); transition: opacity 0.15s, transform 0.15s; box-shadow: 0 6px 16px rgba(0, 0, 0, 0.45); }
  .cover:hover .round, .cover.on .round { opacity: 1; transform: none; }
  .badge { position: absolute; left: 8px; top: 8px; padding: 4px 6px; border-radius: 6px; background: rgba(14, 16, 19, 0.85); display: grid; }
  .cfav { position: absolute; right: 4px; top: 4px; }
  .cfav .fav { background: rgba(14, 16, 19, 0.7); }
  .cover:hover .fav { opacity: 1; }
  .cfoot { display: flex; align-items: center; justify-content: space-between; gap: 4px; min-width: 0; margin-top: -4px; }
  .cfoot .sub { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .cfoot .mini { padding: 4px; }

  /* Videolar */
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .lib .h2 .sub { font-family: var(--f-body); font-weight: 500; margin-left: 4px; }
  .lists { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chipbtn { display: inline-flex; align-items: center; gap: 5px; border: 1px solid var(--line-2); background: var(--coal-2); border-radius: 999px; padding: 4px 10px; font-size: 12px; color: var(--text); }
  .chipbtn:hover { border-color: var(--gold-dim); }
  .chipbtn[aria-pressed="true"] { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.12); }
  .card { display: flex; flex-direction: column; gap: 10px; min-width: 0; cursor: pointer; }
  .cthumb { position: relative; aspect-ratio: 16 / 9; border-radius: 14px; overflow: hidden; background: var(--coal-2); border: 1px solid var(--line); transition: border-color 0.15s, transform 0.15s, box-shadow 0.15s; }
  .cthumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .card:hover .cthumb { border-color: var(--gold-dim); transform: translateY(-2px); box-shadow: 0 12px 28px rgba(0, 0, 0, 0.4); }
  .card.on .cthumb { border-color: var(--gold); box-shadow: 0 0 18px rgba(227, 194, 112, 0.25); }
  .ph { position: absolute; inset: 0; display: grid; place-items: center; color: var(--dim); }
  .qual { position: absolute; left: 8px; top: 8px; background: rgba(18, 20, 23, 0.85); color: var(--gold); font-size: 12px; font-weight: 700; padding: 1px 6px; border-radius: 5px; }
  .dur { position: absolute; right: 8px; bottom: 8px; background: rgba(0, 0, 0, 0.8); font-size: 12px; font-weight: 700; padding: 2px 7px; border-radius: 6px; }
  .hover { position: absolute; inset: 0; display: grid; place-items: center; opacity: 0; transition: opacity 0.15s; background: rgba(0, 0, 0, 0.2); }
  .card:hover .hover { opacity: 1; }
  .card:hover .hover.gone { opacity: 0; }
  .round { width: 44px; height: 44px; border-radius: 50%; border: 0; background: rgba(227, 194, 112, 0.94); color: #1b1608; display: grid; place-items: center; }
  .round.big { width: 56px; height: 56px; }
  .cbody { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .ctitle { font-weight: 600; font-size: 14.5px; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .cbody .spread .sub { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  @media (max-width: 980px) {
    .mus { grid-template-columns: minmax(0, 1fr); }
    .side { position: static; flex-direction: row; flex-wrap: wrap; max-height: none; gap: 4px; }
    .side .glabel, .sfoot { display: none; }
    .li { width: auto; padding: 6px 10px; border: 1px solid var(--line-2); border-radius: 999px; font-size: 12.5px; }
    .li.on { box-shadow: none; border-color: var(--gold); }
    .hcover { width: 112px; height: 112px; }
    .plakli { margin-right: 40px; }
    .plak { left: 42px; }
    .htx h2 { font-size: 21px; }
    .thead, .track { grid-template-columns: 26px 44px minmax(0, 1fr) 30px 48px auto; gap: 8px; }
  }
</style>
