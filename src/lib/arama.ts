// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
// Ctrl+K aramasının aklı: günlük dilden yer bulma (ek, eski ad ve yazım hatası toleransı) ve doğrudan yapılan işler.
import type { IconName } from "./icons";
import { SCREENS, yolu } from "./nav";

export const sade = (s: string) =>
  s.toLocaleLowerCase("tr").replace(/ı/g, "i").replace(/ş/g, "s").replace(/ğ/g, "g").replace(/ç/g, "c").replace(/ö/g, "o").replace(/ü/g, "u").replace(/â/g, "a").replace(/î/g, "i").replace(/['’]/g, "");

export interface Yer {
  git: string;
  ad: string;
  alt: string;
  simge: IconName;
  keys: string;
  ek?: string;
}

const y = (git: string, ad: string, alt: string, simge: IconName, keys = ""): Yer => ({ git, ad, alt, simge, keys });

/** Ekranların içindeki yerler ve ayarlar: aramadan doğrudan açılır. */
const DERIN: Yer[] = [
  y("salon:slot", "Malikâne Slotu", "Altın Salonu", "coin", "slot makinesi jackpot kol çek"),
  y("salon:blackjack", "Blackjack", "Altın Salonu", "coin", "21 yirmibir krupiye kart oyunu"),
  y("salon:yazitura", "Yazı Tura", "Altın Salonu", "coin", "yazı tura para at"),
  y("salon:rulet", "Rulet", "Altın Salonu", "coin", "roulette fiş çark kırmızı siyah"),
  y("salon:okey", "Okey", "Altın Salonu", "dice", "taş okey masası"),
  y("salon:bjmasa", "Blackjack Masası", "Altın Salonu", "heart", "blackjack 21 yirmibir online arkadaş 4 kişi krupiye"),
  y("salon:kazik", "Dost Kazığı", "Altın Salonu", "users", "dost kazığı iskambil kart kazık atma pişti 4 kişi eşli ıskarta"),
  y("salon:okey101", "101 Okey", "Altın Salonu", "dice", "yüzbir okey 101 katlamalı seri çift açma taş masası"),
  y("salon:poker", "Poker", "Altın Salonu", "dice", "texas holdem kart masası"),
  y("salon:satranc", "Satranç", "Altın Salonu", "board", "satranç chess şah mat vezir kale fil at piyon rok"),
  y("salon:dama", "Dama", "Altın Salonu", "board", "dama checkers türk daması taş alma"),
  y("salon:tavla", "Tavla", "Altın Salonu", "board", "tavla backgammon zar pul mars şeşbeş"),
  y("salon:emlak", "Malikâne Emlak", "Altın Salonu", "castle", "monopoly emlak tapu mülk oyunu"),
  y("salon:malikane", "Malikânem", "Altın Salonu", "castle", "malikane idle oda geliştir"),
  y("salon:kupalar", "Kupalar", "Altın Salonu", "trophy", "başarım madalya kupa dolabı rozet"),
  y("salon:istatistik", "Oyun istatistiklerin", "Altın Salonu", "chart", "kazanç kayıp istatistik"),
  y("photo:sticker", "Arka planı sil, sticker yap", "Araçlar → Dosya → Fotoğraf", "sparkle", "sticker çıkartma arka plan sil arkaplan kaldır gif sticker"),
  y("photo:sayfa", "Kimlik fotokopisi, A4'e yerleştir", "Araçlar → Dosya → Fotoğraf", "book", "kimlik fotokopi fotokopisi ehliyet önlü arkalı yan yana pdf a4 sayfa tarama tara tarayıcı scan scanner yazıcı yazdır resim yerleştir resimden pdf fotoğraftan pdf"),
  y("photo:collage", "Kolaj yap", "Araçlar → Dosya → Fotoğraf", "grid", "kolaj fotoğraf birleştir şablon"),
  y("voice", "Karakter sesi hazırla", "Araçlar → Ses Değiştirici", "sparkle", "karakter sesi ünlü sesi replik videodan ses çıkar konuşma ayır yapay zeka ses taklit"),
  y("soundpad", "Sanal ses kablosu kur", "Araçlar → Ses Paneli", "keyboard", "vb-cable vbcable cable sanal kablo mikrofondan ses gitmiyor"),
  y("clips", "Ekran görüntülerin", "Klipler", "camera", "ekran görüntüsü screenshot ss al"),
  y("feed", "Birlikte dinle ya da izle", "Arkadaşlar → Akış", "headphones", "birlikte izle birlikte dinle dinleme odası oda aç watch party"),
  y("feed", "Turnuva aç", "Arkadaşlar → Akış", "trophy", "turnuva şampiyona eleme"),
  y("feed", "Oyun gecesi planla", "Arkadaşlar → Akış", "bell", "oyun gecesi plan akşam buluşma"),
  y("sec-oyun", "Bu akşam ne oynasak?", "Arkadaşlarla oylayın", "library", "ne oynasak ne oynayalım ortak oyun oylama oy ver birlikte seç"),
  y("sec-film", "Birlikte ne izlesek?", "Arkadaşlarla oylayın", "film", "ne izlesek birlikte film seç oylama ortak izlenecek"),
  y("films", "Bu akşam ne izlesek?", "Film ve Dizi", "film", "film öner ne izlesem ne izlesek rastgele film dizi öner"),
];

const AYAR: Yer[] = [
  y("settings/genel", "Windows'la başlat ve pencere", "Ayarlar → Genel", "gear", "başlangıç açılışta başlat windows açılış tepsi pencere kapat kapatınca"),
  y("settings/genel", "Bilgisayarı zamanla kapat", "Ayarlar → Genel", "power", "bilgisayarı kapat zamanla kapat yeniden başlat uyku uyut kapanış shutdown pc kapat"),
  y("settings/gorunum", "Yazı ve düğme boyutu", "Ayarlar → Genel", "palette", "yazı boyutu büyüt küçült yakınlaştır zoom punto büyük yazı küçük yazı ölçek 2k 4k okunmuyor"),
  y("settings/gorunum", "Görünüm ve menü", "Ayarlar → Genel", "palette", "arka plan resim gif video renk tema duvar kağıdı görünüm menü düzenle eski menü sırala gizle"),
  y("settings/bildirimler", "Bildirimler", "Ayarlar → Genel", "bell", "bildirim uyarı ses sustur kapat haber"),
  y("settings/topluluk", "Hesap ve paylaşım", "Ayarlar → Hesap", "users", "hesap gizlilik paylaşım discord giriş çıkış yap neyi görsünler sunucu aç davet"),
  y("settings/ses", "Kulaklık, hoparlör, mikrofon", "Ayarlar → Ses ve mikrofon", "speaker", "ses ve mikrofon kulaklık hoparlör mikrofon kilit ses çıkışı ses kıs uygulama sesi karıştırıcı mikser"),
  y("settings/dikte", "Sesle yazma", "Ayarlar → Ses ve mikrofon", "mic", "sesle yaz konuşarak yaz dikte whisper sesle yazma nvidia hızlandır"),
  y("settings/usak", "Uşak: sesle iş yaptır", "Ayarlar → Ses ve mikrofon", "mic", "edgar jarvis uşak asistan tuşla ctrl alt sesli asistan bilgisayarı sesle kapat adı değiştir"),
  y("settings/usak", "Kendi sesli komutların", "Ayarlar → Ses ve mikrofon", "calc", "hesap makinesi hesapla topla çarp sesli komut kendi komutum"),
  y("settings/oyunlar", "Oyun algılama", "Ayarlar → Oyun ve klip", "library", "oyun algılama oyunu tanımıyor klip klasörü steam epic klasör"),
  y("settings/klip", "Klip kaydı", "Ayarlar → Oyun ve klip", "clip", "klip kaydet klip kaydı son dakika kayıt süresi kalite fps 144 replay"),
  y("settings/sunucular", "Sunucu listesi", "Ayarlar → Oyun ve klip", "server", "sunucu listesi adres"),
  y("settings/indirici", "İndirme klasörü ve ayarları", "Ayarlar → İndirme ve internet", "download", "yt-dlp ffmpeg aynı anda indirici ayar"),
  y("settings/indirici", "Tarayıcı eklentisi ve reklam engelleyici", "Ayarlar → İndirme ve internet", "shield", "eklenti chrome opera reklam engelle reklam engelleyici adblock tarayıcı uzantı"),
  y("settings/ag", "DNS değiştir, internet hızını ölç", "Ayarlar → İndirme ve internet", "network", "dns internet yavaş cloudflare google adguard hız ölç internet hızı"),
  y("settings/kisayollar", "Kısayol tuşları", "Ayarlar → Kısayollar", "keyboard", "kısayol tuş ata klavye hotkey kombinasyon oyun içi panel tuşu"),
  y("settings/sistem", "Sistem özellikleri ve sürücü", "Ayarlar → Bilgisayar ve yedek", "monitor", "sistem donanım işlemci ekran kartı sürücü güncelle nvidia driver ram anakart disk monitör sıcaklık derece"),
  y("settings/veri", "Yedek al, geri yükle", "Ayarlar → Bilgisayar ve yedek", "shield", "yedek geri yükle klasör günlük log veri taşı"),
  y("settings/hakkinda", "Güncelleme ve sürüm", "Ayarlar → Bilgisayar ve yedek", "download", "güncelle güncelleme sürüm hakkında yeni sürüm"),
  y("settings/hakkinda", "Sorun bildir", "Ayarlar → Bilgisayar ve yedek", "flag", "sorun hata rapor bozuk çalışmıyor destek şikayet"),
];

export const YERLER: Yer[] = [
  ...SCREENS.map((s) => {
    const yol = yolu(s.id);
    return { git: s.id, ad: s.label, alt: yol === s.label ? "" : yol, simge: s.icon, keys: s.keys, ek: s.description };
  }),
  ...DERIN,
  ...AYAR,
];

/** Harf farkı (en çok `en`); yazım hatası toleransı için. */
function fark(a: string, b: string, en: number): number {
  if (Math.abs(a.length - b.length) > en) return en + 1;
  let on = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const s = [i];
    for (let j = 1; j <= b.length; j++) s[j] = Math.min(on[j] + 1, s[j - 1] + 1, on[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    on = s;
  }
  return on[b.length];
}

const DOLGU = new Set(["bir", "bu", "ve", "ile", "icin", "nasil", "nerede", "nereden", "ne", "mi", "mu", "ac", "yap", "istiyorum", "lazim", "bana", "de", "da", "sey"]);
const kelimeler = (s: string) => sade(s).split(/[^a-z0-9&+-]+/).filter(Boolean);

/** Bir kelimenin bir söz listesine uyumu: 0 (yok) – 1 (aynısı). */
function uyum(w: string, ks: string[]): number {
  let en = 0;
  for (const k of ks) {
    let p = 0;
    if (k === w) p = 1;
    else if (k.startsWith(w)) p = w.length >= 2 ? 0.75 : 0;
    // Türkçe ekler: "kaydet/kaydı", "yavaşladı/yavaş".
    else if (w.length >= 4 && k.length >= 3 && w.startsWith(k)) p = 0.65;
    else if (w.length >= 5 && k.length >= 5 && w.slice(0, 4) === k.slice(0, 4)) p = 0.4;
    else if (w.length >= 5 && fark(w, k, w.length >= 8 ? 2 : 1) <= (w.length >= 8 ? 2 : 1)) p = 0.45;
    if (p > en) en = p;
  }
  return en;
}

const DIZIN = YERLER.map((yer) => ({ yer, ad: kelimeler(yer.ad), keys: kelimeler(yer.keys), ek: kelimeler(yer.ek ?? ""), adS: sade(yer.ad), keyS: ` ${sade(yer.keys)} ` }));

/** En uygun yerler, en iyisi başta. */
export function yerBul(soru: string, en = 6): Yer[] {
  const tam = sade(soru.trim());
  const hepsi = kelimeler(soru);
  if (!hepsi.length) return [];
  const w = hepsi.filter((x) => !DOLGU.has(x));
  const kel = w.length ? w : hepsi;
  const sonuc = DIZIN.map(({ yer, ad, keys, ek, adS, keyS }) => {
    let puan = 0;
    let bulunan = 0;
    for (const k of kel) {
      const p = Math.max(uyum(k, ad) * 3, uyum(k, keys) * 2, uyum(k, ek) * 0.8);
      if (p > 0.6) bulunan++;
      puan += p;
    }
    puan = (puan / kel.length) * (bulunan / kel.length);
    if (adS === tam) puan += 6;
    else if (adS.startsWith(tam)) puan += 2;
    if (keyS.includes(` ${tam} `)) puan += 3;
    else if (tam.length >= 3 && keyS.includes(` ${tam}`)) puan += 1;
    return { yer, puan };
  })
    .filter((x) => x.puan > 0.55)
    .sort((a, b) => b.puan - a.puan);
  const ust = sonuc[0]?.puan ?? 0;
  const gorulen = new Set<string>();
  return sonuc
    .filter((x) => x.puan >= ust * 0.3 && !gorulen.has(x.yer.git + x.yer.ad) && gorulen.add(x.yer.git + x.yer.ad))
    .slice(0, en)
    .map((x) => x.yer);
}

const SAYI: Record<string, number> = { bir: 1, iki: 2, uc: 3, dort: 4, bes: 5, on: 10, onbes: 15, yirmi: 20, otuz: 30, kirk: 40, kirkbes: 45, elli: 50, altmis: 60, yarim: 0.5, bucuk: 0.5 };

/** "15 dk", "1,5 saat", "yarım saat", "1 saat 20 dk" → milisaniye; yoksa null. */
export function sureOku(s: string): number | null {
  const t = sade(s);
  let ms = 0;
  const re = /(\d+(?:[.,]\d+)?|[a-z]+)\s*(saniye|sn|dakika|dk|saat|sa)\b/g;
  for (const m of t.matchAll(re)) {
    const n = /^\d/.test(m[1]) ? parseFloat(m[1].replace(",", ".")) : SAYI[m[1]];
    if (n === undefined) continue;
    ms += n * (m[2] === "sn" || m[2] === "saniye" ? 1000 : m[2] === "dk" || m[2] === "dakika" ? 60_000 : 3_600_000);
  }
  return ms > 0 && ms <= 30 * 86_400_000 ? Math.round(ms) : null;
}

/** "18:30", "21.00" → bugün (geçtiyse yarın) o saat. "yarın 9:00" da olur. */
export function saatOku(s: string, simdi = Date.now()): number | null {
  const t = sade(s);
  const m = t.match(/\b([01]?\d|2[0-3])[:.]([0-5]\d)\b/);
  if (!m) return null;
  const d = new Date(simdi);
  d.setHours(+m[1], +m[2], 0, 0);
  if (/\byarin\b/.test(t) || d.getTime() <= simdi) d.setDate(d.getDate() + 1);
  return d.getTime();
}
