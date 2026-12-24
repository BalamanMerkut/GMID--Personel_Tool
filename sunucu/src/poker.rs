// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Texas Hold'em (limitsiz) masası: arkadaşlar aynı masada (en çok 6 koltuk), boş koltuklara isteğe bağlı
//! bilgisayar oyuncusu. Kurallar, el değerlendirme, yan potlar, bot kararları (Monte Carlo kazanma şansı +
//! pot oranı), sıra süresi ve öğretici ipuçları burada; veritabanı ve uçlar `salon`da.
//!
//! Kart: 0..52; değer = kart % 13 (0 = As), takım = kart / 13 (♠ ♥ ♦ ♣).

use crate::bot::bakiye::binlik;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const KOLTUK: usize = 6;
/// Sıra sendeyken düşünme süresi; dolunca kontrol (yoksa çekil) yapılır.
pub const SURE_MS: i64 = 30_000;
/// El bitince sonraki ele geçmeden önce bekleme (sonucu görmek için).
pub const ARA_MS: i64 = 6_000;
const BOT_ADLARI: [&str; 10] = [
    "Ayşe", "Kemal", "Zeynep", "Murat", "Elif", "Burak", "Deniz", "Selin", "Cem", "Ece",
];

/// Hızlı sözde rastgele (botlar ve olasılık hesabı için; desteyi kriptografik karıştırma `salon`da).
pub struct Rng(u64);

impl Rng {
    pub fn yeni() -> Rng {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        Rng(u64::from_le_bytes(b) | 1)
    }
    #[cfg(test)]
    pub fn tohum(t: u64) -> Rng {
        Rng(t | 1)
    }
    fn sayi(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn alt(&mut self, n: usize) -> usize {
        (self.sayi() % n as u64) as usize
    }
    pub fn oran(&mut self) -> f64 {
        (self.sayi() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// ---------------------------------------------------------------- El değerlendirme

fn deger(k: u8) -> u8 {
    match k % 13 {
        0 => 14,
        r => r + 1,
    }
}

/// 5 kartın puanı: büyük olan kazanır. Kategori << 20 | sıralı değerler.
pub fn puan5(el: &[u8; 5]) -> u32 {
    let mut d: Vec<u8> = el.iter().map(|&k| deger(k)).collect();
    d.sort_unstable_by(|a, b| b.cmp(a));
    let renk = el.iter().all(|&k| k / 13 == el[0] / 13);
    let mut tekil = d.clone();
    tekil.dedup();
    let kent = if tekil.len() == 5 {
        if d[0] - d[4] == 4 {
            Some(d[0])
        } else if d == [14, 5, 4, 3, 2] {
            Some(5)
        } else {
            None
        }
    } else {
        None
    };
    let mut gr: Vec<(u8, u8)> = tekil
        .iter()
        .map(|&v| (d.iter().filter(|&&x| x == v).count() as u8, v))
        .collect();
    gr.sort_by(|a, b| b.cmp(a));
    let ikinci = gr.get(1).map(|g| g.0);
    let kat: u32 = match (kent, renk, gr[0].0, ikinci) {
        (Some(_), true, _, _) => 8,
        (_, _, 4, _) => 7,
        (_, _, 3, Some(2)) => 6,
        (_, true, _, _) => 5,
        (Some(_), _, _, _) => 4,
        (_, _, 3, _) => 3,
        (_, _, 2, Some(2)) => 2,
        (_, _, 2, _) => 1,
        _ => 0,
    };
    let sira: Vec<u8> = match (kent, kat) {
        (Some(h), 4 | 8) => vec![h],
        _ => gr.iter().map(|g| g.1).collect(),
    };
    let mut p = kat << 20;
    for (i, v) in sira.iter().enumerate() {
        p |= (*v as u32) << (16 - 4 * i);
    }
    p
}

/// 5-7 kartın en iyi 5'li puanı.
pub fn en_iyi(kartlar: &[u8]) -> u32 {
    let n = kartlar.len();
    let mut en = 0;
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    for e in d + 1..n {
                        let p =
                            puan5(&[kartlar[a], kartlar[b], kartlar[c], kartlar[d], kartlar[e]]);
                        en = en.max(p);
                    }
                }
            }
        }
    }
    en
}

pub fn el_adi(p: u32) -> &'static str {
    match p >> 20 {
        8 if (p >> 16) & 15 == 14 => "Royal flush",
        8 => "Sıralı renk (straight flush)",
        7 => "Kare",
        6 => "Full (üçlü + çift)",
        5 => "Renk (floş)",
        4 => "Kent (sıralı)",
        3 => "Üçlü",
        2 => "İki çift",
        1 => "Bir çift",
        _ => "Yüksek kart",
    }
}

/// Kazanma şansı (beraberlik payı dahil): rastgele rakip elleri ve kalan ortak kartlarla deneme.
pub fn kazanma_sansi(kendi: &[u8], ortak: &[u8], rakip: usize, deneme: usize, r: &mut Rng) -> f64 {
    if rakip == 0 {
        return 1.0;
    }
    let mut kalan: Vec<u8> = (0..52)
        .filter(|k| !kendi.contains(k) && !ortak.contains(k))
        .collect();
    let gerek = 5 - ortak.len() + 2 * rakip;
    let mut toplam = 0.0;
    for _ in 0..deneme {
        for i in 0..gerek {
            let j = i + r.alt(kalan.len() - i);
            kalan.swap(i, j);
        }
        let mut masa: Vec<u8> = ortak.to_vec();
        masa.extend_from_slice(&kalan[2 * rakip..gerek]);
        let mut benim_k = masa.clone();
        benim_k.extend_from_slice(kendi);
        let benim = en_iyi(&benim_k);
        let mut en_iyi_rakip = 0;
        let mut esit = 1;
        let mut kaybettim = false;
        for o in 0..rakip {
            let mut k = masa.clone();
            k.extend_from_slice(&kalan[2 * o..2 * o + 2]);
            let p = en_iyi(&k);
            if p > benim {
                kaybettim = true;
                break;
            }
            if p == benim {
                esit += 1;
            }
            en_iyi_rakip = en_iyi_rakip.max(p);
        }
        if !kaybettim {
            toplam += 1.0 / esit as f64;
        }
    }
    toplam / deneme as f64
}

// ---------------------------------------------------------------- Masa

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Oyuncu {
    /// GMID kullanıcı kimliği; bilgisayar oyuncusunda `None`.
    pub kullanici: Option<String>,
    pub avatar: Option<String>,
    pub ad: String,
    pub bot: bool,
    /// El sürerken kalktı: el bitince koltuktan çıkar.
    #[serde(default)]
    pub ayrildi: bool,
    pub yigin: i64,
    pub kartlar: Vec<u8>,
    /// Bu sokakta (preflop/flop/turn/river) koyduğu.
    pub bu_tur: i64,
    /// Bu elde toplam koyduğu.
    pub toplam: i64,
    pub cekildi: bool,
    pub hepsi: bool,
    pub hamle: bool,
    /// Son hamlesi ("Gördü", "Artırdı 200"…), ekranda balon.
    pub son: Option<String>,
    /// Son görüldüğü an (uzun süre yoksa masadan kaldırılır).
    #[serde(default)]
    pub gorulme: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Kazanan {
    pub ad: String,
    pub miktar: i64,
    pub el: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Masa {
    pub sahip: String,
    /// Sıradaki insan oyuncunun süresinin dolacağı an (ms).
    #[serde(default)]
    pub sure: i64,
    /// Son elin bittiği an (ms).
    #[serde(default)]
    pub bitis: i64,
    pub oyuncular: Vec<Oyuncu>,
    pub deste: Vec<u8>,
    pub ortak: Vec<u8>,
    pub dagitici: usize,
    pub sira: usize,
    pub kucuk: i64,
    pub buyuk: i64,
    pub en_yuksek: i64,
    pub son_artis: i64,
    /// 0 preflop, 1 flop, 2 turn, 3 river, 4 el bitti.
    pub asama: u8,
    pub olaylar: Vec<String>,
    pub sonuc: Vec<Kazanan>,
    pub acik: bool,
    pub el_no: u32,
    /// Masayı açan ipuçlarını kapattı: kimseye gönderilmez.
    #[serde(default)]
    pub ipucusuz: bool,
}

impl Masa {
    /// Boş masa; `kucuk` küçük kör.
    pub fn yeni(sahip: &str, kucuk: i64) -> Masa {
        Masa {
            sahip: sahip.into(),
            sure: 0,
            bitis: 0,
            oyuncular: Vec::new(),
            deste: Vec::new(),
            ortak: Vec::new(),
            dagitici: 0,
            sira: 0,
            kucuk,
            buyuk: kucuk * 2,
            en_yuksek: 0,
            son_artis: 0,
            asama: 4,
            olaylar: Vec::new(),
            sonuc: Vec::new(),
            acik: false,
            el_no: 0,
            ipucusuz: false,
        }
    }

    pub fn koltugu(&self, kullanici: &str) -> Option<usize> {
        self.oyuncular
            .iter()
            .position(|o| o.kullanici.as_deref() == Some(kullanici) && !o.ayrildi)
    }

    /// Kullanıcıyı oturtur (ya da fişi bittiyse yeniden alış). El sürerken oturan bir sonraki elde girer.
    pub fn otur(
        &mut self,
        kullanici: &str,
        ad: &str,
        avatar: Option<String>,
        alis: i64,
        t: i64,
    ) -> Result<(), &'static str> {
        if let Some(i) = self.koltugu(kullanici) {
            let o = &mut self.oyuncular[i];
            if o.yigin > 0 {
                return Err("Zaten masadasın");
            }
            if self.asama < 4 && !o.cekildi {
                return Err("El bitince yeniden alış yapabilirsin");
            }
            o.yigin = alis;
            o.gorulme = t;
            self.olaylar
                .push(format!("{ad} yeniden {} fiş aldı.", binlik(alis)));
            return Ok(());
        }
        if self.oyuncular.iter().filter(|o| !o.ayrildi).count() >= KOLTUK {
            return Err("Masa dolu (6 kişi)");
        }
        let mut o = Oyuncu::yeni(ad, false, alis);
        o.kullanici = Some(kullanici.into());
        o.avatar = avatar;
        o.gorulme = t;
        // El sürüyorsa bu eli izler.
        o.cekildi = self.asama < 4;
        self.oyuncular.push(o);
        self.olaylar
            .push(format!("{ad} masaya oturdu ({} fiş).", binlik(alis)));
        Ok(())
    }

    /// Kalkar; geri dönecek fiş. El sürerken kalkarsa ortaya koyduğu gider.
    pub fn kalk(&mut self, kullanici: &str, t: i64, r: &mut Rng) -> i64 {
        let Some(i) = self.koltugu(kullanici) else {
            return 0;
        };
        let geri = std::mem::take(&mut self.oyuncular[i].yigin);
        let ad = self.oyuncular[i].ad.clone();
        if self.asama < 4 {
            let sirasi = self.sira == i;
            let o = &mut self.oyuncular[i];
            o.cekildi = true;
            o.hepsi = false;
            o.ayrildi = true;
            o.son = Some("Kalktı".into());
            if sirasi {
                self.sira_ilerle();
            }
            self.olaylar.push(format!("{ad} masadan kalktı."));
            self.ilerle(t, r);
        } else {
            self.oyuncular.remove(i);
            self.olaylar.push(format!("{ad} masadan kalktı."));
            if self.dagitici >= self.oyuncular.len() {
                self.dagitici = 0;
            }
        }
        if self.sahip == kullanici {
            let yeni: Option<String> = self.insanlar().next().map(String::from);
            if let Some(y) = yeni {
                self.sahip = y;
            }
        }
        geri
    }

    /// Sunucu kapalı kaldı: süren sayaçlar `ms` kadar ileri alınır, herkes şimdi görülmüş sayılır.
    pub fn ertele(&mut self, ms: i64, t: i64) {
        for x in [&mut self.sure, &mut self.bitis] {
            if *x > 0 {
                *x += ms;
            }
        }
        for o in &mut self.oyuncular {
            o.gorulme = t;
        }
    }

    /// Masa dağılıyor: herkesin fişi, süren elde koyduklarıyla birlikte.
    pub fn dagit(&self) -> Vec<(String, i64)> {
        self.oyuncular
            .iter()
            .filter(|o| !o.ayrildi)
            .filter_map(|o| {
                let ortada = if self.asama < 4 { o.toplam } else { 0 };
                Some((o.kullanici.clone()?, o.yigin + ortada))
            })
            .collect()
    }

    pub fn insanlar(&self) -> impl Iterator<Item = &str> {
        self.oyuncular
            .iter()
            .filter(|o| !o.ayrildi)
            .filter_map(|o| o.kullanici.as_deref())
    }

    pub fn bot_ekle(&mut self, r: &mut Rng) -> Result<(), &'static str> {
        if self.oyuncular.iter().filter(|o| !o.ayrildi).count() >= KOLTUK {
            return Err("Masa dolu (6 kişi)");
        }
        let ad = self.bot_adi(r);
        let mut o = Oyuncu::yeni(&ad, true, self.buyuk * 100);
        o.cekildi = self.asama < 4;
        self.olaylar.push(format!("🤖 {ad} masaya oturdu."));
        self.oyuncular.push(o);
        Ok(())
    }

    pub fn bot_cikar(&mut self) -> Result<(), &'static str> {
        if self.asama < 4 {
            return Err("Bilgisayar oyuncusunu el bitince çıkarabilirsin");
        }
        let i = self
            .oyuncular
            .iter()
            .rposition(|o| o.bot)
            .ok_or("Masada bilgisayar oyuncusu yok")?;
        let o = self.oyuncular.remove(i);
        self.olaylar.push(format!("🤖 {} masadan kalktı.", o.ad));
        if self.dagitici >= self.oyuncular.len() {
            self.dagitici = 0;
        }
        Ok(())
    }

    fn bot_adi(&self, r: &mut Rng) -> String {
        let bos: Vec<&str> = BOT_ADLARI
            .iter()
            .copied()
            .filter(|a| !self.oyuncular.iter().any(|o| o.ad == format!("🤖 {a}")))
            .collect();
        format!(
            "🤖 {}",
            bos.get(r.alt(bos.len().max(1))).copied().unwrap_or("Bot")
        )
    }

    /// Ele girebilecek (fişi olan) oyuncu sayısı.
    pub fn hazir(&self) -> usize {
        self.oyuncular
            .iter()
            .filter(|o| o.yigin > 0 && !o.ayrildi)
            .count()
    }

    pub fn pot(&self) -> i64 {
        self.oyuncular.iter().map(|o| o.toplam).sum()
    }

    fn sonraki(&self, i: usize) -> usize {
        (i + 1) % self.oyuncular.len()
    }

    fn oynayabilir(&self, i: usize) -> bool {
        let o = &self.oyuncular[i];
        !o.cekildi && !o.hepsi
    }

    fn odet(&mut self, i: usize, miktar: i64) -> i64 {
        let o = &mut self.oyuncular[i];
        let m = miktar.min(o.yigin).max(0);
        o.yigin -= m;
        o.bu_tur += m;
        o.toplam += m;
        if o.yigin == 0 {
            o.hepsi = true;
        }
        m
    }

    fn olay(&mut self, s: String) {
        self.olaylar.push(s);
    }

    /// Yeni el. `deste`: karıştırılmış 52 kart. Fişi olan 2 kişi yoksa başlamaz.
    pub fn yeni_el(&mut self, deste: Vec<u8>, t: i64, r: &mut Rng) -> bool {
        // El sürerken kalkanlar ve fişi biten bilgisayar oyuncuları çıkar.
        let dagitan = self.oyuncular.get(self.dagitici).map(|o| o.ad.clone());
        let mut cikan = Vec::new();
        self.oyuncular.retain(|o| {
            let kal = !o.ayrildi && !(o.bot && o.yigin == 0);
            if !kal && o.bot {
                cikan.push(o.ad.clone());
            }
            kal
        });
        for ad in cikan {
            self.olaylar
                .push(format!("{ad} fişi bitince masadan kalktı."));
        }
        self.dagitici = dagitan
            .and_then(|d| self.oyuncular.iter().position(|o| o.ad == d))
            .unwrap_or(0);
        if self.hazir() < 2 {
            self.asama = 4;
            return false;
        }
        self.el_no += 1;
        self.olaylar.clear();
        self.sonuc.clear();
        self.acik = false;
        self.ortak.clear();
        self.deste = deste;
        for o in &mut self.oyuncular {
            o.kartlar.clear();
            o.bu_tur = 0;
            o.toplam = 0;
            o.cekildi = o.yigin == 0;
            o.hepsi = false;
            o.hamle = false;
            o.son = None;
        }
        self.dagitici = self.sonraki_aktif(self.dagitici);
        let (kb, bb) = if self.hazir() == 2 {
            // İki kişide dağıtıcı küçük kör koyar.
            (self.dagitici, self.sonraki_aktif(self.dagitici))
        } else {
            let kb = self.sonraki_aktif(self.dagitici);
            (kb, self.sonraki_aktif(kb))
        };
        let (k, b) = (self.kucuk, self.buyuk);
        self.odet(kb, k);
        self.oyuncular[kb].son = Some(format!("Küçük kör {}", binlik(k)));
        self.odet(bb, b);
        self.oyuncular[bb].son = Some(format!("Büyük kör {}", binlik(b)));
        self.olay(format!(
            "{}. el: {} küçük kör ({}), {} büyük kör ({}) koydu.",
            self.el_no,
            self.oyuncular[kb].ad,
            binlik(k),
            self.oyuncular[bb].ad,
            binlik(b)
        ));
        self.en_yuksek = b;
        self.son_artis = b;
        for _ in 0..2 {
            for i in 0..self.oyuncular.len() {
                if !self.oyuncular[i].cekildi {
                    let kart = self.deste.pop().unwrap_or(0);
                    self.oyuncular[i].kartlar.push(kart);
                }
            }
        }
        self.asama = 0;
        self.sira = bb;
        self.sira_ilerle();
        self.ilerle(t, r);
        true
    }

    /// Fişi olan bir sonraki koltuk.
    fn sonraki_aktif(&self, i: usize) -> usize {
        let mut j = i;
        for _ in 0..self.oyuncular.len() {
            j = self.sonraki(j);
            if self.oyuncular[j].yigin > 0 && !self.oyuncular[j].ayrildi {
                return j;
            }
        }
        i
    }

    /// Zamanla olanlar: süresi dolan oyuncu adına hamle, el arasından sonra yeni el.
    pub fn zaman(&mut self, t: i64, deste: impl FnOnce() -> Vec<u8>, r: &mut Rng) -> bool {
        if self.asama < 4 {
            let i = self.sira;
            if !self.oyuncular[i].bot && t > self.sure {
                let e = if self.en_yuksek > self.oyuncular[i].bu_tur {
                    "cekil"
                } else {
                    "gor"
                };
                let _ = self.uygula(i, e, 0);
                self.olay(format!("{}: süre doldu.", self.oyuncular[i].ad));
                self.sira_ilerle();
                self.ilerle(t, r);
                return true;
            }
            false
        } else if self.el_no > 0 && t > self.bitis + ARA_MS && self.hazir() >= 2 {
            self.yeni_el(deste(), t, r)
        } else {
            false
        }
    }

    /// Sırayı oynayabilecek bir sonraki oyuncuya geçirir.
    pub fn sira_ilerle(&mut self) {
        let mut i = self.sira;
        for _ in 0..self.oyuncular.len() {
            i = self.sonraki(i);
            if self.oynayabilir(i) {
                self.sira = i;
                return;
            }
        }
    }

    fn tur_bitti(&self) -> bool {
        let acabilen: Vec<&Oyuncu> = self
            .oyuncular
            .iter()
            .filter(|o| !o.cekildi && !o.hepsi)
            .collect();
        let tek = acabilen.len() <= 1;
        acabilen
            .iter()
            .all(|o| o.bu_tur == self.en_yuksek && (o.hamle || tek))
    }

    /// Hamle: "cekil" | "gor" (kontrol / öde) | "artir" (bu sokaktaki toplam bahsi `miktar`a çıkar) | "hepsi".
    pub fn uygula(&mut self, i: usize, eylem: &str, miktar: i64) -> Result<(), &'static str> {
        let (bu_tur, yigin, ad) = {
            let o = &self.oyuncular[i];
            (o.bu_tur, o.yigin, o.ad.clone())
        };
        let odenecek = self.en_yuksek - bu_tur;
        let maks = bu_tur + yigin;
        let artir = |m: &mut Masa, hedef: i64| {
            m.odet(i, hedef - bu_tur);
            if hedef - m.en_yuksek >= m.son_artis {
                m.son_artis = hedef - m.en_yuksek;
            }
            m.en_yuksek = hedef;
            for (j, o) in m.oyuncular.iter_mut().enumerate() {
                if j != i {
                    o.hamle = false;
                }
            }
        };
        let yazi = match eylem {
            "cekil" => {
                self.oyuncular[i].cekildi = true;
                "Çekildi".to_string()
            }
            "gor" if odenecek <= 0 => "Kontrol".to_string(),
            "gor" => {
                let m = self.odet(i, odenecek);
                if self.oyuncular[i].hepsi {
                    format!("Hepsini koydu ({})", binlik(m))
                } else {
                    format!("Gördü {}", binlik(m))
                }
            }
            "artir" => {
                let hedef = miktar.min(maks);
                if hedef <= self.en_yuksek {
                    return Err("Artırmak için şimdiki bahisten fazlasını yazmalısın");
                }
                if hedef < self.en_yuksek + self.son_artis && hedef < maks {
                    return Err("Artış en az bir önceki artış kadar olmalı");
                }
                artir(self, hedef);
                if self.oyuncular[i].hepsi {
                    format!("Hepsini koydu ({})", binlik(hedef))
                } else if odenecek == 0 && self.asama > 0 && bu_tur == 0 {
                    format!("Bahis {}", binlik(hedef))
                } else {
                    format!("Artırdı → {}", binlik(hedef))
                }
            }
            "hepsi" => {
                if maks > self.en_yuksek {
                    artir(self, maks);
                } else {
                    self.odet(i, odenecek);
                }
                format!("Hepsini koydu ({})", binlik(maks))
            }
            _ => return Err("Geçersiz hamle"),
        };
        self.oyuncular[i].hamle = true;
        self.olay(format!("{ad}: {yazi}"));
        self.oyuncular[i].son = Some(yazi);
        Ok(())
    }

    /// Kullanıcının sırası gelene ya da el bitene kadar botları oynatır.
    pub fn ilerle(&mut self, t: i64, r: &mut Rng) {
        for _ in 0..200 {
            if self.asama == 4 {
                return;
            }
            let kalan = self.oyuncular.iter().filter(|o| !o.cekildi).count();
            if kalan <= 1 {
                self.tek_kazanan();
                self.bitis = t;
                return;
            }
            if self.tur_bitti() {
                self.sonraki_asama();
                if self.asama == 4 {
                    self.bitis = t;
                }
                continue;
            }
            let i = self.sira;
            if !self.oyuncular[i].bot {
                self.sure = t + SURE_MS;
                return;
            }
            let (e, m) = self.bot_karari(i, r);
            if self.uygula(i, e, m).is_err() {
                let _ = self.uygula(
                    i,
                    if self.en_yuksek > self.oyuncular[i].bu_tur {
                        "cekil"
                    } else {
                        "gor"
                    },
                    0,
                );
            }
            self.sira_ilerle();
        }
    }

    fn sonraki_asama(&mut self) {
        for o in &mut self.oyuncular {
            o.bu_tur = 0;
            o.hamle = false;
            if !o.cekildi && !o.hepsi {
                o.son = None;
            }
        }
        self.en_yuksek = 0;
        self.son_artis = self.buyuk;
        if self.asama >= 3 {
            self.hesaplas();
            return;
        }
        let n = if self.asama == 0 { 3 } else { 1 };
        for _ in 0..n {
            let k = self.deste.pop().unwrap_or(0);
            self.ortak.push(k);
        }
        self.asama += 1;
        let ad = ["", "Flop", "Turn", "River"][self.asama as usize];
        let kartlar: Vec<String> = self.ortak.iter().map(|&k| kart_yazi(k)).collect();
        self.olay(format!("{ad}: {}", kartlar.join(" ")));
        self.sira = self.dagitici;
        self.sira_ilerle();
    }

    fn tek_kazanan(&mut self) {
        let pot = self.pot();
        if let Some(i) = self.oyuncular.iter().position(|o| !o.cekildi) {
            self.oyuncular[i].yigin += pot;
            let ad = self.oyuncular[i].ad.clone();
            self.olay(format!("Herkes çekildi: {ad} {} kazandı.", binlik(pot)));
            self.sonuc = vec![Kazanan {
                ad,
                miktar: pot,
                el: None,
            }];
        }
        self.asama = 4;
    }

    /// Showdown: yan potlar dahil dağıtım.
    fn hesaplas(&mut self) {
        while self.ortak.len() < 5 {
            let k = self.deste.pop().unwrap_or(0);
            self.ortak.push(k);
        }
        self.acik = true;
        let puan: Vec<Option<u32>> = self
            .oyuncular
            .iter()
            .map(|o| {
                (!o.cekildi).then(|| {
                    let mut k = self.ortak.clone();
                    k.extend_from_slice(&o.kartlar);
                    en_iyi(&k)
                })
            })
            .collect();
        let mut seviyeler: Vec<i64> = self
            .oyuncular
            .iter()
            .filter(|o| !o.cekildi)
            .map(|o| o.toplam)
            .collect();
        seviyeler.sort_unstable();
        seviyeler.dedup();
        let mut kazanc = vec![0i64; self.oyuncular.len()];
        let mut onceki = 0;
        for &sev in &seviyeler {
            let pot: i64 = self
                .oyuncular
                .iter()
                .map(|o| o.toplam.min(sev) - o.toplam.min(onceki))
                .sum();
            onceki = sev;
            if pot == 0 {
                continue;
            }
            let hak: Vec<usize> = (0..self.oyuncular.len())
                .filter(|&i| puan[i].is_some() && self.oyuncular[i].toplam >= sev)
                .collect();
            let en = hak.iter().filter_map(|&i| puan[i]).max().unwrap_or(0);
            // Kalan kuruş dağıtıcının solundan başlayarak.
            let mut kazananlar: Vec<usize> =
                hak.into_iter().filter(|&i| puan[i] == Some(en)).collect();
            let n = self.oyuncular.len();
            kazananlar.sort_by_key(|&i| (i + n - self.dagitici - 1) % n);
            let pay = pot / kazananlar.len() as i64;
            let mut artan = pot - pay * kazananlar.len() as i64;
            for &i in &kazananlar {
                kazanc[i] += pay + if artan > 0 { 1 } else { 0 };
                artan -= 1;
            }
        }
        // Çekilenlerin fazladan koyduğu (kimse eşleşmediyse) en yüksek seviyeyi aşan kısım: geri ver.
        let ust = seviyeler.last().copied().unwrap_or(0);
        for (i, o) in self.oyuncular.iter().enumerate() {
            if o.toplam > ust {
                kazanc[i] += o.toplam - ust;
            }
        }
        self.sonuc.clear();
        for (i, &k) in kazanc.iter().enumerate() {
            if k > 0 {
                self.oyuncular[i].yigin += k;
                let el = puan[i].map(|p| el_adi(p).to_string());
                let ad = self.oyuncular[i].ad.clone();
                self.olay(format!(
                    "{ad} {} kazandı{}",
                    binlik(k),
                    el.as_ref().map(|e| format!(" ({e})")).unwrap_or_default()
                ));
                self.sonuc.push(Kazanan { ad, miktar: k, el });
            }
        }
        self.asama = 4;
    }

    fn bot_karari(&self, i: usize, r: &mut Rng) -> (&'static str, i64) {
        let o = &self.oyuncular[i];
        let rakip = self
            .oyuncular
            .iter()
            .enumerate()
            .filter(|(j, x)| *j != i && !x.cekildi)
            .count();
        let sans = kazanma_sansi(&o.kartlar, &self.ortak, rakip, 250, r);
        let pot = self.pot();
        let odenecek = (self.en_yuksek - o.bu_tur).min(o.yigin);
        let zar = r.oran();
        let boyut = |kat: f64| -> i64 {
            let hedef = self.en_yuksek + ((pot as f64 * kat) as i64).max(self.son_artis);
            hedef.min(o.bu_tur + o.yigin)
        };
        if odenecek == 0 {
            if sans > 0.7 || (sans > 0.5 && zar < 0.35) || zar < 0.07 {
                ("artir", boyut(0.5 + zar * 0.4))
            } else {
                ("gor", 0)
            }
        } else {
            let gerekli = odenecek as f64 / (pot + odenecek) as f64;
            if sans > 0.75 && zar < 0.55 {
                ("artir", boyut(0.75))
            } else if sans >= gerekli + 0.04 || (sans >= gerekli && zar < 0.5) || zar < 0.04 {
                ("gor", 0)
            } else {
                ("cekil", 0)
            }
        }
    }

    /// Öğretici: kullanıcının sırasıysa kazanma şansı ve öneri.
    fn ipucu(&self, ben: usize, r: &mut Rng) -> Value {
        if self.asama == 4 || self.sira != ben || !self.oynayabilir(ben) {
            return Value::Null;
        }
        let o = &self.oyuncular[ben];
        let rakip = self
            .oyuncular
            .iter()
            .enumerate()
            .filter(|(j, x)| *j != ben && !x.cekildi)
            .count();
        let sans = kazanma_sansi(&o.kartlar, &self.ortak, rakip, 600, r);
        let pot = self.pot();
        let odenecek = (self.en_yuksek - o.bu_tur).min(o.yigin);
        let yuzde = (sans * 100.0).round() as i64;
        let (oneri, ton) = if odenecek == 0 {
            if sans > 0.6 {
                (
                    "Elin güçlü: Bahis / Artır ile potu büyütebilirsin.".to_string(),
                    "iyi",
                )
            } else {
                (
                    "Ödemen gereken bir şey yok: Kontrol ile bedavaya sonraki kartı gör."
                        .to_string(),
                    "orta",
                )
            }
        } else {
            let gerekli = odenecek as f64 / (pot + odenecek) as f64;
            let g = (gerekli * 100.0).round() as i64;
            if sans > 0.7 && sans > gerekli + 0.2 {
                (format!("Çok iyi durumdasın: artırmayı düşün. (Gereken şans %{g}, seninki %{yuzde})"), "iyi")
            } else if sans >= gerekli {
                (format!("Görmeye değer: {odenecek} ödeyip {} kazanabilirsin; bunun için %{g} şans yeter, seninki %{yuzde}.", pot + odenecek), "orta")
            } else {
                (format!("Görmek kârsız görünüyor: %{g} şans gerekir, seninki %{yuzde}. Çekilmek mantıklı (blöf yapmıyorsan)."), "kotu")
            }
        };
        let el = if self.ortak.len() >= 3 {
            let mut k = self.ortak.clone();
            k.extend_from_slice(&o.kartlar);
            el_adi(en_iyi(&k)).to_string()
        } else if o.kartlar.len() == 2 && o.kartlar[0] % 13 == o.kartlar[1] % 13 {
            "Cep çifti (elde çift): iyi başlangıç".to_string()
        } else if o.kartlar.len() == 2 && deger(o.kartlar[0]).min(deger(o.kartlar[1])) >= 10 {
            "İki büyük kart: iyi başlangıç".to_string()
        } else if o.kartlar.len() == 2 && o.kartlar[0] / 13 == o.kartlar[1] / 13 {
            "Aynı renk iki kart: renk umudu var".to_string()
        } else {
            "Sıradan başlangıç eli".to_string()
        };
        json!({ "sans": yuzde, "oneri": oneri, "ton": ton, "el": el })
    }

    /// `ben` koltuğundaki kişiye gösterilecek hâli (başkalarının kartları el sonunda açılmadıysa gizli).
    pub fn gorunum(&self, ben: Option<usize>, t: i64, r: &mut Rng) -> Value {
        let oyuncular: Vec<Value> = self
            .oyuncular
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.ayrildi || self.asama < 4)
            .map(|(i, o)| {
                let goster = Some(i) == ben || (self.acik && !o.cekildi);
                json!({
                    "ad": o.ad, "avatar": o.avatar, "bot": o.bot, "kullanici": o.kullanici,
                    "yigin": o.yigin, "bu_tur": o.bu_tur, "cekildi": o.cekildi, "hepsi": o.hepsi, "son": o.son,
                    "kartlar": if goster { json!(o.kartlar) } else { json!(o.kartlar.iter().map(|_| Value::Null).collect::<Vec<_>>()) },
                    "dagitici": i == self.dagitici && self.el_no > 0,
                    "sira": self.asama < 4 && i == self.sira,
                    "ben": Some(i) == ben,
                })
            })
            .collect();
        let (odenecek, min_artis, maks) = match ben.map(|i| &self.oyuncular[i]) {
            Some(o) => {
                let maks = o.bu_tur + o.yigin;
                (
                    (self.en_yuksek - o.bu_tur).min(o.yigin).max(0),
                    (self.en_yuksek + self.son_artis).min(maks),
                    maks,
                )
            }
            None => (0, 0, 0),
        };
        let siram = ben.is_some_and(|i| self.asama < 4 && self.sira == i);
        json!({
            "oyuncular": oyuncular,
            "ortak": self.ortak,
            "pot": self.pot(),
            "asama": self.asama,
            "kucuk": self.kucuk,
            "buyuk": self.buyuk,
            "en_yuksek": self.en_yuksek,
            "odenecek": odenecek,
            "min_artis": min_artis,
            "maks": maks,
            "olaylar": self.olaylar,
            "sonuc": self.sonuc,
            "el_no": self.el_no,
            "siram": siram,
            "kalan_sure": if self.asama < 4 && !self.oyuncular[self.sira].bot { (self.sure - t).max(0) } else { 0 },
            "sonraki_el": if self.asama == 4 && self.el_no > 0 && self.hazir() >= 2 { (self.bitis + ARA_MS - t).max(0) } else { -1 },
            "ipucu_acik": !self.ipucusuz,
            "ipucu": ben.filter(|_| !self.ipucusuz).map(|i| self.ipucu(i, r)).unwrap_or(Value::Null),
        })
    }
}

impl Oyuncu {
    fn yeni(ad: &str, bot: bool, yigin: i64) -> Oyuncu {
        Oyuncu {
            kullanici: None,
            avatar: None,
            ad: ad.into(),
            bot,
            ayrildi: false,
            gorulme: 0,
            yigin,
            kartlar: Vec::new(),
            bu_tur: 0,
            toplam: 0,
            cekildi: false,
            hepsi: false,
            hamle: false,
            son: None,
        }
    }
}

pub fn kart_yazi(k: u8) -> String {
    const D: [&str; 13] = [
        "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
    ];
    const T: [&str; 4] = ["♠", "♥", "♦", "♣"];
    format!("{}{}", D[(k % 13) as usize], T[(k / 13) as usize % 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "AS" gibi yazıdan kart (S ♠, H ♥, D ♦, C ♣; T = 10).
    fn k(s: &str) -> u8 {
        let (d, t) = s.split_at(s.len() - 1);
        let d = "A23456789TJQK".find(d).unwrap() as u8;
        let t = "SHDC".find(t).unwrap() as u8;
        t * 13 + d
    }
    fn el(s: &str) -> Vec<u8> {
        s.split(' ').map(k).collect()
    }

    #[test]
    fn eller_siralanir() {
        let p = |s: &str| en_iyi(&el(s));
        assert_eq!(el_adi(p("AS KS QS JS TS 2H 3D")), "Royal flush");
        assert_eq!(el_adi(p("9S 8S 7S 6S 5S")), "Sıralı renk (straight flush)");
        assert_eq!(el_adi(p("AS 2D 3C 4H 5S 9H KD")), "Kent (sıralı)");
        assert_eq!(el_adi(p("2S 2D 2C 9H 9S")), "Full (üçlü + çift)");
        assert!(p("AS 2D 3C 4H 5S") < p("2S 3D 4C 5H 6S"));
        assert!(p("KS KD 2C 3H 4S") > p("QS QD AC KH JS"));
        assert!(p("KS KD 9C 9H 4S") > p("KS KD 8C 8H AS"));
        assert_eq!(p("AS KD 9C 7H 4S 3D 2C"), p("AD KH 9S 7C 4H 3S 2D"));
        assert!(p("2S 4S 6S 8S TS") > p("AS KD QC JH TS"));
    }

    #[test]
    fn sans_mantikli() {
        let mut r = Rng::tohum(7);
        let aa = kazanma_sansi(&el("AS AH"), &[], 1, 2000, &mut r);
        let k72 = kazanma_sansi(&el("7S 2D"), &[], 1, 2000, &mut r);
        assert!(aa > 0.8 && k72 < 0.4, "{aa} {k72}");
        assert_eq!(
            kazanma_sansi(&el("AS AH"), &el("AD AC KS"), 3, 200, &mut r),
            1.0
        );
    }

    #[test]
    fn yan_pot_dagitilir() {
        let mut m = Masa::yeni("a", 5);
        for (i, ad) in ["a", "b", "c", "d"].iter().enumerate() {
            m.otur(ad, ad, None, 1000, 0).unwrap();
            let _ = i;
        }
        m.dagitici = 3;
        m.asama = 3;
        m.ortak = el("2S 7D 9C JH KS");
        // a: KK (üçlü) 100 all-in; b: AA 500; c: QQ 500; d çekildi 50.
        let ayar = [
            ("KH KD", 100, false),
            ("AS AD", 500, false),
            ("QS QD", 500, false),
            ("3C 4C", 50, true),
        ];
        for (i, (kart, toplam, cek)) in ayar.iter().enumerate() {
            let o = &mut m.oyuncular[i];
            o.kartlar = el(kart);
            o.toplam = *toplam;
            o.cekildi = *cek;
            o.yigin = 0;
        }
        m.hesaplas();
        // Ana pot 100×3 + 50 = 350 → a; yan pot 400×2 = 800 → AA.
        assert_eq!(m.oyuncular[0].yigin, 350);
        assert_eq!(m.oyuncular[1].yigin, 800);
        assert_eq!(m.oyuncular[2].yigin, 0);
        assert_eq!(m.sonuc.len(), 2);
    }

    #[test]
    fn oturma_kalkma_ve_iki_kisi() {
        let mut r = Rng::tohum(3);
        let mut m = Masa::yeni("a", 5);
        m.otur("a", "Ali", None, 1000, 0).unwrap();
        assert_eq!(m.otur("a", "Ali", None, 1000, 0), Err("Zaten masadasın"));
        assert!(!m.yeni_el((0..52).collect(), 0, &mut r));
        m.otur("b", "Ayşe", None, 1000, 0).unwrap();
        assert!(m.yeni_el((0..52).collect(), 0, &mut r));
        // İki kişide dağıtıcı küçük kör: sıra ondadır.
        let d = m.dagitici;
        assert_eq!(m.oyuncular[d].bu_tur, 5);
        assert_eq!(m.sira, d);
        assert_eq!(
            m.gorunum(Some(1 - d), 0, &mut r)["oyuncular"][d]["kartlar"],
            json!([null, null])
        );
        // Süre dolunca otomatik çekilir; diğeri potu alır.
        assert!(m.zaman(SURE_MS + 1, Vec::new, &mut r));
        assert_eq!(m.asama, 4);
        assert_eq!(m.oyuncular[1 - d].yigin, 1005);
        // El arasından sonra yeni el kendiliğinden.
        assert!(m.zaman(SURE_MS + 2 + ARA_MS, || (0..52).collect(), &mut r));
        assert_eq!(m.el_no, 2);
        // El sürerken kalkan: koyduğu gider, yığını döner, el biter.
        let i = m.koltugu("a").unwrap();
        let geri = m.kalk("a", 0, &mut r);
        assert_eq!(geri + m.oyuncular[1 - i].yigin, 2000);
        assert_eq!(m.asama, 4);
        assert_eq!(m.sahip, "b");
    }

    #[test]
    fn fisler_korunur() {
        // Rastgele yüzlerce el (2 kişi + 2 bilgisayar): toplam fiş hiç değişmesin, takılmasın.
        let mut r = Rng::tohum(42);
        for _ in 0..8 {
            let mut m = Masa::yeni("a", 5);
            m.otur("a", "A", None, 1000, 0).unwrap();
            m.otur("b", "B", None, 1000, 0).unwrap();
            m.bot_ekle(&mut r).unwrap();
            m.bot_ekle(&mut r).unwrap();
            for _ in 0..10 {
                let mut d: Vec<u8> = (0..52).collect();
                for i in (1..52).rev() {
                    d.swap(i, r.alt(i + 1));
                }
                let once: i64 = m.oyuncular.iter().map(|o| o.yigin).sum();
                if !m.yeni_el(d, 0, &mut r) {
                    break;
                }
                let mut adim = 0;
                while m.asama < 4 {
                    adim += 1;
                    assert!(adim < 200, "el takıldı");
                    let i = m.sira;
                    assert!(!m.oyuncular[i].bot);
                    let e = ["cekil", "gor", "gor", "artir", "hepsi"][r.alt(5)];
                    let mik = m.en_yuksek + m.son_artis + r.alt(200) as i64;
                    if m.uygula(i, e, mik).is_err() {
                        m.uygula(i, "gor", 0).unwrap();
                    }
                    m.sira_ilerle();
                    m.ilerle(0, &mut r);
                    let _ = m.gorunum(Some(0), 0, &mut r);
                }
                let sonra: i64 = m.oyuncular.iter().map(|o| o.yigin).sum();
                assert_eq!(once, sonra);
            }
        }
    }
}
