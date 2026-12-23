<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Malikânem: küçük idle oyun. Odalar sen yokken de altın üretir, depoda birikir; topla, geliştir.
  // Hesap sunucuda; burada gece manzarasında büyüyen malikâne, canlı dolan depo ve oda kartları var.
  import { onMount } from "svelte";
  import Icon from "../../Icon.svelte";
  import Avatar from "../social/Avatar.svelte";
  import { istek, sosyal, type Kisi } from "../../social.svelte";
  import { notify } from "../../toast.svelte";

  type Oda = { id: string; ad: string; seviye: number; en_ust: number; saatlik: number; artis: number; bedel: number | null };
  type Durum = {
    odalar: Oda[];
    saatlik: number;
    biriken: number;
    gecen_ms: number;
    depo_ms: number;
    gorkem: number;
    altin: number;
    liderler: { kisi: Kisi; gorkem: number; seviye: number }[];
    toplanan?: number;
  };

  let { altin = $bindable(0) }: { altin?: number } = $props();

  const SAAT = 3_600_000;
  const BILGI: Record<string, { simge: string; not: string }> = {
    mutfak: { simge: "🍳", not: "Ocak hiç sönmez; bacadan duman tüter." },
    mahzen: { simge: "🍷", not: "Fıçılar dolar, misafir eksik olmaz." },
    kutuphane: { simge: "📚", not: "Her seviyede bir pencere daha yanar." },
    sinema: { simge: "🎬", not: "Kanadın önünde ampuller yanar." },
    oyun: { simge: "🎲", not: "Malikânenin altın kubbesi." },
    kule: { simge: "🚩", not: "Depoyu 2 saat büyütür; kule uzar." },
  };

  let d = $state<Durum | null>(null);
  let alindi = $state(Date.now());
  let simdi = $state(Date.now());
  let mesgul = $state(false);
  let hata = $state("");
  let paralar = $state<number[]>([]);

  const fmt = (n: number) => Math.floor(n).toLocaleString("tr-TR");
  const sev = (id: string) => d?.odalar.find((o) => o.id === id)?.seviye ?? 0;
  const gecen = $derived(d ? Math.min(d.depo_ms, d.gecen_ms + Math.max(0, simdi - alindi)) : 0);
  const biriken = $derived(d ? Math.floor((d.saatlik * gecen) / SAAT) : 0);
  const depo = $derived(d ? Math.floor((d.saatlik * d.depo_ms) / SAAT) : 0);
  const dolu = $derived(!!d && gecen >= d.depo_ms && d.saatlik > 0);
  const kalanDolum = $derived(d ? Math.max(0, d.depo_ms - gecen) : 0);
  const toplamSeviye = $derived(d ? d.odalar.reduce((a, o) => a + o.seviye, 0) : 0);
  const sureYazi = (ms: number) => {
    const dk = Math.ceil(ms / 60000);
    return dk >= 60 ? `${Math.floor(dk / 60)} sa ${dk % 60} dk` : `${dk} dk`;
  };

  function al(v: Durum) {
    d = v;
    alindi = simdi = Date.now();
    altin = v.altin;
  }

  async function yukle() {
    try {
      al(await istek<Durum>("GET", "/api/salon/malikane"));
      hata = "";
    } catch (e) {
      hata = String((e as Error).message ?? e);
    }
  }

  async function eylem(e: "topla" | "gelistir", oda = "") {
    mesgul = true;
    try {
      const v = await istek<Durum>("POST", "/api/salon/malikane", { eylem: e, oda });
      al(v);
      if (e === "topla" && v.toplanan) {
        paralar = Array.from({ length: 10 }, (_, i) => Date.now() + i);
        setTimeout(() => (paralar = []), 1100);
        notify(`+${fmt(v.toplanan)} altın malikâneden`, "coin");
      } else if (e === "gelistir") {
        const o = v.odalar.find((x) => x.id === oda);
        if (o) notify(o.seviye === 1 ? `${o.ad} kuruldu` : `${o.ad} ${o.seviye}. seviye`, "castle");
      }
    } catch (err) {
      notify(String((err as Error).message ?? err), "coin");
    } finally {
      mesgul = false;
    }
  }

  onMount(() => {
    void yukle();
    const t = setInterval(() => (simdi = Date.now()), 1000);
    return () => clearInterval(t);
  });

  // Gökyüzünde sabit yıldızlar (her açılışta aynı yerde).
  const YILDIZ = Array.from({ length: 34 }, (_, i) => ({ x: (i * 173) % 600, y: 8 + ((i * 97) % 110), r: i % 5 === 0 ? 1.6 : 0.9, g: (i % 7) * 0.4 }));
</script>

{#if hata && !d}
  <p class="err">{hata}</p>
{:else if !d}
  <div class="iskelet"></div>
{:else}
  {@const kule = sev("kule")}
  {@const kutup = sev("kutuphane")}
  <div class="malikane">
    <section class="manzara">
      <svg viewBox="0 0 600 230" preserveAspectRatio="xMaxYMax slice" aria-label={`Malikânen: ${toplamSeviye} seviye`}>
        <defs>
          <linearGradient id="mk-gok" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b1326" /><stop offset="1" stop-color="#1e2b4a" /></linearGradient>
          <linearGradient id="mk-tas" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a4f5c" /><stop offset="1" stop-color="#2c3039" /></linearGradient>
          <radialGradient id="mk-isik"><stop offset="0" stop-color="#ffcf7a" stop-opacity=".55" /><stop offset="1" stop-color="#ffcf7a" stop-opacity="0" /></radialGradient>
        </defs>
        <rect width="600" height="230" fill="url(#mk-gok)" />
        {#each [0, 1, 2] as k (k)}<g class="yildiz" style:animation-delay="{-k}s">{#each YILDIZ as y, i (i)}{#if i % 3 === k}<circle cx={y.x} cy={y.y} r={y.r} />{/if}{/each}</g>{/each}
        <circle cx="70" cy="64" r="16" fill="#f6edd0" /><circle cx="76" cy="58" r="14" fill="#101a33" opacity=".92" />
        <path d="M0 230V196Q150 168 300 178T600 190V230Z" fill="#14241c" />
        <path d="M0 230V206Q170 190 320 198T600 206V230Z" fill="#0f1c15" />
        <g class="yapi">
        <ellipse cx="300" cy="185" rx="190" ry="40" fill="url(#mk-isik)" opacity={Math.min(1, 0.25 + toplamSeviye * 0.04)} />

        <!-- Gözcü Kulesi: seviyeyle uzar -->
        {#if kule}
          {@const ust = 150 - kule * 8}
          <rect x="452" y={ust} width="30" height={196 - ust} fill="url(#mk-tas)" />
          <path d={`M447 ${ust}h40l-20 -30Z`} fill="#6b2a33" />
          <line x1="467" y1={ust - 30} x2="467" y2={ust - 48} stroke="#c9a14a" stroke-width="1.5" />
          <path class="bayrak" d={`M467 ${ust - 48}l16 5-16 5Z`} fill="#e3c270" />
          <rect x="462" y={ust + 14} width="10" height="14" rx="5" fill="#ffcf7a" class="pencere" />
        {/if}
        <!-- Kütüphane kanadı (sol) -->
        {#if kutup}
          <path d="M168 196V126h10v-8h10v8h12v-8h10v8h12v-8h10v8h10v70Z" fill="url(#mk-tas)" />
          {#each Array(6) as _, i (i)}
            <rect x={178 + (i % 3) * 20} y={140 + Math.floor(i / 3) * 26} width="10" height="16" rx="5" fill={i < kutup ? "#ffcf7a" : "#1a1e26"} class:pencere={i < kutup} />
          {/each}
        {/if}
        <!-- Sinema kanadı (sağ) -->
        {#if sev("sinema")}
          <path d="M352 196V126h10v-8h10v8h12v-8h10v8h12v-8h10v8h10v70Z" fill="url(#mk-tas)" />
          <rect x="366" y="150" width="50" height="20" rx="3" fill="#2a0d12" stroke="#c9a14a" stroke-width="1" />
          <text x="391" y="164" text-anchor="middle" class="tabela">SİNEMA</text>
          {#each [0, 1] as k (k)}<g class="ampul" style:animation-delay="{-k * 0.6}s">{#each Array(9) as _, i (i)}{#if i % 2 === k}<circle cx={368 + i * 5.8} cy="147" r="1.4" />{/if}{/each}</g>{/each}
          <rect x="381" y="176" width="20" height="20" rx="2" fill="#ffcf7a" opacity=".8" />
        {/if}
        <!-- Ana bina -->
        <path d="M244 196V92h12V80h12v12h14V80h12v12h14V80h12v12h12v104Z" fill="url(#mk-tas)" />
        <path d="M284 196v-30a16 16 0 0 1 32 0v30Z" fill="#3b2412" />
        <circle cx="309" cy="182" r="2" fill="#e3c270" />
        {#each [0, 1, 2, 3] as i (i)}
          <rect x={258 + i * 22} y="110" width="10" height="18" rx="5" fill={toplamSeviye > i ? "#ffcf7a" : "#1a1e26"} class:pencere={toplamSeviye > i} />
        {/each}
        <!-- Oyun Salonu: altın kubbe -->
        {#if sev("oyun")}
          <path d="M262 92a38 30 0 0 1 76 0Z" fill="#c9a14a" />
          <path d="M270 92a30 22 0 0 1 22-20" fill="none" stroke="#fbe7a8" stroke-width="2" opacity=".7" />
          <line x1="300" y1="62" x2="300" y2="50" stroke="#e3c270" stroke-width="2" /><circle cx="300" cy="48" r="3" fill="#ffe9a8" />
        {/if}
        <!-- Mutfak: baca ve duman -->
        {#if sev("mutfak")}
          <rect x="324" y="62" width="12" height="30" fill="#3a3f48" />
          {#each [0, 1, 2] as i (i)}<circle class="duman" cx="330" cy="58" r="5" style:animation-delay={`${i * 1.1}s`} />{/each}
        {/if}
        <!-- Şarap mahzeni: yan kapı ve fener -->
        {#if sev("mahzen")}
          <path d="M250 196v-14a8 8 0 0 1 16 0v14Z" fill="#2a1a0e" stroke="#7a4e26" stroke-width="1.5" />
          <circle cx="272" cy="174" r="9" fill="url(#mk-isik)" class="fener" /><rect x="270" y="171" width="4" height="6" rx="1" fill="#ffcf7a" />
        {/if}
        </g>
      </svg>

      <div class="kasa">
        <div class="kasa-ust">
          <span class="saatlik"><Icon name="coin" size={16} />Saatte <b>+{fmt(d.saatlik)}</b></span>
          <span class="sub small">Görkem {fmt(d.gorkem)}</span>
        </div>
        <div class="depo" class:dolu>
          <span class="dolum" style:width={`${depo ? (biriken / depo) * 100 : 0}%`}></span>
          <span class="depo-yazi tnum">{fmt(biriken)} / {fmt(depo)}</span>
        </div>
        <span class="sub small">{dolu ? "Depo dolu! Toplamazsan üretim durur." : `Depo ${sureYazi(kalanDolum)} sonra dolar`}</span>
        <div class="topla-sar">
          <button class="btn topla" disabled={mesgul || biriken < 1} onclick={() => eylem("topla")}><Icon name="coin" size={17} />Topla{biriken ? ` +${fmt(biriken)}` : ""}</button>
          {#each paralar as p, i (p)}<span class="ucan" style:--i={i} aria-hidden="true"></span>{/each}
        </div>
      </div>
    </section>

    <div class="alt">
      <section class="odalar">
        {#each d.odalar as o (o.id)}
          {@const yeter = o.bedel != null && altin + biriken >= o.bedel}
          <article class="oda" class:kurulu={o.seviye > 0}>
            <div class="oda-ust">
              <span class="em" aria-hidden="true">{BILGI[o.id]?.simge}</span>
              <div class="oda-ad">
                <b>{o.ad}</b>
                <span class="sub small">{o.id === "kule" ? `Depo ${4 + 2 * o.seviye} saat` : o.seviye ? `Saatte +${fmt(o.saatlik)}` : "Kurulmadı"}</span>
              </div>
              <span class="lv tnum">{o.seviye}<small>/{o.en_ust}</small></span>
            </div>
            <div class="cubuk"><span style:width={`${(o.seviye / o.en_ust) * 100}%`}></span></div>
            <p class="sub small not">{BILGI[o.id]?.not}</p>
            {#if o.bedel == null}
              <span class="tamam"><Icon name="check" size={14} />En üst seviye</span>
            {:else}
              <button class="btn sm" class:ghost={!yeter} disabled={mesgul || !yeter} onclick={() => eylem("gelistir", o.id)} title={o.id === "kule" ? "+2 saat depo" : `Saatte +${fmt(o.artis)} altın`}>
                {o.seviye ? "Geliştir" : "Kur"} · {fmt(o.bedel)}
              </button>
            {/if}
          </article>
        {/each}
      </section>

      <section class="panel liderler">
        <h3 class="h2"><Icon name="castle" size={18} />En görkemli malikâneler</h3>
        {#each d.liderler as l, i (l.kisi.id)}
          <div class="satir" class:ben={l.kisi.id === sosyal.ben?.id}>
            <span class="sira">{i + 1}</span>
            <Avatar kisi={l.kisi} boy={26} nokta={false} />
            <span class="ad">{l.kisi.ad}<small>{l.seviye} oda seviyesi</small></span>
            <b class="tnum">{fmt(l.gorkem)}</b>
          </div>
        {:else}
          <p class="sub small">Henüz kimse malikânesini geliştirmedi. İlk sen ol!</p>
        {/each}
      </section>
    </div>
  </div>
{/if}

<style>
  .malikane { display: flex; flex-direction: column; gap: 14px; }
  .err { color: var(--bad); }
  .iskelet { height: 260px; border-radius: 18px; background: linear-gradient(90deg, rgba(255, 255, 255, 0.03), rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.03)); }
  .manzara { position: relative; overflow: hidden; border-radius: 18px; border: 1px solid rgba(227, 194, 112, 0.3); box-shadow: 0 14px 34px rgba(0, 0, 0, 0.4); min-height: 260px; display: flex; }
  .manzara svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .manzara .yapi { transform: translateX(var(--kay, 78px)); }
  @media (max-width: 760px) { .manzara { --kay: 40px; } }
  .yildiz { fill: #fff; animation: parla 3s steps(6) infinite; }
  @keyframes parla { 50% { opacity: 0.3; } }
  .pencere { filter: drop-shadow(0 0 4px #ffb84a); }
  .duman { fill: rgba(200, 205, 215, 0.35); animation: duman 3.3s ease-out infinite; }
  @keyframes duman { from { transform: translate(0, 0) scale(0.6); opacity: 0.8; } to { transform: translate(14px, -46px) scale(2.2); opacity: 0; } }
  .bayrak { animation: bayrak 1.6s ease-in-out infinite alternate; transform-box: fill-box; transform-origin: left center; }
  @keyframes bayrak { to { transform: scaleX(0.75) skewY(4deg); } }
  .ampul { fill: #ffe3a0; animation: parla 1.2s steps(6) infinite; }
  .fener { animation: parla 2.4s steps(6) infinite; }
  .tabela { font: 800 7px var(--f-display); fill: #e3c270; letter-spacing: 0.1em; }
  .kasa { position: relative; margin: auto 0 16px 16px; width: min(300px, calc(100% - 32px)); display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 14px;
    background: rgba(10, 14, 24, 0.88); border: 1px solid rgba(227, 194, 112, 0.3); }
  .kasa-ust { display: flex; justify-content: space-between; align-items: center; }
  .saatlik { display: inline-flex; align-items: center; gap: 6px; color: var(--gold); font-size: 13px; }
  .saatlik b { color: var(--gold-glow); font-size: 16px; }
  .depo { position: relative; height: 22px; border-radius: 999px; background: rgba(255, 255, 255, 0.06); overflow: hidden; box-shadow: inset 0 0 0 1px rgba(227, 194, 112, 0.25); }
  .dolum { position: absolute; inset: 0 auto 0 0; background: linear-gradient(90deg, #a87c22, #e3c270); transition: width 1s linear; }
  .depo.dolu .dolum { animation: dolu 1.2s ease-in-out infinite alternate; }
  @keyframes dolu { to { opacity: 0.7; } }
  .depo-yazi { position: relative; display: block; text-align: center; line-height: 22px; font-size: 12px; font-weight: 800; color: #fff; text-shadow: 0 1px 2px rgba(0, 0, 0, 0.8); }
  .topla-sar { position: relative; }
  .topla { width: 100%; justify-content: center; }
  .ucan { position: absolute; left: 50%; top: 50%; width: 14px; height: 14px; border-radius: 50%; pointer-events: none;
    background: radial-gradient(circle at 35% 30%, #fff2c2, #e3c270 55%, #a87c22); box-shadow: 0 0 6px rgba(227, 194, 112, 0.7);
    animation: ucan 1s cubic-bezier(0.2, 0.7, 0.3, 1) forwards; animation-delay: calc(var(--i) * 40ms); }
  @keyframes ucan { from { transform: translate(-50%, -50%); opacity: 1; } to { transform: translate(calc(-50% + (var(--i) - 4.5) * 22px), calc(-50% - 120px - var(--i) * 6px)) scale(0.6); opacity: 0; } }
  .alt { display: flex; flex-direction: column; gap: 14px; }
  .odalar { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  @media (max-width: 860px) { .odalar { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .oda { display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 16px; border: 1px solid var(--line); background: rgba(255, 255, 255, 0.025); }
  .oda.kurulu { border-color: rgba(227, 194, 112, 0.28); background: linear-gradient(160deg, rgba(227, 194, 112, 0.08), rgba(255, 255, 255, 0.02) 60%); }
  .oda-ust { display: flex; align-items: center; gap: 10px; }
  .em { width: 42px; height: 42px; flex: none; display: grid; place-items: center; font-size: 22px; border-radius: 12px; background: rgba(0, 0, 0, 0.3); box-shadow: inset 0 0 0 1px rgba(227, 194, 112, 0.2); }
  .oda:not(.kurulu) .em { filter: grayscale(0.8); opacity: 0.7; }
  .oda-ad { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .oda-ad b { font-family: var(--f-display); font-size: 14.5px; }
  .lv { font-family: var(--f-display); font-weight: 800; font-size: 18px; color: var(--gold-glow); }
  .lv small { font-size: 12px; color: var(--dim); }
  .cubuk { height: 5px; border-radius: 999px; background: rgba(255, 255, 255, 0.06); overflow: hidden; }
  .cubuk span { display: block; height: 100%; background: linear-gradient(90deg, #a87c22, #e3c270); border-radius: inherit; }
  .not { margin: 0; flex: 1; }
  .tamam { display: inline-flex; align-items: center; gap: 6px; color: var(--good); font-size: 12.5px; font-weight: 700; }
  .liderler .h2 { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .satir { display: flex; align-items: center; gap: 10px; padding: 7px 0; border-top: 1px solid rgba(68, 74, 81, 0.45); }
  .satir.ben .ad { color: var(--gold-glow); font-weight: 700; }
  .sira { width: 18px; color: var(--dim); font-weight: 700; text-align: right; }
  .ad { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: flex; flex-direction: column; }
  .ad small { color: var(--dim); font-size: 12px; }
  @media (prefers-reduced-motion: reduce) { .yildiz, .duman, .bayrak, .ampul, .fener, .depo.dolu .dolum { animation: none; } }
</style>
