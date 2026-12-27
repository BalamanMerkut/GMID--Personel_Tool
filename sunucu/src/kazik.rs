// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Dost Kazığı: 52'lik desteyle oynanan geleneksel oyun, 2-4 kişi. Kart toplamaktan kaçılır, puanı en az olan kazanır.
//!
//! - Ortaya 4 açık, herkese 4 kart; eller bitince 4'er daha, deste bitene kadar.
//! - Iskartalı türde ortadakiler tek yığındır: bırakılan kart üste konur, yalnız en üstteki görünür ve toplanabilir.
//! - Eşlide karşılıklı oturanlar takımdır: kazık yalnız rakip takıma atılır, iki eşin puanı toplanır.
//! - Sırası gelen bir kart oynar. Aynı sayıdan ortada ya da birinin yığınının tepesinde kart varsa hepsini toplar, kendi
//!   kartını üstüne ekler ve seçtiği rakibin önüne koyar: kazık. Eşi yoksa kart ortaya açık bırakılır.
//! - Yığının tepesindeki kazık, aynı sayının kalan kartı elinde olanca oradan alınıp başkasına atılabilir (kendi önündeki de).
//! - Puan: 3'lü 30, vale 20, as/kız/papaz 10, ötekiler sayısı kadar. Ortada kalan kartlar kimseye yazılmaz.
//! - Giriş oyunun başında bir kez alınır; eller bitince toplamı en az olan ortadakini alır (eşitlikte bölüşülür).

use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::okey::{BOT_ADLARI, GIRISLER};
use crate::salon::{karisik_deste, zar};
use crate::salon_oda::{koltugu, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const KOLTUK: usize = 4;
const EL_KART: usize = 4;
const SURE_MS: i64 = 30_000;
const BOT_MS: i64 = 2_200;
/// İki el arası (puan tablosu).
const ARA_MS: i64 = 12_000;
const EL_SAYILARI: [u32; 4] = [1, 3, 5, 7];

/// Kartın puanı (0 = As … 12 = Papaz).
pub fn puan(k: u8) -> i64 {
    match k % 13 {
        2 => 30,
        10 => 20,
        0 | 11 | 12 => 10,
        d => d as i64 + 1,
    }
}

fn toplam(l: &[u8]) -> i64 {
    l.iter().map(|&k| puan(k)).sum()
}

/// Yığının tepesinde aynı sayıdan kaç kart var (sayı uymuyorsa 0).
fn tepe(yigin: &[u8], sayi: u8) -> usize {
    yigin.iter().rev().take_while(|&&k| k % 13 == sayi).count()
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Asama {
    Bekliyor,
    Oyun,
    Ara,
    Bitti,
}

/// Son oynanan kart (ekranda uçar).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Son {
    pub no: u64,
    pub kim: usize,
    pub kart: u8,
    /// Kazık atılan koltuk; yoksa kart ortaya kondu.
    pub hedef: Option<usize>,
    /// Kazıkla giden bütün kartlar (oynanan dahil).
    pub kartlar: Vec<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OyunSonu {
    pub kazananlar: Vec<usize>,
    pub kazanc: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub giris: i64,
    pub otomatik_bot: bool,
    pub el_sayisi: u32,
    /// Ortadaki kartlar üst üste (ıskarta).
    #[serde(default)]
    pub iskarta: bool,
    #[serde(default)]
    pub esli: bool,
    pub asama: Asama,
    pub eller: Vec<Vec<u8>>,
    pub yiginlar: Vec<Vec<u8>>,
    pub yer: Vec<u8>,
    pub deste: Vec<u8>,
    pub sira: usize,
    pub dagitan: usize,
    pub bitis: i64,
    pub el_no: u32,
    pub puanlar: Vec<Vec<i64>>,
    pub son: Option<Son>,
    pub hamle_no: u64,
    pub oyun_sonu: Option<OyunSonu>,
    pub olaylar: Vec<String>,
    /// Bu oyunun girişini ödeyenler.
    pub odedi: Vec<bool>,
}

impl Masa {
    pub fn yeni(sahip: &str, ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        let giris = ayar["giris"].as_i64().unwrap_or(100);
        if !GIRISLER.contains(&giris) {
            return Err("Geçersiz masa girişi");
        }
        let el_sayisi = ayar["el"].as_u64().unwrap_or(3) as u32;
        if !EL_SAYILARI.contains(&el_sayisi) {
            return Err("Geçersiz el sayısı");
        }
        Ok(Masa {
            sahip: sahip.to_string(),
            koltuklar: vec![None; KOLTUK],
            giris,
            otomatik_bot: ayar["bot"].as_bool().unwrap_or(true),
            el_sayisi,
            iskarta: ayar["iskarta"].as_bool().unwrap_or(false),
            esli: ayar["esli"].as_bool().unwrap_or(false),
            asama: Asama::Bekliyor,
            eller: vec![Vec::new(); KOLTUK],
            yiginlar: vec![Vec::new(); KOLTUK],
            yer: Vec::new(),
            deste: Vec::new(),
            sira: 0,
            dagitan: KOLTUK - 1,
            bitis: 0,
            el_no: 0,
            puanlar: Vec::new(),
            son: None,
            hamle_no: 0,
            oyun_sonu: None,
            olaylar: Vec::new(),
            odedi: vec![false; KOLTUK],
        })
    }

    fn suruyor(&self) -> bool {
        matches!(self.asama, Asama::Oyun | Asama::Ara)
    }
    fn ad(&self, i: usize) -> String {
        self.koltuklar[i]
            .as_ref()
            .map_or_else(|| "Boş koltuk".into(), |k| k.ad.clone())
    }
    fn olay(&mut self, s: String) {
        self.olaylar.push(s);
        if self.olaylar.len() > 30 {
            self.olaylar.remove(0);
        }
    }
    fn insan(&self, i: usize) -> Option<String> {
        self.koltuklar[i].as_ref()?.kullanici.clone()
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
    /// Oynayan koltuklar (boşlar atlanır).
    fn oynayan(&self) -> Vec<usize> {
        (0..KOLTUK)
            .filter(|&i| self.koltuklar[i].is_some())
            .collect()
    }
    fn sonraki(&self, i: usize) -> usize {
        (1..=KOLTUK)
            .map(|n| (i + n) % KOLTUK)
            .find(|&j| self.koltuklar[j].is_some())
            .unwrap_or(i)
    }
    fn genel(&self, i: usize) -> i64 {
        self.puanlar.iter().map(|p| p[i]).sum()
    }
    /// Eşlide karşı koltuk.
    fn es(&self, i: usize) -> Option<usize> {
        self.esli.then_some((i + 2) % KOLTUK)
    }
    /// Yarışılan puan: eşlide iki eşin toplamı.
    fn skor(&self, i: usize) -> i64 {
        self.genel(i) + self.es(i).map_or(0, |e| self.genel(e))
    }
    fn en_az_kisi(&self) -> usize {
        if self.esli {
            KOLTUK
        } else {
            2
        }
    }
    /// Bu sayıyla ortadan alınacak kart sayısı.
    fn ortadan(&self, sayi: u8) -> usize {
        if self.iskarta {
            tepe(&self.yer, sayi)
        } else {
            self.yer.iter().filter(|&&k| k % 13 == sayi).count()
        }
    }
    fn sira_ver(&mut self, i: usize, x: i64) {
        self.sira = i;
        let bot = self.koltuklar[i].as_ref().is_none_or(|k| k.bot);
        self.bitis = x + if bot { BOT_MS } else { SURE_MS };
    }

    fn oyun_baslat(&mut self, x: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        for i in 0..KOLTUK {
            if self.insan(i).is_some_and(|k| bakiye(&k) < self.giris) {
                let ad = self.ad(i);
                self.koltuklar[i] = None;
                self.olay(format!("{ad} masadan kalktı (altını girişe yetmedi)"));
            }
            if self.koltuklar[i].is_none() && self.otomatik_bot {
                self.koltuklar[i] = Some(Koltuk::bot(&self.bot_adi()));
            }
        }
        let insan = self.koltuklar.iter().flatten().any(|k| !k.bot);
        if self.oynayan().len() < self.en_az_kisi() || !insan {
            self.asama = Asama::Bekliyor;
            return vec![];
        }
        let mut odeme = Vec::new();
        for i in 0..KOLTUK {
            self.odedi[i] = false;
            if let Some(k) = self.insan(i) {
                if self.giris > 0 {
                    odeme.push(Odeme::yeni(&k, -self.giris, "Dost Kazığı girişi"));
                }
                self.odedi[i] = true;
            }
        }
        self.puanlar.clear();
        self.el_no = 0;
        self.oyun_sonu = None;
        self.el_baslat(x);
        odeme
    }

    fn el_baslat(&mut self, x: i64) {
        self.deste = karisik_deste();
        self.yer = self.deste.split_off(self.deste.len() - 4);
        self.yiginlar = vec![Vec::new(); KOLTUK];
        self.eller = vec![Vec::new(); KOLTUK];
        self.son = None;
        self.dagitan = self.sonraki(self.dagitan);
        self.el_no += 1;
        self.asama = Asama::Oyun;
        self.dagitma();
        let ilk = self.sonraki(self.dagitan);
        self.sira_ver(ilk, x);
        let ad = self.ad(ilk);
        self.olay(format!("{}. el başladı; ilk sıra {ad}", self.el_no));
    }

    /// Eller bitince herkese dörder kart daha; deste yetmiyorsa el biter.
    fn dagitma(&mut self) -> bool {
        let l = self.oynayan();
        if self.deste.len() < l.len() * EL_KART {
            return false;
        }
        for i in l {
            let mut el = self.deste.split_off(self.deste.len() - EL_KART);
            el.sort_unstable_by_key(|k| (k % 13, *k));
            self.eller[i] = el;
        }
        true
    }

    /// Bu kart oynanınca toplanacaklar var mı.
    fn eslesir(&self, kart: u8) -> bool {
        let s = kart % 13;
        self.ortadan(s) > 0 || self.yiginlar.iter().any(|y| tepe(y, s) > 0)
    }

    fn oyna(&mut self, i: usize, kart: u8, hedef: Option<usize>, x: i64) -> Sonucu {
        let yeri = self.eller[i]
            .iter()
            .position(|&k| k == kart)
            .ok_or("Bu kart elinde değil")?;
        let s = kart % 13;
        let mut son = Son {
            no: self.hamle_no + 1,
            kim: i,
            kart,
            hedef: None,
            kartlar: vec![kart],
        };
        if self.eslesir(kart) {
            let h = hedef.ok_or("Kazığı kime atacağını seç")?;
            if h == i || h >= KOLTUK || self.koltuklar[h].is_none() {
                return Err("Kazık bir rakibe atılır");
            }
            if self.es(i) == Some(h) {
                return Err("Eşine kazık atılmaz");
            }
            let mut l: Vec<u8> = Vec::new();
            if self.iskarta {
                l = self.yer.split_off(self.yer.len() - self.ortadan(s));
            } else {
                self.yer.retain(|&k| {
                    let al = k % 13 == s;
                    if al {
                        l.push(k);
                    }
                    !al
                });
            }
            for y in &mut self.yiginlar {
                let n = tepe(y, s);
                l.extend(y.split_off(y.len() - n));
            }
            l.push(kart);
            let (ben, o, p) = (self.ad(i), self.ad(h), toplam(&l));
            self.olay(format!("{ben}, {o} oyuncusuna {p} puanlık kazık attı"));
            self.yiginlar[h].extend(&l);
            son.hedef = Some(h);
            son.kartlar = l;
        } else {
            self.yer.push(kart);
        }
        self.eller[i].remove(yeri);
        self.hamle_no += 1;
        self.son = Some(son);
        if self.eller.iter().all(Vec::is_empty) && !self.dagitma() {
            return Ok(self.el_bitti(x));
        }
        let j = self.sonraki(i);
        self.sira_ver(j, x);
        Ok(vec![])
    }

    fn el_bitti(&mut self, x: i64) -> Vec<Odeme> {
        self.puanlar
            .push(self.yiginlar.iter().map(|y| toplam(y)).collect());
        if self.el_no < self.el_sayisi {
            self.asama = Asama::Ara;
            self.bitis = x + ARA_MS;
            return vec![];
        }
        self.asama = Asama::Bitti;
        self.bitis = 0;
        let l = self.oynayan();
        let en_az = l.iter().map(|&i| self.skor(i)).min().unwrap_or(0);
        let kazananlar: Vec<usize> = l
            .iter()
            .copied()
            .filter(|&i| self.skor(i) == en_az)
            .collect();
        let kazanc = self.giris * l.len() as i64 / kazananlar.len().max(1) as i64;
        let mut odeme = Vec::new();
        for &i in &l {
            let (Some(k), true) = (self.insan(i), self.odedi[i]) else {
                continue;
            };
            let (net, b) = if kazananlar.len() == l.len() {
                (0, Bitis::Berabere)
            } else if kazananlar.contains(&i) {
                (kazanc - self.giris, Bitis::Kazandi)
            } else {
                (-self.giris, Bitis::Kaybetti)
            };
            odeme.push(Odeme::sonuc(&k, "kazik", net, b));
            if kazananlar.contains(&i) && kazanc > 0 {
                odeme.push(Odeme::yeni(&k, kazanc, "Dost Kazığı kazancı"));
            }
        }
        let adlar: Vec<String> = kazananlar.iter().map(|&i| self.ad(i)).collect();
        self.olay(format!(
            "Oyunu {} kazandı ({en_az} puan)",
            adlar.join(" ve ")
        ));
        self.oyun_sonu = Some(OyunSonu { kazananlar, kazanc });
        self.odedi = vec![false; KOLTUK];
        odeme
    }

    /// Bilgisayarın hamlesi: önündeki pahalı kazığı başkasına geçirir; eşi hâlâ dışarıda olan pahalı kartı ne ortaya
    /// bırakır ne kazık atar (geri dönebilir). Ağırlıklar rastgele oynayanlara karşı ölçülerek seçildi.
    fn sec(&self, i: usize) -> (u8, Option<usize>) {
        let durum = |j: usize| self.genel(j) + toplam(&self.yiginlar[j]);
        let es = self.es(i);
        let rakip: Vec<usize> = self
            .oynayan()
            .into_iter()
            .filter(|&j| j != i && es != Some(j))
            .collect();
        // Iskartada baştan altta kalan üç kartı kimse görmedi; hesaba katılmaz.
        let yer = if self.iskarta {
            &self.yer[3.min(self.yer.len())..]
        } else {
            &self.yer[..]
        };
        let en_iyi = rakip.iter().map(|&j| durum(j)).min().unwrap_or(0);
        let mut secim = (i64::MIN, self.eller[i][0], None);
        for &kart in &self.eller[i] {
            let s = kart % 13;
            let say = |l: &[u8]| l.iter().filter(|&&k| k % 13 == s).count() as i64;
            let p = puan(kart);
            let elimde = say(&self.eller[i]);
            // Aynı sayıdan başkalarının elinde ya da destede kalan: atılan geri dönebilir.
            let disarida =
                4 - elimde - say(yer) - self.yiginlar.iter().map(|y| say(y)).sum::<i64>();
            if !self.eslesir(kart) {
                // Eşi elimdeyse sonraki sıramda kendim toplayıp atabilirim.
                let d = -p * disarida * 4 + p * (elimde - 1) * 3 - 200;
                if d * 4 > secim.0 {
                    secim = (d * 4, kart, None);
                }
                continue;
            }
            let tepeler: Vec<i64> = self
                .yiginlar
                .iter()
                .map(|y| tepe(y, s) as i64 * p)
                .collect();
            let gelen = p * (1 + self.ortadan(s) as i64) + tepeler.iter().sum::<i64>();
            for &h in &rakip {
                let net = gelen - tepeler[h];
                let bizim = tepeler[i] + es.map_or(0, |e| tepeler[e]);
                let mut deger = bizim * 10 + net * 5 - gelen * disarida * 8;
                // Başkasının önünü boşaltmak ona yarar.
                deger -= (tepeler.iter().sum::<i64>() - bizim - tepeler[h]) * 4;
                // Eşit değerdeyse kazık en öndekine gider.
                deger = deger * 4 + if durum(h) == en_iyi { 2 } else { 0 } + zar(2) as i64;
                if deger > secim.0 {
                    secim = (deger, kart, Some(h));
                }
            }
        }
        (secim.1, secim.2)
    }

    fn ayar_hamlesi(&mut self, eylem: &str, bakiye: i64, t: i64) -> Sonucu {
        if self.suruyor() {
            return Err("Oyun sürüyor");
        }
        match eylem {
            "bot_ekle" => {
                let j = self
                    .koltuklar
                    .iter()
                    .position(Option::is_none)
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
                // Çıkarılan bilgisayar başlarken geri oturmasın.
                self.otomatik_bot = false;
            }
            _ => {
                if bakiye < self.giris {
                    return Err("Altının girişe yetmiyor");
                }
                let kisi = self.oynayan().len();
                if !self.otomatik_bot && kisi < self.en_az_kisi() {
                    if self.esli {
                        return Err("Eşli oyun 4 kişiyle başlar (bilgisayar ekleyebilirsin)");
                    }
                    return Err("Başlamak için en az 2 oyuncu gerekli (bilgisayar ekleyebilirsin)");
                }
                self.asama = Asama::Bitti;
                self.bitis = t.max(1);
            }
        }
        Ok(vec![])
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
        if let Some(i) = koltugu(&self.koltuklar, &ben.id) {
            // Oturan, oyun başlamadan boş ya da bilgisayarın yerine geçebilir (eşini seçer).
            if let Some(j) = yer.filter(|&j| j < KOLTUK && j != i && !self.suruyor()) {
                if self.koltuklar[j].as_ref().is_some_and(|k| !k.bot) {
                    return Err("Bu koltuk dolu");
                }
                self.koltuklar.swap(i, j);
                // Önceki oyunun puanları koltuğa bağlı: yer değişince silinir.
                self.puanlar.clear();
                self.oyun_sonu = None;
                self.el_no = 0;
                self.asama = Asama::Bekliyor;
                self.bitis = 0;
            }
            return Ok(vec![]);
        }
        if self.suruyor() {
            return Err("Oyun sürüyor; bitince oturabilirsin");
        }
        if bakiye < self.giris {
            return Err("Altının bu masanın girişine yetmiyor");
        }
        let uygun = |k: &Option<Koltuk>| k.as_ref().is_none_or(|k| k.bot);
        let i = match yer {
            Some(i) if i < KOLTUK && uygun(&self.koltuklar[i]) => i,
            Some(_) => return Err("Bu koltuk dolu"),
            None => {
                let l = &self.koltuklar;
                l.iter()
                    .position(Option::is_none)
                    .or_else(|| l.iter().position(uygun))
                    .ok_or("Masa dolu")?
            }
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        self.olay(format!("{} masaya oturdu", ben.ad));
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, _t: i64) -> Vec<Odeme> {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return vec![];
        };
        let ad = self.ad(i);
        let mut odeme = Vec::new();
        if self.suruyor() {
            if self.odedi[i] {
                odeme.push(Odeme::sonuc(kim, "kazik", -self.giris, Bitis::Kaybetti));
            }
            self.koltuklar[i] = Some(Koltuk::bot(&format!("{ad} (bilgisayar)")));
            self.olay(format!("{ad} kalktı; yerine bilgisayar oynuyor"));
        } else {
            self.koltuklar[i] = None;
            self.olay(format!("{ad} masadan kalktı"));
        }
        if self.sahip == kim {
            let mut l = self.koltuklar.iter().flatten();
            if let Some(k) = l.find_map(|k| k.kullanici.clone()) {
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
        if !self.suruyor() || self.giris == 0 {
            return vec![];
        }
        (0..KOLTUK)
            .filter(|&i| self.odedi[i])
            .filter_map(|i| self.insan(i))
            .map(|k| Odeme::yeni(&k, self.giris, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        for _ in 0..64 {
            let x = self.bitis;
            match self.asama {
                // `basla` hamlesi: yeni oyun kendiliğinden başlamaz (giriş alınır).
                Asama::Bitti if x > 0 && t >= x => {
                    self.bitis = 0;
                    odeme.extend(self.oyun_baslat(x, bakiye));
                }
                Asama::Ara if t >= x => self.el_baslat(x),
                Asama::Oyun if t >= x => {
                    // Süresi dolanın yerine de bilgisayar gibi oynanır.
                    let (kart, hedef) = self.sec(self.sira);
                    odeme.extend(self.oyna(self.sira, kart, hedef, x).unwrap_or_default());
                }
                _ => break,
            }
        }
        odeme
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        let i = koltugu(&self.koltuklar, kim).ok_or("Önce masaya otur")?;
        let eylem = e["eylem"].as_str().unwrap_or("");
        if matches!(eylem, "basla" | "bot_ekle" | "bot_cikar") {
            if self.sahip != kim {
                return Err("Bunu yalnız masayı açan yapabilir");
            }
            return self.ayar_hamlesi(eylem, bakiye, t);
        }
        if self.asama != Asama::Oyun {
            return Err("El başlamadı");
        }
        if self.sira != i {
            return Err("Sıra sende değil");
        }
        match eylem {
            "oyna" => {
                let kart = e["kart"]
                    .as_u64()
                    .and_then(|x| u8::try_from(x).ok())
                    .ok_or("Kart seçilmedi")?;
                self.oyna(i, kart, e["hedef"].as_u64().map(|x| x as usize), t)
            }
            _ => Err("Bilinmeyen hamle"),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let oyuncular: Vec<Value> = (0..KOLTUK)
            .map(|i| {
                let y = &self.yiginlar[i];
                json!({
                    "koltuk": self.koltuklar[i].as_ref().map(|k| k.json(ben)),
                    "kart": self.eller[i].len(),
                    // Yığının tepesindeki aynı sayılılar: alınıp başkasına atılabilen kazık.
                    "tepe": y.last().map(|k| &y[y.len() - tepe(y, k % 13)..]).unwrap_or(&[]),
                    "yigin": y.len(),
                    "puan": toplam(y),
                    "toplam": self.genel(i),
                })
            })
            .collect();
        // Iskartada alttakiler kimseye gönderilmez.
        let gorunen = match self.yer.last() {
            Some(k) if self.iskarta => self.ortadan(k % 13),
            _ => self.yer.len(),
        };
        let elim = me.map(|i| self.eller[i].clone()).unwrap_or_default();
        json!({
            "asama": self.asama,
            "giris": self.giris,
            "el_sayisi": self.el_sayisi,
            "iskarta": self.iskarta,
            "esli": self.esli,
            "el_no": self.el_no,
            "sira": self.sira,
            "kalan": if self.suruyor() { (self.bitis - t).max(0) } else { -1 },
            "sure": SURE_MS,
            "ben": me,
            "eslesen": elim.iter().filter(|&&k| self.eslesir(k)).collect::<Vec<_>>(),
            "elim": elim,
            "yer": &self.yer[self.yer.len() - gorunen..],
            "yer_sayi": self.yer.len(),
            "deste": self.deste.len(),
            "son": self.son,
            "oyuncular": oyuncular,
            "puanlar": self.puanlar,
            "oyun_sonu": self.oyun_sonu,
            "olaylar": self.olaylar.iter().rev().take(6).collect::<Vec<_>>(),
            "bot_var": self.koltuklar.iter().flatten().any(|k| k.bot),
            "bos_var": self.koltuklar.iter().any(Option::is_none),
            "baslar": self.otomatik_bot || self.oynayan().len() >= self.en_az_kisi(),
        })
    }

    fn ozet(&self) -> Value {
        let durum = match self.asama {
            Asama::Bekliyor => "Başlaması bekleniyor".to_string(),
            Asama::Oyun | Asama::Ara => format!("{}/{}. el oynanıyor", self.el_no, self.el_sayisi),
            Asama::Bitti => "Oyun bitti, yenisi bekleniyor".to_string(),
        };
        let giris = if self.giris > 0 {
            format!("giriş {}", self.giris)
        } else {
            "altınsız".to_string()
        };
        let tur = [(self.esli, "eşli · "), (self.iskarta, "ıskartalı · ")];
        let tur: String = tur.iter().filter(|x| x.0).map(|x| x.1).collect();
        json!({ "alt": format!("{tur}{} el · {giris}", self.el_sayisi), "durum": durum, "oynaniyor": self.suruyor() })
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
    /// (takım, sayı 1-13) → kart.
    fn k(t: u8, n: u8) -> u8 {
        t * 13 + n - 1
    }
    fn masa(ayar: Value, n: usize) -> Masa {
        let mut m = Masa::yeni("a", &ayar, 0).unwrap();
        for x in &["a", "b", "c", "d"][..n] {
            m.otur(&kisi(x), None, 10_000, 0).unwrap();
        }
        m.hamle("a", &json!({"eylem":"basla"}), 10_000, 0).unwrap();
        m.zaman(1, &|_| 10_000);
        assert_eq!(m.asama, Asama::Oyun);
        m
    }
    fn oyna(m: &mut Masa, kim: &str, kart: u8, hedef: Option<usize>) -> Sonucu {
        m.hamle(
            kim,
            &json!({"eylem":"oyna","kart":kart,"hedef":hedef}),
            0,
            10,
        )
    }

    #[test]
    fn kart_puanlari() {
        assert_eq!(
            [
                k(0, 1),
                k(0, 2),
                k(1, 3),
                k(2, 10),
                k(3, 11),
                k(0, 12),
                k(0, 13)
            ]
            .map(puan),
            [10, 2, 30, 10, 20, 10, 10]
        );
        // Destede toplam: 4 × (10+2+30+4+5+6+7+8+9+10+20+10+10).
        assert_eq!(toplam(&(0..52).collect::<Vec<_>>()), 4 * 131);
    }

    #[test]
    fn kazik_dolasir() {
        let mut m = masa(json!({"giris":0,"el":1,"bot":false}), 3);
        m.sira = 0;
        m.yer = vec![k(0, 3), k(1, 9), k(2, 5)];
        m.eller = vec![
            vec![k(1, 3), k(0, 6)],
            vec![k(2, 3), k(0, 7)],
            vec![k(3, 9), k(3, 3)],
            vec![],
        ];
        // Eşi olan kart hedefsiz ya da kendine oynanamaz.
        assert!(oyna(&mut m, "a", k(1, 3), None).is_err());
        assert!(oyna(&mut m, "a", k(1, 3), Some(0)).is_err());
        assert!(oyna(&mut m, "a", k(1, 3), Some(3)).is_err());
        assert!(oyna(&mut m, "b", k(2, 3), Some(0)).is_err());
        assert_eq!(m.gorunum(Some("a"), 1)["eslesen"], json!([k(1, 3)]));
        oyna(&mut m, "a", k(1, 3), Some(1)).unwrap();
        assert_eq!(m.yiginlar[1], [k(0, 3), k(1, 3)]);
        // b önündeki kazığı alıp üstüne ekleyerek a'ya atar.
        oyna(&mut m, "b", k(2, 3), Some(0)).unwrap();
        assert_eq!((m.yiginlar[1].len(), toplam(&m.yiginlar[0])), (0, 90));
        // c ortadaki 9'la kazık atınca a'nın 3'lüleri altta kalır, artık alınamaz.
        oyna(&mut m, "c", k(3, 9), Some(0)).unwrap();
        assert_eq!(toplam(&m.yiginlar[0]), 108);
        assert_eq!(m.sira, 0);
        assert!(!m.eslesir(k(3, 3)));
        // Eşi olmayan kart ortaya konur.
        oyna(&mut m, "a", k(0, 6), None).unwrap();
        assert_eq!(m.yer, [k(2, 5), k(0, 6)]);
    }

    #[test]
    fn iskarta_ust_uste() {
        let mut m = masa(json!({"giris":0,"el":1,"bot":false,"iskarta":true}), 2);
        m.sira = 0;
        m.yer = vec![k(0, 5), k(0, 9), k(1, 9)];
        m.eller = vec![
            vec![k(1, 5), k(2, 9)],
            vec![k(3, 4), k(2, 5)],
            vec![],
            vec![],
        ];
        // Yalnız en üstteki aynı sayılılar görünür ve toplanır; alttaki 5 kimsede eşleşmez.
        let g = m.gorunum(Some("a"), 1);
        assert_eq!(
            (&g["yer"], &g["yer_sayi"], &g["eslesen"]),
            (&json!([k(0, 9), k(1, 9)]), &json!(3), &json!([k(2, 9)]))
        );
        oyna(&mut m, "a", k(2, 9), Some(1)).unwrap();
        assert_eq!(m.yiginlar[1], [k(0, 9), k(1, 9), k(2, 9)]);
        // Üsttekiler gidince alttaki kart açığa çıkar, üstüne bırakılınca yine kapanır.
        assert!(m.eslesir(k(1, 5)));
        oyna(&mut m, "b", k(3, 4), None).unwrap();
        assert!(!m.eslesir(k(1, 5)));
        assert_eq!(m.gorunum(None, 1)["yer"], json!([k(3, 4)]));
        assert_eq!(m.ozet()["alt"], "ıskartalı · 1 el · altınsız");
    }

    #[test]
    fn esli_takim_kazanir() {
        let mut m = masa(json!({"giris":100,"el":1,"bot":false,"esli":true}), 4);
        m.sira = 0;
        m.yer = vec![k(0, 3)];
        m.eller = vec![vec![k(1, 3)], vec![], vec![], vec![]];
        m.deste.clear();
        assert_eq!(
            oyna(&mut m, "a", k(1, 3), Some(2)),
            Err("Eşine kazık atılmaz")
        );
        // c en az puanlı değil ama eşiyle toplamı daha az: takım birlikte kazanır.
        m.yiginlar = vec![vec![], vec![], vec![k(0, 11)], vec![]];
        let o = oyna(&mut m, "a", k(1, 3), Some(1)).unwrap();
        assert_eq!(m.puanlar, [[0, 60, 20, 0]]);
        let son = m.oyun_sonu.as_ref().unwrap();
        assert_eq!((&son.kazananlar, son.kazanc), (&vec![0, 2], 200));
        for x in ["a", "c"] {
            assert!(o.contains(&Odeme::yeni(x, 200, "Dost Kazığı kazancı")));
        }
        assert!(o.contains(&Odeme::sonuc("d", "kazik", -100, Bitis::Kaybetti)));
    }

    #[test]
    fn esli_dort_kisiyle_baslar_yer_degisir() {
        let ayar = json!({"giris":0,"el":1,"bot":false,"esli":true});
        let mut m = Masa::yeni("a", &ayar, 0).unwrap();
        m.otur(&kisi("a"), None, 0, 0).unwrap();
        m.otur(&kisi("b"), None, 0, 0).unwrap();
        let basla = json!({"eylem":"basla"});
        assert!(m.hamle("a", &basla, 0, 0).is_err());
        // b, a'nın karşısına geçip eşi olur; dolu yere geçilemez.
        assert!(m.otur(&kisi("b"), Some(0), 0, 0).is_err());
        m.otur(&kisi("b"), Some(2), 0, 0).unwrap();
        assert_eq!(koltugu(&m.koltuklar, "b"), Some(2));
        assert!(m.koltuklar[1].is_none());
        for _ in 0..2 {
            m.hamle("a", &json!({"eylem":"bot_ekle"}), 0, 0).unwrap();
        }
        // Bilgisayarla yer değiştirilir; oyun sürerken değiştirilemez.
        m.otur(&kisi("b"), Some(3), 0, 0).unwrap();
        assert!(m.koltuklar[2].as_ref().unwrap().bot);
        m.hamle("a", &basla, 0, 0).unwrap();
        m.zaman(1, &|_| 0);
        assert_eq!(m.asama, Asama::Oyun);
        m.otur(&kisi("b"), Some(1), 0, 0).unwrap();
        assert_eq!(koltugu(&m.koltuklar, "b"), Some(3));
    }

    /// Sunucu güncellenirken açık kalan eski masa, yeni alanlar olmadan da açılır.
    #[test]
    fn eski_kayit_acilir() {
        let m = Masa::yeni("a", &json!({}), 0).unwrap();
        let mut v = serde_json::to_value(&m).unwrap();
        let o = v.as_object_mut().unwrap();
        assert!(o.remove("iskarta").is_some() && o.remove("esli").is_some());
        let m: Masa = serde_json::from_value(v).unwrap();
        assert!(!m.iskarta && !m.esli);
    }

    #[test]
    fn bilgisayarla_oyun_biter() {
        for (n, tur) in (1..=4).flat_map(|n| (0..4).map(move |t| (n, t))) {
            let (iskarta, esli) = (tur & 1 > 0, tur & 2 > 0);
            let bot = n == 1 || esli;
            let mut m = masa(
                json!({"giris":100,"el":3,"bot":bot,"iskarta":iskarta,"esli":esli}),
                n,
            );
            let kisi_sayisi = m.oynayan().len() as i64;
            let mut odeme = Vec::new();
            let mut t = 1;
            while m.asama != Asama::Bitti {
                t = m.bitis;
                odeme.extend(m.zaman(t, &|_| 10_000));
                let kart: usize = m.deste.len()
                    + m.yer.len()
                    + m.eller
                        .iter()
                        .chain(&m.yiginlar)
                        .map(Vec::len)
                        .sum::<usize>();
                assert_eq!(kart, 52);
                assert!(t < 10_000_000);
            }
            assert_eq!(m.puanlar.len(), 3);
            let kazanan = m.oyun_sonu.as_ref().unwrap();
            assert_eq!(
                kazanan.kazanc,
                100 * kisi_sayisi / kazanan.kazananlar.len() as i64
            );
            let sonuc = odeme.iter().filter(|o| o.sonuc.is_some()).count();
            assert_eq!(sonuc, n);
            // Kendiliğinden yeni oyun başlamaz.
            m.zaman(t + 900_000, &|_| 10_000);
            assert_eq!(m.asama, Asama::Bitti);
        }
    }

    #[test]
    fn kalkanin_yerine_bilgisayar() {
        let mut m = masa(json!({"giris":100,"el":1,"bot":false}), 2);
        let o = m.kalk("a", 5);
        assert_eq!(o, vec![Odeme::sonuc("a", "kazik", -100, Bitis::Kaybetti)]);
        assert_eq!(
            (m.sahip.as_str(), m.koltuklar[0].as_ref().unwrap().bot),
            ("b", true)
        );
        assert_eq!(m.dagit(), vec![Odeme::yeni("b", 100, IADE)]);
    }

    /// Bilgisayar, rastgele oynayan üç kişinin arasında ortalamada belirgin az puan toplar.
    #[test]
    fn bilgisayar_akilli() {
        for iskarta in [false, true] {
            akilli(iskarta);
        }
    }

    fn akilli(iskarta: bool) {
        const N: i64 = 1_500;
        let (mut ben, mut oteki) = (0, 0);
        for _ in 0..N {
            let mut m = masa(json!({"giris":0,"el":1,"bot":false,"iskarta":iskarta}), 4);
            while m.asama == Asama::Oyun {
                let i = m.sira;
                let (kart, h) = if i == 0 {
                    m.sec(i)
                } else {
                    let kart = m.eller[i][zar(m.eller[i].len() as u32) as usize];
                    let r = (i + 1 + zar(3) as usize) % 4;
                    (kart, m.eslesir(kart).then_some(r))
                };
                m.oyna(i, kart, h, 1).unwrap();
            }
            ben += m.puanlar[0][0];
            oteki += m.puanlar[0][1..].iter().sum::<i64>();
        }
        let (ben, oteki) = (ben / N, oteki / N / 3);
        println!("ıskarta {iskarta}: bilgisayar {ben}, rastgele {oteki}");
        assert!(ben * 10 < oteki * 9, "{ben} / {oteki}");
    }
}
