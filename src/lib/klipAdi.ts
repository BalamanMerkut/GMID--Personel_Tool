// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Kaydedicilerin verdiği dosya adı ("Valorant 2026.10.11 - 12.40.00.01.DVR", "20261011181233_1") okunmaz;
// kullanıcı ad vermediyse yerine "Klip · 11 Eki 12:40" gösterilir. Dosyanın kendisine dokunulmaz.

const TARIH = /(20\d{2})[.\-_]?(\d{2})[.\-_]?(\d{2})[ _\-T]*(\d{2})[.\-_]?(\d{2})(?!\d(?!\d))/;

/** Dosya adı kaydedicinin verdiği tarihli ad mı? Öyleyse o tarih. */
function tarihi(dosya: string): Date | null {
  const m = TARIH.exec(dosya);
  if (!m) return null;
  const [y, a, g, s, d] = m.slice(1).map(Number);
  if (a < 1 || a > 12 || g < 1 || g > 31 || s > 23 || d > 59) return null;
  return new Date(y, a - 1, g, s, d);
}

export function klipAdi(baslik: string | null, dosya: string, tur: "clip" | "shot", simdi = Date.now()): string {
  // Başlık dosya adının kendisiyse (uzantı artığı farkıyla) kullanıcının verdiği ad değildir.
  if (baslik && !(tarihi(baslik) && dosya.startsWith(baslik)) && baslik !== dosya) return baslik;
  const t = tarihi(dosya);
  if (!t) return dosya;
  const gun = t.toLocaleDateString("tr-TR", { day: "numeric", month: "short", ...(t.getFullYear() !== new Date(simdi).getFullYear() && { year: "numeric" }) });
  const saat = t.toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit" });
  const ekran = / - (Ekran \d+)/.exec(dosya)?.[1];
  return `${tur === "clip" ? "Klip" : "Görüntü"} · ${gun} ${saat}${ekran ? ` · ${ekran}` : ""}`;
}
