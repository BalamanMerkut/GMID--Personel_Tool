// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Uygulamanın tek sağ tık menüsü. Kartların "⋯" düğmesi de aynı menüyü açar; böylece ekranda az düğme durur, iş kaybolmaz.
import type { IconName } from "./icons";

export interface Is {
  ad: string;
  simge?: IconName;
  yap: () => void;
  /** Geri dönüşü olan ya da olmayan silme: ilk tıkta bu yazı çıkar, ikinci tıkta yapılır. */
  onay?: string;
  kapali?: boolean;
  secili?: boolean;
}
/** `null`: ayırıcı çizgi. */
export type Isler = (Is | null | false | undefined)[];

export const sagMenu = $state<{ acik: boolean; x: number; y: number; ustten: number; isler: (Is | null)[] }>({ acik: false, x: 0, y: 0, ustten: 0, isler: [] });

export function sagMenuAc(e: MouseEvent, isler: Isler) {
  e.preventDefault();
  e.stopPropagation();
  const el = e.currentTarget as HTMLElement | null;
  const r = el?.getBoundingClientRect();
  // Düğmeden (tık) ya da klavyeden açıldıysa öğenin altına, sağ tıkta farenin olduğu yere.
  const fareyle = e.type === "contextmenu" && (e.clientX || e.clientY);
  sagMenu.x = fareyle || !r ? e.clientX : r.left;
  sagMenu.y = fareyle || !r ? e.clientY : r.bottom + 4;
  sagMenu.ustten = fareyle || !r ? e.clientY : r.top - 4;
  sagMenu.isler = isler.filter((x): x is Is | null => x !== false && x !== undefined);
  sagMenu.acik = true;
}

export const sagMenuKapat = () => (sagMenu.acik = false);
