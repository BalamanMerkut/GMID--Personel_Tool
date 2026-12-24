// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikâne Emlak: 2-6 kişilik, kısa süren (tur sınırlı) mülk oyunu. Kendi tahtamız ve kurallarımız.
//!
//! - 28 karelik tahta: Malikâne Kapısı (geçen 200 alır), Mahzen, Şömine Başı (vergilerin biriktiği kumbarayı
//!   alır), Muhafız (Mahzen'e gönderir), 8 semt grubu × 2 mülk, 2 Kervansaray, 4 Kâhya kartı, 2 vergi.
//! - İki zar; çift gelen yeniden atar, üçüncü çiftte Mahzen'e iner. Mahzen'den çift atarak, 50 kefaletle ya da
//!   anahtar kartıyla çıkılır; üçüncü denemede kefalet zorunlu.
//! - Boş mülke gelen alabilir. Grubun ikisi de sizinse kira iki kat ve köşk dikilebilir (4. seviye konak).
//! - Borcunu ödeyemeyen önce köşklerini, sonra mülklerini yarı fiyatına bankaya satar; yetmezse iflas eder.
//! - Tek kişi kalınca ya da tur sınırı dolunca biter; en zengin (para + mülk + köşk) kazanır. Masa girişi (altın)
//!   el başında alınır, kazanan hepsini alır.

use crate::bot::bakiye::binlik;
use crate::db::Kullanici;
use crate::ekler::{bulunma, yonelme};
use crate::istatistik::Bitis;
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod takas;
pub use takas::{Teklif, TEKLIF_HAKKI};

pub const KOLTUK: usize = 6;
pub const BASLANGIC: i64 = 1_500;
pub const KAPI_PARASI: i64 = 200;
pub const KEFALET: i64 = 50;
pub const SURE_MS: i64 = 30_000;
pub const BOT_MS: i64 = 1_300;
/// Süresi dolan insanın aynı sıradaki sonraki adımları: masa uzaktaki kişiyi üç kez 30 sn beklemesin.
const GEC_MS: i64 = 6_000;
pub const GIRISLER: [i64; 5] = [0, 100, 250, 500, 1_000];
pub const TURLAR: [u32; 3] = [15, 25, 40];
const BOT_ADLARI: [&str; 8] = [
    "Kâhya Rıfat",
    "Madam Nermin",
    "Bay Celal",
    "Leyla Hanım",
    "Tüccar Hamdi",
    "Mimar Sinan Bey",
    "Hanımağa",
    "Paşa Ömer",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tur {
    Kapi,
    Mulk,
    Kervansaray,
    Kahya,
    Vergi,
    Mahzen,
    Somine,
    Muhafiz,
}

pub struct Kare {
    pub ad: &'static str,
    pub tur: Tur,
    pub fiyat: i64,
    pub grup: u8,
}

const fn k(ad: &'static str, tur: Tur, fiyat: i64, grup: u8) -> Kare {
    Kare {
        ad,
        tur,
        fiyat,
        grup,
    }
}

pub const TAHTA: [Kare; 28] = [
    k("Malikâne Kapısı", Tur::Kapi, 0, 0),
    k("Balat", Tur::Mulk, 60, 1),
    k("Kâhya", Tur::Kahya, 0, 0),
    k("Fener", Tur::Mulk, 70, 1),
    k("Emlak Vergisi", Tur::Vergi, 100, 0),
    k("Kuzguncuk", Tur::Mulk, 100, 2),
    k("Çengelköy", Tur::Mulk, 110, 2),
    k("Mahzen", Tur::Mahzen, 0, 0),
    k("Moda", Tur::Mulk, 140, 3),
    k("Doğu Kervansarayı", Tur::Kervansaray, 160, 9),
    k("Yeldeğirmeni", Tur::Mulk, 150, 3),
    k("Kâhya", Tur::Kahya, 0, 0),
    k("Cihangir", Tur::Mulk, 180, 4),
    k("Galata", Tur::Mulk, 190, 4),
    k("Şömine Başı", Tur::Somine, 0, 0),
    k("Alaçatı", Tur::Mulk, 220, 5),
    k("Kâhya", Tur::Kahya, 0, 0),
    k("Urla", Tur::Mulk, 230, 5),
    k("Batı Kervansarayı", Tur::Kervansaray, 160, 9),
    k("Göreme", Tur::Mulk, 260, 6),
    k("Ürgüp", Tur::Mulk, 270, 6),
    k("Muhafız", Tur::Muhafiz, 0, 0),
    k("Arnavutköy", Tur::Mulk, 300, 7),
    k("Bebek", Tur::Mulk, 320, 7),
    k("Lüks Vergisi", Tur::Vergi, 150, 0),
    k("Yalıkavak", Tur::Mulk, 350, 8),
    k("Kâhya", Tur::Kahya, 0, 0),
    k("Malikâne Tepesi", Tur::Mulk, 400, 8),
];
const MAHZEN: u8 = 7;
/// Kira katları: seviye 0 (grup tamsa ×2), 1-3 köşk, 4 konak.
const KATLAR: [i64; 5] = [1, 5, 12, 28, 40];

fn bes(x: i64) -> i64 {
    ((x + 2) / 5 * 5).max(5)
}

pub fn temel_kira(f: i64) -> i64 {
    bes(f * 12 / 100)
}

pub fn insa_bedeli(f: i64) -> i64 {
    bes(f * 60 / 100)
}

/// Kâhya kartları: (yazı, etki).
const KARTLAR: [(&str, Kart); 14] = [
    (
        "Efendim, şömine bacası temizlendi; 50 akçe ödeyin.",
        Kart::Ode(50),
    ),
    (
        "Efendim, tavan arasındaki eski tablo satıldı: +100.",
        Kart::Al(100),
    ),
    (
        "Doğum gününüz kutlu olsun efendim! Herkes size 20 verir.",
        Kart::Herkesten(20),
    ),
    (
        "Arabanız hazır efendim: Malikâne Kapısı'na ilerleyin.",
        Kart::Git(0),
    ),
    (
        "Mahzende bir sızıntı var efendim, bakmanız gerek: Mahzen'e inin.",
        Kart::Mahzen,
    ),
    (
        "Köşklerin bakım zamanı efendim: her köşk için 25, konak için 100.",
        Kart::Bakim,
    ),
    ("Yolu şaşırdınız efendim: 3 kare geri gidin.", Kart::Geri(3)),
    (
        "Kervansaraydan kâr payı geldi efendim: +150.",
        Kart::Al(150),
    ),
    (
        "Mahzen'in yedek anahtarı efendim (saklayın).",
        Kart::Anahtar,
    ),
    (
        "Bahçe partisi verdiniz efendim: herkese 30 ödeyin.",
        Kart::Herkese(30),
    ),
    (
        "Halının altında kayıp bir yüzük bulduk efendim: +50.",
        Kart::Al(50),
    ),
    (
        "En yakın kervansaraya gidiyoruz efendim.",
        Kart::Kervansaray,
    ),
    (
        "Göreme'de balon turu efendim: Göreme'ye gidin.",
        Kart::Git(19),
    ),
    ("Terzinin hesabı geldi efendim: 80 ödeyin.", Kart::Ode(80)),
];

#[derive(Clone, Copy, Debug)]
enum Kart {
    Ode(i64),
    Al(i64),
    Herkesten(i64),
    Herkese(i64),
    Git(u8),
    Geri(u8),
    Mahzen,
    Bakim,
    Anahtar,
    Kervansaray,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Oyuncu {
    pub para: i64,
    pub konum: u8,
    /// 0: Mahzen'de değil; 1..=3: Mahzen'deki deneme.
    pub mahzen: u8,
    pub anahtar: bool,
    pub iflas: bool,
    pub oyunda: bool,
}

impl Oyuncu {
    fn yeni() -> Oyuncu {
        Oyuncu {
            para: BASLANGIC,
            konum: 0,
            mahzen: 0,
            anahtar: false,
            iflas: false,
            oyunda: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Asama {
    Bekliyor,
    Oyun,
    Bitti,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Faz {
    Zar,
    Karar,
    Son,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub giris: i64,
    pub tur_siniri: u32,
    pub asama: Asama,
    pub oyuncular: Vec<Oyuncu>,
    pub sahiplik: Vec<Option<usize>>,
    pub seviye: Vec<u8>,
    pub sira: usize,
    pub faz: Faz,
    pub zar: (u8, u8),
    pub ciftler: u8,
    /// Bu sırada çift atıldı mı (yeniden atma hakkı).
    pub yeniden: bool,
    pub bitis: i64,
    pub kumbara: i64,
    pub tur_no: u32,
    pub kart: Option<String>,
    pub olaylar: Vec<String>,
    pub kazanan: Option<usize>,
    pub deste: Vec<u8>,
    /// Her zar atışında artar (uygulama piyonu adım adım yürütsün).
    pub hamle_no: u32,
    /// Sahip "başlat" dedi; oyun, herkesin altını bilinerek bir sonraki zaman işleyişinde başlar.
    #[serde(default)]
    pub baslat_istegi: bool,
    /// Yanıt bekleyen takas teklifi; varken sıranın süresi durur (`bitis` yanıt süresidir).
    #[serde(default)]
    pub teklif: Option<Teklif>,
    /// Bu sırada verilen teklif sayısı.
    #[serde(default)]
    pub teklif_sayisi: u8,
    /// Bu sırada takas için ek süre alındı.
    #[serde(default)]
    pub dusundu: bool,
    /// Her tamamlanan takasta artar.
    #[serde(default)]
    pub takas_no: u32,
    /// Bilgisayarların son teklif verdiği tur (koltuğa göre).
    #[serde(default)]
    pub bot_teklif_turu: [u32; KOLTUK],
}

impl Masa {
    pub fn yeni(sahip: &str, ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        let giris = ayar["giris"].as_i64().unwrap_or(0);
        if !GIRISLER.contains(&giris) {
            return Err("Geçersiz masa girişi");
        }
        let tur = ayar["tur"].as_u64().unwrap_or(25) as u32;
        if !TURLAR.contains(&tur) {
            return Err("Geçersiz tur sayısı");
        }
        Ok(Masa {
            sahip: sahip.to_string(),
            koltuklar: vec![None; KOLTUK],
            giris,
            tur_siniri: tur,
            asama: Asama::Bekliyor,
            oyuncular: vec![Oyuncu::yeni(); KOLTUK],
            sahiplik: vec![None; 28],
            seviye: vec![0; 28],
            sira: 0,
            faz: Faz::Zar,
            zar: (0, 0),
            ciftler: 0,
            yeniden: false,
            bitis: 0,
            kumbara: 0,
            tur_no: 0,
            kart: None,
            olaylar: Vec::new(),
            kazanan: None,
            deste: Vec::new(),
            hamle_no: 0,
            baslat_istegi: false,
            teklif: None,
            teklif_sayisi: 0,
            dusundu: false,
            takas_no: 0,
            bot_teklif_turu: [0; KOLTUK],
        })
    }

    fn ad(&self, i: usize) -> String {
        self.koltuklar[i]
            .as_ref()
            .map(|k| k.ad.clone())
            .unwrap_or_else(|| "Oyuncu".into())
    }

    fn olay(&mut self, s: String) {
        self.olaylar.push(s);
        if self.olaylar.len() > 40 {
            self.olaylar.remove(0);
        }
    }

    fn bot_mu(&self, i: usize) -> bool {
        self.koltuklar[i].as_ref().is_none_or(|k| k.bot)
    }

    fn aktif(&self, i: usize) -> bool {
        self.oyuncular[i].oyunda && !self.oyuncular[i].iflas
    }

    fn aktifler(&self) -> Vec<usize> {
        (0..KOLTUK).filter(|&i| self.aktif(i)).collect()
    }

    fn sure(&self, x: i64) -> i64 {
        x + if self.bot_mu(self.sira) {
            BOT_MS
        } else {
            SURE_MS
        }
    }

    fn bot_adi(&self) -> String {
        let n = BOT_ADLARI.len();
        let bas = zar(n as u32) as usize;
        (0..n)
            .map(|i| BOT_ADLARI[(bas + i) % n])
            .find(|a| !self.koltuklar.iter().flatten().any(|k| k.ad == *a))
            .unwrap_or("Misafir")
            .to_string()
    }

    pub fn grup_tam(&self, kare: usize, kim: usize) -> bool {
        let g = TAHTA[kare].grup;
        TAHTA
            .iter()
            .enumerate()
            .filter(|(_, x)| x.tur == Tur::Mulk && x.grup == g)
            .all(|(i, _)| self.sahiplik[i] == Some(kim))
    }

    pub fn kira(&self, kare: usize) -> i64 {
        let Some(s) = self.sahiplik[kare] else {
            return 0;
        };
        let x = &TAHTA[kare];
        match x.tur {
            Tur::Kervansaray => {
                let n = TAHTA
                    .iter()
                    .enumerate()
                    .filter(|(i, y)| y.tur == Tur::Kervansaray && self.sahiplik[*i] == Some(s))
                    .count();
                if n >= 2 {
                    100
                } else {
                    40
                }
            }
            Tur::Mulk => {
                let sv = self.seviye[kare] as usize;
                let t = temel_kira(x.fiyat);
                if sv == 0 && self.grup_tam(kare, s) {
                    t * 2
                } else {
                    t * KATLAR[sv]
                }
            }
            _ => 0,
        }
    }

    /// Para + mülkler + köşkler.
    pub fn servet(&self, i: usize) -> i64 {
        let mulk: i64 = (0..28)
            .filter(|&k| self.sahiplik[k] == Some(i))
            .map(|k| TAHTA[k].fiyat + self.seviye[k] as i64 * insa_bedeli(TAHTA[k].fiyat))
            .sum();
        self.oyuncular[i].para + mulk
    }

    fn insa_edilebilir(&self, i: usize) -> Vec<usize> {
        (0..28)
            .filter(|&k| {
                TAHTA[k].tur == Tur::Mulk
                    && self.sahiplik[k] == Some(i)
                    && self.seviye[k] < 4
                    && self.grup_tam(k, i)
                    && self.oyuncular[i].para >= insa_bedeli(TAHTA[k].fiyat)
            })
            .collect()
    }

    fn satilabilir(&self, i: usize) -> Vec<usize> {
        (0..28).filter(|&k| self.sahiplik[k] == Some(i)).collect()
    }

    /// Bir köşk ya da (köşksüzse) mülkün kendisini yarı fiyatına bankaya satar.
    fn sat(&mut self, i: usize, k: usize) -> i64 {
        let f = TAHTA[k].fiyat;
        let gelir = if self.seviye[k] > 0 {
            self.seviye[k] -= 1;
            insa_bedeli(f) / 2
        } else {
            self.sahiplik[k] = None;
            f / 2
        };
        self.oyuncular[i].para += gelir;
        gelir
    }

    /// Ödeme; yetmezse varlıkları satar, yine yetmezse iflas eder. Alacaklıya ödenebilen kadarı gider.
    fn ode(&mut self, i: usize, alacakli: Option<usize>, miktar: i64) {
        self.oyuncular[i].para -= miktar;
        let mut satti = false;
        while self.oyuncular[i].para < 0 {
            // Önce köşkler (en pahalısından), sonra en ucuz mülk.
            let koskler = (0..28)
                .filter(|&k| self.sahiplik[k] == Some(i) && self.seviye[k] > 0)
                .max_by_key(|&k| TAHTA[k].fiyat);
            let mulk = (0..28)
                .filter(|&k| self.sahiplik[k] == Some(i))
                .min_by_key(|&k| TAHTA[k].fiyat);
            match koskler.or(mulk) {
                Some(k) => {
                    self.sat(i, k);
                    satti = true;
                }
                None => break,
            }
        }
        if satti {
            let ad = self.ad(i);
            self.olay(format!("{ad} borcunu ödemek için mülk sattı"));
        }
        let odenen = if self.oyuncular[i].para < 0 {
            miktar + self.oyuncular[i].para
        } else {
            miktar
        };
        if let Some(a) = alacakli {
            self.oyuncular[a].para += odenen;
        }
        if self.oyuncular[i].para < 0 {
            self.oyuncular[i].para = 0;
            self.oyuncular[i].iflas = true;
            let ad = self.ad(i);
            self.olay(format!("💸 {ad} iflas etti"));
        }
    }

    fn mahzene(&mut self, i: usize) {
        self.oyuncular[i].konum = MAHZEN;
        self.oyuncular[i].mahzen = 1;
        self.yeniden = false;
        self.ciftler = 0;
        let ad = self.ad(i);
        self.olay(format!("{ad} Mahzen'e indi"));
    }

    fn yuru(&mut self, i: usize, adim: u8) {
        let o = &mut self.oyuncular[i];
        let yeni = (o.konum + adim) % 28;
        if yeni < o.konum {
            o.para += KAPI_PARASI;
            let ad = self.ad(i);
            self.olay(format!("{ad} Malikâne Kapısı'ndan geçti: +{KAPI_PARASI}"));
        }
        self.oyuncular[i].konum = yeni;
    }

    fn git(&mut self, i: usize, hedef: u8) {
        let simdi = self.oyuncular[i].konum;
        let adim = (hedef + 28 - simdi) % 28;
        self.yuru(i, adim);
    }

    /// Gelinen karenin sonucu.
    fn kareye_gel(&mut self, i: usize, derinlik: u8) {
        let k = self.oyuncular[i].konum as usize;
        let x = &TAHTA[k];
        let ad = self.ad(i);
        self.faz = Faz::Son;
        match x.tur {
            Tur::Mulk | Tur::Kervansaray => match self.sahiplik[k] {
                None => self.faz = Faz::Karar,
                Some(s) if s != i && !self.oyuncular[s].iflas => {
                    let kira = self.kira(k);
                    let sad = self.ad(s);
                    self.olay(format!(
                        "{ad}, {} için {} {} kira ödedi",
                        x.ad,
                        yonelme(&sad),
                        binlik(kira)
                    ));
                    self.ode(i, Some(s), kira);
                }
                _ => {}
            },
            Tur::Vergi => {
                let f = x.fiyat;
                self.olay(format!("{ad} {} ödedi: {f} (kumbaraya)", x.ad));
                let once = self.oyuncular[i].para;
                self.ode(i, None, f);
                self.kumbara += (once - self.oyuncular[i].para).clamp(0, f);
            }
            Tur::Somine => {
                let n = self.kumbara;
                self.oyuncular[i].para += n;
                self.kumbara = 0;
                self.olay(if n > 0 {
                    format!("🔥 {ad} şömine başında kumbarayı aldı: +{n}")
                } else {
                    format!("🔥 {ad} şömine başında ısındı, kumbara boş")
                });
            }
            Tur::Muhafiz => self.mahzene(i),
            Tur::Kahya => {
                if derinlik < 3 {
                    self.kart_cek(i, derinlik);
                }
            }
            Tur::Kapi | Tur::Mahzen => {}
        }
    }

    fn kart_cek(&mut self, i: usize, derinlik: u8) {
        if self.deste.is_empty() {
            let mut d: Vec<u8> = (0..KARTLAR.len() as u8).collect();
            for j in (1..d.len()).rev() {
                d.swap(j, zar(j as u32 + 1) as usize);
            }
            self.deste = d;
        }
        let n = self.deste.pop().unwrap_or(0) as usize;
        let (yazi, etki) = KARTLAR[n];
        let ad = self.ad(i);
        self.kart = Some(yazi.to_string());
        self.olay(format!("🎩 Kâhya → {ad}: {yazi}"));
        match etki {
            Kart::Ode(m) => {
                let once = self.oyuncular[i].para;
                self.ode(i, None, m);
                self.kumbara += (once - self.oyuncular[i].para).clamp(0, m);
            }
            Kart::Al(m) => self.oyuncular[i].para += m,
            Kart::Herkesten(m) => {
                for j in self.aktifler() {
                    if j != i {
                        self.ode(j, Some(i), m);
                    }
                }
            }
            Kart::Herkese(m) => {
                for j in self.aktifler() {
                    if j != i {
                        self.ode(i, Some(j), m);
                    }
                }
            }
            Kart::Git(h) => {
                self.git(i, h);
                self.kareye_gel(i, derinlik + 1);
            }
            Kart::Geri(a) => {
                let o = &mut self.oyuncular[i];
                o.konum = (o.konum + 28 - a) % 28;
                self.kareye_gel(i, derinlik + 1);
            }
            Kart::Mahzen => self.mahzene(i),
            Kart::Bakim => {
                let m: i64 = (0..28)
                    .filter(|&k| self.sahiplik[k] == Some(i))
                    .map(|k| match self.seviye[k] {
                        4 => 100,
                        s => s as i64 * 25,
                    })
                    .sum();
                if m > 0 {
                    let once = self.oyuncular[i].para;
                    self.ode(i, None, m);
                    self.kumbara += (once - self.oyuncular[i].para).clamp(0, m);
                }
            }
            Kart::Anahtar => self.oyuncular[i].anahtar = true,
            Kart::Kervansaray => {
                let k = self.oyuncular[i].konum;
                let h = if (9..18).contains(&k) { 18 } else { 9 };
                self.git(i, h);
                self.kareye_gel(i, derinlik + 1);
            }
        }
    }

    /// Zar atışı (sıradaki için).
    fn zar_at(&mut self, a: u8, b: u8) {
        let i = self.sira;
        self.zar = (a, b);
        self.hamle_no += 1;
        self.kart = None;
        let ad = self.ad(i);
        let cift = a == b;
        if self.oyuncular[i].mahzen > 0 {
            if cift {
                self.oyuncular[i].mahzen = 0;
                self.olay(format!("{ad} çift attı ({a}-{b}), Mahzen'den çıktı"));
            } else if self.oyuncular[i].mahzen >= 3 {
                self.oyuncular[i].mahzen = 0;
                self.olay(format!("{ad} üçüncü denemede kefaletle çıktı"));
                self.ode(i, None, KEFALET);
                self.kumbara += KEFALET;
            } else {
                self.oyuncular[i].mahzen += 1;
                self.olay(format!("{ad} Mahzen'de kaldı ({a}-{b})"));
                self.faz = Faz::Son;
                return;
            }
            self.yeniden = false;
        } else if cift {
            self.ciftler += 1;
            if self.ciftler >= 3 {
                self.olay(format!("{ad} üç kez çift attı"));
                self.mahzene(i);
                self.faz = Faz::Son;
                return;
            }
            self.yeniden = true;
        } else {
            self.yeniden = false;
        }
        self.olay(format!("{ad} {a}-{b} attı"));
        self.yuru(i, a + b);
        self.kareye_gel(i, 0);
        self.sonrasi();
    }

    /// Kararsız faz kalmadıysa: çift attıysa yeniden zar, yoksa sırayı bitirme.
    fn sonrasi(&mut self) {
        if !self.aktif(self.sira) {
            self.faz = Faz::Son;
            return;
        }
        if self.faz == Faz::Son && self.yeniden && self.oyuncular[self.sira].mahzen == 0 {
            self.faz = Faz::Zar;
        }
    }

    fn satin_al(&mut self) -> Result<(), &'static str> {
        let i = self.sira;
        let k = self.oyuncular[i].konum as usize;
        let f = TAHTA[k].fiyat;
        if self.oyuncular[i].para < f {
            return Err("Paran bu mülke yetmiyor");
        }
        self.oyuncular[i].para -= f;
        self.sahiplik[k] = Some(i);
        let ad = self.ad(i);
        self.olay(format!("🏠 {ad} {} aldı ({f})", TAHTA[k].ad));
        self.faz = Faz::Son;
        self.sonrasi();
        Ok(())
    }

    fn insa(&mut self, i: usize, k: usize) -> Result<(), &'static str> {
        if !self.insa_edilebilir(i).contains(&k) {
            return Err("Burada köşk dikilemez (grubun tamamı senin olmalı, paran yetmeli)");
        }
        let b = insa_bedeli(TAHTA[k].fiyat);
        self.oyuncular[i].para -= b;
        self.seviye[k] += 1;
        let ad = self.ad(i);
        let ne = if self.seviye[k] == 4 {
            "konak".to_string()
        } else {
            format!("{}. köşk", self.seviye[k])
        };
        self.olay(format!("🏰 {ad} {} {ne} dikti ({b})", yonelme(TAHTA[k].ad)));
        Ok(())
    }

    fn sira_bitir(&mut self, x: i64) {
        if self.bitti_mi() {
            return;
        }
        let once = self.sira;
        let mut j = self.sira;
        for _ in 0..KOLTUK {
            j = (j + 1) % KOLTUK;
            if self.aktif(j) {
                break;
            }
        }
        // İlk aktif koltuğa dönünce tur biter.
        let ilk = self.aktifler().first().copied().unwrap_or(0);
        if j <= once || j == ilk {
            self.tur_no += 1;
            if self.tur_no > self.tur_siniri {
                self.bitir_oyun("Tur sınırı doldu");
                return;
            }
        }
        self.sira = j;
        self.faz = Faz::Zar;
        self.ciftler = 0;
        self.yeniden = false;
        self.teklif_sayisi = 0;
        self.dusundu = false;
        self.bitis = self.sure(x);
    }

    fn bitti_mi(&mut self) -> bool {
        if self.asama != Asama::Oyun {
            return true;
        }
        if self.aktifler().len() <= 1 {
            self.bitir_oyun("Bir kişi kaldı");
            return true;
        }
        false
    }

    fn bitir_oyun(&mut self, neden: &str) {
        let k = self
            .aktifler()
            .into_iter()
            .max_by_key(|&i| self.servet(i))
            .or_else(|| (0..KOLTUK).find(|&i| self.oyuncular[i].oyunda));
        self.kazanan = k;
        self.asama = Asama::Bitti;
        if let Some(i) = k {
            let ad = self.ad(i);
            let s = self.servet(i);
            self.olay(format!("👑 {neden}: {ad} kazandı (servet {})", binlik(s)));
        }
    }

    fn odul(&self) -> Vec<Odeme> {
        let Some(i) = self.kazanan else {
            return vec![];
        };
        let kisi = self.oyuncular.iter().filter(|o| o.oyunda).count() as i64;
        let mut l = Vec::new();
        for (j, k) in self.koltuklar.iter().enumerate() {
            let k = k.as_ref().and_then(|k| k.kullanici.as_ref());
            let (Some(k), true) = (k, self.oyuncular[j].oyunda) else {
                continue;
            };
            if j != i {
                l.push(Odeme::sonuc(k, "emlak", -self.giris, Bitis::Kaybetti));
                continue;
            }
            if self.giris > 0 {
                l.push(Odeme::yeni(k, self.giris * kisi, "Emlak oyunu kazancı"));
            }
            let net = self.giris * (kisi - 1);
            l.push(Odeme::sonuc(k, "emlak", net, Bitis::Kazandi));
        }
        l
    }

    fn baslat(&mut self, x: i64, bakiye: &dyn Fn(&str) -> i64) -> Result<Vec<Odeme>, &'static str> {
        let dolu = self.koltuklar.iter().filter(|k| k.is_some()).count();
        if dolu < 2 {
            return Err("En az 2 oyuncu gerekli (bilgisayar ekleyebilirsin)");
        }
        for k in self.koltuklar.iter().flatten() {
            if let Some(id) = &k.kullanici {
                if bakiye(id) < self.giris {
                    return Err("Masadakilerden birinin altını girişe yetmiyor");
                }
            }
        }
        let mut odeme = Vec::new();
        for i in 0..KOLTUK {
            self.oyuncular[i] = Oyuncu::yeni();
            self.oyuncular[i].oyunda = self.koltuklar[i].is_some();
            if let Some(id) = self.koltuklar[i].as_ref().and_then(|k| k.kullanici.clone()) {
                if self.giris > 0 {
                    odeme.push(Odeme::yeni(&id, -self.giris, "Emlak oyunu girişi"));
                }
            }
        }
        self.sahiplik = vec![None; 28];
        self.seviye = vec![0; 28];
        self.kumbara = 0;
        self.tur_no = 1;
        self.kazanan = None;
        self.kart = None;
        self.deste.clear();
        self.olaylar.clear();
        self.teklif = None;
        self.teklif_sayisi = 0;
        self.dusundu = false;
        self.bot_teklif_turu = [0; KOLTUK];
        self.asama = Asama::Oyun;
        self.sira = self.aktifler()[zar(self.aktifler().len() as u32) as usize];
        self.faz = Faz::Zar;
        self.ciftler = 0;
        self.yeniden = false;
        self.bitis = self.sure(x);
        let ad = self.ad(self.sira);
        self.olay(format!("Oyun başladı; ilk zar {}", bulunma(&ad)));
        Ok(odeme)
    }

    /// Bilgisayarın (ya da süresi dolan insanın) bir adımı.
    fn otomatik(&mut self, x: i64, akilli: bool) {
        let i = self.sira;
        match self.faz {
            Faz::Zar => {
                let o = &self.oyuncular[i];
                if akilli && o.mahzen > 0 {
                    if o.anahtar {
                        self.oyuncular[i].anahtar = false;
                        self.oyuncular[i].mahzen = 0;
                    } else if o.para > 500 && self.tur_no < 10 {
                        self.ode(i, None, KEFALET);
                        self.kumbara += KEFALET;
                        self.oyuncular[i].mahzen = 0;
                    }
                }
                self.zar_at(zar(6) as u8 + 1, zar(6) as u8 + 1);
            }
            Faz::Karar => {
                let k = self.oyuncular[i].konum as usize;
                let f = TAHTA[k].fiyat;
                let para = self.oyuncular[i].para;
                let tamamlar = TAHTA[k].tur == Tur::Mulk && {
                    let g = TAHTA[k].grup;
                    TAHTA
                        .iter()
                        .enumerate()
                        .filter(|(j, y)| *j != k && y.tur == Tur::Mulk && y.grup == g)
                        .all(|(j, _)| self.sahiplik[j] == Some(i))
                };
                let al = if akilli {
                    para - f >= 150 || (tamamlar && para >= f)
                } else {
                    para - f >= 300
                };
                if al && self.satin_al().is_ok() {
                } else {
                    let ad = self.ad(i);
                    self.olay(format!("{ad} {} almadı", TAHTA[k].ad));
                    self.faz = Faz::Son;
                    self.sonrasi();
                }
            }
            Faz::Son => {
                if akilli {
                    if let Some(t) = self.bot_teklifi(i) {
                        self.bot_teklif_turu[i] = self.tur_no;
                        if self.teklif_ver(t, x).is_ok() {
                            return;
                        }
                    }
                    // Elinde fazla para varsa en pahalı uygun yere köşk.
                    for _ in 0..3 {
                        let aday = self
                            .insa_edilebilir(i)
                            .into_iter()
                            .filter(|&k| {
                                self.oyuncular[i].para - insa_bedeli(TAHTA[k].fiyat) >= 300
                            })
                            .min_by_key(|&k| (self.seviye[k], -TAHTA[k].fiyat));
                        match aday {
                            Some(k) => {
                                let _ = self.insa(i, k);
                            }
                            None => break,
                        }
                    }
                }
                self.sira_bitir(x);
                return;
            }
        }
        self.bitis = if self.bot_mu(self.sira) {
            self.sure(x)
        } else {
            x + GEC_MS
        };
    }
}

impl Oyun for Masa {
    fn koltuklar(&self) -> &[Option<Koltuk>] {
        &self.koltuklar
    }
    fn koltuklar_mut(&mut self) -> &mut [Option<Koltuk>] {
        &mut self.koltuklar
    }
    fn sahip(&self) -> &str {
        &self.sahip
    }
    fn bekleyen(&self) -> Option<Bekleyen> {
        (self.asama == Asama::Oyun).then_some(match &self.teklif {
            Some(t) => Bekleyen::Teklif(t.kime),
            None => Bekleyen::Sira(self.sira),
        })
    }

    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, &ben.id).is_some() {
            return Ok(vec![]);
        }
        if self.asama == Asama::Oyun {
            return Err("Oyun sürüyor; bitince oturabilirsin");
        }
        if bakiye < self.giris {
            return Err("Altının bu masanın girişine yetmiyor");
        }
        let uygun = |k: &Option<Koltuk>| k.as_ref().is_none_or(|k| k.bot);
        let i = match yer {
            Some(i) if i < KOLTUK && uygun(&self.koltuklar[i]) => i,
            Some(_) => return Err("Bu koltuk dolu"),
            None => self
                .koltuklar
                .iter()
                .position(|k| k.is_none())
                .ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        self.olay(format!("{} masaya oturdu", ben.ad));
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, t: i64) -> Vec<Odeme> {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return vec![];
        };
        let ad = self.ad(i);
        if self
            .teklif
            .as_ref()
            .is_some_and(|x| x.kimden == i || x.kime == i)
        {
            self.teklif_kapat(false, "ile takas geri çekildi", t);
        }
        let mut odeme = Vec::new();
        // Süren oyunu bırakan (ya da iflas edip kalkan) kaybetmiş sayılır.
        if self.asama == Asama::Oyun && self.oyuncular[i].oyunda {
            odeme.push(Odeme::sonuc(kim, "emlak", -self.giris, Bitis::Kaybetti));
        }
        if self.asama == Asama::Oyun && self.aktif(i) {
            self.koltuklar[i] = Some(Koltuk::bot(&format!("{ad} (bilgisayar)")));
            self.olay(format!("{ad} kalktı; yerine bilgisayar oynuyor"));
        } else {
            self.koltuklar[i] = None;
            self.olay(format!("{ad} masadan kalktı"));
        }
        if self.sahip == kim {
            if let Some(k) = self
                .koltuklar
                .iter()
                .flatten()
                .find_map(|k| k.kullanici.clone())
            {
                self.sahip = k;
            }
        }
        odeme
    }

    fn ertele(&mut self, ms: i64) {
        if self.bitis > 0 {
            self.bitis += ms;
        }
    }

    /// İflas eden zaten kaybetmişti; oyunda kalanların girişi döner.
    fn dagit(&mut self) -> Vec<Odeme> {
        if self.asama != Asama::Oyun || self.giris == 0 {
            return vec![];
        }
        (0..KOLTUK)
            .filter(|&i| self.aktif(i))
            .filter_map(|i| self.koltuklar[i].as_ref()?.kullanici.as_deref())
            .map(|k| Odeme::yeni(k, self.giris, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        if self.baslat_istegi {
            self.baslat_istegi = false;
            match self.baslat(t, bakiye) {
                Ok(o) => odeme.extend(o),
                Err(e) => self.olay(format!("Başlatılamadı: {e}")),
            }
        }
        for _ in 0..200 {
            if self.asama != Asama::Oyun || t < self.bitis {
                break;
            }
            let x = self.bitis;
            if self.teklif.is_some() {
                self.teklif_suresi(x);
                continue;
            }
            let bot = self.bot_mu(self.sira);
            self.otomatik(x, bot);
            if self.asama == Asama::Bitti {
                odeme.extend(self.odul());
            }
        }
        odeme
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return Err("Önce masaya otur");
        };
        let eylem = e["eylem"].as_str().unwrap_or("");
        let kare = e["kare"].as_u64().map(|x| x as usize).filter(|&k| k < 28);
        match eylem {
            "basla" | "bot_ekle" | "bot_cikar" => {
                if self.sahip != kim {
                    return Err("Bunu yalnız masayı açan yapabilir");
                }
                if self.asama == Asama::Oyun {
                    return Err("Oyun sürüyor");
                }
                match eylem {
                    "bot_ekle" => {
                        let j = self
                            .koltuklar
                            .iter()
                            .position(|k| k.is_none())
                            .ok_or("Boş koltuk yok")?;
                        self.koltuklar[j] = Some(Koltuk::bot(&self.bot_adi()));
                        Ok(vec![])
                    }
                    "bot_cikar" => {
                        let j = self
                            .koltuklar
                            .iter()
                            .rposition(|k| k.as_ref().is_some_and(|k| k.bot))
                            .ok_or("Masada bilgisayar yok")?;
                        self.koltuklar[j] = None;
                        Ok(vec![])
                    }
                    _ => {
                        if bakiye < self.giris {
                            return Err("Altının girişe yetmiyor");
                        }
                        if self.koltuklar.iter().filter(|k| k.is_some()).count() < 2 {
                            return Err("En az 2 oyuncu gerekli (bilgisayar ekleyebilirsin)");
                        }
                        self.baslat_istegi = true;
                        Ok(vec![])
                    }
                }
            }
            _ if self.asama != Asama::Oyun => Err("Oyun başlamadı"),
            "takas_dusun" | "teklif" | "geri_cek" | "kabul" | "reddet" => {
                self.takas_hamlesi(i, eylem, e, t)?;
                Ok(vec![])
            }
            _ if self.teklif.is_some() => Err("Önce takas teklifi yanıtlansın"),
            "insa" | "sat" => {
                if self.sira != i {
                    return Err("Bunu kendi sıranda yapabilirsin");
                }
                let k = kare.ok_or("Kare seçilmedi")?;
                if eylem == "insa" {
                    self.insa(i, k)?;
                } else {
                    if self.sahiplik[k] != Some(i) {
                        return Err("Bu mülk senin değil");
                    }
                    let g = self.sat(i, k);
                    let ad = self.ad(i);
                    self.olay(format!("{ad} {} için bankaya sattı: +{g}", TAHTA[k].ad));
                }
                Ok(vec![])
            }
            _ if self.sira != i => Err("Sıra sende değil"),
            "zar" => {
                if self.faz != Faz::Zar {
                    return Err("Şimdi zar atılmaz");
                }
                self.zar_at(zar(6) as u8 + 1, zar(6) as u8 + 1);
                self.bitis = self.sure(t);
                Ok(self.bitince())
            }
            "kefalet" | "anahtar" => {
                if self.faz != Faz::Zar || self.oyuncular[i].mahzen == 0 {
                    return Err("Mahzen'de değilsin");
                }
                if eylem == "anahtar" {
                    if !self.oyuncular[i].anahtar {
                        return Err("Anahtarın yok");
                    }
                    self.oyuncular[i].anahtar = false;
                } else {
                    if self.oyuncular[i].para < KEFALET {
                        return Err("Kefalete paran yetmiyor");
                    }
                    self.oyuncular[i].para -= KEFALET;
                    self.kumbara += KEFALET;
                }
                self.oyuncular[i].mahzen = 0;
                let ad = self.ad(i);
                self.olay(format!("{ad} Mahzen'den çıktı; şimdi zar atacak"));
                Ok(vec![])
            }
            "al" => {
                if self.faz != Faz::Karar {
                    return Err("Alınacak mülk yok");
                }
                self.satin_al()?;
                self.bitis = self.sure(t);
                Ok(vec![])
            }
            "gec" => {
                if self.faz != Faz::Karar {
                    return Err("Şimdi geçilmez");
                }
                let k = self.oyuncular[i].konum as usize;
                let ad = self.ad(i);
                self.olay(format!("{ad} {} almadı", TAHTA[k].ad));
                self.faz = Faz::Son;
                self.sonrasi();
                self.bitis = self.sure(t);
                Ok(vec![])
            }
            "bitir" => {
                if self.faz != Faz::Son {
                    return Err(if self.faz == Faz::Zar {
                        "Önce zar at"
                    } else {
                        "Önce mülkü al ya da geç"
                    });
                }
                self.sira_bitir(t);
                Ok(self.bitince())
            }
            _ => Err("Bilinmeyen hamle"),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let tahta: Vec<Value> = TAHTA
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let tur = match x.tur {
                    Tur::Kapi => "kapi",
                    Tur::Mulk => "mulk",
                    Tur::Kervansaray => "kervansaray",
                    Tur::Kahya => "kahya",
                    Tur::Vergi => "vergi",
                    Tur::Mahzen => "mahzen",
                    Tur::Somine => "somine",
                    Tur::Muhafiz => "muhafiz",
                };
                let tk = temel_kira(x.fiyat);
                json!({
                    "ad": x.ad, "tur": tur, "fiyat": x.fiyat, "grup": x.grup,
                    "sahip": self.sahiplik[i], "seviye": self.seviye[i], "kira": self.kira(i),
                    "kiralar": if x.tur == Tur::Mulk { KATLAR.iter().map(|k| tk * k).collect::<Vec<_>>() } else { vec![] },
                    "insa": if x.tur == Tur::Mulk { insa_bedeli(x.fiyat) } else { 0 },
                })
            })
            .collect();
        let oyuncular: Vec<Value> = (0..KOLTUK)
            .map(|i| {
                let o = &self.oyuncular[i];
                json!({
                    "koltuk": self.koltuklar[i].as_ref().map(|k| k.json(ben)),
                    "para": o.para, "konum": o.konum, "mahzen": o.mahzen, "anahtar": o.anahtar,
                    "iflas": o.iflas, "oyunda": o.oyunda, "servet": self.servet(i),
                    "mulk": self.sahiplik.iter().filter(|s| **s == Some(i)).count(),
                })
            })
            .collect();
        let oyunda = self.asama == Asama::Oyun;
        let siram = oyunda && me == Some(self.sira);
        json!({
            "asama": match self.asama { Asama::Bekliyor => "bekliyor", Asama::Oyun => "oyun", Asama::Bitti => "bitti" },
            "faz": match self.faz { Faz::Zar => "zar", Faz::Karar => "karar", Faz::Son => "son" },
            "giris": self.giris,
            "tur_no": self.tur_no,
            "tur_siniri": self.tur_siniri,
            "sira": self.sira,
            "zar": [self.zar.0, self.zar.1],
            "hamle_no": self.hamle_no,
            "kalan": if oyunda { (self.bitis - t).max(0) } else { -1 },
            "ben": me,
            "tahta": tahta,
            "oyuncular": oyuncular,
            "koltuklar": koltuk_json(&self.koltuklar, ben),
            "kumbara": self.kumbara,
            "kart": self.kart,
            "kazanan": self.kazanan,
            "olaylar": self.olaylar.iter().rev().take(8).collect::<Vec<_>>(),
            "insa_edilebilir": if siram { me.map(|i| self.insa_edilebilir(i)).unwrap_or_default() } else { vec![] },
            "satilabilir": if siram { me.map(|i| self.satilabilir(i)).unwrap_or_default() } else { vec![] },
            "teklif": self.teklif.as_ref().map(|x| json!({
                "kimden": x.kimden, "kime": x.kime, "ver": x.ver, "al": x.al, "para": x.para,
            })),
            "takas_no": self.takas_no,
            "takas_olur": (0..28).filter(|&k| self.takas_olur(k)).collect::<Vec<_>>(),
            "teklif_hakki": if siram { TEKLIF_HAKKI.saturating_sub(self.teklif_sayisi) } else { 0 },
            "bot_var": self.koltuklar.iter().flatten().any(|k| k.bot),
            "bos_var": self.koltuklar.iter().any(|k| k.is_none()),
        })
    }

    fn ozet(&self) -> Value {
        let (durum, oynaniyor) = match self.asama {
            Asama::Bekliyor => ("Başlaması bekleniyor".to_string(), false),
            Asama::Oyun => (
                format!("{}/{}. tur oynanıyor", self.tur_no, self.tur_siniri),
                true,
            ),
            Asama::Bitti => ("Oyun bitti".to_string(), false),
        };
        let alt = if self.giris > 0 {
            format!("Giriş {} altın · {} tur", self.giris, self.tur_siniri)
        } else {
            format!("Altınsız · {} tur", self.tur_siniri)
        };
        json!({ "alt": alt, "durum": durum, "oynaniyor": oynaniyor })
    }
}

impl Masa {
    fn bitince(&self) -> Vec<Odeme> {
        if self.asama == Asama::Bitti {
            self.odul()
        } else {
            vec![]
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kisi(id: &str) -> Kullanici {
        Kullanici {
            id: id.into(),
            ad: id.to_uppercase(),
            avatar: None,
        }
    }

    #[test]
    fn tahta_ve_kira() {
        assert_eq!(TAHTA.len(), 28);
        assert_eq!(TAHTA[MAHZEN as usize].tur, Tur::Mahzen);
        for g in 1..=8 {
            assert_eq!(
                TAHTA
                    .iter()
                    .filter(|x| x.tur == Tur::Mulk && x.grup == g)
                    .count(),
                2
            );
        }
        assert_eq!(temel_kira(60), 5);
        assert_eq!(temel_kira(400), 50);
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        m.sahiplik[1] = Some(0);
        assert_eq!(m.kira(1), 5);
        m.sahiplik[3] = Some(0);
        assert_eq!(m.kira(1), 10);
        m.seviye[1] = 4;
        assert_eq!(m.kira(1), 200);
        m.sahiplik[9] = Some(1);
        assert_eq!(m.kira(9), 40);
        m.sahiplik[18] = Some(1);
        assert_eq!(m.kira(18), 100);
    }

    #[test]
    fn iflas_ve_tasfiye() {
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        m.oyuncular[0].oyunda = true;
        m.oyuncular[1].oyunda = true;
        m.oyuncular[0].para = 10;
        m.sahiplik[27] = Some(0);
        m.ode(0, Some(1), 100);
        assert_eq!(m.sahiplik[27], None);
        assert_eq!(m.oyuncular[0].para, 110);
        assert_eq!(m.oyuncular[1].para, BASLANGIC + 100);
        m.ode(0, Some(1), 500);
        assert!(m.oyuncular[0].iflas);
        assert_eq!(m.oyuncular[1].para, BASLANGIC + 210);
    }

    #[test]
    fn bilgisayarla_oyun_biter() {
        let mut m = Masa::yeni("a", &json!({"giris": 100, "tur": 15}), 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"bot_ekle"}), 1000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"bot_ekle"}), 1000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"basla"}), 1000, 0).unwrap();
        let o = m.zaman(0, &|_| 1000);
        assert_eq!(o, vec![Odeme::yeni("a", -100, "Emlak oyunu girişi")]);
        let mut t = 0;
        let mut odul = Vec::new();
        for _ in 0..5000 {
            t += SURE_MS;
            odul.extend(m.zaman(t, &|_| 1000));
            if m.asama == Asama::Bitti {
                break;
            }
        }
        assert_eq!(m.asama, Asama::Bitti);
        let k = m.kazanan.unwrap();
        if k == 0 {
            let s = Odeme::sonuc("a", "emlak", 200, Bitis::Kazandi);
            assert_eq!(odul, vec![Odeme::yeni("a", 300, "Emlak oyunu kazancı"), s]);
        } else {
            let s = Odeme::sonuc("a", "emlak", -100, Bitis::Kaybetti);
            assert_eq!(odul, vec![s]);
        }
        // Para yaratılmadı / kaybolmadı denetimi yerine: kimse eksiye düşmedi.
        assert!(m.oyuncular.iter().all(|o| o.para >= 0));
    }

    #[test]
    fn uzaktaki_kisi_masayi_bir_kez_bekletir() {
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        m.otur(&kisi("b"), None, 1000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"basla"}), 1000, 0).unwrap();
        m.zaman(0, &|_| 1000);
        let i = m.sira;
        m.zaman(SURE_MS - 1, &|_| 1000);
        assert!(m.sira == i && m.faz == Faz::Zar);
        // Çift gelirse yeniden atar: en çok üç atış, her biri üç kısa adım.
        let mut t = SURE_MS;
        while m.sira == i {
            m.zaman(t, &|_| 1000);
            t += 1_000;
        }
        assert!(t <= SURE_MS + 9 * GEC_MS, "{t}");
        // Sıradaki kişinin süresi tam.
        assert!(m.bitis - t > SURE_MS - 3_000);
    }
}
