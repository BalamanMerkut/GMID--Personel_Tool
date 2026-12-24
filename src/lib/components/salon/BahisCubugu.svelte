<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Tek kişilik oyunların alt çubuğu: kasadaki altın, bahis (− / + / hazır fişler / yarısı / hepsi) ve oyunun düğmeleri.
  import type { Snippet } from "svelte";
  import Icon from "../../Icon.svelte";
  import { setJson } from "../../settings.svelte";

  let { bahis = $bindable(100), altin, kilitli = false, children }: { bahis: number; altin: number; kilitli?: boolean; children?: Snippet } = $props();

  const EN_AZ = 10;
  const ust = $derived(Math.min(altin, 100000));
  const gecerli = $derived(Number.isInteger(bahis) && bahis >= EN_AZ && bahis <= ust);
  const yaz = (n: number) => n.toLocaleString("tr-TR");
  /** Bahsin büyüklüğüne göre adım: 90 → 100 → 150 … 1.000 → 1.500. */
  const adim = (n: number) => (n < 100 ? 10 : n < 1000 ? 50 : n < 10000 ? 500 : 5000);
  function ayarla(n: number) {
    bahis = Math.max(EN_AZ, Math.min(Math.max(EN_AZ, ust), Math.round(n)));
    void setJson("salon.bahis", bahis);
  }
</script>

<div class="cubuk">
  <div class="kasa" title="Kasandaki altın (oyun parası)"><Icon name="coin" size={22} /><span><small>ALTIN</small><b class="tnum">{yaz(altin)}</b></span></div>
  <div class="bahis" class:hatali={!gecerli && !kilitli}>
    <small>BAHİS</small>
    <div class="ayar">
      <button disabled={kilitli || bahis <= EN_AZ} aria-label="Bahsi azalt" onclick={() => ayarla(bahis - adim(bahis - 1))}>−</button>
      <input class="tnum" type="number" min={EN_AZ} max="100000" step="10" bind:value={bahis} disabled={kilitli} aria-label="Bahis" onchange={() => ayarla(Number(bahis) || EN_AZ)} />
      <button disabled={kilitli || bahis >= ust} aria-label="Bahsi artır" onclick={() => ayarla(bahis + adim(bahis))}>+</button>
    </div>
  </div>
  <div class="fisler">
    {#each [50, 100, 500, 1000] as f (f)}
      <button class="fis f{f}" class:secili={bahis === f} disabled={kilitli || f > ust} onclick={() => ayarla(f)} title="{yaz(f)} altın">{f >= 1000 ? `${f / 1000}B` : f}</button>
    {/each}
    <span class="hizli">
      <button disabled={kilitli || ust < EN_AZ} onclick={() => ayarla(altin / 2)}>Yarısı</button>
      <button disabled={kilitli || ust < EN_AZ} onclick={() => ayarla(altin)}>Hepsi</button>
    </span>
  </div>
  {#if children}<div class="eylem">{@render children()}</div>{/if}
</div>
{#if !gecerli && !kilitli}<p class="uyari">{altin < EN_AZ ? "Kasanda yeterli altın yok; saatlik ödülünü almayı dene." : `Bahis ${EN_AZ} ile ${yaz(ust)} arasında olmalı.`}</p>{/if}

<style>
  /* Küçük pencerede oyun uzasa da bahis ve oyna düğmesi hep görünür. */
  .cubuk { position: sticky; bottom: 12px; z-index: 3; align-self: center; display: flex; align-items: center; justify-content: center; flex-wrap: wrap; gap: 14px 26px; padding: 14px 22px; border-radius: 24px; border: 1px solid rgba(227, 194, 112, 0.4); background: linear-gradient(180deg, rgb(20, 21, 24), rgb(10, 11, 13)); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5), inset 0 1px 0 rgba(255, 255, 255, 0.06); }
  small { font-size: 12px; font-weight: 800; letter-spacing: 0.16em; color: var(--gold-dim); }
  .kasa { display: flex; align-items: center; gap: 10px; color: var(--gold); min-width: 118px; }
  .kasa span { display: flex; flex-direction: column; line-height: 1.15; }
  .kasa b { font-family: var(--f-display); font-size: 21px; color: var(--gold-glow); }
  .bahis { display: flex; flex-direction: column; gap: 3px; align-items: center; }
  .ayar { display: flex; align-items: center; border: 1px solid var(--line-2); border-radius: 12px; overflow: hidden; background: rgba(0, 0, 0, 0.35); }
  .hatali .ayar { border-color: var(--bad); }
  .ayar button { width: 38px; height: 38px; border: 0; background: rgba(255, 255, 255, 0.05); font-size: 20px; font-weight: 700; color: var(--gold); }
  .ayar button:hover:not(:disabled) { background: rgba(227, 194, 112, 0.18); }
  .ayar button:disabled { opacity: 0.4; cursor: default; }
  .ayar input { width: 84px; height: 38px; border: 0; background: none; text-align: center; font-family: var(--f-display); font-size: 17px; font-weight: 800; appearance: textfield; -moz-appearance: textfield; outline-offset: -2px; }
  .ayar input::-webkit-inner-spin-button { appearance: none; margin: 0; }
  .fisler { display: flex; align-items: center; gap: 8px; }
  .fis { --f: #3d7ab8; width: 46px; height: 46px; border-radius: 50%; border: 0; color: #fff; font-weight: 800; font-size: 13px; text-shadow: 0 1px 2px rgba(0, 0, 0, 0.5); background: radial-gradient(circle, var(--f) 0 56%, transparent 57%), repeating-conic-gradient(#f3ecda 0 14deg, var(--f) 14deg 45deg); box-shadow: 0 4px 10px rgba(0, 0, 0, 0.5); transition: transform 0.12s, box-shadow 0.12s; }
  .f100 { --f: #2f7a50; }
  .f500 { --f: #6b3a9c; }
  .f1000 { --f: #a8322f; }
  .fis:hover:not(:disabled) { transform: translateY(-3px); }
  .fis.secili { box-shadow: 0 0 0 3px var(--gold), 0 6px 14px rgba(0, 0, 0, 0.5); }
  .fis:disabled { opacity: 0.35; cursor: default; }
  .hizli { display: flex; flex-direction: column; gap: 4px; margin-left: 4px; }
  .hizli button { border: 1px solid var(--line-2); background: transparent; border-radius: 8px; padding: 1px 10px; font-size: 12px; font-weight: 600; color: var(--muted); }
  .hizli button:hover:not(:disabled) { color: var(--gold-glow); border-color: var(--gold-dim); }
  .hizli button:disabled { opacity: 0.4; cursor: default; }
  .eylem { display: flex; gap: 10px; flex-wrap: wrap; justify-content: center; }
  .uyari { align-self: center; margin: 0; padding: 4px 14px; border-radius: 999px; background: rgba(0, 0, 0, 0.55); color: #ffb0b0; font-size: 13px; }
</style>
