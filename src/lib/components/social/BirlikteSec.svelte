<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "Bu akşam ne oynasak?" / "Birlikte ne izlesek?": arkadaşlarını seç, ortak listeden oy verin, kazanan sahneye çıksın.
  import { onDestroy } from "svelte";
  import { fade, scale } from "svelte/transition";
  import { odaAc } from "../../birlikte.svelte";
  import Icon from "../../Icon.svelte";
  import { nav } from "../../player.svelte";
  import { kalanOy, OY_HAKKI, sec, SEC_AD, secAc, secBaslat, secBitir, secCik, secKapat, secKatil, secOy, katildimMi, acanAdi, type Aday } from "../../sec.svelte";
  import { effectiveQuality, settings } from "../../settings.svelte";
  import { girisYap, sosyal, type Kisi } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import Avatar from "./Avatar.svelte";
  import Cover from "./Cover.svelte";
  import GecePlanla from "./GecePlanla.svelte";

  const s = $derived(sec.id ? sec.secimler[sec.id] : null);
  const tur = $derived(s?.tur ?? sec.kur ?? "oyun");
  const film = $derived(tur === "film");
  const benimId = $derived(sosyal.ben?.id ?? "");
  const benAcan = $derived(s?.acan === benimId);
  const hareket = $derived(effectiveQuality(settings.quality) === "high" && !window.matchMedia("(prefers-reduced-motion: reduce)").matches);

  // --- Kurma: çevrim içi arkadaşlar önce ---
  let secili = $state<string[]>([]);
  const arkadaslar = $derived([...sosyal.arkadaslar].sort((a, b) => Number(!!sosyal.cevrimici[b.id]) - Number(!!sosyal.cevrimici[a.id])));
  const degistir = (k: Kisi) => {
    if (secili.includes(k.id)) secili = secili.filter((x) => x !== k.id);
    else if (secili.length >= 9) notify("En çok 9 arkadaş çağırabilirsin", "info");
    else secili = [...secili, k.id];
  };

  // --- Oylama ---
  let ara = $state("");
  const kisi = $derived(new Map(s?.kisiler.map((k) => [k.kisi.id, k.kisi])));
  const listeli = $derived(s?.kisiler.filter((k) => k.listesi).length ?? 0);
  const suz = (a: Aday) => !ara.trim() || a.ad.toLocaleLowerCase("tr").includes(ara.trim().toLocaleLowerCase("tr"));
  const hepsi = $derived((s?.adaylar ?? []).filter((a) => listeli > 1 && a.kimde.length === listeli && suz(a)));
  const digerleri = $derived((s?.adaylar ?? []).filter((a) => !(listeli > 1 && a.kimde.length === listeli) && suz(a)));
  const oyVar = $derived((s?.adaylar ?? []).some((a) => a.oylar.length));
  const kalan = $derived(s ? kalanOy(s) : 0);
  const eksik = (a: Aday) => (s?.kisiler ?? []).filter((k) => k.listesi && !a.kimde.includes(k.kisi.id)).map((k) => k.kisi.ad);
  const bilinmeyen = $derived((s?.kisiler ?? []).filter((k) => !k.listesi));

  // --- Sonuç: kapaklar hızla döner, kazananda durur ---
  const kazanan = $derived(s?.sonuc ? (s.adaylar.find((a) => a.anahtar === s.sonuc!.anahtar) ?? null) : null);
  let donen = $state<Aday | null>(null);
  let gosterilen: string | null = null;
  let zaman: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!s || !kazanan || gosterilen === s.id) return;
    gosterilen = s.id;
    const l = s.adaylar.filter((a) => a.oylar.length);
    if (!hareket || l.length < 2) return;
    let n = 0;
    const don = () => {
      donen = l[n % l.length];
      if (++n > 16) return (donen = null);
      zaman = setTimeout(don, 60 + n * n * 1.1);
    };
    don();
  });
  onDestroy(() => clearTimeout(zaman));
  let planla = $state(false);

  async function odadaIzle() {
    if (!kazanan) return;
    const ad = kazanan.ad;
    secKapat();
    await odaAc({ tur: "video", ad, gizlilik: "arkadaslar" });
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && secKapat()} />

{#snippet aday(a: Aday)}
  {@const verdim = a.oylar.includes(benimId)}
  <button class="ad" class:verdim class:soluk={!verdim && kalan === 0} onclick={() => s && secOy(s, a)} aria-pressed={verdim} title={verdim ? "Oyunu geri al" : "Oy ver"}>
    <span class="kp">
      <Cover url={a.kapak} ad={a.ad} kose={10} />
      {#if verdim}<span class="muhur"><Icon name="check" size={16} /></span>{/if}
      {#if a.oylar.length}
        <span class="oyl">{#each a.oylar.slice(0, 4) as o (o)}{#if kisi.get(o)}<Avatar kisi={kisi.get(o)!} boy={24} nokta={false} />{/if}{/each}<b class="tnum">{a.oylar.length}</b></span>
      {/if}
    </span>
    <span class="isim">{a.ad}</span>
    {#if film ? a.kimde.length === 1 : eksik(a).length}<small>{film ? `${kisi.get(a.kimde[0])?.ad ?? ""} istiyor` : `${eksik(a).join(", ")} almamış`}</small>{/if}
  </button>
{/snippet}

<div class="ort" role="presentation" transition:fade={{ duration: 140 }} onclick={(e) => e.target === e.currentTarget && secKapat()}>
  <div class="kart" class:film role="dialog" aria-modal="true" aria-labelledby="sec-b" transition:scale={{ start: 0.97, duration: 180 }}>
    <header>
      {#if film}<span class="perde" aria-hidden="true"></span><span class="perde sag" aria-hidden="true"></span>{/if}
      <h2 id="sec-b">{SEC_AD[tur]}</h2>
      <p>
        {#if !s}{film ? "Arkadaşlarını seç; izlenecekler listelerinizden birlikte oylayın." : "Kim oynayacak? Hepinizde olan oyunlar oylamaya çıksın."}
        {:else if s.sonuc}{donen ? "Karar veriliyor…" : "Karar verildi"}
        {:else if !katildimMi(s)}{acanAdi(s)} seni çağırıyor
        {:else}{kalan === OY_HAKKI ? `${OY_HAKKI} oy hakkın var; istediklerine bas.` : kalan ? `${kalan} oy hakkın kaldı.` : "Oylarını verdin."}{/if}
      </p>
      <button class="kapa" title="Kapat (Esc)" aria-label="Kapat" onclick={secKapat}><Icon name="x" size={18} /></button>
    </header>

    {#if !s}
      <div class="govde">
        {#if !sosyal.ben}
          <div class="bos"><Icon name="users" size={34} /><b>Önce giriş yap</b><span>Arkadaşlarını görebilmek için Discord hesabın gerekiyor.</span>
            <button class="btn" disabled={sosyal.giriliyor} onclick={() => void girisYap().catch((e) => notify(e instanceof Error ? e.message : String(e), "info"))}><Icon name="discord" size={16} />Discord ile giriş yap</button></div>
        {:else if !arkadaslar.length}
          <div class="bos"><Icon name="users" size={34} /><b>Henüz arkadaşın yok</b><span>Topluluktan birini ekle, sonra birlikte seçin.</span>
            <button class="btn" onclick={() => (secKapat(), nav.go("social"))}><Icon name="plus" size={16} />Arkadaş ekle</button></div>
        {:else}
          <div class="kisiler">
            {#each arkadaslar as k (k.id)}
              {@const c = sosyal.cevrimici[k.id]}
              <button class="kisi" class:sec={secili.includes(k.id)} aria-pressed={secili.includes(k.id)} onclick={() => degistir(k)}>
                <Avatar kisi={k} boy={56} />
                <b>{k.ad}</b>
                <small>{c?.oyun ?? (c ? "Çevrim içi" : "Çevrim dışı")}</small>
                {#if secili.includes(k.id)}<span class="muhur"><Icon name="check" size={14} /></span>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>
      {#if sosyal.ben && arkadaslar.length}
        <footer>
          <span class="sub small">{film ? "İzlenecekler listen" : "Oyunların"} çağırdıklarına bu oylamada görünür.</span>
          <button class="btn" disabled={!secili.length || sec.mesgul} onclick={() => secBaslat(tur, secili)}><Icon name={film ? "film" : "library"} size={16} />{secili.length ? `${secili.length + 1} kişiyle başla` : "Kişi seç"}</button>
        </footer>
      {/if}
    {:else if !katildimMi(s) && !s.sonuc}
      <div class="govde">
        <div class="bos">
          <span class="yigin">{#each s.kisiler as k (k.kisi.id)}<Avatar kisi={k.kisi} boy={48} />{/each}</span>
          <b>{s.kisiler.map((k) => k.kisi.ad).join(", ")}</b>
          <span>Katılınca {film ? "izlenecekler listen" : "oyunların"} bu oylamada görünür.</span>
          <div class="dg"><button class="btn" disabled={sec.mesgul} onclick={() => secKatil(s)}>Katıl</button><button class="btn ghost" onclick={() => secCik(s)}>Şimdi değil</button></div>
        </div>
      </div>
    {:else if s.sonuc && kazanan}
      {@const g = donen ?? kazanan}
      <div class="sahne" class:bitti={!donen}>
        <span class="isik" aria-hidden="true"></span>
        <div class="odul">
          <Cover url={g.kapak} ad={g.ad} kose={14} en={planla ? "96px" : "190px"} />
        </div>
        <h3>{g.ad}{#if g.yil} <em>({g.yil})</em>{/if}</h3>
        {#if !donen}
          <div class="kim">{#each kazanan.oylar as o (o)}{#if kisi.get(o)}<Avatar kisi={kisi.get(o)!} boy={30} nokta={false} />{/if}{/each}<span>{kazanan.oylar.length} oy{s.sonuc.kura ? " · eşitlik vardı, kura çekildi" : ""}</span></div>
          {#if planla}
            <div class="pl"><GecePlanla ilkOyun={kazanan.ad} kisi={s.kisiler.filter((k) => k.katildi).length} onkapat={() => (planla = false)} /></div>
          {:else}
            <div class="dg">
              {#if film}<button class="btn" onclick={odadaIzle}><Icon name="play" size={16} />İzleme odası aç</button>
              {:else}<button class="btn" onclick={() => (planla = true)}><Icon name="bell" size={16} />Oyun gecesi planla</button>{/if}
              {#if benAcan}<button class="btn ghost" onclick={() => ((secili = s.kisiler.map((k) => k.kisi.id).filter((x) => x !== benimId)), void secCik(s).then(() => secAc(tur)))}>Yeniden oylayalım</button>{/if}
            </div>
          {/if}
        {/if}
      </div>
    {:else}
      <div class="ust-s">
        <span class="yigin kucuk">
          {#each s.kisiler as k (k.kisi.id)}<span class="u" class:bekle={!k.katildi} title={k.katildi ? k.kisi.ad : `${k.kisi.ad} henüz katılmadı`}><Avatar kisi={k.kisi} boy={34} nokta={false} /></span>{/each}
        </span>
        <span class="sub small dur">{s.kisiler.every((k) => k.katildi) ? "Herkes burada" : `${s.kisiler.filter((k) => !k.katildi).map((k) => k.kisi.ad).join(", ")} bekleniyor`}</span>
        {#if s.adaylar.length > 12}<input class="ara" type="search" placeholder="Listede ara…" bind:value={ara} />{/if}
      </div>
      <div class="govde">
        {#if hepsi.length}
          <h4>{film ? (listeli === 2 ? "İkinizin de listesinde" : "Hepinizin listesinde") : listeli === 2 ? "İkinizde de var" : "Hepinizde var"}</h4>
          <div class="izg">{#each hepsi as a (a.anahtar)}{@render aday(a)}{/each}</div>
        {/if}
        {#if digerleri.length}
          <h4>{film ? "Listelerdeki diğerleri" : "Birinizde eksik"}</h4>
          <div class="izg">{#each digerleri as a (a.anahtar)}{@render aday(a)}{/each}</div>
        {/if}
        {#if !s.adaylar.length}
          <div class="bos"><Icon name={film ? "film" : "library"} size={34} />
            {#if bilinmeyen.length}<b>{bilinmeyen.map((k) => (k.kisi.id === benimId ? "Senin" : k.kisi.ad)).join(", ")} {film ? "listesi boş görünüyor" : "oyunları görünmüyor"}</b><span>{film ? "Film & Dizi'de “İzlenecek” olanlar buraya gelir." : "Katılınca oyunları kendiliğinden gelir."}</span>
            {:else}<b>Ortak {film ? "film" : "oyun"} çıkmadı</b><span>{film ? "Film & Dizi'de “İzlenecek” ekleyin." : "Kütüphanelerinizde aynı oyun yok."}</span>{/if}
          </div>
        {:else if !hepsi.length && !digerleri.length}<p class="sub yok">“{ara}” listede yok.</p>{/if}
      </div>
      <footer>
        <button class="btn ghost" onclick={() => secCik(s)}>{benAcan ? "Oylamayı kapat" : "Ayrıl"}</button>
        {#if benAcan}<button class="btn" disabled={!oyVar || sec.mesgul} title={oyVar ? "" : "Önce biri oy versin"} onclick={() => secBitir(s)}><Icon name="trophy" size={16} />Sonucu aç</button>
        {:else}<span class="sub small">Sonucu {acanAdi(s)} açacak.</span>{/if}
      </footer>
    {/if}
  </div>
</div>

<style>
  .ort { position: fixed; inset: 0; z-index: 70; display: grid; place-items: center; padding: 20px; background: rgba(5, 6, 8, 0.72); backdrop-filter: blur(4px); }
  .kart { width: min(940px, 100%); max-height: min(780px, 100%); display: flex; flex-direction: column; border-radius: 20px; overflow: hidden; border: 1px solid rgba(227, 194, 112, 0.32); background: #131416; box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7); }
  header { position: relative; padding: 24px 64px 20px; text-align: center; overflow: hidden; border-bottom: 1px solid rgba(227, 194, 112, 0.18); background: radial-gradient(90% 160% at 50% 130%, rgba(227, 140, 60, 0.32), transparent 60%), linear-gradient(180deg, #211a15, #16130f); flex: none; }
  .film header { background: radial-gradient(60% 140% at 50% 0, rgba(255, 236, 190, 0.2), transparent 70%), #150c0f; }
  .perde { position: absolute; inset: 0 auto 0 0; width: 13%; min-width: 48px; background: repeating-linear-gradient(90deg, #5e1220 0 10px, #8c1f31 10px 20px, #450c17 20px 28px); border-radius: 0 0 40px 0; box-shadow: 6px 0 18px rgba(0, 0, 0, 0.5); }
  .perde.sag { inset: 0 0 0 auto; border-radius: 0 0 0 40px; box-shadow: -6px 0 18px rgba(0, 0, 0, 0.5); }
  h2 { position: relative; margin: 0; font: 800 25px var(--f-display); color: var(--gold-glow); }
  header p { position: relative; margin: 6px 0 0; color: var(--muted); font-size: 14px; }
  .kapa { position: absolute; top: 14px; right: 14px; width: 34px; height: 34px; border-radius: 50%; display: grid; place-items: center; border: 0; background: rgba(0, 0, 0, 0.45); color: var(--text); }
  .kapa:hover { background: rgba(0, 0, 0, 0.7); }
  .govde { overflow: auto; padding: 18px 24px 22px; flex: 1; min-height: 0; }
  footer { display: flex; align-items: center; justify-content: space-between; gap: 14px; padding: 14px 24px; border-top: 1px solid var(--line); background: rgba(255, 255, 255, 0.02); flex: none; }

  .kisiler { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 12px; }
  .kisi { position: relative; display: grid; justify-items: center; gap: 4px; padding: 18px 10px 14px; border-radius: 16px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.025); color: inherit; min-width: 0; }
  .kisi:hover { border-color: var(--gold-dim); }
  .kisi.sec { border-color: var(--gold); background: rgba(227, 194, 112, 0.1); }
  .kisi b { margin-top: 6px; font-size: 14px; }
  .kisi b, .kisi small { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { color: var(--muted); font-size: 12.5px; }
  .muhur { position: absolute; top: 8px; right: 8px; width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; background: var(--gold); color: #1b1509; box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5); }

  .ust-s { display: flex; align-items: center; gap: 12px; padding: 14px 24px 0; flex: none; }
  .dur { flex: 1; min-width: 0; }
  .yigin { display: inline-flex; }
  .yigin > :global(* + *) { margin-left: -8px; }
  .u { display: inline-flex; border-radius: 50%; box-shadow: 0 0 0 2px #131416; }
  .u.bekle { opacity: 0.35; filter: grayscale(1); }
  .ara { background: var(--coal-2); border: 1px solid var(--line-2); border-radius: 999px; padding: 7px 14px; color: var(--text); font: inherit; font-size: 13.5px; width: 190px; outline: none; }
  .ara:focus { border-color: var(--gold-dim); }
  h4 { margin: 4px 0 12px; font: 700 14px var(--f-display); color: var(--gold); }
  .izg + h4 { margin-top: 24px; }
  .izg { display: grid; grid-template-columns: repeat(auto-fill, minmax(116px, 1fr)); gap: 16px 14px; }
  .ad { display: grid; gap: 4px; align-content: start; border: 0; background: none; color: inherit; padding: 0; text-align: left; min-width: 0; }
  .kp { position: relative; display: block; border-radius: 12px; transition: transform 0.18s, box-shadow 0.18s; box-shadow: 0 0 0 1px var(--line-2); }
  .ad:hover .kp { transform: translateY(-4px); box-shadow: 0 0 0 2px var(--gold-dim), 0 14px 26px rgba(0, 0, 0, 0.5); }
  .ad.verdim .kp { box-shadow: 0 0 0 3px var(--gold), 0 10px 26px rgba(227, 194, 112, 0.18); }
  .ad.soluk .kp { opacity: 0.6; }
  .oyl { position: absolute; left: 6px; right: 6px; bottom: 6px; display: flex; align-items: center; padding: 3px 9px 3px 3px; width: max-content; max-width: calc(100% - 12px); border-radius: 999px; background: rgba(10, 11, 13, 0.86); }
  .oyl > :global(* + .av) { margin-left: -9px; }
  .oyl b { margin-left: 7px; color: var(--gold-glow); font-size: 13px; }
  .isim { font-size: 13px; font-weight: 600; margin-top: 5px; line-height: 1.3; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }

  .bos { display: grid; justify-items: center; gap: 8px; padding: 36px 20px; text-align: center; color: var(--muted); }
  .bos b { color: var(--text); font: 700 16px var(--f-display); }
  .bos .btn { margin-top: 8px; }
  .yok { text-align: center; padding: 24px; }
  .dg { display: flex; gap: 10px; justify-content: center; flex-wrap: wrap; }

  .sahne { position: relative; display: grid; justify-items: center; gap: 12px; padding: 30px 24px 34px; overflow: auto; min-height: 0; }
  .isik { position: absolute; top: -40px; left: 50%; width: 560px; height: 440px; translate: -50% 0; pointer-events: none; clip-path: polygon(44% 0, 56% 0, 100% 100%, 0 100%); background: linear-gradient(180deg, rgba(255, 232, 170, 0.34), rgba(255, 232, 170, 0.02) 90%); opacity: 0.35; transition: opacity 0.5s; }
  .bitti .isik { opacity: 1; }
  .odul { position: relative; border-radius: 14px; box-shadow: 0 0 0 3px rgba(227, 194, 112, 0.35), 0 24px 50px rgba(0, 0, 0, 0.6); }
  .bitti .odul { box-shadow: 0 0 0 4px var(--gold), 0 0 60px rgba(227, 194, 112, 0.4), 0 24px 50px rgba(0, 0, 0, 0.6); animation: cik 0.5s cubic-bezier(0.2, 1.5, 0.4, 1); }
  @keyframes cik { from { transform: scale(0.9); } }
  @media (prefers-reduced-motion: reduce) { .bitti .odul { animation: none; } }
  h3 { position: relative; margin: 8px 0 0; font: 800 23px var(--f-display); text-align: center; }
  h3 em { font-style: normal; color: var(--muted); font-weight: 600; font-size: 18px; }
  .kim { position: relative; display: flex; align-items: center; color: var(--muted); font-size: 14px; }
  .kim > :global(.av + .av) { margin-left: -8px; }
  .kim span:last-child { margin-left: 10px; }
  .sahne .dg { position: relative; margin-top: 8px; }
  .pl { position: relative; width: min(620px, 100%); }
</style>
