<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // GMID Wrapped: seçilen ayın ya da yılın özeti, paylaşılabilir bir görsel (1080×1350) olarak çizilir.
  import { onMount } from "svelte";
  import { api } from "../api";
  import YilHikayesi from "../components/YilHikayesi.svelte";
  import Icon from "../Icon.svelte";
  import { AYLAR, H, hikayeYili, ozetCiz, ozetKaydet, ozetKopyala, W } from "../ozetKart";
  import { notify } from "../toast.svelte";
  import type { Wrapped } from "../types";

  const MONTHS = AYLAR;

  type Period = { kind: "month" | "year"; year: number; month: number };
  const today = new Date();
  // Yıl sonunda yılın özetiyle açılır, diğer günlerde bu ayla.
  const yil = hikayeYili(today);
  let period = $state<Period>(yil ? { kind: "year", year: yil, month: 0 } : { kind: "month", year: today.getFullYear(), month: today.getMonth() });
  let hikaye = $state(false);
  let data = $state<Wrapped | null>(null);
  let canvas = $state<HTMLCanvasElement | null>(null);
  let busy = $state(false);

  const range = (p: Period): [number, number] =>
    p.kind === "year"
      ? [new Date(p.year, 0, 1).getTime(), new Date(p.year + 1, 0, 1).getTime()]
      : [new Date(p.year, p.month, 1).getTime(), new Date(p.year, p.month + 1, 1).getTime()];
  const label = (p: Period) => (p.kind === "year" ? `${p.year}` : `${MONTHS[p.month]} ${p.year}`);

  function quick(kind: "this" | "last" | "year" | "lastYear") {
    const y = today.getFullYear();
    const m = today.getMonth();
    period =
      kind === "this" ? { kind: "month", year: y, month: m }
      : kind === "last" ? { kind: "month", year: m === 0 ? y - 1 : y, month: (m + 11) % 12 }
      : kind === "year" ? { kind: "year", year: y, month: 0 }
      : { kind: "year", year: y - 1, month: 0 };
  }
  const isQuick = (k: "this" | "last" | "year" | "lastYear") => {
    const y = today.getFullYear();
    const m = today.getMonth();
    const p = period;
    return k === "this" ? p.kind === "month" && p.year === y && p.month === m
      : k === "last" ? p.kind === "month" && p.month === (m + 11) % 12 && p.year === (m === 0 ? y - 1 : y)
      : k === "year" ? p.kind === "year" && p.year === y
      : p.kind === "year" && p.year === y - 1;
  };

  $effect(() => {
    const [from, to] = range(period);
    void api.wrapped.get(from, to).then((w) => (data = w)).catch((e) => notify(String(e), "info"));
  });

  $effect(() => {
    if (canvas && data) void ozetCiz(canvas, data, label(period));
  });

  onMount(() => {
    // Yazı tipleri yüklenmeden çizilirse sistem yazı tipine düşer.
    void document.fonts?.ready.then(() => canvas && data && ozetCiz(canvas, data, label(period)));
  });

  async function save() {
    if (!canvas) return;
    busy = true;
    await ozetKaydet(canvas, label(period));
    busy = false;
  }

  const years = $derived(Array.from({ length: 4 }, (_, i) => today.getFullYear() - i));
</script>

{#if hikaye && data}<YilHikayesi veri={data} baslik={label(period)} yillik={period.kind === "year"} kapat={() => (hikaye = false)} />{/if}

<div class="wr">
  <section class="afis" class:bos={!data?.totalSeconds}>
    <div class="isik" aria-hidden="true"></div>
    <div class="atx">
      <h2>{label(period)}: Malikâne'de {period.kind === "year" ? "bir yıl" : "bir ay"}</h2>
      <p>{data && !data.totalSeconds ? "Bu dönemde kayıtlı oyun yok; başka bir dönem seç." : "Oyunların, filmlerin ve kliplerin; oda oda gez."}</p>
    </div>
    <button class="btn" disabled={!data?.totalSeconds} onclick={() => (hikaye = true)}><Icon name="play" size={16} />Hikâyeyi aç</button>
  </section>

  <section class="panel bar">
    <div class="seg">
      <button aria-pressed={isQuick("this")} onclick={() => quick("this")}>Bu ay</button>
      <button aria-pressed={isQuick("last")} onclick={() => quick("last")}>Geçen ay</button>
      <button aria-pressed={isQuick("year")} onclick={() => quick("year")}>Bu yıl</button>
      <button aria-pressed={isQuick("lastYear")} onclick={() => quick("lastYear")}>Geçen yıl</button>
    </div>
    <div class="pick">
      <select value={period.kind === "year" ? "year" : String(period.month)} onchange={(e) => {
        const v = e.currentTarget.value;
        period = v === "year" ? { ...period, kind: "year" } : { ...period, kind: "month", month: Number(v) };
      }} aria-label="Ay">
        <option value="year">Tüm yıl</option>
        {#each MONTHS as m, i (m)}<option value={String(i)}>{m}</option>{/each}
      </select>
      <select value={period.year} onchange={(e) => (period = { ...period, year: Number(e.currentTarget.value) })} aria-label="Yıl">
        {#each years as y (y)}<option value={y}>{y}</option>{/each}
      </select>
    </div>
    <div class="acts">
      <button class="btn ghost sm" onclick={() => canvas && ozetKopyala(canvas)} disabled={!data}><Icon name="copy" size={14} />Panoya kopyala</button>
      <button class="btn sm" onclick={save} disabled={!data || busy}><Icon name="download" size={14} />PNG olarak kaydet</button>
    </div>
  </section>

  <div class="stage">
    <canvas bind:this={canvas} width={W} height={H} aria-label="GMID Wrapped {label(period)}"></canvas>
  </div>
</div>

<style>
  .wr { display: flex; flex-direction: column; gap: 16px; max-width: 1100px; margin: 0 auto; }
  .afis { position: relative; overflow: hidden; display: flex; align-items: center; justify-content: space-between; gap: 20px; flex-wrap: wrap; padding: 26px 28px; border-radius: 18px; border: 1px solid rgba(227, 194, 112, 0.45); background: linear-gradient(100deg, #241c12, #15161a 70%); }
  .isik { position: absolute; right: 60px; top: -90px; width: 320px; height: 320px; border-radius: 50%; background: radial-gradient(circle, rgba(255, 190, 90, 0.28), transparent 65%); pointer-events: none; }
  .afis.bos .isik { display: none; }
  .atx { position: relative; flex: 1 1 320px; }
  .afis h2 { margin: 0 0 4px; font-family: var(--f-display); font-size: 24px; }
  .afis p { margin: 0; color: var(--muted); }
  .afis .btn { position: relative; }
  .bar { flex-direction: row; align-items: center; gap: 12px; flex-wrap: wrap; display: flex; }
  .seg { display: flex; gap: 6px; flex-wrap: wrap; }
  .seg button { padding: 7px 12px; border-radius: 10px; border: 1px solid var(--line-2); background: var(--coal-2); color: var(--text); font-weight: 600; }
  .seg button[aria-pressed="true"] { border-color: var(--gold); color: var(--gold-glow); background: rgba(227, 194, 112, 0.12); }
  .pick { display: flex; gap: 6px; }
  select { background: var(--coal-2); border: 1px solid var(--line); border-radius: 10px; padding: 7px 10px; color: var(--text); }
  .acts { display: flex; gap: 8px; margin-left: auto; }
  .stage { display: grid; place-items: center; }
  canvas { width: min(100%, calc((100vh - 230px) * 0.8)); height: auto; aspect-ratio: 1080 / 1350; border-radius: 18px; box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5); background: #101215; }
</style>
