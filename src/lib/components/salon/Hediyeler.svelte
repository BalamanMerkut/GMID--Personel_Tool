<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts">
  // Masada hediye: listeden çay, kahve, lokum… seçilir, sonra gideceği oyuncunun yerine (`data-koltuk`) tıklanır. Bardak
  // gönderenin yerinden uçar, alanın yerinde durur (MasaHediye) ve kimin kime gönderdiği masadaki herkese yazılır.
  // Ücret kişi başı, gönderenin kasasından düşer. Masada tek başına oturan kendine de alabilir.
  import { onMount, tick } from "svelte";
  import { fly } from "svelte/transition";
  import Icon from "../../Icon.svelte";
  import { ikramAdi, IKRAMLAR, kime, masada, type IkramTuru } from "../../ikram.svelte";
  import type { MasaOyunu } from "../../masalar.svelte";
  import { ses } from "../../oyunSes";
  import { istek, sosyal, wsEk } from "../../social.svelte";
  import { notify } from "../../toast.svelte";
  import IkramSimge from "./IkramSimge.svelte";

  type Oturan = { kullanici?: string | null; ad: string } | null | undefined;
  let { oyun, id, oturan, altin = $bindable(0) }: { oyun: MasaOyunu; id: number; oturan: Oturan[]; altin?: number } = $props();

  let acik = $state(false);
  let mesgul = $state(false);
  /** Eski sunucuda hediye yok: düğme çıkmaz. */
  let var_ = $state(false);
  /** Elde tutulan hediye: gideceği yere tıklanması bekleniyor. */
  let elde = $state<(typeof IKRAMLAR)[number] | null>(null);
  let imlec = $state<{ x: number; y: number } | null>(null);
  let duyuru = $state<{ no: number; tur: IkramTuru; kimden: string; yazi: string } | null>(null);
  let kok: HTMLElement | undefined = $state();
  let sil: ReturnType<typeof setTimeout> | undefined;
  let no = 0;
  const ben = $derived(sosyal.ben?.id ?? "");
  const digerleri = $derived(oturan.filter((x) => x?.kullanici && x.kullanici !== ben) as { kullanici: string; ad: string }[]);

  function koy(kisiler: string[], tur: IkramTuru, kimden: string, kalan: number) {
    const bitis = Date.now() + kalan;
    masada.ikram = { ...masada.ikram, ...Object.fromEntries(kisiler.map((k) => [k, { tur, kimden, bitis }])) };
  }
  async function yukle(oy: string, masa: number) {
    try {
      const v = await istek<{ ikramlar: { kisi: string; ikram: IkramTuru; kimden: string; kalan: number }[] }>("GET", `/api/salon/ikram?oyun=${oy}&id=${masa}`);
      masada.ikram = {};
      for (const x of v.ikramlar) koy([x.kisi], x.ikram, x.kimden, x.kalan);
      var_ = true;
    } catch {
      var_ = false;
    }
  }
  $effect(() => {
    void yukle(oyun, id);
  });

  const koltuk = (kisi: string) => document.querySelector<HTMLElement>(`.sahne-tam [data-koltuk="${CSS.escape(kisi)}"]`);
  /** Koltuktaki resim: hediye oradan kalkar, oraya varır. */
  const resmi = (kisi: string) => koltuk(kisi)?.querySelector<HTMLElement>(`[data-kisi="${CSS.escape(kisi)}"]`) ?? koltuk(kisi);
  function sec(x: (typeof IKRAMLAR)[number], e: MouseEvent) {
    acik = false;
    elde = x;
    imlec = e.detail ? { x: e.clientX, y: e.clientY } : null;
    // Küçük pencerede yan paneldeki oyuncular aşağıda kalmış olabilir.
    const k = koltuk(digerleri[0]?.kullanici ?? ben);
    const r = k?.getBoundingClientRect();
    if (r && (r.bottom < 40 || r.top > innerHeight - 40)) k?.scrollIntoView({ block: "center", behavior: "smooth" });
  }
  // Seçim sürerken koltuklar aydınlanır ve tıklama oyuna değil hediyeye gider.
  $effect(() => {
    if (!elde) return;
    document.body.classList.add("hediye-sec");
    return () => document.body.classList.remove("hediye-sec");
  });

  async function gonder(kisi: string | null) {
    const x = elde;
    if (mesgul || !x) return;
    elde = null;
    mesgul = true;
    try {
      const v = await istek<{ altin: number }>("POST", "/api/salon/ikram", { oyun, id, ikram: x.tur, ...(kisi === null ? {} : { kime: kisi }) });
      altin = v.altin;
    } catch (e) {
      notify(String((e as Error).message ?? e), "coin");
    } finally {
      mesgul = false;
    }
  }

  /** Bardak gönderenin yerinden alanın yerine uçar; varınca yerine konur. */
  let ucan = $state<{ no: number; tur: IkramTuru; x: number; y: number; dx: number; dy: number }[]>([]);
  async function ucur(tur: IkramTuru, kimden: string, alan: string, vardi: () => void) {
    const a = (resmi(kimden) ?? kok)?.getBoundingClientRect();
    const b = (document.querySelector(`.sahne-tam [data-hediye="${CSS.escape(alan)}"]`) ?? resmi(alan))?.getBoundingClientRect();
    if (kimden === alan || !a || !b || !a.width || !b.width || document.hidden) return vardi();
    const n = ++no;
    const x = a.left + a.width / 2;
    const y = a.top + a.height / 2;
    ucan = [...ucan, { no: n, tur, x, y, dx: b.left + b.width / 2 - x, dy: b.top + b.height / 2 - y }];
    await tick();
    setTimeout(() => {
      ucan = ucan.filter((u) => u.no !== n);
      vardi();
    }, 850);
  }

  function yaz(kimden: string, ad: string, kisiler: string[], tur: string) {
    const ne = ikramAdi(tur).toLocaleLowerCase("tr");
    if (kisiler.length === 1 && kisiler[0] === kimden) return `kendine ${ne} aldı`;
    const adlar = kisiler.map((k) => (k === ben ? "sana" : kime(oturan.find((x) => x?.kullanici === k)?.ad ?? "bir oyuncu")));
    const digeri = oturan.filter((x) => x?.kullanici && x.kullanici !== kimden).length;
    return `${kisiler.length > 1 && kisiler.length >= digeri ? "herkese" : adlar.join(" ve ")} ${ne} gönderdi`;
  }

  onMount(() => {
    const dinle = (v: Record<string, unknown>) => {
      if (v.tip !== "ikram" || v.oyun !== oyun || v.masa !== id) return;
      const kisiler = v.kime as string[];
      const tur = v.ikram as IkramTuru;
      const [kimden, ad] = [String(v.kimden), String(v.ad)];
      for (const k of kisiler) void ucur(tur, kimden, k, () => koy([k], tur, ad, Number(v.kalan)));
      ses("bardak", kimden === kisiler[0] ? 0 : 800);
      duyuru = { no: ++no, tur, kimden: ad, yazi: yaz(kimden, ad, kisiler, tur) };
      clearTimeout(sil);
      sil = setTimeout(() => (duyuru = null), 6000);
    };
    wsEk.add(dinle);
    const t = setInterval(() => {
      const s = Date.now();
      const l = Object.entries(masada.ikram);
      if (l.some(([, x]) => x.bitis <= s)) masada.ikram = Object.fromEntries(l.filter(([, x]) => x.bitis > s));
    }, 10_000);
    return () => {
      wsEk.delete(dinle);
      clearInterval(t);
      clearTimeout(sil);
      masada.ikram = {};
    };
  });

  /** Uçan bardak ve yazı oyun sahnesinin üstünde, kendi katmanında. */
  function disari(node: HTMLElement) {
    (document.getElementById("app") ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }
  function tus(e: KeyboardEvent) {
    if (e.key !== "Escape" || (!acik && !elde)) return;
    e.preventDefault();
    e.stopPropagation();
    acik = false;
    elde = null;
  }
  const hedefi = (e: Event) => (elde ? (e.target as Element).closest?.<HTMLElement>("[data-koltuk]") : null);
  function bas(e: PointerEvent) {
    if (acik && !kok?.contains(e.target as Node)) acik = false;
    if (hedefi(e)) e.stopPropagation();
  }
  function tikla(e: MouseEvent) {
    const h = hedefi(e);
    if (!h) return;
    e.preventDefault();
    e.stopPropagation();
    void gonder(h.dataset.koltuk!);
  }
  function sagTik(e: MouseEvent) {
    if (!elde) return;
    e.preventDefault();
    elde = null;
  }
</script>

<svelte:window onkeydowncapture={tus} onpointerdowncapture={bas} onclickcapture={tikla} oncontextmenucapture={sagTik} onpointermove={(e) => elde && (imlec = { x: e.clientX, y: e.clientY })} />

{#if var_}
  <span class="kok" bind:this={kok}>
    <button class="btn ghost sm ac" aria-expanded={acik} title="Masadakilere çay, kahve, lokum gönder" onclick={() => ((acik = !acik), (elde = null))}><IkramSimge tur="cay" boy={20} /><span>Hediyeler</span></button>
    {#if acik}
      <div class="pan" role="dialog" aria-label="Hediyeler" transition:fly={{ y: -6, duration: 140 }}>
        <p>Hediyeyi seç, sonra oyuncunun yerine tıkla</p>
        <div class="liste">
          {#each IKRAMLAR as x (x.tur)}
            <button disabled={mesgul || altin < x.altin} title={altin < x.altin ? "Altının yetmiyor" : ""} onclick={(e) => sec(x, e)}>
              <IkramSimge tur={x.tur} boy={46} /><b>{x.ad}</b><small>{x.altin.toLocaleString("tr-TR")} altın</small>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </span>
{/if}

<div class="hediye-kat" use:disari>
  {#if elde}
    <div class="serit sec" role="status" transition:fly={{ y: -10, duration: 160 }}>
      <IkramSimge tur={elde.tur} boy={30} /><span><b>{elde.ad} kime?</b> Oyuncunun yerine tıkla</span>
      {#if digerleri.length > 1}{@const tutar = elde.altin * digerleri.length}<button class="btn sm" disabled={altin < tutar} title={altin < tutar ? "Altının yetmiyor" : ""} onclick={() => gonder(null)}>Herkese · {tutar.toLocaleString("tr-TR")} altın</button>{/if}
      <button class="btn ghost sm" onclick={() => (elde = null)}><Icon name="x" size={14} />Vazgeç</button>
    </div>
    {#if imlec}<span class="imlec" style:transform="translate({imlec.x + 10}px, {imlec.y + 8}px)"><IkramSimge tur={elde.tur} boy={34} /></span>{/if}
  {:else if duyuru}
    {#key duyuru.no}<div class="serit" role="status" transition:fly={{ y: -10, duration: 200 }}><IkramSimge tur={duyuru.tur} boy={30} /><span><b>{duyuru.kimden}</b> {duyuru.yazi}</span></div>{/key}
  {/if}
  {#each ucan as u (u.no)}<span class="ucan" style="left:{u.x}px;top:{u.y}px;--dx:{u.dx}px;--dy:{u.dy}px"><span><IkramSimge tur={u.tur} boy={48} /></span></span>{/each}
</div>

<style>
  .kok { position: relative; }
  .ac { padding-block: 5px; }
  .pan { position: absolute; top: calc(100% + 8px); right: 0; z-index: 20; width: 340px; padding: 12px; border-radius: 16px; border: 1px solid rgba(227, 194, 112, 0.4); background: linear-gradient(180deg, #221e18, #141312); box-shadow: 0 20px 48px rgba(0, 0, 0, 0.6); }
  .pan p { margin: 0 2px 10px; font-size: 13px; color: var(--muted); }
  .liste { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .liste button { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 9px 4px; border-radius: 14px; color: #f6f1e4; border: 1px solid var(--line-2); background: rgba(255, 255, 255, 0.04); transition: transform 0.13s, border-color 0.13s, background 0.13s; }
  .liste button:hover:not(:disabled) { border-color: var(--gold); background: rgba(227, 194, 112, 0.12); transform: translateY(-2px); }
  .liste button:disabled { opacity: 0.45; }
  .liste b { font-size: 14px; }
  .liste small { font-size: 12px; color: var(--gold-glow); }

  .hediye-kat { position: fixed; inset: 0; z-index: 900; pointer-events: none; }
  .serit { position: absolute; left: 0; right: 0; top: 7px; width: fit-content; max-width: calc(100% - 24px); margin-inline: auto; display: flex; align-items: center; gap: 10px; padding: 7px 20px 7px 12px; border-radius: 999px; font-size: 15px; color: #f8efd8; background: rgba(22, 17, 12, 0.96); border: 1px solid rgba(227, 194, 112, 0.6); box-shadow: 0 14px 34px rgba(0, 0, 0, 0.55); }
  .serit b { color: var(--gold-glow); }
  .serit.sec { padding-right: 8px; pointer-events: auto; }
  .imlec { position: absolute; left: 0; top: 0; filter: drop-shadow(0 4px 6px rgba(0, 0, 0, 0.6)); }
  .ucan { position: absolute; animation: git 0.85s cubic-bezier(0.45, 0, 0.3, 1) both; }
  .ucan span { display: block; margin: -24px 0 0 -24px; filter: drop-shadow(0 10px 10px rgba(0, 0, 0, 0.5)); animation: yuksel 0.85s ease-in-out both; }
  @keyframes git { to { transform: translate(var(--dx), var(--dy)); } }
  @keyframes yuksel { 50% { transform: translateY(-46px) scale(1.35); } }

  :global(body.hediye-sec [data-koltuk]) { cursor: pointer; outline: 2px dashed var(--gold-glow); outline-offset: 4px; }
  :global(body.hediye-sec [data-koltuk]:hover) { outline-style: solid; outline-width: 3px; filter: brightness(1.18); }
  :global(body.hediye-sec [data-koltuk] *) { pointer-events: none !important; }
</style>
