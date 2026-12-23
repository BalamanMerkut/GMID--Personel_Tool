// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Giriş Salonu'ndaki "oyun sonu" kartı: son oturumun özeti (süre, bu hafta, arka arkaya gün, rekor, o sıradaki klipler).
import type { Clip, Game, PlaySession } from "./types";

const DK = 60_000;
const GUN = 86_400_000;
/** Kısa kopmalar (çökme, yeniden başlatma) aynı oturumdur. */
const ARA = 10 * DK;
/** Bundan kısa oturum kart olmaz; bundan eskisi gösterilmez. */
const EN_AZ = 10 * DK;
const TAZE = 12 * 3_600_000;
/** Rekor ve gün sayımı için bakılan geçmiş. */
export const GECMIS = 60 * GUN;

export interface OyunSonu {
  /** Kartı kapatınca saklanan kimlik. */
  id: string;
  oyun: Game;
  bas: number;
  son: number;
  sure: number;
  /** Bu oyunda son 7 gün. */
  hafta: number;
  /** Kaç gündür arka arkaya oynanıyor (bu oturumun günü dahil). */
  gun: number;
  /** Son iki ayın en uzun oturumu (karşılaştıracak en az üç oturum varsa). */
  rekor: boolean;
  klipler: Clip[];
}

const gunu = (t: number) => {
  const d = new Date(t);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
};

export function oyunSonu(oturumlar: PlaySession[], oyunlar: Game[], klipler: Clip[], simdi: number): OyunSonu | null {
  if (oyunlar.some((g) => g.runningSince)) return null;
  const bitenler = oturumlar.filter((s) => s.endedAt !== null).sort((a, b) => b.endedAt! - a.endedAt!);
  const ilk = bitenler[0];
  const oyun = ilk && oyunlar.find((g) => g.id === ilk.gameId && !g.hidden);
  if (!oyun || simdi - ilk.endedAt! > TAZE) return null;

  // Aynı oyunun birbirine yakın parçaları tek oturum sayılır.
  const birlesik: { id: string; bas: number; son: number; sure: number }[] = [];
  for (const s of bitenler.filter((s) => s.gameId === oyun.id)) {
    const o = birlesik.at(-1);
    if (o && o.bas - s.endedAt! <= ARA) {
      o.bas = Math.min(o.bas, s.startedAt);
      // Üst üste binen kayıtlar süreyi geçen zamandan uzun göstermesin.
      o.sure = Math.min(o.sure + s.seconds * 1000, o.son - o.bas);
    } else birlesik.push({ id: s.id, bas: s.startedAt, son: s.endedAt!, sure: s.seconds * 1000 });
  }
  const o = birlesik[0];
  if (o.sure < EN_AZ) return null;

  const gunler = new Set(birlesik.flatMap((x) => [gunu(x.bas).getTime(), gunu(x.son).getTime()]));
  let gun = 0;
  for (const g = gunu(o.bas); gunler.has(g.getTime()); g.setDate(g.getDate() - 1)) gun++;

  return {
    id: o.id,
    oyun,
    bas: o.bas,
    son: o.son,
    sure: o.sure,
    hafta: birlesik.filter((x) => x.son > simdi - 7 * GUN).reduce((t, x) => t + x.sure, 0),
    gun,
    rekor: birlesik.length > 3 && birlesik.slice(1).every((x) => x.sure < o.sure),
    klipler: klipler.filter((k) => k.createdAt >= o.bas && k.createdAt <= o.son + 2 * DK && (!k.gameId || k.gameId === oyun.id)).sort((a, b) => b.createdAt - a.createdAt),
  };
}
