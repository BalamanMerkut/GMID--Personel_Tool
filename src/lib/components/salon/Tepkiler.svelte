<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" module>
  // Anahtarlar sunucudakiyle aynı (cagir.rs, TEPKILER).
  const YUZLER: [string, string][] = [["gul", "😂"], ["alkis", "👏"], ["ates", "🔥"], ["sok", "😱"], ["agla", "😭"], ["hava", "😎"]];
  const SOZLER: [string, string][] = [["sans", "Şansa bak!"], ["hadi", "Hadi, sıra sende"], ["eyvah", "Eyvah!"], ["tebrik", "Tebrikler!"], ["iyioyun", "İyi oyundu"], ["bidaha", "Bir el daha?"]];
  const HEPSI = new Map([...YUZLER, ...SOZLER]);
</script>

<script lang="ts">
  // Masada hızlı tepki: düğmeden seçilen yüz ya da söz, gönderenin resminin üstünde herkeste birkaç saniye görünür.
  // Masada başka insan yoksa düğme çıkmaz.
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import type { MasaOyunu } from "../../masalar.svelte";
  import { ses } from "../../oyunSes";
  import { istek, sosyal, wsEk } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  let { oyun, id, oturan }: { oyun: MasaOyunu; id: number; oturan: (string | null | undefined)[] } = $props();

  type Ucan = { no: number; yazi: string; yuz: boolean; x: number; y: number; alta: boolean };
  let acik = $state(false);
  let bekle = $state(false);
  let ucan = $state<Ucan[]>([]);
  let kok: HTMLElement | undefined = $state();
  let no = 0;
  const kalabalik = $derived(oturan.filter(Boolean).length > 1);

  async function gonder(tepki: string) {
    acik = false;
    if (bekle) return;
    bekle = true;
    // Sunucu da iki saniyede bir kabul eder.
    setTimeout(() => (bekle = false), 2000);
    try {
      await istek("POST", "/api/salon/tepki", { oyun, id, tepki });
    } catch (e) {
      notify(String((e as Error).message ?? e), "users");
    }
  }

  /** Kişinin sahnedeki en büyük resmi (Emlak'ta yandaki oyuncu kartı). */
  function resmi(kisi: string): DOMRect | null {
    let en: DOMRect | null = null;
    for (const e of document.querySelectorAll<HTMLElement>(".sahne-tam [data-kisi]")) {
      if (e.dataset.kisi !== kisi || e.closest('[role="dialog"]')) continue;
      const r = e.getBoundingClientRect();
      if (!r.width || r.bottom <= 0 || r.top >= innerHeight) continue;
      if (e.closest(".o-yuz")) return r;
      if (!en || r.width >= en.width) en = r;
    }
    return en;
  }

  function goster(kisi: string, tepki: string) {
    const yazi = HEPSI.get(tepki);
    const r = resmi(kisi);
    if (!yazi || !r) return;
    const yuz = yazi.length <= 2;
    const n = ++no;
    const yari = yuz ? 30 : 80;
    // Resim ekranın üstüne yakınsa balon altına açılır.
    const alta = r.top < 90;
    const x = Math.max(yari, Math.min(innerWidth - yari, r.left + r.width / 2));
    let y = alta ? r.bottom + 6 : r.top - 6;
    // Yan yana oturanların (ya da art arda gelenlerin) balonları üst üste binmesin.
    while (ucan.some((u) => Math.abs(u.x - x) < yari + (u.yuz ? 30 : 80) && Math.abs(u.y - y) < 50)) y += alta ? 52 : -52;
    ucan = [...ucan, { no: n, yazi, yuz, alta, x, y }];
    setTimeout(() => (ucan = ucan.filter((u) => u.no !== n)), 3200);
    if (kisi !== sosyal.ben?.id) ses("tik");
  }

  onMount(() => {
    const dinle = (v: Record<string, unknown>) => {
      if (v.tip === "tepki" && v.oyun === oyun && v.masa === id) goster(String(v.kisi), String(v.tepki));
    };
    wsEk.add(dinle);
    return () => wsEk.delete(dinle);
  });

  /** Balonlar oyun sahnesinin üstünde, kendi katmanında uçar. */
  function disari(node: HTMLElement) {
    (document.getElementById("app") ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }
  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || !acik) return;
    e.preventDefault();
    acik = false;
  }
</script>

<svelte:window onkeydowncapture={tus} onpointerdown={(e) => acik && !kok?.contains(e.target as Node) && (acik = false)} />

{#if kalabalik}
  <span class="kok" bind:this={kok}>
    <button class="btn ghost sm" aria-expanded={acik} disabled={bekle} onclick={() => (acik = !acik)}>😂 Tepki</button>
    {#if acik}
      <div class="pan" role="dialog" aria-label="Tepki gönder" transition:fly={{ y: -6, duration: 140 }}>
        <div class="yuzler">{#each YUZLER as [k, y] (k)}<button onclick={() => gonder(k)} aria-label={k}>{y}</button>{/each}</div>
        <div class="sozler">{#each SOZLER as [k, y] (k)}<button onclick={() => gonder(k)}>{y}</button>{/each}</div>
      </div>
    {/if}
  </span>
{/if}

<div class="katman" use:disari aria-live="polite">
  {#each ucan as u (u.no)}
    <span class="ucan" class:yuz={u.yuz} class:alta={u.alta} style:left="{u.x}px" style:top="{u.y}px"><b>{u.yazi}</b></span>
  {/each}
</div>

<style>
  .kok { position: relative; }
  .pan { position: absolute; top: calc(100% + 8px); right: 0; z-index: 20; width: 306px; padding: 10px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.4); background: linear-gradient(180deg, #221e18, #141312); box-shadow: 0 20px 48px rgba(0, 0, 0, 0.6); }
  .yuzler { display: grid; grid-template-columns: repeat(6, 1fr); gap: 4px; }
  .yuzler button { height: 44px; padding: 0; border: 0; border-radius: 12px; font-size: 26px; line-height: 1; background: transparent; transition: transform 0.13s, background 0.13s; }
  .yuzler button:hover { background: rgba(227, 194, 112, 0.16); transform: scale(1.16); }
  .sozler { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin-top: 8px; }
  .sozler button { padding: 8px 6px; border-radius: 10px; font-size: 13px; font-weight: 600; color: #f6f1e4; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.05); }
  .sozler button:hover { border-color: var(--gold); background: rgba(227, 194, 112, 0.14); }
  .katman { position: fixed; inset: 0; z-index: 67; overflow: hidden; pointer-events: none; }
  .ucan { position: absolute; transform: translate(-50%, -100%); animation: git 3.2s ease-out both; }
  .ucan.alta { transform: translate(-50%, 0); }
  .ucan b { position: relative; display: block; padding: 8px 15px; border-radius: 16px; white-space: nowrap; font: 800 15px var(--f-display); color: #1b1608; background: linear-gradient(180deg, #fff6dc, #f0d88f); box-shadow: 0 8px 22px rgba(0, 0, 0, 0.55); animation: zipla 0.42s cubic-bezier(0.2, 1.7, 0.4, 1) both; }
  .ucan:not(.yuz) b::after { content: ""; position: absolute; left: 50%; bottom: -5px; width: 12px; height: 12px; margin-left: -6px; border-radius: 2px; background: #f0d88f; transform: rotate(45deg); }
  .ucan.alta:not(.yuz) b::after { bottom: auto; top: -5px; background: #fff6dc; }
  .ucan.yuz b { padding: 0; font-size: 46px; line-height: 1; color: inherit; background: none; box-shadow: none; filter: drop-shadow(0 5px 10px rgba(0, 0, 0, 0.6)); }
  @keyframes zipla { from { transform: scale(0.2); } }
  @keyframes git { 0% { opacity: 0; } 6%, 82% { opacity: 1; } 100% { opacity: 0; } }
</style>
