<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  export type OyunId = "slot" | "yazitura" | "blackjack" | "poker" | "okey" | "okey101" | "bjmasa" | "kazik" | "tavla" | "satranc" | "dama" | "rulet" | "emlak";
  export const OYUN_ADI: Record<OyunId, string> = {
    slot: "Malikâne Slotu",
    yazitura: "Yazı Tura",
    blackjack: "Blackjack",
    poker: "Poker",
    okey: "Okey",
    okey101: "101 Okey",
    bjmasa: "Blackjack Masası",
    kazik: "Dost Kazığı",
    tavla: "Tavla",
    satranc: "Satranç",
    dama: "Dama",
    rulet: "Rulet",
    emlak: "Malikâne Emlak",
  };
</script>

<script lang="ts">
  // Oyunların ana menüsü: her oyun kendi mekânının resmiyle bir kart. Karta basınca oyun tam ekran açılır.
  import AcikMasalar from "./AcikMasalar.svelte";
  import OyunSimge from "./OyunSimge.svelte";
  import Switch from "../Switch.svelte";
  import TahtaBoya from "./TahtaBoya.svelte";
  import TahtaTas from "./TahtaTas.svelte";
  import { ses, SES_AYARI, sesAcik } from "../../oyunSes";
  import { setJson } from "../../settings.svelte";

  let { sec, acik = true }: { sec: (o: OyunId) => void; acik?: boolean } = $props();
  let sesli = $state(sesAcik());
  async function sesDegis(v: boolean) {
    sesli = v;
    await setJson(SES_AYARI, v);
    ses("fis");
  }

  const TEK: [OyunId, string][] = [
    ["slot", "Üç aynı sembole 50 kata kadar"],
    ["yazitura", "Bil, bahsini ikiye katla"],
    ["blackjack", "Krupiyeye karşı 21"],
  ];
  const BIRLIKTE: [OyunId, string][] = [
    ["poker", "Texas Hold'em · 2-6 kişi"],
    ["okey", "4 kişi · bilgisayar eşli"],
    ["okey101", "Katlamalı da olur · 4 kişi"],
    ["tavla", "2 kişi · bilgisayara karşı da olur"],
    ["satranc", "2 kişi · bilgisayara karşı da olur"],
    ["dama", "Türk daması · 2 kişi"],
    ["bjmasa", "Ortak krupiye · 4 kişi"],
    ["kazik", "Kazığı rakibine at · 2-4 kişi"],
    ["rulet", "Ortak çark · 8 kişi"],
    ["emlak", "Mülk oyunu · 2-6 kişi"],
  ];
</script>

{#snippet kart([id, alt]: [OyunId, string])}
  <button class="oyun {id}" onclick={() => sec(id)}>
    <span class="resim" aria-hidden="true">
      {#if id === "slot"}
        <span class="mini-slot"><i>🔥</i><i>👑</i><i>🏰</i></span>
      {:else if id === "yazitura"}
        <span class="paralar"><b class="p2"><svg viewBox="0 0 240 120"><path d="M10 118V62h14V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h12V26l14-16 14 16v36h12V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h14v56Z" /></svg></b><b class="p1">1</b></span>
      {:else if id === "blackjack"}
        <span class="kagit k1"><i>A<br />♠</i><b>♠</b></span><span class="kagit k2 kir"><i>K<br />♥</i><b>♥</b></span>
      {:else if id === "bjmasa"}
        <span class="kagit k0"><i>A<br />♠</i><b>♠</b></span><span class="kagit k1 kir"><i>10<br />♥</i><b>♥</b></span><span class="kagit k2"><i>J<br />♣</i><b>♣</b></span><span class="yirmibir">21</span>
      {:else if id === "kazik"}
        <span class="kagit k0"><i>3<br />♠</i><b>♠</b></span><span class="kagit k1 kir"><i>3<br />♦</i><b>♦</b></span><span class="kagit k2 kir"><i>3<br />♥</i><b>♥</b></span><span class="kazik-puan">+90</span>
      {:else if id === "poker"}
        <span class="kagit k0"><i>10<br />♠</i><b>♠</b></span><span class="kagit k1 kir"><i>J<br />♦</i><b>♦</b></span><span class="kagit k2"><i>Q<br />♣</i><b>♣</b></span>
        <span class="fisler"><i></i><i></i><i></i></span>
      {:else if id === "okey"}
        <span class="taslar">{#each [["5", "#c0392b"], ["6", "#c0392b"], ["7", "#c0392b"], ["★", "#1f7a45"]] as [n, r] (n)}<i style:color={r}>{n}<u style:background={r}></u></i>{/each}</span><span class="istaka"></span>
      {:else if id === "okey101"}
        <span class="taslar">{#each [["1", "#1d5bc4"], ["0", "#c0392b"], ["1", "#d48a06"]] as [n, r], i (i)}<i style:color={r}>{n}<u style:background={r}></u></i>{/each}</span><span class="istaka"></span>
      {:else if id === "tavla"}
        <span class="mini-tavla">{#each Array(6) as _, i (i)}<u></u>{/each}<i class="acik"></i><i></i><i class="acik"></i></span><span class="zarlar">🎲🎲</span>
      {:else if id === "satranc" || id === "dama"}
        <svg class="takim" viewBox="0 0 220 150"><TahtaBoya />
          <g transform="translate(110 118) scale(1 0.42) rotate(45)">{#each Array(16) as _, i (i)}<rect x={(i % 4) * 34 - 68} y={Math.floor(i / 4) * 34 - 68} width="34" height="34" fill={id === "dama" ? "#a87742" : (i + Math.floor(i / 4)) % 2 ? "#7a4a29" : "#ecd9ae"} stroke={id === "dama" ? "#e3c270" : "none"} stroke-opacity="0.6" />{/each}<rect x="-70" y="-70" width="140" height="140" fill="none" stroke="#e3c270" stroke-width="4" /></g>
          {#each id === "satranc" ? [["K", 82, 74, 1.25], ["q", 142, 78, 1.15], ["n", 50, 104, 0.8], ["R", 172, 106, 0.8], ["P", 110, 112, 0.85]] as const : [["m", 72, 84, 0.95], ["M", 150, 84, 0.95], ["D", 110, 104, 1.15]] as const as [h, x, y, b] (h)}<g transform="translate({x} {y}) scale({b})"><TahtaTas harf={h} /></g>{/each}
        </svg>
      {:else if id === "rulet"}
        <span class="cark"><OyunSimge ad="rulet" boy={150} /></span>
      {:else}
        <span class="evler"><OyunSimge ad="emlak" boy={56} /><OyunSimge ad="emlak" boy={92} /><OyunSimge ad="emlak" boy={56} /></span><span class="yol">🎲</span>
      {/if}
    </span>
    <span class="tx"><b>{OYUN_ADI[id]}</b><small>{alt}</small></span>
    <span class="oyna">Oyna</span>
  </button>
{/snippet}

<AcikMasalar {acik} />
<section>
  <div class="ust-satir"><h3 class="baslik">Tek başına</h3><span class="ses-ayar">Oyun sesleri <Switch checked={sesli} label="Oyun sesleri" onchange={sesDegis} /></span></div>
  <div class="kartlar uc">{#each TEK as t (t[0])}{@render kart(t)}{/each}</div>
</section>
<section>
  <h3 class="baslik">Arkadaşlarla</h3>
  <div class="kartlar">{#each BIRLIKTE as t (t[0])}{@render kart(t)}{/each}</div>
</section>

<style>
  section + section { margin-top: 4px; }
  .ust-satir { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .ses-ayar { display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--muted); margin-bottom: 6px; }
  .baslik { margin: 4px 2px 10px; font-family: var(--f-display); font-size: 13px; font-weight: 700; letter-spacing: 0.06em; color: var(--muted); }
  .kartlar { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 14px; }
  .kartlar.uc { grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); }
  .oyun { container-type: inline-size; position: relative; display: flex; flex-direction: column; padding: 0; border-radius: 22px; overflow: hidden; text-align: left; border: 1px solid var(--line-2); background: var(--z); box-shadow: 0 10px 26px rgba(0, 0, 0, 0.35); transition: transform 0.18s, border-color 0.18s, box-shadow 0.18s; }
  .oyun:hover, .oyun:focus-visible { transform: translateY(-5px); border-color: var(--gold); box-shadow: 0 20px 40px rgba(0, 0, 0, 0.5), 0 0 0 1px var(--gold); }
  .resim { position: relative; height: 172px; display: grid; place-items: center; overflow: hidden; }
  .uc .resim { height: 196px; }
  .resim > :global(*) { transition: transform 0.25s cubic-bezier(0.2, 0.8, 0.3, 1); }
  .tx { flex: 1; display: flex; flex-direction: column; gap: 1px; padding: 12px 16px 15px; background: linear-gradient(180deg, transparent, rgba(8, 9, 11, 0.62) 40%); }
  .tx b { font-family: var(--f-display); font-size: 18px; color: #fbf3de; }
  .tx small { font-size: 12.5px; color: rgba(255, 255, 255, 0.72); }
  .oyna { position: absolute; right: 12px; top: 12px; padding: 6px 15px; border-radius: 999px; font-weight: 800; font-size: 13px; color: #1b1608; background: var(--gold); opacity: 0; transform: translateX(8px); transition: opacity 0.16s, transform 0.16s; }
  .oyun:hover .oyna, .oyun:focus-visible .oyna { opacity: 1; transform: none; }

  .slot { --z: radial-gradient(ellipse at 50% 30%, #8d2a3b, #3a1119 75%); }
  .yazitura { --z: radial-gradient(ellipse at 50% 70%, rgba(255, 160, 60, 0.35), transparent 60%), linear-gradient(180deg, #3a2210, #5c3716); }
  .blackjack { --z: radial-gradient(ellipse at 50% 20%, #35905e, #14402a 75%); }
  .poker { --z: radial-gradient(ellipse at 50% 20%, #26694a, #0f2f22 75%); }
  .okey { --z: radial-gradient(ellipse at 50% 20%, #a06c35, #462a11 78%); }
  .bjmasa { --z: radial-gradient(ellipse at 50% 20%, #2c7f7a, #0f3a3c 78%); }
  .yirmibir { position: absolute; bottom: 20%; padding: 2px 14px; border-radius: 999px; font: 800 20px var(--f-display); color: #1b1608; background: var(--gold-glow); box-shadow: 0 6px 14px rgba(0, 0, 0, 0.5); }
  .satranc { --z: radial-gradient(ellipse at 50% 85%, rgba(255, 150, 60, 0.4), transparent 60%), radial-gradient(ellipse at 50% 20%, #3d4a63, #171b27 78%); }
  .dama { --z: radial-gradient(ellipse at 50% 20%, #7d6a35, #2f240f 78%); }
  .takim { width: min(100%, 236px); }
  .oyun:hover .takim { transform: scale(1.07); }
  .kazik { --z: radial-gradient(ellipse at 50% 20%, #a23c52, #3b111b 78%); }
  .kazik-puan { position: absolute; bottom: 18%; padding: 2px 15px; border-radius: 999px; font: 800 21px var(--f-display); color: #fff; background: #b8433c; box-shadow: 0 0 0 2px var(--gold), 0 6px 14px rgba(0, 0, 0, 0.5); }
  .kazik .kagit { transform-origin: 50% 100%; margin-top: -20px; }
  .kazik .k0 { transform: translateX(-34px) rotate(-12deg); }
  .kazik .k2 { transform: translateX(34px) rotate(12deg); }
  .kazik:hover .k0 { transform: translate(-8px, 2px) rotate(-4deg); }
  .kazik:hover .k2 { transform: translate(8px, 2px) rotate(4deg); }
  .kazik:hover .kazik-puan { transform: scale(1.18); }
  .okey101 { --z: radial-gradient(ellipse at 50% 20%, #2f8a5d, #10402a 78%); }
  .tavla { --z: radial-gradient(ellipse at 50% 20%, #8a4a2a, #351809 78%); }
  .rulet { --z: radial-gradient(ellipse at 50% 30%, #6d1f2a, #22080d 78%); }
  .emlak { --z: linear-gradient(180deg, #132a52, #2a4c80 70%, #27492f 71%, #1c3823); }

  .mini-slot { display: flex; gap: 7px; padding: 14px 13px; border-radius: 16px; background: #2a0c13; border: 4px solid #d9b65e; box-shadow: 0 14px 26px rgba(0, 0, 0, 0.5); }
  .mini-slot i { width: 54px; height: 76px; display: grid; place-items: center; border-radius: 8px; font-style: normal; font-size: 34px; background: linear-gradient(180deg, #9d9585, #fffdf6 30% 70%, #9d9585); }
  .oyun:hover .mini-slot { transform: scale(1.07); }
  .paralar { position: relative; width: 180px; height: 130px; }
  .paralar b { position: absolute; width: 108px; height: 108px; border-radius: 50%; display: grid; place-items: center; font-family: var(--f-display); font-size: 48px; color: #4a3608; background: radial-gradient(circle at 35% 28%, #fff2c2, #e7bf5c 45%, #b8892a 80%, #8d651a); box-shadow: inset 0 0 0 5px rgba(120, 84, 20, 0.5), 0 12px 24px rgba(0, 0, 0, 0.5); transition: transform 0.3s; }
  .paralar .p1 { left: 8px; top: 18px; transform: rotate(-12deg); }
  .paralar .p2 { right: 0; top: 0; transform: rotate(14deg); }
  .paralar svg { width: 66px; fill: rgba(74, 54, 8, 0.85); }
  .oyun:hover .p1 { transform: translateY(-8px) rotate(-22deg); }
  .oyun:hover .p2 { transform: translateY(6px) rotate(24deg); }
  .kagit { position: absolute; width: 82px; height: 116px; border-radius: 10px; display: grid; place-items: center; color: #1d1f22; background: linear-gradient(160deg, #fffdf7, #efe9da); box-shadow: 0 10px 20px rgba(0, 0, 0, 0.45); }
  .kagit i { position: absolute; left: 8px; top: 7px; font-style: normal; font-weight: 800; font-size: 15px; line-height: 1.05; text-align: center; }
  .kagit b { font-size: 40px; font-weight: 400; }
  .kir { color: #c0392b; }
  .blackjack .k1 { transform: translateX(-30px) rotate(-9deg); }
  .blackjack .k2 { transform: translateX(30px) rotate(8deg); }
  .blackjack:hover .k1 { transform: translate(-46px, -4px) rotate(-14deg); }
  .blackjack:hover .k2 { transform: translate(46px, -4px) rotate(13deg); }
  .poker .kagit, .bjmasa .kagit { transform-origin: 50% 130%; margin-top: -14px; }
  .poker .k0, .bjmasa .k0 { transform: rotate(-18deg); }
  .poker .k2, .bjmasa .k2 { transform: rotate(18deg); }
  .poker:hover .k0, .bjmasa:hover .k0 { transform: rotate(-25deg); }
  .poker:hover .k2, .bjmasa:hover .k2 { transform: rotate(25deg); }
  .fisler { position: absolute; bottom: 8px; display: flex; }
  .fisler i { width: 42px; height: 42px; margin: 0 -5px; border-radius: 50%; background: radial-gradient(circle, #b8322f 0 54%, transparent 55%), repeating-conic-gradient(#fff 0 12deg, #b8322f 12deg 36deg); box-shadow: 0 5px 10px rgba(0, 0, 0, 0.5); }
  .fisler i:nth-child(2) { background: radial-gradient(circle, #2f5fa8 0 54%, transparent 55%), repeating-conic-gradient(#fff 0 12deg, #2f5fa8 12deg 36deg); transform: translateY(6px); }
  .taslar { display: flex; gap: 5px; margin-top: 4px; z-index: 1; }
  .taslar i { width: 44px; height: 64px; border-radius: 7px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 5px; font-style: normal; font-family: var(--f-display); font-size: 23px; font-weight: 800; line-height: 1; background: linear-gradient(180deg, #fffaf0, #e9dfc4); box-shadow: 0 4px 0 #b9a77a, 0 10px 16px rgba(0, 0, 0, 0.45); }
  .taslar u { width: 9px; height: 9px; border-radius: 50%; }
  .okey:hover .taslar, .okey101:hover .taslar { transform: translateY(-8px); }
  .istaka { position: absolute; left: 6%; right: 6%; bottom: 26px; height: 34px; border-radius: 8px; background: linear-gradient(180deg, #7a4a20, #4a2a10); box-shadow: 0 10px 18px rgba(0, 0, 0, 0.45); }
  .mini-tavla { position: relative; display: flex; width: 168px; height: 112px; margin-top: 4px; border-radius: 9px; border: 7px solid #6b4423; background: #2e1b0e; box-shadow: 0 0 0 1.5px #d9b65e, 0 14px 24px rgba(0, 0, 0, 0.5); }
  .mini-tavla u { flex: 1; clip-path: polygon(0 0, 100% 0, 50% 78%); background: #a33b42; }
  .mini-tavla u:nth-child(odd) { background: #ecd6a3; }
  .mini-tavla i { position: absolute; width: 32px; height: 32px; border-radius: 50%; bottom: 5px; left: 62px; background: radial-gradient(circle at 35% 30%, #6b625c, #0d0b0a 80%); box-shadow: inset 0 0 0 4px #1d1917, inset 0 0 0 5.5px #d9b65e, 0 4px 8px rgba(0, 0, 0, 0.6); transition: transform 0.25s; }
  .mini-tavla i.acik { left: 18px; background: radial-gradient(circle at 35% 30%, #fffdf4, #cdb079 85%); box-shadow: inset 0 0 0 4px #efe0bb, inset 0 0 0 5.5px #a07a3a, 0 4px 8px rgba(0, 0, 0, 0.6); }
  .mini-tavla i:last-child { left: 104px; }
  .tavla:hover .mini-tavla i:last-child { transform: translate(-42px, -34px); }
  .zarlar { position: absolute; right: 12px; bottom: 4px; font-size: 24px; letter-spacing: -2px; }
  .cark { filter: drop-shadow(0 14px 22px rgba(0, 0, 0, 0.55)); }
  .rulet:hover .cark { transform: rotate(150deg); transition-duration: 1.1s; }
  .evler { display: flex; align-items: flex-end; gap: 4px; margin-top: 14px; filter: drop-shadow(0 10px 14px rgba(0, 0, 0, 0.45)); }
  .emlak:hover .evler { transform: translateY(-6px); }
  /* Dar kartta resim küçülür, kenardan kesilmez. */
  @container (max-width: 215px) { .resim > :global(*) { zoom: 0.76; } }
  .yol { position: absolute; right: 16px; bottom: 6px; font-size: 26px; }
</style>
