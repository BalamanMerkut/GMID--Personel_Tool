<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // "Oyun açıkken GMID": Normal ya da En hafif; altında son oyunda GMID'in bilgisayarı ne kadar yorduğu.
  import { onMount } from "svelte";
  import { api } from "../api";
  import { on } from "../bus";
  import Icon from "../Icon.svelte";
  import type { IconName } from "../icons";
  import { ago } from "../time";
  import { SON } from "../yenilikler";
  import { notify } from "../toast.svelte";
  import type { OyundaDurum } from "../types";
  import Bilgi from "./Bilgi.svelte";

  let { d = $bindable(null) }: { d?: OyundaDurum | null } = $props();
  let mesgul = $state(false);

  onMount(() => {
    void api.fps.oyunda().then((x) => (d = x)).catch(() => {});
    const stop = on<OyundaDurum>("oyunda", (x) => (d = x));
    return () => void stop.then((f) => f());
  });

  async function sec(hafif: boolean) {
    if (!d || d.hafif === hafif) return;
    mesgul = true;
    try {
      d = await api.fps.oyundaSec(hafif);
    } catch (e) {
      notify(String(e), "info");
    } finally {
      mesgul = false;
    }
  }

  const KIPLER: { hafif: boolean; ad: string; alt: string; simge: IconName }[] = [
    { hafif: false, ad: "Normal", alt: "Klip kaydı, sesli komutlar ve indirmeler çalışır.", simge: "check" },
    { hafif: true, ad: "En hafif", alt: "Hepsi durur, oyun kapanınca geri gelir.", simge: "bolt" },
  ];
  const yuzde = (v: number) => `%${v.toFixed(1).replace(".", ",")}`;
  const son = $derived(d?.son ?? null);
  const toplam = $derived(son ? son.yuk.reduce((t, y) => ({ islemci: t.islemci + y.islemci, ekran: t.ekran + y.ekran }), { islemci: 0, ekran: 0 }) : null);
  /** Parça çubukları en çok yorana göre; hepsi çok küçükse dolu görünmesin diye en az %5'lik ölçek. */
  const olcek = $derived(son ? Math.max(5, ...[...son.yuk, ...(d?.digerleri ?? [])].map((y) => Math.max(y.ekran, y.islemci))) : 5);

  /** Yapıştırılınca sebebi tek başına anlatan özet: ölçüm, klip kaydının ayarı ve varsa FPS denemesi. */
  async function kopyala() {
    if (!son || !toplam) return;
    const [k, e] = await Promise.all([api.replay.status().catch(() => null), api.fps.etki().catch(() => null)]);
    const satir = (y: { ad: string; ekran: number; islemci: number }) => `- ${y.ad}: ekran kartı ${yuzde(y.ekran)}, işlemci ${yuzde(y.islemci)}`;
    const f = e?.sonuc;
    const metin = [
      `GMID oyun yükü · sürüm ${SON.v}`,
      `${son.oyun} · ${sure(son.dakika)} · ${son.olcum} ölçüm · ${son.hafif ? "En hafif" : "Normal"}`,
      d?.karar?.yazi,
      `GMID toplam: ekran kartı ${yuzde(toplam.ekran)}, işlemci ${yuzde(toplam.islemci)}`,
      ...son.yuk.map(satir),
      ...(d?.digerleri.length ? ["Diğer programlar:", ...d.digerleri.map(satir)] : []),
      k && `Klip kaydı: ${k.settings.enabled ? { light: "oyunda hafif", full: "oyunda tam", off: "oyunda kapalı" }[k.settings.game] : "kapalı"} · ${k.settings.fps ? `${k.settings.fps} FPS` : "ekran hızında"} · ${k.encoder ?? "kodlayıcı yok"}${k.settings.allMonitors ? " · bütün ekranlar" : ""}`,
      f && `FPS denemesi (${f.oyun}): GMID açık ${Math.round(f.acik)} (en düşük ${Math.round(f.acikDip)}), uykuda ${Math.round(f.kapali)} (en düşük ${Math.round(f.kapaliDip)})`,
    ];
    await navigator.clipboard.writeText(metin.filter(Boolean).join("\n")).then(
      () => notify("Özet kopyalandı, Ctrl+V ile yapıştırabilirsin", "check"),
      () => notify("Kopyalanamadı", "info"),
    );
  }
  const sure = (dk: number) => (dk < 1 ? "1 dk'dan kısa" : dk < 60 ? `${dk} dk` : `${Math.floor(dk / 60)} sa${dk % 60 ? ` ${dk % 60} dk` : ""}`);
</script>

<section class="panel oyunda">
  <h3 class="h2">
    <Icon name="library" />Oyun açıkken GMID<Bilgi>En hafifte oyun boyunca klip alınmaz, "kaset" gibi sesli komutlar dinlenmez, indirmeler bekler.
      Sesle yazma, oyun içi panel, müzik, arkadaşlar ve oyun süresi çalışmaya devam eder.</Bilgi>
  </h3>
  <div class="kipler" role="radiogroup" aria-label="Oyun açıkken GMID">
    {#each KIPLER as k (k.ad)}
      <button class="kip" role="radio" aria-checked={d?.hafif === k.hafif} disabled={!d || mesgul} onclick={() => sec(k.hafif)}>
        <span class="sim"><Icon name={k.simge} size={18} /></span>
        <span class="tx"><b>{k.ad}</b><span class="sub small">{k.alt}</span></span>
      </button>
    {/each}
  </div>
  {#if d?.etkin}<p class="simdi small"><Icon name="bolt" size={14} />{d.oyun ?? "Oyun"} açık: GMID şu an en hafifte.</p>{/if}

  {#if son && toplam}
    <div class="rapor">
      <div class="rust">
        <span class="small"><b>Son oyunda GMID'in yükü</b>{" "}<span class="sub">· {son.oyun} · {sure(son.dakika)} · {ago(son.at, Date.now())}{son.hafif ? " · en hafifte" : ""}</span></span>
        <span class="tnum small topl">ekran kartı <b>{yuzde(toplam.ekran)}</b> · işlemci <b>{yuzde(toplam.islemci)}</b></span>
        <button class="btn ghost sm" onclick={kopyala}><Icon name="copy" size={14} />Özeti kopyala</button>
      </div>
      {#if d?.karar}<p class="karar" class:iyi={d.karar.iyi}><Icon name={d.karar.iyi ? "check" : "bolt"} size={16} />{d.karar.yazi}</p>{/if}
      {#each son.yuk.slice(0, 5) as y (y.ad)}
        <div class="satir small">
          <span class="ad">{y.ad}</span>
          <span class="raylar" aria-hidden="true">
            <i class="e" style:width="{(y.ekran / olcek) * 100}%"></i>
            <i class="c" style:width="{(y.islemci / olcek) * 100}%"></i>
          </span>
          <span class="tnum sub deger"><i class="nk e"></i>{yuzde(y.ekran)}</span>
          <span class="tnum sub deger"><i class="nk c"></i>{yuzde(y.islemci)}</span>
        </div>
      {:else}
        <span class="sub small">Ölçülemeyecek kadar az.</span>
      {/each}
      {#if d?.digerleri.length}
        <b class="small bas">Diğer programlar<Bilgi>Oyunun kendisi listede yok. Program adları kaydedilmez ve bir yere gönderilmez; GMID kapanınca silinir.</Bilgi></b>
        {#each d.digerleri as y (y.ad)}
          <div class="satir small">
            <span class="ad">{y.ad}</span>
            <span class="raylar" aria-hidden="true">
              <i class="e" style:width="{(y.ekran / olcek) * 100}%"></i>
              <i class="c" style:width="{(y.islemci / olcek) * 100}%"></i>
            </span>
            <span class="tnum sub deger"><i class="nk e"></i>{yuzde(y.ekran)}</span>
            <span class="tnum sub deger"><i class="nk c"></i>{yuzde(y.islemci)}</span>
          </div>
        {/each}
      {/if}
      {#if son.yuk.length || d?.digerleri.length}<span class="sub small lej"><i class="nk e"></i>Ekran kartı <i class="nk c"></i>İşlemci</span>{/if}
    </div>
  {/if}
</section>

<style>
  .oyunda { display: flex; flex-direction: column; gap: 14px; }
  .h2 { margin: 0; }
  .kipler { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 12px; }
  .kip { display: flex; align-items: center; gap: 12px; text-align: left; padding: 14px 16px; border-radius: 14px; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.025); color: var(--text); font: inherit; cursor: pointer; transition: border-color 0.15s, background 0.15s; }
  .kip:hover:not(:disabled) { background: rgba(255, 255, 255, 0.05); }
  .kip:disabled { cursor: default; }
  .kip[aria-checked="true"] { border-color: var(--gold); background: rgba(227, 194, 112, 0.09); }
  .sim { width: 38px; height: 38px; flex: none; display: grid; place-items: center; border-radius: 11px; background: rgba(255, 255, 255, 0.06); color: var(--muted); }
  .kip[aria-checked="true"] .sim { background: var(--gold); color: #1a1408; }
  .tx { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .tx b { font-size: 15px; }
  .simdi { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--gold); }
  .rapor { display: flex; flex-direction: column; gap: 9px; padding-top: 14px; border-top: 1px solid var(--line); }
  .rust { display: flex; align-items: center; gap: 6px 16px; flex-wrap: wrap; }
  .karar { display: flex; align-items: center; gap: 8px; margin: 0; font-weight: 600; color: var(--gold); }
  .karar.iyi { color: var(--teal); }
  .bas { display: flex; align-items: center; gap: 6px; margin-top: 4px; }
  .topl { margin-left: auto; color: var(--muted); }
  .topl b { color: var(--text); }
  .satir { display: grid; grid-template-columns: minmax(130px, 240px) 1fr 62px 62px; align-items: center; gap: 12px; }
  .raylar { display: flex; flex-direction: column; gap: 2px; }
  .raylar i { height: 5px; min-width: 2px; border-radius: 1px 3px 3px 1px; }
  .e { background: var(--gold); }
  .c { background: var(--teal); }
  .deger { display: flex; align-items: center; justify-content: flex-end; gap: 6px; }
  .nk { width: 8px; height: 8px; border-radius: 2px; flex: none; }
  .lej { display: flex; align-items: center; gap: 6px; }
  .lej .c { margin-left: 8px; }
  @media (max-width: 760px) { .satir { grid-template-columns: 1fr 62px 62px; } .raylar { display: none; } }
</style>
