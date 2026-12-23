// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Bir dosyayı başka bir araca gönderme (ör. Klipler → Fotoğraf düzenleyici / Sticker / Dönüştürücü).
// Gönderen `handOff` ile bırakır ve o ekrana gider; açılan ekran `takeHandoff` ile alır.

export type Handoff = {
  to: "edit" | "sticker" | "collage" | "sayfa" | "convert" | "audio" | "belge";
  path?: string;
  /** Birden çok dosya (path ilkidir). */
  paths?: string[];
  /** İstenen hedef biçim (ör. "mp3", "docx"). */
  target?: string;
  /** Hazır resim (ör. videodan alınan kare). */
  bitmap?: ImageBitmap;
  name?: string;
  /** Video için başlangıç saniyesi (Sticker). */
  start?: number;
  /** Videonun içindeki tek bir ses izi (Ses düzenleyici). */
  iz?: number;
};

let pending: Handoff | null = null;

export function handOff(h: Handoff): void {
  pending = h;
}

/** Bu ekrana ait bekleyen gönderim varsa verir ve siler. */
export function takeHandoff(...to: Handoff["to"][]): Handoff | null {
  if (!pending || !to.includes(pending.to)) return null;
  const h = pending;
  pending = null;
  return h;
}
