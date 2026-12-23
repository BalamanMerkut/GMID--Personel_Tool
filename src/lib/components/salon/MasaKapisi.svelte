<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" generics="T extends object">
  // Oturmadan bakılan masanın düğmeleri: "Masaya otur", (boş masada) masa ayarları ve öteki masalar.
  // `kart`: masanın ortasında dikey kart; değilse tek satırlık şerit.
  import type { Snippet } from "svelte";
  import Icon from "../../Icon.svelte";
  import type { OdaOyunu } from "../../salon-oda";
  import { oturulur, type OdaMasasi } from "../../salon-masa.svelte";
  import BaskaMasa from "./BaskaMasa.svelte";

  let { m, git, kart = false, aciklama = "", ayarlar }: { m: OdaMasasi<T>; git: (oyun: OdaOyunu) => void; kart?: boolean; aciklama?: string; ayarlar?: Snippet } = $props();

  const oturabilir = $derived(m.onizleme || !m.bakilan || oturulur(m.oyun, m.bakilan));
  const baskaMasa = $derived(m.odalar.filter((o) => o.id !== m.odaId).length);
</script>

{#if m.baska}
  <BaskaMasa baska={m.baska} {git} kalkti={() => m.liste()} />
{:else}
  <div class="kapi" class:kart>
    <span class="yazi">
      <b>{m.onizleme ? "Masa boş" : `${m.bakilan?.sahip ?? "Arkadaş"} masası`}</b>
      <span class="sub">{!m.onizleme && !oturabilir ? "Oyun sürüyor ya da masa dolu; şimdilik izliyorsun" : m.onizleme ? aciklama || "Oturunca masa açılır, arkadaşların listede görür" : "İzliyorsun; istediğin an oturabilirsin"}</span>
    </span>
    {#if m.onizleme && ayarlar}<div class="ayar">{@render ayarlar()}</div>{/if}
    <div class="dugmeler">
      {#if oturabilir}<button class="btn otur" disabled={m.mesgul} onclick={() => m.otur()}><Icon name="users" size={16} />Masaya otur</button>{/if}
      {#if !m.onizleme}<button class="btn ghost sm" onclick={() => m.bosMasa()}><Icon name="plus" size={14} />Boş masa</button>{/if}
      {#if baskaMasa}<button class="btn ghost sm masalar" onclick={() => (m.lobide = true)}><Icon name="grid" size={14} />Masalar<i>{baskaMasa}</i></button>{/if}
    </div>
  </div>
{/if}

<style>
  .kapi { display: flex; align-items: center; justify-content: center; flex-wrap: wrap; gap: 10px 18px; width: fit-content; max-width: 100%; padding: 9px 12px 9px 18px; border-radius: 18px; border: 1px solid rgba(227, 194, 112, 0.5); background: rgba(12, 10, 9, 0.74); box-shadow: 0 10px 26px rgba(0, 0, 0, 0.4); }
  .yazi { display: flex; flex-direction: column; gap: 1px; text-align: left; }
  .yazi b { font-family: var(--f-display); color: var(--gold-glow); }
  .sub { font-size: 12.5px; color: rgba(255, 255, 255, 0.72); }
  .dugmeler { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; justify-content: center; }
  .otur { position: relative; }
  .otur::after { content: ""; position: absolute; inset: -5px; border-radius: 14px; border: 2px solid var(--gold); pointer-events: none; animation: davet 2.2s ease-in-out infinite; }
  .masalar i { display: grid; place-items: center; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; font-style: normal; font-size: 12px; font-weight: 800; color: #1b1608; background: var(--gold); }
  .ayar { display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .kapi.kart { flex-direction: column; padding: 18px 22px; gap: 12px; border-radius: 22px; }
  .kart .yazi { align-items: center; text-align: center; }
  .kart .yazi b { font-size: 20px; }
  .kart .otur { padding: 12px 26px; font-size: 16px; }
  @keyframes davet { 0%, 100% { opacity: 0; } 45% { opacity: 0.85; } }
  @media (prefers-reduced-motion: reduce) { .otur::after { animation: none; } }
</style>
