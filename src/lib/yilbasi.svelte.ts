// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Yılbaşı süsleri: 15 Aralık – 6 Ocak arası kendiliğinden açılır, 7 Ocak'ta kalkar; Ayarlar → Görünüm'den kapatılır.
import { getJson, setJson } from "./settings.svelte";

const KEY = "ui.yilbasi";
export const yilbasi = $state({ acik: true, bugun: Date.now() });

/** Mevsimi mi (kapatma anahtarı yalnız bu günlerde görünür). */
export const mevsim = () => {
  const d = new Date(yilbasi.bugun);
  const [a, g] = [d.getMonth(), d.getDate()];
  return (a === 11 && g >= 15) || (a === 0 && g <= 6);
};
export const suslu = () => yilbasi.acik && mevsim();

/** Yeni yıla kalan gün (31 Aralık'ta 1); girildiyse 0. */
export function kalanGun(): number {
  const d = new Date(yilbasi.bugun);
  if (d.getMonth() === 0) return 0;
  return Math.round((new Date(d.getFullYear() + 1, 0, 1).getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 86_400_000);
}
export const yeniYil = () => {
  const d = new Date(yilbasi.bugun);
  return d.getFullYear() + (d.getMonth() === 11 ? 1 : 0);
};
/** Hediye günü: 31 Aralık ve 1 Ocak. */
export const hediyeGunu = () => {
  const d = new Date(yilbasi.bugun);
  return (d.getMonth() === 11 && d.getDate() === 31) || (d.getMonth() === 0 && d.getDate() === 1);
};

export function yilbasiYukle() {
  yilbasi.acik = getJson(KEY, true);
  // Uygulama günlerce açık kalabilir: gün dönünce süsler gelsin / gitsin.
  setInterval(() => (yilbasi.bugun = Date.now()), 60_000);
}
export function yilbasiAc(v: boolean) {
  yilbasi.acik = v;
  void setJson(KEY, v).catch(() => {});
}
