// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Ekranların tek listesi. Bir yerin adı yalnız burada yazar: menü, sekme, sayfa başlığı ve arama aynı adı kullanır.
import type { IconName } from "./icons";

export interface Screen {
  id: string;
  label: string;
  icon: IconName;
  /** Hazırsa `null`; değilse hangi fazda geleceği. */
  phase: number | null;
  /** Tek cümle: orada ne var. */
  description: string;
  /** Aramada bu ekranı buldurması gereken günlük sözler ve eski adları. */
  keys: string;
}

const e = (id: string, label: string, icon: IconName, description: string, keys: string): Screen => ({ id, label, icon, phase: null, description, keys });

export const SCREENS: Screen[] = [
  e("home", "Giriş Salonu", "castle", "Şu an kim içeride, sırada ne var, nerede kalmıştın.", "ana sayfa ana ekran başlangıç özet home"),
  e("library", "Kütüphane", "library", "Steam, Epic ve elle eklediğin oyunlar; gerçek oynama süreleriyle.", "oyunlarım kütüphanem oyun ekle oyun aç oyun başlat steam epic"),
  e("servers", "Sunucular", "server", "Hangi oyun sunucusu açık, kaç kişi var; Bağlan'a bas, gir.", "server cs rust valheim minecraft ark bağlan ip adres oyun sunucusu"),
  e("deals", "Fırsatlar", "gift", "Ücretsiz oyunlar ve istek listendeki indirimler.", "ücretsiz oyun bedava indirim kampanya epic steam ucuz fiyat istek listesi"),
  e("follow", "Oyun Haberleri", "news", "Takip ettiğin oyunların son resmi duyuruları.", "takip ettiğim oyunlar yama notu güncelleme duyuru drops sezon haber patch valorant fortnite lol league of legends rust cs2"),
  e("archive", "Puanlarım", "star", "Oyunlarını 5 kısa soruyla puanla, yorum yaz.", "oyun arşivi oyun arşivim arşiv oyun puanları tasarımcı geliştirici yapımcı yayımcı stüdyo firma oyun puanla puan ver yorum inceleme istiyorum bitirdim"),
  e("sessions", "Oturumlar", "clock", "Hangi gün hangi oyunu ne kadar oynadın.", "oturum geçmişi kaç saat oynadım süre oynama süresi istatistik günlük haftalık"),
  e("wrapped", "Wrapped", "chart", "Ayın ya da yılın paylaşılabilir oyun özeti.", "gmid wrapped yıl özeti ay özeti recap istatistik kaç saat"),
  e("clips", "Klipler", "clip", "Kayıtların ve ekran görüntülerin, oyuna göre.", "kliplerim discorda at paylaş klip kaydet kayıt ekran görüntüsü screenshot video kırp son dakika replay instant replay shadowplay medal"),
  e("media", "Müzik", "headphones", "İndirdiğin şarkılar, listeler ve sözler.", "müzikler müzik odası şarkı çal playlist liste söz karaoke spotify mp3 oynatıcı medya"),
  e("mvideos", "Videolarım", "play", "İndirdiğin videolar: altyazıyla izle, kırp.", "videolar video izle oynatıcı altyazı film izle dizi izle medya"),
  e("films", "Film ve Dizi", "film", "İzlediklerin, puanların, izleneceklerin; ne izlesek önerisi.", "film & dizi film ve dizi arşivi filmler diziler dizi puanla film puanla netflix sinema odası film öner ne izlesem ne izlesek izlenecek puan ver imdb letterboxd"),
  e("videos", "İndirici", "download", "Bağlantıyı yapıştır, kaliteyi seç, indir.", "video indirici indir youtube tiktok instagram twitter mp3 indir şarkı indir müzik indir link bağlantı download tarayıcı eklentisi eklenti chrome opera uzantı"),
  e("football", "Futbol", "trophy", "Canlı skor, goller, puan durumu.", "futbol kulübü maç süper lig şampiyonlar ligi skor gol puan durumu fenerbahçe galatasaray beşiktaş trabzonspor fikstür milli takım türkiye euro uluslar ligi"),
  e("feed", "Akış", "flame", "Arkadaşların ne oynuyor, ne izliyor; dinleme odaları ve turnuvalar.", "sosyal şömine başı paylaş gönderi beğeni yorum anket birlikte izle birlikte dinle dinleme odası turnuva oyun gecesi oyuncu ara lfg takım arkadaşı"),
  e("social", "Üyeler", "users", "Malikânedeki herkes; arkadaş ekle, Discord'a katıl.", "topluluk arkadaş arkadaş ekle arkadaşlar mesaj sohbet discord katıl giriş yap davet"),
  e("profile", "Profilim", "user", "Senin sayfan: vitrinler, rozetler, son etkinlik.", "profil hesabım seviye rozet vitrin ortak oyunlar"),
  e("salon", "Altın Salonu", "coin", "Altın topla, oyna: slot, blackjack, rulet, okey, 101, tavla, poker, emlak.", "oyun masası oyun masaları casino kumar altın masa oyunu şans oyunları oyna"),
  e("fun", "Çark ve Kura", "wheel", "Çark çevir, kura çek, takım böl, zar at.", "çark ve çekiliş çark çevir kura çek çekiliş takım kur takımlara böl zar at yazı tura rastgele seç eleme kupa"),
  e("draw", "Çizim Tahtası", "edit", "Boş tuval: çiz, kopyala, Discord'a yapıştır.", "çizim çiz tahta paint karala whiteboard ok kutu"),
  e("notes", "Notlar", "note", "Notların, yapışkan notların, yapılacaklar.", "not al yapılacaklar liste todo yapışkan not defter ajanda"),
  e("reminders", "Hatırlatıcılar", "bell", "Zamanı gelince haber verir, oyundayken bile.", "alarm hatırlat uyandır randevu ajanda bildirim kur"),
  e("timer", "Sayaç", "timer", "Kronometre ve geri sayım.", "kronometre geri sayım süre tut zamanlayıcı timer fırın"),
  e("lecture", "Ders Kaydı", "mic", "Dersi canlı yazıya döker, Notlar'a kaydeder.", "ders kaydet ders dinle yazıya dök transkript zoom teams debsis toplantı ses kaydı"),
  e("dosya", "Dosya", "folder", "Dosyayı bırak, yapılabilecekleri göster.", "dosya aç dosya bırak düzenle çevir küçült araçlar"),
  e("convert", "Dönüştürücü", "convert", "Video, ses ve görseli başka biçime çevirir.", "mp3 yap mp4 gif yap gif webp png jpg ico mkv çevir dönüştür sıkıştır küçült format değiştir"),
  e("belge", "Belge", "book", "PDF, Word, Excel: çevir, birleştir, böl.", "belge dönüştürücü pdf pdf birleştir pdf böl word excel powerpoint csv markdown sayfa döndür şifre"),
  e("photo", "Fotoğraf", "image", "Kırp, düzelt, yazı ekle, kolaj ve sticker yap.", "fotoğraf düzenleyici resim düzenle kırp filtre kolaj sticker çıkartma arka plan sil arkaplan kaldır bulanık mozaik"),
  e("ses", "Ses Düzenleyici", "wave", "Ses dosyasını kes, yükselt, MP3 kaydet.", "ses kes şarkı kes ses yükselt mp3 ekolayzer zil sesi yavaşlat hızlandır"),
  e("soundpad", "Ses Paneli", "keyboard", "Tuşa bas, ses Discord'da çalsın.", "soundpad ses efekti numpad mikrofondan ses çal meme sesi soundboard"),
  e("voice", "Ses Değiştirici", "voice", "Discord'da sesini değiştir: robot, telsiz, kalın…", "sesimi değiştir robot ses kalın ses ince ses voicemod voice changer karakter sesi"),
  e("gamemode", "Oyun Modu", "bolt", "Tek tıkla oyuna hazırlan; oyun kapanınca geri alınır.", "fps fps arttır performans hızlandır güç planı bildirim sustur oyun takılıyor kasıyor yavaş en hafif optimize bilgisayar kontrol ekran hızı hz xmp"),
  e("ping", "Bağlantı Testi", "network", "Lag sende mi, sunucuda mı?", "ping lag gecikme internet yavaş internet testi hız kayıp modem takılma"),
  e("install", "Format", "install", "Formattan sonra programların tek tıkla kurulsun.", "format sonrası kurulum program kur program indir usb format kiti yeni bilgisayar"),
  e("uninstall", "Program Kaldırıcı", "trash", "Programı artıklarıyla kaldırır.", "program kaldır program sil sil kaldırıcı uninstall artık temizle revo"),
  e("yenilikler", "Yenilikler", "sparkle", "Uygulamaya en son ne eklendi.", "yeni ne var yeni özellik son eklenen güncelleme notları değişiklik sürüm notları changelog"),
  e("settings", "Ayarlar", "gear", "Uygulamanın bütün ayarları.", "kontrol odası seçenekler tercihler ayar"),
];

const EKRAN = new Map(SCREENS.map((x) => [x.id, x]));

export interface NavTab {
  id: string;
  label: string;
  icon: IconName;
  /** Bu sekmenin altındaki ekranlar (birden çoksa sayfanın üstünde küçük geçiş çubuğu çıkar). */
  parts: { id: string; label: string; icon: IconName }[];
}

/** Yan menüdeki bir giriş: bir ya da birkaç sekme. */
export interface NavGroup {
  id: string;
  label: string;
  icon: IconName;
  tabs: NavTab[];
}

export interface NavRoom {
  name: string | null;
  groups: NavGroup[];
}

const parca = (id: string) => {
  const s = EKRAN.get(id)!;
  return { id, label: s.label, icon: s.icon };
};
/** Tek ekranlı sekme: adı ekranın adıdır. */
const t = (id: string): NavTab => ({ ...parca(id), parts: [parca(id)] });
/** Birkaç ekranı toplayan sekme. */
const tt = (label: string, icon: IconName, ...ids: string[]): NavTab => ({ id: ids[0], label, icon, parts: ids.map(parca) });
const g = (id: string, label: string, icon: IconName, ...tabs: NavTab[]): NavGroup => ({ id, label, icon, tabs });
const one = (id: string): NavGroup => ({ ...parca(id), tabs: [t(id)] });

/** Kısa menü: on giriş; sekmeler sayfanın üstünde. Adresler (#ping, #timer…) hep aynı kalır. */
export const NAV: NavGroup[] = [
  one("home"),
  g("games", "Oyunlar", "library", t("library"), t("servers"), tt("Fırsatlar ve Haberler", "gift", "deals", "follow"), t("archive"), tt("İstatistik", "chart", "sessions", "wrapped")),
  one("clips"),
  g("media", "Müzik ve Video", "headphones", t("media"), t("mvideos"), t("videos")),
  one("films"),
  one("football"),
  g("friends", "Arkadaşlar", "users", t("feed"), t("social"), t("profile")),
  g("masa", "Altın Salonu", "dice", t("salon"), t("fun"), t("draw")),
  g("agenda", "Ajanda", "note", t("notes"), t("reminders"), t("timer"), t("lecture")),
  g(
    "tools", "Araçlar", "tool",
    tt("Dosya", "folder", "dosya", "convert", "belge", "photo", "ses"), t("soundpad"), t("voice"),
    tt("Bilgisayar", "monitor", "gamemode", "ping", "install", "uninstall"),
  ),
];

/** Menünün altında hep görünen girişler. */
export const NAV_ALT: NavGroup[] = [one("yenilikler"), one("settings")];

/** Eski, uzun menü (Ayarlar → Görünüm → Eski menü). Adlar yine tek listeden gelir. */
export const NAV_ESKI: NavRoom[] = [
  { name: null, groups: [one("home"), one("social")] },
  {
    name: "Oyun Salonu",
    groups: [g("games", "Oyunlar", "library", t("library"), t("sessions"), t("archive"), t("follow"), t("wrapped")), one("servers"), one("clips"), one("deals"), one("gamemode")],
  },
  {
    name: "Eğlence Salonu",
    groups: [
      g("media", "Müzik ve Video", "headphones", t("mvideos"), t("media"), t("videos")),
      one("feed"), one("films"), one("football"),
      g("masa", "Altın Salonu", "dice", t("salon"), t("fun"), t("draw")),
    ],
  },
  {
    name: "Çalışma Odası",
    groups: [
      g("agenda", "Ajanda", "note", t("notes"), t("lecture"), t("reminders"), t("timer")),
      g("sesgrup", "Ses Paneli", "keyboard", t("soundpad"), t("voice")),
      g("tools", "Araçlar", "tool", t("dosya"), t("ping"), t("install"), t("convert"), t("belge"), t("photo"), t("ses"), t("uninstall")),
    ],
  },
  { name: null, groups: [one("settings")] },
];

const hepsi = (eski: boolean) => (eski ? NAV_ESKI.flatMap((r) => r.groups) : [...NAV, ...NAV_ALT]);

/** Menüdeki sıraya göre tüm ekranlar (sayfa geçişinin yönü için). */
export const NAV_ORDER: string[] = hepsi(false).flatMap((x) => x.tabs.flatMap((y) => y.parts.map((p) => p.id)));

export function groupOf(id: string, eski = false): NavGroup | undefined {
  return hepsi(eski).find((x) => tabOf(id, x));
}

/** Ekranın girişteki sekmesi. */
export function tabOf(id: string, x: NavGroup | undefined): NavTab | undefined {
  return x?.tabs.find((y) => y.parts.some((p) => p.id === id));
}

export function findScreen(id: string): Screen | undefined {
  return EKRAN.get(id);
}

/** Ekranın bulunduğu yerin yazısı: "Müzik ve Video → İndirici". Girişin kendisiyse yalnız adı. */
export function yolu(id: string): string {
  const x = groupOf(id);
  const y = tabOf(id, x);
  const ad = findScreen(id)?.label ?? "";
  if (!x || !y) return ad;
  return [x.label, y.label, ad].filter((v, i, a) => a.indexOf(v) === i).join(" → ");
}

export function roomOf(id: string): string | null {
  return NAV_ESKI.find((r) => r.groups.some((x) => tabOf(id, x)))?.name ?? null;
}
