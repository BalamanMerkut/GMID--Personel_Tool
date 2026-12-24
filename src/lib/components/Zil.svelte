<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Üst çubuktaki zil: sen yokken ne olduysa burada. Açılınca hepsi görülmüş sayılır; cevap bekleyenler üstte kalır.
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { toast } from "../toast.svelte";
  import { ago } from "../time";
  import { zilBaslat, zilDugme, zilGorulen, zilGoruldu, zilSatirlari, zilSayisi, zilSil, zilTemizle, type ZilSatiri } from "../zil.svelte";
  import Avatar from "./social/Avatar.svelte";

  let { onnavigate }: { onnavigate: (route: string) => void } = $props();

  let acik = $state(false);
  /** Bu açılışta "yeni" görünecekler: açmadan önceki son bakış. */
  let onceki = $state(0);
  let kok: HTMLElement | undefined = $state();

  const git = (r: string) => onnavigate(r);
  const liste = $derived(zilSatirlari(git));
  const sayi = $derived(acik ? 0 : zilSayisi(liste));
  const bekleyen = $derived(liste.filter((x) => x.bekler));
  const kalan = $derived(liste.filter((x) => !x.bekler));

  onMount(zilBaslat);

  function ac() {
    if (acik) return (acik = false);
    onceki = zilGorulen();
    acik = true;
    // Bildirimin düğmesi artık listede de var; listenin üstünü örtmesin.
    toast.visible = false;
    zilGoruldu();
  }
  function sec(s: ZilSatiri) {
    if (!s.yap) return;
    acik = false;
    s.yap();
  }
  // Açıkken gelenler de görülmüş sayılır.
  $effect(() => {
    if (acik && liste.length) zilGoruldu();
  });
</script>

<svelte:window
  onpointerdown={(e) => acik && !kok?.contains(e.target as Node) && (acik = false)}
  onkeydown={(e) => e.key === "Escape" && acik && (acik = false)}
/>

{#snippet satir(s: ZilSatiri)}
  <li class:yeni={!s.bekler && s.t > onceki}>
    <button class="ic" class:duz={!s.yap} onclick={() => sec(s)}>
      <span class="res">
        {#if s.kisi}<Avatar kisi={s.kisi} boy={38} />
        {:else if s.resim}<img src={api.resim(s.resim)} alt="" loading="lazy" />
        {:else}<Icon name={s.simge} size={18} />{/if}
      </span>
      <span class="yz">
        <b>{s.yazi}</b>
        <small>{[s.alt, s.t ? ago(s.t) : ""].filter(Boolean).join(" · ")}</small>
      </span>
    </button>
    {#if s.dugmeler}
      <div class="dg">{#each s.dugmeler as [ad, f], i (ad)}<button class="btn sm" class:ghost={i > 0} onclick={() => zilDugme(f)}>{ad}</button>{/each}</div>
    {:else if !s.bekler}
      <button class="sil" title="Listeden kaldır" aria-label="Listeden kaldır" onclick={() => zilSil(s.id)}><Icon name="x" size={13} /></button>
    {/if}
  </li>
{/snippet}

<div class="kok" bind:this={kok}>
  <button class="zil" class:acik class:var={sayi > 0} onclick={ac} aria-expanded={acik} aria-label="Kaçırdıkların{sayi ? `: ${sayi} yeni` : ''}" title="Kaçırdıkların">
    {#key sayi > 0}<span class="can"><Icon name="bell" size={18} /></span>{/key}
    {#if sayi}<i class="tnum">{sayi > 99 ? "99+" : sayi}</i>{/if}
  </button>
  {#if acik}
    <div class="pan" role="dialog" aria-label="Kaçırdıkların" transition:fly={{ y: -8, duration: 160 }}>
      <header>
        <h2>Kaçırdıkların</h2>
        {#if kalan.length}<button class="tem" onclick={zilTemizle}>Temizle</button>{/if}
      </header>
      {#if liste.length}
        <div class="kay">
          {#if bekleyen.length}<h3>Seni bekliyor</h3><ul>{#each bekleyen as s (s.id)}{@render satir(s)}{/each}</ul>{/if}
          {#if kalan.length}{#if bekleyen.length}<h3>Son olanlar</h3>{/if}<ul>{#each kalan as s (s.id)}{@render satir(s)}{/each}</ul>{/if}
        </div>
      {:else}
        <div class="bos">
          <!-- Konsoldaki pirinç uşak zili. -->
          <svg viewBox="0 0 120 84" width="120" height="84" aria-hidden="true">
            <defs>
              <linearGradient id="zilp" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fbeab8" /><stop offset=".45" stop-color="#e3c270" /><stop offset="1" stop-color="#8a6a2c" /></linearGradient>
              <radialGradient id="zili"><stop offset="0" stop-color="#e3c270" stop-opacity=".28" /><stop offset="1" stop-color="#e3c270" stop-opacity="0" /></radialGradient>
            </defs>
            <ellipse cx="60" cy="46" rx="58" ry="38" fill="url(#zili)" />
            <ellipse cx="60" cy="74" rx="42" ry="4" fill="#000" opacity=".45" />
            <rect x="24" y="64" width="72" height="8" rx="4" fill="#3a2417" stroke="#8a6a2c" />
            <path d="M31 62a29 29 0 0 1 58 0z" fill="url(#zilp)" />
            <path d="M39 57a22 22 0 0 1 15-18" fill="none" stroke="#fff7dc" stroke-width="3" stroke-linecap="round" opacity=".75" />
            <rect x="57.5" y="26" width="5" height="8" fill="#8a6a2c" /><circle cx="60" cy="24" r="5" fill="url(#zilp)" />
          </svg>
          <b>Zil sustu</b>
          <span>Kaçırdığın bir şey yok.</span>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .kok { position: relative; flex: none; }
  .zil {
    position: relative; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%;
    border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.03); color: var(--muted);
  }
  .zil:hover, .zil.acik { border-color: var(--gold-dim); color: var(--text); }
  .zil.var { color: var(--gold-glow); border-color: rgba(227, 194, 112, 0.45); }
  .can { display: grid; transform-origin: 50% 10%; }
  .var .can { animation: cal 0.9s ease 1; }
  @keyframes cal { 0%, 100% { transform: rotate(0); } 20% { transform: rotate(16deg); } 40% { transform: rotate(-13deg); } 60% { transform: rotate(8deg); } 80% { transform: rotate(-4deg); } }
  @media (prefers-reduced-motion: reduce) { .var .can { animation: none; } }
  .zil i {
    position: absolute; top: -5px; right: -6px; min-width: 18px; height: 18px; padding: 0 4px; border-radius: 999px; display: grid; place-items: center;
    background: #e5484d; color: #fff; font: 700 12px/1 var(--f-body); box-shadow: 0 0 0 2px #141416;
  }
  .pan {
    position: absolute; top: calc(100% + 10px); right: 0; z-index: 60; width: min(400px, calc(100vw - 32px));
    border: 1px solid rgba(227, 194, 112, 0.3); border-radius: 16px; overflow: hidden;
    background: linear-gradient(180deg, #1d1a17, #141416 120px); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.6);
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: 14px 16px 10px; }
  h2 { margin: 0; font: 700 16px var(--f-display); }
  h3 { margin: 6px 16px 4px; font: 600 12px var(--f-body); color: var(--gold-dim); }
  .tem { border: 0; background: none; color: var(--muted); font-size: 13px; padding: 4px 6px; border-radius: 8px; }
  .tem:hover { color: var(--text); background: rgba(255, 255, 255, 0.06); }
  .kay { max-height: min(62vh, 520px); overflow: auto; padding-bottom: 8px; }
  ul { list-style: none; margin: 0; padding: 0 8px; }
  li { position: relative; border-radius: 12px; }
  li:hover { background: rgba(255, 255, 255, 0.045); }
  .ic { display: flex; align-items: center; gap: 12px; width: 100%; padding: 9px 36px 9px 10px; border: 0; background: none; color: inherit; text-align: left; border-radius: 12px; }
  .ic.duz { cursor: default; }
  .res { width: 38px; height: 38px; flex: none; display: grid; place-items: center; color: var(--gold); border-radius: 10px; }
  .res:not(:has(:global(.av))):not(:has(img)) { background: rgba(227, 194, 112, 0.1); }
  .res img { width: 38px; height: 38px; object-fit: cover; border-radius: 10px; }
  .yz { display: grid; gap: 2px; min-width: 0; }
  .yz b { font-size: 13.5px; font-weight: 600; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  small { color: var(--muted); font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  li.yeni::after { pointer-events: none; content: ""; position: absolute; right: 14px; top: 50%; width: 8px; height: 8px; margin-top: -4px; border-radius: 50%; background: var(--gold); }
  li.yeni:hover::after { opacity: 0; }
  .sil { position: absolute; right: 6px; top: 50%; translate: 0 -50%; width: 26px; height: 26px; display: grid; place-items: center; border: 0; border-radius: 8px; background: none; color: var(--muted); opacity: 0; }
  li:hover .sil, .sil:focus-visible { opacity: 1; }
  .sil:hover { color: var(--text); background: rgba(255, 255, 255, 0.08); }
  .dg { display: flex; gap: 8px; padding: 0 10px 10px 60px; }
  .dg .btn { padding: 6px 12px; font-size: 13px; }
  .bos { display: grid; justify-items: center; gap: 4px; padding: 14px 20px 30px; color: var(--muted); }
  .bos b { font: 700 15px var(--f-display); color: var(--text); margin-top: 8px; }
  .bos span { font-size: 13px; }
</style>
