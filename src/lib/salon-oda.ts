// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Salon oyun odaları (Rulet, Okey, 101 Okey, Tavla, Emlak) için ortak sunucu çağrıları.
import { istek } from "./social.svelte";

export type OdaOyunu = "rulet" | "okey" | "okey101" | "tavla" | "emlak" | "bjmasa" | "kazik" | "satranc" | "dama";
export type LobiKoltuk = { ad: string; avatar: string | null; bot: boolean; kullanici?: string | null } | null;
/** Açık masalar listesinin bir satırı. */
export type LobiOda = { id: number; sahip: string; alt: string; durum: string; oynaniyor: boolean; koltuklar: LobiKoltuk[]; not?: string };

export type OdaCevap<T> = { id: number; oyun?: string; oda: T | null; sahip?: boolean; altin: number };

/** `bos`: kimsenin oturmadığı masanın görünümü (sunucu 0.61 ve sonrası). */
export const odaListe = <T>(oyun: string) =>
  istek<{ odalar: LobiOda[]; benim: number | null; benim_oyun: OdaOyunu | null; altin: number; bos?: T | null }>("GET", `/api/salon/oda?oyun=${oyun}`);
export const odaAc = <T>(oyun: string, ayar: Record<string, unknown> = {}) => istek<OdaCevap<T>>("POST", "/api/salon/oda", { oyun, ...ayar });
export const odaGetir = <T>(id: number) => istek<OdaCevap<T>>("GET", `/api/salon/oda/${id}`);
export const odaHamle = <T>(id: number, eylem: string, ek: Record<string, unknown> = {}) =>
  istek<OdaCevap<T>>("POST", `/api/salon/oda/${id}`, { eylem, ...ek });

/** 1500 → "1,5B", 2_000_000 → "2M" (fiş üstü için kısa). */
export function kisa(n: number): string {
  if (n >= 1_000_000) return `${+(n / 1_000_000).toFixed(1)}M`.replace(".", ",");
  if (n >= 1000) return `${+(n / 1000).toFixed(1)}B`.replace(".", ",");
  return String(n);
}
