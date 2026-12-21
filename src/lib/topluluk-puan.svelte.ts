// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Topluluk puanları (GMID sunucusu): herkesin paylaştığı puanlardan ortalama. Arşiv kartlarındaki rozet ve
// ayrıntıdaki "Topluluk" kutusu buradan okur. Liste 2 dakikada bir yenilenir.
import { istek, sosyal, type Kisi } from "./social.svelte";

export interface ToplulukOzet {
  ort: number;
  sayi: number;
}
export interface ToplulukAyrinti {
  ad: string;
  ort: number | null;
  sayi: number;
  dagilim: number[];
  kisiler: { kisi: Kisi; puan: number | null; yorum: string | null; durum: string | null; zaman: number }[];
}

export const topluluk = $state({ puanlar: {} as Record<string, ToplulukOzet>, zaman: 0 });

export async function toplulukYukle(zorla = false) {
  if (!sosyal.anahtar) return;
  if (!zorla && Date.now() - topluluk.zaman < 120_000) return;
  topluluk.zaman = Date.now();
  try {
    topluluk.puanlar = (await istek<{ puanlar: Record<string, ToplulukOzet> }>("GET", "/api/topluluk/puanlar")).puanlar;
  } catch {
    /* sunucu eski ya da kapalı: rozet görünmez */
  }
}

export async function toplulukAyrinti(anahtar: string): Promise<ToplulukAyrinti | null> {
  if (!sosyal.anahtar) return null;
  try {
    return await istek<ToplulukAyrinti>("GET", `/api/topluluk/puan?anahtar=${encodeURIComponent(anahtar)}`);
  } catch {
    return null;
  }
}
