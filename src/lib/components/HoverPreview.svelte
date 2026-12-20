<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  /** YouTube gibi sessiz üzerine-gelme önizlemesi: kapak, video oynamaya başlayana dek kalır;
   *  sonra video yumuşakça belirir, altında ince ilerleme çizgisi akar. */
  let { src, start = 0 }: { src: string; start?: number } = $props();
  let v: HTMLVideoElement | undefined = $state();
  let ready = $state(false);
  let pct = $state(0);

  function meta() {
    if (!v) return;
    const d = v.duration;
    // Uzun videolarda girişi atla (en çok 30 sn); kısa kliplerde baştan.
    const s = start > 0 ? start : d > 60 ? Math.min(30, d * 0.1) : 0;
    if (s > 0 && s < d) v.currentTime = s;
  }
  function tick() {
    if (v && v.duration) pct = (v.currentTime / v.duration) * 100;
  }
</script>

<!-- svelte-ignore a11y_media_has_caption -->
<video bind:this={v} class="hp" class:ready {src} muted autoplay loop playsinline preload="auto" onloadedmetadata={meta} onplaying={() => (ready = true)} ontimeupdate={tick}></video>
{#if ready}<span class="bar"><i style:width="{pct}%"></i></span>{/if}

<style>
  .hp { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; display: block; opacity: 0; transition: opacity 0.25s; pointer-events: none; }
  .hp.ready { opacity: 1; }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: rgba(255, 255, 255, 0.18); pointer-events: none; }
  .bar i { display: block; height: 100%; background: var(--gold, #e8c46a); transition: width 0.25s linear; }
</style>
