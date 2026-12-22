<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikâne Slotu (tam ekran): üç makara gerçekten döner ve sırayla durur, sağda çekilen kol, solda ödeme tablosu.
  // Sonucu sunucu belirler; makaralar yalnız gösterir. Boşluk tuşu ya da kol çevirir.
  import { tick } from "svelte";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import { ses, tikirti } from "../../oyunSes";
  import BahisCubugu from "./BahisCubugu.svelte";

  let { altin = $bindable(0), bahis = $bindable(100) }: { altin: number; bahis: number } = $props();

  /** Sembol, adı, üçlü çarpanı (sunucudaki SLOT ile aynı sıra). */
  const SEMBOL = [
    ["🏰", "Kale", 50],
    ["👑", "Taç", 20],
    ["🔥", "Şömine", 10],
    ["🍷", "Şarap", 6],
    ["🎲", "Zar", 4],
    ["🃏", "Kart", 3],
  ] as const;
  const N = SEMBOL.length;
  const rasgele = () => Math.floor(Math.random() * N);
  const bekle = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const yaz = (n: number) => n.toLocaleString("tr-TR");
  /** Durunca görünen üç sembol: üst, orta (sonuç), alt. */
  const pencere = (m: number) => [(m + N - 1) % N, m, (m + 1) % N];

  let serit = $state<number[][]>([pencere(0), pencere(1), pencere(2)]);
  let kay = $state<number[]>([0, 0, 0]);
  let sure = $state<number[]>([0, 0, 0]);
  let donuyor = $state(false);
  let kol = $state(false);
  let sonuc = $state<{ makara: number[]; odeme: number; net: number; bahis: number } | null>(null);
  let gecmis = $state<{ makara: number[]; net: number }[]>([]);
  let enBuyuk = $state(0);
  const gecerli = $derived(Number.isInteger(bahis) && bahis >= 10 && bahis <= Math.min(altin, 100000));
  const buyuk = $derived(!!sonuc && sonuc.odeme >= sonuc.bahis * 10);
  const kazanan = (i: number) => {
    if (!sonuc || !sonuc.odeme) return false;
    return sonuc.makara.filter((x) => x === sonuc!.makara[i]).length > 1;
  };

  async function cevir() {
    if (donuyor || !gecerli) return;
    donuyor = kol = true;
    sonuc = null;
    setTimeout(() => (kol = false), 320);
    const b = bahis;
    try {
      const v = await istek<{ makara: number[]; odeme: number; altin: number }>("POST", "/api/salon/slot", { bahis: b });
      altin -= b;
      // Şeridin başında sonuç, sonunda şu an görünenler: en alttan yukarı değil, yukarıdan aşağı akar.
      sure = [0, 0, 0];
      serit = v.makara.map((m, i) => [...pencere(m), ...Array.from({ length: 16 + i * 8 }, rasgele), ...serit[i].slice(0, 3)]);
      kay = serit.map((s) => s.length - 3);
      await tick();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      sure = [1000, 1450, 1900];
      kay = [0, 0, 0];
      tikirti(1700);
      for (const t of sure) ses("dur", t - 60);
      await bekle(2000);
      serit = v.makara.map(pencere);
      sonuc = { ...v, net: v.odeme - b, bahis: b };
      ses(v.odeme >= b * 10 ? "buyuk" : v.odeme ? "kazan" : "kaybet");
      gecmis = [{ makara: v.makara, net: v.odeme - b }, ...gecmis].slice(0, 7);
      enBuyuk = Math.max(enBuyuk, v.odeme);
      altin = v.altin;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      donuyor = false;
    }
  }
  function tus(e: KeyboardEvent) {
    if (e.code !== "Space" || (e.target as HTMLElement).closest("input, textarea, button")) return;
    e.preventDefault();
    void cevir();
  }
</script>

<svelte:window onkeydown={tus} />

<div class="salon-slot">
  <aside class="levha">
    <h3>Ödemeler</h3>
    {#each SEMBOL as [e, ad, x] (ad)}
      <div class="od" class:yandi={sonuc && sonuc.makara.every((m) => SEMBOL[m][1] === ad)}><span class="uc">{e}{e}{e}</span><span class="ad">{ad}</span><b>{x}×</b></div>
    {/each}
    <div class="od ikili"><span class="uc">herhangi 2 aynı</span><b>1,5×</b></div>
  </aside>

  <div class="makine" class:kazandi={!!sonuc && sonuc.odeme > 0} class:buyuk>
    <div class="tepe"><span>MALİKÂNE</span><b>SLOTU</b></div>
    <div class="govde">
      <div class="lambalar ust" aria-hidden="true">{#each Array(15) as _, i (i)}<i style:--i={i}></i>{/each}</div>
      <div class="cam">
        {#each serit as s, i (i)}
          <div class="makara">
            <div class="serit" class:hizli={donuyor && sure[i] > 0} style:transform="translateY(calc(var(--h) * {-kay[i]}))" style:transition="transform {sure[i]}ms cubic-bezier(0.12, 0.7, 0.2, 1.02)">
              {#each s as m, k (k)}<span class:parla={!donuyor && k === 1 && kazanan(i)}>{SEMBOL[m][0]}</span>{/each}
            </div>
          </div>
        {/each}
        <span class="cizgi" aria-hidden="true"></span>
      </div>
      <div class="lambalar" aria-hidden="true">{#each Array(15) as _, i (i)}<i style:--i={i}></i>{/each}</div>
      <p class="ekran" class:iyi={!!sonuc && sonuc.odeme > 0} aria-live="polite">
        {#if donuyor}Dönüyor…{:else if sonuc}{sonuc.odeme === 0 ? "Bu sefer olmadı" : buyuk ? `BÜYÜK İKRAMİYE  +${yaz(sonuc.odeme)}` : `KAZANDIN  +${yaz(sonuc.odeme)}`}{:else}Kolu çek, şansını dene{/if}
      </p>
    </div>
    <button class="kol" class:cekildi={kol} disabled={donuyor || !gecerli} onclick={cevir} aria-label="Kolu çek"><i class="cubuk"></i><i class="top"></i><i class="yuva"></i></button>
    <div class="kaide"></div>
  </div>

  <aside class="levha">
    <h3>Son çevirişler</h3>
    {#each gecmis as g, i (gecmis.length - i + "-" + g.makara.join(""))}
      <div class="od"><span class="uc">{g.makara.map((m) => SEMBOL[m][0]).join("")}</span><b class:iyi={g.net > 0} class:kotu={g.net < 0}>{g.net > 0 ? "+" : ""}{yaz(g.net)}</b></div>
    {:else}
      <p class="bos">Daha çevirmedin.</p>
    {/each}
    {#if enBuyuk}<div class="od ikili"><span class="uc">bu oturumun en büyüğü</span><b class="iyi">{yaz(enBuyuk)}</b></div>{/if}
  </aside>
</div>
<BahisCubugu bind:bahis {altin} kilitli={donuyor}>
  <button class="cevir" disabled={donuyor || !gecerli} onclick={cevir}>{donuyor ? "Dönüyor…" : "ÇEVİR"}</button>
</BahisCubugu>

<style>
  .salon-slot { --h: clamp(64px, 11.5vh, 122px); display: grid; grid-template-columns: minmax(170px, 230px) auto minmax(170px, 230px); justify-content: center; align-items: center; gap: clamp(20px, 5vw, 84px); }
  .levha { display: flex; flex-direction: column; gap: 4px; padding: 16px; border-radius: 18px; background: rgba(16, 5, 8, 0.78); border: 1px solid rgba(227, 194, 112, 0.4); box-shadow: 0 14px 34px rgba(0, 0, 0, 0.45); }
  .levha h3 { margin: 0 0 6px; font-family: var(--f-display); font-size: 13px; letter-spacing: 0.08em; color: var(--gold); text-align: center; }
  .od { display: flex; align-items: center; gap: 8px; padding: 5px 8px; border-radius: 10px; font-size: 13px; }
  .od .uc { font-size: 17px; letter-spacing: -1px; white-space: nowrap; }
  .od .ad { color: var(--muted); }
  .od b { margin-left: auto; font-family: var(--f-display); color: var(--gold-glow); }
  .od.yandi { background: rgba(227, 194, 112, 0.24); box-shadow: 0 0 0 1px var(--gold); }
  .od.ikili { margin-top: 6px; border-top: 1px solid rgba(227, 194, 112, 0.25); border-radius: 0; padding-top: 10px; }
  .od.ikili .uc { font-size: 12px; letter-spacing: 0; color: var(--muted); }
  b.iyi { color: var(--good); }
  b.kotu { color: #ff9c9c; }
  .bos { margin: 6px; font-size: 13px; color: var(--muted); text-align: center; }

  .makine { position: relative; display: flex; flex-direction: column; align-items: center; margin-right: 46px; }
  .tepe { position: relative; z-index: 1; display: flex; flex-direction: column; align-items: center; padding: 12px 54px 14px; margin-bottom: -6px; border-radius: 90px 90px 12px 12px; font-family: var(--f-display); line-height: 1; color: #ffe9a8; background: linear-gradient(180deg, #a23548, #5b1f2a); border: 3px solid #d9b65e; box-shadow: 0 0 34px rgba(255, 190, 90, 0.35); }
  .tepe span { font-size: 12px; letter-spacing: 0.34em; margin-right: -0.34em; }
  .tepe b { font-size: 27px; letter-spacing: 0.12em; margin-right: -0.12em; text-shadow: 0 0 16px rgba(255, 200, 100, 0.8); }
  .govde { padding: 16px 22px 16px; border-radius: 26px; background: linear-gradient(180deg, #7a2636, #45141f 60%, #2a0c13); border: 4px solid #d9b65e; box-shadow: inset 0 0 0 5px #2a0d12, inset 0 0 0 6px rgba(227, 194, 112, 0.35), 0 26px 60px rgba(0, 0, 0, 0.6); }
  .lambalar { display: flex; justify-content: space-between; padding: 4px 6px 10px; }
  .lambalar:not(.ust) { padding: 10px 6px 4px; }
  .lambalar i { width: 9px; height: 9px; border-radius: 50%; background: #c79a45; box-shadow: 0 0 6px rgba(255, 200, 100, 0.5); animation: lamba 1.6s calc(var(--i) * 107ms) ease-in-out infinite alternate; }
  .kazandi .lambalar i { animation-duration: 0.28s; animation-delay: calc(var(--i) * 40ms); }
  @keyframes lamba { from { background: #7c5c25; box-shadow: none; } to { background: #ffe9a8; box-shadow: 0 0 12px #ffd36b; } }
  .cam { position: relative; display: grid; grid-template-columns: repeat(3, clamp(92px, 16vh, 168px)); gap: 10px; padding: 10px; border-radius: 16px; background: #15070a; box-shadow: inset 0 6px 18px rgba(0, 0, 0, 0.9); }
  .makara { position: relative; height: calc(var(--h) * 3); overflow: hidden; border-radius: 10px; background: linear-gradient(90deg, #d9d0bd, #fffdf6 30% 70%, #d9d0bd); }
  .makara::after { content: ""; position: absolute; inset: 0; background: linear-gradient(180deg, rgba(20, 8, 10, 0.75), rgba(20, 8, 10, 0.12) 30%, transparent 42% 58%, rgba(20, 8, 10, 0.12) 70%, rgba(20, 8, 10, 0.75)); }
  .serit { will-change: transform; }
  .serit span { height: var(--h); display: grid; place-items: center; font-size: calc(var(--h) * 0.68); line-height: 1; user-select: none; }
  .serit span.parla { animation: parla 0.5s ease-in-out infinite alternate; }
  @keyframes parla { to { transform: scale(1.18); filter: drop-shadow(0 0 10px #ffb93b); } }
  .cizgi { position: absolute; left: 2px; right: 2px; top: 50%; height: 3px; margin-top: -1.5px; background: rgba(192, 57, 43, 0.65); pointer-events: none; }
  .kazandi .cizgi { background: var(--gold-glow); box-shadow: 0 0 16px var(--gold); }
  .ekran { margin: 8px 0 0; padding: 9px 12px; min-height: 42px; border-radius: 10px; text-align: center; font-family: var(--f-display); font-weight: 800; font-size: 16px; letter-spacing: 0.04em; color: #ffb347; background: #120608; box-shadow: inset 0 0 0 1px rgba(227, 194, 112, 0.35), inset 0 3px 10px #000; }
  .ekran.iyi { color: #ffe27a; text-shadow: 0 0 12px rgba(255, 200, 80, 0.8); }
  .buyuk .govde { animation: sars 0.36s ease-in-out 4; }
  @keyframes sars { 25% { transform: rotate(-0.8deg) scale(1.015); } 75% { transform: rotate(0.8deg) scale(1.015); } }
  .kaide { width: 108%; height: 24px; margin-top: -4px; border-radius: 6px 6px 16px 16px; background: linear-gradient(180deg, #d9b65e, #7d5c22); box-shadow: 0 22px 40px rgba(0, 0, 0, 0.6); }

  .kol { position: absolute; right: -56px; top: 30%; width: 54px; height: 210px; border: 0; padding: 0; background: none; }
  .kol i { position: absolute; display: block; }
  .kol .yuva { left: 0; bottom: 14px; width: 34px; height: 64px; border-radius: 6px 14px 14px 6px; background: linear-gradient(90deg, #8d6a2b, #e3c270 60%, #8d6a2b); box-shadow: 0 6px 14px rgba(0, 0, 0, 0.5); }
  .kol .cubuk { left: 22px; bottom: 44px; width: 10px; height: 130px; border-radius: 6px; background: linear-gradient(90deg, #7c8187, #f1f3f5 45%, #7c8187); transform-origin: bottom; transition: transform 0.3s cubic-bezier(0.3, 0.7, 0.3, 1); }
  .kol .top { left: 8px; top: 0; width: 38px; height: 38px; border-radius: 50%; background: radial-gradient(circle at 34% 28%, #ff9d9d, #c8202c 50%, #6d0c14); box-shadow: 0 6px 14px rgba(0, 0, 0, 0.5); transition: transform 0.3s cubic-bezier(0.3, 0.7, 0.3, 1); }
  .kol:hover:not(:disabled) .top { box-shadow: 0 0 20px rgba(255, 90, 90, 0.8); }
  .kol.cekildi .top { transform: translateY(118px); }
  .kol.cekildi .cubuk { transform: scaleY(0.22); }
  .kol:disabled { cursor: default; }

  .cevir { border: 0; border-radius: 18px; padding: 0 38px; height: 58px; font-family: var(--f-display); font-size: 20px; font-weight: 800; letter-spacing: 0.08em; color: #3a1207; background: linear-gradient(180deg, #ffe9a8, #e3b64f 55%, #b8842a); box-shadow: 0 6px 0 #7d5516, 0 14px 26px rgba(0, 0, 0, 0.5); transition: transform 0.08s, box-shadow 0.08s; }
  .cevir:hover:not(:disabled) { filter: brightness(1.07); }
  .cevir:active:not(:disabled) { transform: translateY(5px); box-shadow: 0 1px 0 #7d5516, 0 6px 14px rgba(0, 0, 0, 0.5); }
  .cevir:disabled { opacity: 0.55; cursor: default; }
  @media (max-width: 980px) {
    .salon-slot { grid-template-columns: 1fr 1fr; }
    .makine { grid-column: 1 / -1; grid-row: 1; justify-self: center; }
  }
</style>
