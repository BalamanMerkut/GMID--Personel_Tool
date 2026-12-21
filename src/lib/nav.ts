// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
import type { IconName } from "./icons";

export interface Screen {
  id: string;
  label: string;
  icon: IconName;
  /** Hazırsa `null`; değilse hangi fazda geleceği. */
  phase: number | null;
  description: string;
}

export interface Room {
  /** Malikâne odası; tek ekranlı odalarda `null`. */
  name: string | null;
  screens: Screen[];
}

export const ROOMS: Room[] = [
  {
    name: null,
    screens: [{ id: "home", label: "Giriş Salonu", icon: "castle", phase: null, description: "" }],
  },
  {
    name: "Oyun Salonu",
    screens: [
      { id: "servers", label: "Sunucular", icon: "server", phase: null,
        description: "GMID topluluğunun oyun sunucuları: kim açık, kaç kişi var, hangi harita. Bağlan'a bas, oyun açılıp sunucuya girsin." },
      { id: "ping", label: "Bağlantı Testi", icon: "network", phase: null,
        description: "Lag sende mi, sunucuda mı? Modem, internet, GMID sunucuları ve Steam'e ping; kayıp ve titremeyle tek cümlelik teşhis. Oyundayken Oyun İçi Panel'den tek tıkla." },
      { id: "library", label: "Kütüphanem", icon: "library", phase: null,
        description: "Steam, Epic ve elle eklediğin oyunlar; kapakları, türleri ve gerçek oynama süreleriyle. Açtığın oyunlar Discord'daki gibi kendiliğinden yakalanır." },
      { id: "sessions", label: "Oturum Geçmişi", icon: "clock", phase: null,
        description: "Hangi gün hangi oyunu ne kadar oynadığın: günlük ve haftalık grafikler, en uzun oturumlar." },
      { id: "archive", label: "Oyun Arşivi", icon: "star", phase: null,
        description: "Oyunlarını 5 kısa soruyla puanla, yorum ve not yaz. Sağdaki filtre kutusuyla türe, etikete ve puana göre bul." },
      { id: "follow", label: "Takip Ettiğim Oyunlar", icon: "bell", phase: null,
        description: "Rust, CS2 gibi oyunları takip et: her oyunun son 3 resmi duyurusu (yama notu, Twitch/Kick Drops, sezon). Yenisi gelince haber verir." },
      { id: "wrapped", label: "GMID Wrapped", icon: "sparkle", phase: null,
        description: "Ayın ya da yılın özeti: kaç saat oynadın, en çok neyi oynadın, gece kuşu musun? Paylaşılabilir bir görsel olarak kaydet." },
      { id: "deals", label: "Fırsatlar", icon: "gift", phase: null,
        description: "Epic, Steam, GOG, PlayStation, Xbox, Ubisoft, EA, Prime Gaming'de ücretsiz oyunlar ve istek listendeki oyunların indirimleri. Yenisi çıkınca haber verir." },
      { id: "clips", label: "Kliplerim", icon: "clip", phase: null,
        description: "NVIDIA Instant Replay, Xbox Game Bar ve Steam kayıtların oyuna göre tek yerde. Dosyalar yerinde kalır, çift tıklayınca açılır." },
      { id: "gamemode", label: "Oyun Modu", icon: "bolt", phase: null,
        description: "Tek tıkla oyuna hazırlan: güç planı, kulaklığa geçiş, mikrofon kilidi, bildirimleri susturma. Oyun kapanınca hepsi geri alınır." },
    ],
  },
  {
    name: null,
    screens: [
      { id: "social", label: "Topluluk", icon: "users", phase: null,
        description: "GMID Discord malikânesi: tanıtım, Discord sunucusuna katıl, Discord ile giriş, üyeler ve arkadaş ekleme." },
      { id: "profile", label: "Profil", icon: "user", phase: null,
        description: "Steam tarzı profil: favori oyunlar, en çok oynananlar, film ve dizi vitrinleri, son etkinlik." },
    ],
  },
  {
    name: "Eğlence Salonu",
    screens: [
      { id: "feed", label: "Sosyal", icon: "sparkle", phase: null,
        description: "Arkadaşlarının son olayları: kim neyi kaç puanladı, kim hangi oyuna girdi. Beğen, yorum yap." },
      { id: "films", label: "Film & Dizi Arşivi", icon: "film", phase: null,
        description: "Film ve dizileri aynı sade kartla puanla; afiş, özet, yönetmen ve oyuncular Vikipedi'den kendiliğinden gelir." },
      { id: "football", label: "Futbol", icon: "trophy", phase: null,
        description: "Süper Lig ve Avrupa ligleri: haftanın maçları, canlı skor ve dakika, golü kimin attığı, puan durumu." },
      { id: "salon", label: "Altın Salonu", icon: "coin", phase: null,
        description: "Altın topla (saatlik, günlük, haftalık ödül), yazı tura ve blackjack oyna; en zenginler listesi. Oyun parasıdır, gerçek para değildir." },
      { id: "fun", label: "Çark & Çekiliş", icon: "wheel", phase: null,
        description: "İsimleri, filmleri ya da oyunları yaz; çarkı çevir (ilk çıkan) ya da eleme yap (son kalan). Kura çek, takımlara böl, zar at, yazı-tura." },
      { id: "draw", label: "Çizim Tahtası", icon: "edit", phase: null,
        description: "Arkadaşına bir şey anlatmak için boş tuval: kalem, ok, kutu, yazı. Ctrl+C ile kopyala, Discord'a Ctrl+V. Ayrı pencerede de açılır." },
      { id: "media", label: "Müzikler", icon: "headphones", phase: null,
        description: "İndirdiğin müzikler: listeler, favoriler, senkron şarkı sözleriyle çal. Başka ekrana geçince altta çalmaya devam eder." },
      { id: "mvideos", label: "Videolar", icon: "film", phase: null,
        description: "İndirdiğin videolar, filmler ve diziler: altyazıyla oynat, kırp, Discord'a hazırla." },
      { id: "videos", label: "Video İndirici", icon: "download", phase: null,
        description: "Bağlantı yapıştır ya da tarayıcıdaki GMID eklentisine tıkla, kaliteyi, dublajı ve altyazıyı seç, indir. Bitenler Medya Oynatıcı'da." },
    ],
  },
  {
    name: "Çalışma Odası",
    screens: [
      { id: "notes", label: "Notlar", icon: "note", phase: null,
        description: "Her yerden Ctrl+Alt+N ile açılan hızlı not, yapışkan notlar ve yapılacaklar listeleri. Kaybolmaz, kendiliğinden kaydedilir." },
      { id: "lecture", label: "Ders Kaydı", icon: "mic", phase: null,
        description: "Online derste (DEBSIS, Zoom, Teams) ya da sınıfta kaydı başlat: hocanın söyledikleri arka planda canlı yazıya dökülür, bitince dakika işaretleriyle Notlar'a kaydedilir. Ses bilgisayardan çıkmaz." },
      { id: "reminders", label: "Hatırlatıcılar", icon: "bell", phase: null,
        description: "\"30 dk sonra\", \"yarın 09:00\" gibi hızlı hatırlatıcılar; Windows bildirimiyle, oyundayken köşede küçük gösterge." },
      { id: "timer", label: "Sayaç", icon: "timer", phase: null,
        description: "Kronometre ve aynı anda birden çok geri sayım. Tepsiden ve Oyun İçi Panel'den başlatılabilir." },
      { id: "audio", label: "Ses & Mikrofon", icon: "speaker", phase: null,
        description: "Kulaklık ve hoparlör arasında tek tık geçiş, mikrofon seviyesi kilidi ve oyundan çıkmadan çalışan kısayollar." },
      { id: "soundpad", label: "Ses Paneli", icon: "mic", phase: null,
        description: "Soundpad gibi: numpad tuşlarına ses ya da şarkı ata, tuşa basınca mikrofondan çalsın; Discord'daki herkes duysun, sen de kulaklıktan duy." },
      { id: "voice", label: "Ses Değiştirici", icon: "wave", phase: null,
        description: "Discord'da sesini değiştir: kalın, ince, robot, telsiz, mağara… Karta bas, hemen geçer; tonu ayarla, kendini kulaklıktan duy." },
      { id: "install", label: "Format Sonrası Kurulum", icon: "install", phase: null,
        description: "Formattan sonra kurulacak programların listesi: tek tıkla hepsini kur ya da USB'ye bir Format Kiti çıkar: formattan sonra programlar ve GMID'in kendisi, ayarları ve geçmişiyle geri gelir." },
      { id: "photo", label: "Fotoğraf Düzenleyici", icon: "image", phase: null,
        description: "Fotoğraf düzenle (kırp, ışık/renk, filtreler, yazı, emoji, çizim, bulanık/mozaik ile gizle, çerçeve, Discord/Instagram boyutları) ve şablonlu kolaj yap: fotoğrafları kutulara sürükle bırak." },
      { id: "belge", label: "Belge Dönüştürücü", icon: "note", phase: null,
        description: "PDF'i Excel'e (tablolar, taranmış sayfalar dahil), Word'e ya da resme çevir; Word/Excel/PowerPoint'i PDF yap; PDF birleştir, böl, sayfa al, döndür; Excel ↔ CSV, Word ↔ Markdown/HTML." },
      { id: "ses", label: "Ses Düzenleyici", icon: "wave", phase: null,
        description: "Ses dosyasını ya da videonun/klibin sesini aç: kes, kırp, sessiz yap, sesi aç/kıs, yavaş açılış/kapanış, inceltip kalınlaştır, hızlandır, ekolayzer; MP3/WAV/M4A/OGG kaydet ya da Ses Paneli'ne ekle." },
      { id: "convert", label: "Dönüştürücü", icon: "convert", phase: null,
        description: "Video, ses ve görselleri başka biçime çevir: MP4→MP3, MKV→MP4, video→GIF, PNG→WEBP… Sürükle bırak, birden çok dosya, kalite ve boyut seçimi." },
      { id: "uninstall", label: "Program Kaldırıcı", icon: "trash", phase: null,
        description: "Programı kendi kaldırıcısıyla kaldır, sonra geride kalan klasör ve kayıt defteri artıklarını katı kurallarla bul ve temizle. Dosyalar Geri Dönüşüm Kutusu'na gider, kayıtlar önce yedeklenir." },
    ],
  },
  {
    name: null,
    screens: [{ id: "settings", label: "Kontrol Odası", icon: "gear", phase: null, description: "" }],
  },
];

export const SCREENS: Screen[] = ROOMS.flatMap((r) => r.screens);

/** Yan menüdeki bir giriş: bir ya da birkaç ekran (birden çoksa menüde altında, ikonlarıyla açılırlar). */
export interface NavGroup {
  id: string;
  label: string;
  icon: IconName;
  /** Ekran kimliği, menüdeki kısa adı ve ikonu; ilki varsayılan. */
  tabs: { id: string; label: string; icon: IconName }[];
}

export interface NavRoom {
  name: string | null;
  groups: NavGroup[];
}

const one = (id: string, label: string, icon: IconName): NavGroup => ({ id, label, icon, tabs: [{ id, label, icon }] });

/** Sade yan menü: ilgili ekranlar tek girişte toplanır. Adresler (#ping, #timer…) aynı kalır. */
export const NAV: NavRoom[] = [
  { name: null, groups: [one("home", "Giriş Salonu", "castle"), one("social", "Topluluk", "users")] },
  {
    name: "Oyun Salonu",
    groups: [
      {
        id: "games",
        label: "Oyunlarım",
        icon: "library",
        tabs: [
          { id: "library", label: "Kütüphane", icon: "grid" },
          { id: "sessions", label: "Oturumlar", icon: "clock" },
          { id: "archive", label: "Puanlarım", icon: "star" },
          { id: "follow", label: "Takip", icon: "bell" },
          { id: "wrapped", label: "Wrapped", icon: "sparkle" },
        ],
      },
      one("servers", "Sunucular", "server"),
      one("clips", "Kliplerim", "clip"),
      one("deals", "Fırsatlar", "gift"),
      one("gamemode", "Oyun Modu", "bolt"),
    ],
  },
  {
    name: "Eğlence Salonu",
    groups: [
      {
        id: "media",
        label: "Medya",
        icon: "headphones",
        tabs: [
          { id: "mvideos", label: "Videolar", icon: "film" },
          { id: "media", label: "Müzikler", icon: "headphones" },
          { id: "videos", label: "İndirici", icon: "download" },
        ],
      },
      one("feed", "Sosyal", "sparkle"),
      one("films", "Film & Dizi", "film"),
      one("football", "Futbol", "trophy"),
      {
        id: "masa",
        label: "Oyun Masası",
        icon: "dice",
        tabs: [
          { id: "salon", label: "Altın Salonu", icon: "coin" },
          { id: "fun", label: "Çark & Çekiliş", icon: "wheel" },
          { id: "draw", label: "Çizim Tahtası", icon: "edit" },
        ],
      },
    ],
  },
  {
    name: "Çalışma Odası",
    groups: [
      {
        id: "agenda",
        label: "Ajanda",
        icon: "note",
        tabs: [
          { id: "notes", label: "Notlar", icon: "note" },
          { id: "lecture", label: "Ders Kaydı", icon: "mic" },
          { id: "reminders", label: "Hatırlatıcılar", icon: "bell" },
          { id: "timer", label: "Sayaç", icon: "timer" },
        ],
      },
      {
        id: "sesgrup",
        label: "Ses Paneli",
        icon: "keyboard",
        tabs: [
          { id: "soundpad", label: "Ses Paneli", icon: "keyboard" },
          { id: "voice", label: "Ses Değiştirici", icon: "wave" },
        ],
      },
      {
        id: "tools",
        label: "Araçlar",
        icon: "tool",
        tabs: [
          { id: "ping", label: "Bağlantı Testi", icon: "network" },
          { id: "install", label: "Format", icon: "install" },
          { id: "convert", label: "Dönüştürücü", icon: "convert" },
          { id: "belge", label: "Belge", icon: "note" },
          { id: "photo", label: "Fotoğraf", icon: "image" },
          { id: "ses", label: "Ses", icon: "wave" },
          { id: "uninstall", label: "Kaldırıcı", icon: "trash" },
        ],
      },
    ],
  },
  { name: null, groups: [one("settings", "Kontrol Odası", "gear")] },
];

/** Menüdeki sıraya göre tüm ekranlar (sayfa geçişinin yönü için). */
export const NAV_ORDER: string[] = NAV.flatMap((r) => r.groups.flatMap((g) => g.tabs.map((t) => t.id)));

export function groupOf(id: string): NavGroup | undefined {
  return NAV.flatMap((r) => r.groups).find((g) => g.tabs.some((t) => t.id === id));
}

export function findScreen(id: string): Screen | undefined {
  return SCREENS.find((s) => s.id === id);
}

export function roomOf(id: string): string | null {
  return ROOMS.find((r) => r.screens.some((s) => s.id === id))?.name ?? null;
}
