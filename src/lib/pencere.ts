// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Açılan pencerelerin ortak davranışı: Esc yalnız en üsttekini kapatır, Tab pencerenin içinde döner, pencere
// kapanınca odak onu açan düğmeye geri gelir. Karartılmış arka plana konur: <div class="back" use:pencere={kapat}>
import type { Action } from "svelte/action";

const acik: { node: HTMLElement; kapat: () => void }[] = [];
const ODAK = 'button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [contenteditable="true"], [tabindex]:not([tabindex="-1"])';

function tus(e: KeyboardEvent) {
  const ust = acik.at(-1);
  if (!ust || e.defaultPrevented || e.isComposing) return;
  if (e.key === "Escape") {
    e.preventDefault();
    ust.kapat();
  } else if (e.key === "Tab") {
    const l = [...ust.node.querySelectorAll<HTMLElement>(ODAK)].filter((x) => x.checkVisibility());
    const simdi = document.activeElement as HTMLElement | null;
    // Pencerenin üstünde açılan başka bir şeydeyse (arama gibi) karışılmaz.
    if (!l.length || (simdi && simdi !== document.body && !ust.node.contains(simdi))) return;
    const n = simdi ? l.indexOf(simdi) : -1;
    if (e.shiftKey ? n <= 0 : n === l.length - 1) {
      e.preventDefault();
      l.at(e.shiftKey ? -1 : 0)?.focus();
    }
  }
}

export const pencere: Action<HTMLElement, () => void> = (node, kapat) => {
  const onceki = document.activeElement as HTMLElement | null;
  const ben = { node, kapat };
  if (!acik.length) window.addEventListener("keydown", tus);
  acik.push(ben);
  // `data-odak` konan alan yazmaya hazır gelir; yoksa pencerenin kendisi.
  queueMicrotask(() => {
    if (!node.isConnected || node.contains(document.activeElement)) return;
    const ic = node.querySelector<HTMLElement>('[role="dialog"]') ?? (node.firstElementChild as HTMLElement | null);
    if (ic && !ic.hasAttribute("tabindex")) ic.tabIndex = -1;
    if (ic) ic.style.outline = "none";
    (node.querySelector<HTMLElement>("[data-odak]") ?? ic)?.focus({ preventScroll: true });
  });
  return {
    update: (k) => void (ben.kapat = k),
    destroy: () => {
      acik.splice(acik.indexOf(ben), 1);
      if (!acik.length) window.removeEventListener("keydown", tus);
      const a = document.activeElement;
      if (onceki?.isConnected && (!a || a === document.body || node.contains(a))) onceki.focus({ preventScroll: true });
    },
  };
};
