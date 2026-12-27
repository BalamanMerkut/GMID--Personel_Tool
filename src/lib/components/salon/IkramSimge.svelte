<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masadaki ikramların çizimi: ince belli çay, fincanda kahve, simit, lokum, limonata, pasta.
  import type { IkramTuru } from "../../ikram.svelte";
  let { tur, boy = 24 }: { tur: IkramTuru; boy?: number } = $props();
</script>

<svg width={boy} height={boy} viewBox="0 0 48 48" aria-hidden="true">
  {#if tur === "cay"}
    <ellipse cx="24" cy="42" rx="17" ry="4" fill="#e9e2d2" /><ellipse cx="24" cy="41" rx="11" ry="2.4" fill="#b8322f" />
    <path d="M14.5 5h19c.4 6-3.700 8.500-3.700 13.500 0 5.500 5.400 8 4.700 15.500-.4 4.500-3.500 6-10.500 6s-10.100-1.500-10.500-6c-.7-7.500 4.700-10 4.700-15.500 0-5-4.100-7.500-3.700-13.500Z" fill="#fff" opacity="0.4" />
    <path d="M16.300 10h15.400c-.9 3.600-3.400 5-3.400 8.800 0 5.700 5.200 8.700 4.700 15-.3 3.200-3.200 4.400-9 4.400s-8.700-1.200-9-4.400c-.5-6.300 4.700-9.300 4.700-15 0-3.800-2.500-5.200-3.400-8.800Z" fill="#b8431b" />
    <path d="M16.300 10h15.400l-.8 2.300H17.100Z" fill="#e57a35" /><path d="M20.600 13c.8 2 1.500 3.500 1.500 6 0 5.500-4.300 8.500-4.200 14" fill="none" stroke="#ffdcb8" stroke-width="1.700" stroke-linecap="round" opacity="0.85" />
  {:else if tur === "kahve"}
    <ellipse cx="23" cy="40" rx="19" ry="4.500" fill="#e9e2d2" /><path d="M35 19h3a6 6 0 0 1 0 12h-4" fill="none" stroke="#f6f1e4" stroke-width="3.400" />
    <path d="M9 15h28c0 14-4 23-14 23S9 29 9 15Z" fill="#f6f1e4" /><path d="M10 21h26l-.6 3H10.600Z" fill="#2f6fae" /><ellipse cx="23" cy="15" rx="14" ry="4" fill="#e0d6bf" /><ellipse cx="23" cy="15.400" rx="11.600" ry="2.900" fill="#4a2a14" /><path d="M16 15c3-1.600 8-1.600 12 0" stroke="#8a5a30" fill="none" stroke-width="1.200" />
  {:else if tur === "simit"}
    <circle cx="24" cy="25" r="14" fill="none" stroke="#8a4a16" stroke-width="10.500" /><circle cx="24" cy="24.200" r="14" fill="none" stroke="#c9782c" stroke-width="8.500" />
    <g fill="#ffe9bd">{#each Array(18) as _, i (i)}<ellipse cx={24 + (12 + (i % 3) * 2.2) * Math.cos(i * 0.349)} cy={24 + (12 + (i % 3) * 2.2) * Math.sin(i * 0.349)} rx="1.500" ry="0.900" transform="rotate({i * 47} {24 + (12 + (i % 3) * 2.2) * Math.cos(i * 0.349)} {24 + (12 + (i % 3) * 2.2) * Math.sin(i * 0.349)})" />{/each}</g>
  {:else if tur === "lokum"}
    <ellipse cx="24" cy="38" rx="20" ry="5" fill="#c9a44a" /><ellipse cx="24" cy="36.800" rx="17" ry="3.800" fill="#e9cf86" />
    <path d="M7 24l8-4 9 3v11l-8 4-9-3Z" fill="#e0587a" /><path d="M7 24l8-4 9 3-8 4Z" fill="#f8b4c5" /><path d="M24 25l8-4 9 3v10l-8 4-9-3Z" fill="#4f9a5a" /><path d="M24 25l8-4 9 3-8 4Z" fill="#b5e0b4" /><path d="M16 14l8-4 8 3v10l-8 4-8-3Z" fill="#e39a2f" /><path d="M16 14l8-4 8 3-8 4Z" fill="#fbdc9a" />
  {:else if tur === "limonata"}
    <path d="M29 4l-5 14" stroke="#e0587a" stroke-width="2.800" stroke-linecap="round" /><path d="M13 12h22l-3 31H16Z" fill="#fff" opacity="0.3" /><path d="M13.700 18h20.600l-2.300 23.500H16Z" fill="#f6d743" /><path d="M13.700 18h20.600l-.2 2H13.900Z" fill="#fff3a8" />
    <rect x="17" y="24" width="7" height="7" rx="1.500" fill="#fff" opacity="0.5" transform="rotate(12 20 27)" /><rect x="24" y="31" width="6.500" height="6.500" rx="1.500" fill="#fff" opacity="0.45" transform="rotate(-14 27 34)" /><circle cx="35" cy="13" r="7" fill="#f2c51d" /><circle cx="35" cy="13" r="5.400" fill="#fff6bf" /><path d="M35 8v10M30.500 10.500l9 5M30.500 15.500l9-5" stroke="#f2c51d" stroke-width="1.100" />
  {:else}
    <ellipse cx="24" cy="41" rx="19" ry="4" fill="#e9e2d2" /><path d="M7 26l26-9 8 7v14H7Z" fill="#7a3f1d" /><path d="M7 30h34v3.500H7Z" fill="#fbeed6" /><path d="M7 26l26-9 8 7v2.500H7Z" fill="#fff6e6" /><path d="M7 26h34v2c-3 2.500-5 0-7.500 1.200S28 31 25 29s-5 1.500-8 .3S11 30 7 28.500Z" fill="#f4a9bd" /><circle cx="28" cy="15" r="4.600" fill="#c62f2f" /><path d="M28 11c1-4 3-5 5-6" stroke="#4f7a35" stroke-width="1.600" fill="none" stroke-linecap="round" /><circle cx="26.600" cy="13.600" r="1.200" fill="#ff9a8a" />
  {/if}
</svg>
