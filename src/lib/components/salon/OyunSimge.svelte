<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Oyunların küçük amblemi (lobi masasının ortası ve oyun seçici): poker maça, rulet çarkı, okey taşı, emlak evi.
  let { ad, boy = 26 }: { ad: string; boy?: number } = $props();
  const kesit = Array.from({ length: 12 }, (_, i) => i);
</script>

{#if ad === "rulet"}
  <svg width={boy} height={boy} viewBox="-12 -12 24 24" aria-hidden="true">
    <circle r="11.5" fill="#3d2510" stroke="#e3c270" stroke-width="1" />
    {#each kesit as i (i)}
      <path d="M0 0 L{(10 * Math.cos(((i * 30 - 90) * Math.PI) / 180)).toFixed(2)} {(10 * Math.sin(((i * 30 - 90) * Math.PI) / 180)).toFixed(2)} A10 10 0 0 1 {(10 * Math.cos((((i + 1) * 30 - 90) * Math.PI) / 180)).toFixed(2)} {(10 * Math.sin((((i + 1) * 30 - 90) * Math.PI) / 180)).toFixed(2)}Z" fill={i === 0 ? "#12814a" : i % 2 ? "#b3202b" : "#17181b"} />
    {/each}
    <circle r="5.5" fill="#6b4422" stroke="#e3c270" stroke-width="0.8" />
    <circle r="1.8" fill="#e3c270" />
    <circle cy="-7.6" r="1.4" fill="#fff" />
  </svg>
{:else if ad === "okey"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <rect x="5" y="2" width="14" height="20" rx="2.5" fill="#f4ecd6" stroke="#b9a77a" stroke-width="0.8" />
    <text x="12" y="13.5" text-anchor="middle" font-size="10" font-weight="800" fill="#c0392b" font-family="Montserrat, sans-serif">7</text>
    <circle cx="12" cy="18" r="1.6" fill="#c0392b" />
  </svg>
{:else if ad === "okey101"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <rect x="1.500" y="4.500" width="11" height="16" rx="2" fill="#e6d9b6" stroke="#b9a77a" stroke-width="0.800" transform="rotate(-10 7 12)" /><rect x="11.500" y="4.500" width="11" height="16" rx="2" fill="#e6d9b6" stroke="#b9a77a" stroke-width="0.800" transform="rotate(10 17 12)" />
    <rect x="5" y="2.500" width="14" height="19" rx="2.400" fill="#fbf4e1" stroke="#b9a77a" stroke-width="0.800" />
    <text x="12" y="13" text-anchor="middle" font-size="7.500" font-weight="800" fill="#1d5bc4" font-family="Montserrat, sans-serif">101</text><circle cx="12" cy="17.500" r="1.500" fill="#1d5bc4" />
  </svg>
{:else if ad === "kazik"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <rect x="3" y="4" width="12" height="17" rx="2" fill="#e6d9b6" stroke="#b9a77a" stroke-width="0.8" transform="rotate(-9 9 12)" />
    <rect x="7.500" y="3" width="12.500" height="17.500" rx="2" fill="#fbf4e1" stroke="#b9a77a" stroke-width="0.8" transform="rotate(6 14 12)" />
    <text x="13.600" y="13.800" text-anchor="middle" font-size="10" font-weight="800" fill="#c0392b" font-family="Montserrat, sans-serif">3</text>
    <path d="M15.500 13.500h7l-1.600 3.200v6h-3.800v-6Z" fill="#e3c270" stroke="#5a3b1e" stroke-width="0.8" stroke-linejoin="round" transform="rotate(24 19 18)" />
  </svg>
{:else if ad === "tavla"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <rect x="1.5" y="3" width="21" height="18" rx="2.5" fill="#2e1b0e" stroke="#c98f4e" stroke-width="1.8" />
    <path d="M4 4.5h4L6 13ZM12 4.5h4L14 13Z" fill="#ecd6a3" /><path d="M8 4.5h4L10 13ZM16 4.5h4L18 13Z" fill="#b5444b" />
    <circle cx="8.5" cy="16.5" r="3" fill="#f3e6c6" stroke="#a07a3a" stroke-width="0.7" /><circle cx="15.5" cy="16.5" r="3" fill="#17130f" stroke="#d9b65e" stroke-width="0.7" />
  </svg>
{:else if ad === "satranc"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <rect x="1.500" y="1.500" width="21" height="21" rx="3" fill="#7a4a29" stroke="#e3c270" stroke-width="1.200" /><path d="M2 2h10v10H2ZM12 12h10v10H12Z" fill="#ecd9ae" />
    <path d="M6.500 19.500h11v-2l-1.700-1.500-.8-6 2-1.500V4.500h-2.300v1.700h-1.500V4.500h-2.400v1.700H9.300V4.500H7v4l2 1.500-.8 6-1.700 1.500Z" fill="#221915" stroke="#e3c270" stroke-width="0.900" stroke-linejoin="round" /><path d="M10.900 15v-2.200a1.100 1.100 0 0 1 2.200 0V15Z" fill="#ffcf6b" />
  </svg>
{:else if ad === "dama"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <ellipse cx="12" cy="17" rx="10" ry="5.800" fill="#17110e" stroke="#e3c270" stroke-width="0.900" /><ellipse cx="12" cy="13.500" rx="10" ry="5.800" fill="#2c221d" stroke="#e3c270" stroke-width="0.900" />
    <path d="M6.500 14.500 5.500 6l3.700 3L12 4.500 14.800 9l3.700-3-1 8.500Z" fill="#f0cf7c" stroke="#6b4a12" stroke-width="0.900" stroke-linejoin="round" />
  </svg>
{:else if ad === "emlak"}
  <svg width={boy} height={boy} viewBox="0 0 24 24" aria-hidden="true">
    <path d="M3 11 L12 3 L21 11 V21 H3 Z" fill="#e3c270" stroke="#5a3b1e" stroke-width="1" stroke-linejoin="round" />
    <rect x="10" y="14" width="4" height="7" fill="#5a3b1e" />
    <rect x="5.5" y="12.5" width="3" height="3" fill="#5a3b1e" />
    <rect x="15.5" y="12.5" width="3" height="3" fill="#5a3b1e" />
  </svg>
{:else}
  <span style:font-size="{boy}px" style:line-height="1">♠</span>
{/if}
