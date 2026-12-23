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

/** 31 Aralık'ta gece yarısına kalan süre: "3 sa 12 dk", son 10 dakikada "09:58". */
export function kalanSure(t: number): string {
  const d = new Date(t);
  const sn = Math.max(0, Math.ceil((new Date(d.getFullYear() + 1, 0, 1).getTime() - t) / 1000));
  if (sn <= 600) return `${String(Math.floor(sn / 60)).padStart(2, "0")}:${String(sn % 60).padStart(2, "0")}`;
  const dk = Math.ceil(sn / 60);
  return dk >= 60 ? `${Math.floor(dk / 60)} sa${dk % 60 ? ` ${dk % 60} dk` : ""}` : `${dk} dk`;
}
/** Havai fişek gecesi: 31 Aralık 20.00 – 1 Ocak 06.00. */
export const fisekli = (t: number) => {
  const d = new Date(t);
  return (d.getMonth() === 11 && d.getDate() === 31 && d.getHours() >= 20) || (d.getMonth() === 0 && d.getDate() === 1 && d.getHours() < 6);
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
