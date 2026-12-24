<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Dönemin hikâyesi: malikânenin odalarında tam ekran bir gezinti. Verisi olmayan oda atlanır, sonda paylaşım kartı var.
  // Hareketler bir kez oynar (bitince ekran kartı boşa çalışmaz).
  import { pencere } from "../pencere";
  import { onMount } from "svelte";
  import logoUrl from "../../assets/gmid-logo.webp";
  import { api } from "../api";
  import Icon from "../Icon.svelte";
  import { AYLAR, GUNLER, H, ozetCiz, ozetKaydet, ozetKopyala, W } from "../ozetKart";
  import type { Wrapped } from "../types";

  let { veri, baslik, yillik, kapat }: { veri: Wrapped; baslik: string; yillik: boolean; kapat: () => void } = $props();

  type Oda = "kapi" | "toplam" | "oyun" | "takvim" | "saat" | "sinema" | "album" | "kupa" | "kart";
  const odalar = $derived(
    (
      [
        ["kapi", true],
        ["toplam", true],
        ["oyun", veri.top.length > 0],
        ["takvim", veri.slices.filter((s) => s > 0).length > 1],
        ["saat", veri.totalSeconds > 0],
        ["sinema", veri.titlesWatched > 0],
        ["album", veri.moments.length > 0],
        ["kupa", veri.badges.length > 0],
        ["kart", true],
      ] as [Oda, boolean][]
    )
      .filter(([, var_]) => var_)
      .map(([o]) => o),
  );
  let i = $state(0);
  const oda = $derived(odalar[i]);
  const son = $derived(i === odalar.length - 1);
  const donem = $derived(yillik ? "yıl" : "ay");

  const git = (n: number) => (i = Math.max(0, Math.min(odalar.length - 1, n)));
  function tus(e: KeyboardEvent) {
    const yap = { ArrowRight: () => git(i + 1), ArrowLeft: () => git(i - 1) }[e.key];
    if (!yap) return;
    e.preventDefault();
    e.stopPropagation();
    yap();
  }
  let devam = $state<HTMLButtonElement | null>(null);
  onMount(() => devam?.focus());

  const nf = (n: number, k = 0) => n.toLocaleString("tr-TR", { maximumFractionDigits: k });
  const saat = (sn: number) => (sn >= 36_000 ? nf(Math.round(sn / 3600)) : sn >= 3600 ? nf(sn / 3600, 1) : nf(Math.round(sn / 60)));
  const birim = (sn: number) => (sn >= 3600 ? "saat" : "dakika");
  const sure = (sn: number) => `${saat(sn)} ${birim(sn)}`;
  const gun = (t: number) => new Date(t).toLocaleDateString("tr-TR", { day: "numeric", month: "long" });

  /** Sayı bir saniyede sıfırdan yükselir. */
  function say(el: HTMLElement, hedef: number) {
    const yaz = (n: number) => (el.textContent = nf(Math.round(n)));
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return void yaz(hedef);
    const bas = performance.now();
    let k = 0;
    const adim = (t: number) => {
      const o = Math.min(1, (t - bas) / 1100);
      yaz(hedef * (1 - (1 - o) ** 3));
      if (o < 1) k = requestAnimationFrame(adim);
    };
    k = requestAnimationFrame(adim);
    return { destroy: () => cancelAnimationFrame(k) };
  }

  // --- Toplam ---
  const kiyas = $derived.by(() => {
    if (veri.totalSeconds >= 48 * 3600) return `Aralıksız oynasan ${nf(veri.totalSeconds / 86_400, 1)} gün ederdi.`;
    return `Günde ortalama ${sure(veri.totalSeconds / Math.max(1, veri.daysPlayed))} oynadın.`;
  });
  const fark = $derived(veri.prevSeconds >= 3600 ? Math.round((veri.totalSeconds / veri.prevSeconds - 1) * 100) : null);

  // --- Takvim: her ay (ya da gün) bir mum; boyu oynanan süre ---
  const enYogun = $derived(veri.slices.reduce((b, v, k, a) => (v > a[b] ? k : b), 0));
  const enCok = $derived(Math.max(1, ...veri.slices));
  const aylik = $derived(veri.slices.length <= 14);
  const bas = $derived(new Date(veri.from));
  const dilimAdi = (k: number) => (aylik ? AYLAR[(bas.getMonth() + k) % 12] : `${bas.getDate() + k} ${AYLAR[bas.getMonth()]}`);

  // --- Saat kulesi ---
  const tepe = $derived(veri.hours.reduce((b, v, k, a) => (v > a[b] ? k : b), 0));
  const enSaat = $derived(Math.max(1, ...veri.hours));
  const kim = $derived(tepe < 5 ? "Gece kuşusun" : tepe < 12 ? "Sabahçısın" : tepe < 18 ? "Gündüz oyuncususun" : "Akşam oyuncususun");
  /** Kadranda `s` saatinin dilimi: içten dışa, oynanan süre kadar uzun. */
  function dilim(s: number, oran: number): string {
    const [ic, dis] = [62, 62 + 78 * oran];
    const [a, b] = [s, s + 1].map((x) => ((x * 15 - 90 + (x === s ? 1 : -1)) * Math.PI) / 180);
    const n = (r: number, t: number) => `${(200 + r * Math.cos(t)).toFixed(1)} ${(200 + r * Math.sin(t)).toFixed(1)}`;
    return `M${n(ic, a)}L${n(dis, a)}A${dis} ${dis} 0 0 1 ${n(dis, b)}L${n(ic, b)}A${ic} ${ic} 0 0 0 ${n(ic, a)}Z`;
  }

  // --- Kart ---
  let tuval = $state<HTMLCanvasElement | null>(null);
  $effect(() => {
    if (tuval) void ozetCiz(tuval, veri, baslik);
  });
</script>

<svelte:window onkeydowncapture={tus} />

{#snippet cerceve(t: Wrapped["top"][number], sira: number)}
  <div class="cerceve" class:buyuk={sira === 0} style:--g="{0.25 + sira * 0.12}s">
    <div class="tual">{#if t.cover}<img src={api.resim(t.cover)} alt="" />{:else}<span>{t.name.slice(0, 1).toUpperCase()}</span>{/if}</div>
  </div>
{/snippet}

<div class="hikaye o-{oda}" use:pencere={kapat} role="dialog" aria-modal="true" aria-label="{baslik} hikâyesi">
  <header>
    <div class="cizgiler" aria-hidden="true">{#each odalar as o, k (o)}<i class:dolu={k <= i}></i>{/each}</div>
    <span class="sub small">{baslik}</span>
    <button class="kapat" onclick={kapat} aria-label="Kapat"><Icon name="x" size={20} /></button>
  </header>

  {#key oda}
    <main>
      {#if oda === "kapi"}
        <div class="kapi">
          <div class="ici">
            <img src={logoUrl} alt="" width="96" height="96" />
            <b class="yil" class:uzun={!yillik}>{baslik}</b>
            <p>Malikâne'de bir {donem} geçirdin. Gel, odaları gezelim.</p>
          </div>
          <div class="kanat sol" aria-hidden="true"><i></i><i></i><span></span></div>
          <div class="kanat sag" aria-hidden="true"><i></i><i></i><span></span></div>
        </div>
      {:else if oda === "toplam"}
        <div class="orta">
          <p class="ust">Bu {donem} oyunların başında</p>
          <p class="dev"><b use:say={veri.totalSeconds >= 3600 ? veri.totalSeconds / 3600 : veri.totalSeconds / 60}>0</b><span>{birim(veri.totalSeconds)}</span></p>
          <p class="cumle">{kiyas}</p>
          <ul class="ufak">
            <li><b>{nf(veri.sessions)}</b><span>oturum</span></li>
            <li><b>{nf(veri.daysPlayed)}</b><span>gün</span></li>
            <li><b>{nf(veri.distinctGames)}</b><span>farklı oyun</span></li>
            {#if fark !== null}<li><b>{fark > 0 ? "+" : ""}%{nf(Math.abs(fark))}{fark < 0 ? " az" : ""}</b><span>önceki {donem}a göre</span></li>{/if}
          </ul>
        </div>
      {:else if oda === "oyun"}
        <div class="iki">
          <div class="yazi">
            <p class="ust">{yillik ? "Yılın" : "Ayın"} oyunu</p>
            <h2>{veri.top[0].name}</h2>
            <p class="cumle">{sure(veri.top[0].seconds)}, {nf(veri.top[0].sessions)} oturum.{#if veri.longest}{" "}En uzunu {sure(veri.longest.seconds)}{veri.longest.game === veri.top[0].name ? "" : ` (${veri.longest.game})`}, {gun(veri.longest.at)}.{/if}</p>
            {#if veri.top.length > 1}
              <ol start="2">
                {#each veri.top.slice(1) as t, k (t.name)}<li style:--g="{0.5 + k * 0.1}s"><b>{t.name}</b><span class="tnum">{sure(t.seconds)}</span></li>{/each}
              </ol>
            {/if}
          </div>
          <div class="duvar">
            {@render cerceve(veri.top[0], 0)}
            {#if veri.top.length > 1}<div class="kucukler">{#each veri.top.slice(1, 4) as t, k (t.name)}{@render cerceve(t, k + 1)}{/each}</div>{/if}
          </div>
        </div>
      {:else if oda === "takvim"}
        <div class="tek">
          <p class="ust">Takvim duvarı</p>
          <h2>En yoğun {aylik ? "ayın" : "günün"} {dilimAdi(enYogun)}</h2>
          <div class="mumlar" class:cok={!aylik}>
            {#each veri.slices as s, k (k)}
              <div class="mum" class:en={k === enYogun} title="{dilimAdi(k)}: {s ? sure(s) : 'oyun yok'}">
                {#if k === enYogun}<b class="tnum">{sure(s)}</b>{/if}
                {#if s > 0 && (aylik || k === enYogun)}<i class="alev" style:--g="{0.7 + k * 0.05}s"></i>{/if}
                <div class="govde" style:height="{s > 0 ? Math.max(4, (s / enCok) * 100) : 0}%" style:--g="{0.1 + k * 0.04}s"></div>
                <span>{aylik ? dilimAdi(k).slice(0, 3) : (k + 1) % 5 === 0 || k === 0 ? k + 1 : ""}</span>
              </div>
            {/each}
          </div>
          <p class="cumle">
            {#if veri.busiestDay && aylik}{gun(veri.busiestDay[0])} günü {sure(veri.busiestDay[1])} oynadın; en dolu günün oydu.{/if}
            {#if veri.streak > 1}{" "}Üst üste {nf(veri.streak)} gün hiç ara vermediğin oldu.{/if}
          </p>
        </div>
      {:else if oda === "saat"}
        <div class="iki">
          <div class="yazi">
            <p class="ust">Saat kulesi</p>
            <h2>{kim}</h2>
            <p class="cumle">En çok {String(tepe).padStart(2, "0")}:00 ile {String((tepe + 1) % 24).padStart(2, "0")}:00 arasında oynamaya başladın.{#if veri.bestWeekday !== null}{" "}En sevdiğin gün {GUNLER[veri.bestWeekday]}.{/if}</p>
            <ul class="ufak">
              <li><b>%{nf(veri.nightShare * 100)}</b><span>gece yarısından sonra</span></li>
              <li><b>%{nf(veri.weekendShare * 100)}</b><span>hafta sonu</span></li>
            </ul>
          </div>
          <svg class="kadran" viewBox="0 0 400 400" role="img" aria-label="Oyuna başladığın saatler">
            <circle cx="200" cy="200" r="190" fill="#1b1712" stroke="#8a6a2f" stroke-width="8" />
            <circle cx="200" cy="200" r="178" fill="none" stroke="#e3c270" stroke-opacity=".35" />
            <circle cx="200" cy="200" r="58" fill="#120f0b" stroke="#8a6a2f" stroke-width="2" />
            {#each veri.hours as s, k (k)}
              <path class="dilim" class:en={k === tepe} d={dilim(k, s > 0 ? Math.max(0.05, s / enSaat) : 0.012)} style:--g="{0.15 + k * 0.03}s"><title>{String(k).padStart(2, "0")}:00 · {s ? sure(s) : "oyun yok"}</title></path>
            {/each}
            {#each [0, 6, 12, 18] as s (s)}<text x={200 + 160 * Math.sin((s * Math.PI) / 12)} y={200 - 160 * Math.cos((s * Math.PI) / 12) + 6}>{String(s).padStart(2, "0")}</text>{/each}
            <text class="ic" x="200" y="211">{String(tepe).padStart(2, "0")}:00</text>
          </svg>
        </div>
      {:else if oda === "sinema"}
        <div class="tek">
          <p class="ust">Sinema salonu</p>
          <h2>{nf(veri.titlesWatched)} film ve dizi bitirdin</h2>
          <div class="perde">
            <i class="kadife sol"></i><i class="kadife sag"></i>
            <div class="afisler">
              {#each veri.posters.slice(0, 6) as p, k (p.name)}
                <figure class:en={k === 0} style:--g="{0.5 + k * 0.1}s"><img src={api.fileSrc(p.poster)} alt={p.name} />{#if p.overall !== null}<figcaption class="tnum">{nf(p.overall, 1)}</figcaption>{/if}</figure>
              {:else}<p class="sub">Afişi olan film bulunamadı.</p>{/each}
            </div>
          </div>
          {#if veri.bestTitle}<p class="cumle">En yüksek puanı <b>{veri.bestTitle[0]}</b> aldı: {nf(veri.bestTitle[1], 1)}.</p>{/if}
        </div>
      {:else if oda === "album"}
        <div class="tek">
          <p class="ust">Albüm</p>
          <h2>{nf(veri.clips)} klip{veri.shots ? ` ve ${nf(veri.shots)} ekran görüntüsü` : ""} biriktirdin</h2>
          <div class="fotolar">
            {#each veri.moments as m, k (k)}
              <figure style:--a="{[-6, 4, -3, 6, -4][k]}deg" style:--g="{0.2 + k * 0.14}s"><img src={api.fileSrc(m.thumb)} alt="" /><figcaption>{m.title ?? m.game ?? "Klip"}<span>{gun(m.at)}</span></figcaption></figure>
            {/each}
          </div>
        </div>
      {:else if oda === "kupa"}
        <div class="tek">
          <p class="ust">Kupa odası</p>
          <h2>{veri.badges.length === 1 ? "Bir unvan kazandın" : `${veri.badges.length} unvan kazandın`}</h2>
          <div class="raf">
            {#each veri.badges as b, k (b.id)}
              <div class="unvan" style:--g="{0.25 + k * 0.2}s">
                <svg viewBox="0 0 120 150" aria-hidden="true"><path d="M38 0h18l12 52H50Z" fill="#7a2433" /><path d="M82 0H64L52 52h18Z" fill="#9c3145" /><circle cx="60" cy="94" r="46" fill="#8a6a2f" /><circle cx="60" cy="94" r="41" fill="#e3c270" /><circle cx="60" cy="94" r="33" fill="none" stroke="#8a6a2f" stroke-width="2" stroke-dasharray="3 4" /><path d="M60 70l7.4 15 16.6 2.400-12 11.700 2.800 16.500L60 107.800l-14.800 7.800L48 99.100 36 87.400 52.600 85Z" fill="#6b4c1c" /></svg>
                <b>{b.title}</b><span>{b.desc}</span>
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <div class="iki kartli">
          <canvas bind:this={tuval} width={W} height={H} aria-label="{baslik} özet kartı"></canvas>
          <div class="yazi">
            <p class="ust">Hatıra kartı</p>
            <h2>{yillik ? "Nice yıllara" : "Güzel bir aydı"}</h2>
            <p class="cumle">Bu kart senin. Discord'da paylaşmak için kopyala, sohbette Ctrl+V yap.</p>
            <div class="dugmeler">
              <button class="btn" onclick={() => tuval && ozetKopyala(tuval)}><Icon name="copy" size={16} />Kartı kopyala</button>
              <button class="btn ghost" onclick={() => tuval && ozetKaydet(tuval, baslik)}><Icon name="download" size={16} />PNG olarak kaydet</button>
            </div>
          </div>
        </div>
      {/if}
    </main>
  {/key}

  <footer>
    <button class="btn ghost" class:gizli={i === 0} onclick={() => git(i - 1)}><Icon name="chevl" size={16} />Geri</button>
    <button class="btn" bind:this={devam} onclick={() => (son ? kapat() : git(i + 1))}>{i === 0 ? "İçeri gir" : son ? "Bitir" : "Devam"}{#if !son}<Icon name="chevr" size={16} />{/if}</button>
  </footer>
</div>

<style>
  .hikaye { isolation: isolate; position: fixed; inset: 0; z-index: 120; display: grid; grid-template-rows: auto minmax(0, 1fr) auto; color: var(--text); background: #14110d; background-image: radial-gradient(ellipse 70% 60% at 50% 40%, var(--isik, rgba(255, 176, 84, 0.16)), transparent), linear-gradient(#17130f, #120f0b); }
  /* Duvarın alt lambrisi her odada aynı; ışığın rengi odaya göre. */
  .hikaye::after { content: ""; position: absolute; inset: auto 0 0; height: 104px; z-index: -1; background: repeating-linear-gradient(90deg, #1c1610 0 118px, #0f0c08 118px 120px); border-top: 5px solid #3a2a18; }
  .o-saat { --isik: rgba(96, 132, 200, 0.18); }
  .o-sinema { --isik: rgba(190, 60, 70, 0.2); }
  .o-album { --isik: rgba(86, 168, 160, 0.15); }
  header { display: flex; align-items: center; gap: 14px; padding: 16px 22px; }
  .cizgiler { flex: 1; display: flex; gap: 6px; }
  .cizgiler i { flex: 1; height: 4px; border-radius: 4px; background: rgba(255, 255, 255, 0.14); transition: background 0.3s; }
  .cizgiler i.dolu { background: var(--gold); }
  .kapat { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; border: 1px solid var(--line-2); background: rgba(0, 0, 0, 0.3); color: var(--text); }
  .kapat:hover { border-color: var(--gold); }
  main { min-height: 0; overflow: auto; display: grid; place-items: center; padding: 8px 40px; }
  .o-kapi main { overflow: visible; }
  footer { display: flex; justify-content: center; gap: 12px; padding: 14px 22px 26px; }
  footer .btn { min-width: 132px; justify-content: center; }
  .gizli { visibility: hidden; }

  h2 { margin: 0; font-family: var(--f-display); font-size: clamp(28px, 4vw, 50px); line-height: 1.12; text-wrap: balance; }
  p { margin: 0; }
  .ust { color: var(--gold); font-weight: 700; font-size: 16px; }
  .cumle { font-size: 18px; line-height: 1.5; color: #cfc8ba; text-wrap: pretty; }
  .orta, .tek { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 16px; width: min(1040px, 100%); }
  .iki { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); align-items: center; gap: 56px; width: min(1080px, 100%); }
  .yazi { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .orta > *, .tek > *, .yazi > * { animation: belir 0.6s both cubic-bezier(0.2, 0.7, 0.2, 1); }
  .orta > :nth-child(2), .tek > :nth-child(2), .yazi > :nth-child(2) { animation-delay: 0.1s; }
  .orta > :nth-child(3), .yazi > :nth-child(3) { animation-delay: 0.2s; }
  .orta > :nth-child(4), .yazi > :nth-child(4) { animation-delay: 0.35s; }
  .ufak { display: flex; flex-wrap: wrap; justify-content: center; gap: 12px 34px; margin: 10px 0 0; padding: 0; list-style: none; }
  .yazi .ufak { justify-content: flex-start; }
  .ufak li { display: flex; flex-direction: column; }
  .ufak b { font-family: var(--f-display); font-size: 27px; }
  .ufak span { font-size: 14px; color: var(--muted); }

  /* Kapı */
  .kapi { position: relative; width: min(560px, 100%); height: min(600px, 100%); min-height: 380px; perspective: 1400px; border-radius: 280px 280px 0 0; border: 14px solid #3a2a18; border-bottom: 0; box-shadow: 0 0 0 3px #8a6a2f, 0 0 90px rgba(255, 176, 84, 0.28); background: radial-gradient(circle at 50% 45%, #6b4a1e, #1c140b 75%); overflow: hidden; }
  .ici img { border-radius: 50%; }
  .ici { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; padding: 24px 40px; text-align: center; animation: belir 0.9s 0.7s both; }
  .yil { font-family: var(--f-display); font-weight: 900; font-size: 118px; line-height: 1; color: var(--gold-glow); }
  .yil.uzun { font-size: 52px; }
  .ici p { max-width: 300px; font-size: 17px; line-height: 1.45; }
  .kanat { position: absolute; top: 0; bottom: 0; width: 50%; background: linear-gradient(90deg, #4a3019, #5c3c20); display: flex; flex-direction: column; justify-content: flex-end; gap: 18px; padding: 24px; }
  .kanat i { height: 34%; border: 3px solid #38240f; border-radius: 6px; background: rgba(0, 0, 0, 0.13); }
  .kanat span { position: absolute; top: 56%; width: 16px; height: 16px; border-radius: 50%; background: var(--gold); }
  .kanat.sol { left: 0; transform-origin: left; animation: ac-sol 1.5s 0.25s both cubic-bezier(0.6, 0, 0.25, 1); border-right: 2px solid #2a1a0a; }
  .kanat.sol span { right: 14px; }
  .kanat.sag { right: 0; transform-origin: right; animation: ac-sag 1.5s 0.25s both cubic-bezier(0.6, 0, 0.25, 1); }
  .kanat.sag span { left: 14px; }

  /* Toplam */
  .dev { display: flex; align-items: baseline; gap: 18px; font-family: var(--f-display); }
  .dev b { font-weight: 900; font-size: clamp(110px, 19vw, 220px); line-height: 0.95; color: var(--gold); font-variant-numeric: tabular-nums; }
  .dev span { font-weight: 700; font-size: 34px; }

  /* Oyun odası: altın çerçeveli tablolar */
  ol { margin: 8px 0 0; padding: 0; list-style-position: inside; display: flex; flex-direction: column; }
  ol li { display: flex; justify-content: space-between; gap: 16px; padding: 9px 0; border-top: 1px solid rgba(255, 255, 255, 0.09); animation: belir 0.5s var(--g) both; }
  ol li b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  ol li span { color: var(--muted); white-space: nowrap; }
  .duvar { display: flex; justify-content: center; align-items: center; gap: 22px; }
  .kucukler { display: flex; flex-direction: column; gap: 16px; }
  .cerceve { width: 92px; aspect-ratio: 3 / 4; padding: 6px; border-radius: 4px; background: linear-gradient(135deg, #f0d878, #8a6a2f 45%, #e3c270 60%, #6b4c1c); box-shadow: 0 14px 30px rgba(0, 0, 0, 0.5); animation: as 0.7s var(--g) both cubic-bezier(0.2, 0.8, 0.3, 1.2); }
  .cerceve.buyuk { width: min(290px, 26vw); padding: 13px; }
  .tual { width: 100%; height: 100%; display: grid; place-items: center; overflow: hidden; background: #24201a; font: 800 40px var(--f-display); color: var(--muted); }
  .tual img { width: 100%; height: 100%; object-fit: cover; }

  /* Takvim: mumlar */
  .mumlar { width: 100%; height: min(330px, 42vh); display: flex; align-items: stretch; gap: 14px; padding: 0 12px; margin: 14px 0 4px; }
  .mumlar.cok { gap: 5px; }
  .mum { position: relative; flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; padding: 50px 0 28px; }
  .mum > span { position: absolute; bottom: 0; font-size: 13px; color: var(--muted); }
  .mum.en > span { color: var(--text); font-weight: 700; }
  .mum > b { font-size: 14px; white-space: nowrap; margin-bottom: 4px; }
  .govde { width: min(34px, 100%); flex: none; border-radius: 5px 5px 2px 2px; background: linear-gradient(90deg, #cbbb97, #f1e6cb 40%, #b7a681); transform-origin: bottom; animation: uza 0.7s var(--g) both cubic-bezier(0.2, 0.7, 0.2, 1); }
  .mum.en .govde { background: linear-gradient(90deg, #b8923f, #f0d878 40%, #a37c2f); }
  .alev { flex: none; width: 11px; height: 19px; margin-bottom: 2px; border-radius: 50% 50% 50% 50% / 65% 65% 35% 35%; background: radial-gradient(circle at 50% 72%, #fff3c4, #ffb13d 55%, #ff7a1f); animation: belir 0.4s var(--g) both; }

  /* Saat kulesi */
  .kadran { width: min(430px, 100%); justify-self: center; animation: as 0.7s 0.1s both cubic-bezier(0.2, 0.7, 0.2, 1); }
  .dilim { fill: #7d7361; animation: gel 0.4s var(--g) both; }
  .dilim.en { fill: #e3c270; }
  .dilim:hover { fill: #f0d878; }
  .kadran text { fill: #cfc8ba; font: 700 17px var(--f-display); text-anchor: middle; }
  .kadran .ic { fill: #f0d878; font-size: 28px; font-weight: 800; }

  /* Sinema */
  .perde { position: relative; width: 100%; padding: 26px 60px; border-radius: 10px; background: #1a1c22; border: 6px solid #0c0a08; overflow: hidden; }
  .kadife { position: absolute; top: 0; bottom: 0; width: 50%; z-index: 1; background: repeating-linear-gradient(90deg, #6d1b28 0 16px, #8d2838 16px 30px, #541320 30px 38px); }
  .kadife.sol { left: 0; transform-origin: left; animation: perde 1.1s 0.2s both cubic-bezier(0.6, 0, 0.3, 1); }
  .kadife.sag { right: 0; transform-origin: right; animation: perde 1.1s 0.2s both cubic-bezier(0.6, 0, 0.3, 1); }
  .afisler { display: flex; justify-content: center; align-items: flex-end; gap: 14px; min-height: 200px; }
  .afisler figure { position: relative; margin: 0; flex: 0 1 118px; animation: belir 0.6s var(--g) both; }
  .afisler figure.en { flex-basis: 168px; }
  .afisler img { display: block; width: 100%; aspect-ratio: 2 / 3; object-fit: cover; border-radius: 6px; }
  .afisler figure.en img { outline: 3px solid var(--gold); }
  .afisler figcaption { position: absolute; right: 6px; top: 6px; padding: 2px 8px; border-radius: 6px; background: rgba(0, 0, 0, 0.78); font-weight: 800; font-size: 14px; }

  /* Albüm */
  .fotolar { display: flex; flex-wrap: wrap; justify-content: center; gap: 22px 12px; padding: 16px 0; }
  .fotolar figure { width: min(290px, 34vh); margin: 0; padding: 9px 9px 11px; background: #efe8d8; color: #2a241a; border-radius: 3px; box-shadow: 0 12px 28px rgba(0, 0, 0, 0.5); transform: rotate(var(--a)); animation: birak 0.6s var(--g) both cubic-bezier(0.2, 0.8, 0.3, 1.1); }
  .fotolar img { display: block; width: 100%; aspect-ratio: 16 / 9; object-fit: cover; }
  .fotolar figcaption { display: flex; justify-content: space-between; gap: 10px; padding-top: 8px; font-weight: 700; font-size: 14px; text-align: left; }
  .fotolar figcaption span { font-weight: 500; white-space: nowrap; color: #6a604d; }

  /* Kupa odası */
  .raf { display: flex; justify-content: center; flex-wrap: wrap; gap: 30px 56px; padding: 18px 0; }
  .unvan { width: 220px; display: flex; flex-direction: column; align-items: center; gap: 6px; transform-origin: top; animation: sark 0.9s var(--g) both cubic-bezier(0.2, 0.8, 0.3, 1.2); }
  .unvan svg { width: 136px; }
  .unvan b { font-family: var(--f-display); font-size: 21px; }
  .unvan span { color: #cfc8ba; line-height: 1.4; }

  /* Kart */
  .kartli { grid-template-columns: auto minmax(0, 1fr); }
  canvas { height: min(640px, calc(100vh - 190px)); aspect-ratio: 1080 / 1350; border-radius: 14px; background: #101215; box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55); animation: as 0.7s both cubic-bezier(0.2, 0.7, 0.2, 1); }
  .dugmeler { display: flex; flex-wrap: wrap; gap: 10px; padding-top: 6px; }

  @keyframes belir { from { opacity: 0; transform: translateY(16px); } }
  @keyframes gel { from { opacity: 0; } }
  @keyframes as { from { opacity: 0; transform: translateY(-22px) scale(0.96); } }
  @keyframes uza { from { transform: scaleY(0); } }
  @keyframes birak { from { opacity: 0; transform: translateY(-46px) rotate(calc(var(--a) * 3)); } }
  @keyframes sark { from { opacity: 0; transform: translateY(-34px) rotate(9deg); } }
  @keyframes ac-sol { from { transform: rotateY(0); } to { transform: rotateY(-104deg); } }
  @keyframes ac-sag { from { transform: rotateY(0); } to { transform: rotateY(104deg); } }
  @keyframes perde { from { transform: scaleX(1); } to { transform: scaleX(0.11); } }
  @media (prefers-reduced-motion: reduce) { .hikaye :global(*) { animation-duration: 1ms !important; animation-delay: 0s !important; } }
  @media (max-width: 860px) {
    main { padding: 8px 20px; place-items: start center; }
    .iki, .kartli { grid-template-columns: 1fr; gap: 24px; }
    .kadran { width: 300px; }
    .fotolar figure { width: 200px; }
    canvas { height: auto; width: min(360px, 100%); justify-self: center; }
  }
</style>
