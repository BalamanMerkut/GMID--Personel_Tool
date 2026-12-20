<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oynat ⇄ duraklat: iki parça şekil değiştirir (üçgenin iki yarısı ⇄ iki çubuk), yumuşak geçişle.
  let { playing, size = 22 }: { playing: boolean; size?: number } = $props();
</script>

<svg class="pi" class:on={playing} width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  <path class="a" />
  <path class="b" />
</svg>

<style>
  .pi { display: block; fill: currentColor; }
  path { transition: d 0.22s cubic-bezier(0.4, 0, 0.2, 1); }
  .a { d: path("M8 5L12.6 7.7L12.6 16.3L8 19Z"); }
  .b { d: path("M12.6 7.7L19 12L19 12L12.6 16.3Z"); }
  .on .a { d: path("M6.5 5L10.5 5L10.5 19L6.5 19Z"); }
  .on .b { d: path("M13.5 5L17.5 5L17.5 19L13.5 19Z"); }
</style>
