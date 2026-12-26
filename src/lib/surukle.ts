// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Basılı tutup sürükleyerek yer değiştirme: yan menü ve sayfa sekmeleri aynı davranır. Kısa tıklama tıklamadır;
// fare birkaç piksel kayınca sürükleme başlar, bırakınca düğmeye basılmış sayılmaz.
// Satırlar `data-surukle` taşıyan (position: relative) kapta, her biri `data-tok` kimliğiyle durur.
import type { Action } from "svelte/action";

export interface Surukle {
  id: string;
  eksen: "x" | "y";
  /** Bütün bir kategori taşınıyor: satırlar yerine `data-blok` taşıyan kutular yer değiştirir. */
  blok?: boolean;
  /** `id`, `hedef`in yerine geçer. */
  tasi: (id: string, hedef: string) => void;
  /** Sürüklenen satır; bırakılınca `null`. */
  durum: (id: string | null) => void;
}

const ESIK = 6;

export const surukle: Action<HTMLElement, Surukle | null> = (el, ayar) => {
  let a = ayar;
  function bas(e: PointerEvent) {
    const s = a;
    if (!s || e.button !== 0 || e.pointerType === "touch") return;
    const kap = el.closest<HTMLElement>("[data-surukle]");
    if (!kap) return;
    const yatay = s.eksen === "x";
    const ilk = yatay ? e.clientX : e.clientY;
    let suruyor = false;
    // `offset…` ölçüleri kayma animasyonundan etkilenmez; satırlar ileri geri titremez.
    const yer = (r: HTMLElement) => (yatay ? [r.offsetLeft, r.offsetWidth] : [r.offsetTop, r.offsetHeight]);
    const oynat = (ev: PointerEvent) => {
      const simdi = yatay ? ev.clientX : ev.clientY;
      if (!suruyor) {
        if (Math.abs(simdi - ilk) < ESIK) return;
        suruyor = true;
        s.durum(s.id);
        document.documentElement.style.cursor = "grabbing";
      }
      const k = kap.getBoundingClientRect();
      const p = yatay ? simdi - k.left + kap.scrollLeft : simdi - k.top + kap.scrollTop;
      const satirlar = [...kap.querySelectorAll<HTMLElement>(s.blok ? "[data-blok]" : "[data-tok]")];
      const kimlik = (r: HTMLElement) => (s.blok ? r.dataset.blok : r.dataset.tok)!;
      const ben = satirlar.findIndex((r) => kimlik(r) === s.id);
      let h = satirlar.findIndex((r) => p < yer(r)[0] + yer(r)[1]);
      if (h < 0) h = satirlar.length - 1;
      if (ben < 0 || h === ben || h < 0) return;
      // Yer değişince satır farenin altında kalmalı; yoksa farklı boydaki iki satır durmadan yer değiştirir.
      const [bas, boy] = yer(satirlar[h]);
      const benBoy = yer(satirlar[ben])[1];
      if (h > ben ? p < bas + boy - benBoy : p > bas + benBoy) return;
      s.tasi(s.id, kimlik(satirlar[h]));
    };
    const birak = () => {
      window.removeEventListener("pointermove", oynat);
      window.removeEventListener("pointerup", birak);
      window.removeEventListener("pointercancel", birak);
      if (!suruyor) return;
      document.documentElement.style.cursor = "";
      s.durum(null);
      const yut = (c: MouseEvent) => (c.stopPropagation(), c.preventDefault());
      window.addEventListener("click", yut, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", yut, { capture: true }), 0);
    };
    window.addEventListener("pointermove", oynat);
    window.addEventListener("pointerup", birak);
    window.addEventListener("pointercancel", birak);
  }
  el.addEventListener("pointerdown", bas);
  return {
    update: (y) => void (a = y),
    destroy: () => el.removeEventListener("pointerdown", bas),
  };
};
