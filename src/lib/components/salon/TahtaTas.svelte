<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Satranç ve dama taşı (80×80'lik <g>, ortası 0,0). Malikânenin takımı: fildişi ve abanoz, altın kakma. Kale malikânenin
  // kulesi (penceresi yanar), fil mum alevi, piyon papyonlu uşak; dama taşı tavla puluyla aynı aileden, damanın üstünde taç var.
  // Boyaları <TahtaBoya /> verir; aynı çizimin içinde bir kez bulunmalı.
  // Harf: P piyon, N at, B fil, R kale, Q vezir, K şah, M taş, D dama; küçük harf abanoz.
  let { harf }: { harf: string } = $props();
  const tur = $derived(harf.toUpperCase());
  const koyu = $derived(harf !== tur);
  const govde = $derived(`url(#tt-${koyu ? "k" : "a"})`);
  const cizgi = $derived(koyu ? "#d9b65e" : "#6d4c22");
  const altin = $derived(koyu ? "#e9c873" : "#c4902f");
</script>

{#snippet ayak()}
  <path d="M-25 33c0-6 5-8 10-10h30c5 2 10 4 10 10Z" />
  <path d="M-27 33h54v4h-54Z" />
{/snippet}

<g class="tas">
  <ellipse cx="1" cy="37" rx="28" ry="5" fill="#000" opacity="0.35" />
  {#if tur === "M" || tur === "D"}
    {#each tur === "D" ? [9, -5] : [3] as y (y)}
      <g transform="translate(0 {y})">
        <ellipse cy="9" rx="31" ry="20" fill={koyu ? "#050404" : "#8f7240"} />
        <ellipse rx="31" ry="20" fill="url(#tt-{koyu ? 'pk' : 'pa'})" stroke={cizgi} stroke-width="1.2" />
        <ellipse rx="23" ry="14" fill="none" stroke={altin} stroke-width="1.8" />
        {#if tur === "M"}<path d="M-12 6V-3h5v3h4v-7h6v7h4v-3h5v9Z" fill={altin} />{/if}
      </g>
    {/each}
    {#if tur === "D"}<path d="M-15 1l-3-15 9 6 9-10 9 10 9-6-3 15Z" fill="#f3d584" stroke="#6b4a12" stroke-width="1.6" stroke-linejoin="round" /><path d="M-14 1h28v4h-28Z" fill="#c99a35" stroke="#6b4a12" stroke-width="1.2" />{/if}
  {:else}
    <g fill={govde} stroke={cizgi} stroke-width="1.8" stroke-linejoin="round">
      {#if tur === "P"}
        {@render ayak()}
        <path d="M-13 23c1-10 7-14 7-22h12c0 8 6 12 7 22Z" />
        <circle cy="-11" r="12.500" />
        <path d="M0 3l-11-6v12ZM0 3l11-6v12Z" fill={altin} stroke={koyu ? "#5e430f" : "#6d4c22"} stroke-width="1.2" /><circle cy="3" r="3" fill={altin} stroke={koyu ? "#5e430f" : "#6d4c22"} stroke-width="1.2" />
      {:else if tur === "R"}
        {@render ayak()}
        <path d="M-14 23l2.500-34h23l2.500 34Z" />
        <path d="M-19-11v-18h8v6h7v-6h8v6h7v-6h8v18l-5 5h-28Z" />
        <path d="M-6 14V2a6 6 0 0 1 12 0v12Z" fill="#ffcf6b" stroke={koyu ? "#7a5412" : "#6d4c22"} stroke-width="1.4" /><path d="M0-4v18M-6 5h12" stroke={koyu ? "#7a5412" : "#6d4c22"} stroke-width="1.4" fill="none" />
        <path d="M-17-12h34" stroke={altin} stroke-width="2.600" />
      {:else if tur === "N"}
        {@render ayak()}
        <path d="M-15 23C-16 9-5 4-3-5C-8-2-12 1-16 3.500C-20 6-25 3-25-2C-25-6-20-11-18-17C-16-24-11-28-6-30L-5-37L2-31C15-30 23-18 22-3C21.500 8 17 14 17 23Z" />
        <path d="M4-24C14-19 17-8 15 5" fill="none" stroke={altin} stroke-width="2.600" stroke-linecap="round" /><path d="M-1-17C6-13 10-6 9 4" fill="none" stroke={altin} stroke-width="1.800" stroke-linecap="round" opacity="0.7" />
        <circle cx="-9.500" cy="-17" r="2.700" fill={koyu ? "#ffd98a" : "#3a2410"} stroke="none" /><circle cx="-20.500" cy="-1.500" r="1.500" fill={cizgi} stroke="none" />
      {:else if tur === "B"}
        {@render ayak()}
        <path d="M-13 23c1-8 7-11 7-17h12c0 6 6 9 7 17Z" />
        <path d="M0-34C3-24 14-20 14-8C14 1 8 5 0 5S-14 1-14-8C-14-15-9-18-8-24C-5-21-4-20-3-18C-2-24-3-29 0-34Z" />
        <path d="M0-14C2-9 6-7 6-2.500C6 1 3.500 3 0 3S-6 1-6-2.500C-6-7-2-9 0-14Z" fill="#ffb648" stroke={koyu ? "#7a4a12" : "#a45f14"} stroke-width="1.200" />
        <path d="M-11 6h22v4h-22Z" fill={altin} stroke-width="1.200" />
      {:else if tur === "Q"}
        {@render ayak()}
        <path d="M-15 23c0-9 5-13 5-20h20c0 7 5 11 5 20Z" />
        <path d="M-23-22l9 8 5-15 9 13 9-13 5 15 9-8-9 25h-28Z" />
        {#each [[-23, -24], [-9, -31], [9, -31], [23, -24]] as [x, y] (x)}<circle cx={x} cy={y} r="3.600" fill={altin} stroke-width="1.200" />{/each}
        <path d="M-15 1h30v4.500h-30Z" fill={altin} stroke-width="1.200" /><circle cy="-7" r="3.800" fill="#c0392b" stroke={altin} stroke-width="1.600" />
      {:else}
        {@render ayak()}
        <path d="M-15 23c0-9 5-13 5-20h20c0 7 5 11 5 20Z" />
        <path d="M-14 3C-24-7-22-21-11-21C-5-21-2-17 0-13C2-17 5-21 11-21C22-21 24-7 14 3Z" />
        <path d="M0-13V2" stroke={altin} stroke-width="2.400" />
        <path d="M-2.700-38h5.400v5.500h5.500v5.400h-5.500v9h-5.400v-9h-5.500v-5.400h5.500Z" fill={altin} stroke-width="1.200" />
        <path d="M-15 1h30v4.500h-30Z" fill={altin} stroke-width="1.200" />
      {/if}
      <path d="M-22 26h44" stroke={altin} stroke-width="2.400" fill="none" />
    </g>
  {/if}
</g>
