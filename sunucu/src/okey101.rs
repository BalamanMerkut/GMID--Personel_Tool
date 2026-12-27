// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! 101 Okey: 4 kişilik masa, boş yerlere isteğe bağlı bilgisayar oyuncusu. Taşlar, gösterge ve okey `okey.rs` ile aynı.
//!
//! - Herkese 21, ilk oynayana 22 taş. Sırası gelen ortadan ya da solundakinin attığından çeker, bir taş atar.
//! - El açmak: yere konan perlerin sayı toplamı en az 101 (`BARAJ`) ya da en az 5 çift. Seri 1-2-3…13 (13'ten sonra 1
//!   gelmez), grup aynı sayının 3-4 farklı rengi. Katlamalıda her açan bir öncekinden en az 1 fazla sayıyla (çiftte bir
//!   fazla çiftle) açar.
//! - Açan, yeni per indirir ve herkesin perine taş işler; perdeki okeyi, yerine geçtiği taşı koyup alabilir. Çift açan yeni
//!   per indiremez, çift indirir ve işler; seri açan ancak masada çift açan varsa çift indirir.
//! - Soldan alınan taş o turda yere konmak zorundadır (ya da geri bırakılır, sonra ortadan çekilir).
//! - Son taşını atan eli bitirir. Deste biterse el bitirensiz sayılır; kimse açmadıysa o el sayılmaz.
//! - Puan (az olan iyi): bitiren −101, açamayan 202, açan elinde kalanların toplamı (okey 101), çift açan iki katı. Okey
//!   atarak, çiftten ve tek seferde (elden) bitirmek bütün bu puanları ayrı ayrı ikiye katlar. İşlek taşı ya da okeyi
//!   atmak 101 ceza yazar.
//! - Giriş oyunun başında bir kez alınır; eller bitince toplamı en az olan ortadakini alır (eşitlikte bölüşülür).

use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::okey::{okey_turu, tur, BOT_ADLARI, GIRISLER, SAHTE};
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

const KOLTUK: usize = 4;
const TAS: usize = 21;
pub const BARAJ: u16 = 101;
pub const CIFT_BARAJ: u16 = 5;
const CEZA: i64 = 101;
/// İnsanın süresi: açma, indirme ve işleme de bu sürede yapılır.
pub const SURE_MS: i64 = 60_000;
pub const BOT_MS: i64 = 1_800;
/// Eller arasında puan tablosuna bakma süresi.
pub const ARA_MS: i64 = 15_000;
const EL_SAYILARI: [u32; 4] = [1, 3, 5, 7];

// ---------------------------------------------------------------- Perler

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tur {
    Seri,
    Grup,
    Cift,
}

/// Yere konmuş per. Seride taşlar sırayla durur: `taslar[i]` = `bas + i`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Per {
    pub tur: Tur,
    pub taslar: Vec<u8>,
    /// Seride renk (gruplarda ve çiftlerde kullanılmaz).
    pub renk: u8,
    /// Serinin ilk sayısı, grubun sayısı.
    pub bas: u8,
    pub kim: usize,
}

impl Per {
    pub fn puan(&self) -> u16 {
        let n = self.taslar.len() as u16;
        match self.tur {
            Tur::Seri => (0..n).map(|i| self.bas as u16 + i).sum(),
            Tur::Grup => self.bas as u16 * n,
            Tur::Cift => 0,
        }
    }
}

/// Taşın oyundaki değeri (renk, sayı); okey (joker) ise yok. Sahte okey okeyin kendi değeridir.
fn yuz(t: u8, okey: u8) -> Option<(u8, u8)> {
    let k = tur(t);
    if k == okey {
        return None;
    }
    let k = if k == SAHTE { okey } else { k };
    Some((k / 13, k % 13 + 1))
}

/// Elde kalan taşın puanı.
fn kalan_puan(t: u8, okey: u8) -> i64 {
    yuz(t, okey).map_or(101, |(_, n)| n as i64)
}

fn seri_mi(t: &[u8], okey: u8) -> Option<Per> {
    let gercek: Vec<(usize, (u8, u8))> = t
        .iter()
        .enumerate()
        .filter_map(|(i, &x)| yuz(x, okey).map(|y| (i, y)))
        .collect();
    let &(i0, (renk, n0)) = gercek.first()?;
    if gercek.iter().any(|(_, (r, _))| *r != renk) {
        return None;
    }
    let boy = t.len() as i32;
    // Olduğu gibi (okeyin yerini dizen seçti).
    let bas = n0 as i32 - i0 as i32;
    let sirali = gercek
        .iter()
        .all(|(i, (_, n))| *n as i32 == bas + *i as i32);
    if sirali && bas >= 1 && bas + boy - 1 <= 13 {
        let taslar = t.to_vec();
        return Some(Per {
            tur: Tur::Seri,
            taslar,
            renk,
            bas: bas as u8,
            kim: 0,
        });
    }
    // Karışık verilmiş: okeyler boşluklara, artan okey üste, sığmazsa alta.
    let mut yer: [Option<u8>; 14] = [None; 14];
    for (i, (_, n)) in &gercek {
        if yer[*n as usize].replace(t[*i]).is_some() {
            return None;
        }
    }
    let mut okeyler: Vec<u8> = t
        .iter()
        .copied()
        .filter(|&x| yuz(x, okey).is_none())
        .collect();
    let (mut a, mut b) = (13usize, 1usize);
    for (n, y) in yer.iter().enumerate().skip(1) {
        if y.is_some() {
            a = a.min(n);
            b = b.max(n);
        }
    }
    for y in &mut yer[a..=b] {
        if y.is_none() {
            *y = Some(okeyler.pop()?);
        }
    }
    while let Some(o) = okeyler.pop() {
        if b < 13 {
            b += 1;
            yer[b] = Some(o);
        } else if a > 1 {
            a -= 1;
            yer[a] = Some(o);
        } else {
            return None;
        }
    }
    Some(Per {
        tur: Tur::Seri,
        taslar: yer[a..=b].iter().flatten().copied().collect(),
        renk,
        bas: a as u8,
        kim: 0,
    })
}

fn grup_mu(t: &[u8], okey: u8) -> Option<Per> {
    if t.len() > 4 {
        return None;
    }
    let mut renkler = 0u8;
    let mut sayi = None;
    for (r, n) in t.iter().filter_map(|&x| yuz(x, okey)) {
        if renkler & (1 << r) != 0 || sayi.is_some_and(|s| s != n) {
            return None;
        }
        renkler |= 1 << r;
        sayi = Some(n);
    }
    Some(Per {
        tur: Tur::Grup,
        taslar: t.to_vec(),
        renk: 0,
        bas: sayi?,
        kim: 0,
    })
}

/// Bu taşlar bir seri ya da grup mu.
pub fn per_coz(t: &[u8], okey: u8) -> Option<Per> {
    if !(3..=13).contains(&t.len()) {
        return None;
    }
    let (s, g) = (seri_mi(t, okey), grup_mu(t, okey));
    // Tek taş ve iki okey ikisi de olabilir: dizildiği gibi seriyse seri, değilse grup.
    match (s, g) {
        (Some(s), Some(g)) if s.taslar != t => Some(if s.puan() > g.puan() { s } else { g }),
        (Some(s), _) => Some(s),
        (None, g) => g,
    }
}

pub fn cift_coz(t: &[u8], okey: u8) -> Option<Per> {
    let &[a, b] = t else { return None };
    match (yuz(a, okey), yuz(b, okey)) {
        (Some(x), Some(y)) if x != y => None,
        _ => Some(Per {
            tur: Tur::Cift,
            taslar: t.to_vec(),
            renk: 0,
            bas: 0,
            kim: 0,
        }),
    }
}

/// Taş bu pere işlenir mi: yeni hâli ve (okeyin yerine konduysa) ele dönen okey.
pub fn isle(p: &Per, t: u8, okey: u8) -> Option<(Per, Option<u8>)> {
    let mut y = p.clone();
    let boy = p.taslar.len();
    let son = p.bas + boy as u8 - 1;
    let okey_yeri = |i: usize| yuz(p.taslar[i], okey).is_none();
    match (p.tur, yuz(t, okey)) {
        (Tur::Cift, _) => return None,
        (Tur::Seri, Some((r, n))) => {
            if r != p.renk {
                return None;
            }
            if n + 1 == p.bas {
                y.taslar.insert(0, t);
                y.bas = n;
            } else if n == son + 1 {
                y.taslar.push(t);
            } else if (p.bas..=son).contains(&n) && okey_yeri((n - p.bas) as usize) {
                let o = std::mem::replace(&mut y.taslar[(n - p.bas) as usize], t);
                return Some((y, Some(o)));
            } else {
                return None;
            }
        }
        (Tur::Seri, None) if son < 13 => y.taslar.push(t),
        (Tur::Seri, None) if p.bas > 1 => {
            y.taslar.insert(0, t);
            y.bas -= 1;
        }
        (Tur::Seri, None) => return None,
        (Tur::Grup, x) => {
            if let Some((r, n)) = x {
                let var = p
                    .taslar
                    .iter()
                    .any(|&u| yuz(u, okey).is_some_and(|v| v.0 == r));
                if n != p.bas || var {
                    return None;
                }
                if boy == 4 {
                    let i = (0..boy).find(|&i| okey_yeri(i))?;
                    let o = std::mem::replace(&mut y.taslar[i], t);
                    return Some((y, Some(o)));
                }
            } else if boy == 4 {
                return None;
            }
            y.taslar.push(t);
        }
    }
    Some((y, None))
}

// ---------------------------------------------------------------- En çok puanlı diziliş

/// Eldeki taşlar tek sayıda: her tür 2 bit, sıra sayı × 4 + renk (küçük sayı önce; arama hep en küçük taştan ilerler).
type Say = u128;
type Bellek = HashMap<(Say, u8), u16>;

fn yeri(renk: u8, sayi0: u8) -> u32 {
    (sayi0 as u32 * 4 + renk as u32) * 2
}
fn adet(c: Say, renk: u8, sayi0: u8) -> u8 {
    ((c >> yeri(renk, sayi0)) & 3) as u8
}

/// Bir perin aramadaki hâli: (renk, sayı0, okey mi).
type Aday = Vec<(u8, u8, bool)>;

/// En küçük taşı içeren bütün perleri dener: (kalan sayaç, kalan okey, puan, per).
fn adaylar(c: Say, w: u8, mut dene: impl FnMut(Say, u8, u16, &Aday)) {
    let k = c.trailing_zeros() / 2;
    let (r, n) = ((k % 4) as u8, (k / 4) as u8);
    let mut per: Aday = Vec::with_capacity(5);
    // Grup: en küçük taş aynı zamanda grubun en küçük rengidir.
    for maske in 0u8..8 {
        let ek: Vec<u8> = (1..4u8)
            .filter(|i| maske & (1 << (i - 1)) != 0)
            .map(|i| r + i)
            .collect();
        if ek.iter().any(|&r2| r2 > 3 || adet(c, r2, n) == 0) {
            continue;
        }
        for j in 0..=w {
            let boy = 1 + ek.len() as u8 + j;
            if !(3..=4).contains(&boy) {
                continue;
            }
            per.clear();
            per.push((r, n, false));
            let mut c2 = c - (1 << yeri(r, n));
            for &r2 in &ek {
                c2 -= 1 << yeri(r2, n);
                per.push((r2, n, false));
            }
            per.extend((0..j).map(|_| (0, n, true)));
            dene(c2, w - j, (n as u16 + 1) * boy as u16, &per);
        }
    }
    // Seri: 3-5 taş (daha uzunu iki parça sayılır, `birlestir` ekler); öncesi okeyle dolabilir.
    for once in 0..=w.min(n) {
        per.clear();
        per.extend((0..once).map(|i| (r, n - once + i, true)));
        per.push((r, n, false));
        uzat(c - (1 << yeri(r, n)), w - once, &mut per, &mut dene);
    }
}

fn uzat(c: Say, w: u8, per: &mut Aday, dene: &mut impl FnMut(Say, u8, u16, &Aday)) {
    if per.len() >= 3 {
        dene(c, w, per.iter().map(|x| x.1 as u16 + 1).sum(), per);
    }
    let &(r, son, _) = &per[per.len() - 1];
    if son == 12 || per.len() == 5 {
        return;
    }
    if adet(c, r, son + 1) > 0 {
        per.push((r, son + 1, false));
        uzat(c - (1 << yeri(r, son + 1)), w, per, dene);
        per.pop();
    }
    if w > 0 {
        per.push((r, son + 1, true));
        uzat(c, w - 1, per, dene);
        per.pop();
    }
}

fn en_iyi(c: Say, w: u8, m: &mut Bellek) -> u16 {
    if c == 0 {
        return 0;
    }
    if let Some(&v) = m.get(&(c, w)) {
        return v;
    }
    let k = c.trailing_zeros() / 2 * 2;
    let mut iyi = en_iyi(c - (1 << k), w, m);
    let mut l: Vec<(Say, u8, u16)> = Vec::new();
    adaylar(c, w, |c2, w2, p, _| l.push((c2, w2, p)));
    for (c2, w2, p) in l {
        iyi = iyi.max(p + en_iyi(c2, w2, m));
    }
    m.insert((c, w), iyi);
    iyi
}

fn sayac(el: &[u8], okey: u8) -> (Say, u8) {
    el.iter().fold((0, 0), |(c, w), &t| match yuz(t, okey) {
        Some((r, n)) => (c + (1 << yeri(r, n - 1)), w),
        None => (c, w + 1),
    })
}

pub fn en_iyi_puan(el: &[u8], okey: u8) -> u16 {
    let (c, w) = sayac(el, okey);
    en_iyi(c, w, &mut Bellek::new())
}

/// Elin en çok puan eden perleri (taş kimlikleriyle).
pub fn en_iyi_perler(el: &[u8], okey: u8) -> Vec<Per> {
    let (mut c, mut w) = sayac(el, okey);
    let mut m = Bellek::new();
    let mut havuz = el.to_vec();
    let mut cek = |x: &(u8, u8, bool)| -> Option<u8> {
        let i = havuz.iter().position(|&t| match yuz(t, okey) {
            None => x.2,
            Some(y) => !x.2 && y == (x.0, x.1 + 1),
        })?;
        Some(havuz.remove(i))
    };
    let mut l: Vec<Per> = Vec::new();
    while c != 0 {
        let hedef = en_iyi(c, w, &mut m);
        let k = c.trailing_zeros() / 2 * 2;
        if en_iyi(c - (1 << k), w, &mut m) == hedef {
            c -= 1 << k;
            continue;
        }
        let mut secenek: Vec<(Say, u8, u16, Aday)> = Vec::new();
        adaylar(c, w, |c2, w2, p, per| {
            secenek.push((c2, w2, p, per.clone()))
        });
        let Some((c2, w2, _, per)) = secenek
            .into_iter()
            .find(|(c2, w2, p, _)| p + en_iyi(*c2, *w2, &mut m) == hedef)
        else {
            break;
        };
        let taslar: Vec<u8> = per.iter().filter_map(&mut cek).collect();
        let grup = per.iter().filter(|x| !x.2).all(|x| x.1 == per[0].1) && per[0].1 == per[1].1;
        l.push(Per {
            tur: if grup { Tur::Grup } else { Tur::Seri },
            taslar,
            renk: per[0].0,
            bas: per[0].1 + 1,
            kim: 0,
        });
        (c, w) = (c2, w2);
    }
    birlestir(l)
}

/// Aynı rengin uç uca gelen serileri tek seri olur.
fn birlestir(mut l: Vec<Per>) -> Vec<Per> {
    'bas: loop {
        for i in 0..l.len() {
            for j in 0..l.len() {
                let (a, b) = (&l[i], &l[j]);
                if i != j
                    && a.tur == Tur::Seri
                    && b.tur == Tur::Seri
                    && a.renk == b.renk
                    && a.bas + a.taslar.len() as u8 == b.bas
                {
                    let ek = b.taslar.clone();
                    l[i].taslar.extend(ek);
                    l.remove(j);
                    continue 'bas;
                }
            }
        }
        return l;
    }
}

/// Eldeki çiftler: önce gerçek eşler, okeyler en büyük tek taşların yanına.
pub fn ciftler(el: &[u8], okey: u8) -> Vec<Per> {
    let mut okeyler: Vec<u8> = Vec::new();
    let mut gercek: Vec<((u8, u8), u8)> = Vec::new();
    for &t in el {
        match yuz(t, okey) {
            None => okeyler.push(t),
            Some(y) => gercek.push((y, t)),
        }
    }
    gercek.sort_unstable();
    let mut l: Vec<Vec<u8>> = Vec::new();
    let mut tek: Vec<(u8, u8)> = Vec::new();
    let mut i = 0;
    while i < gercek.len() {
        if i + 1 < gercek.len() && gercek[i].0 == gercek[i + 1].0 {
            l.push(vec![gercek[i].1, gercek[i + 1].1]);
            i += 2;
        } else {
            tek.push((gercek[i].0 .1, gercek[i].1));
            i += 1;
        }
    }
    tek.sort_unstable();
    while let Some(o) = okeyler.pop() {
        if let Some((_, t)) = tek.pop() {
            l.push(vec![t, o]);
        } else if let Some(o2) = okeyler.pop() {
            l.push(vec![o, o2]);
        }
    }
    l.iter().filter_map(|t| cift_coz(t, okey)).collect()
}

/// Son taş atılacağı için elde en az bir taş kalmalı: perler bütün eli götürüyorsa uzun bir perin ucu elde bırakılır
/// (varsa okey: okey atarak bitirmek iki kattır), hiç uzun per yoksa bir per elde kalır.
fn biri_kalsin(mut l: Vec<Per>, el: usize, okey: u8) -> Vec<Per> {
    if l.iter().map(|p| p.taslar.len()).sum::<usize>() < el {
        return l;
    }
    let mut yer: Option<(usize, usize)> = None;
    for (i, p) in l.iter().enumerate().filter(|(_, p)| p.taslar.len() > 3) {
        let son = p.taslar.len() - 1;
        let uclar = match p.tur {
            Tur::Seri => vec![son, 0],
            _ => (0..=son).collect(),
        };
        for u in uclar {
            if yuz(p.taslar[u], okey).is_none() {
                yer = Some((i, u));
            } else {
                yer = yer.or(Some((i, u)));
            }
        }
    }
    match yer {
        Some((i, u)) => {
            l[i].taslar.remove(u);
            if u == 0 && l[i].tur == Tur::Seri {
                l[i].bas += 1;
            }
        }
        None => {
            l.pop();
        }
    }
    l
}

/// Birbirine yakın taşlar (bilgisayarın hangi taşı tutacağına karar vermesi için).
fn yakinlik(el: &[u8], okey: u8) -> i32 {
    let y: Vec<(u8, u8)> = el.iter().filter_map(|&t| yuz(t, okey)).collect();
    let mut p = 0;
    for (i, a) in y.iter().enumerate() {
        for b in &y[i + 1..] {
            let d = a.1.abs_diff(b.1);
            p += match (a.0 == b.0, d) {
                (true, 1) => 3,
                (true, 2) => 2,
                (false, 0) => 2,
                _ => 0,
            };
        }
    }
    p
}

// ---------------------------------------------------------------- Masa

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Asama {
    Bekliyor,
    Oyun,
    /// İki el arası (puan tablosu).
    Ara,
    /// Bütün eller bitti.
    Bitti,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Acis {
    Seri,
    Cift,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ElSonu {
    /// Yoksa ortadaki taşlar bitti.
    pub biten: Option<usize>,
    /// "okey", "cift", "elden": bitişin katları.
    pub bicim: Vec<String>,
    pub puan: Vec<i64>,
    /// Kimse açmadı: el sayılmadı.
    pub bos: bool,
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
    pub katlamali: bool,
    pub el_sayisi: u32,
    pub asama: Asama,
    pub eller: Vec<Vec<u8>>,
    pub yerler: Vec<Vec<u8>>,
    pub deste: Vec<u8>,
    pub gosterge: u8,
    pub sira: usize,
    pub cekti: bool,
    /// Bu tur soldan alınmış, henüz yere konmamış taş.
    pub alinan: Option<u8>,
    pub perler: Vec<Per>,
    pub acti: Vec<Option<Acis>>,
    /// Bu turda açan (tek seferde bitirirse "elden").
    pub yeni_acti: bool,
    /// Açmak için gereken sayı ve çift (katlamalıda yükselir).
    pub baraj: u16,
    pub cift_baraj: u16,
    /// Bu elin 101'lik cezaları.
    pub ceza: Vec<i64>,
    pub puanlar: Vec<Vec<i64>>,
    pub bitis: i64,
    pub dagitan: usize,
    pub el_no: u32,
    /// Masada kaçıncı el (ekran yeni elin geldiğini bundan anlar).
    pub el_sira: u32,
    pub el_sonu: Option<ElSonu>,
    pub oyun_sonu: Option<OyunSonu>,
    pub olaylar: Vec<String>,
    pub net: Vec<i64>,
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
            katlamali: ayar["katlamali"].as_bool().unwrap_or(false),
            el_sayisi,
            asama: Asama::Bekliyor,
            eller: vec![Vec::new(); KOLTUK],
            yerler: vec![Vec::new(); KOLTUK],
            deste: Vec::new(),
            gosterge: 0,
            sira: 0,
            cekti: false,
            alinan: None,
            perler: Vec::new(),
            acti: vec![None; KOLTUK],
            yeni_acti: false,
            baraj: BARAJ,
            cift_baraj: CIFT_BARAJ,
            ceza: vec![0; KOLTUK],
            puanlar: Vec::new(),
            bitis: 0,
            dagitan: 3,
            el_no: 0,
            el_sira: 0,
            el_sonu: None,
            oyun_sonu: None,
            olaylar: Vec::new(),
            net: vec![0; KOLTUK],
            odedi: vec![false; KOLTUK],
        })
    }

    pub fn okey(&self) -> u8 {
        okey_turu(self.gosterge)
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
    fn bot_mu(&self, i: usize) -> bool {
        self.koltuklar[i].as_ref().is_none_or(|k| k.bot)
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
    fn toplam(&self, i: usize) -> i64 {
        self.puanlar.iter().map(|p| p[i]).sum()
    }
    fn sol(&self, i: usize) -> usize {
        (i + KOLTUK - 1) % KOLTUK
    }
    fn sure(&self, i: usize) -> i64 {
        if self.bot_mu(i) {
            BOT_MS
        } else {
            SURE_MS
        }
    }

    /// Yeni oyun: girişler alınır, ilk el dağıtılır.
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
        if self.koltuklar.iter().any(|k| k.is_none()) || !insan {
            self.asama = Asama::Bekliyor;
            return vec![];
        }
        let mut odeme = Vec::new();
        for i in 0..KOLTUK {
            self.odedi[i] = false;
            if let Some(k) = self.insan(i) {
                if self.giris > 0 {
                    odeme.push(Odeme::yeni(&k, -self.giris, "101 Okey girişi"));
                    self.net[i] -= self.giris;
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
        let mut d: Vec<u8> = (0..106).collect();
        for i in (1..d.len()).rev() {
            d.swap(i, zar(i as u32 + 1) as usize);
        }
        let gi = d.iter().rposition(|&t| tur(t) != SAHTE).unwrap_or(0);
        self.gosterge = d.remove(gi);
        self.dagitan = (self.dagitan + 1) % KOLTUK;
        let ilk = (self.dagitan + 1) % KOLTUK;
        for i in 0..KOLTUK {
            let n = TAS + usize::from(i == ilk);
            let mut el = d.split_off(d.len() - n);
            el.sort_unstable();
            self.eller[i] = el;
            self.yerler[i].clear();
        }
        self.deste = d;
        self.sira = ilk;
        self.cekti = true;
        self.alinan = None;
        self.perler.clear();
        self.acti = vec![None; KOLTUK];
        self.yeni_acti = false;
        self.baraj = BARAJ;
        self.cift_baraj = CIFT_BARAJ;
        self.ceza = vec![0; KOLTUK];
        self.el_no += 1;
        self.el_sira += 1;
        self.el_sonu = None;
        self.asama = Asama::Oyun;
        self.bitis = x + self.sure(ilk);
        let ad = self.ad(ilk);
        self.olay(format!("{}. el başladı; ilk sıra {ad}", self.el_no));
    }

    /// Masadaki bir pere işlenen taş: perin yeri.
    fn islenir(&self, t: u8) -> Option<usize> {
        let okey = self.okey();
        self.perler.iter().position(|p| isle(p, t, okey).is_some())
    }
    /// Atılırsa 101 ceza yazan taş mı.
    fn cezali(&self, t: u8) -> bool {
        yuz(t, self.okey()).is_none() || self.islenir(t).is_some()
    }

    /// Perler elde mi (aynı taş iki kez yazılmamış) ve geriye atılacak taş kalıyor mu.
    fn elde_mi(&self, i: usize, perler: &[Per]) -> Result<Vec<u8>, &'static str> {
        let mut el = self.eller[i].clone();
        for t in perler.iter().flat_map(|p| &p.taslar) {
            let j = el.iter().position(|x| x == t).ok_or("Bu taş elinde yok")?;
            el.remove(j);
        }
        if el.is_empty() {
            return Err("Atmak için elinde bir taş kalmalı");
        }
        Ok(el)
    }

    fn yere_koy(&mut self, i: usize, perler: Vec<Per>, kalan: Vec<u8>) {
        self.eller[i] = kalan;
        for mut p in perler {
            if self.alinan.is_some_and(|t| p.taslar.contains(&t)) {
                self.alinan = None;
            }
            p.kim = i;
            self.perler.push(p);
        }
    }

    fn ac(&mut self, i: usize, perler: Vec<Per>) -> Result<(), &'static str> {
        if self.acti[i].is_some() {
            return Err("Elini zaten açtın");
        }
        let kalan = self.elde_mi(i, &perler)?;
        if self.alinan.is_some_and(|t| kalan.contains(&t)) {
            return Err("Soldan aldığın taş açtığın perlerin içinde olmalı");
        }
        let cift = perler.iter().all(|p| p.tur == Tur::Cift);
        if !cift && perler.iter().any(|p| p.tur == Tur::Cift) {
            return Err("Perle çift aynı anda açılmaz");
        }
        let ad = self.ad(i);
        if cift {
            let n = perler.len() as u16;
            if n < self.cift_baraj {
                return Err("Çift açmak için yeterli çiftin yok");
            }
            if self.katlamali {
                self.cift_baraj = n + 1;
            }
            self.acti[i] = Some(Acis::Cift);
            self.olay(format!("{ad} {n} çiftle açtı"));
        } else {
            let n: u16 = perler.iter().map(Per::puan).sum();
            if n < self.baraj {
                return Err("Perlerinin toplamı açmaya yetmiyor");
            }
            if self.katlamali {
                self.baraj = n + 1;
            }
            self.acti[i] = Some(Acis::Seri);
            self.olay(format!("{ad} {n} ile açtı"));
        }
        self.yeni_acti = true;
        self.yere_koy(i, perler, kalan);
        Ok(())
    }

    /// Bu oyuncu çift indirebilir mi (çift açtı ya da masada çift açan var).
    fn cift_olur(&self, i: usize) -> bool {
        self.acti[i].is_some() && self.acti.contains(&Some(Acis::Cift))
    }

    fn indir(&mut self, i: usize, perler: Vec<Per>) -> Result<(), &'static str> {
        let Some(a) = self.acti[i] else {
            return Err("Önce elini aç");
        };
        if a == Acis::Cift && perler.iter().any(|p| p.tur != Tur::Cift) {
            return Err("Çift açtın: yeni per indiremezsin, taşlarını masadakilere işle");
        }
        if perler.iter().any(|p| p.tur == Tur::Cift) && !self.cift_olur(i) {
            return Err("Masada çift açan yokken çift indirilmez");
        }
        let kalan = self.elde_mi(i, &perler)?;
        self.yere_koy(i, perler, kalan);
        Ok(())
    }

    fn tasi_isle(&mut self, i: usize, t: u8, p: usize) -> Result<(), &'static str> {
        if self.acti[i].is_none() {
            return Err("Taş işlemek için önce elini aç");
        }
        let j = self.eller[i]
            .iter()
            .position(|&x| x == t)
            .ok_or("Bu taş elinde yok")?;
        let per = self.perler.get(p).ok_or("Böyle bir per yok")?;
        let (yeni, okey) = isle(per, t, self.okey()).ok_or("Bu taş o pere olmaz")?;
        if self.eller[i].len() == 1 && okey.is_none() {
            return Err("Son taşın atılır, işlenmez");
        }
        self.eller[i].remove(j);
        self.perler[p] = yeni;
        if self.alinan == Some(t) {
            self.alinan = None;
        }
        if let Some(o) = okey {
            self.eller[i].push(o);
            let ad = self.ad(i);
            self.olay(format!("{ad} perdeki okeyi aldı"));
        }
        Ok(())
    }

    /// Okey dışında işlenebilen bütün taşları işler (elde bir taş kalır). İşlenen taş sayısı.
    fn hepsini_isle(&mut self, i: usize) -> usize {
        let mut n = 0;
        while let Some((t, p)) = self.eller[i]
            .iter()
            .filter(|&&t| yuz(t, self.okey()).is_some())
            .find_map(|&t| Some((t, self.islenir(t)?)))
        {
            if self.tasi_isle(i, t, p).is_err() {
                break;
            }
            n += 1;
        }
        n
    }

    fn at(&mut self, i: usize, t: u8, x: i64) -> Result<Vec<Odeme>, &'static str> {
        if self.alinan.is_some() {
            return Err("Soldan aldığın taşı yere koy ya da geri bırak");
        }
        let p = self.eller[i]
            .iter()
            .position(|&y| y == t)
            .ok_or("Bu taş elinde yok")?;
        let son = self.eller[i].len() == 1;
        if !son && self.cezali(t) {
            self.ceza[i] += CEZA;
            let ad = self.ad(i);
            let ne = if yuz(t, self.okey()).is_none() {
                "okey"
            } else {
                "işlek taş"
            };
            self.olay(format!("{ad} {ne} attı: 101 ceza"));
        }
        self.eller[i].remove(p);
        self.yerler[i].push(t);
        if son {
            return Ok(self.el_bitti(Some((i, t)), x));
        }
        if self.deste.is_empty() {
            return Ok(self.el_bitti(None, x));
        }
        self.sira = (i + 1) % KOLTUK;
        self.cekti = false;
        self.yeni_acti = false;
        self.bitis = x + self.sure(self.sira);
        Ok(vec![])
    }

    /// Puanlar yazılır; son else oyun biter. `biten`: (koltuk, attığı son taş).
    fn el_bitti(&mut self, biten: Option<(usize, u8)>, x: i64) -> Vec<Odeme> {
        let okey = self.okey();
        let mut bicim: Vec<String> = Vec::new();
        if let Some((i, t)) = biten {
            for (var, ad) in [
                (yuz(t, okey).is_none(), "okey"),
                (self.acti[i] == Some(Acis::Cift), "cift"),
                (self.yeni_acti, "elden"),
            ] {
                if var {
                    bicim.push(ad.into());
                }
            }
        }
        let kat = 1i64 << bicim.len();
        let bos = self.acti.iter().all(|a| a.is_none());
        let puan: Vec<i64> = (0..KOLTUK)
            .map(|i| {
                let el = match self.acti[i] {
                    _ if bos => 0,
                    _ if biten.is_some_and(|b| b.0 == i) => -101,
                    None => 202,
                    Some(a) => {
                        let n: i64 = self.eller[i].iter().map(|&t| kalan_puan(t, okey)).sum();
                        n * if a == Acis::Cift { 2 } else { 1 }
                    }
                };
                el * kat + self.ceza[i]
            })
            .collect();
        match biten {
            Some((i, _)) => {
                let ad = self.ad(i);
                self.olay(format!("{ad} eli bitirdi ({})", -101 * kat));
            }
            None if bos => self.olay("Ortadaki taşlar bitti, kimse açamadı: el sayılmadı".into()),
            None => self.olay("Ortadaki taşlar bitti: ellerde kalanlar sayıldı".into()),
        }
        self.puanlar.push(puan.clone());
        self.el_sonu = Some(ElSonu {
            biten: biten.map(|b| b.0),
            bicim,
            puan,
            bos,
        });
        self.alinan = None;
        if self.el_no < self.el_sayisi {
            self.asama = Asama::Ara;
            self.bitis = x + ARA_MS;
            return vec![];
        }
        self.oyun_bitti()
    }

    fn oyun_bitti(&mut self) -> Vec<Odeme> {
        self.asama = Asama::Bitti;
        self.bitis = 0;
        let en_az = (0..KOLTUK).map(|i| self.toplam(i)).min().unwrap_or(0);
        let kazananlar: Vec<usize> = (0..KOLTUK).filter(|&i| self.toplam(i) == en_az).collect();
        let kazanc = self.giris * KOLTUK as i64 / kazananlar.len() as i64;
        let mut odeme = Vec::new();
        for i in 0..KOLTUK {
            let (Some(k), true) = (self.insan(i), self.odedi[i]) else {
                continue;
            };
            if kazananlar.len() == KOLTUK {
                odeme.push(Odeme::sonuc(&k, "okey101", 0, Bitis::Berabere));
            } else if kazananlar.contains(&i) {
                odeme.push(Odeme::sonuc(
                    &k,
                    "okey101",
                    kazanc - self.giris,
                    Bitis::Kazandi,
                ));
            } else {
                odeme.push(Odeme::sonuc(&k, "okey101", -self.giris, Bitis::Kaybetti));
            }
            if kazananlar.contains(&i) && kazanc > 0 {
                odeme.push(Odeme::yeni(&k, kazanc, "101 Okey kazancı"));
                self.net[i] += kazanc;
            }
        }
        let adlar: Vec<String> = kazananlar.iter().map(|&i| self.ad(i)).collect();
        self.olay(format!("Oyunu {} kazandı ({en_az})", adlar.join(" ve ")));
        self.oyun_sonu = Some(OyunSonu { kazananlar, kazanc });
        self.odedi = vec![false; KOLTUK];
        odeme
    }

    /// Bilgisayarın atacağı taş: cezasız olanlardan eli en az bozan; açtıysa kalan puanı en çok düşüren.
    fn atilacak(&self, i: usize) -> u8 {
        let okey = self.okey();
        let el = &self.eller[i];
        let acik = self.acti[i].is_some();
        let mut en = (i64::MIN, el[el.len() - 1]);
        for (j, &t) in el.iter().enumerate() {
            let mut kalan = el.clone();
            kalan.remove(j);
            let mut v = if acik {
                -kalan.iter().map(|&x| kalan_puan(x, okey)).sum::<i64>()
            } else {
                en_iyi_puan(&kalan, okey) as i64 * 4
                    + yakinlik(&kalan, okey) as i64 * 6
                    + yuz(t, okey).map_or(0, |y| y.1 as i64)
            };
            if self.cezali(t) && el.len() > 1 {
                v -= 100_000;
            }
            if v > en.0 {
                en = (v, t);
            }
        }
        en.1
    }

    /// Eldeki en iyi açılış (yetmiyorsa yok). Bilgisayar çiftten yalnız 6 çiftle ya da el sonuna doğru açar.
    fn acilis(&self, el: &[u8]) -> Option<Vec<Per>> {
        let okey = self.okey();
        let seri = biri_kalsin(en_iyi_perler(el, okey), el.len(), okey);
        if seri.iter().map(Per::puan).sum::<u16>() >= self.baraj {
            return Some(seri);
        }
        let cift = biri_kalsin(ciftler(el, okey), el.len(), okey);
        let n = cift.len() as u16;
        (n >= self.cift_baraj && (n > CIFT_BARAJ || self.deste.len() < 8)).then_some(cift)
    }

    /// Bilgisayarın ya da süresi dolan insanın turu (insan için yalnız çek-at: açma kararı onundur).
    fn otomatik(&mut self, x: i64, akilli: bool) -> Vec<Odeme> {
        let i = self.sira;
        let okey = self.okey();
        if let Some(t) = self.alinan.take() {
            // Süresi soldan aldığı taşla doldu: taş geri konur.
            self.geri_koy(i, t);
        }
        if !self.cekti {
            let sol = self.sol(i);
            let al = akilli
                && self.yerler[sol].last().is_some_and(|&t| {
                    if self.acti[i].is_some() {
                        return yuz(t, okey).is_some()
                            && self.eller[i].len() > 1
                            && self.islenir(t).is_some();
                    }
                    let mut el = self.eller[i].clone();
                    el.push(t);
                    self.acilis(&el)
                        .is_some_and(|l| l.iter().any(|p| p.taslar.contains(&t)))
                });
            let t = if al {
                let t = self.yerler[sol].pop();
                self.alinan = t;
                t
            } else {
                self.deste.pop()
            };
            let Some(t) = t else {
                return self.el_bitti(None, x);
            };
            self.eller[i].push(t);
            self.cekti = true;
        }
        if akilli {
            if self.acti[i].is_none() {
                if let Some(l) = self.acilis(&self.eller[i]) {
                    let _ = self.ac(i, l);
                }
            }
            if let Some(a) = self.acti[i] {
                let el = &self.eller[i];
                let l = match a {
                    Acis::Seri => en_iyi_perler(el, okey),
                    Acis::Cift => ciftler(el, okey),
                };
                let l = biri_kalsin(l, el.len(), okey);
                if !l.is_empty() {
                    let _ = self.indir(i, l);
                }
                self.hepsini_isle(i);
            }
            if let Some(t) = self.alinan.take() {
                self.geri_koy(i, t);
                match self.deste.pop() {
                    Some(t) => self.eller[i].push(t),
                    None => return self.el_bitti(None, x),
                }
                self.cekti = true;
            }
        }
        let t = self.atilacak(i);
        self.at(i, t, x).unwrap_or_default()
    }

    fn geri_koy(&mut self, i: usize, t: u8) {
        self.eller[i].retain(|&y| y != t);
        let sol = self.sol(i);
        self.yerler[sol].push(t);
        self.alinan = None;
        self.cekti = false;
    }

    /// Hamledeki perler: `[[taş, …], …]`.
    fn perleri_oku(&self, e: &Value) -> Result<Vec<Per>, &'static str> {
        let okey = self.okey();
        let l = e["perler"].as_array().ok_or("Per seçilmedi")?;
        let mut v = Vec::new();
        for p in l.iter().take(12) {
            let t: Vec<u8> = p
                .as_array()
                .map(|p| {
                    p.iter()
                        .filter_map(|x| u8::try_from(x.as_u64()?).ok())
                        .collect()
                })
                .unwrap_or_default();
            v.push(
                cift_coz(&t, okey)
                    .or_else(|| per_coz(&t, okey))
                    .ok_or("Bu taşlar bir per etmiyor")?,
            );
        }
        if v.is_empty() {
            return Err("Yere konacak perin yok");
        }
        Ok(v)
    }

    fn ayar_hamlesi(&mut self, eylem: &str, bakiye: i64, t: i64) -> Sonucu {
        if self.suruyor() {
            return Err("Oyun sürüyor");
        }
        match eylem {
            "bot_ekle" => {
                let mut l = self.koltuklar.iter();
                let j = l.position(|k| k.is_none()).ok_or("Boş koltuk yok")?;
                self.koltuklar[j] = Some(Koltuk::bot(&self.bot_adi()));
            }
            "bot_cikar" => {
                let mut l = self.koltuklar.iter();
                let j = l
                    .rposition(|k| k.as_ref().is_some_and(|k| k.bot))
                    .ok_or("Masada bilgisayar yok")?;
                self.koltuklar[j] = None;
            }
            _ => {
                if bakiye < self.giris {
                    return Err("Altının girişe yetmiyor");
                }
                if !self.otomatik_bot && self.koltuklar.iter().any(|k| k.is_none()) {
                    return Err("Başlamak için 4 oyuncu gerekli (bilgisayar ekleyebilirsin)");
                }
                // Hemen ardından işlenen zamanda (herkesin altını bilinerek) başlar.
                self.asama = Asama::Bitti;
                self.bitis = t.max(1);
            }
        }
        Ok(vec![])
    }

    /// Kendi eline bakan için: en iyi seri ve çift dizilişi, işlenebilen taşlar.
    fn oneri(&self, i: usize) -> Value {
        let okey = self.okey();
        let el = &self.eller[i];
        let json_per = |l: &[Per]| -> Vec<Vec<u8>> { l.iter().map(|p| p.taslar.clone()).collect() };
        let seri = en_iyi_perler(el, okey);
        let cift = ciftler(el, okey);
        let islek: Vec<u8> = el
            .iter()
            .copied()
            .filter(|&t| yuz(t, okey).is_some() && self.islenir(t).is_some())
            .collect();
        json!({ "seri": json_per(&seri), "puan": seri.iter().map(Per::puan).sum::<u16>(),
                "cift": json_per(&cift), "islek": islek })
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
                    .position(|k| k.is_none())
                    .or_else(|| l.iter().position(uygun))
                    .ok_or("Masa dolu")?
            }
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
        if self.suruyor() {
            // Yerine bilgisayar oynar; bırakılan oyun kayıp sayılır.
            if self.odedi[i] {
                odeme.push(Odeme::sonuc(kim, "okey101", -self.giris, Bitis::Kaybetti));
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
                // `basla` hamlesi: oyun bittiğinde kendiliğinden yenisi başlamaz (giriş alınır).
                Asama::Bitti if x > 0 && t >= x => {
                    self.bitis = 0;
                    odeme.extend(self.oyun_baslat(x, bakiye));
                }
                Asama::Ara if t >= x => self.el_baslat(x),
                Asama::Oyun if t >= x => {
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
        let tas = e["tas"].as_u64().and_then(|x| u8::try_from(x).ok());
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
            "cek" | "al" if self.cekti => Err("Zaten taş çektin; şimdi bir taş at"),
            "cek" => {
                let Some(x) = self.deste.pop() else {
                    return Ok(self.el_bitti(None, t));
                };
                self.eller[i].push(x);
                self.cekti = true;
                Ok(vec![])
            }
            "al" => {
                let sol = self.sol(i);
                let x = self.yerler[sol].pop().ok_or("Solunda alınacak taş yok")?;
                self.eller[i].push(x);
                self.alinan = Some(x);
                self.cekti = true;
                Ok(vec![])
            }
            _ if !self.cekti => Err("Önce ortadan ya da solundan taş çek"),
            "geri" => {
                let x = self.alinan.ok_or("Geri bırakılacak taş yok")?;
                self.geri_koy(i, x);
                Ok(vec![])
            }
            "ac" => {
                let l = self.perleri_oku(e)?;
                self.ac(i, l).map(|()| vec![])
            }
            "indir" => {
                let l = self.perleri_oku(e)?;
                self.indir(i, l).map(|()| vec![])
            }
            "isle" => {
                let x = tas.ok_or("Taş seçilmedi")?;
                let p = match e["per"].as_u64() {
                    Some(p) => p as usize,
                    None => self.islenir(x).ok_or("Bu taş hiçbir pere olmuyor")?,
                };
                self.tasi_isle(i, x, p).map(|()| vec![])
            }
            "hepsini_isle" => {
                if self.acti[i].is_none() {
                    return Err("Taş işlemek için önce elini aç");
                }
                match self.hepsini_isle(i) {
                    0 => Err("İşlenecek taşın yok"),
                    _ => Ok(vec![]),
                }
            }
            "at" => self.at(i, tas.ok_or("Taş seçilmedi")?, t),
            _ => Err("Bilinmeyen hamle"),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let basladi = self.el_no > 0;
        let okey = self.okey();
        let oyuncular: Vec<Value> = (0..KOLTUK)
            .map(|i| {
                json!({
                    "koltuk": self.koltuklar[i].as_ref().map(|k| k.json(ben)),
                    "tas": self.eller[i].len(),
                    "yer": self.yerler[i].last(),
                    "yer_sayisi": self.yerler[i].len(),
                    "acti": self.acti[i],
                    "ceza": self.ceza[i],
                    "toplam": self.toplam(i),
                    "net": self.net[i],
                })
            })
            .collect();
        let perler: Vec<Value> = self
            .perler
            .iter()
            .map(|p| json!({ "tur": p.tur, "taslar": p.taslar, "kim": p.kim }))
            .collect();
        let sayan = matches!(self.asama, Asama::Oyun | Asama::Ara);
        let benim = me.filter(|_| self.asama == Asama::Oyun);
        json!({
            "asama": match self.asama { Asama::Bekliyor => "bekliyor", Asama::Oyun => "oyun", Asama::Ara => "ara", Asama::Bitti => "bitti" },
            "giris": self.giris,
            "katlamali": self.katlamali,
            "el_sayisi": self.el_sayisi,
            "el_no": self.el_no,
            "el_sira": self.el_sira,
            "sira": self.sira,
            "cekti": self.cekti,
            "alinan": self.alinan,
            "kalan": if sayan { (self.bitis - t).max(0) } else { -1 },
            "sure": self.sure(self.sira),
            "ben": me,
            "elim": me.filter(|_| basladi).map(|i| self.eller[i].clone()).unwrap_or_default(),
            "oneri": benim.map(|i| self.oneri(i)),
            "cift_olur": me.is_some_and(|i| self.cift_olur(i)),
            "gosterge": basladi.then_some(self.gosterge),
            "okey": basladi.then_some(okey),
            "deste": self.deste.len(),
            "baraj": self.baraj,
            "cift_baraj": self.cift_baraj,
            "perler": perler,
            "oyuncular": oyuncular,
            "puanlar": self.puanlar,
            "el_sonu": self.el_sonu,
            "oyun_sonu": self.oyun_sonu,
            "koltuklar": koltuk_json(&self.koltuklar, ben),
            "olaylar": self.olaylar.iter().rev().take(6).collect::<Vec<_>>(),
            "bot_var": self.koltuklar.iter().flatten().any(|k| k.bot),
            "bos_var": self.koltuklar.iter().any(|k| k.is_none()),
            "otomatik_bot": self.otomatik_bot,
        })
    }

    fn ozet(&self) -> Value {
        let durum = match self.asama {
            Asama::Bekliyor => "Başlaması bekleniyor".to_string(),
            Asama::Oyun | Asama::Ara => format!("{}/{}. el oynanıyor", self.el_no, self.el_sayisi),
            Asama::Bitti => "Oyun bitti, yenisi bekleniyor".to_string(),
        };
        let tur = if self.katlamali {
            "Katlamalı"
        } else {
            "Katlamasız"
        };
        let giris = if self.giris > 0 {
            format!("giriş {}", self.giris)
        } else {
            "altınsız".to_string()
        };
        json!({ "alt": format!("{tur} · {} el · {giris}", self.el_sayisi), "durum": durum, "oynaniyor": self.suruyor() })
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::time::Instant;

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
    /// Okey siyah 13 olsun.
    const OKEY: u8 = 51;
    const JOKER: u8 = 102;

    fn masa(ayar: Value) -> Masa {
        let mut m = Masa::yeni("a", &ayar, 0).unwrap();
        m.otur(&kisi("a"), None, 10_000, 0).unwrap();
        m.hamle("a", &json!({"eylem":"basla"}), 10_000, 0).unwrap();
        m.zaman(1, &|_| 10_000);
        assert_eq!(m.asama, Asama::Oyun);
        m
    }

    /// Belirli bir elle a'nın sırası (gösterge siyah 12, okey siyah 13).
    fn kurulu(ayar: Value, el: Vec<u8>) -> Masa {
        let mut m = masa(ayar);
        m.gosterge = t(3, 12, 0);
        m.sira = 0;
        m.cekti = true;
        m.bitis = i64::MAX;
        m.eller[0] = el;
        m
    }

    #[test]
    fn perler_ve_puan() {
        assert_eq!(tur(JOKER), OKEY);
        let p = |l: &[u8]| per_coz(l, OKEY).map(|p| (p.tur, p.puan()));
        assert_eq!(
            p(&[t(0, 1, 0), t(0, 2, 0), t(0, 3, 0)]),
            Some((Tur::Seri, 6))
        );
        // 13'ten sonra 1 gelmez.
        assert_eq!(p(&[t(0, 12, 0), t(0, 13, 0), t(0, 1, 0)]), None);
        assert_eq!(
            p(&[t(0, 7, 0), t(1, 7, 0), t(2, 7, 1)]),
            Some((Tur::Grup, 21))
        );
        assert_eq!(p(&[t(0, 7, 0), t(0, 7, 1), t(2, 7, 1)]), None);
        // Okey konduğu yerin sayısı kadar eder; karışık verilen dizilir.
        assert_eq!(p(&[JOKER, t(0, 12, 0), t(0, 13, 0)]), Some((Tur::Seri, 36)));
        assert_eq!(p(&[t(0, 13, 0), t(0, 12, 0), JOKER]), Some((Tur::Seri, 36)));
        assert_eq!(p(&[t(0, 5, 0), JOKER, t(0, 7, 0)]), Some((Tur::Seri, 18)));
        assert_eq!(
            p(&[t(0, 9, 0), JOKER, t(2, 9, 0), t(1, 9, 0)]),
            Some((Tur::Grup, 36))
        );
        // Sahte okey, okeyin kendisidir: siyah 13.
        assert_eq!(p(&[t(3, 11, 0), t(3, 12, 1), 104]), Some((Tur::Seri, 36)));
        assert!(cift_coz(&[t(0, 4, 0), t(0, 4, 1)], OKEY).is_some());
        assert!(cift_coz(&[t(0, 4, 0), JOKER], OKEY).is_some());
        assert!(cift_coz(&[t(0, 4, 0), t(1, 4, 0)], OKEY).is_none());
    }

    #[test]
    fn tas_isleme() {
        let seri = per_coz(&[t(0, 5, 0), JOKER, t(0, 7, 0)], OKEY).unwrap();
        assert_eq!(isle(&seri, t(0, 8, 0), OKEY).unwrap().0.puan(), 26);
        assert_eq!(isle(&seri, t(0, 4, 0), OKEY).unwrap().0.bas, 4);
        assert!(isle(&seri, t(0, 9, 0), OKEY).is_none());
        assert!(isle(&seri, t(1, 8, 0), OKEY).is_none());
        // Okeyin yerine geçtiği taş konunca okey ele döner.
        let (yeni, okey) = isle(&seri, t(0, 6, 0), OKEY).unwrap();
        assert_eq!(okey, Some(JOKER));
        assert_eq!(yeni.taslar, [t(0, 5, 0), t(0, 6, 0), t(0, 7, 0)]);
        let grup = per_coz(&[t(0, 9, 0), t(1, 9, 0), JOKER], OKEY).unwrap();
        assert_eq!(isle(&grup, t(2, 9, 0), OKEY).unwrap().1, None);
        assert!(isle(&grup, t(0, 9, 1), OKEY).is_none());
        let dort = isle(&grup, t(2, 9, 0), OKEY).unwrap().0;
        assert_eq!(isle(&dort, t(3, 9, 0), OKEY).unwrap().1, Some(JOKER));
        // 1'in altı, 13'ün üstü yok.
        let uc = per_coz(&[t(0, 11, 0), t(0, 12, 0), t(0, 13, 0)], OKEY).unwrap();
        assert!(isle(&uc, t(0, 1, 0), OKEY).is_none());
        assert_eq!(isle(&uc, JOKER, OKEY).unwrap().0.bas, 10);
    }

    #[test]
    fn en_iyi_dizilis() {
        // Kırmızı 1-13 (uzun seri tek per), 9'lar grubu, açıkta taşlar.
        let mut el: Vec<u8> = (1..=13).map(|n| t(0, n, 0)).collect();
        el.extend([t(1, 9, 0), t(2, 9, 0), t(3, 9, 0), t(1, 2, 0), t(2, 5, 0)]);
        let l = en_iyi_perler(&el, OKEY);
        assert_eq!(l.iter().map(Per::puan).sum::<u16>(), 91 + 27);
        assert_eq!(l.len(), 2);
        assert_eq!(en_iyi_puan(&el, OKEY), 118);
        // Okey en çok edeceği yere gider: 12-13'ün yanına 11.
        let l = en_iyi_perler(
            &[t(0, 1, 0), t(0, 2, 0), t(1, 12, 0), t(1, 13, 0), JOKER],
            OKEY,
        );
        assert_eq!(l[0].puan(), 36);
        // Dağınık binlerce el: diziliş hep geçerli, puanı aramanınkiyle aynı, taşlar elden.
        for _ in 0..400 {
            let mut d: Vec<u8> = (0..106).collect();
            for i in (1..106).rev() {
                d.swap(i, zar(i as u32 + 1) as usize);
            }
            let el = &d[..22];
            let l = en_iyi_perler(el, OKEY);
            let mut say = el.to_vec();
            for p in &l {
                let g = per_coz(&p.taslar, OKEY).expect("geçerli per");
                assert_eq!((g.tur, g.puan()), (p.tur, p.puan()), "{p:?}");
                for x in &p.taslar {
                    let i = say.iter().position(|y| y == x).expect("taş elde");
                    say.remove(i);
                }
            }
            assert_eq!(l.iter().map(Per::puan).sum::<u16>(), en_iyi_puan(el, OKEY));
        }
    }

    /// Görünüm saniyede bir istenir: en kötü el bile sunucuyu bekletmemeli.
    #[test]
    #[ignore]
    fn arama_hizi() {
        let mut en = 0.0f64;
        let bas = Instant::now();
        for i in 0..2_000 {
            let mut d: Vec<u8> = (0..106).filter(|&x| x < 102).collect();
            for i in (1..d.len()).rev() {
                d.swap(i, zar(i as u32 + 1) as usize);
            }
            let mut el = d[..20].to_vec();
            el.extend([102, 103]);
            if i == 0 {
                el = (5..=10)
                    .flat_map(|n| (0..4).map(move |r| t(r, n, 0)))
                    .take(20)
                    .collect();
                el.extend([102, 103]);
            }
            let b = Instant::now();
            en_iyi_perler(&el, OKEY);
            en = en.max(b.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "ortalama {:.2} ms, en uzun {en:.2} ms",
            bas.elapsed().as_secs_f64() / 2.0
        );
    }

    fn acan() -> Vec<u8> {
        // 10+11+12+13 = 46, 8×4 = 32, 9×3 = 27 → 105; açıkta 3 taş.
        vec![
            t(0, 10, 0),
            t(0, 11, 0),
            t(0, 12, 0),
            t(0, 13, 0),
            t(0, 8, 0),
            t(1, 8, 0),
            t(2, 8, 0),
            t(3, 8, 0),
            t(0, 9, 1),
            t(1, 9, 0),
            t(2, 9, 0),
            t(1, 1, 0),
            t(2, 4, 0),
            t(0, 9, 0),
        ]
    }

    #[test]
    fn acma_isleme_ceza() {
        let mut m = kurulu(json!({"giris": 0}), acan());
        let el = acan();
        let h = |m: &mut Masa, e: Value| m.hamle("a", &e, 0, 1);
        // 101'in altı açmaz; açmadan işlenmez.
        assert!(h(&mut m, json!({"eylem":"ac","perler":[&el[..4]]})).is_err());
        assert!(h(&mut m, json!({"eylem":"hepsini_isle"})).is_err());
        h(
            &mut m,
            json!({"eylem":"ac","perler":[&el[..4], &el[4..8], &el[8..11]]}),
        )
        .unwrap();
        assert_eq!(m.acti[0], Some(Acis::Seri));
        assert_eq!(m.baraj, 101);
        assert_eq!(m.eller[0].len(), 3);
        // Kırmızı 9, 10-13 serisinin altına gelir: atarsa ceza.
        let g = m.gorunum(Some("a"), 0);
        assert_eq!(g["oneri"]["islek"], json!([t(0, 9, 0)]));
        h(&mut m, json!({"eylem":"at","tas":t(0, 9, 0)})).unwrap();
        assert_eq!(m.ceza[0], 101);
        assert_eq!(m.sira, 1);
        // Sıradaki soldan aldığını yere koymadan taş atamaz, geri bırakabilir.
        m.koltuklar[1] = Some(Koltuk::insan(&kisi("b"), 0));
        m.bitis = i64::MAX;
        m.hamle("b", &json!({"eylem":"al"}), 0, 2).unwrap();
        let x = *m.eller[1].iter().find(|&&x| x != t(0, 9, 0)).unwrap();
        assert!(m.hamle("b", &json!({"eylem":"at","tas":x}), 0, 2).is_err());
        m.hamle("b", &json!({"eylem":"geri"}), 0, 2).unwrap();
        assert!(!m.cekti);
        assert_eq!(m.yerler[0].last(), Some(&t(0, 9, 0)));
    }

    #[test]
    fn katlamali_baraj() {
        let mut m = kurulu(json!({"giris": 0, "katlamali": true}), acan());
        let el = acan();
        let l = json!([&el[..4], &el[4..8], &el[8..11]]);
        m.hamle("a", &json!({"eylem":"ac","perler":l}), 0, 1)
            .unwrap();
        assert_eq!(m.baraj, 106);
        assert_eq!(m.cift_baraj, 5);
        // Sonraki 105 ile açamaz.
        m.koltuklar[1] = Some(Koltuk::insan(&kisi("b"), 0));
        m.sira = 1;
        m.cekti = true;
        m.eller[1] = el;
        assert!(m
            .hamle("b", &json!({"eylem":"ac","perler":l}), 0, 1)
            .is_err());
        // Çift barajı ayrı: 5 çiftle açar, sonrakine 6 gerekir.
        m.eller[1] = (1..=6).flat_map(|n| [t(1, n, 0), t(1, n, 1)]).collect();
        let c: Vec<Value> = (1..=5).map(|n| json!([t(1, n, 0), t(1, n, 1)])).collect();
        m.hamle("b", &json!({"eylem":"ac","perler":c}), 0, 1)
            .unwrap();
        assert_eq!((m.acti[1], m.cift_baraj), (Some(Acis::Cift), 6));
        // Çift açan yeni per indiremez.
        assert!(m
            .hamle(
                "b",
                &json!({"eylem":"indir","perler":[[t(1,6,0),t(1,6,1)]]}),
                0,
                1
            )
            .is_err());
    }

    #[test]
    fn puanlama() {
        // Tek seferde, okey atarak bitirme: −101 × 4; açamayan 808.
        let mut el = acan();
        el.truncate(11);
        el.push(JOKER);
        let mut m = kurulu(json!({"giris": 100, "el": 1}), el.clone());
        let l = json!([&el[..4], &el[4..8], &el[8..11]]);
        m.hamle("a", &json!({"eylem":"ac","perler":l}), 0, 1)
            .unwrap();
        let o = m
            .hamle("a", &json!({"eylem":"at","tas":JOKER}), 0, 1)
            .unwrap();
        let s = m.el_sonu.clone().unwrap();
        assert_eq!(s.bicim, ["okey", "elden"]);
        assert_eq!(s.puan, [-404, 808, 808, 808]);
        assert_eq!(m.asama, Asama::Bitti);
        assert_eq!(
            o,
            vec![
                Odeme::sonuc("a", "okey101", 300, Bitis::Kazandi),
                Odeme::yeni("a", 400, "101 Okey kazancı")
            ]
        );
        // Yeni oyun kendiliğinden başlamaz.
        assert!(m.zaman(i64::MAX / 2, &|_| 10_000).is_empty());
        assert_eq!(m.asama, Asama::Bitti);

        // Biri bitirince açanın elinde kalan, çift açanınki iki kat, okey 101, ceza ayrıca.
        let mut m = kurulu(json!({"giris": 0, "el": 3}), vec![t(0, 3, 0)]);
        m.acti = vec![Some(Acis::Seri), Some(Acis::Seri), Some(Acis::Cift), None];
        m.eller[1] = vec![t(0, 5, 0), JOKER];
        m.eller[2] = vec![t(1, 7, 0)];
        m.ceza[3] = 101;
        m.hamle("a", &json!({"eylem":"at","tas":t(0,3,0)}), 0, 1)
            .unwrap();
        assert_eq!(m.puanlar, [[-101, 106, 14, 303]]);
        assert_eq!(m.asama, Asama::Ara);
        // Kimse açmadan taşlar biterse el sayılmaz.
        let mut m = kurulu(json!({"giris": 0, "el": 3}), vec![t(0, 3, 0), t(0, 9, 0)]);
        m.deste.clear();
        m.hamle("a", &json!({"eylem":"at","tas":t(0,3,0)}), 0, 1)
            .unwrap();
        assert_eq!(m.puanlar, [[0, 0, 0, 0]]);
        assert!(m.el_sonu.unwrap().bos);
    }

    #[test]
    fn bilgisayarlar_oyunu_bitirir() {
        let (mut acan, mut biten, mut eller, mut ceza) = (0, 0, 0, 0);
        for katlamali in [false, true] {
            for _ in 0..6 {
                let mut m = masa(json!({"giris": 100, "el": 5, "katlamali": katlamali}));
                let mut t = 0;
                let mut son = 0;
                while m.asama != Asama::Bitti {
                    t += BOT_MS;
                    m.zaman(t, &|_| 1000);
                    assert!(t < 100_000_000, "oyun bitmiyor");
                    // Taşlar kaybolmaz, çoğalmaz.
                    let mut l: Vec<u8> =
                        m.eller.iter().chain(&m.yerler).flatten().copied().collect();
                    l.extend(m.perler.iter().flat_map(|p| &p.taslar));
                    l.extend(&m.deste);
                    l.push(m.gosterge);
                    l.sort_unstable();
                    assert_eq!(l, (0..106).collect::<Vec<u8>>());
                    if m.puanlar.len() > son {
                        son = m.puanlar.len();
                        let s = m.el_sonu.clone().unwrap();
                        eller += 1;
                        biten += usize::from(s.biten.is_some());
                        acan += m.acti.iter().flatten().count();
                        ceza += m.ceza.iter().filter(|&&c| c > 0).count();
                        assert_eq!(m.acti[0], None, "insan yerine açılmaz");
                    }
                }
                assert_eq!(m.puanlar.len(), 5);
                assert_eq!(
                    m.net[0] == -100,
                    !m.oyun_sonu.unwrap().kazananlar.contains(&0)
                );
            }
        }
        println!("{eller} elde {biten} bitiş, {acan} açan, {ceza} ceza");
        assert!(acan > eller && biten > 0);
    }

    #[test]
    fn kalkan_ve_dagilan_masa() {
        let mut m = masa(json!({"giris": 100}));
        assert_eq!(m.dagit(), vec![Odeme::yeni("a", 100, IADE)]);
        assert_eq!(
            m.kalk("a", 1),
            vec![Odeme::sonuc("a", "okey101", -100, Bitis::Kaybetti)]
        );
        assert!(m.koltuklar[0].as_ref().unwrap().bot);
        // Kaydedilip okununca aynı masa.
        let s = serde_json::to_string(&m).unwrap();
        let y: Masa = serde_json::from_str(&s).unwrap();
        assert_eq!(y.eller, m.eller);
    }
}
