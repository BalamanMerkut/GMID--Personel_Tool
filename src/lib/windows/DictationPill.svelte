<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Sesle yazma göstergesi (ekranın alt ortası, tıklamaları geçirir): yazı yok, sadece durum.
  //  • dinliyor: kırmızı nokta, sesle oynayan dalga, süre
  //  • model bellekte değil: "Model yükleniyor" (kayıt başlamaz), hazır olunca "Hazır, konuş"
  //  • konuşmadan sonra model yeniden yükleniyor (sunucu kapanmışsa): üç nokta + "Hazırlanıyor"
  //  • yazıya döküyor: üç altın nokta
  //  • hata: kısa bir uyarı işareti (ayrıntı sağ alttaki bildirimde)
  import { onMount } from "svelte";
  import { call } from "../api";
  import { on } from "../bus";

  // "armed": Ctrl+Alt basıldı, süre dolmadı. Dinleme göstergesi görünmez olarak hazır bekler; dolunca anında belirir.
  type View = { state: "armed" | "listening" | "notready" | "ready" | "loading" | "processing" | "error" | "hidden"; secs: number };
  const BARS = 9;

  let view: View = $state({ state: "hidden", secs: 0 });
  let level = $state(0);
  let bars: number[] = $state(Array(BARS).fill(0.08));

  // Güvenlik ağı: dinlerken her saniye, diğer durumlarda bir kez haber gelir. Haber kesilirse (uygulama
  // gizlemeyi kaçırırsa) gösterge kendini boşaltır; pencere zaten tıklamaları geçirir.
  let lastSeen = Date.now();
  const STALE: Record<View["state"], number> = { armed: 3000, listening: 3500, notready: 25_000, ready: 3000, loading: 305_000, processing: 125_000, error: 2500, hidden: Infinity };

  onMount(() => {
    const set = (v: View) => {
      view = v;
      lastSeen = Date.now();
    };
    void call<View>("dictation_view_state").then(set);
    const stops = [
      on<View>("dikte", set),
      on<number>("dikte-level", (l) => (level = l)),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  });

  // Gizliyken sayaç hiç kurulmaz: oyunun yanında saniyede 18 kez boşuna uyanıyordu.
  const gorunur = $derived(view.state !== "hidden");
  $effect(() => {
    if (!gorunur) return;
    const watchdog = setInterval(() => {
      if (Date.now() - lastSeen > STALE[view.state]) view = { state: "hidden", secs: 0 };
    }, 500);
    // Dalga: yeni seviye ortadan girer, kenarlara doğru söner.
    const timer = setInterval(() => {
      const target = view.state === "listening" ? Math.min(1, Math.pow(level, 0.6) * 1.4) : 0.08;
      const next = [...bars];
      for (let i = 0; i < BARS; i++) {
        const shape = 1 - Math.abs(i - (BARS - 1) / 2) / ((BARS - 1) / 2) * 0.55;
        const jitter = 0.75 + Math.random() * 0.5;
        const want = Math.max(0.08, target * shape * jitter);
        next[i] = next[i] + (want - next[i]) * 0.45;
      }
      bars = next;
    }, 60);
    return () => {
      clearInterval(timer);
      clearInterval(watchdog);
    };
  });

  const time = $derived(`${Math.floor(view.secs / 60)}:${String(view.secs % 60).padStart(2, "0")}`);
</script>

{#if view.state !== "hidden"}
  <div class="pill" class:armed={view.state === "armed"} class:proc={view.state === "processing" || view.state === "loading" || view.state === "notready"} class:ok={view.state === "ready"} class:err={view.state === "error"}>
    {#if view.state === "listening" || view.state === "armed"}
      <span class="rec"></span>
      <span class="wave" aria-hidden="true">
        {#each bars as b, i (i)}<i style:height="{Math.round(b * 17) + 3}px"></i>{/each}
      </span>
      <span class="t">{time}</span>
    {:else if view.state === "processing"}
      <span class="dots" aria-label="Yazıya dökülüyor"><i></i><i></i><i></i></span>
    {:else if view.state === "loading"}
      <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
      <span class="t">Hazırlanıyor</span>
    {:else if view.state === "notready"}
      <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
      <span class="t">Model yükleniyor</span>
    {:else if view.state === "ready"}
      <span class="tik" aria-hidden="true"></span>
      <span class="t">Hazır, konuş</span>
    {:else}
      <span class="bang">!</span>
    {/if}
  </div>
{/if}

<style>
  :global(html), :global(body) { background: transparent !important; overflow: hidden; }
  .pill.armed { opacity: 0; }
  .pill {
    position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%);
    /* İnce ama okunur: 34 px boy, ince altın çizgi. */
    height: 34px; min-width: 52px; padding: 0 12px; border-radius: 999px;
    display: flex; align-items: center; justify-content: center; gap: 9px;
    background: rgba(12, 14, 17, 0.92); border: 1px solid rgba(227, 194, 112, 0.38);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.4), 0 0 12px rgba(227, 194, 112, 0.08);
    animation: pop 0.16s ease-out;
  }
  .pill.err { border-color: rgba(224, 106, 106, 0.8); }
  .pill.ok { border-color: rgba(227, 194, 112, 0.85); }
  .pill.ok .t { color: var(--gold-glow); }
  .tik { width: 5px; height: 9px; margin: -3px 2px 0; border: solid var(--gold); border-width: 0 2px 2px 0; transform: rotate(45deg); }
  .t { white-space: nowrap; }
  .rec { width: 7px; height: 7px; border-radius: 50%; background: #e06a6a; box-shadow: 0 0 10px rgba(224, 106, 106, 0.9); animation: blink 1.2s ease-in-out infinite; }
  .wave { display: flex; align-items: center; gap: 2px; height: 22px; }
  .wave i { display: block; width: 3px; border-radius: 4px; background: linear-gradient(var(--gold-glow), var(--gold)); transition: height 0.06s linear; }
  .t { font-size: 12px; font-weight: 700; color: var(--muted); font-variant-numeric: tabular-nums; min-width: 28px; }
  .dots { display: flex; gap: 5px; }
  .dots i { width: 6px; height: 6px; border-radius: 50%; background: var(--gold); animation: bounce 0.9s ease-in-out infinite; }
  .dots i:nth-child(2) { animation-delay: 0.15s; }
  .dots i:nth-child(3) { animation-delay: 0.3s; }
  .bang { width: 16px; height: 16px; font-size: 12px; border-radius: 50%; display: grid; place-items: center; background: #e06a6a; color: #fff; font-weight: 800; }
  @keyframes pop { from { opacity: 0; transform: translate(-50%, -40%) scale(0.92); } }
  @keyframes blink { 50% { opacity: 0.35; } }
  @keyframes bounce { 0%, 100% { transform: translateY(0); opacity: 0.5; } 50% { transform: translateY(-4px); opacity: 1; } }
</style>
