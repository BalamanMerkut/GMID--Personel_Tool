// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Okey: 4 kişilik masa, boş yerlere isteğe bağlı bilgisayar oyuncusu.
//!
//! - 106 taş: 4 renk (kırmızı, sarı, mavi, siyah) × 1-13 × 2 + 2 sahte okey. Taş kimliği 0..106;
//!   `tur` = kimlik / 2 (0..52: renk × 13 + sayı-1), 104 ve 105 sahte okey (`SAHTE`).
//! - Gösterge açılır; aynı rengin bir üstü okeydir (13'ten sonra 1). Okey her taşın yerine geçer, sahte okey
//!   okeyin kendi değeridir.
//! - Herkese 14, dağıtanın sağındakine 15 taş. Sırası gelen ortadan ya da solundakinin attığı taştan çeker,
//!   bir taş atar. 14 taşın hepsi per (aynı renk ardışık en az 3, 12-13-1 olur; ya da aynı sayı farklı renk
//!   3-4) ya da 7 çift olunca son taşı atarak biter. Çiftle ya da okeyi atarak bitirmek iki kat öder.
//! - El başında her insan giriş öder (altınsız masa da açılabilir), biten masadaki girişlerin toplamını alır.
//!   İlk hamlesinde göstergenin eşini gösteren giriş kadar ödül alır.
//! - Bitiş denetimi ve bilgisayarın kararları en çok taşı pere yerleştiren arama (`en_cok`) ile yapılır.

use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const KOLTUK: usize = 4;
/// İnsanın düşünme süresi; dolunca ortadan çekip en işe yaramaz taşı atar.
pub const SURE_MS: i64 = 30_000;
/// Bilgisayarın hamle arası.
pub const BOT_MS: i64 = 1_500;
/// El bitince sonraki ele kadar (sonucu görmek için).
pub const ARA_MS: i64 = 10_000;
/// Masa girişleri (el başına); 0 = altınsız.
pub const GIRISLER: [i64; 6] = [0, 50, 100, 250, 500, 1_000];
pub const SAHTE: u8 = 52;
pub(crate) const BOT_ADLARI: [&str; 8] = [
    "Hacı Bey",
    "Nuri Usta",
    "Fadime",
    "Rıza",
    "Saniye",
    "Cevdet",
    "Halil",
    "Sevim",
];

pub fn tur(t: u8) -> u8 {
    if t >= 104 {
        SAHTE
    } else {
        t / 2
    }
}

/// Göstergeye göre okeyin türü.
pub fn okey_turu(gosterge: u8) -> u8 {
    let k = tur(gosterge) % 52;
    k / 13 * 13 + (k % 13 + 1) % 13
}

/// Eldeki taşlar → (tür sayaçları, okey sayısı). Sahte okey okeyin türüne sayılır.
pub fn sayac(el: &[u8], okey: u8) -> ([u8; 52], u8) {
    let mut c = [0u8; 52];
    let mut w = 0;
    for &t in el {
        let k = tur(t);
        if k == okey {
            w += 1;
        } else if k == SAHTE {
            c[okey as usize] += 1;
        } else {
            c[k as usize] += 1;
        }
    }
    (c, w)
}

type Bellek = HashMap<([u8; 52], u8), u8>;

/// En çok kaç taş pere yerleşir (okeyler dahil).
fn en_cok(c: &mut [u8; 52], w: u8, m: &mut Bellek) -> u8 {
    let Some(k) = c.iter().position(|&x| x > 0) else {
        return 0;
    };
    if let Some(&v) = m.get(&(*c, w)) {
        return v;
    }
    let (r, n) = (k / 13, k % 13);
    c[k] -= 1;
    // Bu taş açıkta kalsın.
    let mut iyi = en_cok(c, w, m);
    // Grup: aynı sayı, farklı renkler (3-4 taş).
    let diger: Vec<usize> = (0..4)
        .filter(|&r2| r2 != r && c[r2 * 13 + n] > 0)
        .map(|r2| r2 * 13 + n)
        .collect();
    for maske in 0u8..(1 << diger.len()) {
        let secilen: Vec<usize> = (0..diger.len())
            .filter(|i| maske & (1 << i) != 0)
            .map(|i| diger[i])
            .collect();
        let s = secilen.len() as u8 + 1;
        for j in 0..=w {
            let boy = s + j;
            if !(3..=4).contains(&boy) {
                continue;
            }
            for &x in &secilen {
                c[x] -= 1;
            }
            iyi = iyi.max(boy + en_cok(c, w - j, m));
            for &x in &secilen {
                c[x] += 1;
            }
        }
    }
    // Seri: bu taş en küçük gerçek taş; öncesi okeyle doldurulabilir.
    for once in 0..=w.min(n as u8) {
        seri_uzat(c, w - once, r, n + 1, once + 1, m, &mut iyi);
    }
    // 1, 13'ün ardından da gelir (…12-13-1).
    if n == 0 {
        for bas in 1..=11 {
            seri_sonda(c, w, r, bas, 0, m, &mut iyi);
        }
    }
    c[k] += 1;
    m.insert((*c, w), iyi);
    iyi
}

/// Seriyi `p` konumundan (0 tabanlı sayı; 13 = sondaki 1) uzatır.
fn seri_uzat(c: &mut [u8; 52], w: u8, r: usize, p: usize, boy: u8, m: &mut Bellek, iyi: &mut u8) {
    if boy >= 3 {
        *iyi = (*iyi).max(boy + en_cok(c, w, m));
    }
    if p > 13 || boy >= 13 {
        return;
    }
    if p <= 12 && c[r * 13 + p] > 0 {
        c[r * 13 + p] -= 1;
        seri_uzat(c, w, r, p + 1, boy + 1, m, iyi);
        c[r * 13 + p] += 1;
    }
    if w > 0 {
        seri_uzat(c, w - 1, r, p + 1, boy + 1, m, iyi);
    }
}

/// `bas`..12 konumları doldurulup sona 1 (bu taş) konan seri.
fn seri_sonda(c: &mut [u8; 52], w: u8, r: usize, p: usize, boy: u8, m: &mut Bellek, iyi: &mut u8) {
    if p == 13 {
        if boy + 1 >= 3 {
            *iyi = (*iyi).max(boy + 1 + en_cok(c, w, m));
        }
        return;
    }
    if c[r * 13 + p] > 0 {
        c[r * 13 + p] -= 1;
        seri_sonda(c, w, r, p + 1, boy + 1, m, iyi);
        c[r * 13 + p] += 1;
    }
    if w > 0 {
        seri_sonda(c, w - 1, r, p + 1, boy + 1, m, iyi);
    }
}

pub fn yerlesen(el: &[u8], okey: u8) -> u8 {
    let (mut c, w) = sayac(el, okey);
    en_cok(&mut c, w, &mut HashMap::new())
}

/// 7 çift mi (okey her taşın eşi olur).
pub fn cift_mi(el: &[u8], okey: u8) -> bool {
    if el.len() != 14 {
        return false;
    }
    let (c, w) = sayac(el, okey);
    let tek: u8 = c.iter().map(|x| x % 2).sum();
    tek <= w
}

/// 14 taş bitmiş mi: "normal" | "cift".
pub fn bitmis(el: &[u8], okey: u8) -> Option<&'static str> {
    if el.len() != 14 {
        return None;
    }
    if yerlesen(el, okey) == 14 {
        Some("normal")
    } else if cift_mi(el, okey) {
        Some("cift")
    } else {
        None
    }
}

/// Elin bilgisayar için değeri: pere yerleşen taşlar, birbirine yakın taşlar ve okeyler.
fn deger(el: &[u8], okey: u8) -> i32 {
    let (c, w) = sayac(el, okey);
    let yer = yerlesen(el, okey) as i32;
    let mut yakin = 0;
    for a in 0..52 {
        if c[a] == 0 {
            continue;
        }
        let (r, n) = (a / 13, a % 13);
        for d in 1..=2 {
            if n + d < 13 && c[r * 13 + n + d] > 0 {
                yakin += 3 - d as i32;
            }
        }
        for r2 in r + 1..4 {
            if c[r2 * 13 + n] > 0 {
                yakin += 2;
            }
        }
        if c[a] >= 2 {
            yakin += 1;
        }
    }
    yer * 20 + yakin + w as i32 * 6
}

/// Atılacak en işe yaramaz taş (okey atılmaz).
fn atilacak(el: &[u8], okey: u8) -> u8 {
    let mut en = (i32::MIN, el[el.len() - 1]);
    for (i, &t) in el.iter().enumerate() {
        if tur(t) == okey && el.iter().any(|&x| tur(x) != okey) {
            continue;
        }
        if el[..i].contains(&t) {
            continue;
        }
        let kalan: Vec<u8> = el
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, &x)| x)
            .collect();
        // Eşitlikte büyük sayıyı at.
        let v = deger(&kalan, okey) * 16 + (tur(t) % 13) as i32;
        if v > en.0 {
            en = (v, t);
        }
    }
    en.1
}

/// 15 taşla biten atış: (atılacak taş, biçim). Okeyle bitirmek önce denenir (iki kat).
fn bitis_atisi(el: &[u8], okey: u8) -> Option<(u8, &'static str)> {
    let mut adaylar: Vec<u8> = el.to_vec();
    adaylar.sort_by_key(|&t| tur(t) != okey);
    adaylar.dedup();
    for t in adaylar {
        let mut kalan = el.to_vec();
        let i = kalan.iter().position(|&x| x == t)?;
        kalan.remove(i);
        if let Some(b) = bitmis(&kalan, okey) {
            return Some((t, b));
        }
    }
    None
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Asama {
    Bekliyor,
    Oyun,
    Bitti,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sonuc {
    pub kazanan: Option<usize>,
    /// "normal" | "cift" | "okey" | "cift_okey" | "deste_bitti"
    pub bicim: String,
    pub el: Vec<u8>,
    pub kazanc: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub giris: i64,
    pub otomatik_bot: bool,
    pub asama: Asama,
    pub eller: Vec<Vec<u8>>,
    /// yerler[i]: i'nin attığı taşlar (sağındaki alabilir).
    pub yerler: Vec<Vec<u8>>,
    pub deste: Vec<u8>,
    pub gosterge: u8,
    pub sira: usize,
    pub cekti: bool,
    pub ilk_tur: Vec<bool>,
    pub gosterdi: Vec<bool>,
    /// Sıranın ya da aradaki bekleyişin bittiği an.
    pub bitis: i64,
    pub dagitan: usize,
    pub el_no: u32,
    pub sonuc: Option<Sonuc>,
    pub olaylar: Vec<String>,
    /// Oturum boyunca koltuğun net altını.
    pub net: Vec<i64>,
    /// Bu elde giriş ödeyenler.
    pub odedi: Vec<bool>,
}

impl Masa {
    pub fn yeni(sahip: &str, ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        let giris = ayar["giris"].as_i64().unwrap_or(100);
        if !GIRISLER.contains(&giris) {
            return Err("Geçersiz masa girişi");
        }
        Ok(Masa {
            sahip: sahip.to_string(),
            koltuklar: vec![None; KOLTUK],
            giris,
            otomatik_bot: ayar["bot"].as_bool().unwrap_or(true),
            asama: Asama::Bekliyor,
            eller: vec![Vec::new(); KOLTUK],
            yerler: vec![Vec::new(); KOLTUK],
            deste: Vec::new(),
            gosterge: 0,
            sira: 0,
            cekti: false,
            ilk_tur: vec![false; KOLTUK],
            gosterdi: vec![false; KOLTUK],
            bitis: 0,
            dagitan: 3,
            el_no: 0,
            sonuc: None,
            olaylar: Vec::new(),
            net: vec![0; KOLTUK],
            odedi: vec![false; KOLTUK],
        })
    }

    pub fn okey(&self) -> u8 {
        okey_turu(self.gosterge)
    }

    fn ad(&self, i: usize) -> String {
        self.koltuklar[i]
            .as_ref()
            .map(|k| k.ad.clone())
            .unwrap_or_else(|| "Boş koltuk".into())
    }

    fn olay(&mut self, s: String) {
        self.olaylar.push(s);
        if self.olaylar.len() > 30 {
            self.olaylar.remove(0);
        }
    }

    fn bot_mu(&self, i: usize) -> bool {
        self.koltuklar[i].as_ref().is_none_or(|k| k.bot)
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

    fn bos_koltuklari_doldur(&mut self) {
        for i in 0..KOLTUK {
            if self.koltuklar[i].is_none() {
                self.koltuklar[i] = Some(Koltuk::bot(&self.bot_adi()));
            }
        }
    }

    /// Yeni el: girişler alınır, taşlar dağıtılır.
    fn el_baslat(&mut self, x: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        for i in 0..KOLTUK {
            let yetmez = self.koltuklar[i]
                .as_ref()
                .and_then(|k| k.kullanici.as_deref())
                .is_some_and(|k| bakiye(k) < self.giris);
            if yetmez {
                let ad = self.ad(i);
                self.koltuklar[i] = None;
                self.olay(format!("{ad} masadan kalktı (altını girişe yetmedi)"));
            }
        }
        if self.otomatik_bot {
            self.bos_koltuklari_doldur();
        }
        if self.koltuklar.iter().any(|k| k.is_none())
            || !self.koltuklar.iter().flatten().any(|k| !k.bot)
        {
            self.asama = Asama::Bekliyor;
            return odeme;
        }
        for i in 0..KOLTUK {
            self.odedi[i] = false;
            if let Some(k) = self.koltuklar[i].as_ref().and_then(|k| k.kullanici.clone()) {
                if self.giris > 0 {
                    odeme.push(Odeme::yeni(&k, -self.giris, "Okey el girişi"));
                    self.net[i] -= self.giris;
                }
                self.odedi[i] = true;
            }
        }
        let mut d: Vec<u8> = (0..106).collect();
        for i in (1..d.len()).rev() {
            d.swap(i, zar(i as u32 + 1) as usize);
        }
        let gi = d
            .iter()
            .rposition(|&t| tur(t) != SAHTE)
            .unwrap_or(d.len() - 1);
        self.gosterge = d.remove(gi);
        self.dagitan = (self.dagitan + 1) % KOLTUK;
        let ilk = (self.dagitan + 1) % KOLTUK;
        for i in 0..KOLTUK {
            let n = if i == ilk { 15 } else { 14 };
            let mut el: Vec<u8> = d.split_off(d.len() - n);
            el.sort_unstable();
            self.eller[i] = el;
            self.yerler[i].clear();
        }
        self.deste = d;
        self.sira = ilk;
        self.cekti = true;
        self.ilk_tur = vec![true; KOLTUK];
        self.gosterdi = vec![false; KOLTUK];
        self.el_no += 1;
        self.sonuc = None;
        self.asama = Asama::Oyun;
        self.bitis = x + if self.bot_mu(ilk) { BOT_MS } else { SURE_MS };
        let ad = self.ad(ilk);
        self.olay(format!("{}. el başladı; ilk sıra {ad}", self.el_no));
        odeme
    }

    fn sira_gec(&mut self, x: i64) {
        self.ilk_tur[self.sira] = false;
        self.sira = (self.sira + 1) % KOLTUK;
        self.cekti = false;
        self.bitis = x + if self.bot_mu(self.sira) {
            BOT_MS
        } else {
            SURE_MS
        };
    }

    fn sol(&self, i: usize) -> usize {
        (i + KOLTUK - 1) % KOLTUK
    }

    /// Ortadan çeker; deste bittiyse el berabere biter.
    fn desteden(&mut self, i: usize, x: i64) -> Option<Vec<Odeme>> {
        match self.deste.pop() {
            Some(t) => {
                self.eller[i].push(t);
                self.cekti = true;
                None
            }
            None => Some(self.deste_bitti(x)),
        }
    }

    /// Biten eli oynayan insanların istatistiği (`kazanan` yoksa el berabere).
    fn el_sonuclari(&self, kazanan: Option<usize>, kazanc: i64) -> Vec<Odeme> {
        let mut l = Vec::new();
        for i in 0..KOLTUK {
            let k = self.koltuklar[i]
                .as_ref()
                .and_then(|k| k.kullanici.as_ref());
            if let (Some(k), true) = (k, self.odedi[i]) {
                let (net, b) = match kazanan {
                    None => (0, Bitis::Berabere),
                    Some(x) if x == i => (kazanc - self.giris, Bitis::Kazandi),
                    Some(_) => (-self.giris, Bitis::Kaybetti),
                };
                l.push(Odeme::sonuc(k, "okey", net, b));
            }
        }
        l
    }

    fn deste_bitti(&mut self, x: i64) -> Vec<Odeme> {
        let mut odeme = self.el_sonuclari(None, 0);
        for i in 0..KOLTUK {
            if let Some(k) = self.koltuklar[i].as_ref().and_then(|k| k.kullanici.clone()) {
                if self.odedi[i] && self.giris > 0 {
                    odeme.push(Odeme::yeni(
                        &k,
                        self.giris,
                        "Okey girişi geri (deste bitti)",
                    ));
                    self.net[i] += self.giris;
                }
            }
        }
        self.sonuc = Some(Sonuc {
            kazanan: None,
            bicim: "deste_bitti".into(),
            el: vec![],
            kazanc: 0,
        });
        self.olay("Ortada taş kalmadı; el berabere, girişler geri verildi".into());
        self.asama = Asama::Bitti;
        self.bitis = x + ARA_MS;
        odeme
    }

    fn at(&mut self, i: usize, t: u8, x: i64) -> Result<(), &'static str> {
        let p = self.eller[i]
            .iter()
            .position(|&y| y == t)
            .ok_or("Bu taş elinde yok")?;
        self.eller[i].remove(p);
        self.yerler[i].push(t);
        self.sira_gec(x);
        Ok(())
    }

    fn kazan(&mut self, i: usize, t: u8, bicim: &str, x: i64) -> Vec<Odeme> {
        let okeyle = tur(t) == self.okey();
        if let Some(p) = self.eller[i].iter().position(|&y| y == t) {
            self.eller[i].remove(p);
        }
        self.yerler[i].push(t);
        let kat = if bicim == "cift" || okeyle { 2 } else { 1 };
        let kazanc = self.giris * KOLTUK as i64 * kat;
        let mut odeme = self.el_sonuclari(Some(i), kazanc);
        if let Some(k) = self.koltuklar[i].as_ref().and_then(|k| k.kullanici.clone()) {
            if kazanc > 0 {
                odeme.push(Odeme::yeni(&k, kazanc, "Okey eli kazancı"));
            }
        }
        self.net[i] += kazanc;
        let bicim = match (bicim, okeyle) {
            ("cift", true) => "cift_okey",
            ("cift", false) => "cift",
            (_, true) => "okey",
            _ => "normal",
        };
        let ad = self.ad(i);
        let ek = match bicim {
            "cift" => " (çiftten, iki kat)",
            "okey" => " (okey atarak, iki kat)",
            "cift_okey" => " (çiftten ve okey atarak, iki kat)",
            _ => "",
        };
        self.olay(format!("{ad} eli bitirdi{ek}"));
        self.sonuc = Some(Sonuc {
            kazanan: Some(i),
            bicim: bicim.into(),
            el: self.eller[i].clone(),
            kazanc,
        });
        self.asama = Asama::Bitti;
        self.bitis = x + ARA_MS;
        odeme
    }

    fn gostergesi_var(&self, i: usize) -> bool {
        self.ilk_tur[i]
            && !self.gosterdi[i]
            && self.eller[i].iter().any(|&t| tur(t) == tur(self.gosterge))
    }

    fn goster(&mut self, i: usize) -> Vec<Odeme> {
        self.gosterdi[i] = true;
        let ad = self.ad(i);
        self.olay(format!("{ad} göstergeyi gösterdi"));
        match self.koltuklar[i].as_ref().and_then(|k| k.kullanici.clone()) {
            Some(k) if self.giris > 0 => {
                self.net[i] += self.giris;
                vec![Odeme::yeni(&k, self.giris, "Okey gösterge ödülü")]
            }
            _ => vec![],
        }
    }

    /// Bilgisayarın (ya da süresi dolan insanın) hamlesi.
    fn otomatik(&mut self, x: i64, akilli_cek: bool) -> Vec<Odeme> {
        let i = self.sira;
        let okey = self.okey();
        let mut odeme = Vec::new();
        if akilli_cek && self.gostergesi_var(i) {
            odeme.extend(self.goster(i));
        }
        if !self.cekti {
            let sol = self.sol(i);
            let al = akilli_cek
                && self.yerler[sol].last().is_some_and(|&t| {
                    let mut el = self.eller[i].clone();
                    el.push(t);
                    if bitis_atisi(&el, okey).is_some() {
                        return true;
                    }
                    let simdi = deger(&self.eller[i], okey);
                    let d = atilacak(&el, okey);
                    if d == t {
                        return false;
                    }
                    let p = el.iter().position(|&y| y == d).unwrap_or(0);
                    el.remove(p);
                    deger(&el, okey) >= simdi + 18
                });
            if al {
                if let Some(t) = self.yerler[sol].pop() {
                    self.eller[i].push(t);
                    self.cekti = true;
                }
            } else if let Some(o) = self.desteden(i, x) {
                odeme.extend(o);
                return odeme;
            }
        }
        if let Some((t, b)) = bitis_atisi(&self.eller[i], okey) {
            if akilli_cek {
                odeme.extend(self.kazan(i, t, b, x));
                return odeme;
            }
        }
        let t = atilacak(&self.eller[i], okey);
        let _ = self.at(i, t, x);
        odeme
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
        (self.asama == Asama::Oyun).then_some(Bekleyen::Sira(self.sira))
    }

    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, &ben.id).is_some() {
            return Ok(vec![]);
        }
        if self.asama == Asama::Oyun {
            return Err("El sürüyor; el bitince oturabilirsin");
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
                .or_else(|| self.koltuklar.iter().position(uygun))
                .ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        self.net[i] = 0;
        self.olay(format!("{} masaya oturdu", ben.ad));
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, _t: i64) -> Vec<Odeme> {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return vec![];
        };
        let ad = self.ad(i);
        let mut odeme = Vec::new();
        if self.asama == Asama::Oyun {
            // El sürerken yerine bilgisayar oynar; bırakılan el kayıp sayılır.
            if self.odedi[i] {
                odeme.push(Odeme::sonuc(kim, "okey", -self.giris, Bitis::Kaybetti));
            }
            self.koltuklar[i] = Some(Koltuk::bot(&format!("{ad} (bilgisayar)")));
            self.olay(format!("{ad} kalktı; eli bilgisayar sürdürüyor"));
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

    fn dagit(&mut self) -> Vec<Odeme> {
        if self.asama != Asama::Oyun {
            return vec![];
        }
        (0..KOLTUK)
            .filter(|&i| self.odedi[i] && self.giris > 0)
            .filter_map(|i| self.koltuklar[i].as_ref()?.kullanici.as_deref())
            .map(|k| Odeme::yeni(k, self.giris, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        for _ in 0..64 {
            match self.asama {
                Asama::Bitti if t >= self.bitis => {
                    let x = self.bitis;
                    odeme.extend(self.el_baslat(x, bakiye));
                }
                Asama::Oyun if t >= self.bitis => {
                    let x = self.bitis;
                    let bot = self.bot_mu(self.sira);
                    odeme.extend(self.otomatik(x, bot));
                }
                _ => break,
            }
        }
        odeme
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return Err("Önce masaya otur");
        };
        let eylem = e["eylem"].as_str().unwrap_or("");
        let tas = e["tas"].as_u64().map(|x| x as u8);
        match eylem {
            "basla" | "bot_ekle" | "bot_cikar" => {
                if self.sahip != kim {
                    return Err("Bunu yalnız masayı açan yapabilir");
                }
                if self.asama == Asama::Oyun {
                    return Err("El sürüyor");
                }
                match eylem {
                    "bot_ekle" => {
                        let j = self
                            .koltuklar
                            .iter()
                            .position(|k| k.is_none())
                            .ok_or("Boş koltuk yok")?;
                        self.koltuklar[j] = Some(Koltuk::bot(&self.bot_adi()));
                    }
                    "bot_cikar" => {
                        let j = self
                            .koltuklar
                            .iter()
                            .rposition(|k| k.as_ref().is_some_and(|k| k.bot))
                            .ok_or("Masada bilgisayar yok")?;
                        self.koltuklar[j] = None;
                    }
                    _ => {
                        if bakiye < self.giris {
                            return Err("Altının girişe yetmiyor");
                        }
                        if !self.otomatik_bot && self.koltuklar.iter().any(|k| k.is_none()) {
                            return Err(
                                "Başlamak için 4 oyuncu gerekli (bilgisayar ekleyebilirsin)",
                            );
                        }
                        // El, hemen ardından işlenen zamanda (herkesin altını bilinerek) başlar.
                        self.asama = Asama::Bitti;
                        self.sonuc = None;
                        self.bitis = t;
                    }
                }
                Ok(vec![])
            }
            _ if self.asama != Asama::Oyun => Err("El başlamadı"),
            "goster" => {
                if !self.gostergesi_var(i) {
                    return Err("Gösterge yalnız ilk hamlende, eşi elindeyse gösterilir");
                }
                Ok(self.goster(i))
            }
            _ if self.sira != i => Err("Sıra sende değil"),
            "cek" => {
                if self.cekti {
                    return Err("Zaten taş çektin; şimdi bir taş at");
                }
                Ok(self.desteden(i, t).unwrap_or_default())
            }
            "al" => {
                if self.cekti {
                    return Err("Zaten taş çektin; şimdi bir taş at");
                }
                let sol = self.sol(i);
                let x = self.yerler[sol].pop().ok_or("Solunda alınacak taş yok")?;
                self.eller[i].push(x);
                self.cekti = true;
                Ok(vec![])
            }
            "at" => {
                if !self.cekti {
                    return Err("Önce ortadan ya da solundan taş çek");
                }
                self.at(i, tas.ok_or("Taş seçilmedi")?, t)?;
                Ok(vec![])
            }
            "bitir" => {
                if !self.cekti {
                    return Err("Önce taş çek");
                }
                let x = tas.ok_or("Atılacak taşı seç")?;
                let mut kalan = self.eller[i].clone();
                let p = kalan
                    .iter()
                    .position(|&y| y == x)
                    .ok_or("Bu taş elinde yok")?;
                kalan.remove(p);
                let b = bitmis(&kalan, self.okey())
                    .ok_or("Elin henüz bitmedi: 14 taşın hepsi per ya da 7 çift olmalı")?;
                Ok(self.kazan(i, x, b, t))
            }
            _ => Err("Bilinmeyen hamle"),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let oyuncular: Vec<Value> = (0..KOLTUK)
            .map(|i| {
                json!({
                    "koltuk": self.koltuklar[i].as_ref().map(|k| k.json(ben)),
                    "tas": self.eller[i].len(),
                    "yer": self.yerler[i].last(),
                    "yer_sayisi": self.yerler[i].len(),
                    "net": self.net[i],
                })
            })
            .collect();
        let sonuc = self.sonuc.as_ref().map(|s| {
            json!({ "kazanan": s.kazanan, "ad": s.kazanan.map(|i| self.ad(i)), "bicim": s.bicim, "el": s.el, "kazanc": s.kazanc })
        });
        let oyunda = self.asama == Asama::Oyun;
        json!({
            "asama": match self.asama { Asama::Bekliyor => "bekliyor", Asama::Oyun => "oyun", Asama::Bitti => "bitti" },
            "giris": self.giris,
            "el_no": self.el_no,
            "sira": self.sira,
            "cekti": self.cekti,
            "kalan": if oyunda || self.asama == Asama::Bitti { (self.bitis - t).max(0) } else { -1 },
            "ben": me,
            "elim": me.filter(|_| oyunda || self.asama == Asama::Bitti).map(|i| self.eller[i].clone()).unwrap_or_default(),
            "gosterge": if self.el_no > 0 { Some(self.gosterge) } else { None },
            "okey": if self.el_no > 0 { Some(self.okey()) } else { None },
            "deste": self.deste.len(),
            "oyuncular": oyuncular,
            "koltuklar": koltuk_json(&self.koltuklar, ben),
            "sonuc": sonuc,
            "olaylar": self.olaylar.iter().rev().take(6).collect::<Vec<_>>(),
            "gosterebilir": me.is_some_and(|i| oyunda && self.gostergesi_var(i)),
            "bot_var": self.koltuklar.iter().flatten().any(|k| k.bot),
            "bos_var": self.koltuklar.iter().any(|k| k.is_none()),
            "otomatik_bot": self.otomatik_bot,
        })
    }

    fn ozet(&self) -> Value {
        let (durum, oynaniyor) = match self.asama {
            Asama::Bekliyor => ("Başlaması bekleniyor".to_string(), false),
            Asama::Oyun => (format!("{}. el oynanıyor", self.el_no), true),
            Asama::Bitti => ("El bitti, sıradaki geliyor".to_string(), true),
        };
        let alt = if self.giris > 0 {
            format!("Giriş {} altın / el", self.giris)
        } else {
            "Altınsız (eğlencesine)".to_string()
        };
        json!({ "alt": alt, "durum": durum, "oynaniyor": oynaniyor })
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// (renk 0-3, sayı 1-13, kopya 0-1) → taş.
    fn t(r: u8, n: u8, c: u8) -> u8 {
        (r * 13 + n - 1) * 2 + c
    }

    fn kisi(id: &str) -> Kullanici {
        Kullanici {
            id: id.into(),
            ad: id.to_uppercase(),
            avatar: None,
        }
    }

    #[test]
    fn okey_ve_sayac() {
        assert_eq!(okey_turu(t(0, 5, 0)), tur(t(0, 6, 0)));
        assert_eq!(okey_turu(t(2, 13, 1)), tur(t(2, 1, 0)));
        let okey = tur(t(1, 7, 0));
        let (c, w) = sayac(&[t(1, 7, 0), t(1, 7, 1), 104, t(0, 1, 0)], okey);
        assert_eq!(w, 2);
        assert_eq!(c[okey as usize], 1);
        assert_eq!(c[0], 1);
    }

    #[test]
    fn bitis_denetimi() {
        let okey = tur(t(3, 13, 0)); // siyah 13 okey
                                     // Kırmızı 1-2-3-4, sarı 7-8-9, 5'ler grubu (3 renk), mavi 11-12-13-1.
        let el = vec![
            t(0, 1, 0),
            t(0, 2, 0),
            t(0, 3, 0),
            t(0, 4, 0),
            t(1, 7, 0),
            t(1, 8, 0),
            t(1, 9, 0),
            t(0, 5, 0),
            t(1, 5, 0),
            t(2, 5, 0),
            t(2, 11, 0),
            t(2, 12, 0),
            t(2, 13, 0),
            t(2, 1, 0),
        ];
        assert_eq!(bitmis(&el, okey), Some("normal"));
        // 13-1-2 seri olmaz.
        let mut yanlis = el.clone();
        yanlis.retain(|&x| x != t(2, 11, 0));
        yanlis.push(t(2, 2, 0));
        assert_eq!(bitmis(&yanlis, okey), None);
        // Okey eksik taşın yerine geçer.
        let mut okeyli = el.clone();
        okeyli.retain(|&x| x != t(1, 8, 0));
        okeyli.push(t(3, 13, 1));
        assert_eq!(bitmis(&okeyli, okey), Some("normal"));
        // Sahte okey okeyin değeridir (siyah 13): siyah 11-12 + sahte = seri.
        let mut sahteli = el.clone();
        sahteli.retain(|&x| ![t(1, 7, 0), t(1, 8, 0), t(1, 9, 0)].contains(&x));
        sahteli.extend([t(3, 11, 0), t(3, 12, 0), 105]);
        assert_eq!(bitmis(&sahteli, okey), Some("normal"));
        // 7 çift.
        let cift: Vec<u8> = (1..=7).flat_map(|n| [t(0, n, 0), t(0, n, 1)]).collect();
        assert_eq!(bitmis(&cift, okey), Some("normal"));
        let cift2: Vec<u8> = [1u8, 3, 5, 7, 9, 11]
            .iter()
            .flat_map(|&n| [t(1, n, 0), t(1, n, 1)])
            .chain([t(2, 4, 0), t(3, 13, 0)])
            .collect();
        assert_eq!(bitmis(&cift2, okey), Some("cift"));
        assert_eq!(yerlesen(&cift2, okey), 3);
    }

    #[test]
    fn bilgisayarla_el_biter() {
        let mut m = Masa::yeni("a", &json!({"giris": 100, "bot": true}), 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"basla"}), 1000, 0).unwrap();
        let o = m.zaman(0, &|_| 1000);
        assert_eq!(o, vec![Odeme::yeni("a", -100, "Okey el girişi")]);
        assert_eq!(m.asama, Asama::Oyun);
        assert_eq!(m.eller.iter().map(|e| e.len()).sum::<usize>(), 57);
        assert_eq!(m.deste.len(), 106 - 57 - 1);
        // İnsan oynamazsa süresi dolar, otomatik oynanır; el sonunda biter.
        let mut t = 0;
        let mut bitti = false;
        for _ in 0..2000 {
            t += SURE_MS;
            m.zaman(t, &|_| 1000);
            if m.sonuc.is_some() {
                bitti = true;
                break;
            }
        }
        assert!(bitti);
        let s = m.sonuc.clone().unwrap();
        if let Some(k) = s.kazanan {
            assert_eq!(s.el.len(), 14);
            assert!(bitmis(&s.el, m.okey()).is_some());
            assert_ne!(k, 0, "süresi dolan insan bitiremez");
        }
        // Taşlar kaybolmadı.
        let toplam: usize = m.eller.iter().map(|e| e.len()).sum::<usize>()
            + m.yerler.iter().map(|e| e.len()).sum::<usize>()
            + m.deste.len()
            + 1;
        assert_eq!(toplam, 106);
    }

    #[test]
    fn hamle_kurallari() {
        let mut m = Masa::yeni("a", &json!({"giris": 0}), 0).unwrap();
        m.otur(&kisi("a"), None, 0, 0).unwrap();
        m.otur(&kisi("b"), None, 0, 0).unwrap();
        m.hamle("a", &json!({"eylem":"basla"}), 0, 0).unwrap();
        m.zaman(0, &|_| 0);
        let ilk = m.sira;
        let kim = m.koltuklar[ilk].as_ref().unwrap();
        if let Some(k) = kim.kullanici.clone() {
            assert!(m.hamle(&k, &json!({"eylem":"cek"}), 0, 1).is_err());
            let tas = m.eller[ilk][0];
            m.hamle(&k, &json!({"eylem":"at","tas":tas}), 0, 1).unwrap();
            assert_eq!(m.yerler[ilk], vec![tas]);
            assert_eq!(m.sira, (ilk + 1) % 4);
        }
        // Oyun sürerken kalkanın yerine bilgisayar geçer.
        m.kalk("b", 2);
        assert!(m
            .koltuklar
            .iter()
            .flatten()
            .any(|k| k.ad == "B (bilgisayar)"));
    }
}
