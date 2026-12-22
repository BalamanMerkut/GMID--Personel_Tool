<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Yazı Tura (tam ekran): şöminenin aydınlattığı ahşap masada iki yüzlü altın para. Solda "Yazı", sağda "Tura".
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import { ses } from "../../oyunSes";
  import BahisCubugu from "./BahisCubugu.svelte";

  let { altin = $bindable(0), bahis = $bindable(100) }: { altin: number; bahis: number } = $props();

  type Atis = { sonuc: string; kazandi: boolean };
  let sonuc = $state<(Atis & { bahis: number }) | null>(null);
  let donuyor = $state(false);
  let secilen = $state<"yazi" | "tura" | null>(null);
  let gecmis = $state<Atis[]>([]);
  const gecerli = $derived(Number.isInteger(bahis) && bahis >= 10 && bahis <= Math.min(altin, 100000));
  const yaz = (n: number) => n.toLocaleString("tr-TR");
  /** Art arda kaç kez bildi. */
  const seri = $derived(gecmis.findIndex((g) => !g.kazandi) === -1 ? gecmis.length : gecmis.findIndex((g) => !g.kazandi));

  async function at(secim: "yazi" | "tura") {
    if (donuyor || !gecerli) return;
    donuyor = true;
    secilen = secim;
    sonuc = null;
    const b = bahis;
    ses("para");
    try {
      const [v] = await Promise.all([
        istek<Atis & { altin: number }>("POST", "/api/salon/yazitura", { bahis: b, secim }),
        new Promise((r) => setTimeout(r, 1000)),
      ]);
      sonuc = { ...v, bahis: b };
      ses("para", 80);
      ses(v.kazandi ? "kazan" : "kaybet", 450);
      gecmis = [v, ...gecmis].slice(0, 14);
      altin = v.altin;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      donuyor = false;
    }
  }
</script>

{#snippet kale()}
  <svg viewBox="0 0 240 120" aria-hidden="true"><path d="M10 118V62h14V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h12V26l14-16 14 16v36h12V50h10v12h12V34h10V22h10v12h10v28h12V50h10v12h14v56Z" /></svg>
{/snippet}

<div class="masa">
  <button class="yan" class:secili={secilen === "yazi"} disabled={donuyor || !gecerli} onclick={() => at("yazi")}>
    <span class="minik"><b>1</b></span><strong>YAZI</strong><small>2× öder</small>
  </button>

  <div class="orta">
    <p class="yazi" class:iyi={sonuc?.kazandi} class:kotu={sonuc && !sonuc.kazandi} aria-live="polite">
      {#if donuyor}Para havada…{:else if sonuc}{sonuc.sonuc === "yazi" ? "Yazı" : "Tura"}! {sonuc.kazandi ? `+${yaz(sonuc.bahis)}` : `−${yaz(sonuc.bahis)}`}{:else}Yazı mı, tura mı?{/if}
    </p>
    <div class="sahne">
      {#key sonuc}
        <div class="para" class:doner={donuyor} class:indi={!!sonuc && !donuyor} class:iyi={sonuc?.kazandi} class:kotu={sonuc && !sonuc.kazandi} style:--son={sonuc?.sonuc === "tura" ? "180deg" : "0deg"}>
          <div class="yuz"><i>★ ★ ★</i><b>1</b><small>ALTIN</small></div>
          <div class="yuz arka">{@render kale()}<small>MALİKÂNE</small></div>
        </div>
      {/key}
      <span class="golge" class:doner={donuyor}></span>
    </div>
    <div class="gecmis" aria-label="Son atışlar">
      {#each gecmis as g, i (gecmis.length - i)}<span class:iyi={g.kazandi} title={g.kazandi ? "Kazandın" : "Kaybettin"}>{g.sonuc === "yazi" ? "Y" : "T"}</span>{:else}<em>Bilirsen bahsin ikiye katlanır.</em>{/each}
      {#if seri > 1}<strong>{seri} kez üst üste bildin!</strong>{/if}
    </div>
  </div>

  <button class="yan" class:secili={secilen === "tura"} disabled={donuyor || !gecerli} onclick={() => at("tura")}>
    <span class="minik">{@render kale()}</span><strong>TURA</strong><small>2× öder</small>
  </button>
</div>
<BahisCubugu bind:bahis {altin} kilitli={donuyor} />

<style>
  .masa { --p: clamp(170px, 32vh, 300px); display: grid; grid-template-columns: minmax(130px, 210px) minmax(300px, 520px) minmax(130px, 210px); justify-content: center; align-items: center; gap: clamp(12px, 3vw, 46px); }
  .yan { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 26px 14px 20px; border-radius: 24px; border: 2px solid rgba(227, 194, 112, 0.45); background: linear-gradient(180deg, rgba(30, 17, 8, 0.86), rgba(16, 9, 4, 0.9)); box-shadow: 0 16px 36px rgba(0, 0, 0, 0.45); transition: transform 0.16s, border-color 0.16s, box-shadow 0.16s; }
  .yan:hover:not(:disabled) { transform: translateY(-6px); border-color: var(--gold-glow); box-shadow: 0 22px 44px rgba(0, 0, 0, 0.5), 0 0 30px rgba(255, 190, 90, 0.25); }
  .yan.secili { border-color: var(--gold); }
  .yan:disabled { cursor: default; opacity: 0.75; }
  .yan strong { font-family: var(--f-display); font-size: 24px; letter-spacing: 0.1em; color: var(--gold-glow); }
  .yan small { color: #cbb48b; }
  .minik { width: 84px; height: 84px; border-radius: 50%; display: grid; place-items: center; color: #4a3608; background: radial-gradient(circle at 35% 28%, #fff2c2, #e7bf5c 45%, #b8892a 80%, #8d651a); box-shadow: inset 0 0 0 4px rgba(120, 84, 20, 0.5), 0 8px 18px rgba(0, 0, 0, 0.45); }
  .minik b { font-family: var(--f-display); font-size: 38px; }
  .minik svg { width: 54px; fill: rgba(74, 54, 8, 0.85); }
  .orta { display: flex; flex-direction: column; align-items: center; gap: 10px; }
  .yazi { margin: 0; font-family: var(--f-display); font-weight: 800; font-size: clamp(22px, 3.4vh, 34px); color: #f7ead0; text-shadow: 0 2px 10px rgba(0, 0, 0, 0.6); }
  .yazi.iyi { color: #9ff0bf; }
  .yazi.kotu { color: #ffb0a6; }
  .sahne { position: relative; width: 100%; height: calc(var(--p) * 1.5); display: grid; place-items: center; perspective: 1100px; }
  .para { position: relative; width: var(--p); height: var(--p); transform-style: preserve-3d; transform: rotateY(var(--son)); }
  .para.doner { animation: havada 1s cubic-bezier(0.4, 0, 0.6, 1); }
  .para.indi { animation: inis 0.7s cubic-bezier(0.2, 0.8, 0.25, 1); }
  @keyframes havada { 0% { transform: translateY(0) rotateX(0) scale(1); } 50% { transform: translateY(-24%) rotateX(1260deg) scale(1.16); } 100% { transform: translateY(0) rotateX(2520deg) scale(1); } }
  @keyframes inis { from { transform: translateY(-14%) rotateY(calc(var(--son) + 720deg)) scale(1.08); } to { transform: rotateY(var(--son)); } }
  .yuz { position: absolute; inset: 0; border-radius: 50%; backface-visibility: hidden; display: flex; flex-direction: column; align-items: center; justify-content: center; color: #4a3608;
    background: radial-gradient(circle at 35% 28%, #fff2c2, #e7bf5c 45%, #b8892a 80%, #8d651a);
    box-shadow: inset 0 0 0 9px rgba(120, 84, 20, 0.5), inset 0 0 0 15px rgba(255, 240, 190, 0.35), inset 0 -14px 34px rgba(90, 60, 10, 0.45), 0 18px 40px rgba(0, 0, 0, 0.5); }
  .yuz b { font-family: var(--f-display); font-size: calc(var(--p) * 0.42); line-height: 1; }
  .yuz small { font-size: calc(var(--p) * 0.075); font-weight: 800; letter-spacing: 0.22em; margin-right: -0.22em; }
  .yuz i { font-style: normal; font-size: calc(var(--p) * 0.06); opacity: 0.6; }
  .yuz.arka { transform: rotateY(180deg); gap: 8px; }
  .yuz svg { width: 62%; fill: rgba(74, 54, 8, 0.85); }
  .para.iyi .yuz { box-shadow: inset 0 0 0 9px rgba(120, 84, 20, 0.5), 0 0 0 5px var(--good), 0 0 60px rgba(92, 192, 138, 0.6); }
  .para.kotu .yuz { box-shadow: inset 0 0 0 9px rgba(120, 84, 20, 0.5), 0 0 0 5px var(--bad), 0 18px 40px rgba(0, 0, 0, 0.5); }
  .golge { position: absolute; bottom: 2%; width: calc(var(--p) * 0.8); height: calc(var(--p) * 0.1); border-radius: 50%; background: radial-gradient(rgba(0, 0, 0, 0.6), transparent 70%); }
  .golge.doner { animation: golge 1s ease-in-out; }
  @keyframes golge { 50% { transform: scale(0.55); opacity: 0.4; } }
  .gecmis { min-height: 28px; display: flex; gap: 6px; flex-wrap: wrap; align-items: center; justify-content: center; }
  .gecmis em { font-style: normal; color: #cbb48b; }
  .gecmis strong { flex-basis: 100%; text-align: center; color: var(--gold-glow); font-size: 13px; }
  .gecmis span { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; font-size: 12px; font-weight: 800; color: #ffb0a6; border: 1px solid rgba(224, 93, 93, 0.6); background: rgba(40, 10, 8, 0.7); }
  .gecmis span.iyi { color: #9ff0bf; border-color: rgba(92, 192, 138, 0.7); background: rgba(8, 36, 20, 0.7); }
  @media (max-width: 760px) { .masa { grid-template-columns: 1fr 1fr; } .orta { grid-column: 1 / -1; grid-row: 1; } }
</style>
