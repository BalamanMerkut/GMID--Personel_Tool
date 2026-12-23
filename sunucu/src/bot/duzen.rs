// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Topluluk sunucusu düzeni: `/kur öneri` hangi GMID kanallarının olduğunu/eksik olduğunu gösterir,
//! `/kur yap` eksikleri kategorileriyle kurar. **Var olan hiçbir kanala, role dokunmaz, silmez.**
//! Sıralama ve temizlik ayrıdır: bkz. `toparla` (`/kur düzenle`).
//!
//! Sıra büyük toplulukların düzenine göre: önce okunacaklar (giriş, haberler, yayıncılar), sonra yardım, en altta
//! insanların uzun kaldığı sohbet ve oyun. Her kanalın tek işi ve üstünde tek cümlelik açıklaması var (`konu`).
//!
//! - 🏰 GİRİŞ (herkes okur, yalnız bot yazar): hoş-geldin (karşılama kartları ve rol seçme paneli), kurallar, sunucu-durumu
//! - 📢 DUYURULAR (herkes okur, yalnız bot yazar): ücretsiz-oyunlar, yama-notları, gmid-güncelleme, yayın-bildirim, futbol
//! - 🎥 İÇERİK ÜRETİCİ: 🎥 Yayıncı Odası (herkes görür, yalnız YouTuber/Yayıncı girer), içerik-sohbet
//! - 🌐 Sosyal Medya (herkes okur, yalnız bot yazar): bildirimler, youtube, kick, twitch, instagram, x
//! - 🛡️ YETKİLİ (gizli, yalnız yetkililer): yetkili-sohbet, denetim-kaydı, destek-kayıt, 🔊 Yetkili Odası
//! - 🎫 DESTEK: destek (salt okunur; içine destek paneli konur)
//! - 💬 SOHBET: genel-sohbet, ➕ Sohbet Odası Kur
//! - 🗿 meme/geek: videolar, fotoğraflar, postlar
//! - 🎮 OYUN: oyun-sohbet, oyuncu-ara, bot-komutları, ➕ Oyun Odası Kur
//!
//! "Odası Kur" kanalına giren kişiye o kategoride kendi odası açılır (ses kanalının yazı sohbeti de içindedir);
//! son kişi çıkınca oda silinir.
//!
//! Yetkili rolü yoksa "Yetkili", içerik üretici rolleri yoksa "YouTuber" ve "Yayıncı" rolleri açılır.

use super::{
    destek, duyuru, futbol, karsilama, kayit, kur_kanali_mi, lfg, oyun_durum, sohbet_odasi_mi,
    temizlik, yayin, Bot, Durum, Kanal,
};
use serde_json::{json, Value};
use std::collections::HashMap;

const GOR: u64 = 1 << 10;
const YAZ: u64 = 1 << 11;
const BAGLANTI: u64 = 1 << 14;
const GECMIS: u64 = 1 << 16;
const BAGLAN: u64 = 1 << 20;
const KONUS: u64 = 1 << 21;
const BOT_IZIN: u64 = GOR | YAZ | BAGLANTI | GECMIS | BAGLAN | KONUS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Izin {
    Acik,
    /// Herkes okur, yalnız bot yazar.
    SaltOkunur,
    /// Yalnız yetkililer görür.
    Gizli,
    /// Herkes görür, yalnız içerik üreticiler girer.
    Kilitli,
    /// Yalnız içerik üreticiler görür.
    Uretici,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Oge {
    pub kategori: &'static str,
    pub ad: &'static str,
    pub tur: u64,
    pub izin: Izin,
    pub var: bool,
    /// Bu işi gören kanallar (en eskisi önce).
    pub kanallar: Vec<String>,
}

/// Yukarıdan aşağıya sıra da budur.
pub(super) const KATEGORILER: [(&str, &str, Izin); 9] = [
    ("giriş", "🏰 GİRİŞ", Izin::SaltOkunur),
    ("duyuru", "📢 DUYURULAR", Izin::SaltOkunur),
    ("içerik", "🎥 İÇERİK ÜRETİCİ", Izin::Acik),
    ("sosyal", "🌐 Sosyal Medya", Izin::SaltOkunur),
    ("yetkili", "🛡️ YETKİLİ", Izin::Gizli),
    ("destek", "🎫 DESTEK", Izin::Acik),
    ("sohbet", "💬 SOHBET", Izin::Acik),
    ("meme", "🗿 meme/geek", Izin::Acik),
    ("oyun", "🎮 OYUN", Izin::Acik),
];

/// Adı (harf ve rakamlar, küçük) verilenlerden biriyle aynı yazı kanalı mı? ("📺│youtube" = "youtube")
fn adi(k: &Kanal, l: &[&str]) -> bool {
    let ad = harfler(&k.ad);
    k.tur == 0 && l.iter().any(|x| ad == *x)
}

/// Yalnız harf ve rakamlar, küçük: "💬│Genel-Sohbet" → "genelsohbet".
fn harfler(s: &str) -> String {
    kucuk(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Kanalın üstünde yazan tek cümlelik açıklama.
pub(super) fn konu(ad: &str) -> Option<&'static str> {
    Some(match ad {
        "hoş-geldin" => "Malikâneye hoş geldiniz. İlgi alanlarınızı buradan seçin.",
        "kurallar" => "Herkesin rahat etmesi için kısa kurallar.",
        "sunucu-durumu" => "Oyun sunucuları açık mı, kaç kişi içeride?",
        "ücretsiz-oyunlar" => "Şu an ücretsiz alınabilen oyunlar ve son günleri.",
        "yama-notları" => "Takip ettiğimiz oyunların güncellemeleri. Oyun eklemek: /yama ekle",
        "gmid-güncelleme" => "GMID Tool'un yeni sürümleri.",
        "yayın-bildirim" => "Yayıncılarımız yayına girince burada haber verilir.",
        "futbol" => "Maç sonuçları, puan durumu ve fikstür.",
        "içerik-sohbet" => "İçerik üreticilerin kendi arasındaki sohbeti.",
        "bildirimler" => "Bütün sosyal medya paylaşımları.",
        "yetkili-sohbet" => "Yalnız yetkililer görür. Bot önemli işleri burada sorar.",
        "denetim-kaydı" => "Sunucuda kim ne yaptı: kanal, rol, mesaj ve üye kayıtları.",
        "destek-kayıt" => "Kapanan destek taleplerinin kaydı.",
        "destek" => "Yardım isterseniz düğmeye basın, size özel bir kanal açılır.",
        "genel-sohbet" => "Oyun dışında her şey: gündem, günlük hayat, sohbet.",
        "videolar" => "Komik ve güzel videolar.",
        "fotoğraflar" => "Fotoğraflar ve ekran görüntüleri.",
        "postlar" => "Memeler ve paylaşımlar.",
        "oyun-sohbet" => "Oyunlar hakkında konuşma: taktik, haber, öneri.",
        "oyuncu-ara" => "Takım kurmak için düğmeye basın, koltuklar dolunca başlayın.",
        "bot-komutları" => "Bot komutlarını burada kullanın, öteki kanallar temiz kalsın.",
        _ => return None,
    })
}

/// Küçük harf ("İ" → "i", birleşik nokta olmadan).
pub(super) fn kucuk(s: &str) -> String {
    s.to_lowercase().replace("i\u{307}", "i")
}

pub(super) fn icerir(ad: &str, l: &[&str]) -> bool {
    let ad = kucuk(ad);
    l.iter().any(|x| ad.contains(x))
}

fn destek_paneli_mi(k: &Kanal) -> bool {
    k.tur == 0
        && icerir(&k.ad, &["destek", "talep"])
        && !icerir(&k.ad, &["kayıt", "kayit", "log", "arşiv", "arsiv"])
        && !k.ad.contains("talep-")
}

pub(super) fn rol_uretici(ad: &str) -> bool {
    icerir(
        ad,
        &[
            "youtuber",
            "yayıncı",
            "yayinci",
            "streamer",
            "içerik üretici",
            "icerik uretici",
        ],
    )
}

impl Durum {
    /// Sunucudaki düzen: her öğe için var mı.
    pub(super) fn plan(&self, sunucu: &str) -> Vec<Oge> {
        let mut kanallar: Vec<(&String, &Kanal)> = self
            .kanallar
            .iter()
            .filter(|(_, k)| k.sunucu == sunucu)
            .collect();
        kanallar.sort_by_key(|(id, _)| (id.len(), id.as_str()));
        let var = |f: &dyn Fn(&Kanal) -> bool| -> Vec<String> {
            kanallar
                .iter()
                .filter(|(_, k)| f(k))
                .map(|(id, _)| id.to_string())
                .collect()
        };
        // Sohbet kanalları: adı şablondakiyle aynı olan, yoksa en eskisi. Kategorideki benzer adlı ötekiler
        // şablonda sayılmaz; `/kur öneri` ve `/kur düzenle` onları listeler.
        let en_iyi = |ad: &str, f: &dyn Fn(&Kanal) -> bool| -> Vec<String> {
            let v: Vec<&(&String, &Kanal)> = kanallar.iter().filter(|(_, k)| f(k)).collect();
            v.iter()
                .find(|(_, k)| harfler(&k.ad) == harfler(ad))
                .or(v.first())
                .map(|(id, _)| id.to_string())
                .into_iter()
                .collect()
        };
        let oge = |kategori, ad, tur, izin, kanallar: Vec<String>| Oge {
            kategori,
            ad,
            tur,
            izin,
            var: !kanallar.is_empty(),
            kanallar,
        };
        vec![
            oge(
                "giriş",
                "hoş-geldin",
                0,
                Izin::SaltOkunur,
                var(&|k| karsilama::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "giriş",
                "kurallar",
                0,
                Izin::SaltOkunur,
                var(&|k| (k.tur == 0 || k.tur == 5) && icerir(&k.ad, &["kural", "rules"])),
            ),
            oge(
                "giriş",
                "sunucu-durumu",
                0,
                Izin::SaltOkunur,
                var(&|k| oyun_durum::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "duyuru",
                "ücretsiz-oyunlar",
                0,
                Izin::SaltOkunur,
                var(&|k| duyuru::kanal_turu(&k.ad, k.tur) == Some(duyuru::Tur::Ucretsiz)),
            ),
            oge(
                "duyuru",
                "yama-notları",
                0,
                Izin::SaltOkunur,
                var(&|k| duyuru::kanal_turu(&k.ad, k.tur) == Some(duyuru::Tur::Yama)),
            ),
            oge(
                "duyuru",
                "gmid-güncelleme",
                0,
                Izin::SaltOkunur,
                var(&|k| duyuru::kanal_turu(&k.ad, k.tur) == Some(duyuru::Tur::Gmid)),
            ),
            oge(
                "duyuru",
                "yayın-bildirim",
                0,
                Izin::SaltOkunur,
                var(&|k| yayin::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "duyuru",
                "futbol",
                0,
                Izin::SaltOkunur,
                var(&|k| futbol::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "içerik",
                "🎥 Yayıncı Odası",
                2,
                Izin::Kilitli,
                var(&|k| {
                    k.tur == 2
                        && icerir(
                            &k.ad,
                            &["yayıncı", "yayinci", "youtuber", "içerik", "icerik"],
                        )
                }),
            ),
            oge(
                "içerik",
                "içerik-sohbet",
                0,
                Izin::Uretici,
                en_iyi("içerik-sohbet", &|k| {
                    k.tur == 0 && icerir(&k.ad, &["içerik", "icerik", "youtuber"])
                }),
            ),
            oge(
                "sosyal",
                "bildirimler",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["bildirimler", "sosyalmedya"])),
            ),
            oge(
                "sosyal",
                "youtube",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["youtube"])),
            ),
            oge(
                "sosyal",
                "kick",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["kick"])),
            ),
            oge(
                "sosyal",
                "twitch",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["twitch"])),
            ),
            oge(
                "sosyal",
                "instagram",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["instagram"])),
            ),
            oge(
                "sosyal",
                "x",
                0,
                Izin::SaltOkunur,
                var(&|k| adi(k, &["x", "twitter"])),
            ),
            oge(
                "yetkili",
                "yetkili-sohbet",
                0,
                Izin::Gizli,
                en_iyi("yetkili-sohbet", &|k| {
                    k.tur == 0 && icerir(&k.ad, &["yetkili", "staff", "moderatör", "moderator"])
                }),
            ),
            oge(
                "yetkili",
                "denetim-kaydı",
                0,
                Izin::Gizli,
                var(&|k| kayit::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "yetkili",
                "destek-kayıt",
                0,
                Izin::Gizli,
                var(&|k| {
                    k.tur == 0
                        && icerir(&k.ad, &["destek", "talep"])
                        && icerir(&k.ad, &["kayıt", "kayit", "log", "arşiv", "arsiv"])
                }),
            ),
            oge(
                "yetkili",
                "🔊 Yetkili Odası",
                2,
                Izin::Gizli,
                var(&|k| k.tur == 2 && icerir(&k.ad, &["yetkili", "staff", "moderatör"])),
            ),
            oge(
                "destek",
                "destek",
                0,
                Izin::SaltOkunur,
                var(&|k| destek_paneli_mi(k)),
            ),
            oge(
                "sohbet",
                "genel-sohbet",
                0,
                Izin::Acik,
                en_iyi("genel-sohbet", &|k| {
                    k.tur == 0
                        && icerir(&k.ad, &["sohbet", "genel", "general", "chat"])
                        && !icerir(
                            &k.ad,
                            &[
                                "yetkili", "staff", "moderat", "içerik", "icerik", "youtuber",
                                "oyun", "game", "gaming",
                            ],
                        )
                }),
            ),
            oge(
                "sohbet",
                "➕ Sohbet Odası Kur",
                2,
                Izin::Acik,
                var(&|k| kur_kanali_mi(k) && sohbet_odasi_mi(&k.ad)),
            ),
            oge(
                "meme",
                "videolar",
                0,
                Izin::Acik,
                var(&|k| adi(k, &["videolar", "video"])),
            ),
            oge(
                "meme",
                "fotoğraflar",
                0,
                Izin::Acik,
                var(&|k| adi(k, &["fotoğraflar", "fotograflar", "foto"])),
            ),
            oge(
                "meme",
                "postlar",
                0,
                Izin::Acik,
                var(&|k| adi(k, &["postlar", "memeler", "meme"])),
            ),
            oge(
                "oyun",
                "oyun-sohbet",
                0,
                Izin::Acik,
                en_iyi("oyun-sohbet", &|k| {
                    k.tur == 0
                        && icerir(&k.ad, &["oyun", "game", "gaming"])
                        && icerir(&k.ad, &["sohbet", "chat"])
                }),
            ),
            oge(
                "oyun",
                "oyuncu-ara",
                0,
                Izin::Acik,
                var(&|k| lfg::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "oyun",
                "bot-komutları",
                0,
                Izin::Acik,
                var(&|k| temizlik::kanal_mi(&k.ad, k.tur)),
            ),
            oge(
                "oyun",
                "➕ Oyun Odası Kur",
                2,
                Izin::Acik,
                var(&|k| kur_kanali_mi(k) && !sohbet_odasi_mi(&k.ad)),
            ),
        ]
    }

    /// GMID kategorileri: anahtar → kanal kimliği (en eskisi).
    pub(super) fn gmid_kategorileri(&self, sunucu: &str) -> HashMap<&'static str, String> {
        KATEGORILER
            .iter()
            .filter_map(|(anahtar, _, _)| {
                self.kanallar
                    .iter()
                    .filter(|(_, k)| {
                        k.sunucu == sunucu && k.tur == 4 && kucuk(&k.ad).contains(anahtar)
                    })
                    .map(|(id, _)| id.clone())
                    .min()
                    .map(|id| (*anahtar, id))
            })
            .collect()
    }

    fn uretici_rolleri(&self, sunucu: &str) -> Vec<String> {
        let mut v: Vec<String> = self
            .roller
            .iter()
            .filter(|(_, r)| r.sunucu == sunucu && !r.yonetilen && rol_uretici(&r.ad))
            .map(|(id, _)| id.clone())
            .collect();
        v.sort();
        v
    }
}

/// Bir izin türü için kanal izinleri.
pub fn izinler(
    izin: Izin,
    sunucu: &str,
    bot: &str,
    yetkili: &[String],
    uretici: &[String],
) -> Value {
    let rol = |id: &str, allow: u64, deny: u64| json!({ "id": id, "type": 0, "allow": allow.to_string(), "deny": deny.to_string() });
    let mut v = Vec::new();
    let (herkes_red, liste, izin_ver): (u64, &[String], u64) = match izin {
        Izin::Acik => return json!([]),
        Izin::SaltOkunur => (YAZ, &[], 0),
        Izin::Gizli => (GOR, yetkili, GOR | YAZ | GECMIS | BAGLAN | KONUS),
        Izin::Kilitli => (BAGLAN, uretici, GOR | BAGLAN | KONUS),
        Izin::Uretici => (GOR, uretici, GOR | YAZ | GECMIS),
    };
    v.push(rol(sunucu, 0, herkes_red));
    for r in liste {
        v.push(rol(r, izin_ver, 0));
    }
    if !bot.is_empty() {
        v.push(json!({ "id": bot, "type": 1, "allow": BOT_IZIN.to_string(), "deny": "0" }));
    }
    json!(v)
}

pub fn oneri_yazisi(plan: &[Oge]) -> String {
    let mut s = String::from("**GMID sunucu düzeni**\n");
    for (anahtar, baslik, _) in KATEGORILER {
        s += &format!("\n**{baslik}**\n");
        for o in plan.iter().filter(|o| o.kategori == anahtar) {
            let simge = if o.var { "✅" } else { "▫️" };
            let ad = if o.tur == 2 {
                o.ad.to_string()
            } else {
                format!("#{}", o.ad)
            };
            s += &format!("{simge} {ad}\n");
        }
    }
    let eksik = plan.iter().filter(|o| !o.var).count();
    if eksik == 0 {
        s += "\nHer şey kurulu. 👍";
    } else {
        s += &format!(
            "\n{eksik} eksik var. `/kur yap` yazarsan yalnız eksikleri kurarım; `/kur düzenle` ayrıca sıraya koyar."
        );
    }
    s
}

impl Bot {
    fn rol_ac(&self, sunucu: &str, ad: &str, renk: u32, izin: u64) -> Option<String> {
        let govde =
            json!({ "name": ad, "color": renk, "hoist": true, "permissions": izin.to_string() });
        match self
            .rest
            .iste("POST", &format!("/guilds/{sunucu}/roles"), Some(&govde))
        {
            Ok(v) => v["id"].as_str().map(String::from),
            Err(e) => {
                eprintln!("[bot] Rol açılamadı ({ad}): {e}");
                None
            }
        }
    }

    pub(super) fn kurulum(&self, id: &str, token: &str, sunucu: &str, eylem: &str) {
        if eylem == "düzenle" {
            return self.duzenle_komutu(id, token, sunucu);
        }
        if eylem == "giriş" {
            return self.giris_komutu(id, token, sunucu);
        }
        if eylem == "kurallar" {
            return self.kural_penceresi(id, token, sunucu);
        }
        if eylem != "yap" {
            self.sonra_yanitla(id, token, sunucu, |b, g| {
                let m = oneri_yazisi(&b.durum().plan(g));
                format!("{m}\n{}", b.fazlalar_yazisi(g))
            });
            return;
        }
        let bekle = json!({ "type": 5, "data": { "flags": 64 } });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
            return;
        }
        let (metin, _) = self.kurulum_yap(sunucu);
        let uyg = self.durum().uygulama.clone();
        let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde)) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }

    /// Bot bu sunucuyu ilk kez görüyorsa düzeni kendisi kurar ve kayıt kanalına yazar. Tamamı kurulamadıysa
    /// (ör. eski davetle izin yok) bir sonraki bağlanışta yeniden dener.
    pub(super) fn oto_kurulum(&self, sunucu: &str) {
        let kuruldu = self
            .s
            .db()
            .0
            .query_row(
                "SELECT 1 FROM bot_kurulan WHERE sunucu = ?1",
                [sunucu],
                |_| Ok(()),
            )
            .is_ok();
        if kuruldu {
            return;
        }
        let (metin, tamam) = self.kurulum_yap(sunucu);
        eprintln!("[bot] Sunucu düzeni kendiliğinden: {metin}");
        if tamam {
            let _ = self.s.db().0.execute(
                "INSERT OR IGNORE INTO bot_kurulan (sunucu, zaman) VALUES (?1, ?2)",
                rusqlite::params![sunucu, crate::db::simdi()],
            );
        }
        if metin.starts_with("Her şey zaten") {
            return;
        }
        let kanal = self.durum().kayit_kanali(sunucu);
        if let Some(k) = kanal {
            let govde = json!({ "content": format!("🛠️ **GMID botu sunucuyu kendisi düzenledi.**\n{metin}"),
                                "allowed_mentions": { "parse": [] } });
            let _ = self
                .rest
                .iste("POST", &format!("/channels/{k}/messages"), Some(&govde));
        }
    }

    /// Komut bir kanala yazacaksa ve o kanal yoksa önce eksik düzeni kurar; yanıtın başına eklenecek not.
    pub(super) fn kanal_yoksa_kur(&self, sunucu: &str, eylem: &str, kanal: &str) -> String {
        if sunucu.is_empty() || eylem != "ekle" {
            return String::new();
        }
        let eksik = self
            .durum()
            .plan(sunucu)
            .iter()
            .any(|o| o.ad == kanal && !o.var);
        if !eksik {
            return String::new();
        }
        let (metin, _) = self.kurulum_yap(sunucu);
        format!("{metin}\n\n")
    }

    /// Eksikleri kurar; (yanıt metni, hepsi kuruldu mu).
    pub(super) fn kurulum_yap(&self, sunucu: &str) -> (String, bool) {
        self.kurulum_yap_yalniz(sunucu, None)
    }

    /// `yalniz`: yalnız bu kanal (yönetici ötekileri bilerek sildiyse geri açılmasın).
    pub(super) fn kurulum_yap_yalniz(&self, sunucu: &str, yalniz: Option<&str>) -> (String, bool) {
        let (plan, bot, mut yetkili, mut uretici, mevcut_kat) = {
            let d = self.durum();
            let kat = d.gmid_kategorileri(sunucu);
            (
                d.plan(sunucu),
                d.kendi_id.clone(),
                d.yetkili_rolleri(sunucu).0,
                d.uretici_rolleri(sunucu),
                kat,
            )
        };
        let eksik: Vec<&Oge> = plan
            .iter()
            .filter(|o| !o.var && yalniz.is_none_or(|a| a == o.ad))
            .collect();
        if eksik.is_empty() {
            return ("Her şey zaten kurulu. 👍".into(), true);
        }
        let mut yapilan: Vec<String> = Vec::new();
        let mut hata: Vec<String> = Vec::new();
        if yetkili.is_empty() && eksik.iter().any(|o| o.izin == Izin::Gizli) {
            // Mesajları Yönet + Üyeleri Taşı (botun kendisinde olan izinler).
            if let Some(r) = self.rol_ac(sunucu, "Yetkili", 0x3BA55D, (1 << 13) | (1 << 24)) {
                yetkili.push(r);
                yapilan.push("@Yetkili rolü".into());
            }
        }
        if uretici.is_empty()
            && eksik
                .iter()
                .any(|o| matches!(o.izin, Izin::Kilitli | Izin::Uretici))
        {
            for (ad, renk) in [("YouTuber", 0xFF0033), ("Yayıncı", 0x9146FF)] {
                if let Some(r) = self.rol_ac(sunucu, ad, renk, 0) {
                    uretici.push(r);
                    yapilan.push(format!("@{ad} rolü"));
                }
            }
        }
        let mut kategoriler = mevcut_kat;
        let yol = format!("/guilds/{sunucu}/channels");
        for (anahtar, baslik, izin) in KATEGORILER {
            let ogeler: Vec<&&Oge> = eksik.iter().filter(|o| o.kategori == anahtar).collect();
            if ogeler.is_empty() {
                continue;
            }
            if !kategoriler.contains_key(anahtar) {
                match self.kategori_ac(
                    sunucu,
                    baslik,
                    izinler(izin, sunucu, &bot, &yetkili, &uretici),
                ) {
                    Ok(k) => {
                        kategoriler.insert(anahtar, k);
                    }
                    Err(e) => hata.push(format!("{baslik}: {e}")),
                }
            }
            for o in ogeler {
                let mut govde = json!({ "name": o.ad, "type": o.tur,
                    "permission_overwrites": izinler(o.izin, sunucu, &bot, &yetkili, &uretici) });
                if let Some(k) = kategoriler.get(anahtar) {
                    govde["parent_id"] = json!(k);
                }
                if let Some(k) = konu(o.ad) {
                    govde["topic"] = json!(k);
                }
                match self.rest.iste("POST", &yol, Some(&govde)) {
                    Ok(v) => {
                        // Komutlar (ör. /yama ekle) yeni kanalı hemen bulsun.
                        self.tanit(&v, sunucu);
                        yapilan.push(if o.tur == 2 {
                            o.ad.to_string()
                        } else {
                            format!("#{}", o.ad)
                        });
                        if o.ad == "hoş-geldin" {
                            if let Some(k) = v["id"].as_str() {
                                let _ = self.rest.iste(
                                    "POST",
                                    &format!("/channels/{k}/messages"),
                                    Some(&karsilama::panel_mesaji()),
                                );
                            }
                        }
                        if o.ad == "destek" {
                            if let Some(k) = v["id"].as_str() {
                                let _ = self.rest.iste(
                                    "POST",
                                    &format!("/channels/{k}/messages"),
                                    Some(&destek::panel_mesaji()),
                                );
                            }
                        }
                    }
                    Err(e) => hata.push(format!("{}: {e}", o.ad)),
                }
            }
        }
        let mut s = if yapilan.is_empty() {
            "Hiçbir şey kurulamadı.".to_string()
        } else {
            format!("✅ Kuruldu: {}", yapilan.join(", "))
        };
        if !hata.is_empty() {
            s += &format!(
                "\n⚠️ Kurulamayanlar: {}\nBotun Kanalları Yönet ve Rolleri Yönet izni olmalı; botun rolü listede yukarıda olmalı.",
                hata.join("; ")
            );
        }
        if !yetkili.is_empty() || !uretici.is_empty() {
            s += "\nYetkililere **Yetkili**, içerik üreticilere **YouTuber** / **Yayıncı** rolünü vermeyi unutma.";
        }
        let tamam = hata.is_empty();
        (s, tamam)
    }

    fn kategori_ac(&self, sunucu: &str, baslik: &str, izinler: Value) -> Result<String, String> {
        let v = self.rest.iste(
            "POST",
            &format!("/guilds/{sunucu}/channels"),
            Some(&json!({ "name": baslik, "type": 4, "permission_overwrites": izinler })),
        )?;
        self.tanit(&v, sunucu);
        Ok(v["id"].as_str().unwrap_or("").to_string())
    }

    /// Kanalları önceden var olduğu için hiç açılmamış GMID kategorilerini açar.
    pub(super) fn kategorileri_tamamla(&self, sunucu: &str) -> Result<(), String> {
        let (plan, var, bot, yetkili, uretici) = {
            let d = self.durum();
            (
                d.plan(sunucu),
                d.gmid_kategorileri(sunucu),
                d.kendi_id.clone(),
                d.yetkili_rolleri(sunucu).0,
                d.uretici_rolleri(sunucu),
            )
        };
        for (anahtar, baslik, izin) in KATEGORILER {
            if !var.contains_key(anahtar) && plan.iter().any(|o| o.kategori == anahtar && o.var) {
                self.kategori_ac(
                    sunucu,
                    baslik,
                    izinler(izin, sunucu, &bot, &yetkili, &uretici),
                )?;
            }
        }
        Ok(())
    }

    /// Açılan kanalı ağ geçidi olayını beklemeden bilinenlere ekler.
    fn tanit(&self, v: &Value, sunucu: &str) {
        if let Some((id, k)) = super::kanal_oku(v, sunucu) {
            self.durum().kanallar.insert(id, k);
        }
    }
}

pub fn komut() -> Value {
    json!({
        "name": "kur",
        "type": 1,
        "description": "GMID sunucu düzeni (kanallar, yetkili ve yayıncı odaları)",
        "contexts": [0],
        "default_member_permissions": "8",
        "options": [
            { "type": 1, "name": "öneri", "description": "Hangi GMID kanalları var, hangileri eksik?" },
            { "type": 1, "name": "yap", "description": "Eksik kanalları kur (var olanlara dokunmaz)" },
            { "type": 1, "name": "düzenle", "description": "Eksikleri kur, sıraya koy, ilgisiz kanal ve rolleri silmek için listele" },
            { "type": 1, "name": "giriş", "description": "Yeni gelene kural onayı ve ilgi alanı seçme ekranı" },
            { "type": 1, "name": "kurallar", "description": "Sunucu kurallarını yaz ya da değiştir" },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kanal(ad: &str, tur: u64) -> Kanal {
        Kanal {
            sunucu: "g".into(),
            ad: ad.into(),
            tur,
            ust: None,
            izinler: Value::Null,
        }
    }

    #[test]
    fn plan_var_olani_gorur() {
        let mut d = Durum::default();
        for (id, ad, tur) in [
            ("1", "denetim-kaydı", 0),
            ("2", "oyuncu-ara", 0),
            ("3", "Oda Kur", 2),
            ("4", "destek", 0),
            ("5", "🔴yayın-bildirim", 0),
        ] {
            d.kanallar.insert(id.into(), kanal(ad, tur));
        }
        let p = d.plan("g");
        let var: Vec<&str> = p.iter().filter(|o| o.var).map(|o| o.ad).collect();
        assert_eq!(
            var,
            [
                "yayın-bildirim",
                "denetim-kaydı",
                "destek",
                "oyuncu-ara",
                "➕ Oyun Odası Kur"
            ]
        );
        assert!(oneri_yazisi(&p).contains("25 eksik"));
        // Kurulan adlar kendi bulucularına uyar (bir sonraki öneride ✅ çıksın).
        let mut d2 = Durum::default();
        for (i, o) in p.iter().enumerate() {
            d2.kanallar.insert(i.to_string(), kanal(o.ad, o.tur));
        }
        assert!(d2.plan("g").iter().all(|o| o.var), "{:?}", d2.plan("g"));
        // Sohbette yalnız biri şablondaki kanaldır: adı aynı olan, yoksa en eskisi.
        let mut d3 = Durum::default();
        for (id, ad) in [("1", "chat"), ("2", "💬│genel-sohbet"), ("3", "oyun-chat")] {
            d3.kanallar.insert(id.into(), kanal(ad, 0));
        }
        let bul = |d: &Durum, ad: &str| {
            let p = d.plan("g");
            p.into_iter().find(|o| o.ad == ad).unwrap().kanallar
        };
        assert_eq!(bul(&d3, "genel-sohbet"), ["2"]);
        assert_eq!(bul(&d3, "oyun-sohbet"), ["3"]);
        d3.kanallar.remove("2");
        assert_eq!(bul(&d3, "genel-sohbet"), ["1"]);
        // Haberler üstte, oyun en altta.
        assert_eq!(KATEGORILER[1].0, "duyuru");
        assert_eq!(KATEGORILER[8].0, "oyun");
        // "içerik-sohbet" yayın bildirim kanalı sanılmasın.
        assert!(!yayin::kanal_mi("içerik-sohbet", 0));
    }

    #[test]
    fn izinler_dogru() {
        let v = izinler(Izin::Kilitli, "g", "bot", &[], &["yt".into()]);
        assert_eq!(
            v[0],
            json!({ "id": "g", "type": 0, "allow": "0", "deny": BAGLAN.to_string() })
        );
        assert_eq!(v[1]["id"], "yt");
        assert_eq!(v[2]["id"], "bot");
        assert_eq!(izinler(Izin::Acik, "g", "bot", &[], &[]), json!([]));
        assert_eq!(
            izinler(Izin::SaltOkunur, "g", "", &[], &[])
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
}
