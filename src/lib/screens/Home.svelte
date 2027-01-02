<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Giriş Salonu: şu an ne oluyor? İçeride kim var, nerede kaldın, sırada ne var, yeni ne var.
  // Boş bölüm yer kaplamaz; her satır doğrudan ilgili yere götürür.
  import { onMount, untrack } from "svelte";
  import { api, type AppInfo } from "../api";
  import { on } from "../bus";
  import KaleSahnesi from "../components/giris/KaleSahnesi.svelte";
  import OyunSonu from "../components/giris/OyunSonu.svelte";
  import Avatar from "../components/social/Avatar.svelte";
  import { community, discordlaGir, joinDiscord } from "../community.svelte";
  import { downloads, isActive } from "../downloads.svelte";
  import { MASA_ADI, masaAcik, masadaMi, masalar, masalariYukle } from "../masalar.svelte";
  import { requestFocus } from "../focus.svelte";
  import Icon from "../Icon.svelte";
  import { hikayeYili } from "../ozetKart";
  import type { IconName } from "../icons";
  import { GECMIS, oyunSonu } from "../oyunSonu";
  import { play } from "../player.svelte";
  import { effectiveQuality, getJson, setJson, settings } from "../settings.svelte";
  import { masayaGit, gecelerYukle, sohbetAc, sosyal, yenidenBaglan } from "../social.svelte";
  import { klipAdi } from "../klipAdi";
  import { ago, clock, relative, span, when } from "../time";
  import { notify } from "../toast.svelte";
  import type { Clip, Countdown, DealsSnapshot, FootballMatch, Game, NoteSummary, PlaySession, Reminder, Server, ServerStatus } from "../types";
  import { fisekli, hediyeGunu, kalanGun, kalanSure, suslu, yeniYil } from "../yilbasi.svelte";
  import { SON } from "../yenilikler";

  let { onnavigate }: { info: AppInfo | null; onnavigate: (id: string) => void } = $props();

  let simdi = $state(Date.now());
  const saat = $derived(new Date(simdi).getHours());
  const sus = $derived(suslu());
  const selam = $derived(sus && kalanGun() === 0 && new Date(simdi).getDate() === 1 ? "Mutlu yıllar" : saat < 6 ? "İyi geceler" : saat < 12 ? "Günaydın" : saat < 18 ? "İyi günler" : "İyi akşamlar");
  const bugun = $derived(new Date(simdi).toLocaleDateString("tr-TR", { weekday: "long", day: "numeric", month: "long" }));
  const ad = $derived(sosyal.ben?.ad ?? "malikâne sakini");
  const hareket = $derived(effectiveQuality(settings.quality) === "high");

  let hatirlatici = $state<Reminder[]>([]);
  let notlar = $state<NoteSummary[]>([]);
  let oyunlar = $state<Game[]>([]);
  let klipler = $state<Clip[]>([]);
  let oturumlar = $state<PlaySession[]>([]);
  /** Kapatılan oyun sonu özeti bir daha çıkmaz. */
  let kapatilan = $state(getJson<string>("home.oyunSonu", ""));
  let sayaclar = $state<Countdown[]>([]);
  let maclar = $state<FootballMatch[]>([]);
  let firsat = $state<DealsSnapshot | null>(null);
  let sunucular = $state<Server[]>([]);
  let durumlar = $state<Record<string, ServerStatus>>({});

  /** Açılamayan resmin yerine simge konur. */
  let bozuk = $state<Record<string, boolean>>({});

  const ozet = $derived.by(() => {
    const o = oyunSonu(oturumlar, oyunlar, klipler, simdi);
    return o && o.id !== kapatilan ? o : null;
  });

  // --- Şu an içeride ---
  const icerde = $derived(sosyal.arkadaslar.map((k) => sosyal.cevrimici[k.id]).filter((k) => !!k).sort((a, b) => Number(!!b.oyun) - Number(!!a.oyun)));
  const baskalari = $derived(Object.values(sosyal.cevrimici).filter((k) => k.id !== sosyal.ben?.id && !sosyal.arkadaslar.some((a) => a.id === k.id)).length);
  const acikSunucu = $derived(
    sunucular.filter((s) => (durumlar[s.id]?.info?.players ?? 0) > 0).sort((a, b) => (durumlar[b.id]?.info?.players ?? 0) - (durumlar[a.id]?.info?.players ?? 0)).slice(0, 3),
  );

  interface Satir {
    id: string;
    simge: IconName;
    ad: string;
    alt: string;
    resim?: string | null;
    dik?: boolean;
    sag?: string;
    vurgu?: boolean;
    yap: () => void;
    dugme?: [string, () => void];
  }

  // --- Kaldığın yer ---
  const kaldigin = $derived.by((): Satir[] => {
    const l: Satir[] = [];
    // Masadan ayrılıp buraya gelen, koltuğu dururken geri dönebilsin.
    const masam = masalar.liste.find((m) => masadaMi(m, sosyal.ben?.id));
    if (masam) {
      const masa = () => masayaGit(masam.oyun, masam.id);
      l.push({ id: "masa", simge: "dice", ad: `${MASA_ADI[masam.oyun]} masan`, alt: masam.oynaniyor ? "Oyun sürüyor, koltuğun duruyor" : "Koltuğun duruyor", vurgu: true, yap: masa, dugme: ["Masana dön", masa] });
    }
    const acik = oyunlar.find((g) => g.runningSince);
    const son = acik ?? [...oyunlar].filter((g) => g.lastPlayed && !g.hidden).sort((a, b) => b.lastPlayed! - a.lastPlayed!)[0];
    const git = (tur: string, id: string, ekran: string) => () => (requestFocus(tur, id), onnavigate(ekran));
    // Oyun sonu özeti ekrandayken aynı oyun iki kez yazılmaz.
    if (son && son.id !== ozet?.oyun.id)
      l.push({
        id: "oyun", simge: "library", ad: son.name, resim: son.cover, dik: true, vurgu: !!acik,
        alt: acik ? `Şu an oynuyorsun · ${span(simdi - acik.runningSince!)}` : `Son oynadığın · ${ago(son.lastPlayed!, simdi)}`,
        yap: git("game", son.id, "library"),
        dugme: !acik && son.launch ? ["Oyna", () => void api.games.launch(son.id).catch((e) => notify(String(e), "info"))] : undefined,
      });
    const m = getJson<{ id: string; zaman: number } | null>("media.son", null);
    const d = m && downloads.list.find((x) => x.id === m.id && x.status === "done");
    if (d && m)
      l.push({
        id: "medya", simge: d.audioOnly ? "headphones" : "play", ad: d.title, resim: d.thumbnail, alt: `Son ${d.audioOnly ? "dinlediğin" : "izlediğin"} · ${ago(m.zaman, simdi)}`,
        yap: () => play(d, downloads.list.filter((x) => x.status === "done" && x.audioOnly === d.audioOnly)),
      });
    const suren = downloads.list.filter(isActive)[0];
    if (suren) l.push({ id: "indirme", simge: "download", ad: suren.title, resim: suren.thumbnail, alt: "İniyor", sag: `%${Math.round((downloads.live[suren.id]?.progress ?? suren.progress) * 100)}`, yap: () => onnavigate("videos") });
    const n = notlar[0];
    if (n) l.push({ id: "not", simge: "note", ad: n.title || "Başlıksız not", alt: `Son notun · ${ago(n.updatedAt, simdi)}`, yap: git("note", n.id, "notes") });
    const k = klipler[0];
    if (k) l.push({ id: "klip", simge: k.kind === "clip" ? "clip" : "camera", ad: klipAdi(k.title, k.name, k.kind, simdi), resim: k.thumb, alt: `Son ${k.kind === "clip" ? "klibin" : "ekran görüntün"} · ${ago(k.createdAt, simdi)}`, yap: git("clip", k.id, "clips") });
    return l.slice(0, 5);
  });

  // --- Sırada ---
  const sirada = $derived.by((): Satir[] => {
    const l: (Satir & { t: number })[] = [];
    for (const r of hatirlatici) l.push({ t: r.dueAt, id: `h${r.id}`, simge: "bell", ad: r.title, alt: when(r.dueAt, simdi), sag: relative(r.dueAt, simdi), vurgu: r.dueAt <= simdi, yap: () => onnavigate("reminders") });
    for (const c of sayaclar) if (c.endsAt && !c.finished) l.push({ t: c.endsAt, id: `s${c.id}`, simge: "timer", ad: c.label || "Geri sayım", alt: "Sayaç çalışıyor", sag: clock(c.endsAt - simdi), yap: () => onnavigate("timer") });
    for (const g of Object.values(sosyal.geceler)) if (!g.hemen && g.zaman > simdi - 3_600_000) l.push({ t: g.zaman, id: `g${g.id}`, simge: "users", ad: `Oyun gecesi: ${g.oyun}`, alt: `${when(g.zaman, simdi)} · ${g.katilanlar.filter((k) => k.durum === "geliyor").length} kişi geliyor`, sag: relative(g.zaman, simdi), yap: () => onnavigate("feed") });
    for (const m of maclar) if (m.state !== "post") {
      const t = Date.parse(m.date);
      const canli = m.state === "in";
      l.push({ t: canli ? 0 : t, id: `m${m.id}`, simge: "trophy", ad: canli ? `${m.home.team.name} ${m.home.score ?? 0} - ${m.away.score ?? 0} ${m.away.team.name}` : `${m.home.team.name} - ${m.away.team.name}`, alt: canli ? "Canlı maç" : when(t, simdi), sag: canli ? m.status : relative(t, simdi), vurgu: canli, yap: () => onnavigate("football") });
    }
    return l.sort((a, b) => a.t - b.t).slice(0, 5);
  });

  // --- Yeni ---
  const hikayeYil = $derived(hikayeYili(new Date(simdi)));
  const yeni = $derived.by((): Satir[] => {
    const l: Satir[] = [];
    if (hediyeGunu() && sus) l.push({ id: "hediye", simge: "gift", ad: `Yılbaşı hediyen: ${yeniYil().toLocaleString("tr-TR")} altın`, alt: "Altın Salonu'ndan bugün al", vurgu: true, yap: () => onnavigate("salon") });
    if (hikayeYil) l.push({ id: "hikaye", simge: "castle", ad: `${hikayeYil} nasıl geçti?`, alt: "Yılın hikâyen hazır", vurgu: true, yap: () => onnavigate("wrapped") });
    for (const g of (firsat?.free ?? []).filter((g) => g.store !== "mobile").slice(0, 2)) l.push({ id: `f${g.id}`, simge: "gift", ad: g.title, resim: g.image, alt: `Şu an ücretsiz · ${g.platforms}`, yap: () => onnavigate("deals") });
    const biten = downloads.list.filter((d) => d.status === "done" && d.finishedAt && simdi - d.finishedAt < 86_400_000);
    if (biten.length) l.push({ id: "biten", simge: "download", ad: biten.length === 1 ? biten[0].title : `${biten.length} indirme bitti`, alt: "Bugün indi", yap: () => (biten.length === 1 ? play(biten[0], biten) : onnavigate("media")) });
    if (sosyal.yeniGonderi) l.push({ id: "akis", simge: "flame", ad: `${sosyal.yeniGonderi} yeni paylaşım`, alt: "Akış", yap: () => onnavigate("feed") });
    l.push({ id: "surum", simge: "sparkle", ad: SON.baslik, alt: `Son güncelleme · ${new Date(`${SON.tarih}T12:00`).toLocaleDateString("tr-TR", { day: "numeric", month: "long" })}`, yap: () => onnavigate("yenilikler") });
    return l.slice(0, 5);
  });

  const yukleHatirlatici = async () => (hatirlatici = (await api.reminders.list()).filter((x) => !x.done).sort((a, b) => a.dueAt - b.dueAt).slice(0, 4));
  const yukleNot = async () => (notlar = (await api.notes.list(false)).sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 1));
  const yukleSayac = async () => (sayaclar = (await api.timers.state()).countdowns);
  async function yukleOyun() {
    [oyunlar, oturumlar] = await Promise.all([api.games.list(), api.games.sessions(Date.now() - GECMIS)]);
    simdi = Date.now();
  }
  const yukleKlip = async () => (klipler = (await api.clips.list()).sort((a, b) => b.createdAt - a.createdAt).slice(0, 40));
  async function yukleSunucu() {
    sunucular = await api.servers.list();
    // Topluluk listesi ilk açılışta da gelsin (kısa sürede tekrar indirilmez).
    sunucular = (await api.servers.sync(false)).servers;
    let l = await api.servers.cached();
    // Sunucular ekranına hiç girilmediyse bir kez sor.
    if (!l.length && sunucular.length) l = await api.servers.query();
    durumlar = Object.fromEntries(l.map((s) => [s.id, s]));
  }

  $effect(() => {
    if (!sosyal.anahtar) return;
    void gecelerYukle().catch(() => {});
    untrack(() => void masalariYukle());
  });

  onMount(() => {
    const yut = (p: Promise<unknown>) => void p.catch(() => {});
    yut(yukleHatirlatici());
    yut(yukleNot());
    yut(yukleSayac());
    yut(yukleOyun());
    yut(yukleSunucu());
    yut(yukleKlip());
    yut(api.deals.get().then((d) => (firsat = d)));
    yut(api.football.live().then((r) => (maclar = r.matches)));
    // Çalışan sayaç varsa saniyede, yoksa yarım dakikada bir yenilenir.
    let gecen = 0;
    const tik = setInterval(() => {
      // Yeni yıla son on dakika saniye saniye sayılır.
      const sonDakikalar = sus && kalanGun() === 1 && new Date().getHours() === 23 && new Date().getMinutes() >= 49;
      if (gecen % 30 === 29 && !document.hidden) void masalariYukle();
      if (++gecen % 30 === 0 || sonDakikalar || sayaclar.some((c) => c.endsAt && !c.finished)) simdi = Date.now();
    }, 1000);
    const birak = [on("reminders-changed", yukleHatirlatici), on("notes-changed", yukleNot), on("timers-changed", yukleSayac), on("games-changed", yukleOyun), on("clips-changed", yukleKlip)];
    return () => {
      clearInterval(tik);
      birak.forEach((s) => void s.then((f) => f()));
    };
  });
</script>

{#snippet satir(s: Satir)}
  <div class="li" class:vurgu={s.vurgu}>
    <button class="govde" onclick={s.yap}>
      <span class="gorsel" class:dik={s.dik}>{#if s.resim && !bozuk[s.resim]}<img src={api.resim(s.resim)} alt="" loading="lazy" onerror={() => (bozuk[s.resim!] = true)} />{:else}<Icon name={s.simge} size={18} />{/if}</span>
      <span class="tx"><b>{s.ad}</b><span>{s.alt}</span></span>
      {#if s.sag}<span class="sag tnum">{s.sag}</span>{/if}
    </button>
    {#if s.dugme}<button class="btn sm" onclick={s.dugme[1]}><Icon name="play" size={14} />{s.dugme[0]}</button>{/if}
  </div>
{/snippet}

<div class="home">
  <section class="hello" class:sus>
    <KaleSahnesi {saat} {sus} {hareket} fisek={sus && fisekli(simdi)} />
    <div class="selam">
      <p class="date">{bugun}{#if sus}{" · "}{kalanGun() ? (kalanGun() === 1 ? `yeni yıla ${kalanSure(simdi)}` : `yılbaşına ${kalanGun()} gün`) : `${yeniYil()} kutlu olsun`}{/if}</p>
      <h2>{selam}, <em>{ad}</em>.</h2>
      <div class="row">
        <button class="btn" onclick={() => onnavigate("ara")}><Icon name="search" size={16} />Ne yapalım?</button>
        <button class="btn ghost" onclick={() => api.notes.openQuick()}><Icon name="note" size={16} />Hızlı not</button>
        <button class="btn ghost" onclick={() => onnavigate("reminders")}><Icon name="bell" size={16} />Hatırlatıcı</button>
        {#if community.discord}<button class="btn ghost" onclick={joinDiscord}><Icon name="discord" size={16} />Discord</button>{/if}
      </div>
    </div>
  </section>

  {#if ozet}<OyunSonu o={ozet} {simdi} {onnavigate} onkapat={() => void setJson("home.oyunSonu", (kapatilan = ozet!.id))} />{/if}

  <div class="grid">
    <section class="panel">
      <div class="spread"><h3 class="h2"><i class="canli" class:var={icerde.length > 0}></i>Şu an içeride</h3><button class="link" onclick={() => onnavigate(sosyal.anahtar ? "social" : "servers")}>{sosyal.anahtar ? "Üyeler" : "Sunucular"}</button></div>
      {#each icerde.slice(0, 5) as k (k.id)}
        {@const m = masalar.liste.find((x) => masadaMi(x, k.id))}
        <div class="li">
          <button class="govde" onclick={() => sohbetAc(k)} title="Mesaj yaz"><Avatar kisi={k} boy={36} /><span class="tx"><b>{k.ad}</b><span>{m ? `${MASA_ADI[m.oyun]} masasında` : k.oyun ? `${k.oyun} oynuyor` : "Çevrim içi"}</span></span><span class="sag"><Icon name="chat" size={16} /></span></button>
          {#if m}<button class="btn sm" onclick={() => masayaGit(m.oyun, m.id)}><Icon name="dice" size={14} />{masaAcik(m) ? "Katıl" : "İzle"}</button>{/if}
        </div>
      {/each}
      {#if icerde.length > 5}<p class="sub small">ve {icerde.length - 5} arkadaşın daha</p>{/if}
      {#if !sosyal.anahtar}
        <div class="bos"><p>Arkadaşların ne oynuyor, kim çevrim içi: Discord ile girince burada görünür.</p><button class="btn ghost sm" disabled={sosyal.giriliyor} onclick={() => void discordlaGir()}><Icon name="discord" size={15} />{sosyal.giriliyor ? "Tarayıcıda onayla…" : "Giriş yap"}</button></div>
      {:else if !icerde.length && sosyal.ulasilamiyor}
        <div class="bos"><p>GMID sunucusuna ulaşılamıyor; geri gelince arkadaşların burada görünür.</p><button class="btn ghost sm" onclick={yenidenBaglan}><Icon name="refresh" size={15} />Yeniden dene</button></div>
      {:else if !icerde.length}
        <div class="bos"><p>Şu an içeride arkadaşın yok{baskalari ? `, ama ${baskalari} üye çevrim içi` : ""}.</p><button class="btn ghost sm" onclick={() => onnavigate("feed")}><Icon name="users" size={15} />Oyuncu ara</button></div>
      {/if}
      {#each acikSunucu as s (s.id)}
        <div class="li"><button class="govde" onclick={() => onnavigate("servers")}><span class="gorsel"><Icon name="server" size={18} /></span><span class="tx"><b>{s.name}</b><span>Sunucuda {durumlar[s.id]!.info!.players} kişi oynuyor</span></span><span class="sag tnum">{durumlar[s.id]!.info!.players}/{durumlar[s.id]!.info!.maxPlayers}</span></button></div>
      {/each}
    </section>

    <section class="panel">
      <h3 class="h2"><Icon name="clock" />Kaldığın yer</h3>
      {#each kaldigin as s (s.id)}{@render satir(s)}{:else}<p class="sub">Oynadığın oyun, dinlediğin şarkı ve son notun burada görünecek.</p>{/each}
    </section>

    <section class="panel">
      <div class="spread"><h3 class="h2"><Icon name="bell" />Sırada</h3><button class="link" onclick={() => onnavigate("reminders")}>Hatırlatıcı kur</button></div>
      {#each sirada as s (s.id)}{@render satir(s)}{:else}<p class="sub">Yaklaşan bir şey yok. Aramaya “çay demle 20 dk sonra hatırlat” yazabilirsin.</p>{/each}
    </section>

    <section class="panel">
      <h3 class="h2"><Icon name="sparkle" />Yeni</h3>
      {#each yeni as s (s.id)}{@render satir(s)}{/each}
    </section>
  </div>
</div>

<style>
  .home { display: flex; flex-direction: column; gap: 16px; max-width: 1400px; margin: 0 auto; }
  .hello { position: relative; container-type: inline-size; overflow: hidden; display: flex; align-items: center; min-height: 176px; padding: 24px 28px; border-radius: 20px; border: 1px solid rgba(227, 194, 112, 0.28); box-shadow: 0 14px 34px rgba(0, 0, 0, 0.35); }
  .hello.sus { min-height: 200px; }
  .selam { position: relative; z-index: 2; display: flex; flex-direction: column; gap: 6px; max-width: 640px; }
  .row { margin-top: 8px; }
  .date { margin: 0; color: rgba(233, 236, 241, 0.75); font-size: 14px; }
  .date::first-letter { text-transform: capitalize; }
  h2 { font-family: var(--f-display); font-weight: 800; font-size: clamp(22px, 2.6vw, 30px); margin: 0; text-wrap: balance; }
  h2 em { font-style: normal; color: var(--gold); }
  .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
  .panel { display: flex; flex-direction: column; gap: 8px; min-height: 150px; }
  .panel p { margin: 0; }
  .li { display: flex; align-items: center; gap: 8px; border-radius: 12px; background: rgba(255, 255, 255, 0.03); border: 1px solid transparent; padding-right: 8px; transition: border-color 0.15s, background 0.15s; }
  .li:hover { border-color: var(--gold-dim); }
  .li.vurgu { border-color: rgba(227, 194, 112, 0.45); background: rgba(227, 194, 112, 0.08); }
  .govde { flex: 1; min-width: 0; display: flex; align-items: center; gap: 12px; padding: 8px 4px 8px 10px; border: 0; background: none; color: var(--text); text-align: left; }
  .gorsel { flex: none; width: 52px; height: 36px; border-radius: 8px; overflow: hidden; display: grid; place-items: center; background: rgba(227, 194, 112, 0.09); color: var(--gold); }
  .gorsel.dik { height: 48px; width: 36px; margin: 0 8px; }
  .gorsel img { width: 100%; height: 100%; object-fit: cover; }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .tx b, .tx span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx b { font-weight: 600; font-size: 14.5px; }
  .tx span { font-size: 13px; color: var(--muted); }
  .sag { flex: none; color: var(--muted); font-size: 13px; }
  .vurgu .sag { color: var(--gold-glow); font-weight: 700; }
  .canli { width: 9px; height: 9px; border-radius: 50%; background: var(--dim); }
  .canli.var { background: var(--good); box-shadow: 0 0 8px rgba(92, 192, 138, 0.7); }
  .bos { display: flex; align-items: center; gap: 12px; padding: 10px 12px; border: 1px dashed var(--line-2); border-radius: 12px; color: var(--muted); }
  .bos p { flex: 1; }
  .link { border: 0; background: none; padding: 0; color: var(--teal); font-weight: 600; }
  .link:hover { color: var(--neon); }
  @media (max-width: 1000px) { .grid { grid-template-columns: minmax(0, 1fr); } }
</style>
