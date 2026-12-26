// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Ayarların Discord hesabında saklanması: menü düzeni, kısayollar, favori takımlar… format sonrası girişte geri gelir.
// Bu bilgisayarda seçilmiş bir ayarın üstüne kendiliğinden hiç yazılmaz; yalnız boş olanlar dolar. Değişen ayar
// birkaç saniye sonra hesaba yazılır. Dosya yolları, anahtarlar ve bu bilgisayara özel ayarlar hiç gönderilmez.
import { api } from "./api";
import { player } from "./player.svelte";
import { getJson, loadSettings, setJson } from "./settings.svelte";
import { istek, sosyal } from "./social.svelte";

const ACIK = "profil.ayar.acik";
const KAYIT = "profil.ayar";
const GELDI = "gmid.ayarGeldi";

/** Hesapta saklananlar. Yeni ayar eklerken: dosya yolu, anahtar, cihaz ya da silme/temizleme ayarıysa ekleme. */
const SAKLANAN = new Set(
  `ui.menu.duzen ui.menu.eski ui.sekme.sira ui.boyut ui.osd ui.quality ui.splash ui.yilbasi app.closeToTray hotkeys
  theme.bg.kind theme.bg.color theme.bg.blur theme.bg.dim theme.bg.focus home.oyunSonu
  archive.gorunum archive.sort films.sort library.sort media.layout media.sort
  football.favs football.league football.notify panel.football panel.grab panel.kartlar panel.mode
  reminders.inGame reminders.music reminders.popup reminders.sound reminders.toast reminders.volume
  player.autoNext player.bigLyrics player.dubLang player.repeat player.showText player.showTextVideo player.shuffle
  player.subLang player.view player.volume karaoke.guide karaoke.musicGain karaoke.volume
  dictation.autoLearn dictation.lang dictation.learnNotify dictation.offInGame dictation.preload dictation.sounds
  dictation.tidy dictation.vocabOnlyUnsure dictation.words dictation.usakAd dictation.voiceUsak dictation.usakTus dictation.voiceCalc
  dictation.voiceDraw dictation.voiceCustom dictation.voiceCommands
  clips.osd replay.settings games.ask games.track deals.prefs deals.toast follow.games follow.toast
  servers.notify servers.watch drivers.notify videos.audioLang videos.notify videos.parallel videos.subLangs
  fun.lists social.share social.notifyGames social.feedFriends audio.micLockLevel discord.presence update.auto`.split(/\s+/),
);

export const profilAyar = $state<{ acik: boolean; sayi: number; son: number | null; suruyor: boolean }>({ acik: true, sayi: 0, son: null, suruyor: false });

/** Bu bilgisayara özel parçalar çıkarılır; hesaba hiç gitmeyecekse `null`. */
function hazirla(ad: string, deger: string, hepsi: Record<string, string>): string | null {
  // Arka planı bu bilgisayardaki bir dosyaysa başka yerde bulunamaz.
  if (ad === "theme.bg.kind" && hepsi[ad] === '"file"') return null;
  try {
    const v = JSON.parse(deger);
    if (ad === "dictation.voiceCommands") return JSON.stringify((v as { kind: string }[]).filter((k) => k.kind === "url"));
    if (ad === "replay.settings") return JSON.stringify({ ...v, monitor: 0 });
  } catch {
    return null;
  }
  return deger.length > 30_000 ? null : deger;
}

function benimkiler(hepsi: Record<string, string>): Record<string, string> {
  const c: Record<string, string> = {};
  for (const [ad, d] of Object.entries(hepsi)) {
    const v = SAKLANAN.has(ad) ? hazirla(ad, d, hepsi) : null;
    if (v !== null) c[ad] = v;
  }
  return c;
}

/** Bu bilgisayarla eşleşmiş hesap ve hesaba en son yazılan değerler. */
type Kayit = { kisi: string; son: Record<string, string> };

/** Gelen değerleri yazar ve uygulamayı yeniler: menü, kısayollar ve ekranlar yeni ayarla açılır. */
async function uygula(gelen: Record<string, string>, kayit: Kayit) {
  for (const [ad, d] of Object.entries(gelen)) await api.setSetting(ad, d);
  await setJson(KAYIT, kayit);
  await api.ayarlarGeldi().catch(() => {});
  const n = Object.keys(gelen).length;
  // Çalan şarkı kesilmesin: o zaman ekranlar açıldıkça yenilenir.
  if (player.item) {
    await loadSettings();
    return n;
  }
  sessionStorage.setItem(GELDI, String(n));
  location.reload();
  return n;
}

async function esle(): Promise<void> {
  const ben = sosyal.ben?.id;
  if (!profilAyar.acik || !sosyal.anahtar || !ben || profilAyar.suruyor) return;
  profilAyar.suruyor = true;
  try {
    const { ayarlar } = await istek<{ ayarlar: Record<string, string> }>("GET", "/api/ayarlarim");
    const hepsi = await api.getSettings();
    const benim = benimkiler(hepsi);
    const eski = getJson<Kayit | null>(KAYIT, null);
    const tanidik = eski?.kisi === ben;
    // Bu bilgisayarda bu hesapla ilk giriş: burada hiç seçilmemiş ayarlar hesaptan dolar.
    const gelen: Record<string, string> = {};
    if (!tanidik) for (const [ad, d] of Object.entries(ayarlar)) if (SAKLANAN.has(ad) && !(ad in hepsi)) gelen[ad] = d;
    const giden = Object.fromEntries(Object.entries(benim).filter(([ad, d]) => !(ad in ayarlar) || (tanidik && eski.son[ad] !== d && ayarlar[ad] !== d)));
    if (Object.keys(giden).length) await istek("PUT", "/api/ayarlarim", { ayarlar: giden });
    profilAyar.sayi = Object.keys({ ...ayarlar, ...giden }).length;
    profilAyar.son = Date.now();
    const kayit = { kisi: ben, son: { ...benim, ...gelen } };
    if (Object.keys(gelen).length) await uygula(gelen, kayit);
    else await setJson(KAYIT, kayit);
  } finally {
    profilAyar.suruyor = false;
  }
}

let zaman: ReturnType<typeof setTimeout> | undefined;
/** Bir ayar değişti ya da oturum açıldı: biraz bekleyip hesaba yazar (sunucu kapalıysa sonraki sefere kalır). */
export function profilAyarSirala(gecikme = 8000) {
  clearTimeout(zaman);
  zaman = setTimeout(() => void esle().catch(() => {}), gecikme);
}

/** Hesaptaki ayarların hepsini bu bilgisayara getirir (buradakilerin üstüne yazar). Kaç ayar geldiğini döner. */
export async function profildenGetir(): Promise<number> {
  const ben = sosyal.ben?.id;
  if (!ben) return 0;
  const { ayarlar } = await istek<{ ayarlar: Record<string, string> }>("GET", "/api/ayarlarim");
  const benim = benimkiler(await api.getSettings());
  const gelen = Object.fromEntries(Object.entries(ayarlar).filter(([ad, d]) => SAKLANAN.has(ad) && benim[ad] !== d));
  if (!Object.keys(gelen).length) return 0;
  return uygula(gelen, { kisi: ben, son: { ...benim, ...gelen } });
}

/** Kapatınca hesaptaki kayıt da silinir. */
export async function profilAyarAc(v: boolean) {
  if (!v) await istek("DELETE", "/api/ayarlarim");
  profilAyar.acik = v;
  await setJson(ACIK, v);
  if (!v) {
    profilAyar.sayi = 0;
    profilAyar.son = null;
    await setJson(KAYIT, null);
  } else profilAyarSirala(200);
}

/** Uygulama açılırken bir kez. Ayarlar az önce hesaptan geldiyse kaç tane olduğunu döner. */
export function profilAyarBaslat(): number {
  profilAyar.acik = getJson(ACIK, true);
  window.addEventListener("gmid-ayar", (e) => {
    if (SAKLANAN.has((e as CustomEvent<string>).detail)) profilAyarSirala();
  });
  window.addEventListener("gmid-oturum", () => profilAyarSirala(300));
  // Kısayol ve klip ayarları başka yoldan yazılır; pencere gizlenirken onlar da bakılır.
  document.addEventListener("visibilitychange", () => document.hidden && sosyal.anahtar && profilAyarSirala(500));
  const n = Number(sessionStorage.getItem(GELDI) ?? 0);
  sessionStorage.removeItem(GELDI);
  return n;
}
