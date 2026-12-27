// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// "Sıra sende" haberi: masadan başka ekrana ya da başka pencereye geçene sırası söylenir. Masaya dönene kadar bir kez
// söylenir, her elde tekrarlanmaz; masaya bakana hiç söylenmez (masanın kendisi zaten gösterir ve ses çıkarır).
const OYUNDA: Record<string, string> = { okey: "Okeyde", okey101: "101 Okeyde", tavla: "Tavlada", emlak: "Malikâne Emlak'ta", poker: "Pokerde", bjmasa: "Blackjack'te", kazik: "Dost Kazığı'nda", satranc: "Satrançta", dama: "Damada" };

/** Ekranda açık olan masa ("okey-12"). */
let bakilan: string | null = null;
/** Sırası söylenmiş masa; bakınca silinir. */
let soylenen: string | null = null;

/** Masa ekranı saniyede bir çağırır; `null`: masa ekranı kapandı. */
export function masadayim(masa: string | null) {
  bakilan = masa;
  if (masa === soylenen && document.hasFocus()) soylenen = null;
}

/** Söylenecekse yazısı ve masanın ekranda olup olmadığı; söylenmeyecekse `null`. */
export function siraHaberi(v: Record<string, unknown>): { yazi: string; ekranda: boolean } | null {
  const masa = `${String(v.oyun)}-${String(v.masa)}`;
  const ekranda = bakilan === masa;
  if ((ekranda && document.hasFocus()) || soylenen === masa) return null;
  soylenen = masa;
  return { yazi: `${OYUNDA[String(v.oyun)] ?? "Masada"} ${v.teklif ? "sana takas teklifi var" : "sıra sende"}`, ekranda };
}
