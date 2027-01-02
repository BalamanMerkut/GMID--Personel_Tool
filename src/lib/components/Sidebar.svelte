<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  import logo from "../../assets/gmid-logo.webp";
  import Icon from "../Icon.svelte";
  import { groupOf, NAV_ALT, NAV_ESKI } from "../nav";
  import { AD_SINIRI, baslikTok, eskiMenu, girisi, girisKaydir, girisTasi, gizle, gorunenler, kategoriAdi, kategoriEkle, kategoriKaydir, kategoriSil, kategoriTasi, kategoriTopla, menu, menuSifirla, siraliSekmeler } from "../menu.svelte";
  import { surukle } from "../surukle";
  import { grupRozeti, rozetBaslat } from "../rozet.svelte";
  import { bakildi, yeniMi } from "../yenilik.svelte";
  import { player } from "../player.svelte";
  import { onMount, tick } from "svelte";
  import { api, inTauri } from "../api";
  import { onceHazirla } from "../footballCache";
  import { getJson } from "../settings.svelte";
  import { on } from "../bus";
  import type { UpdateStatus } from "../types";
  import { community, discordlaGir, joinDiscord, startCommunity } from "../community.svelte";
  import { startDealsBadge } from "../dealsBadge.svelte";
  import { profilGoster, sosyal, sosyalBaslat } from "../social.svelte";
  import Avatar from "./social/Avatar.svelte";
  import { isMini, setMini } from "../sidebar.svelte";
  import type { NavGroup } from "../nav";

  let { current, version, onnavigate }: { current: string; version: string; onnavigate: (id: string) => void } = $props();
  // Bir girişe yeniden tıklayınca en son açık olan sekmesine gidilir.
  const last: Record<string, string> = {};
  const currentGroup = $derived(groupOf(current, menu.eski)?.id);
  // Seçili ekran menüde aşağıda kaldıysa (kısa ekran) görünür alana kaydır; alt bölümün açılma geçişi bitince.
  let navEl: HTMLElement | undefined = $state();
  $effect(() => {
    void current;
    const t = setTimeout(() => {
      const el = navEl?.querySelector<HTMLElement>('.sub[aria-current="page"], [aria-current="page"]');
      el?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }, 320);
    return () => clearTimeout(t);
  });
  $effect(() => {
    if (currentGroup) last[currentGroup] = current;
  });
  const mini = $derived(isMini());
  /** Alt bölümleri açık giriş: varsayılan olarak bulunduğun giriş. */
  let openGroup = $state<string | null>(null);
  $effect(() => {
    openGroup = currentGroup ?? null;
  });
  function clickGroup(g: NavGroup) {
    if (menu.eski && g.tabs.length > 1 && currentGroup === g.id) {
      openGroup = openGroup === g.id ? null : g.id;
      return;
    }
    onnavigate(last[g.id] ?? (menu.eski ? g.tabs : siraliSekmeler(g))[0].id);
  }
  const yeniGrup = (g: NavGroup) => g.id !== currentGroup && g.tabs.some((t) => t.parts.some((p) => yeniMi(p.id)));
  $effect(() => bakildi(current));

  // Girişler her an basılı tutup sürüklenir; "Menüyü düzenle" ayrıca kategori ekler, adlandırır, gizler.
  let tutulan = $state<string | null>(null);
  const surGiris = (id: string) => ({ id, eksen: "y" as const, tasi: girisTasi, durum: (t: string | null) => (tutulan = t) });
  const surKategori = (id: string) => ({ id, eksen: "y" as const, blok: true, tasi: kategoriTasi, durum: (t: string | null) => (tutulan = t) });
  function ok(e: KeyboardEvent, kaydir: (yon: number) => void) {
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    kaydir(e.key === "ArrowUp" ? -1 : 1);
    const el = e.currentTarget as HTMLElement;
    void tick().then(() => el.isConnected && el.focus());
  }
  async function ekle() {
    const id = kategoriEkle();
    await tick();
    const el = document.querySelector<HTMLInputElement>(`[data-ad="${id}"]`);
    el?.scrollIntoView({ block: "nearest" });
    el?.select();
  }
  function duzenle() {
    if (mini) setMini(false);
    menu.duzenle = true;
  }

  /** Daraltılmış menüde ad şeridi, menünün kaydırma alanına takılmasın diye ekrana sabitlenir. */
  function tip(node: HTMLElement) {
    const place = () => node.style.setProperty("--ty", `${node.getBoundingClientRect().top + node.offsetHeight / 2}px`);
    node.addEventListener("pointerenter", place);
    node.addEventListener("focus", place);
    return {
      destroy() {
        node.removeEventListener("pointerenter", place);
        node.removeEventListener("focus", place);
      },
    };
  }
  let update = $state<UpdateStatus | null>(null);
  onMount(() => {
    startCommunity();
    startDealsBadge();
    sosyalBaslat();
    const rozetDur = rozetBaslat();
    // Futbol ilk açılışta beklemesin: açılıştan biraz sonra bu haftanın maçları arkada hazırlanır.
    const futbol = setTimeout(() => {
      if (inTauri) void onceHazirla(api.football, getJson<string>("football.league", "all")).catch(() => {});
    }, 15_000);
    void api.update.status().then((s) => (update = s)).catch(() => {});
    const stop = on<UpdateStatus>("update", (s) => (update = s));
    return () => {
      clearTimeout(futbol);
      rozetDur();
      void stop.then((f) => f());
    };
  });
</script>

<aside class="side" class:mini aria-label="Malikâne odaları">
  <button class="edge" onclick={() => setMini(!mini)} aria-label={mini ? "Menüyü genişlet" : "Menüyü daralt"} title={mini ? "Menüyü genişlet" : "Menüyü daralt"}>
    <i><Icon name="chevl" size={13} /></i>
  </button>
  <div class="brand">
    <img src={logo} alt="GMID" />
    <div class="name">
      <div class="baslik">
        <b>GMID TOOL</b>
        {#if community.discord}
          <!-- GMID Discord sunucusuna katıl: başlığın yanında, malikâne renklerinde. -->
          <button class="dc" onclick={joinDiscord} aria-label="GMID Discord sunucusuna katıl" title="GMID Discord sunucusuna katıl ({community.discord.replace('https://', '')})">
            <Icon name="discord" size={15} />
          </button>
        {/if}
      </div>
      <span lang="en">Game Mansion In Discord</span>
    </div>
    {#if community.discord}
      <button class="dc dar" onclick={joinDiscord} aria-label="GMID Discord sunucusuna katıl" title="GMID Discord sunucusuna katıl"><Icon name="discord" size={15} /></button>
    {/if}
  </div>
  {#snippet rozetler(g: NavGroup)}
    {@const r = grupRozeti(g)}
    {#if g.id === "media" && player.item}<span class="eq" class:paused={!player.playing} title={player.playing ? "Çalıyor" : "Duraklatıldı"}><i></i><i></i><i></i></span>{/if}
    {#if r}<span class="badge tnum" class:new={r.ton === "red"} class:nokta={!r.yazi} title={r.ipucu}>{r.yazi}</span>
    {:else if yeniGrup(g)}<span class="yeni" title="Burada yeni bir şey var"></span>{/if}
  {/snippet}
  {#snippet giris(g: NavGroup, ust: boolean)}
    <button class="nav" class:top={ust} aria-current={currentGroup === g.id ? "page" : undefined} use:tip onclick={() => clickGroup(g)}>
      <Icon name={g.icon} />
      <span class="label">{g.label}</span>
      {@render rozetler(g)}
      <i class="tip">{g.label}</i>
    </button>
  {/snippet}
  {#if menu.duzenle && !menu.eski}
    <nav class="duzen" aria-label="Menüyü düzenle">
      <p>Tutup sürükle, kategorilere yerleştir. Gizlenen yer aramada (Ctrl+K) yine bulunur.</p>
      <!-- Dıştaki kap kategorileri, içteki satırlar girişleri taşır. -->
      <div class="kutular" data-surukle>
        {#each menu.kategoriler as k, n (k.id)}
          <div class="kutu" data-blok={k.id} class:ust={!n} class:tutulan={tutulan === k.id}>
            {#if n}
              <div class="kb" data-tok={baslikTok(k.id)}>
                <button class="tut" aria-label="{k.ad}: kategoriyi taşımak için sürükle ya da yukarı/aşağı ok" title="Kategoriyi sürükle" use:surukle={surKategori(k.id)} onkeydown={(e) => ok(e, (y) => kategoriKaydir(k.id, y))}><Icon name="tut" size={15} /></button>
                <input data-ad={k.id} value={k.ad} maxlength={AD_SINIRI} aria-label="Kategori adı" onchange={(e) => (kategoriAdi(k.id, e.currentTarget.value), (e.currentTarget.value = k.ad))} onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
                <button class="goz" onclick={() => kategoriSil(k.id)} aria-label="{k.ad}: kategoriyi sil" title="Kategoriyi sil; içindekiler üsttekine geçer"><Icon name="trash" size={15} /></button>
              </div>
            {/if}
            {#each k.uyeler as u (u)}
              {@const g = girisi(u)}
              {@const gz = menu.gizli.includes(u)}
              <div class="ds" class:tutulan={tutulan === u} class:gz data-tok={u} use:surukle={surGiris(u)}>
                <button class="tut" aria-label="{g.label}: taşımak için sürükle ya da yukarı/aşağı ok" title="Sürükle" onkeydown={(e) => ok(e, (y) => girisKaydir(u, y))}><Icon name="tut" size={15} /></button>
                <Icon name={g.icon} size={17} /><span class="label">{g.label}</span>
                {#if u !== "home"}<button class="goz" onclick={() => gizle(u, !gz)} aria-label={gz ? `${g.label}: göster` : `${g.label}: gizle`} title={gz ? "Göster" : "Gizle"}><Icon name={gz ? "eyeoff" : "eye"} size={16} /></button>{/if}
              </div>
            {:else}
              {#if n}<span class="bos">Buraya sürükle</span>{/if}
            {/each}
          </div>
        {/each}
      </div>
      <button class="ekle" onclick={ekle}><Icon name="plus" size={15} />Kategori ekle</button>
      <button class="btn bitti" onclick={() => (menu.duzenle = false)}><Icon name="check" size={16} />Bitti</button>
      <button class="kucuk" onclick={menuSifirla}>Baştaki hâline döndür</button>
      <button class="kucuk" onclick={() => eskiMenu(true)}>Eski uzun menüye dön</button>
    </nav>
  {:else if menu.eski}
    <nav bind:this={navEl} class="eski">
      {#each NAV_ESKI as room, i (i)}
        {#if room.name}<div class="room">{room.name}</div>{/if}
        {#if i > 0}<div class="sep"></div>{/if}
        {#each room.groups as g (g.id)}
          {#if g.tabs.length > 1}
            {@const open = openGroup === g.id}
            <div class="grp" class:open>
              <button class="nav" class:here={currentGroup === g.id} aria-current={currentGroup === g.id && !open ? "page" : undefined} aria-expanded={open} use:tip onclick={() => clickGroup(g)}>
                <Icon name={g.icon} />
                <span class="label">{g.label}</span>
                {@render rozetler(g)}
                <span class="chev"><Icon name="chevr" size={15} /></span>
                <i class="tip">{g.label}</i>
              </button>
              <div class="subs">
                <div>
                  {#each g.tabs as tb (tb.id)}
                    <button class="sub" aria-current={current === tb.id ? "page" : undefined} use:tip onclick={() => onnavigate(tb.id)}>
                      <Icon name={tb.icon} size={16} />
                      <span class="label">{tb.label}</span>
                      <i class="tip">{tb.label}</i>
                    </button>
                  {/each}
                </div>
              </div>
            </div>
          {:else}
            {@render giris(g, !room.name)}
          {/if}
        {/each}
      {/each}
      <button class="kucuk" onclick={() => eskiMenu(false)}>Yeni kısa menüye geç</button>
    </nav>
  {:else}
    <nav bind:this={navEl} class="kisa" data-surukle>
      {#each menu.kategoriler as k, n (k.id)}
        {@const l = gorunenler(k, current, tutulan, mini)}
        <div class="oda" class:tutulan={tutulan === k.id} data-blok={k.id}>
        {#if n && k.uyeler.some((u) => !menu.gizli.includes(u))}
          <button class="kat" class:kapali={k.kapali} data-tok={baslikTok(k.id)} use:surukle={surKategori(k.id)} aria-expanded={!k.kapali} onclick={() => kategoriTopla(k.id)}><span>{k.ad}</span><Icon name="chevr" size={12} /></button>
        {/if}
        {#each l as g (g.id)}
          <div class="gr" class:tutulan={tutulan === g.id} data-tok={g.id} use:surukle={surGiris(g.id)}>{@render giris(g, !n)}</div>
        {/each}
        </div>
      {/each}
      <button class="kucuk duz" onclick={duzenle} class:kalici={menu.gizli.length > 0} title="Menüyü düzenle: sırala, gizle, geri getir"><Icon name={menu.gizli.length ? "eyeoff" : "edit"} size={14} /><span>{menu.gizli.length ? `${menu.gizli.length} yer gizli · düzenle` : "Menüyü düzenle"}</span></button>
    </nav>
  {/if}
  <div class="alt">
    <div class="sabit">
      {#each NAV_ALT.filter((g) => !menu.eski || g.id !== "settings") as g (g.id)}{@render giris(g, false)}{/each}
    </div>
    {#if update?.available}
      <button class="upd" onclick={() => onnavigate("settings/hakkinda")} title={update.latest?.title ?? ""}>
        <Icon name="download" size={15} /><span>Güncelleme var</span>
      </button>
    {/if}
    <div class="foot"><span>Merkut Studios</span><span class="tnum" title="Sürüm (her güncellemede artar)">{update?.current ? `Sürüm ${update.current}` : `v${version}`}</span></div>
    <!-- Kendi kartın, sol altta (Discord ve Steam'deki gibi): profil resmin, adın, durumun; tıklayınca profilin. -->
    {#if sosyal.anahtar && sosyal.ben}
      {@const benOyun = sosyal.cevrimici[sosyal.ben.id]?.oyun}
      <button
        class="ben"
        aria-current={current === "profile" && (!sosyal.profilId || sosyal.profilId === sosyal.ben.id) ? "page" : undefined}
        title="Profilim"
        onclick={() => profilGoster(null)}
      >
        <Avatar kisi={sosyal.ben} boy={36} />
        <span class="ben-yazi">
          <b>{sosyal.ben.ad}</b>
          <span class:oyun={!!benOyun} class:acik={sosyal.bagli && !benOyun}>{benOyun ? `${benOyun} oynuyor` : sosyal.bagli ? "Çevrim içi" : sosyal.ulasilamiyor ? "Sunucu kapalı" : "Bağlanıyor…"}</span>
        </span>
        <span class="ben-ok"><Icon name="next" size={14} /></span>
      </button>
    {:else}
      <button class="ben davet" title="Discord ile giriş yap" disabled={sosyal.giriliyor} onclick={() => void discordlaGir()}>
        <span class="ben-ikon"><Icon name="discord" size={18} /></span>
        <span class="ben-yazi"><b>Discord ile giriş yap</b><span>{sosyal.giriliyor ? "Tarayıcıda onayla…" : "Hesabın kendiliğinden açılır"}</span></span>
        <span class="ben-ok"><Icon name="next" size={14} /></span>
      </button>
    {/if}
  </div>
</aside>

<style>
  .side {
    position: relative;
    z-index: 3;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: rgba(23, 26, 30, 0.86);
    border-right: 1px solid var(--line);
  }
  .brand { display: flex; align-items: center; gap: 10px; padding: 18px 14px 12px 16px; }
  .brand img { width: 44px; height: 44px; border-radius: 50%; box-shadow: 0 0 18px rgba(227, 194, 112, 0.25); }
  .brand b { font-family: var(--f-display); font-weight: 800; font-size: 17px; letter-spacing: 0.04em; color: var(--gold); display: block; }
  .name { flex: 1; min-width: 0; }
  .dc.dar { display: none; }
  .baslik { display: flex; align-items: center; gap: 8px; }
  .brand span { display: block; font-size: 12px; color: var(--dim); white-space: nowrap; }
  nav { overflow: auto; padding: 6px 10px 16px; display: flex; flex-direction: column; gap: 2px; }
  .room {
    font-family: var(--f-display); font-size: 12px; font-weight: 700;
    letter-spacing: 0.12em; text-transform: uppercase; color: var(--gold-dim);
    padding: 14px 10px 6px;
  }
  .sep { display: none; }
  button {
    display: flex; align-items: center; gap: 12px; width: 100%;
    padding: 9px 10px; border: 0; border-radius: 10px;
    background: transparent; color: var(--muted); text-align: left; font-weight: 500;
  }
  button:hover { background: rgba(255, 255, 255, 0.04); color: var(--text); }
  button[aria-current="page"] {
    background: linear-gradient(90deg, rgba(227, 194, 112, 0.16), rgba(227, 194, 112, 0.03));
    color: var(--gold-glow);
  }
  button[aria-current="page"] :global(svg) { filter: drop-shadow(0 0 6px rgba(227, 194, 112, 0.55)); }
  button.top { font-family: var(--f-display); font-weight: 700; }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .badge.new { background: #e5484d; color: #fff; box-shadow: 0 0 0 3px rgba(229, 72, 77, 0.18); animation: pop-badge 0.3s ease-out; }
  @keyframes pop-badge { from { transform: scale(0.4); } }
  .badge { min-width: 20px; height: 20px; padding: 0 6px; border-radius: 999px; background: var(--teal); color: #071415; font-size: 12px; font-weight: 800; display: grid; place-items: center; }
  .eq { display: inline-flex; gap: 2px; align-items: flex-end; height: 12px; }
  .eq i { width: 3px; height: 12px; background: var(--gold); border-radius: 1px; transform-origin: 50% 100%; animation: gm-eq 0.9s ease-in-out infinite; }
  .eq i:nth-child(2) { animation-delay: 0.2s; }
  .eq.paused i { animation: none; height: 4px; background: var(--dim); }
  .eq i:nth-child(3) { animation-delay: 0.4s; }
  /* button { width: 100% } + yan boşluk taşırıyordu: genişlik kenarlardan hesaplanır. */
  .upd, .ben { width: calc(100% - 20px); margin: 0 10px 6px; }
  .ben { display: flex; align-items: center; gap: 10px; padding: 7px 10px 7px 7px; border-radius: 14px; border: 1px solid var(--line-2); background: linear-gradient(180deg, rgba(255, 255, 255, 0.05), rgba(255, 255, 255, 0.02)); color: var(--text); }
  .ben:hover { border-color: rgba(227, 194, 112, 0.45); background: rgba(227, 194, 112, 0.08); }
  .ben[aria-current="page"] { border-color: rgba(227, 194, 112, 0.6); background: linear-gradient(90deg, rgba(227, 194, 112, 0.16), rgba(227, 194, 112, 0.04)); }
  .ben-yazi { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.25; }
  .ben-yazi b { font-size: 13.5px; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ben-yazi span { font-size: 12px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ben-yazi .acik { color: var(--good); }
  .ben-yazi .oyun { color: #a99cff; }
  .ben-ok { color: var(--dim); display: grid; }
  .ben-ikon { display: grid; place-items: center; width: 36px; height: 36px; border-radius: 50%; background: rgba(227, 194, 112, 0.12); color: var(--gold-glow); flex: none; }
  .ben.davet { border-style: dashed; }
  /* Discord'a katıl: başlığın yanında, malikâne renklerinde (altın halka, koyu zemin). */
  .dc {
    flex: none; display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border-radius: 50%;
    border: 1px solid rgba(227, 194, 112, 0.45);
    background: radial-gradient(circle at 50% 35%, rgba(227, 194, 112, 0.18), rgba(23, 26, 30, 0.9) 70%);
    color: var(--gold);
    transition: color 0.15s, border-color 0.15s, box-shadow 0.15s, transform 0.15s;
  }
  .dc:hover { color: var(--gold-glow); border-color: var(--gold); background: radial-gradient(circle at 50% 35%, rgba(227, 194, 112, 0.3), rgba(23, 26, 30, 0.9) 70%); box-shadow: 0 0 14px rgba(227, 194, 112, 0.35); transform: translateY(-1px); }
  .upd { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: 10px; border: 1px solid var(--gold-dim); background: rgba(227, 194, 112, 0.1); color: var(--gold-glow); font-weight: 600; font-size: 13px; }
  .upd:hover { background: rgba(227, 194, 112, 0.18); }
  /* Alt bölüm: güncelleme, imza ve en altta kendi kartın. */
  .alt { margin-top: auto; padding-top: 8px; border-top: 1px solid var(--line); background: rgba(0, 0, 0, 0.16); }
  .alt .ben { margin-bottom: 10px; }
  .foot { padding: 2px 18px 8px; font-size: 12px; color: var(--dim); display: flex; justify-content: space-between; gap: 8px; }

  /* Menüyü daraltıp açan kenar düğmesi */
  .edge {
    position: absolute; right: -10px; top: 50%; margin-top: -36px; z-index: 4;
    width: 20px; height: 72px; padding: 0; justify-content: center; background: none;
  }
  .edge:hover { background: none; }
  /* Dinlenirken menünün kenarında ince bir altın çizgi; üzerine gelince ok çıkan zarif bir kulp olur. */
  .edge i {
    display: grid; place-items: center; width: 18px; height: 44px; border-radius: 9px; border: 1px solid var(--gold-dim);
    background: var(--coal); color: var(--gold-glow); box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
    transform: scaleX(0.17); opacity: 0.85; transition: transform 0.2s cubic-bezier(0.3, 0.7, 0.2, 1), opacity 0.2s;
  }
  .edge i :global(svg) { opacity: 0; }
  .edge:hover i, .edge:focus-visible i { transform: none; opacity: 1; }
  .edge:hover i :global(svg), .edge:focus-visible i :global(svg) { opacity: 1; }
  .edge :global(svg) { transition: transform 0.3s, opacity 0.15s; }
  .mini .edge :global(svg) { transform: scaleX(-1); }

  /* Alt bölümler: girişin altında, ikonlarıyla açılır */
  .nav.here:not([aria-current]) { color: var(--gold-glow); }
  .yeni { width: 8px; height: 8px; border-radius: 50%; background: var(--gold); box-shadow: 0 0 8px var(--gold); flex: none; }
  .badge.nokta { min-width: 9px; width: 9px; height: 9px; padding: 0; }
  .sabit { padding: 0 10px 6px; display: flex; flex-direction: column; gap: 2px; }
  .kucuk { font-size: 12.5px; color: var(--dim); padding: 6px 10px; gap: 8px; justify-content: flex-start; }
  .duz { margin-top: 4px; opacity: 0; transition: opacity 0.15s; }
  .side:hover .duz, .duz:focus-visible, .duz.kalici { opacity: 1; }
  .mini .kucuk { display: none; }
  /* Daraltılmışken kategori başlığı ince bir çizgidir. */
  .mini .kat { height: 1px; margin: 5px 6px; padding: 0; width: auto; background: var(--line); pointer-events: none; }
  .mini .kat > * , .mini .kat :global(svg) { display: none; }
  .duzen p { margin: 4px 8px 8px; font-size: 12.5px; line-height: 1.45; color: var(--muted); }
  /* Kategori başlığı: Discord'daki gibi küçük, basınca toplanır; girişler hafifçe altında kalır. */
  .kisa, .kutular { position: relative; }
  .kat { gap: 6px; padding: 12px 10px 4px; font: 700 12px var(--f-display); letter-spacing: 0.06em; color: var(--gold-dim); }
  .kat:hover { background: none; color: var(--gold); }
  .kat span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kat :global(svg) { flex: none; opacity: 0.7; transform: rotate(90deg); transition: transform 0.2s; }
  .kat.kapali :global(svg) { transform: none; }
  .oda { display: flex; flex-direction: column; gap: 2px; border-radius: 10px; }
  .oda.tutulan { background: rgba(227, 194, 112, 0.06); box-shadow: inset 0 0 0 1px var(--gold-dim); }
  .gr { border-radius: 10px; }
  .gr.tutulan { background: rgba(227, 194, 112, 0.12); box-shadow: inset 0 0 0 1px var(--gold); }
  .kutular { display: flex; flex-direction: column; gap: 8px; }
  .kutu { display: flex; flex-direction: column; gap: 3px; padding: 5px; border-radius: 12px; border: 1px dashed var(--line-2); }
  .kutu.ust { border-style: solid; }
  .kutu.tutulan { border: 1px solid var(--gold); background: rgba(227, 194, 112, 0.06); }
  .kb { display: flex; align-items: center; gap: 2px; }
  .kb button { width: 26px; height: 28px; padding: 0; justify-content: center; flex: none; }
  .kb input { flex: 1; min-width: 0; padding: 4px 6px; border: 1px solid transparent; border-radius: 7px; background: none; color: var(--gold-glow); font: 700 13px var(--f-display); }
  .kb input:hover, .kb input:focus { border-color: var(--line-2); background: rgba(0, 0, 0, 0.25); outline: none; }
  .bos { padding: 8px; text-align: center; font-size: 12px; color: var(--dim); }
  .ekle { justify-content: center; margin-top: 8px; border: 1px dashed var(--gold-dim); color: var(--gold-glow); }
  .ds { display: flex; align-items: center; gap: 7px; height: 34px; padding: 0 4px 0 2px; cursor: grab; border-radius: 10px; background: rgba(255, 255, 255, 0.03); border: 1px solid var(--line); color: var(--text); font-weight: 500; transition: border-color 0.15s, background 0.15s; }
  .ds.gz { opacity: 0.5; }
  .ds.tutulan { border-color: var(--gold); background: rgba(227, 194, 112, 0.12); }
  .ds button { width: 26px; height: 30px; padding: 0; justify-content: center; flex: none; }
  .tut { cursor: grab; touch-action: none; color: var(--dim); }
  .tutulan .tut { cursor: grabbing; }
  .bitti { justify-content: center; margin: 8px 0 2px; color: #1a1408; background: var(--gold); }
  .bitti:hover { color: #1a1408; background: var(--gold-glow); }
  .chev { margin-left: auto; display: grid; opacity: 0.55; transition: transform 0.25s; }
  .open .chev { transform: rotate(90deg); }
  .subs { display: grid; grid-template-rows: 0fr; transition: grid-template-rows 0.28s cubic-bezier(0.3, 0.7, 0.2, 1); }
  .open .subs { grid-template-rows: 1fr; }
  .subs > div { overflow: hidden; display: flex; flex-direction: column; gap: 1px; padding-left: 21px; position: relative; }
  .subs > div::before { content: ""; position: absolute; left: 21px; top: 4px; bottom: 4px; width: 1px; background: var(--line); }
  .sub { position: relative; gap: 10px; padding: 7px 10px 7px 16px; font-size: 13.5px; color: var(--dim); }
  .sub:hover { color: var(--text); }
  .sub[aria-current="page"] { background: rgba(227, 194, 112, 0.07); color: var(--gold-glow); }
  .sub[aria-current="page"]::before { content: ""; position: absolute; left: -1px; top: 8px; bottom: 8px; width: 2px; border-radius: 2px; background: var(--gold); }
  .tip { display: none; }

  /* Daraltılmış menü: yalnız ikonlar; üzerine gelince ad, kâğıt gibi açılan bir şeritte */
  .mini .brand { flex-direction: column; justify-content: center; gap: 10px; padding: 16px 8px; }
  .mini .brand img { width: 40px; height: 40px; }
  .mini .name, .mini .room, .mini .label, .mini .chev, .mini .foot, .mini .upd span, .mini .ben-yazi, .mini .ben-ok { display: none; }
  .mini nav { padding: 6px 10px; gap: 4px; }
  .mini .yeni { position: absolute; top: 6px; right: 6px; }
  .mini .sep { display: block; height: 1px; background: var(--line); margin: 8px 6px; }
  .mini button.nav, .mini .sub { justify-content: center; padding: 11px; }
  .mini .dc.dar { display: grid; width: 32px; height: 32px; padding: 0; }
  .mini .ben { padding: 6px; justify-content: center; }
  .mini .badge { position: absolute; top: 3px; right: 3px; min-width: 16px; height: 16px; font-size: 12px; padding: 0 4px; }
  .mini .nav { position: relative; }
  .mini .grp:not(.open) .subs { display: none; }
  .mini .open .subs { margin: 2px 2px 4px; border-radius: 10px; background: rgba(255, 255, 255, 0.035); }
  .mini .subs > div { padding: 3px 0; align-items: center; }
  .mini .subs > div::before, .mini .sub[aria-current="page"]::before { display: none; }
  .mini .sub { width: 38px; padding: 8px; }
  .mini .sub[aria-current="page"] { background: rgba(227, 194, 112, 0.14); }
  .mini .tip {
    position: fixed; left: calc(var(--side-w) + 6px); top: var(--ty, -100px); margin-top: -16px; z-index: 50;
    height: 32px; padding: 0 14px 0 13px; border-radius: 3px 10px 10px 3px; display: flex; align-items: center;
    background: linear-gradient(90deg, #2b2f36, #24272d); border: 1px solid var(--line-2);
    color: var(--text); font: 600 13px var(--f-body); white-space: nowrap; pointer-events: none;
    box-shadow: 0 10px 22px rgba(0, 0, 0, 0.55), inset 3px 0 0 var(--gold);
    clip-path: inset(-20px 100% -20px 0); opacity: 0;
    transform-origin: left center; transform: perspective(260px) rotateY(-50deg);
    transition: clip-path 0.3s cubic-bezier(0.3, 0.7, 0.2, 1), transform 0.34s cubic-bezier(0.3, 0.7, 0.2, 1), opacity 0.18s;
  }
  .mini button:hover > .tip, .mini button:focus-visible > .tip {
    clip-path: inset(-20px -40px -20px 0); transform: none; opacity: 1; transition-delay: 0.05s;
  }
  /* Kısa ekran (768 px ve altı yükseklik): menü sıkışır ki alt bölümler kaydırmadan görünsün. */
  @media (max-height: 820px) {
    .kat { padding: 8px 10px 2px; }
    .mini .kat { padding: 0; margin: 3px 6px; }
    .brand { padding: 12px 14px 8px 16px; }
    .brand img { width: 38px; height: 38px; }
    .room { padding: 10px 10px 4px; }
    button { padding: 7px 10px; }
    .sub { padding: 5px 10px 5px 16px; }
    .alt { padding-top: 6px; }
    .alt .ben { margin-bottom: 6px; padding: 5px 8px 5px 5px; }
    .ben-ikon { width: 30px; height: 30px; }
    .foot { padding: 0 18px 4px; }
    .mini .brand { padding: 12px 8px; gap: 8px; }
    .mini button.nav, .mini .sub { padding: 9px; }
  }
  /* En küçük pencere: daraltılmış menünün son simgeleri de kaydırmadan görünsün. */
  @media (max-height: 680px) {
    .mini .brand { padding: 8px 8px 4px; gap: 6px; }
    .mini .brand img { width: 32px; height: 32px; }
    .mini nav { gap: 1px; padding: 2px 10px; }
    .mini button.nav, .mini .sub { padding: 8px; }
    .mini .badge { top: 0; right: 0; }
  }
</style>
