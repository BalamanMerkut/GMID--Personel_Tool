<!-- Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE. -->
<script lang="ts" generics="T">
  // Uzun listeler: yalnız ekranda görünen satırlar (ve biraz üstü/altı) çizilir; 900 şarkıda da 20 satır varmış gibi
  // akıcı kayar. Bütün satırlar aynı yükseklikte olmalı; yükseklik ilk satırdan ölçülür. `enAz` verilirse kart ızgarası.
  import { untrack, type Snippet } from "svelte";

  let {
    ogeler,
    anahtar,
    satir,
    enAz = 0,
    bosluk = 0,
    satirBosluk = bosluk,
    esik = 60,
    rol = undefined,
    children,
  }: {
    ogeler: T[];
    anahtar: (t: T, i: number) => string | number;
    /** Tahmini satır yüksekliği (ilk çizimden sonra ölçülenle değişir). */
    satir: number;
    /** Izgarada bir kartın en az genişliği; 0 ise tek sütun. */
    enAz?: number;
    bosluk?: number;
    satirBosluk?: number;
    /** Bu kadar ya da daha az öğe varsa hepsi çizilir. */
    esik?: number;
    rol?: string;
    children: Snippet<[T, number]>;
  } = $props();

  /** Görünenin üstünde ve altında hazır bekleyen satır sayısı. */
  const TAMPON = 5;
  /** Pencere bu kadar satırda bir kayar (her karede yeniden çizilmesin; çift olunca satır renkleri de şaşmaz). */
  const ADIM = 4;

  let dis: HTMLDivElement | undefined = $state();
  let ic: HTMLDivElement | undefined = $state();
  let kok: HTMLElement | null = null;
  let genislik = $state(0);
  let olculen = $state(0);
  let bas = $state(0);
  let son = $state(0);

  const sutun = $derived(enAz && genislik ? Math.max(1, Math.floor((genislik + bosluk) / (Math.min(enAz, genislik) + bosluk))) : 1);
  const hepsi = $derived(ogeler.length <= esik);
  const adim = $derived((olculen || satir) + satirBosluk);
  const satirlar = $derived(Math.ceil(ogeler.length / sutun));
  const ilk = $derived(hepsi ? 0 : Math.min(bas, Math.max(0, satirlar - 1)) * sutun);
  const gorunen = $derived(hepsi ? ogeler : ogeler.slice(ilk, Math.max(son, bas + ADIM) * sutun));

  function kokBul(el: HTMLElement): HTMLElement | null {
    for (let p = el.parentElement; p; p = p.parentElement) if (/auto|scroll/.test(getComputedStyle(p).overflowY)) return p;
    return null;
  }

  function hesapla() {
    if (!dis || hepsi) return;
    const r = dis.getBoundingClientRect();
    const k = kok?.getBoundingClientRect();
    const ust = (k?.top ?? 0) - r.top;
    const alt = (k?.bottom ?? innerHeight) - r.top;
    const b = Math.floor((Math.floor(ust / adim) - TAMPON) / ADIM) * ADIM;
    const s = Math.ceil((Math.ceil(alt / adim) + TAMPON) / ADIM) * ADIM;
    bas = Math.min(Math.max(0, b), Math.max(0, satirlar - 1));
    son = Math.min(satirlar, Math.max(0, s));
  }

  $effect(() => {
    if (!dis) return;
    kok = kokBul(dis);
    const hedef: HTMLElement | Window = kok ?? window;
    const kaydi = () => hesapla();
    hedef.addEventListener("scroll", kaydi, { passive: true });
    const ro = new ResizeObserver(() => {
      if (dis) genislik = dis.clientWidth;
      hesapla();
    });
    ro.observe(dis);
    // Üstteki içerik açılıp kapanınca listenin yeri değişir.
    if (kok?.firstElementChild) ro.observe(kok.firstElementChild);
    if (kok) ro.observe(kok);
    return () => {
      hedef.removeEventListener("scroll", kaydi);
      ro.disconnect();
    };
  });

  // Öğe sayısı, sütun ya da yükseklik değişince pencere yeniden hesaplanır.
  $effect(() => {
    void [satirlar, adim, hepsi];
    untrack(hesapla);
  });

  // Gerçek satır yüksekliği (küsuratıyla) ilk karttan ölçülür.
  $effect(() => {
    void [gorunen, sutun, genislik];
    const h = ic?.firstElementChild?.getBoundingClientRect().height ?? 0;
    if (h > 0 && Math.abs(h - untrack(() => olculen)) > 0.25) olculen = h;
  });

  /** Öğeyi görünür yere getirir (ör. oynatıcıdaki sırada çalan şarkı). */
  export function kaydir(i: number, ortala = true) {
    if (!dis || i < 0) return;
    const k = kok ?? document.documentElement;
    const y = dis.getBoundingClientRect().top - k.getBoundingClientRect().top + k.scrollTop + Math.floor(i / sutun) * adim;
    if (!ortala && y >= k.scrollTop && y + adim <= k.scrollTop + k.clientHeight) return;
    k.scrollTop = Math.max(0, y - (k.clientHeight - adim) / 2);
    hesapla();
  }
</script>

<div bind:this={dis} class="sanal" class:tam={hepsi} role={rol} style:height={hepsi ? null : `${Math.max(0, satirlar * adim - satirBosluk)}px`}>
  <div
    bind:this={ic}
    class="ic"
    role={rol ? "presentation" : undefined}
    style:top={hepsi ? null : `${(ilk / sutun) * adim}px`}
    style:grid-template-columns="repeat({sutun}, minmax(0, 1fr))"
    style:gap="{satirBosluk}px {bosluk}px"
  >
    {#each gorunen as o, i (anahtar(o, ilk + i))}{@render children(o, ilk + i)}{/each}
  </div>
</div>

<style>
  .sanal { position: relative; min-width: 0; flex: none; }
  .ic { position: absolute; left: 0; right: 0; display: grid; }
  .tam .ic { position: relative; }
</style>
