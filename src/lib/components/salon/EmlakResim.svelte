<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikâne Emlak'ın çizimleri. Semtler ve kervansaraylar küçük bir manzara (120×72); grubun ikinci mülkü aynı yerin
  // akşamı. Öteki kareler (kapı, kâhya, vergi, mahzen, şömine, muhafız) zeminsiz simge (64×64).
  let { tur, grup = 0, aksam = false }: { tur: string; grup?: number; aksam?: boolean } = $props();

  const manzara = $derived(tur === "mulk" || tur === "kervansaray");
  // Gök, uzak tepe, zemin.
  const GUN: Record<number, [string, string, string]> = {
    1: ["#f3d9b1", "#d9b88c", "#a58a6b"], 2: ["#d9d3f3", "#b3a5dd", "#7c9a5e"], 3: ["#dcebc4", "#a9c07a", "#7d9450"],
    4: ["#f8d2a8", "#d99a6a", "#8a4f2f"], 5: ["#bfeef0", "#7fd0cf", "#e6d3a3"], 6: ["#ffd9c7", "#e0a58d", "#c98c66"],
    7: ["#bcd6f5", "#7f9fcc", "#3f6fae"], 8: ["#ffe9ae", "#e3bd62", "#8d9a4e"], 9: ["#f6dcae", "#dcae70", "#c4935a"],
  };
  const GECE: Record<number, [string, string, string]> = {
    1: ["#4a3a5e", "#3a2c48", "#5a4838"], 2: ["#4b4080", "#3a3166", "#3f5a3c"], 3: ["#2f5560", "#27464a", "#40562f"],
    4: ["#7a3b52", "#5a2b3e", "#4a2a1c"], 5: ["#1f5f78", "#1a4b60", "#a08c62"], 6: ["#7b3f5e", "#5c2f48", "#7a4c38"],
    7: ["#26386e", "#1f2d58", "#1f4580"], 8: ["#3a3a72", "#2c2c58", "#4a5a34"], 9: ["#5b3a5a", "#452a45", "#7d5836"],
  };
  const r = $derived((aksam ? GECE : GUN)[grup] ?? GUN[1]);
  const cam = $derived(aksam ? "#ffdf8c" : "#fff6da");
  const isik = $derived(aksam ? "#ffd06a" : "#5b7f9a");
</script>

{#if manzara}
  <svg viewBox="0 0 120 72" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <rect width="120" height="72" fill={r[0]} />
    {#if aksam}
      <circle cx="98" cy="14" r="7" fill="#fff3cf" /><circle cx="95" cy="12.5" r="6" fill={r[0]} />
      <g fill="#fff" opacity="0.8"><circle cx="14" cy="10" r="0.9" /><circle cx="36" cy="16" r="0.7" /><circle cx="58" cy="7" r="0.9" /><circle cx="78" cy="19" r="0.7" /><circle cx="110" cy="28" r="0.7" /></g>
    {:else}
      <circle cx="99" cy="15" r="8" fill="#fff" opacity="0.75" />
      <g fill="#fff" opacity="0.7"><ellipse cx="26" cy="13" rx="11" ry="3.5" /><ellipse cx="33" cy="10.5" rx="7" ry="3.5" /></g>
    {/if}
    <path d="M0 50Q22 34 48 45T92 40T120 46V72H0Z" fill={r[1]} />
    <g transform={aksam ? "translate(120 0) scale(-1 1)" : undefined}>
      {#if grup === 1}
        <!-- Balat'ın dar, renkli, cumbalı evleri -->
        <rect y="60" width="120" height="12" fill={r[2]} />
        {#each [[8, 26, "#d9795a"], [30, 18, "#6fa89c"], [52, 24, "#e2b84f"], [74, 16, "#b0607a"], [96, 25, "#7a8fc2"]] as [x, y, c] (x)}
          <path d="M{Number(x) - 1} {y}L{Number(x) + 9} {Number(y) - 8}L{Number(x) + 19} {y}Z" fill="#7a3f2c" />
          <rect {x} {y} width="18" height={60 - Number(y)} fill={String(c)} />
          <rect x={Number(x) + 3} y={Number(y) + 5} width="12" height="13" fill="#fff" opacity="0.32" />
          <g fill={cam}><rect x={Number(x) + 4.5} y={Number(y) + 7} width="3.6" height="7" /><rect x={Number(x) + 9.9} y={Number(y) + 7} width="3.6" height="7" /></g>
          <rect x={Number(x) + 6} y="50" width="6" height="10" fill="#4a2a1c" />
        {/each}
      {:else if grup === 2}
        <!-- Ahşap köşk, lavanta sıraları, çınar -->
        <rect y="54" width="120" height="18" fill={r[2]} />
        <rect x="93" y="34" width="5" height="22" fill="#6a4a30" /><circle cx="95" cy="28" r="13" fill="#5f8a4c" /><circle cx="86" cy="33" r="8" fill="#6d9a57" /><circle cx="105" cy="33" r="8" fill="#527a41" />
        <path d="M34 28L55 14L76 28Z" fill="#6b4a7a" /><rect x="37" y="28" width="36" height="28" fill="#fbf4ea" />
        <g fill={isik}>{#each [41, 52, 63] as x (x)}<rect {x} y="32" width="6" height="8" />{/each}<rect x="41" y="44" width="6" height="8" /><rect x="63" y="44" width="6" height="8" /></g>
        <rect x="51" y="43" width="8" height="13" fill="#6b4a7a" />
        {#each [58, 63, 68] as y, s (y)}{#each Array(13) as _, i (i)}<ellipse cx={i * 10 + s * 3 - 2} cy={y} rx="4.6" ry="2.9" fill={s % 2 ? "#8a6fd1" : "#a489e6"} />{/each}{/each}
      {:else if grup === 3}
        <!-- Yel değirmeni ve zeytin ağaçları -->
        <path d="M0 58Q40 44 120 58V72H0Z" fill={r[2]} />
        <path d="M44 56L48 26H66L70 56Z" fill="#f6efdf" /><path d="M46 27Q57 12 68 27Z" fill="#8a4b34" />
        <g stroke="#6a4a30" stroke-width="1.6" fill="#fff" fill-opacity="0.85"><path d="M57 26L53 3L61 3Z" /><path d="M57 26L80 22L80 30Z" /><path d="M57 26L61 49L53 49Z" /><path d="M57 26L34 30L34 22Z" /></g><circle cx="57" cy="26" r="2.4" fill="#6a4a30" />
        {#each [[16, 48], [96, 47], [110, 53]] as [x, y] (x)}<path d="M{x} {y + 12}q-3-6 0-12q4 5 1 12z" fill="#6a5238" /><g fill="#75894a"><circle cx={x - 5} cy={y - 1} r="6" /><circle cx={x + 5} cy={y - 2} r="6.5" /><circle cx={x} cy={y - 6} r="6" /></g>{/each}
      {:else if grup === 4}
        <!-- Galata Kulesi ve bakır çatılar -->
        <path d="M48 62V26H72V62Z" fill="#d8b892" /><rect x="45.5" y="22" width="29" height="5" fill="#b48a62" /><path d="M47 22L60 2L73 22Z" fill="#b0522f" /><rect x="59.3" y="-1" width="1.4" height="5" fill="#e3c270" />
        <g fill={cam}>{#each [51, 57.6, 64.2] as x (x)}<path d="M{x} 36v-4a2.2 2.2 0 0 1 4.4 0v4z" />{/each}<path d="M57.6 48v-4a2.2 2.2 0 0 1 4.4 0v4z" /></g>
        {#each [[-4, 46, "#a85a38"], [18, 50, "#c0714a"], [76, 48, "#b8643f"], [98, 44, "#a85a38"]] as [x, y, c] (x)}<rect {x} {y} width="26" height="28" fill="#e6cda8" /><path d="M{Number(x) - 2} {y}L{Number(x) + 13} {Number(y) - 9}L{Number(x) + 28} {y}Z" fill={String(c)} /><g fill={isik}><rect x={Number(x) + 5} y={Number(y) + 5} width="5" height="6" /><rect x={Number(x) + 15} y={Number(y) + 5} width="5" height="6" /></g>{/each}
        <rect y="66" width="120" height="6" fill={r[2]} />
      {:else if grup === 5}
        <!-- Taş ev, mavi panjur, deniz, yelkenli -->
        <rect y="46" width="120" height="16" fill={aksam ? "#1c6a80" : "#35b3b4"} /><g stroke="#fff" stroke-opacity="0.5" stroke-width="1.2" fill="none"><path d="M4 52h14M30 56h12M92 51h16M104 57h12" /></g>
        <path d="M94 47L108 47L105 52H97Z" fill="#fff" /><path d="M100.5 46V24L111 44Z" fill="#fff" /><path d="M99 46V29L91 44Z" fill="#ffd27a" />
        <path d="M0 60Q50 52 120 62V72H0Z" fill={r[2]} />
        <rect x="22" y="28" width="44" height="34" fill="#f4ead6" /><path d="M19 28L44 15L69 28Z" fill="#c67a52" /><g fill="#d8c9ac"><rect x="26" y="50" width="6" height="3" /><rect x="58" y="44" width="6" height="3" /><rect x="56" y="55" width="7" height="3" /></g>
        {#each [27, 51] as x (x)}<rect x={x + 2} y="33" width="6" height="10" fill={isik} /><rect x={x - 1} y="33" width="3" height="10" fill="#1f7fa8" /><rect x={x + 8} y="33" width="3" height="10" fill="#1f7fa8" />{/each}
        <path d="M39 62V50a5 5 0 0 1 10 0v12z" fill="#1f7fa8" /><g fill="#e0488a"><circle cx="20" cy="38" r="3" /><circle cx="23" cy="43" r="3" /><circle cx="19" cy="47" r="3" /><circle cx="22" cy="52" r="3" /></g>
      {:else if grup === 6}
        <!-- Peribacaları ve balonlar -->
        <path d="M0 60Q60 52 120 60V72H0Z" fill={r[2]} />
        {#each [[8, 62, 30, 22], [36, 62, 24, 26], [84, 62, 28, 24]] as [x, y, h, w] (x)}<path d="M{x} {y}Q{x + w * 0.24} {y - h * 0.5} {x + w * 0.34} {y - h}H{x + w * 0.66}Q{x + w * 0.76} {y - h * 0.5} {x + w} {y}Z" fill="#f0cfa8" /><path d="M{x + w * 0.2} {y - h + 2}L{x + w * 0.5} {y - h - 9}L{x + w * 0.8} {y - h + 2}Z" fill="#8a5a42" /><path d="M{x + w * 0.4} {y - 8}v-4a2 2 0 0 1 4 0v4z" fill={aksam ? "#ffd06a" : "#6a3f2c"} />{/each}
        {#each [[72, 20, 12, "#c8323f"], [22, 14, 7, "#e3a23a"]] as [x, y, b, c] (x)}<path d="M{Number(x) - Number(b)} {y}a{b} {b} 0 0 1 {Number(b) * 2} 0q0 {Number(b) * 0.8} {-Number(b) * 0.75} {Number(b) * 1.25}h{-Number(b) * 0.5}q{-Number(b) * 0.75} {-Number(b) * 0.45} {-Number(b) * 0.75} {-Number(b) * 1.25}z" fill={String(c)} /><path d="M{x} {Number(y) - Number(b)}q{Number(b) * 0.7} {b} 0 {Number(b) * 2.2}q{-Number(b) * 0.7} {-Number(b) * 1.2} 0 {-Number(b) * 2.2}z" fill="#fff" opacity="0.55" /><rect x={Number(x) - 2.5} y={Number(y) + Number(b) * 1.5} width="5" height="4" fill="#6a4a30" />{/each}
      {:else if grup === 7}
        <!-- Boğaz: köprü, yalı -->
        <rect y="50" width="120" height="22" fill={r[2]} /><g stroke="#fff" stroke-opacity="0.35" stroke-width="1.2"><path d="M6 66h16M44 62h14M88 67h18" /></g>
        <g stroke={aksam ? "#ff9db0" : "#5a6d8c"} fill="none"><path d="M42 12Q70 52 98 12M42 12Q30 34 14 42M98 12Q108 32 122 40" stroke-width="1.7" /><path d="M48 21v19M55 28v12M62 32v8M70 33v7M78 32v8M85 28v12M92 21v19" stroke-width="0.8" /></g>
        <g fill={aksam ? "#c9d3ea" : "#6f809c"}><path d="M39.5 10h5l1.5 46h-8z" /><path d="M95.5 10h5l1.5 46h-8z" /><rect x="8" y="40" width="112" height="3.5" /></g>
        <rect x="4" y="44" width="30" height="16" fill="#f8efe0" /><path d="M1 44L19 34L37 44Z" fill="#a03f3a" /><g fill={cam === "#fff6da" ? "#5b7f9a" : cam}>{#each [7, 14, 21, 28] as x (x)}<rect {x} y="48" width="4" height="8" />{/each}</g><rect x="2" y="60" width="34" height="3" fill="#8a6a4a" />
      {:else if grup === 8}
        <!-- Tepedeki malikâne -->
        <path d="M0 72Q14 46 60 46T120 72Z" fill={r[2]} /><path d="M60 72q-8-8 2-14t-2-12" fill="none" stroke="#f3e2b0" stroke-width="3.5" />
        <g fill="#f7e6bb"><rect x="34" y="28" width="52" height="20" /><rect x="28" y="20" width="13" height="28" /><rect x="79" y="20" width="13" height="28" /><rect x="51" y="14" width="18" height="34" /></g>
        <g fill="#c98f2e"><path d="M26 20L34.5 7L43 20Z" /><path d="M77 20L85.5 7L94 20Z" /><path d="M48.5 14L60 0L71.5 14Z" /></g>
        <g fill={aksam ? "#ffcf5e" : "#7a5a2c"}>{#each [32.5, 45, 58, 72, 83.5] as x (x)}<path d="M{x} 34v-5a2 2 0 0 1 4 0v5z" />{/each}<path d="M56 48v-7a4 4 0 0 1 8 0v7z" /></g>
      {:else}
        <!-- Kervansaray: kemerli taç kapı, fenerler, kum -->
        <path d="M0 58Q40 50 120 60V72H0Z" fill={r[2]} />
        <rect x="10" y="30" width="100" height="30" fill="#e9c891" /><rect x="8" y="27" width="104" height="4" fill="#b98a4e" /><path d="M44 60V16H76V60Z" fill="#f3d9a6" /><rect x="42" y="13" width="36" height="4" fill="#b98a4e" />
        <path d="M50 60V36Q50 24 60 21Q70 24 70 36V60Z" fill="#6a3f24" /><path d="M54 60V39Q54 30 60 27Q66 30 66 39V60Z" fill={aksam ? "#ffc760" : "#3d2413"} />
        {#each [15, 28, 81, 94] as x (x)}<path d="M{x} 58V43q0-6 5-8q5 2 5 8v15z" fill={aksam ? "#ffc760" : "#8a5a34"} />{/each}
      {/if}
    </g>
  </svg>
{:else}
  <svg viewBox="0 0 64 64" aria-hidden="true">
    {#if tur === "kapi"}
      <path d="M6 58V22h5v-6h6v6h6v-6h6v6h2V12h4V6l9 4-9 3v9h2v-6h6v6h6v-6h6v6h-1v36z" fill="#d8a93e" /><path d="M6 30h52v4H6z" fill="#a87a22" /><path d="M22 58V44a10 10 0 0 1 20 0v14z" fill="#5a2f14" /><path d="M32 34v24M22 46h20M27 37v21M37 37v21" stroke="#e8c469" stroke-width="1.5" /><g fill="#5a2f14"><path d="M12 45v-5a2.5 2.5 0 0 1 5 0v5zM47 45v-5a2.5 2.5 0 0 1 5 0v5z" /></g>
    {:else if tur === "kahya"}
      <path d="M17 34L19 8Q32 4 45 8L47 34Z" fill="#1d2748" /><path d="M17.6 27h28.800l.6 7H17z" fill="#d8a93e" /><ellipse cx="32" cy="35" rx="25" ry="5" fill="#141c38" /><path d="M23 9.500Q26 20 24 26" stroke="#5a6aa8" stroke-width="2.5" fill="none" stroke-linecap="round" />
      <path d="M32 50C26 43 16 42 13 45v12c3 3 13 2 19-5c6 7 16 8 19 5V45c-3-3-13-2-19 5z" fill="#8e2a3b" /><rect x="28.5" y="46" width="7" height="9" rx="2.5" fill="#b8455a" />
    {:else if tur === "vergi"}
      <path d="M14 8h34a5 5 0 0 1 0 10v32H20V18h-6a5 5 0 0 1 0-10z" fill="#f8edcc" stroke="#a9833f" stroke-width="2" /><path d="M20 18h28" stroke="#a9833f" stroke-width="2" /><g stroke="#8a6a34" stroke-width="2.4" stroke-linecap="round"><path d="M26 26h16M26 32h16M26 38h10" /></g><path d="M38 50l-3 11 7-4 7 4-3-11z" fill="#8f1f2b" /><circle cx="42" cy="47" r="8" fill="#c2323f" /><circle cx="42" cy="47" r="5" fill="none" stroke="#f3b1a8" stroke-width="1.5" />
    {:else if tur === "mahzen"}
      <path d="M8 58V28a24 24 0 0 1 48 0v30z" fill="#7d7468" /><path d="M15 58V29a17 17 0 0 1 34 0v29z" fill="#1d1a18" /><g stroke="#b9b2a5" stroke-width="3.4"><path d="M23 14v44M32 11v47M41 14v44" /><path d="M15 32h34M15 45h34" /></g><g fill="none" stroke="#e8bd4c" stroke-width="3.6"><circle cx="43" cy="47" r="6" /><path d="M38.5 51L27 61M30.5 58l3.5 3.500M34 55l3 3" stroke-linecap="round" /></g>
    {:else if tur === "somine"}
      <path d="M4 14h56v7H4z" fill="#a97a3a" /><path d="M8 21h48v37H8z" fill="#8f3f2e" /><g stroke="#6a2a1e" stroke-width="1.3"><path d="M8 30h48M8 39h48M8 48h48M14 21v9M50 21v9M11 30v9M53 30v9M14 39v9M50 39v9" /></g><path d="M16 58V38a16 12 0 0 1 32 0v20z" fill="#1c0f0b" /><path d="M32 29c2 7 10 10 10 19a10 10 0 0 1-20 0c0-6 4-7 5-12 3 2 4 4 4 6 2-3 2-8 1-13z" fill="#ff8a2b" /><path d="M32 40c1 4 5 6 5 11a5 5 0 0 1-10 0c0-4 4-6 5-11z" fill="#ffe07a" /><path d="M18 58h28" stroke="#6a4020" stroke-width="5" stroke-linecap="round" />
    {:else}
      <path d="M50 4l5 9h-3.400v47h-3.200V13H45z" fill="#c9ced6" /><rect x="48.4" y="22" width="3.2" height="38" fill="#8a5a30" /><path d="M8 60V49q0-9 15-10q15 1 15 10v11z" fill="#8f1f2b" /><path d="M20 39h6v21h-6z" fill="#e3c270" /><circle cx="23" cy="29" r="9" fill="#f1c9a0" /><path d="M12 25q0-19 11-19t11 19z" fill="#23262e" /><path d="M12 24h22v3.500H12z" fill="#e3c270" /><path d="M17 33q3-3 6-.5q3-2.5 6 .5q-3 3-6 .8q-3 2.2-6-.8z" fill="#4a2f1c" /><circle cx="19.5" cy="29" r="1.2" fill="#2a1a10" /><circle cx="26.5" cy="29" r="1.2" fill="#2a1a10" />
    {/if}
  </svg>
{/if}

<style>
  svg { display: block; width: 100%; height: 100%; }
</style>
