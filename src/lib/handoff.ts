// Bir dosyayı başka bir araca gönderme (ör. Kliplerim → Fotoğraf düzenleyici / Sticker / Dönüştürücü).
// Gönderen `handOff` ile bırakır ve o ekrana gider; açılan ekran `takeHandoff` ile alır.

export type Handoff = {
  to: "edit" | "sticker" | "convert" | "audio";
  path?: string;
  /** Hazır resim (ör. videodan alınan kare). */
  bitmap?: ImageBitmap;
  name?: string;
  /** Video için başlangıç saniyesi (Sticker). */
  start?: number;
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
