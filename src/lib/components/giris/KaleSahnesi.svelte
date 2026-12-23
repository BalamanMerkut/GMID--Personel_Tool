<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Giriş Salonu'nun sahnesi: saate göre gökyüzü, pencereleri yanan malikâne. Yılbaşında kar, çatıda kar örtüsü,
  // renkli ışıklar ve kapının iki yanında çam; yılbaşı gecesi havai fişek. "Hafif" kalitede hareket durur.
  let { saat, sus = false, hareket = true, fisek = false }: { saat: number; sus?: boolean; hareket?: boolean; fisek?: boolean } = $props();
  const gece = $derived(saat >= 18 || saat < 7);
  // Hep aynı yerde duran yıldız ve kar taneleri (her açılışta titremesin).
  const rast = (i: number) => ((Math.sin(i * 127.1) * 43758.5453) % 1 + 1) % 1;
  const YILDIZ = Array.from({ length: 48 }, (_, i) => ({ x: rast(i) * 1540 - 900, y: rast(i + 50) * 80, r: 0.5 + rast(i + 90) * 0.8 }));
  const KAR = Array.from({ length: 46 }, (_, i) => ({ x: rast(i + 7), r: 1 + rast(i + 31) * 1.7, s: 7 + rast(i + 63) * 9, g: rast(i + 77), k: (rast(i + 13) - 0.5) * 60 }));

  // Kar tek bir tuvale, saniyede 30 kare çizilir (tane tane katmanlar ekran kartını yoruyordu); pencere önde değilken durur.
  function karYagdir(tuval: HTMLCanvasElement) {
    const c = tuval.getContext("2d");
    if (!c || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let sure = 0, w = 0, h = 0;
    const olc = new ResizeObserver(([e]) => {
      w = e.contentRect.width;
      h = e.contentRect.height;
      const o = Math.min(2, devicePixelRatio);
      tuval.width = w * o;
      tuval.height = h * o;
      c.scale(o, o);
      c.fillStyle = "#fff";
      ciz();
    });
    const ciz = () => {
      c.clearRect(0, 0, w, h);
      for (const t of KAR) {
        const y = (sure / t.s + t.g) % 1;
        c.globalAlpha = 0.8 - y * 0.25;
        c.beginPath();
        c.arc(t.x * w + y * t.k, y * (h + 10) - 5, t.r, 0, 6.3);
        c.fill();
      }
      if (fisek && hareket) patlat();
    };
    // Havai fişek: dört yuva sırayla patlar; her patlamanın yeri ve rengi değişir, malikânenin üstüne düşmez.
    const patlat = () => {
      for (let y = 0; y < 4; y++) {
        const z = sure / 3.4 + y / 4;
        const tur = Math.floor(z) * 4 + y, o = (z % 1) * 1.5;
        if (o >= 1) continue;
        const x = w * (w < 820 ? 0.55 + rast(tur * 3 + 1) * 0.4 : 0.5 + rast(tur * 3 + 1) * 0.16), my = h * (0.18 + rast(tur * 5 + 2) * 0.24);
        const boy = h * (0.2 + rast(tur * 7 + 3) * 0.16) * (1 - (1 - o) ** 3);
        c.fillStyle = c.strokeStyle = FISEK[tur % FISEK.length];
        c.lineWidth = 1.5 - o;
        c.lineCap = "round";
        for (let i = 0; i < 34; i++) {
          const a = (i / 34) * 6.283 + tur, b = boy * (i % 2 ? 1 : 0.62);
          const cx = Math.cos(a), cy = Math.sin(a), d = o * o * h * 0.09, ic = b * (0.35 + o * 0.5);
          c.globalAlpha = (1 - o) * 0.5;
          c.beginPath();
          c.moveTo(x + cx * ic, my + cy * ic + d * 0.7);
          c.lineTo(x + cx * b, my + cy * b + d);
          c.stroke();
          c.globalAlpha = (1 - o) ** 0.6;
          c.beginPath();
          c.arc(x + cx * b, my + cy * b + d, 1.9 - o * 0.8, 0, 6.3);
          c.fill();
        }
      }
      c.fillStyle = "#fff";
    };
    olc.observe(tuval);
    const tik = setInterval(() => {
      if (!hareket || !document.hasFocus()) return;
      sure += 0.033;
      ciz();
    }, 33);
    return { destroy: () => (clearInterval(tik), olc.disconnect()) };
  }
  const FISEK = ["#ffd166", "#ff6b5e", "#8be0c4", "#e3c270", "#9cc4ff"];
  const RENK = ["#ff6b5e", "#ffd166", "#5ad1a5", "#6fb6ff"];
  /** Işık zinciri: iki nokta arasında sarkan ampuller. */
  const zincir = (x1: number, y1: number, x2: number, y2: number, n: number, sark: number) =>
    Array.from({ length: n }, (_, i) => {
      const t = i / (n - 1);
      return { x: x1 + (x2 - x1) * t, y: y1 + (y2 - y1) * t + Math.sin(Math.PI * t) * sark };
    });
  const ZINCIRLER = [zincir(392, 98, 452, 98, 8, 8), zincir(452, 98, 508, 98, 7, 8), zincir(338, 112, 392, 98, 7, 7), zincir(508, 98, 562, 112, 7, 7)];
  /** Kapının iki yanındaki çamlar: x, y, boy. */
  const CAM = [[414, 168, 1], [486, 168, 1], [312, 170, 1.3], [588, 168, 1.2]];
  const PENCERE = [[350, 120], [366, 120], [350, 142], [366, 142], [404, 122], [424, 122], [474, 122], [494, 122], [540, 120], [556, 120], [540, 142], [556, 142], [444, 76], [456, 76]];
</script>

<div class="sahne" class:dur={!hareket} aria-hidden="true">
  <svg viewBox="-900 0 1540 180" preserveAspectRatio="xMaxYMax slice">
    <defs>
      <linearGradient id="ks-gok" x1="0" y1="0" x2="0" y2="1">
        {#if gece}<stop offset="0" stop-color="#101a33" /><stop offset=".7" stop-color="#1d2b4a" /><stop offset="1" stop-color="#3a3345" />
        {:else}<stop offset="0" stop-color="#223a5e" /><stop offset=".65" stop-color="#4a5f7e" /><stop offset="1" stop-color="#b98a55" />{/if}
      </linearGradient>
      <linearGradient id="ks-duvar" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#232a38" /><stop offset="1" stop-color="#151922" /></linearGradient>
      <radialGradient id="ks-ay"><stop offset="0" stop-color="#fff3d0" stop-opacity=".5" /><stop offset="1" stop-color="#fff3d0" stop-opacity="0" /></radialGradient>
      <radialGradient id="ks-kapi" cx=".5" cy="1" r="1"><stop offset="0" stop-color="#ffb760" stop-opacity=".55" /><stop offset="1" stop-color="#ffb760" stop-opacity="0" /></radialGradient>
    </defs>
    <rect x="-900" width="1540" height="180" fill="url(#ks-gok)" />
    {#if gece}
      <circle cx="596" cy="36" r="34" fill="url(#ks-ay)" /><circle cx="596" cy="36" r="12" fill="#fff3d0" /><circle cx="601" cy="33" r="11" fill="#17233f" opacity=".85" />
    {/if}
    <path d="M-900 150Q-640 120-400 146T0 158Q90 128 190 150T380 146T640 132V180H-900Z" fill={sus ? "#2b3850" : "#161d2b"} />
    <!-- Malikâne -->
    <g fill="url(#ks-duvar)" stroke="#3a4356" stroke-width=".8">
      <path d="M334 170V106h6v-6h7v6h7v-6h7v6h7v-6h7v6h6v64Z" /><path d="M524 170V106h6v-6h7v6h7v-6h7v6h7v-6h7v6h6v64Z" />
      <path d="M388 170V108h6v-6h8v6h8v-6h8v6h64v-6h8v6h8v-6h8v6h6v62Z" />
      <path d="M430 170V62h40v108Z" /><path d="M424 64L450 34L476 64Z" />
      <path d="M340 100L357 78L375 100ZM530 100L547 78L565 100Z" />
    </g>
    <path d="M450 34V20" stroke="#8d7a4a" stroke-width="1.4" /><path d="M450 20l13 4l-13 5Z" fill="#c0392b" />
    {#each PENCERE as [x, y], i (i)}<rect class="pen" class:yan={gece || i % 3 === 0} {x} {y} width="7" height="11" rx="3.5" />{/each}
    <circle cx="450" cy="100" r="7" fill="#1a1f2b" stroke="#e3c270" stroke-width="1.2" /><path d="M450 96v4l3 2" stroke="#e3c270" stroke-width="1" fill="none" />
    <rect x="420" y="130" width="60" height="50" fill="url(#ks-kapi)" /><path d="M440 170V148a10 10 0 0 1 20 0v22Z" fill="#6b4423" stroke="#e3c270" stroke-width=".8" /><path d="M450 139v31" stroke="#3d2714" />
    {#if sus}
      <!-- Çatıda ve yerde kar -->
      <g fill="#eef4ff">
        <path d="M424 64L450 34L476 64q-5 3-8-1q-5 4-9 0q-5 4-9 0q-5 4-9 0q-5 4-9 0q-3 3-8 1Z" opacity=".9" />
        <path d="M340 100L357 78L375 100q-5 3-8-1q-5 4-10 0q-4 4-9 0q-3 3-8 1ZM530 100L547 78L565 100q-5 3-8-1q-5 4-10 0q-4 4-9 0q-3 3-8 1Z" opacity=".9" />
        <path d="M-900 166Q-600 150-300 168T0 172Q80 158 190 167T400 166T640 158V180H-900Z" />
      </g>
      {#each CAM as [x, y, o], i (i)}
        <g transform="translate({x} {y}) scale({o})"><path d="M0-34L9-20H5L12-9H7L14 2H-14L-7-9H-12L-5-20H-9Z" fill="#1f5b41" /><path d="M0-34L5-26Q0-24-5-26ZM-9-20q9 4 18 0l-3-1h-12ZM-12-9q12 5 24 0l-3-2h-18Z" fill="#eef4ff" opacity=".85" /><circle cx="0" cy="-35" r="2" fill="#ffd166" /></g>
      {/each}
      {#each ZINCIRLER as z, k (k)}
        <polyline points={z.map((p) => `${p.x},${p.y}`).join(" ")} fill="none" stroke="#0c1018" stroke-width=".8" />
      {/each}
    {/if}
  </svg>
  <!-- Kıpırdayanlar ayrı resimde: alttaki sahne bir kez çizilir, bir daha çizilmez. -->
  <svg viewBox="-900 0 1540 180" preserveAspectRatio="xMaxYMax slice">
    {#if gece}{#each [0, 1, 2] as k (k)}<g class="yildiz" style:animation-delay="{-k * 1.4}s">{#each YILDIZ as y, i (i)}{#if i % 3 === k && !(y.x > 325 && y.x < 575 && y.y > 24) && Math.hypot(y.x - 596, y.y - 36) > 16}<circle cx={y.x} cy={y.y} r={y.r} />{/if}{/each}</g>{/each}{/if}
    {#each [0, 1] as k (k)}<g class="kis" style:animation-delay="{-k * 3.7}s">{#each PENCERE as [x, y], i (i)}{#if i % 2 === k && (gece || i % 3 === 0)}<rect {x} {y} width="7" height="11" rx="3.5" />{/if}{/each}</g>{/each}
    {#if sus}
      {#each [0, 1] as tek (tek)}
        <g class="ampul" style:animation-delay="{-tek * 1.1}s">{#each ZINCIRLER as z, k (k)}{#each z as p, i (i)}{#if i % 2 === tek}<circle cx={p.x} cy={p.y + 1.6} r="1.7" fill={RENK[(i + k) % 4]} />{/if}{/each}{/each}{#each CAM as [x, y, o], n (n)}{#if n % 2 === tek}<g transform="translate({x} {y}) scale({o})">{#each [[-4, -14], [4, -18], [-6, -3], [6, -5], [1, -8]] as [a, b], j (j)}<circle cx={a} cy={b} r="1.4" fill={RENK[(n + j) % 4]} />{/each}</g>{/if}{/each}</g>
      {/each}
    {/if}
  </svg>
  {#if sus}
    <canvas class="kar" use:karYagdir></canvas>
  {/if}
</div>

<style>
  .sahne { position: absolute; inset: 0; overflow: hidden; border-radius: inherit; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  /* Yazı okunsun: sol taraf koyu. */
  .sahne::after { content: ""; position: absolute; inset: 0; background: linear-gradient(90deg, rgba(14, 18, 28, 0.94) 0%, rgba(14, 18, 28, 0.78) 34%, transparent 66%); }
  /* Işıltılar kademeli: saniyede birkaç kez değişir, her karede değil (göz fark etmez, ekran kartı dinlenir). */
  .yildiz { fill: #dfe8ff; animation: parla 4s steps(6) infinite; }
  .pen { fill: #2c3445; }
  .pen.yan { fill: #ffc766; }
  .kis { fill: #1a2130; opacity: 0; animation: pen 9s steps(3) infinite; }
  .ampul { animation: parla 2.2s steps(6) infinite; }
  @keyframes parla { 50% { opacity: 0.35; } }
  @keyframes pen { 0%, 88%, 100% { opacity: 0; } 94% { opacity: 0.3; } }
  .kar { position: absolute; inset: 0; width: 100%; height: 100%; }
  /* Dar pencerede malikâne düğmelerin arkasına geliyor: iyice geri çekilir. */
  @container (max-width: 820px) { .sahne::after { background: linear-gradient(90deg, rgba(14, 18, 28, 0.94) 0%, rgba(14, 18, 28, 0.84) 70%, rgba(14, 18, 28, 0.3) 100%); } svg { width: 122%; } }
  .dur * { animation-play-state: paused !important; }
  @media (prefers-reduced-motion: reduce) { .yildiz, .kis, .ampul { animation-play-state: paused; } }
</style>
