<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masada ikram: çay, kahve, lokum… ısmarla. Ücret kişi başı, ısmarlayanın kasasından düşer; bardak alanın resminin
  // yanında herkeste durur. Masada tek başına oturan da kendine söyleyebilir.
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import Icon from "../../Icon.svelte";
  import { ikramAdi, IKRAMLAR, masada, type IkramTuru } from "../../ikram.svelte";
  import type { MasaOyunu } from "../../masalar.svelte";
  import { ses } from "../../oyunSes";
  import { istek, sosyal, wsEk } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import Avatar from "../social/Avatar.svelte";
  import IkramSimge from "./IkramSimge.svelte";

  type Oturan = { kullanici?: string | null; ad: string; avatar?: string | null } | null | undefined;
  let { oyun, id, oturan, altin = $bindable(0) }: { oyun: MasaOyunu; id: number; oturan: Oturan[]; altin?: number } = $props();

  let acik = $state(false);
  let mesgul = $state(false);
  /** Eski sunucuda ikram yok: düğme çıkmaz. */
  let var_ = $state(false);
  let secili = $state<string>("herkes");
  let kok: HTMLElement | undefined = $state();
  const ben = $derived(sosyal.ben?.id ?? "");
  const digerleri = $derived(oturan.filter((x) => x?.kullanici && x.kullanici !== ben) as { kullanici: string; ad: string; avatar: string | null }[]);
  const kime = $derived(!digerleri.length || (secili !== "herkes" && secili !== ben && !digerleri.some((x) => x.kullanici === secili)) ? (digerleri.length ? "herkes" : ben) : secili);
  const kisi = $derived(kime === "herkes" ? digerleri.length : 1);

  function koy(kisiler: string[], tur: IkramTuru, kimden: string, kalan: number) {
    const bitis = Date.now() + kalan;
    masada.ikram = { ...masada.ikram, ...Object.fromEntries(kisiler.map((k) => [k, { tur, kimden, bitis }])) };
  }
  async function yukle(oy: string, no: number) {
    try {
      const v = await istek<{ ikramlar: { kisi: string; ikram: IkramTuru; kimden: string; kalan: number }[] }>("GET", `/api/salon/ikram?oyun=${oy}&id=${no}`);
      masada.ikram = {};
      for (const x of v.ikramlar) koy([x.kisi], x.ikram, x.kimden, x.kalan);
      var_ = true;
    } catch {
      var_ = false;
    }
  }
  $effect(() => {
    void yukle(oyun, id);
  });

  async function ismarla(tur: IkramTuru) {
    if (mesgul) return;
    mesgul = true;
    try {
      const v = await istek<{ altin: number }>("POST", "/api/salon/ikram", { oyun, id, ikram: tur, ...(kime === "herkes" ? {} : { kime }) });
      altin = v.altin;
      acik = false;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      mesgul = false;
    }
  }

  onMount(() => {
    const dinle = (v: Record<string, unknown>) => {
      if (v.tip !== "ikram" || v.oyun !== oyun || v.masa !== id) return;
      const kisiler = v.kime as string[];
      koy(kisiler, v.ikram as IkramTuru, String(v.ad), Number(v.kalan));
      ses("bardak");
      if (v.kimden !== ben && kisiler.includes(ben)) notify(`${String(v.ad)} sana ${ikramAdi(String(v.ikram)).toLocaleLowerCase("tr")} ısmarladı`, "heart");
    };
    wsEk.add(dinle);
    const t = setInterval(() => {
      const s = Date.now();
      const l = Object.entries(masada.ikram);
      if (l.some(([, x]) => x.bitis <= s)) masada.ikram = Object.fromEntries(l.filter(([, x]) => x.bitis > s));
    }, 10_000);
    return () => {
      wsEk.delete(dinle);
      clearInterval(t);
      masada.ikram = {};
    };
  });

  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || !acik) return;
    e.preventDefault();
    acik = false;
  }
</script>

<svelte:window onkeydowncapture={tus} onpointerdown={(e) => acik && !kok?.contains(e.target as Node) && (acik = false)} />

{#if var_}
  <span class="kok" bind:this={kok}>
    <button class="btn ghost sm ac" aria-expanded={acik} title="Masadakilere çay, kahve ısmarla" onclick={() => (acik = !acik)}><IkramSimge tur="cay" boy={20} /><span>Çay ısmarla</span></button>
    {#if acik}
      <div class="pan" role="dialog" aria-label="İkram ısmarla" transition:fly={{ y: -6, duration: 140 }}>
        <div class="kime">
          {#if digerleri.length > 1}<button aria-pressed={kime === "herkes"} onclick={() => (secili = "herkes")}><Icon name="users" size={15} />Herkese</button>{/if}
          {#each digerleri as k (k.kullanici)}
            <button aria-pressed={kime === k.kullanici || (kime === "herkes" && digerleri.length === 1)} onclick={() => (secili = k.kullanici)}><Avatar kisi={{ id: k.kullanici, ad: k.ad, avatar: k.avatar ?? null }} boy={20} nokta={false} />{k.ad}</button>
          {/each}
          <button aria-pressed={kime === ben} onclick={() => (secili = ben)}>Kendime</button>
        </div>
        <div class="liste">
          {#each IKRAMLAR as x (x.tur)}
            {@const tutar = x.altin * kisi}
            <button disabled={mesgul || altin < tutar} title={altin < tutar ? "Altının yetmiyor" : `${tutar} altın`} onclick={() => ismarla(x.tur)}>
              <IkramSimge tur={x.tur} boy={46} /><b>{x.ad}</b><small>{tutar.toLocaleString("tr-TR")} altın</small>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </span>
{/if}

<style>
  .kok { position: relative; }
  .ac { padding-block: 5px; }
  @media (max-width: 1240px) { .ac span { display: none; } }
  .pan { position: absolute; top: calc(100% + 8px); right: 0; z-index: 20; width: 340px; padding: 12px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.4); background: linear-gradient(180deg, #221e18, #141312); box-shadow: 0 20px 48px rgba(0, 0, 0, 0.6); }
  .kime { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
  .kime button { display: inline-flex; align-items: center; gap: 6px; max-width: 150px; padding: 5px 11px; border-radius: 999px; font-size: 13px; font-weight: 600; color: #f6f1e4; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.05); overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .kime button[aria-pressed="true"] { color: #1b1608; border-color: var(--gold); background: var(--gold); }
  .liste { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .liste button { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 9px 4px; border-radius: 14px; color: #f6f1e4; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.04); transition: transform 0.13s, border-color 0.13s, background 0.13s; }
  .liste button:hover:not(:disabled) { border-color: var(--gold); background: rgba(227, 194, 112, 0.12); transform: translateY(-2px); }
  .liste button:disabled { opacity: 0.45; }
  .liste b { font-size: 14px; }
  .liste small { font-size: 12px; color: var(--gold-glow); }
</style>
