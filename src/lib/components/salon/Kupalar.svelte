<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Kupa Dolabı: Altın Salonu başarımları. Ahşap camlı dolapta madalyalar; kilitliyken sönük, hedef dolunca
  // parlar ve ödülü alınır, alınınca altın kalır. Sayım sunucuda.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import type { IconName } from "../../icons";
  import { istek } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  type Basarim = { id: string; ad: string; aciklama: string; hedef: number; odul: number; rozet: boolean; ilerleme: number; alindi: number | null };
  let { altin = $bindable(0), hazir = $bindable(0) }: { altin?: number; hazir?: number } = $props();

  const SIMGE: Record<string, [IconName, string]> = {
    masa: ["users", "#5cc08a"],
    kazik: ["users", "#c9566c"],
    zeka: ["book", "#d9b98a"],
    "ilk-duello": ["dice", "#e06a5a"],
    "yazi-tura": ["coin", "#e3c270"],
    slot: ["sparkle", "#ff9a4a"],
    rulet: ["wheel", "#d8505a"],
    ikramiye: ["star", "#ffd36e"],
    blackjack: ["heart", "#ff8a9a"],
    "yirmi-bir": ["check", "#7fb0ff"],
    depo: ["castle", "#a889e8"],
    hafta: ["bell", "#8cc6ff"],
    kasa: ["coin", "#ffb84a"],
    okey: ["grid", "#4fb6b0"],
    tavla: ["board", "#e8a25c"],
    duello: ["shield", "#ff7a5a"],
    emlak: ["board", "#7fe0b0"],
    ay: ["clock", "#c7a8ff"],
    gorkem: ["castle", "#ffd36e"],
    "slot-usta": ["bolt", "#ff9a4a"],
    zengin: ["trophy", "#ffd36e"],
  };

  let l = $state<Basarim[]>([]);
  let hata = $state("");
  let mesgul = $state("");
  const fmt = (n: number) => n.toLocaleString("tr-TR");
  const bitti = (b: Basarim) => b.ilerleme >= b.hedef;
  const alinan = $derived(l.filter((b) => b.alindi).length);

  function yaz(v: Basarim[]) {
    l = v;
    hazir = v.filter((b) => bitti(b) && !b.alindi).length;
  }

  onMount(async () => {
    try {
      yaz((await istek<{ basarimlar: Basarim[] }>("GET", "/api/salon/basarimlar")).basarimlar);
    } catch (e) {
      hata = String((e as Error).message ?? e);
    }
  });

  async function al(b: Basarim) {
    mesgul = b.id;
    try {
      const v = await istek<{ basarimlar: Basarim[]; altin: number }>("POST", "/api/salon/basarimlar", { id: b.id });
      yaz(v.basarimlar);
      altin = v.altin;
      notify(`${b.ad}: +${fmt(b.odul)} altın${b.rozet ? " ve profiline rozet" : ""}`, "star");
    } catch (e) {
      notify(String((e as Error).message ?? e), "info");
    } finally {
      mesgul = "";
    }
  }
</script>

{#if hata}<p class="err">{hata}</p>{/if}
<section class="dolap" aria-label="Kupa Dolabı">
  <header>
    <span class="plaka"><Icon name="trophy" size={18} /><b>Kupa Dolabı</b></span>
    <span class="tnum">{alinan} / {l.length} kupa</span>
  </header>
  <div class="raflar">
    {#each l as b (b.id)}
      {@const [ikon, renk] = SIMGE[b.id] ?? ["star", "#e3c270"]}
      {@const hz = bitti(b) && !b.alindi}
      <article class="goz" class:hazir={hz} class:alindi={!!b.alindi} style:--r={renk}>
        <div class="madalya" aria-hidden="true">
          <svg viewBox="0 0 80 96">
            <path class="kurdele" d="M22 2h36L48 42H32Z" /><path class="kurdele koyu" d="M34 2h12l-3 40h-6Z" />
            <circle class="dis" cx="40" cy="62" r="30" /><circle class="ic" cx="40" cy="62" r="24" />
          </svg>
          <span class="simge"><Icon name={ikon} size={24} /></span>
        </div>
        <b class="ad">{b.ad}{#if b.rozet}<i title="Alınca profilinde rozet olur">Rozet</i>{/if}</b>
        <span class="sub small ac">{b.aciklama}</span>
        <div class="alt">
          {#if b.alindi}
            <span class="tamam"><Icon name="check" size={14} />{new Date(b.alindi).toLocaleDateString("tr-TR", { day: "numeric", month: "short" })}</span>
          {:else if hz}
            <button class="btn sm" disabled={!!mesgul} onclick={() => al(b)}>+{fmt(b.odul)} al</button>
          {:else}
            <div class="cubuk" role="progressbar" aria-valuemin="0" aria-valuemax={b.hedef} aria-valuenow={b.ilerleme} aria-label={b.ad}><span style:width={`${(b.ilerleme / b.hedef) * 100}%`}></span></div>
            <span class="sayi tnum"><span>{fmt(b.ilerleme)} / {fmt(b.hedef)}</span><span class="od"><Icon name="coin" size={12} />{fmt(b.odul)}</span></span>
          {/if}
        </div>
      </article>
    {/each}
  </div>
</section>

<style>
  .dolap { border-radius: 20px; padding: 14px; background: repeating-linear-gradient(92deg, rgba(0, 0, 0, 0.1) 0 2px, transparent 2px 9px), linear-gradient(180deg, #6b4023, #43260f); border: 2px solid #8d5c33; box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45), inset 0 0 0 1px rgba(227, 194, 112, 0.35); }
  header { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 2px 8px 12px; color: #f3dfb4; font-weight: 700; font-size: 14px; }
  .plaka { display: inline-flex; align-items: center; gap: 8px; padding: 6px 16px; border-radius: 8px; color: #33240a; background: linear-gradient(180deg, #f3dc97, #c39a45); box-shadow: 0 2px 5px rgba(0, 0, 0, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.5); font-family: var(--f-display); font-size: 15px; }
  /* Camın arkası: loş, üstten aydınlatmalı. */
  .raflar { position: relative; display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); border-radius: 12px; overflow: hidden; background: radial-gradient(120% 70% at 50% 0, #3d3226, #17130f 75%); box-shadow: inset 0 6px 24px rgba(0, 0, 0, 0.7); min-height: 200px; }
  .raflar::after { content: ""; position: absolute; inset: 0; pointer-events: none; background: linear-gradient(115deg, transparent 20%, rgba(255, 255, 255, 0.05) 26%, transparent 34%, transparent 60%, rgba(255, 255, 255, 0.035) 66%, transparent 78%); }
  .goz { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 16px 14px 12px; text-align: center; border-bottom: 11px solid #7a4b28; border-image: linear-gradient(180deg, #9a6638, #57341a) 1; box-shadow: inset 0 -14px 14px -10px rgba(0, 0, 0, 0.55); }
  .madalya { position: relative; width: 80px; height: 96px; margin-bottom: 4px; filter: grayscale(1) brightness(0.55); }
  .madalya svg { width: 100%; height: 100%; display: block; }
  .kurdele { fill: var(--r); }
  .koyu { fill: rgba(0, 0, 0, 0.28); }
  .dis { fill: #d9a93f; stroke: #8f6a1e; stroke-width: 1.5; }
  .ic { fill: #f4d57c; stroke: #b98a2c; stroke-width: 1.5; }
  .simge { position: absolute; left: 0; right: 0; top: 50px; display: grid; place-items: center; color: #5a3f0c; }
  .hazir .madalya, .alindi .madalya { filter: drop-shadow(0 6px 8px rgba(0, 0, 0, 0.5)); }
  .hazir { background: radial-gradient(75% 60% at 50% 34%, color-mix(in srgb, var(--r) 34%, transparent), transparent); }
  .hazir .madalya { animation: sallan 2.2s ease-in-out infinite; transform-origin: 50% 0; }
  @keyframes sallan { 0%, 100% { transform: rotate(-5deg); } 50% { transform: rotate(5deg); } }
  .ad { font-size: 14px; line-height: 1.25; }
  .goz:not(.hazir):not(.alindi) .ad { color: #b7ab98; }
  .ad i { display: inline-block; margin-left: 6px; padding: 1px 6px; border-radius: 999px; font-style: normal; font-size: 12px; font-weight: 700; color: var(--gold); border: 1px solid rgba(227, 194, 112, 0.4); vertical-align: 1px; }
  .ac { color: #a2978a; min-height: 34px; }
  .alt { margin-top: auto; width: 100%; min-height: 36px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 5px; }
  .cubuk { width: 100%; height: 6px; border-radius: 6px; background: rgba(255, 255, 255, 0.1); overflow: hidden; }
  .cubuk span { display: block; height: 100%; border-radius: 6px; background: var(--r); }
  .sayi { width: 100%; display: flex; justify-content: space-between; font-size: 12px; color: #a2978a; }
  .od { display: inline-flex; align-items: center; gap: 4px; color: var(--gold); }
  .tamam { display: inline-flex; align-items: center; gap: 5px; font-size: 12.5px; font-weight: 700; color: #7fd6a0; }
  @media (prefers-reduced-motion: reduce) { .hazir .madalya { animation: none; } }
</style>
