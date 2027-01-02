// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Topluluk: GMID sunucusuyla bağlantı. Discord ile giriş, kim çevrim içi / ne oynuyor, profil eşitleme (yalnız
// kullanıcının paylaşmayı seçtikleri), akış, özel mesajlar. GMID Tool bunlar olmadan da tam çalışır.
import { toBlob } from "./photo/io";
import { api, inTauri } from "./api";
import { on } from "./bus";
import { getJson, setJson } from "./settings.svelte";
import { ses } from "./oyunSes";
import { siraHaberi } from "./siram";
import { notify } from "./toast.svelte";
import { nav } from "./player.svelte";
import type { Game, Review, Title } from "./types";

export const VARSAYILAN_SUNUCU = "https://gmid.molayazilim.com.tr";

export interface Kisi {
  id: string;
  ad: string;
  avatar: string | null;
  cevrimici?: boolean;
  oyun?: string | null;
  son?: number;
  /** Benimle ilişkisi. */
  iliski?: "arkadas" | "giden" | "gelen" | null;
}

export interface Paylasim {
  oyunlar: boolean;
  oyunPuan: boolean;
  filmPuan: boolean;
  simdi: boolean;
}

export interface Puan {
  anahtar: string;
  tur: "game" | "movie" | "series";
  ad: string;
  kapak: string | null;
  puan: number | null;
  yorum: string | null;
  durum: string | null;
  yil: number | null;
  guncelleme: number;
  /** Film/dizide oyuncular ve yönetmenler (Discord'da /öner kişi: için). */
  kisiler?: string[];
}

export interface ProfilOyun {
  ad: string;
  kapak: string | null;
  dakika: number;
  son: number | null;
}

export interface Profil {
  oyunlar: ProfilOyun[];
  puanlar: Puan[];
}

export interface Yorum {
  id: number;
  kisi: Kisi;
  metin: string;
  zaman: number;
}

export interface Olay {
  id: number;
  kisi: Kisi;
  tur: "puan" | "oyun" | "klip" | "gonderi" | "gece" | "ozet" | "turnuva";
  veri: Partial<Puan> & {
    ad: string;
    kapak?: string | null;
    /** Klip: video adresi ("/klip/….mp4"), oyun, açıklama, süre (sn), silineceği an (ms). */
    url?: string;
    not?: string | null;
    /** Oyun gecesi: gecenin kimliği, başlangıç (ms), kişi sınırı. */
    gece?: number;
    /** Turnuva kartı: turnuvanın kimliği, boyutu, son durumu ve şampiyonu (silinse de kartta kalır). */
    turnuva?: number;
    boyut?: number;
    durum?: string;
    sampiyon?: Kisi | null;
    /** Gece kartı "oyuncu arıyorum" mu. */
    hemen?: boolean;
    zaman?: number;
    kontenjan?: number | null;
    /** Haftalık GMID özeti (sistem hesabı "gmid" yazar). */
    aktif?: number;
    gonderi?: number;
    klip_sayisi?: number;
    oyunlar?: { ad: string; kisi: number }[];
    klip?: { etkinlik: number; kisi: Kisi; begeni: number; ad: string; metin: string } | null;
    gonderi_en?: { etkinlik: number; kisi: Kisi; begeni: number; ad: string; metin: string } | null;
    baslangic?: number;
    /** Gönderi: anket (2–4 seçenek, bitiş anı; sunucu oy sayılarını ve benim oyumu ekler). */
    anket?: { secenekler: string[]; bitis: number; durum?: { oylar: number[]; benim: number | null } };
    /** Gönderi: yazı ve isteğe bağlı resim ("/resim/…"). */
    metin?: string;
    resim?: string | null;
    oyun?: string | null;
    sure?: number | null;
    bitis?: number;
  };
  zaman: number;
  begeni: number;
  begendim: boolean;
  yorumlar: Yorum[];
  /** Kaç kişi şikâyet etti (yalnız yöneticiye gösterilir). */
  sikayet?: number;
}

export type GeceDurum = "geliyor" | "belki" | "gelemem";

export interface Gece {
  id: number;
  olusturan: Kisi;
  oyun: string;
  /** Başlangıç (ms). */
  zaman: number;
  kontenjan: number | null;
  not: string | null;
  etkinlik: number | null;
  /** "Oyuncu arıyorum": şimdi oynamak için, 2 saat açık kalır. */
  hemen?: boolean;
  katilanlar: { kisi: Kisi; durum: GeceDurum }[];
}

export interface TurnuvaMac {
  tur: number;
  sira: number;
  a: Kisi | null;
  b: Kisi | null;
  kazanan: string | null;
}

export interface Turnuva {
  id: number;
  olusturan: Kisi;
  ad: string;
  oyun: string;
  boyut: number;
  durum: "kayit" | "suruyor" | "bitti";
  sampiyon: Kisi | null;
  etkinlik: number | null;
  olusturma: number;
  oyuncular: Kisi[];
  maclar: TurnuvaMac[];
}

export interface Mesaj {
  id: number;
  kimden: string;
  kime: string;
  metin: string;
  zaman: number;
  okundu: boolean;
}

export interface Konusma {
  kisi: Kisi;
  son: Mesaj;
  okunmamis: number;
}

const ANAHTAR = "social.token";
const BEN = "social.me";
const SUNUCU = "social.server";
const PAYLAS = "social.share";
const OYUN_HABERI = "social.notifyGames";

/** Arkadaşının sunucusuna davet: adres ve (varsa) tek kullanımlık giriş kodu. */
export interface Davet {
  adres: string;
  kod: string | null;
  /** Bağlanınca gidilecek masa: "tavla-5" (Discord'daki masa kartından gelindi). */
  masa: string | null;
}

/** Uygulamanın konuşmasına izin verilen adresler (tauri.conf.json'daki güvenlik kuralıyla aynı). */
export function adresUygun(a: string): boolean {
  return (
    a === VARSAYILAN_SUNUCU ||
    /^https:\/\/[a-z0-9-]+\.trycloudflare\.com$/.test(a) ||
    kalici(a) ||
    /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?$/.test(a)
  );
}
export const gecici = (a: string) => a.endsWith(".trycloudflare.com");
/** Kiralık sunucunun değişmeyen adresi: IP'sinden ücretsiz ad (`1-2-3-4.sslip.io`; sunucu/kurulum/kur.sh verir). */
export const kalici = (a: string) => /^https:\/\/\d{1,3}(-\d{1,3}){3}\.(sslip|nip)\.io$/.test(a);

/** `gmid://baglan?u=…&k=…`, `https://….trycloudflare.com/baglan#k=…` ya da yalnız adres. */
export function davetCoz(metin: string): Davet | null {
  try {
    const u = new URL(metin.trim());
    const p = new URLSearchParams(u.protocol === "gmid:" ? u.search : u.hash.slice(1));
    const adres = u.protocol === "gmid:" ? (p.get("u") ?? "") : u.origin;
    const kod = p.get("k");
    if (!adresUygun(adres) || (kod !== null && !/^[0-9a-f]{64}$/.test(kod))) return null;
    const m = p.get("m") ?? "";
    return { adres, kod, masa: /^(okey(?:101)?|tavla|rulet|emlak|bjmasa|kazik|satranc|dama|poker)-\d{1,9}$/.test(m) ? m : null };
  } catch {
    return null;
  }
}

/** Zaten bu sunucuya bağlıyız: masaya sormadan gidilir (sunucunun kendi bilgisayarı ona yerel adresle bağlanır). */
const zatenBagli = (d: Davet) => !!sosyal.anahtar && sosyal.bagli && (sosyal.sunucu === d.adres || /^http:\/\/(127\.|localhost)/.test(sosyal.sunucu));

/** Davet bağlantısını açar: zaten bağlıysa masaya gider, değilse onay penceresi çıkar. Geçersizse `false`. */
export function davetAc(metin: string): boolean {
  const d = davetCoz(metin);
  if (d?.masa && zatenBagli(d)) nav.go(`salon:${d.masa}`);
  else if (d) sosyal.davet = d;
  return !!d;
}

export async function oyunHaberiDegistir(v: boolean) {
  sosyal.oyunHaberi = v;
  await setJson(OYUN_HABERI, v);
}

export const sosyal = $state({
  sunucu: VARSAYILAN_SUNUCU,
  anahtar: null as string | null,
  ben: null as Kisi | null,
  bagli: false,
  /** Oturum açık ama sunucuya bir süredir ulaşılamıyor. */
  ulasilamiyor: false,
  /** Kopan bağlantı her geri geldiğinde artar: açık ekranlar buna bakıp kendini yeniler. */
  donus: 0,
  /** Yeni sorun raporu geldikçe artar (yönetici). */
  raporSurum: 0,
  /** Onay bekleyen davet (arkadaşının sunucusu). */
  davet: null as Davet | null,
  giriliyor: false,
  /** Çevrim içi olanlar (kimlik → kişi). */
  cevrimici: {} as Record<string, Kisi>,
  /** Okunmamış özel mesaj sayısı (kimden → sayı). */
  okunmamis: {} as Record<string, number>,
  /** Görülmemiş beğeni/yorum bildirimleri. */
  bildirim: 0,
  /** Zildeki kayıtlar, en yeni önce. */
  bildirimler: [] as BildirimKaydi[],
  /** Akış her değiştiğinde artar; ekran buna bakıp yeniler. */
  akisSurum: 0,
  /** Başkasından yeni paylaşım geldikçe artar (Twitter'daki "Yeni gönderiler"). */
  yeniGonderi: 0,
  paylas: { oyunlar: true, oyunPuan: true, filmPuan: true, simdi: true } as Paylasim,
  /** Arkadaşlar ve istekler. */
  arkadaslar: [] as Kisi[],
  gelen: [] as Kisi[],
  giden: [] as Kisi[],
  /** Profil ekranında gösterilen kişi (boşsa ben). */
  profilId: null as string | null,
  /** Arkadaş listesi paneli ve sohbet penceresi (her ekranda). */
  liste: false,
  sohbetler: [] as Kisi[],
  aktifSohbet: null as string | null,
  sohbetAcik: false,
  /** Arkadaş oyuna girince sağ altta haber ver. */
  oyunHaberi: true,
  /** Bütün üyeler (@anma önerisi ve tanıma için). */
  uyeler: [] as Kisi[],
  /** Yaklaşan oyun geceleri (kimlik → gece). */
  geceler: {} as Record<number, Gece>,
  /** Sürmekte olan ve yakında biten topluluk turnuvaları. */
  turnuvalar: {} as Record<number, Turnuva>,
  /** Yönetici: herkesin paylaşımını/yorumunu silebilir, şikâyetleri görür. */
  yonetici: false,
  /** Hesap son 3 günde kaç yerde kullanıldı (eski sunucuda 1). */
  acikYer: 1,
  /** Akış'ta seçili konu: "#etiket" ya da gündemdeki oyun/film adı (boşsa tüm akış). */
  konu: null as string | null,
});

/** Zilde duran bildirim: uygulama kapalıyken gelenleri de sunucu saklar (14 gün). */
export interface BildirimKaydi {
  id: number;
  /** Masa daveti: hangi oyun, kaçıncı masa. */
  oyun?: string;
  masa?: number;
  tur: string;
  kisi: Kisi;
  geldi: number;
  metin?: string;
  etkinlik?: number;
}

export async function bildirimleriYukle() {
  if (!sosyal.anahtar) return;
  try {
    sosyal.bildirimler = (await istek<{ bildirimler: BildirimKaydi[] }>("GET", "/api/bildirimler")).bildirimler;
  } catch {
    /* eski sunucu ya da bağlantı yok: canlı gelenler yine listede */
  }
}

/** Bir #etikete ya da gündemdeki konuya tıklanınca: Akış'ta yalnız onunla ilgili paylaşımlar. */
export function konuGoster(k: string | null) {
  sosyal.konu = k;
  nav.go("feed");
}

export const arkadasMi = (id: string) => sosyal.arkadaslar.some((k) => k.id === id);

export async function arkadaslariYukle() {
  if (!sosyal.anahtar) return;
  const r = await istek<{ arkadaslar: Kisi[]; gelen: Kisi[]; giden: Kisi[] }>("GET", "/api/arkadaslar");
  sosyal.arkadaslar = r.arkadaslar;
  sosyal.gelen = r.gelen;
  sosyal.giden = r.giden;
}

/** İstek gönderir ya da gelen isteği kabul eder. */
export async function arkadasEkle(k: Kisi) {
  const r = await istek<{ durum: string }>("POST", `/api/arkadas/${k.id}`);
  notify(r.durum === "kabul" ? `${k.ad} artık arkadaşın` : r.durum === "istek" ? `${k.ad} kişisine arkadaşlık isteği gönderildi` : `${k.ad} zaten arkadaşın`, "users");
  await arkadaslariYukle();
}

/** Arkadaşlıktan çıkarır, isteği reddeder ya da geri alır. */
export async function arkadasSil(k: Kisi) {
  await istek("DELETE", `/api/arkadas/${k.id}`);
  sosyal.sohbetler = sosyal.sohbetler.filter((x) => x.id !== k.id);
  await arkadaslariYukle();
}

export function profilGoster(id: string | null) {
  sosyal.profilId = id;
  nav.go("profile");
}

/** Sohbet penceresinde o kişinin sekmesini açar (her ekranda). */
export function sohbetAc(k: Kisi) {
  if (!sosyal.sohbetler.some((x) => x.id === k.id)) sosyal.sohbetler = [...sosyal.sohbetler, k];
  sosyal.aktifSohbet = k.id;
  sosyal.sohbetAcik = true;
}

export function sohbetKapat(id: string) {
  sosyal.sohbetler = sosyal.sohbetler.filter((x) => x.id !== id);
  if (sosyal.aktifSohbet === id) sosyal.aktifSohbet = sosyal.sohbetler.at(-1)?.id ?? null;
  if (!sosyal.sohbetler.length) sosyal.sohbetAcik = false;
}

export const toplamOkunmamis = () => Object.values(sosyal.okunmamis).reduce((a, b) => a + b, 0);

/** Sunucudaki yollar (`/resim/…`) tam adrese çevrilir. */
export function tamAdres(u: string | null | undefined): string | null {
  if (!u) return null;
  return u.startsWith("/") ? sosyal.sunucu + u : u;
}

/** Başka modüllerin dinlediği canlı iletiler (birlikte dinleme). */
export const wsEk = new Set<(v: Record<string, unknown>) => void>();

type MesajDinleyici = (m: Mesaj, kisi: Kisi) => void;
const mesajDinleyiciler = new Set<MesajDinleyici>();
export function mesajlariDinle(f: MesajDinleyici): () => void {
  mesajDinleyiciler.add(f);
  return () => mesajDinleyiciler.delete(f);
}

/** Sunucuya hiç ulaşılamadı (kapalı, internet yok ya da yanıt gelmedi); sunucunun verdiği hatalardan ayrı. */
export class BaglantiYok extends Error {}

export async function istek<T>(yontem: string, yol: string, govde?: unknown): Promise<T> {
  if (!sosyal.anahtar) throw new Error("Giriş yapılmadı");
  const bin = govde instanceof Blob;
  const r = await fetch(sosyal.sunucu + yol, {
    method: yontem,
    // Yarım kopan internette istek sonsuza kadar asılı kalmasın (dosya yüklemesi uzun sürebilir).
    signal: bin ? undefined : AbortSignal.timeout(30_000),
    headers: {
      authorization: `Bearer ${sosyal.anahtar}`,
      ...(govde !== undefined ? { "content-type": bin ? govde.type : "application/json" } : {}),
    },
    body: govde === undefined ? undefined : bin ? govde : JSON.stringify(govde),
  }).catch(() => null);
  const v = await r?.json().catch(() => ({}));
  // Bilgisayar kapalıyken tünel kendi hata sayfasını (502–504, 530) döndürür: bu da "ulaşılamadı"dır.
  if (!r || (!(v as { hata?: string }).hata && (r.status === 502 || r.status === 503 || r.status === 504 || r.status >= 520))) {
    if (sosyal.anahtar && !sosyal.bagli) sosyal.ulasilamiyor = true;
    throw new BaglantiYok("GMID sunucusuna ulaşılamadı, birazdan yeniden dene");
  }
  // Sunucu geri gelmiş: canlı bağlantı sıradaki denemeyi (1 dk'ya kadar) beklemesin.
  if (sosyal.ulasilamiyor) yenidenBaglan();
  if (r.status === 401) {
    cikis(false);
    throw new Error("Oturum sona erdi, yeniden giriş yap");
  }
  if (!r.ok) {
    const h = (v as { hata?: string }).hata;
    // Açıklamasız 404/405: sunucu bu özelliği tanımıyor (eski sürüm).
    if (!h && (r.status === 404 || r.status === 405))
      throw new Error("Bu özellik için GMID sunucusunun güncellenmesi gerekiyor (yöneticiye haber ver)");
    // Altın Salonu'ndan uzaklaştırılan kişi bir hamle deneyince özür cezası ekranı (varsa) beklemeden açılsın.
    if (r.status === 403 && h?.includes("uzaklaştırıldın")) window.dispatchEvent(new Event("gmid-ozur-kontrol"));
    throw new Error(h ?? `Sunucu ${r.status} döndü`);
  }
  return v as T;
}

/** Oyunu bu masayla açar (Altın Salonu ekranında değilsen oraya geçer). */
export const masayaGit = (oyun: string, id: number) => nav.go(`salon:${oyun}-${id}`);

/** Sunucudan gelen bildirimin yazısı ve simgesi. */
export function bildirimYazisi(tur: string, ad: string, v: Record<string, unknown>): [string, "chat" | "heart" | "flag" | "bell" | "users" | "star" | "dice"] {
  switch (tur) {
    case "yorum":
      return [`${ad} paylaşımına yanıt yazdı`, "chat"];
    case "begeni":
      return [`${ad} paylaşımını beğendi`, "heart"];
    case "sikayet":
      return [`${ad} bir paylaşımı şikâyet etti${v.metin ? `: ${v.metin}` : ""} · Akış'ta bak`, "flag"];
    case "rapor":
      return [`${ad} sorun bildirdi${v.metin ? `: ${v.metin}` : ""} · Ayarlar → Hesap ve paylaşım'da bak`, "flag"];
    case "rapor-cozuldu":
      return [`Bildirdiğin sorun çözüldü olarak işaretlendi · ${ad}`, "star"];
    case "anma":
      return [`${ad} senden bahsetti`, "users"];
    case "davet":
      return [`${ad} seni oyun gecesine çağırıyor${v.metin ? `: ${v.metin}` : ""}`, "bell"];
    case "ariyor":
      return [`${ad} oyuncu arıyor${v.metin ? `: ${v.metin}` : ""} · Akış'ta "Varım" de`, "users"];
    case "turnuva":
      return [`${ad} bir turnuva açtı${v.metin ? `: ${v.metin}` : ""} · Akış'tan katıl`, "star"];
    case "turnuva-basladi":
      return [`Turnuva başladı${v.metin ? `: ${v.metin}` : ""} · ilk maçına bak`, "star"];
    case "sampiyon":
      return [`Tebrikler, şampiyonsun${v.metin ? `: ${v.metin}` : ""}! Profiline rozet eklendi`, "star"];
    case "haftanin-klibi":
      return [`Klibin haftanın klibi seçildi${v.metin ? `: ${v.metin}` : ""} · profiline rozet eklendi`, "star"];
    case "odul":
      return [`Malikâne Ödülü senin${v.metin ? `: ${v.metin}` : ""}! Profiline rozet eklendi`, "star"];
    case "varim":
      return [`${ad} "Varım" dedi${v.metin ? `: ${v.metin}` : ""}`, "users"];
    case "sunucu":
      return [`${ad}, ${v.metin ? String(v.metin) : "bir GMID sunucusu"}'na girdi · Sunucular'dan katıl`, "users"];
    case "masa":
      return [`${ad} seni ${v.metin ? `${v.metin} ` : ""}masasına çağırıyor`, "dice"];
    case "kabul":
      return [`${ad} arkadaşlık isteğini kabul etti`, "users"];
    case "hatirlat":
      return [`Oyun gecesi 15 dakika sonra başlıyor${v.metin ? `: ${v.metin}` : ""}`, "bell"];
    default:
      return [`${ad} paylaşımınla ilgilendi`, "bell"];
  }
}

/** Canlı gelen hemen görünür (geçici kimlik); ardından sunucudaki kayıtla değişir. */
let zilYenile: ReturnType<typeof setTimeout> | undefined;
function zileEkle(tur: string, kisi: Kisi, v: Record<string, unknown>) {
  const k: BildirimKaydi = { ...(v as object), id: -Date.now(), tur, kisi, geldi: Date.now() };
  sosyal.bildirimler = [k, ...sosyal.bildirimler].slice(0, 60);
  clearTimeout(zilYenile);
  zilYenile = setTimeout(() => void bildirimleriYukle(), 1500);
}

/** GMID penceresi önde değilse (oyundaysan ya da başka programdaysan) mesaj/bildirim sağ alttaki kartla da
 *  gösterilir; kart oyunun üstünde görünür, odak almaz. */
export function disaridaysaGoster(ikon: string, baslik: string, metin: string) {
  if (document.hasFocus()) return;
  void api.overlay.toast(ikon, baslik, metin).catch(() => {});
}

// ---------- canlı bağlantı ----------
let ws: WebSocket | null = null;
let yeniden: ReturnType<typeof setTimeout> | undefined;
let bekleme = 2000;
/** Son bağlanıştan beri kopma oldu mu (geri gelince ekranlar yenilensin). */
let koptuMu = false;
/** "Arkadaşının sunucusuna ulaşılamıyor" bu kopuşta söylendi mi. */
let kopukSoylendi = false;
let calisiyor = false;
let sonOyun: string | null | undefined;

function gonder(v: unknown) {
  if (ws?.readyState === WebSocket.OPEN) ws.send(JSON.stringify(v));
}

/** Kopuksa hemen dener (sıradaki denemeyi beklemeden). */
export function yenidenBaglan() {
  if (!calisiyor || ws) return;
  bekleme = 2000;
  baglan();
}

function baglan() {
  clearTimeout(yeniden);
  if (!sosyal.anahtar || ws) return;
  const w = new WebSocket(sosyal.sunucu.replace(/^http/, "ws") + "/ws");
  ws = w;
  let sonSes = Date.now();
  // Sunucu yarım dakikada bir "nabız" yollar. Bilgisayar uyudu ya da internet yarım koptuysa bağlantı açık görünür
  // ama ses gelmez: 90 sn sessizlikte kendimiz kapatıp yeniden bağlanırız (nabız yollamayan eski sunucuda bakılmaz).
  let nabizli = false;
  const bekci = setInterval(() => {
    if (ws !== w) clearInterval(bekci);
    else if (nabizli && Date.now() - sonSes > 90_000) {
      w.close();
      koptu();
    }
  }, 10_000);
  w.onopen = () => {
    sosyal.ulasilamiyor = false;
    kopukSoylendi = false;
    w.send(JSON.stringify({ tip: "merhaba", anahtar: sosyal.anahtar }));
    sosyal.bagli = true;
    bekleme = 2000;
    sonOyun = undefined;
    void durumGonder();
    void bildirimleriYukle();
    for (const f of wsEk) f({ tip: "baglandi" });
    if (koptuMu) sosyal.donus++;
    koptuMu = false;
  };
  w.onmessage = (e) => {
    sonSes = Date.now();
    let v: Record<string, unknown>;
    try {
      v = JSON.parse(e.data as string);
    } catch {
      return;
    }
    switch (v.tip) {
      case "nabiz":
        nabizli = true;
        break;
      case "liste": {
        const yeni: Record<string, Kisi> = {};
        for (const k of v.kisiler as Kisi[]) yeni[k.id] = k;
        sosyal.cevrimici = yeni;
        break;
      }
      case "geldi": {
        const k = v.kisi as Kisi;
        sosyal.cevrimici = { ...sosyal.cevrimici, [k.id]: k };
        break;
      }
      case "gitti": {
        const { [v.id as string]: _, ...kalan } = sosyal.cevrimici;
        sosyal.cevrimici = kalan;
        break;
      }
      case "durum": {
        const k = sosyal.cevrimici[v.id as string];
        const oyun = (v.oyun as string | null) ?? null;
        if (k) {
          if (oyun && oyun !== k.oyun && sosyal.oyunHaberi && arkadasMi(k.id)) notify(`${k.ad} ${oyun} oynamaya başladı`, "library");
          sosyal.cevrimici = { ...sosyal.cevrimici, [k.id]: { ...k, oyun } };
        }
        break;
      }
      case "arkadas": {
        const kisi = v.kisi as Kisi | undefined;
        if (v.olay === "istek" && kisi) notify(`${kisi.ad} sana arkadaşlık isteği gönderdi`, "users");
        if (v.olay === "kabul" && kisi) {
          notify(`${kisi.ad} arkadaşlık isteğini kabul etti`, "users");
          zileEkle("kabul", kisi, v);
        }
        void arkadaslariYukle().catch(() => {});
        break;
      }
      case "akis":
        // Kimliksiz: yeni paylaşım (Sosyal aşağıdaysa "Yeni gönderiler" düğmesi çıkar); kimlikli: beğeni/yorum.
        if (v.id == null) sosyal.yeniGonderi++;
        else sosyal.akisSurum++;
        break;
      case "gece":
        void gecelerYukle();
        break;
      case "turnuva":
        if (v.silindi) {
          const { [Number(v.id)]: _, ...kalan } = sosyal.turnuvalar;
          sosyal.turnuvalar = kalan;
        } else void turnuvaYukle(Number(v.id));
        break;
      case "mesaj": {
        const m = v.mesaj as Mesaj;
        const kisi = v.kisi as Kisi;
        const gorunur = sosyal.sohbetAcik && sosyal.aktifSohbet === m.kimden && document.hasFocus();
        if (m.kimden !== sosyal.ben?.id && !gorunur) {
          // Pencerede sekmesi yoksa açılmadan eklenir (sohbet listesinde görünsün).
          if (!sosyal.sohbetler.some((x) => x.id === kisi.id)) sosyal.sohbetler = [...sosyal.sohbetler, kisi];
          sosyal.okunmamis = { ...sosyal.okunmamis, [m.kimden]: (sosyal.okunmamis[m.kimden] ?? 0) + 1 };
          notify(`${kisi.ad}: ${m.metin.slice(0, 60)}`, "chat");
          disaridaysaGoster("chat", kisi.ad, m.metin);
        }
        for (const f of mesajDinleyiciler) f(m, kisi);
        break;
      }
      case "okundu":
        if (v.kisi === sosyal.ben?.id) {
          const { [v.diger as string]: _, ...kalan } = sosyal.okunmamis;
          sosyal.okunmamis = kalan;
        }
        break;
      case "bildirim": {
        const kisi = v.kisi as Kisi;
        // Raporlar Akış rozetine sayılmaz (orada görünmezler).
        if (v.tur === "rapor") sosyal.raporSurum++;
        else if (v.tur !== "rapor-cozuldu") sosyal.bildirim++;
        zileEkle(String(v.tur), kisi, v);
        const [yazi, ikon] = bildirimYazisi(String(v.tur), kisi.ad, v);
        // Masa daveti hemen yanıtlanabilsin.
        notify(yazi, ikon, v.tur === "masa" ? { ad: "Masaya git", yap: () => masayaGit(String(v.oyun), Number(v.masa)) } : null);
        disaridaysaGoster(ikon, "GMID", yazi);
        break;
      }
      case "sira": {
        const h = siraHaberi(v);
        if (!h) break;
        if (!h.ekranda) {
          ses("sira");
          notify(h.yazi, "dice", { ad: "Masaya git", yap: () => masayaGit(String(v.oyun), Number(v.masa)) });
        }
        disaridaysaGoster("dice", "Altın Salonu", h.yazi);
        break;
      }
      case "sec":
      case "dinle":
      case "oda":
      case "tepki":
      case "ikram":
      case "masa":
        for (const f of wsEk) f(v);
        break;
      case "hata":
        // Eski sunucu bunu bağlantı yavaşken de yollar: anahtar gerçekten geçersizse bu istek (401) çıkış yaptırır.
        void istek("GET", "/api/odalar").catch(() => {});
        break;
    }
  };
  const koptu = () => {
    clearInterval(bekci);
    // Çıkışta bırakılmış eski bağlantı: yenisine dokunmasın.
    if (ws !== w) return;
    ws = null;
    sosyal.bagli = false;
    sosyal.cevrimici = {};
    koptuMu = true;
    if (sosyal.anahtar && calisiyor) {
      clearTimeout(yeniden);
      yeniden = setTimeout(baglan, bekleme);
      bekleme = Math.min(bekleme * 2, 60_000);
      // Üçüncü denemeden sonra bir kez söylenir (kısa kopmalarda değil).
      if (bekleme >= 16_000 && !kopukSoylendi) {
        sosyal.ulasilamiyor = kopukSoylendi = true;
        if (gecici(sosyal.sunucu)) notify("Arkadaşının sunucusuna ulaşılamıyor. Kapalı olabilir ya da adresi değişti: Discord'daki karttan yeniden Bağlan'a bas", "info");
      }
    }
  };
  w.onclose = koptu;
}

/** Şu an oynanan oyun (paylaşım açıksa) sunucuya. */
async function durumGonder() {
  if (!sosyal.bagli) return;
  let oyun: string | null = null;
  if (sosyal.paylas.simdi) {
    const g = (await api.games.list().catch(() => [] as Game[])).find((x) => x.runningSince);
    oyun = g?.name ?? null;
  }
  if (oyun !== sonOyun) {
    sonOyun = oyun;
    gonder({ tip: "durum", oyun });
  }
}

// ---------- profil eşitleme ----------
const RESIMLER = "gmid.social.images";
function resimOnbellek(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(RESIMLER) ?? "{}");
  } catch {
    return {};
  }
}

/** Yerel kapak dosyasını küçültüp (en çok 300 px) sunucuya yükler; aynı dosya bir kez. */
async function resimYukle(yol: string, bellek: Record<string, string>): Promise<string | null> {
  if (bellek[yol]) return bellek[yol];
  if (!inTauri) return null;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const bayt = await invoke<ArrayBuffer>("social_image", { path: yol });
    const bmp = await createImageBitmap(new Blob([bayt]));
    const olcek = Math.min(1, 300 / bmp.width);
    const c = document.createElement("canvas");
    c.width = Math.round(bmp.width * olcek);
    c.height = Math.round(bmp.height * olcek);
    c.getContext("2d")!.drawImage(bmp, 0, 0, c.width, c.height);
    const blob = await toBlob(c, "jpg", 0.82);
    const { url } = await istek<{ url: string }>("POST", "/api/resim", blob);
    bellek[yol] = url;
    return url;
  } catch {
    return null;
  }
}

function steamKapak(appid: number | null | undefined): string | null {
  return appid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${appid}/library_600x900.jpg` : null;
}

/** Kapağın arkadaşlara gösterilebilen adresi: Steam'deki, internetteki ya da daha önce sunucuya yüklenmiş olan. */
export function paylasilanKapak(yerel: string | null, steamAppid?: number | null): string | null {
  return steamKapak(steamAppid) ?? (yerel?.startsWith("http") ? yerel : yerel ? (resimOnbellek()[yerel] ?? null) : null);
}

let esitleZamanlayici: ReturnType<typeof setTimeout> | undefined;
/** Profili kısa bir gecikmeyle eşitler (art arda değişiklikler tek istekte). */
export function esitle(gecikme = 4000) {
  clearTimeout(esitleZamanlayici);
  if (!sosyal.anahtar) return;
  esitleZamanlayici = setTimeout(() => void esitleSimdi().catch(() => {}), gecikme);
}

export async function esitleSimdi(): Promise<void> {
  if (!sosyal.anahtar) return;
  const p = sosyal.paylas;
  const [oyunlar, oyunPuan, filmPuan, filmler] = await Promise.all([
    p.oyunlar || p.oyunPuan ? api.games.list().catch(() => [] as Game[]) : Promise.resolve([] as Game[]),
    p.oyunPuan ? api.reviews.list("game").catch(() => [] as Review[]) : Promise.resolve([] as Review[]),
    p.filmPuan ? api.reviews.list("title").catch(() => [] as Review[]) : Promise.resolve([] as Review[]),
    p.filmPuan ? api.titles.list().catch(() => [] as Title[]) : Promise.resolve([] as Title[]),
  ]);
  const bellek = resimOnbellek();
  // Aynı anda en çok 3 yükleme.
  const kuyruk: (() => Promise<void>)[] = [];
  const kapak = (yerel: string | null, steam: string | null, koy: (u: string | null) => void) => {
    if (steam) return koy(steam);
    if (!yerel) return koy(null);
    if (yerel.startsWith("http")) return koy(yerel);
    kuyruk.push(async () => koy(await resimYukle(yerel, bellek)));
  };

  const profil: Profil = { oyunlar: [], puanlar: [] };
  const oyunAd = new Map(oyunlar.map((g) => [g.id, g]));
  if (p.oyunlar) {
    for (const g of oyunlar.filter((g) => g.inLibrary && !g.hidden)) {
      const o: ProfilOyun = {
        ad: g.name,
        kapak: null,
        dakika: Math.max(Math.round(g.playedSeconds / 60), g.platformMinutes),
        son: g.lastPlayed,
      };
      kapak(g.cover, steamKapak(g.steamAppid), (u) => (o.kapak = u));
      profil.oyunlar.push(o);
    }
  }
  const puan = (r: Review, tur: Puan["tur"], ad: string, yil: number | null): Puan => ({
    anahtar: `${r.subjectKind}:${r.subjectId}`,
    tur,
    ad,
    kapak: null,
    puan: r.overall,
    yorum: r.oneLiner,
    durum: r.status,
    yil,
    guncelleme: r.updatedAt,
  });
  for (const r of oyunPuan) {
    const g = oyunAd.get(r.subjectId);
    if (!g) continue;
    const x = puan(r, "game", g.name, g.year);
    kapak(g.cover, steamKapak(g.steamAppid), (u) => (x.kapak = u));
    profil.puanlar.push(x);
  }
  const film = new Map(filmler.map((t) => [t.id, t]));
  for (const r of filmPuan) {
    const t = film.get(r.subjectId);
    if (!t) continue;
    const x = puan(r, t.kind === "series" ? "series" : "movie", t.name, t.year);
    x.kisiler = [...t.directors, ...t.cast].slice(0, 16);
    kapak(t.poster, null, (u) => (x.kapak = u));
    profil.puanlar.push(x);
  }
  const isciler = Array.from({ length: 3 }, async () => {
    for (let is = kuyruk.shift(); is; is = kuyruk.shift()) await is();
  });
  await Promise.all(isciler);
  try {
    localStorage.setItem(RESIMLER, JSON.stringify(bellek));
  } catch {
    /* yer yok */
  }
  await istek("PUT", "/api/profil", profil);
}

// ---------- giriş / başlatma ----------
export async function girisYap(): Promise<void> {
  sosyal.giriliyor = true;
  try {
    const v = await api.social.login(sosyal.sunucu).catch((e: unknown) => {
      // Ağ hatasının teknik metni yerine ne yapacağı yazılır.
      if (!String(e).includes("ulaşılamadı")) throw e;
      throw new Error(
        sosyal.sunucu.startsWith("http://")
          ? "Bu bilgisayardaki GMID sunucusuna ulaşılamadı: sunucu penceresi açık mı?"
          : "GMID sunucusuna ulaşılamadı. Arkadaşının sunucusuna bağlanacaksan Discord'daki davet kartından Bağlan'a bas",
      );
    });
    await oturumAc(v);
  } finally {
    sosyal.giriliyor = false;
  }
}

async function oturumAc(v: { anahtar: string; kullanici: Kisi }) {
  sosyal.anahtar = v.anahtar;
  sosyal.ben = v.kullanici;
  await setJson(ANAHTAR, v.anahtar);
  await setJson(BEN, v.kullanici);
  notify(`Hoş geldin, ${v.kullanici.ad}`, "users");
  baslat();
}

/** Kodlu davet kimin hesabını açar (kod harcanmaz). Öğrenilemezse (eski sunucu, bağlantı yok) `null`. */
export async function davetKimin(d: Davet): Promise<Kisi | null> {
  if (!d.kod) return null;
  const r = await fetch(`${d.adres}/api/davet/kim`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ kod: d.kod }),
    signal: AbortSignal.timeout(10_000),
  }).catch(() => null);
  const v = r?.ok ? await r.json().catch(() => null) : null;
  return (v?.kullanici as Kisi | undefined) ?? null;
}

/** Hesabı bu bilgisayar dışında her yerde kapatır; kaç yerde kapandığını döner. */
export async function digerlerindenCik(): Promise<number> {
  const { kapanan } = await istek<{ kapanan: number }>("POST", "/api/cikis/diger");
  sosyal.acikYer = 1;
  // Başkası bu hesaba kendi oyunlarını yazmış olabilir: profil bu bilgisayardakiyle yenilenir.
  esitle(1500);
  return kapanan;
}

/** Davetle bağlan: kod varsa onunla, yoksa Discord'la girilir. Eski sunucudaki oturum ancak yenisi açılınca kapanır. */
export async function davetleBaglan(d: Davet): Promise<void> {
  if (!d.kod) {
    const h = sunucuDegistir(d.adres);
    if (h) throw new Error(h);
    if (!sosyal.anahtar) await girisYap();
    return;
  }
  const r = await fetch(`${d.adres}/api/davet`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ kod: d.kod }),
  }).catch(() => {
    throw new Error("Sunucuya ulaşılamadı. Kapalı olabilir; Discord'daki karttan yeniden Bağlan'a bas");
  });
  const v = await r.json().catch(() => ({}));
  if (!r.ok || !v.anahtar) throw new Error(v.hata ?? "Sunucuya ulaşılamadı; Discord'daki karttan yeniden Bağlan'a bas");
  const h = sunucuDegistir(d.adres);
  if (h) throw new Error(h);
  // Aynı adrese yeniden bağlanılıyorsa adres değişmez, eski oturum burada kapanır.
  if (sosyal.anahtar) cikis(true);
  await oturumAc(v);
}

export function cikis(sunucuya = true) {
  if (sunucuya && sosyal.anahtar) void istek("POST", "/api/cikis").catch(() => {});
  calisiyor = false;
  sosyal.ulasilamiyor = false;
  sosyal.anahtar = null;
  sosyal.ben = null;
  sosyal.yonetici = false;
  sosyal.acikYer = 1;
  sosyal.okunmamis = {};
  sosyal.bildirim = 0;
  sosyal.bildirimler = [];
  sosyal.arkadaslar = [];
  sosyal.gelen = [];
  sosyal.giden = [];
  sosyal.sohbetler = [];
  sosyal.sohbetAcik = false;
  sosyal.liste = false;
  for (const f of wsEk) f({ tip: "cikis" });
  ws?.close();
  ws = null;
  sosyal.bagli = false;
  sosyal.cevrimici = {};
  void setJson(ANAHTAR, null);
  void setJson(BEN, null);
}

export async function paylasimDegistir(p: Partial<Paylasim>) {
  sosyal.paylas = { ...sosyal.paylas, ...p };
  await setJson(PAYLAS, sosyal.paylas);
  if (p.simdi !== undefined) {
    sonOyun = undefined;
    void durumGonder();
  }
  esitle(500);
}

async function okunmamislariYukle() {
  const { konusmalar } = await istek<{ konusmalar: Konusma[] }>("GET", "/api/konusmalar");
  const o: Record<string, number> = {};
  for (const k of konusmalar) if (k.okunmamis) o[k.kisi.id] = k.okunmamis;
  sosyal.okunmamis = o;
}

let dinliyor = false;
function baslat() {
  if (!sosyal.anahtar) return;
  calisiyor = true;
  baglan();
  window.dispatchEvent(new Event("gmid-oturum"));
  void gecelerYukle();
  void turnuvalarYukle();
  void uyelerYukle();
  void istek<{ yonetici?: boolean; acik?: number }>("GET", "/api/ben")
    .then((b) => {
      sosyal.yonetici = !!b.yonetici;
      sosyal.acikYer = b.acik ?? 1;
    })
    .catch(() => {});
  esitle(8000);
  void okunmamislariYukle().catch(() => {});
  void arkadaslariYukle().catch(() => {});
  if (!dinliyor) {
    dinliyor = true;
    void on("games-changed", () => {
      void durumGonder();
      esitle();
    });
    void on("reviews-changed", () => esitle(1500));
  }
}

/** Gelişmiş: başka bir GMID sunucusuna bağlan (ör. botu kendi bilgisayarında denerken
 * http://127.0.0.1:8780). Boş bırakılırsa varsayılan sunucuya döner. Oturum kapanır. */
export function sunucuDegistir(adres: string): string | null {
  const a = adres.trim().replace(/\/+$/, "") || VARSAYILAN_SUNUCU;
  if (!adresUygun(a)) return "Bu adrese bağlanılamaz. Discord'daki karttan Bağlan'a basman yeterli; adresi elle yazman gerekmez";
  if (a === sosyal.sunucu) return null;
  cikis(true);
  sosyal.sunucu = a;
  void setJson(SUNUCU, a === VARSAYILAN_SUNUCU ? null : a);
  return null;
}

/** Uygulama açılışında bir kez: kayıtlı oturum varsa bağlanır. */
export function sosyalBaslat() {
  sosyal.sunucu = getJson<string>(SUNUCU, VARSAYILAN_SUNUCU) || VARSAYILAN_SUNUCU;
  sosyal.anahtar = getJson<string | null>(ANAHTAR, null);
  sosyal.ben = getJson<Kisi | null>(BEN, null);
  sosyal.paylas = { ...sosyal.paylas, ...getJson<Partial<Paylasim>>(PAYLAS, {}) };
  sosyal.oyunHaberi = getJson<boolean>(OYUN_HABERI, true);
  if (sosyal.anahtar) baslat();
}

/** Klibi Akış'ta paylaş: (seçilen bölüm) küçültülür, sunucuya yüklenir; 7 gün sonra video da paylaşım da silinir. */
export async function klipPaylas(p: {
  id: string;
  ad: string | null;
  oyun: string | null;
  not: string | null;
  start: number | null;
  end: number | null;
}) {
  if (!sosyal.anahtar) throw new Error("Önce Discord ile giriş yap: Arkadaşlar → Üyeler");
  const r = await api.clips.shareSocial({
    id: p.id,
    server: sosyal.sunucu,
    token: sosyal.anahtar,
    title: p.ad,
    game: p.oyun,
    note: p.not,
    start: p.start,
    end: p.end,
  });
  sosyal.akisSurum++;
  return r;
}

/** Seçilen resmi gönderi için küçültür (en çok 1280 px, ≤ ~390 KB; WebP, olmazsa JPEG). */
async function gonderiResmi(dosya: Blob): Promise<Blob> {
  const bmp = await createImageBitmap(dosya);
  for (const [en, kalite] of [[1280, 0.85], [1280, 0.72], [1024, 0.7], [800, 0.65], [640, 0.6]] as const) {
    const olcek = Math.min(1, en / Math.max(bmp.width, bmp.height));
    const c = document.createElement("canvas");
    c.width = Math.round(bmp.width * olcek);
    c.height = Math.round(bmp.height * olcek);
    c.getContext("2d")!.drawImage(bmp, 0, 0, c.width, c.height);
    // WebP aynı kalitede JPEG'den ~%30 küçük (sunucuda daha az yer); desteklenmezse JPEG.
    const w = await new Promise<Blob | null>((ok) => c.toBlob(ok, "image/webp", Math.min(0.9, kalite + 0.05)));
    if (w && w.type === "image/webp" && w.size <= 390 * 1024) return w;
    const b = await toBlob(c, "jpg", kalite);
    if (b.size <= 390 * 1024) return b;
  }
  throw new Error("Resim küçültülemedi; başka bir resim dene");
}

/** Twitter'daki gibi gönderi: yazı (en çok 500 harf) ve isteğe bağlı resim. */
export async function gonderiPaylas(metin: string, resim: Blob | null, anket: { secenekler: string[]; saat: number } | null = null) {
  let url: string | null = null;
  if (resim) url = (await istek<{ url: string }>("POST", "/api/resim", await gonderiResmi(resim))).url;
  await istek("POST", "/api/gonderi", { metin, resim: url, ...(anket ? { anket: anket.secenekler, anket_saat: anket.saat } : {}) });
  sosyal.akisSurum++;
}

/** Resmi küçültüp sunucuya yükler; "/resim/…" adresini döner. */
export async function kapakResmiYukle(dosya: Blob): Promise<string> {
  return (await istek<{ url: string }>("POST", "/api/resim", await gonderiResmi(dosya))).url;
}

export interface Gorunum {
  kapak: string | null;
  renk: string | null;
  biyografi: string;
  vitrin: string[];
}

/** Profil görünümünü kaydeder (kapak, renk, tanıtım, vitrin). */
export async function gorunumKaydet(g: Gorunum): Promise<Gorunum> {
  return (await istek<{ gorunum: Gorunum }>("PUT", "/api/profil/gorunum", g)).gorunum;
}

/** Ankette oy ver (fikir değiştirilebilir). Dönen: güncel oylar. */
export async function oyVer(etkinlik: number, secim: number) {
  return (await istek<{ durum: { oylar: number[]; benim: number | null } }>("POST", `/api/akis/${etkinlik}/oy`, { secim })).durum;
}

// ---------- turnuva ----------

export async function turnuvalarYukle() {
  if (!sosyal.anahtar) return;
  try {
    const r = await istek<{ turnuvalar: Turnuva[] }>("GET", "/api/turnuvalar");
    sosyal.turnuvalar = Object.fromEntries(r.turnuvalar.map((t) => [t.id, t]));
  } catch {
    /* eski sunucu */
  }
}

async function turnuvaYukle(id: number) {
  try {
    const r = await istek<{ turnuva: Turnuva }>("GET", `/api/turnuva/${id}`);
    sosyal.turnuvalar = { ...sosyal.turnuvalar, [id]: r.turnuva };
  } catch {
    /* silinmiş */
  }
}

function turnuvaYaz(t: Turnuva | null | undefined) {
  if (t) sosyal.turnuvalar = { ...sosyal.turnuvalar, [t.id]: t };
}

export async function turnuvaAc(t: { ad: string; oyun: string; boyut: number }) {
  const r = await istek<{ id: number }>("POST", "/api/turnuva", t);
  await turnuvaYukle(r.id);
  sosyal.akisSurum++;
}

export async function turnuvaKatil(id: number, katil: boolean) {
  turnuvaYaz((await istek<{ turnuva: Turnuva }>(katil ? "POST" : "DELETE", `/api/turnuva/${id}/katil`)).turnuva);
}

export async function turnuvaBaslat(id: number) {
  turnuvaYaz((await istek<{ turnuva: Turnuva }>("POST", `/api/turnuva/${id}/baslat`)).turnuva);
}

export async function macSonucu(id: number, tur: number, sira: number, kazanan: string) {
  turnuvaYaz((await istek<{ turnuva: Turnuva }>("POST", `/api/turnuva/${id}/mac`, { tur, sira, kazanan })).turnuva);
}

export async function turnuvaSil(id: number) {
  await istek("DELETE", `/api/turnuva/${id}`);
  const { [id]: _, ...kalan } = sosyal.turnuvalar;
  sosyal.turnuvalar = kalan;
  sosyal.akisSurum++;
}

// ---------- oyun gecesi ----------

/** Yaklaşan oyun gecelerini sunucudan alır (eski sunucuda sessizce boş kalır). */
export async function gecelerYukle() {
  if (!sosyal.anahtar) return;
  try {
    const r = await istek<{ geceler: Gece[] }>("GET", "/api/geceler");
    sosyal.geceler = Object.fromEntries(r.geceler.map((g) => [g.id, g]));
  } catch {
    /* sunucu henüz bilmiyor */
  }
}

export async function geceAc(g: { oyun: string; zaman: number; kontenjan: number | null; not: string | null; hemen?: boolean }) {
  await istek("POST", "/api/gece", g);
  await gecelerYukle();
  sosyal.akisSurum++;
}

export async function geceKatil(id: number, durum: GeceDurum) {
  const r = await istek<{ gece: Gece | null }>("POST", `/api/gece/${id}/katil`, { durum });
  if (r.gece) sosyal.geceler = { ...sosyal.geceler, [id]: r.gece };
}

export async function geceIptal(id: number) {
  await istek("DELETE", `/api/gece/${id}`);
  const { [id]: _, ...kalan } = sosyal.geceler;
  sosyal.geceler = kalan;
  sosyal.akisSurum++;
}

/** Bir GMID sunucusuna Oyna denince arkadaşlara "sunucuya girdi" bildirimi (sunucu 10 dakikada bir gönderir). */
export function sunucuyaGirdi(sunucu: string, adres: string) {
  if (!sosyal.anahtar) return;
  void istek("POST", "/api/sunucuya-girdi", { sunucu, adres }).catch(() => {});
}

/** Üye listesi (@anma için); Topluluk ve Sosyal de bunu kullanır. */
export async function uyelerYukle() {
  if (!sosyal.anahtar) return;
  try {
    sosyal.uyeler = (await istek<{ kisiler: Kisi[] }>("GET", "/api/kisiler")).kisiler;
  } catch {
    /* sessiz */
  }
}
