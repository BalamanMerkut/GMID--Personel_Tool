<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Sesli komut dinleyicisi şu an ne duyuyor: dinlediği mikrofon, canlı ses çubuğu ve son sözün sonucu.
  // "Komutu söylüyorum, bir şey olmuyor" denince nedeni burada görünür.
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import type { KomutCanli } from "../types";

  let c = $state<KomutCanli | null>(null);

  $effect(() => {
    let bitti = false;
    let t: ReturnType<typeof setTimeout>;
    const tur = async () => {
      if (!document.hidden) c = await api.voiceCommands.live().catch(() => c);
      if (!bitti) t = setTimeout(tur, 150);
    };
    void tur();
    return () => {
      bitti = true;
      clearTimeout(t);
    };
  });
</script>

{#if c && (c.durum || c.mikrofon)}
  <div class="kutu">
    {#if c.mikrofon}
      <div class="mik">
        <Icon name="mic" size={14} />
        <span class="ad" title={c.mikrofon}>{c.mikrofon}</span>
        <span class="cubuk" class:konusuyor={c.konusuyor} aria-hidden="true"><i style:transform={`scaleX(${c.seviye})`}></i></span>
        <span class="ne">{c.konusuyor ? "Seni duyuyorum" : "Konuşunca dolar"}</span>
      </div>
    {/if}
    {#if c.durum}<p aria-live="polite">{c.durum}</p>{/if}
  </div>
{/if}

<style>
  .kutu { display: flex; flex-direction: column; gap: 6px; padding: 10px 12px; border-radius: 10px; background: rgba(0, 0, 0, 0.18); font-size: 13px; }
  .mik { display: flex; align-items: center; gap: 8px; min-width: 0; color: var(--muted); }
  .ad { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cubuk { flex: 1 1 90px; min-width: 70px; height: 8px; border-radius: 4px; overflow: hidden; background: rgba(255, 255, 255, 0.09); }
  .cubuk i { display: block; height: 100%; border-radius: 4px; background: var(--muted); transform-origin: left; transition: transform 0.12s linear; }
  .cubuk.konusuyor i { background: var(--gold); }
  .ne { flex: none; width: 108px; text-align: right; font-size: 12px; }
  .cubuk.konusuyor + .ne { color: var(--gold); }
  p { margin: 0; overflow-wrap: anywhere; }
</style>
