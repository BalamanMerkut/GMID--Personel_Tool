<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Tavla tahtasındaki tek zar (SVG içinde). Yeni atılınca yuvarlanarak gelir, oynanınca söner.
  let { x, y, n, koyu = false, sonuk = false }: { x: number; y: number; n: number; koyu?: boolean; sonuk?: boolean } = $props();
  const NOKTA: Record<number, [number, number][]> = {
    1: [[0, 0]], 2: [[-1, -1], [1, 1]], 3: [[-1, -1], [0, 0], [1, 1]], 4: [[-1, -1], [1, 1], [-1, 1], [1, -1]],
    5: [[-1, -1], [1, 1], [-1, 1], [1, -1], [0, 0]], 6: [[-1, -1], [1, 1], [-1, 1], [1, -1], [-1, 0], [1, 0]],
  };
</script>

<g transform="translate({x} {y})">
  <g class="zar" class:sonuk class:koyu>
    <rect x="-25" y="-21" width="50" height="50" rx="10" fill="#000" opacity="0.45" />
    <rect class="yuz" x="-25" y="-25" width="50" height="50" rx="10" />
    {#each NOKTA[n] ?? [] as [a, b], i (i)}<circle class="nokta" cx={a * 13.5} cy={b * 13.5} r="4.7" />{/each}
  </g>
</g>

<style>
  .zar { transform-box: fill-box; transform-origin: center; animation: at 0.5s cubic-bezier(0.2, 0.9, 0.3, 1.15) both; transition: opacity 0.2s; }
  @keyframes at { from { transform: translate(120px, -50px) rotate(-300deg) scale(0.6); opacity: 0; } }
  .yuz { fill: #fdf7e6; stroke: #c9ad74; stroke-width: 1.5; }
  .nokta { fill: #2a1c10; }
  .koyu .yuz { fill: #2b2522; stroke: #d9b65e; }
  .koyu .nokta { fill: #f3dc9a; }
  .sonuk { opacity: 0.32; }
</style>
