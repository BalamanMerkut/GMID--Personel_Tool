// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Kaçırdıkların: biten indirme, arkadaşlık isteği, ücretsiz oyun, geçen hatırlatıcı, mesaj ve davetler tek listede.
import { api } from "./api";
import { on } from "./bus";
import { dealsBadge, freeKey, wishKey } from "./dealsBadge.svelte";
import { downloads } from "./downloads.svelte";
import type { IconName } from "./icons";
import { play } from "./player.svelte";
import { getJson, setJson } from "./settings.svelte";
import { arkadasEkle, arkadasSil, bildirimYazisi, masayaGit, profilGoster, sohbetAc, sosyal, type Kisi } from "./social.svelte";
import { acanAdi, bekleyenDavetler, SEC_AD, secCik, secKatil } from "./sec.svelte";
import { notify } from "./toast.svelte";
import type { DealsSnapshot, Reminder } from "./types";

export interface ZilSatiri {
  id: string;
  /** Ne zaman oldu (ms); sıralama ve "yeni" noktası bundan. */
  t: number;
  simge: IconName;
  yazi: string;
  alt?: string;
  resim?: string | null;
  kisi?: Kisi;
  /** Cevap bekliyor: üstte durur, "Temizle" ile gitmez. */
  bekler?: boolean;
  yap?: () => void;
  dugmeler?: [string, () => void | Promise<unknown>][];
}

const GUN = 86_400_000;
const KEY = "ui.zil";
interface Kayit {
  /** Zil en son ne zaman açıldı. */
  gorulen: number;
  /** Bundan öncekiler listeden silindi. */
  temiz: number;
  /** Tek tek silinenler. */
  silinen: string[];
}
const zil = $state({ kayit: { gorulen: 0, temiz: 0, silinen: [] } as Kayit, hatirlatici: [] as Reminder[], firsat: null as DealsSnapshot | null, simdi: Date.now() });

const yaz = () => void setJson(KEY, $state.snapshot(zil.kayit));

export function zilGoruldu() {
  zil.kayit.gorulen = Date.now();
  yaz();
}
export function zilTemizle() {
  zil.kayit = { gorulen: Date.now(), temiz: Date.now(), silinen: [] };
  yaz();
}
export function zilSil(id: string) {
  zil.kayit.silinen = [...zil.kayit.silinen, id].slice(-200);
  yaz();
}

/** Uygulama açılınca bir kez; durduran işlevi döndürür. */
export function zilBaslat(): () => void {
  const k = getJson<Kayit | null>(KEY, null);
  // İlk kullanımda eskiler "kaçırılmış" sayılmaz.
  zil.kayit = k ?? { gorulen: Date.now(), temiz: Date.now() - GUN, silinen: [] };
  if (!k) yaz();
  const hatir = async () => {
    zil.simdi = Date.now();
    zil.hatirlatici = await api.reminders.list().catch(() => []);
  };
  void hatir();
  void api.deals.get().then((s) => (zil.firsat = s)).catch(() => {});
  const tik = setInterval(() => void hatir(), 30_000);
  const d = [on("reminders-changed", () => void hatir()), on("alarm-changed", () => void hatir()), on<DealsSnapshot>("deals", (s) => (zil.firsat = s))];
  return () => {
    clearInterval(tik);
    for (const x of d) void x.then((f) => f());
  };
}

const EKRAN: Record<string, string> = { sunucu: "servers", rapor: "settings/hesap" };

export function zilSatirlari(git: (ekran: string) => void): ZilSatiri[] {
  const l: ZilSatiri[] = [];
  const alt = Math.max(zil.kayit.temiz, zil.simdi - 7 * GUN);

  for (const k of sosyal.gelen)
    l.push({
      id: `istek:${k.id}`, t: 0, bekler: true, simge: "users", kisi: k, yazi: `${k.ad} arkadaşın olmak istiyor`, yap: () => profilGoster(k.id),
      dugmeler: [["Kabul et", () => arkadasEkle(k)], ["Reddet", () => arkadasSil(k)]],
    });
  for (const r of zil.hatirlatici)
    if (!r.done && r.dueAt <= zil.simdi)
      l.push({
        id: `hatir:${r.id}:${r.dueAt}`, t: r.dueAt, bekler: true, simge: "bell", yazi: r.title, alt: "Hatırlatıcının zamanı geldi", yap: () => git("reminders"),
        dugmeler: [["Yaptım", () => api.reminders.complete(r.id)], ["1 saat sonra", () => api.reminders.snooze(r.id, 60)]],
      });
  for (const [id, n] of Object.entries(sosyal.okunmamis)) {
    const k = sosyal.sohbetler.find((x) => x.id === id) ?? sosyal.arkadaslar.find((x) => x.id === id);
    if (k && n) l.push({ id: `mesaj:${id}`, t: 0, bekler: true, simge: "chat", kisi: k, yazi: `${k.ad} sana ${n === 1 ? "mesaj" : `${n} mesaj`} yazdı`, yap: () => sohbetAc(k) });
  }

  for (const s of bekleyenDavetler()) {
    const acan = s.kisiler.find((k) => k.kisi.id === s.acan)?.kisi;
    l.push({
      id: `sec:${s.id}`, t: s.zaman, bekler: true, simge: s.tur === "film" ? "film" : "library", kisi: acan, yazi: `${acanAdi(s)} soruyor: ${SEC_AD[s.tur]}`,
      alt: s.tur === "film" ? "Katılınca izlenecekler listen bu oylamada görünür" : "Katılınca oyunların bu oylamada görünür",
      dugmeler: [["Katıl", () => secKatil(s)], ["Şimdi değil", () => secCik(s)]],
    });
  }

  // Aynı kişi yeniden çağırdıysa yalnız son daveti (liste yeniden eskiye).
  const cagiran = new Set<string>();
  for (const b of sosyal.bildirimler) {
    if (b.geldi <= alt) continue;
    if (b.tur === "masa") {
      if (cagiran.has(b.kisi.id)) continue;
      cagiran.add(b.kisi.id);
      // Yeni davet üstte ve düğmeli durur; eskiyince sıradan satır olur.
      const id = `b:masa:${b.kisi.id}:${b.geldi}`;
      const git = () => masayaGit(String(b.oyun), Number(b.masa));
      const taze = zil.simdi - b.geldi < 10 * 60_000;
      l.push({ id, t: b.geldi, simge: "dice", kisi: b.kisi, yazi: bildirimYazisi("masa", b.kisi.ad, { ...b })[0], bekler: taze, yap: git, dugmeler: taze ? [["Masaya git", git], ["Şimdi değil", () => zilSil(id)]] : undefined });
      continue;
    }
    const [yazi, simge] = bildirimYazisi(b.tur, b.kisi.ad, { ...b });
    l.push({ id: `b:${b.tur}:${b.kisi.id}:${b.geldi}`, t: b.geldi, simge, kisi: b.kisi, yazi, alt: ["yorum", "anma"].includes(b.tur) && b.metin ? `“${b.metin}”` : undefined, yap: b.tur === "kabul" ? () => profilGoster(b.kisi.id) : b.tur === "rapor-cozuldu" ? undefined : ["haftanin-klibi", "sampiyon", "odul"].includes(b.tur) ? () => profilGoster(null) : () => git(EKRAN[b.tur] ?? "feed") });
  }

  const biten = downloads.list.filter((d) => d.status === "done" && d.finishedAt && d.finishedAt > alt && !zil.kayit.silinen.includes(`indi:${d.id}`)).sort((a, b) => b.finishedAt! - a.finishedAt!);
  // Çalma listesi indirince onlarca satır olmasın.
  if (biten.length > 3)
    l.push({ id: `indiler:${biten[0].id}`, t: biten[0].finishedAt!, simge: "download", yazi: `${biten.length} indirme bitti`, alt: biten[0].title, resim: biten[0].thumbnail, yap: () => git(biten[0].audioOnly ? "media" : "mvideos") });
  else
    for (const d of biten) l.push({ id: `indi:${d.id}`, t: d.finishedAt!, simge: "download", yazi: d.title, alt: d.audioOnly ? "İndi · dinlemek için tıkla" : "İndi · izlemek için tıkla", resim: d.thumbnail, yap: () => play(d, biten) });

  const ilk = (id: string) => dealsBadge.firstSeen[freeKey(id)] ?? 0;
  const bedava = (zil.firsat?.free ?? []).filter((g) => g.store !== "mobile" && ilk(g.id) > alt && !zil.kayit.silinen.includes(freeKey(g.id))).sort((a, b) => ilk(b.id) - ilk(a.id));
  if (bedava.length > 3)
    l.push({ id: `bedava:${bedava[0].id}`, t: ilk(bedava[0].id), simge: "gift", yazi: `${bedava.length} oyun şu an ücretsiz`, alt: bedava.map((g) => g.title).join(", "), resim: bedava[0].image, yap: () => git("deals") });
  else for (const g of bedava) {
    const t = ilk(g.id);
    l.push({ id: freeKey(g.id), t, simge: "gift", yazi: `${g.title} şu an ücretsiz`, alt: g.platforms, resim: g.image, yap: () => git("deals") });
  }
  for (const w of zil.firsat?.wishlist ?? []) {
    const id = wishKey(w.gameId, w.discount);
    const t = dealsBadge.firstSeen[id] ?? 0;
    if (t > alt) l.push({ id, t, simge: "gift", yazi: `${w.name} %${w.discount} indirimde`, alt: `İstek listenden · ${w.price}`, resim: w.cover, yap: () => git("deals") });
  }
  return l.filter((x) => !zil.kayit.silinen.includes(x.id)).sort((a, b) => Number(!!b.bekler) - Number(!!a.bekler) || b.t - a.t);
}

/** Zil kapalıyken üstündeki sayı: cevap bekleyenler ve son bakıştan sonra gelenler. */
export const zilSayisi = (l: ZilSatiri[]) => l.filter((x) => x.bekler || x.t > zil.kayit.gorulen).length;
export const zilGorulen = () => zil.kayit.gorulen;

export async function zilDugme(f: () => void | Promise<unknown>) {
  try {
    await f();
  } catch (e) {
    notify(e instanceof Error ? e.message : String(e), "info");
  }
}
