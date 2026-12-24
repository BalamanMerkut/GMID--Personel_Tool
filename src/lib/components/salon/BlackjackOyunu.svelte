<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  export type El = {
    oyuncu: number[];
    kurpiyer: (number | null)[];
    oyuncu_deger: number;
    kurpiyer_deger: number;
    bahis: number;
    sonuc: string | null;
    odeme: number;
    ikiye: boolean;
    /** Kitaba göre en iyi hamle (sunucu 0.61 ve sonrası). */
    oneri?: "kart" | "dur" | "ikiye" | null;
  };
</script>

<script lang="ts">
  // Blackjack (tam ekran): yarım ay çuha masa; üstte krupiye, altta sen. Kısayollar: K kart, D dur, İ ikiye katla.
  // "Öneri" açıkken kitaba göre en iyi hamlenin düğmesi parlar.
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";
  import { getJson, setJson } from "../../settings.svelte";
  import BahisCubugu from "./BahisCubugu.svelte";
  import NasilOynanir from "./NasilOynanir.svelte";

  let { altin = $bindable(0), bahis = $bindable(100), el = $bindable(null) }: { altin: number; bahis: number; el: El | null } = $props();

  const SONUC: Record<string, [string, "iyi" | "kotu" | "esit"]> = {
    blackjack: ["Blackjack!", "iyi"],
    kazandi: ["Kazandın", "iyi"],
    krupiye_batti: ["Krupiye battı", "iyi"],
    berabere: ["Berabere", "esit"],
    kaybetti: ["Kaybettin", "kotu"],
    batti: ["21'i geçtin", "kotu"],
  };
  const TAKIM = ["♠", "♥", "♦", "♣"];
  const DEGER = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
  const kirmizi = (k: number) => Math.floor(k / 13) === 1 || Math.floor(k / 13) === 2;
  const yaz = (n: number) => n.toLocaleString("tr-TR");
  let mesgul = $state(false);
  let ipucu = $state(getJson("bj.ipucu", true));
  /** Bu oturumun skoru. */
  let skor = $state({ iyi: 0, esit: 0, kotu: 0 });
  const oneri = $derived(ipucu && el && !el.sonuc ? (el.oneri === "ikiye" && altin < el.bahis ? "kart" : el.oneri) : null);
  const gecerli = $derived(Number.isInteger(bahis) && bahis >= 10 && bahis <= Math.min(altin, 100000));
  const suruyor = $derived(!!el && !el.sonuc);

  async function oyna(eylem: "basla" | "kart" | "dur" | "ikiye") {
    if (mesgul) return;
    mesgul = true;
    try {
      const v = await istek<{ el: El; altin: number }>("POST", "/api/salon/blackjack", { eylem, bahis });
      const acik = (e: El | null) => (e ? e.oyuncu.length + e.kurpiyer.filter((k) => k !== null).length : 0);
      const yeni = eylem === "basla" ? 4 : Math.max(1, acik(v.el) - acik(el));
      for (let i = 0; i < yeni; i++) ses("kart", i * 110);
      if (eylem !== "kart") ses("fis");
      const tur = v.el.sonuc && SONUC[v.el.sonuc]?.[1];
      if (tur) skor[tur]++;
      if (tur && tur !== "esit") ses(tur === "iyi" ? (v.el.sonuc === "blackjack" ? "buyuk" : "kazan") : "kaybet", yeni * 110 + 250);
      el = v.el;
      altin = v.altin;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      mesgul = false;
    }
  }
  function tus(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || (e.target as HTMLElement).closest("input, textarea")) return;
    const k = e.key.toLocaleLowerCase("tr-TR");
    if (suruyor && k === "k") void oyna("kart");
    else if (suruyor && k === "d") void oyna("dur");
    else if (suruyor && el?.ikiye && altin >= el.bahis && (k === "i" || k === "ı")) void oyna("ikiye");
    else if (!suruyor && k === "enter" && gecerli && !(e.target as HTMLElement).closest("button")) void oyna("basla");
  }
</script>

<svelte:window onkeydown={tus} />

{#snippet kart(k: number | null, i: number)}
  {#if k === null}<span class="kart arka" style:--i={i}></span>
  {:else}<span class="kart" class:kirmizi={kirmizi(k)} style:--i={i}><i>{DEGER[k % 13]}<br />{TAKIM[Math.floor(k / 13)]}</i><b>{TAKIM[Math.floor(k / 13)]}</b><i class="ters">{DEGER[k % 13]}<br />{TAKIM[Math.floor(k / 13)]}</i></span>{/if}
{/snippet}

<div class="masa">
  <div class="tabla" aria-hidden="true"></div>
  <div class="deste" aria-hidden="true"><span class="kart arka"></span><span class="kart arka"></span><span class="kart arka"></span></div>
  <div class="taraf">
    {#if el}<span class="etiket">Krupiye <b class="tnum">{el.kurpiyer_deger}{el.sonuc ? "" : "+"}</b></span>{:else}<span class="etiket">Krupiye</span>{/if}
    <div class="kartlar">
      {#if el}{#each el.kurpiyer as k, i (i + ":" + k)}{@render kart(k, i)}{/each}{:else}<span class="yer"></span><span class="yer"></span>{/if}
    </div>
  </div>
  <div class="yazilar" class:sonuclu={!!el?.sonuc} aria-live="polite">
    {#if el?.sonuc}
      {@const [y, tur] = SONUC[el.sonuc] ?? [el.sonuc, "esit"]}
      <strong class={tur}>{y}{#if tur === "iyi"}<em>+{yaz(el.odeme - el.bahis)}</em>{:else if tur === "kotu"}<em>−{yaz(el.bahis)}</em>{/if}</strong>
    {:else}
      <span>BLACKJACK 3'E 2 ÖDER</span><small>Krupiye 17'de durur</small>
    {/if}
  </div>
  <div class="taraf">
    <div class="kartlar">
      {#if el}{#each el.oyuncu as k, i (i + ":" + k)}{@render kart(k, i)}{/each}{:else}<span class="yer"></span><span class="yer"></span>{/if}
    </div>
    {#if el}<span class="etiket sen" class:kotu={el.oyuncu_deger > 21}>Sen <b class="tnum">{el.oyuncu_deger}</b></span>{:else}<span class="etiket sen">21'e en yakın ol, geçme</span>{/if}
  </div>
  <div class="kose">
    <NasilOynanir oyun="blackjack" />
    {#if skor.iyi + skor.esit + skor.kotu}<span class="skor" title="Bu oturumda biten eller"><b class="iyi">{skor.iyi}</b> sen<i></i><b>{skor.esit}</b> eşit<i></i><b class="kotu">{skor.kotu}</b> krupiye</span>{/if}
    <label title="Kitaba göre en iyi hamlenin düğmesi parlar"><input type="checkbox" bind:checked={ipucu} onchange={() => void setJson("bj.ipucu", ipucu)} />Hamle öner</label>
  </div>
  {#if el}<span class="fis" title="Bahis">{yaz(el.bahis)}</span>{/if}
</div>

<BahisCubugu bind:bahis {altin} kilitli={mesgul || suruyor}>
  {#if suruyor && el}
    <button class="b cek" class:onerilen={oneri === "kart"} disabled={mesgul} onclick={() => oyna("kart")}>Kart çek<kbd>K</kbd></button>
    <button class="b dur" class:onerilen={oneri === "dur"} disabled={mesgul} onclick={() => oyna("dur")}>Dur<kbd>D</kbd></button>
    {#if el.ikiye}<button class="b ikiye" class:onerilen={oneri === "ikiye"} disabled={mesgul || altin < el.bahis} onclick={() => oyna("ikiye")} title="Bahsi ikiye katla, tek kart al, dur">İkiye katla<kbd>İ</kbd></button>{/if}
  {:else}
    <button class="b dagit" disabled={mesgul || !gecerli} onclick={() => oyna("basla")}>{el ? "Yeni el" : "Dağıt"}</button>
  {/if}
</BahisCubugu>

<style>
  .masa { --k: clamp(62px, 9.6vh, 96px); position: relative; align-self: center; width: min(1080px, 100%); height: clamp(430px, 66vh, 720px); display: flex; flex-direction: column; align-items: center; justify-content: space-between; padding: clamp(18px, 3vh, 34px) 20px clamp(40px, 8vh, 84px); }
  .tabla { position: absolute; inset: 0; border: 20px solid transparent; border-radius: 40px 40px 50% 50% / 40px 40px 62% 62%;
    background: radial-gradient(ellipse at 50% 25%, #35905e, #1f6340 55%, #134028) padding-box, linear-gradient(180deg, #8a5a2e, #5c381a 40%, #3a210d) border-box;
    box-shadow: 0 0 0 2px rgba(227, 194, 112, 0.45), 0 34px 70px rgba(0, 0, 0, 0.6), inset 0 0 90px rgba(0, 0, 0, 0.4); }
  .taraf, .yazilar { position: relative; display: flex; flex-direction: column; align-items: center; gap: 10px; }
  .etiket { padding: 4px 14px; border-radius: 999px; background: rgba(0, 0, 0, 0.38); font-size: 14px; font-weight: 600; color: rgba(255, 255, 255, 0.86); }
  .etiket b { margin-left: 6px; font-family: var(--f-display); font-size: 17px; color: var(--gold-glow); }
  .etiket.kotu b { color: #ffa3a3; }
  .kartlar { display: flex; justify-content: center; min-height: calc(var(--k) * 1.42); }
  .kart, .yer { position: relative; width: var(--k); height: calc(var(--k) * 1.42); border-radius: 10px; flex: none; }
  .kart + .kart { margin-left: calc(var(--k) * -0.3); }
  .yer { border: 2px dashed rgba(255, 255, 255, 0.2); }
  .yer + .yer { margin-left: 12px; }
  .kart { background: linear-gradient(160deg, #fffdf7, #efe9da); color: #1d1f22; display: grid; place-items: center; box-shadow: -3px 5px 14px rgba(0, 0, 0, 0.45); animation: dagit 0.42s calc(min(var(--i, 0), 2) * 90ms) cubic-bezier(0.2, 0.8, 0.3, 1) backwards; }
  .kart i { position: absolute; top: 7px; left: 8px; font-style: normal; font-weight: 800; font-size: calc(var(--k) * 0.2); line-height: 1.02; text-align: center; }
  .kart i.ters { top: auto; left: auto; right: 8px; bottom: 7px; transform: rotate(180deg); }
  .kart b { font-size: calc(var(--k) * 0.52); font-weight: 400; }
  .kart.kirmizi { color: #c0392b; }
  .kart.arka { background: radial-gradient(circle, rgba(227, 194, 112, 0.4) 0 16%, transparent 17%), repeating-linear-gradient(45deg, #5b1f2a 0 6px, #7a2a38 6px 12px); box-shadow: inset 0 0 0 4px #f3ecda, -3px 5px 14px rgba(0, 0, 0, 0.45); }
  @keyframes dagit { from { transform: translate(38vw, -26vh) rotate(24deg); opacity: 0; } }
  .deste { position: absolute; right: 7%; top: 9%; width: var(--k); height: calc(var(--k) * 1.42); transform: rotate(9deg); }
  .deste .kart { position: absolute; inset: 0; margin: 0; animation: none; }
  .deste .kart:nth-child(2) { transform: translate(-3px, -3px); }
  .deste .kart:nth-child(3) { transform: translate(-6px, -6px); }
  .yazilar { gap: 2px; min-height: 58px; justify-content: center; font-family: var(--f-display); font-weight: 800; letter-spacing: 0.2em; color: rgba(227, 194, 112, 0.5); }
  .yazilar small { font-size: 12px; letter-spacing: 0.12em; }
  .yazilar strong { display: flex; align-items: baseline; gap: 14px; padding: 8px 26px; border-radius: 16px; font-size: clamp(22px, 3.4vh, 32px); letter-spacing: 0.02em; background: rgba(0, 0, 0, 0.55); animation: bel 0.35s cubic-bezier(0.2, 1.4, 0.4, 1); }
  @keyframes bel { from { transform: scale(0.7); opacity: 0; } }
  .yazilar em { font-style: normal; }
  strong.iyi { color: #a4f2c3; box-shadow: 0 0 0 1px rgba(92, 192, 138, 0.6), 0 0 34px rgba(92, 192, 138, 0.3); }
  strong.kotu { color: #ffb0a6; }
  strong.esit { color: var(--gold-glow); }
  .fis { position: absolute; left: 27%; bottom: 25%; width: 66px; height: 66px; border-radius: 50%; display: grid; place-items: center; font-size: 13px; font-weight: 800; color: #fff; background: radial-gradient(circle, #b8322f 0 56%, transparent 57%), repeating-conic-gradient(#fff 0 12deg, #b8322f 12deg 36deg); box-shadow: 0 3px 0 #6d1a18, 0 6px 0 #d8d2c2, 0 9px 0 #6d1a18, 0 16px 22px rgba(0, 0, 0, 0.5); }
  .b { display: inline-flex; align-items: center; gap: 9px; height: 50px; padding: 0 22px; border: 0; border-radius: 15px; font-family: var(--f-display); font-size: 15.5px; font-weight: 800; color: #fff; box-shadow: 0 8px 18px rgba(0, 0, 0, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.25); }
  .b:hover:not(:disabled) { filter: brightness(1.12); }
  .b:disabled { opacity: 0.5; cursor: default; }
  .b kbd { font: 700 12px var(--f-body); padding: 1px 6px; border-radius: 5px; background: rgba(0, 0, 0, 0.28); }
  .onerilen { position: relative; outline: 3px solid var(--gold-glow); outline-offset: 3px; }
  .onerilen::before { content: "öneri"; position: absolute; left: 50%; bottom: calc(100% + 8px); translate: -50% 0; padding: 1px 9px; border-radius: 999px; font: 700 12px var(--f-body); color: #1b1608; background: var(--gold-glow); }
  .kose { position: absolute; left: 34px; top: 30px; display: flex; flex-direction: column; align-items: flex-start; gap: 8px; font-size: 13px; color: rgba(255, 255, 255, 0.8); }
  .kose label { display: flex; align-items: center; gap: 7px; cursor: pointer; }
  .kose input { accent-color: var(--gold); }
  .skor { display: flex; align-items: center; gap: 5px; padding: 4px 12px; border-radius: 999px; background: rgba(0, 0, 0, 0.35); }
  .skor b { font-family: var(--f-display); font-size: 15px; }
  .skor b.iyi { color: #a4f2c3; }
  .skor b.kotu { color: #ffb0a6; }
  .skor i { width: 1px; height: 12px; margin: 0 5px; background: rgba(255, 255, 255, 0.25); }
  .cek { background: linear-gradient(180deg, #3fa56e, #237046); }
  .dur { background: linear-gradient(180deg, #c84a45, #8d2623); }
  .ikiye { background: linear-gradient(180deg, #7d52b0, #533080); }
  .dagit { background: linear-gradient(180deg, #ffe9a8, #e3b64f 55%, #b8842a); color: #3a1f07; padding: 0 36px; font-size: 18px; }
  @media (max-width: 700px) { .deste { display: none; } .fis { left: 8%; } .kose .skor { display: none; } }
</style>
