// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
import type { IconName } from "./icons";

/** Bilginin yanındaki düğme (ör. "Masaya git"). */
export type ToastDugmesi = { ad: string; yap: () => void };

export const toast = $state({ text: "", icon: "check" as IconName, visible: false, dugme: null as ToastDugmesi | null });

let timer: ReturnType<typeof setTimeout> | undefined;

/** Sağ üstte kısa bir bilgi gösterir. Düğmesi varsa basılabilsin diye daha uzun kalır. */
export function notify(text: string, icon: IconName = "check", dugme: ToastDugmesi | null = null): void {
  toast.text = text;
  toast.icon = icon;
  toast.dugme = dugme;
  toast.visible = true;
  clearTimeout(timer);
  timer = setTimeout(() => (toast.visible = false), dugme ? 12_000 : 2400);
}
