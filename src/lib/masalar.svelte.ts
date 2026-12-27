// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Altın Salonu'nun bütün açık masaları (poker, okey, tavla, rulet, emlak) tek listede: oyun menüsü ve Giriş Salonu gösterir.
import { oturulur } from "./salon-masa.svelte";
import type { LobiOda, OdaOyunu } from "./salon-oda";
import { istek, sosyal } from "./social.svelte";

export type MasaOyunu = OdaOyunu | "poker";
export type AcikMasa = LobiOda & { oyun: MasaOyunu };

export const MASA_ADI: Record<MasaOyunu, string> = { poker: "Poker", okey: "Okey", okey101: "101 Okey", tavla: "Tavla", rulet: "Rulet", emlak: "Emlak", bjmasa: "Blackjack", kazik: "Dost Kazığı", satranc: "Satranç", dama: "Dama" };

export const masalar = $state<{ liste: AcikMasa[] }>({ liste: [] });

export async function masalariYukle(): Promise<void> {
  if (!sosyal.anahtar || sosyal.ulasilamiyor) return void (masalar.liste = []);
  try {
    masalar.liste = (await istek<{ masalar: AcikMasa[] }>("GET", "/api/salon/masalar")).masalar;
  } catch {
    // Eski sunucuda bu liste yok: masalar yalnız oyunun içinde görünür.
    masalar.liste = [];
  }
}

export const masaBos = (m: AcikMasa) => m.koltuklar.filter((k) => !k).length;
/** Şimdi oturulabilir mi (sürmekte olan okey ve emlak masasına oturulmaz). */
export const masaAcik = (m: AcikMasa) => (m.oyun === "poker" ? m.koltuklar.some((k) => !k) : oturulur(m.oyun, m));
export const masadaMi = (m: AcikMasa, kisi: string | undefined) => !!kisi && m.koltuklar.some((k) => k?.kullanici === kisi);
