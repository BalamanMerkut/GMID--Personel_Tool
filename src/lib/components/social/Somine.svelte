<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Şömine başı: taş şömine, yanan ateş ve önünde oturan çevrim içi arkadaşlar. Kimse yoksa ateş kısılır.
  import Avatar from "./Avatar.svelte";
  import { suslu } from "../../yilbasi.svelte";
  import { profilGoster, type Kisi } from "../../social.svelte";

  let { kisiler }: { kisiler: Kisi[] } = $props();
  const EN_COK = 6;
  const oturan = $derived(kisiler.slice(0, EN_COK));
</script>

<section class="somine" class:sonuk={!kisiler.length} aria-label="Şömine başı">
  <svg viewBox="0 0 300 150" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
    <defs>
      <linearGradient id="sm-duvar" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a2320" /><stop offset="1" stop-color="#1b1715" /></linearGradient>
      <linearGradient id="sm-alev" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#ff7a1f" /><stop offset=".6" stop-color="#ffb13d" /><stop offset="1" stop-color="#ffd977" /></linearGradient>
      <radialGradient id="sm-isik" cx=".5" cy=".85" r=".75"><stop offset="0" stop-color="#ff9a3c" stop-opacity=".55" /><stop offset="1" stop-color="#ff9a3c" stop-opacity="0" /></radialGradient>
    </defs>
    <rect width="300" height="150" fill="url(#sm-duvar)" />
    <!-- Taş gövde ve raf -->
    <path d="M78 150V44h144v106Z" fill="#4a4540" />
    <g stroke="#2f2b28" stroke-width="1.5"><path d="M78 62h144M78 82h28M194 82h28M78 102h26M196 102h26M78 122h26M196 122h26M98 44v18M130 44v18M166 44v18M200 44v18M92 62v20M208 62v20M88 82v20M212 82v20M94 102v20M206 102v20M88 122v28M212 122v28" /></g>
    <rect x="66" y="34" width="168" height="12" rx="3" fill="#6b4423" /><rect x="66" y="34" width="168" height="3" rx="1.5" fill="#8f5f34" />
    <!-- Rafta: mum, kupa, kitaplar -->
    <rect x="84" y="20" width="6" height="14" rx="1" fill="#f0e6d0" /><path class="mum" d="M87 10q4 5 0 9q-4-4 0-9Z" fill="#ffd977" />
    <path d="M143 18h14v5a7 7 0 0 1-14 0Zm5 11h4v3h4v2h-12v-2h4Z" fill="#e3c270" />
    <g><rect x="200" y="18" width="5" height="16" fill="#7a2433" /><rect x="206" y="16" width="6" height="18" fill="#2b4f86" /><rect x="213" y="20" width="5" height="14" fill="#1d7a72" /></g>
    {#if suslu()}
      <!-- Yılbaşı: rafta çam dalı ve ışıklar, üç çorap -->
      <path d="M66 46q28 13 56 2q28 13 56 0q28 12 56-2v5q-28 14-56 3q-28 13-56 1q-28 11-56-4Z" fill="#1f5b41" />
      {#each [0, 1] as k (k)}<g class="ampul" style:animation-delay="{-k}s">{#each Array(13) as _, i (i)}{#if i % 2 === k}<circle cx={72 + i * 13} cy={52 + (i % 2) * 4} r="2" fill={["#ff6b5e", "#ffd166", "#5ad1a5", "#6fb6ff"][i % 4]} />{/if}{/each}</g>{/each}
      {#each [[82, "#b3322e"], [204, "#1f6b46"], [100, "#2b4f86"]] as [x, r] (x)}
        <g transform="translate({x} 56)"><path d="M0 4h13v18q0 4 4 5l5 1q4 1 4 5t-5 4H7q-7 0-7-8Z" fill={r as string} transform="scale(.82)" /><rect x="-1" y="0" width="13" height="6" rx="2.5" fill="#f3efe6" /></g>
      {/each}
    {/if}
    <!-- Ocak -->
    <path d="M106 150V98a44 34 0 0 1 88 0v52Z" fill="#100b09" />
    <g class="ates">
      <path class="alev a" d="M150 78q22 26 18 46q-3 16-18 16t-18-16q-4-20 18-46Z" fill="url(#sm-alev)" />
      <path class="alev b" d="M134 96q12 14 10 28q-2 14-12 14t-12-12q0-14 14-30Z" fill="url(#sm-alev)" />
      <path class="alev c" d="M168 94q14 18 12 32q-3 12-13 12t-11-13q0-14 12-31Z" fill="url(#sm-alev)" />
      <path class="alev d" d="M150 106q9 12 7 22q-2 10-7 10t-7-10q-2-10 7-22Z" fill="#fff0b8" />
      {#each [0, 1, 2, 3] as i (i)}<circle class="kivilcim" cx={138 + i * 8} cy="112" r="1.3" style:animation-delay={`${i * 0.7}s`} />{/each}
    </g>
    <g fill="#5a3519"><rect x="118" y="134" width="64" height="8" rx="4" transform="rotate(-5 150 138)" /><rect x="118" y="136" width="64" height="8" rx="4" transform="rotate(5 150 140)" /></g>
    <rect class="isik" width="300" height="150" fill="url(#sm-isik)" />
  </svg>
  <div class="hali">
    {#each oturan as k (k.id)}
      <button onclick={() => profilGoster(k.id)} title={k.oyun ? `${k.ad} · ${k.oyun}` : k.ad} aria-label={k.ad}><Avatar kisi={k} boy={34} /></button>
    {/each}
    {#if kisiler.length > EN_COK}<span class="fazla">+{kisiler.length - EN_COK}</span>{/if}
  </div>
  <p>{kisiler.length ? `Şömine başında ${kisiler.length} kişi` : "Şömine başı boş. Bir not bırak, ateş canlansın."}</p>
</section>

<style>
  .somine { position: relative; overflow: hidden; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.28); background: #1b1715; box-shadow: 0 10px 26px rgba(0, 0, 0, 0.35); }
  svg { display: block; width: 100%; height: 150px; }
  .alev { transform-box: fill-box; transform-origin: 50% 100%; animation: alev 1.1s steps(9) infinite alternate; }
  .b { animation-duration: 0.8s; animation-delay: -0.3s; }
  .c { animation-duration: 0.95s; animation-delay: -0.6s; }
  .d { animation-duration: 0.6s; }
  @keyframes alev { from { transform: scale(1, 0.88) skewX(-3deg); } to { transform: scale(0.92, 1.08) skewX(4deg); } }
  .mum { transform-box: fill-box; transform-origin: 50% 100%; animation: alev 0.9s steps(6) infinite alternate; }
  .ampul { animation: ampul 2s steps(6) infinite; }
  @keyframes ampul { 50% { opacity: 0.35; } }
  .kivilcim { fill: #ffd977; animation: kivilcim 2.8s steps(28) infinite; }
  @keyframes kivilcim { from { transform: translateY(0); opacity: 0.9; } to { transform: translate(5px, -44px); opacity: 0; } }
  .isik { animation: isik 2.2s steps(5) infinite; pointer-events: none; }
  @keyframes isik { 0%, 100% { opacity: 0.8; } 35% { opacity: 1; } 60% { opacity: 0.7; } }
  .sonuk .ates { transform: scale(0.6); transform-origin: 150px 140px; opacity: 0.75; }
  .hali { position: relative; display: flex; justify-content: center; align-items: center; gap: 6px; min-height: 12px; margin-top: -20px; padding: 0 12px 6px; flex-wrap: wrap; }
  .hali button { border: 0; padding: 0; background: none; cursor: pointer; border-radius: 50%; box-shadow: 0 0 0 2px #1b1715, 0 -4px 14px rgba(255, 154, 60, 0.35); transition: transform 0.15s; }
  .hali button:hover { transform: translateY(-3px); }
  .fazla { font-size: 12px; font-weight: 700; color: var(--gold); padding: 6px 8px; border-radius: 999px; background: #2a2320; }
  p { margin: 0; padding: 4px 14px 12px; text-align: center; font-size: 12.5px; color: rgba(255, 226, 180, 0.8); }
  .sonuk p { padding-top: 14px; }
  @media (prefers-reduced-motion: reduce) { .alev, .mum, .kivilcim, .isik, .ampul { animation: none; } }
</style>
