<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // İlk açılıştaki seçim kartlarının küçük sahneleri: malikânenin odaları.
  let { oda }: { oda: string } = $props();
</script>

<svg viewBox="0 0 200 96" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
  <defs>
    <linearGradient id="sr-{oda}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--ust)" /><stop offset="1" stop-color="var(--alt)" /></linearGradient>
    <radialGradient id="sr-isik-{oda}"><stop offset="0" stop-color="var(--isik)" stop-opacity=".55" /><stop offset="1" stop-color="var(--isik)" stop-opacity="0" /></radialGradient>
  </defs>
  <rect width="200" height="96" fill="url(#sr-{oda})" />
  <rect y="78" width="200" height="18" fill="#0006" />
  <circle cx="100" cy="46" r="66" fill="url(#sr-isik-{oda})" />

  {#if oda === "oyun"}
    <rect x="62" y="16" width="76" height="46" rx="4" fill="#0c1018" stroke="#3b4660" stroke-width="2" />
    <rect x="66" y="20" width="68" height="38" rx="2" fill="#27407a" />
    <path d="M66 50l14-12 10 8 13-16 16 18 15-9v19H66z" fill="#152a55" />
    <circle cx="120" cy="29" r="5" fill="#ffd98a" />
    <path d="M74 46h10m-5-5v10" stroke="#e3c270" stroke-width="2.4" stroke-linecap="round" />
    <path d="M94 62h12l3 12H91z" fill="#2a3140" /><rect x="80" y="73" width="40" height="4" rx="2" fill="#39425a" />
    <path d="M30 60c-10 0-14 18-9 21 5 2 7-6 11-6h12c4 0 6 8 11 6 5-3 1-21-9-21z" fill="#e3c270" />
    <path d="M30 66v7m-3.5-3.500h7" stroke="#3a2c0c" stroke-width="2.200" stroke-linecap="round" /><circle cx="45" cy="67" r="1.800" fill="#3a2c0c" /><circle cx="49" cy="71" r="1.800" fill="#3a2c0c" />
    <path d="M158 78V52a14 14 0 0128 0v26" fill="none" stroke="#5e6a86" stroke-width="4" /><rect x="152" y="56" width="10" height="18" rx="5" fill="#e3c270" /><rect x="182" y="56" width="10" height="18" rx="5" fill="#e3c270" />
  {:else if oda === "arkadas"}
    <path d="M62 80V34q0-8 8-8h60q8 0 8 8v46z" fill="#5a3a2c" /><rect x="56" y="22" width="88" height="8" rx="2" fill="#7a5038" />
    <path d="M76 80V52q0-14 24-14t24 14v28z" fill="#120a08" />
    <path d="M100 78c-15 0-16-14-8-21 1 5 4 5 4 1 0-6 4-9 6-14 2 6 12 12 11 23-1 8-6 11-13 11z" fill="#ff8a3c" /><path d="M100 78c-8 0-8-8-3-12 1 3 4 1 4-3 4 4 7 8 5 12-1 2-3 3-6 3z" fill="#ffe08a" />
    <rect x="84" y="77" width="32" height="4" rx="2" fill="#6b4226" />
    <path d="M14 80V56q0-8 8-8h12q8 0 8 8v8h6v16z" fill="#8a2f3c" /><circle cx="28" cy="40" r="8" fill="#f0c9a0" /><path d="M20 38c0-10 16-10 16 0-5-3-11-3-16 0z" fill="#3a2418" />
    <path d="M186 80V56q0-8-8-8h-12q-8 0-8 8v8h-6v16z" fill="#2f5f8a" /><circle cx="172" cy="40" r="8" fill="#e8b98c" /><path d="M164 38c0-10 16-10 16 0-5-3-11-3-16 0z" fill="#7a4a20" />
    <path d="M42 26h22q4 0 4 4v0q0 4-4 4H50l-6 5v-5h-2q-4 0-4-4t4-4z" fill="#f4ead2" opacity=".92" />
  {:else if oda === "medya"}
    <path d="M0 0h28c4 26-6 50-14 80H0zM200 0h-28c-4 26 6 50 14 80h14z" fill="#8d1f2b" /><path d="M9 0c2 28-2 54-6 80M20 0c2 26-3 50-9 78M191 0c-2 28 2 54 6 80M180 0c-2 26 3 50 9 78" stroke="#5f121c" stroke-width="2" fill="none" />
    <rect x="50" y="14" width="100" height="46" rx="3" fill="#f3ead6" /><rect x="50" y="14" width="100" height="46" rx="3" fill="none" stroke="#e3c270" stroke-width="2.500" />
    <path d="M92 26l20 11-20 11z" fill="#8d1f2b" />
    <circle cx="66" cy="74" r="13" fill="#17181d" /><circle cx="66" cy="74" r="8" fill="none" stroke="#3a3c45" /><circle cx="66" cy="74" r="4.500" fill="#e3c270" />
    <path d="M118 84V68l18-4v15" fill="none" stroke="#e3c270" stroke-width="3" /><ellipse cx="114" cy="84" rx="5" ry="3.600" fill="#e3c270" /><ellipse cx="132" cy="80" rx="5" ry="3.600" fill="#e3c270" />
  {:else if oda === "ders"}
    <path d="M152 78V40m0 0l-14-12" stroke="#8f7a4a" stroke-width="3" stroke-linecap="round" /><path d="M124 34l16-14 8 12z" fill="#e3c270" /><path d="M126 34l-18 42h44l-14-42z" fill="#ffe9a8" opacity=".16" /><rect x="140" y="75" width="24" height="4" rx="2" fill="#8f7a4a" />
    <path d="M42 40q22-8 42 2v36q-20-9-42-2z" fill="#f5efdf" /><path d="M126 40q-22-8-42 2v36q20-9 42-2z" fill="#e9dfc6" />
    <path d="M49 47q14-4 28 1m-28 7q14-4 28 1m-28 7q14-4 28 1M91 48q14-5 28-1m-28 9q14-5 28-1" stroke="#a79a78" stroke-width="2" fill="none" />
    <path d="M118 66l14-24 5 3-14 24-6 3z" fill="#35a0a2" />
    <circle cx="26" cy="30" r="13" fill="#f5efdf" stroke="#e3c270" stroke-width="2.500" /><path d="M26 22v8l6 4" stroke="#2a2a2a" stroke-width="2.200" fill="none" stroke-linecap="round" />
    <rect x="12" y="64" width="22" height="5" rx="1" fill="#8a2f3c" /><rect x="10" y="69" width="26" height="5" rx="1" fill="#2f5f8a" /><rect x="13" y="74" width="21" height="5" rx="1" fill="#e3c270" />
  {:else if oda === "dosya"}
    <path d="M54 30h30l7 8h55q4 0 4 4v34q0 4-4 4H54q-4 0-4-4V34q0-4 4-4z" fill="#b48a3a" />
    <g transform="rotate(-9 78 40)"><rect x="64" y="16" width="30" height="40" rx="3" fill="#f5efdf" /><rect x="68" y="22" width="16" height="7" rx="1.500" fill="#d8493f" /><path d="M68 35h22m-22 6h22m-22 6h14" stroke="#b9ae92" stroke-width="2" /></g>
    <g transform="rotate(8 122 38)"><rect x="106" y="18" width="34" height="28" rx="3" fill="#dfeaf5" /><circle cx="115" cy="26" r="3.500" fill="#e3c270" /><path d="M108 44l9-10 6 6 5-8 10 12z" fill="#3e9a72" /></g>
    <path d="M46 48h108q4 0 3.500 4l-4 25q-.6 4-4.500 4H51q-4 0-4.500-4l-4-25q-.5-4 3.500-4z" fill="#e3c270" />
    <path d="M88 64h20m-6-6l7 6-7 6" stroke="#4a3608" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round" />
    <path d="M172 30a9 9 0 0111-11l-5 6 5 5 6-5a9 9 0 01-11 11l-12 30q-2 4-6 2t-2-6z" fill="#8a97b4" />
  {:else}
    <path d="M0 78h200v18H0z" fill="#1f6b3e" /><path d="M0 87h200" stroke="#fff3" stroke-width="1.500" />
    <path d="M52 78V28h96v50" fill="none" stroke="#f3f3ee" stroke-width="4" /><path d="M64 30v48m12-48v48m12-48v48m12-48v48m12-48v48m12-48v48m12-48v48M54 40h92M54 52h92M54 64h92" stroke="#fff" stroke-opacity=".16" />
    <circle cx="100" cy="66" r="15" fill="#f7f5ee" /><path d="M100 57l8 6-3 9H95l-3-9z" fill="#1c1f26" /><path d="M100 57v-6m8 12l6-3m-9 12l4 6m-14-6l-4 6m1-15l-6-3" stroke="#1c1f26" stroke-width="2" />
    <path d="M170 44h16v6q0 8-8 8t-8-8zm8 14v8m-6 2h12" fill="#e3c270" stroke="#e3c270" stroke-width="2.500" stroke-linecap="round" />
    <rect x="12" y="38" width="28" height="18" rx="3" fill="#0c1018" stroke="#e3c270" /><path d="M20 43v8m12-8v8m-7-4h3" stroke="#e3c270" stroke-width="2" />
  {/if}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; --ust: #1d2740; --alt: #11151f; --isik: #6f8fe0; }
</style>
