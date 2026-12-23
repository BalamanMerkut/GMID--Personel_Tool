// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Oyunun künyesi: kim tasarladı, kim yönetti, hangi firma geliştirdi, hangi firma yayımladı.
import type { Game } from "./types";

const tek = (v: string | null) => (v ? [v] : []);
/** Listesi henüz gelmemiş eski kayıtta tek firma adı kullanılır. */
export const gelistiriciler = (g: Game) => (g.developers?.length ? g.developers : tek(g.developer));
export const yayimcilar = (g: Game) => (g.publishers?.length ? g.publishers : tek(g.publisher));
export const kisiler = (g: Game) => [...new Set([...(g.designers ?? []), ...(g.directors ?? [])])];

export const ALANLAR = [
  { id: "tasarimci", ad: "Tasarımcı", al: (g: Game) => g.designers ?? [] },
  { id: "yonetmen", ad: "Yönetmen", al: (g: Game) => g.directors ?? [] },
  { id: "gelistirici", ad: "Geliştirici", al: gelistiriciler },
  { id: "yayimci", ad: "Yayımcı", al: yayimcilar },
] as const;

/** Künyedeki bütün adlar (süzgeç ve arama için). */
export const kunyeAdlari = (g: Game) => [...new Set([...kisiler(g), ...gelistiriciler(g), ...yayimcilar(g)])];
