<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "GMID oyunu yavaşlatıyor mu?": GMID açık ve uykudayken oyunun FPS'ini ölçer, farkı ve hangi parçanın yorduğunu söyler.
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import { ago } from "../time";
  import { notify } from "../toast.svelte";
  import type { FpsEtki, FpsEtkiSonuc, FpsStatus, OyundaDurum } from "../types";
  import Bilgi from "./Bilgi.svelte";

  let { onkuruldu, onhafif }: { onkuruldu?: (s: FpsStatus) => void; onhafif?: (d: OyundaDurum) => void } = $props();

  let d = $state<FpsEtki | null>(null);
  let mesgul = $state(false);
  /** Sonuçtan sonra yapılan düzeltme (düğmeler yerine yazılır). */
  let duzeltildi = $state("");
  const suruyor = $derived(d?.asama === "bekliyor" || d?.asama === "olcuyor");
  const s = $derived(d?.sonuc ?? null);

  onMount(() => {
    void api.fps.etki().then((x) => (d = x)).catch(() => {});
    const stop = on<FpsEtki>("fps-etki", (x) => (d = x));
    return () => void stop.then((f) => f());
  });

  async function basla() {
    mesgul = true;
    duzeltildi = "";
    try {
      // Ölçüm aracı yoksa önce kurulur (Windows bir kez yönetici izni sorar).
      let st = await api.fps.status();
      if (st.state !== "ready" && st.state !== "running") {
        st = await api.fps.setup();
        onkuruldu?.(st);
        if (st.relogin) {
          notify("İzin verildi · Windows oturumunu bir kez kapatıp aç, sonra testi başlat", "check");
          return;
        }
      }
      await api.fps.etkiBasla();
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = false;
    }
  }

  async function duzelt(is: () => Promise<unknown>, yazi: string) {
    mesgul = true;
    try {
      await is();
      duzeltildi = yazi;
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = false;
    }
  }
  const enHafif = () => duzelt(async () => onhafif?.(await api.fps.oyundaSec(true)), "Oyun açıkken GMID en hafifte. Testi bir daha çalıştırıp farkı görebilirsin.");
  const kaydetme = () =>
    duzelt(async () => {
      const r = await api.replay.status();
      await api.replay.setSettings({ ...r.settings, game: "off", auto: false });
    }, "Oyun açıkken artık kaydedilmeyecek. Ayarlar → Oyun ve klip'ten geri açabilirsin.");

  function baslik(x: FpsEtkiSonuc): string {
    if (x.karar === "yok") return "GMID oyununu yavaşlatmıyor";
    if (x.karar === "az") return `Etkisi küçük: %${Math.round(x.kayip)}`;
    if (x.karar === "belirgin") return `GMID FPS'i %${Math.round(x.kayip)} düşürüyor`;
    if (x.karar === "sinir") return "Oyun ekranının hızında sabit; GMID onu düşürmüyor";
    return "Sahne çok değişti, sonuç güvenilmez";
  }
  const altYazi = (x: FpsEtkiSonuc) =>
    x.karar === "belirsiz" ? "Oyunda sabit bir yerde durup yeniden dene." : `${x.oyun || "Oyun"} · ${x.kayitFps ? `klip kaydı ${x.kayitFps} kare${x.kodlayici ? ` (${x.kodlayici})` : ""}` : "klip kaydı kapalı"} · ${ago(x.at, Date.now())}`;
  const enCok = $derived(s ? Math.max(s.acik, s.kapali, 1) : 1);
</script>

<section class="panel etki">
  <div class="ust">
    <div class="yz">
      <h3 class="h2"><Icon name="bolt" />GMID oyunu yavaşlatıyor mu?</h3>
      <p class="sub small">
        GMID açık ve uykudayken FPS'ini ölçer; yaklaşık bir dakika sürer.<Bilgi>Testi başlat, oyununa geç ve sabit bir yerde
        dur. GMID yarım dakika uyuyup kendisi uyanır, sonucu oyunun üstünde söyler. Uykudayken pencereleri kararır, sesli komut
        dinlenmez, klip alınamaz; klip kaydı açıksa o ana kadarki kayıt silinir. Oyuna hiçbir şey eklenmez (Intel PresentMon). Araç kurulu değilse ilk seferde Windows yönetici izni sorar.</Bilgi>
      </p>
    </div>
    {#if suruyor}
      <button class="btn ghost" onclick={() => void api.fps.etkiIptal()}>Vazgeç</button>
    {:else}
      <button class="btn" class:ghost={!!s} disabled={mesgul} onclick={basla}>{mesgul ? "Hazırlanıyor…" : s ? "Yeniden ölç" : "Testi başlat"}</button>
    {/if}
  </div>

  {#if suruyor && d}
    <div class="surec" role="status">
      <b>{d.asama === "bekliyor" ? "Şimdi oyununa geç" : d.yazi}</b>
      <div class="cubuk"><i style:transform="scaleX({d.yuzde / 100})"></i></div>
      <span class="sub small">{d.asama === "bekliyor" ? "Sabit bir yerde dur; oyun öne gelince ölçüm başlar." : "Bitene kadar oyunda ve aynı yerde kal."}</span>
    </div>
  {:else}
    {#if d?.asama === "hata"}<p class="hata small"><Icon name="info" size={14} />{d.yazi}.</p>{/if}
    {#if s}
      <div class="sonuc {s.karar}">
        <div class="karar"><b>{baslik(s)}</b><span class="sub small">{altYazi(s)}</span></div>
        {#if s.karar !== "belirsiz"}
          {#each [["GMID açık", s.acik, s.acikDip], ["GMID uykuda", s.kapali, s.kapaliDip]] as [string, number, number][] as [ad, fps, dip], i (ad)}
            <div class="satir">
              <span class="ad">{ad}</span>
              <div class="ray"><i class:altin={i === 0} style:width="{(fps / enCok) * 100}%"></i></div>
              <span class="tnum deger"><b>{Math.round(fps)}</b> FPS</span>
              <span class="tnum sub small dip" title="En yavaş yüzde 1'lik kareler: takılmalar burada görünür">en düşük {Math.round(dip)}</span>
            </div>
          {/each}
        {/if}
        {#if s.yuk?.length}
          <div class="yuk">
            <b class="small">GMID'de en çok yoran</b>
            {#each s.yuk.slice(0, 4) as y (y.ad)}
              <div class="ys small"><span>{y.ad}</span><span class="tnum sub">ekran kartı %{y.ekran.toFixed(1).replace(".", ",")} · işlemci %{y.islemci.toFixed(1).replace(".", ",")}</span></div>
            {/each}
          </div>
        {/if}
        {#if s.kodlayici === "İşlemci"}
          <p class="sub small tamam">Kayıt ekran kartı yerine işlemciyle yapılıyor; asıl yük bu.<Bilgi>Genelde başka bir program (NVIDIA ShadowPlay, OBS) aynı anda kaydederken ya da ekran kartı sürücüsü eskiyken olur. Onu kapat ya da sürücüyü güncelle, GMID birkaç dakika içinde ekran kartını yeniden dener.</Bilgi></p>
        {/if}
        {#if duzeltildi}
          <p class="small tamam"><Icon name="check" size={14} />{duzeltildi}</p>
        {:else if s.karar === "belirgin"}
          <div class="dugmeler">
            <button class="btn sm" disabled={mesgul} onclick={enHafif}>Oyunda en hafife geç</button>
            {#if s.kayitFps}<button class="btn ghost sm" disabled={mesgul} onclick={kaydetme}>Yalnız klip kaydını durdur</button>{/if}
          </div>
        {/if}
      </div>
    {/if}
  {/if}
</section>

<style>
  .etki { display: flex; flex-direction: column; gap: 14px; }
  .ust { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
  .yz { flex: 1 1 320px; display: flex; flex-direction: column; gap: 4px; }
  .yz p { margin: 0; }
  .surec { display: flex; flex-direction: column; gap: 8px; }
  .cubuk { height: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .cubuk i { display: block; height: 100%; background: var(--gold); transform-origin: left; transition: transform 0.4s linear; }
  .hata { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--bad); }
  .sonuc { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; border-radius: 14px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.025); }
  .sonuc.yok, .sonuc.sinir { border-color: rgba(80, 200, 120, 0.45); }
  .sonuc.belirgin { border-color: var(--gold); }
  .karar { display: flex; flex-direction: column; gap: 2px; }
  .karar b { font-family: var(--f-display); font-size: 19px; }
  .satir { display: grid; grid-template-columns: 96px minmax(80px, 1fr) 76px 92px; align-items: center; gap: 12px; }
  .ad { font-size: 13px; color: var(--muted); }
  .ray { height: 12px; }
  .ray i { display: block; height: 100%; min-width: 4px; border-radius: 2px 4px 4px 2px; background: #7d828c; }
  .ray i.altin { background: var(--gold); }
  .yuk { display: flex; flex-direction: column; gap: 4px; padding-top: 10px; border-top: 1px solid var(--line); }
  .ys { display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .deger { text-align: right; font-size: 13px; }
  .deger b { font-size: 17px; }
  .dip { text-align: right; }
  .dugmeler { display: flex; flex-wrap: wrap; gap: 8px; padding-top: 2px; }
  .tamam { display: flex; align-items: center; gap: 6px; margin: 0; }
  @media (max-width: 640px) { .satir { grid-template-columns: 84px 1fr 70px; } .dip { display: none; } }
</style>
