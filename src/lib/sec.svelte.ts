// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Birlikte seç: "Bu akşam ne oynasak?" ve "Birlikte ne izlesek?". Arkadaşları çağır, ortak listeden oy verin, kazanan
// açılsın. Listem yalnız katıldığım oylamaya gider (sunucuda bellekte, en çok 3 saat).
import { api } from "./api";
import { disaridaysaGoster, istek, paylasilanKapak, sosyal, wsEk, type Kisi } from "./social.svelte";
import { notify } from "./toast.svelte";

export type SecTuru = "oyun" | "film";
export interface Aday {
  anahtar: string;
  ad: string;
  kapak: string | null;
  yil: number | null;
  kimde: string[];
  oylar: string[];
}
export interface Secim {
  id: string;
  tur: SecTuru;
  acan: string;
  zaman: number;
  kisiler: { kisi: Kisi; katildi: boolean; listesi: boolean }[];
  adaylar: Aday[];
  sonuc: { anahtar: string; kura: boolean } | null;
}
export const OY_HAKKI = 3;
export const SEC_AD: Record<SecTuru, string> = { oyun: "Bu akşam ne oynasak?", film: "Birlikte ne izlesek?" };

export const sec = $state({
  /** Açık pencere: kurma ekranı (`kur`) ya da bir oylama (`id`). */
  kur: null as SecTuru | null,
  id: null as string | null,
  secimler: {} as Record<string, Secim>,
  /** İstek sürüyor (düğmeler bekler). */
  mesgul: false,
});

const ben = () => sosyal.ben?.id ?? "";
export const katildimMi = (s: Secim) => s.kisiler.some((k) => k.kisi.id === ben() && k.katildi);
export const acanAdi = (s: Secim) => s.kisiler.find((k) => k.kisi.id === s.acan)?.kisi.ad ?? "";
/** Çağrıldım ama daha katılmadım. */
export const bekleyenDavetler = () => Object.values(sec.secimler).filter((s) => !s.sonuc && !katildimMi(s));

const hata = (e: unknown) => notify(e instanceof Error ? e.message : String(e), "info");

function yaz(s: Secim) {
  sec.secimler = { ...sec.secimler, [s.id]: s };
}
function dusur(id: string) {
  const acikti = sec.id === id;
  const { [id]: _, ...kalan } = sec.secimler;
  sec.secimler = kalan;
  if (acikti) sec.id = null;
  return acikti;
}

wsEk.add((v) => {
  if (v.tip === "baglandi") return void yukle();
  if (v.tip === "cikis") return void (secKapat(), (sec.secimler = {}));
  if (v.tip !== "sec") return;
  if (v.kapandi) {
    if (dusur(String(v.kapandi)) && !sec.mesgul) notify("Oylama kapandı", "info");
    return;
  }
  const s = v.secim as Secim;
  const yeni = !sec.secimler[s.id];
  yaz(s);
  if (yeni && s.acan !== ben() && !katildimMi(s)) {
    const yazi = `${acanAdi(s)} soruyor: ${SEC_AD[s.tur]}`;
    notify(`${yazi} · zilden katıl`, s.tur === "film" ? "film" : "library");
    disaridaysaGoster(s.tur === "film" ? "film" : "library", "GMID", yazi);
  }
});

async function yukle() {
  try {
    const { secimler } = await istek<{ secimler: Secim[] }>("GET", "/api/sec");
    sec.secimler = Object.fromEntries(secimler.map((s) => [s.id, s]));
    if (sec.id && !sec.secimler[sec.id]) sec.id = null;
  } catch {
    /* eski sunucu */
  }
}

/** Oylamaya eklenecek listem: kütüphanemdeki oyunlar ya da izleneceklerim. */
async function listem(tur: SecTuru) {
  if (tur === "oyun") {
    const l = await api.games.list().catch(() => []);
    return l.filter((g) => g.inLibrary && !g.hidden).map((g) => ({ ad: g.name, kapak: paylasilanKapak(g.cover, g.steamAppid) }));
  }
  const [t, r] = await Promise.all([api.titles.list().catch(() => []), api.reviews.list("title").catch(() => [])]);
  const sirada = new Set(r.filter((x) => x.status === "watchlist").map((x) => x.subjectId));
  return t.filter((x) => sirada.has(x.id)).map((x) => ({ ad: x.name, kapak: paylasilanKapak(x.poster), yil: x.year }));
}

async function calis<T>(f: () => Promise<T>): Promise<T | undefined> {
  if (sec.mesgul) return;
  sec.mesgul = true;
  try {
    return await f();
  } catch (e) {
    hata(e);
  } finally {
    sec.mesgul = false;
  }
}

/** Kurma penceresini açar; sürmekte olan oylaman varsa ona döner. */
export function secAc(tur: SecTuru) {
  const acik = Object.values(sec.secimler).find((s) => s.tur === tur && !s.sonuc && katildimMi(s));
  sec.id = acik?.id ?? null;
  sec.kur = acik ? null : tur;
}
export function secKapat() {
  sec.id = null;
  sec.kur = null;
}

export const secBaslat = (tur: SecTuru, kisiler: string[]) =>
  calis(async () => {
    const { secim } = await istek<{ secim: Secim }>("POST", "/api/sec", { tur, kisiler, liste: await listem(tur) });
    yaz(secim);
    sec.kur = null;
    sec.id = secim.id;
  });

export const secKatil = (s: Secim) =>
  calis(async () => {
    const r = await istek<{ secim: Secim }>("POST", `/api/sec/${s.id}/katil`, { liste: await listem(s.tur) });
    yaz(r.secim);
    sec.kur = null;
    sec.id = s.id;
  });

export async function secOy(s: Secim, a: Aday) {
  const verdim = a.oylar.includes(ben());
  if (!verdim && kalanOy(s) === 0) return notify("Üç oy hakkın var; önce birini geri al", "info");
  try {
    yaz((await istek<{ secim: Secim }>("POST", `/api/sec/${s.id}/oy`, { aday: a.anahtar })).secim);
  } catch (e) {
    hata(e);
  }
}
export const kalanOy = (s: Secim) => OY_HAKKI - s.adaylar.filter((a) => a.oylar.includes(ben())).length;

export const secBitir = (s: Secim) => calis(async () => yaz((await istek<{ secim: Secim }>("POST", `/api/sec/${s.id}/bitir`)).secim));

/** Açan kapatır, çağrılan ayrılır. */
export const secCik = (s: Secim) =>
  calis(async () => {
    await istek("DELETE", `/api/sec/${s.id}`);
    dusur(s.id);
  });
