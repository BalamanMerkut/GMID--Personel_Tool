// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Satranç kuralları: hamleler, rok, geçerken alma, terfi, şah / mat / pat, yetersiz malzeme ve Türkçe hamle yazımı.
//! Kareler 0 = a8 … 63 = h1 (beyazın gözünden soldan sağa, yukarıdan aşağı). Taşlar: 1 piyon, 2 at, 3 fil, 4 kale,
//! 5 vezir, 6 şah; siyahınki eksi. Kayıtta FEN olarak durur.

use crate::tahta_ara::{karma, Kural};
use serde::{Deserialize, Serialize};

pub const BAS: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const HARF: [char; 7] = [' ', 'P', 'N', 'B', 'R', 'Q', 'K'];
/// Türkçe yazım: At, Fil, Kale, Vezir, Şah (piyonun harfi yok).
const TR: [&str; 7] = ["", "", "A", "F", "K", "V", "Ş"];
const PUAN: [i32; 7] = [0, 100, 320, 330, 500, 900, 0];
const AT: [(i8, i8); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
/// İlk dördü düz (kale), son dördü çapraz (fil).
const YON: [(i8, i8); 8] = [
    (0, 1),
    (0, -1),
    (1, 0),
    (-1, 0),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Tahta {
    t: [i8; 64],
    pub beyazda: bool,
    /// 1 beyaz kısa, 2 beyaz uzun, 4 siyah kısa, 8 siyah uzun rok hakkı.
    rok: u8,
    /// Geçerken alınabilecek kare (yalnız alabilecek piyon varsa).
    gecer: Option<u8>,
    /// Piyon oynanmadan ve taş alınmadan geçen yarım hamle.
    yarim: u16,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hamle {
    pub n: u8,
    pub v: u8,
    /// Terfi taşı (2-5) ya da 0.
    pub t: u8,
}

fn kay(k: u8, (s, x): (i8, i8)) -> Option<u8> {
    let (r, c) = (k as i8 / 8 + s, k as i8 % 8 + x);
    ((0..8).contains(&r) && (0..8).contains(&c)).then_some((r * 8 + c) as u8)
}

pub fn kare_adi(k: u8) -> String {
    format!("{}{}", (b'a' + k % 8) as char, 8 - k / 8)
}

impl From<Tahta> for String {
    fn from(t: Tahta) -> String {
        t.fen()
    }
}
impl TryFrom<String> for Tahta {
    type Error = String;
    fn try_from(s: String) -> Result<Tahta, String> {
        Tahta::oku(&s).ok_or_else(|| format!("Tahta okunamadı: {s}"))
    }
}

impl Tahta {
    pub fn oku(fen: &str) -> Option<Tahta> {
        let mut b = fen.split(' ');
        let mut t = [0i8; 64];
        let mut k = 0usize;
        for c in b.next()?.chars() {
            if let Some(n) = c.to_digit(10) {
                k += n as usize;
            } else if c != '/' {
                let p = HARF.iter().position(|h| *h == c.to_ascii_uppercase())? as i8;
                *t.get_mut(k)? = if c.is_ascii_uppercase() { p } else { -p };
                k += 1;
            }
        }
        let beyazda = b.next()? == "w";
        let r = b.next()?;
        let rok = "KQkq"
            .chars()
            .enumerate()
            .filter(|(_, c)| r.contains(*c))
            .map(|(i, _)| 1 << i)
            .sum();
        let g = b.next()?.as_bytes();
        let gecer = (g.len() == 2).then(|| (b'8'.wrapping_sub(g[1])) * 8 + g[0].wrapping_sub(b'a'));
        if k != 64 || gecer.is_some_and(|g| g > 63) || !t.contains(&6) || !t.contains(&-6) {
            return None;
        }
        Some(Tahta {
            t,
            beyazda,
            rok,
            gecer,
            yarim: b.next().and_then(|x| x.parse().ok()).unwrap_or(0),
        })
    }

    pub fn fen(&self) -> String {
        let mut s = String::new();
        for r in 0..8 {
            let mut bos = 0;
            for &p in &self.t[r * 8..r * 8 + 8] {
                if p == 0 {
                    bos += 1;
                    continue;
                }
                if bos > 0 {
                    s += &bos.to_string();
                    bos = 0;
                }
                let h = HARF[p.unsigned_abs() as usize];
                s.push(if p > 0 { h } else { h.to_ascii_lowercase() });
            }
            if bos > 0 {
                s += &bos.to_string();
            }
            if r < 7 {
                s.push('/');
            }
        }
        let mut rok: String = "KQkq"
            .chars()
            .enumerate()
            .filter(|(i, _)| self.rok & (1 << i) != 0)
            .map(|(_, c)| c)
            .collect();
        if rok.is_empty() {
            rok.push('-');
        }
        let g = self.gecer.map_or("-".into(), kare_adi);
        let k = if self.beyazda { 'w' } else { 'b' };
        format!("{s} {k} {rok} {g} {} 1", self.yarim)
    }

    /// Ekrana giden 64 harf (boş kare nokta).
    pub fn harfler(&self) -> String {
        self.t
            .iter()
            .map(|&p| match p {
                0 => '.',
                p if p > 0 => HARF[p as usize],
                p => HARF[-p as usize].to_ascii_lowercase(),
            })
            .collect()
    }

    fn taraf(&self) -> i8 {
        if self.beyazda {
            1
        } else {
            -1
        }
    }

    /// `k` karesine `kim` (1 beyaz, -1 siyah) saldırıyor mu.
    fn saldiri(&self, k: u8, kim: i8) -> bool {
        // Beyaz piyon yukarı çıkar: vurduğu kareye bir alt satırdan bakar.
        let ps = if kim > 0 { 1 } else { -1 };
        let bak = |y: (i8, i8), p: i8| kay(k, y).is_some_and(|x| self.t[x as usize] == p * kim);
        if bak((ps, 1), 1) || bak((ps, -1), 1) || AT.iter().any(|y| bak(*y, 2)) {
            return true;
        }
        for (i, y) in YON.iter().enumerate() {
            let mut x = k;
            let mut ilk = true;
            while let Some(z) = kay(x, *y) {
                x = z;
                let p = self.t[x as usize] * kim;
                if p == 5 || p == if i < 4 { 4 } else { 3 } || (ilk && p == 6) {
                    return true;
                }
                if p != 0 {
                    break;
                }
                ilk = false;
            }
        }
        false
    }

    fn sah_yeri(&self, kim: i8) -> u8 {
        self.t.iter().position(|&p| p == 6 * kim).unwrap_or(0) as u8
    }
    /// Sırası gelenin şahı tehdit altındaysa yeri.
    pub fn sah(&self) -> Option<u8> {
        let k = self.sah_yeri(self.taraf());
        self.saldiri(k, -self.taraf()).then_some(k)
    }

    fn sozde(&self) -> Vec<Hamle> {
        let mut l = Vec::with_capacity(48);
        let kim = self.taraf();
        for n in 0..64u8 {
            let p = self.t[n as usize] * kim;
            if p <= 0 {
                continue;
            }
            let mut ekle = |v: u8| l.push(Hamle { n, v, t: 0 });
            match p {
                1 => {
                    let mut piyon = |v: u8| {
                        if !(8..56).contains(&v) {
                            l.extend([5, 4, 3, 2].map(|t| Hamle { n, v, t }));
                        } else {
                            l.push(Hamle { n, v, t: 0 });
                        }
                    };
                    let Some(on) = kay(n, (-kim, 0)) else {
                        continue;
                    };
                    if self.t[on as usize] == 0 {
                        piyon(on);
                        let ilk = n / 8 == if kim > 0 { 6 } else { 1 };
                        if let Some(iki) = kay(on, (-kim, 0)).filter(|_| ilk) {
                            if self.t[iki as usize] == 0 {
                                piyon(iki);
                            }
                        }
                    }
                    for x in [-1, 1] {
                        if let Some(v) = kay(n, (-kim, x)) {
                            if self.t[v as usize] * kim < 0 || self.gecer == Some(v) {
                                piyon(v);
                            }
                        }
                    }
                }
                2 => AT
                    .iter()
                    .filter_map(|y| kay(n, *y))
                    .filter(|v| self.t[*v as usize] * kim <= 0)
                    .for_each(ekle),
                6 => {
                    YON.iter()
                        .filter_map(|y| kay(n, *y))
                        .filter(|v| self.t[*v as usize] * kim <= 0)
                        .for_each(&mut ekle);
                    let (kisa, uzun) = if kim > 0 { (1, 2) } else { (4, 8) };
                    let bos = |l: &[u8]| l.iter().all(|k| self.t[*k as usize] == 0);
                    let guvenli = |l: &[u8]| l.iter().all(|k| !self.saldiri(*k, -kim));
                    if self.rok & kisa != 0 && bos(&[n + 1, n + 2]) && guvenli(&[n, n + 1, n + 2]) {
                        ekle(n + 2);
                    }
                    if self.rok & uzun != 0
                        && bos(&[n - 1, n - 2, n - 3])
                        && guvenli(&[n, n - 1, n - 2])
                    {
                        ekle(n - 2);
                    }
                }
                _ => {
                    let yonler = match p {
                        3 => &YON[4..],
                        4 => &YON[..4],
                        _ => &YON[..],
                    };
                    for y in yonler {
                        let mut x = n;
                        while let Some(v) = kay(x, *y) {
                            let q = self.t[v as usize] * kim;
                            if q <= 0 {
                                ekle(v);
                            }
                            if q != 0 {
                                break;
                            }
                            x = v;
                        }
                    }
                }
            }
        }
        l
    }

    /// Bu hamleyle alınan taşın yeri (geçerken almada gidilen kare değildir).
    pub fn alinan(&self, h: &Hamle) -> Option<u8> {
        if self.t[h.v as usize] != 0 {
            return Some(h.v);
        }
        (self.t[h.n as usize].abs() == 1 && self.gecer == Some(h.v))
            .then(|| (h.n / 8) * 8 + h.v % 8)
    }

    /// Mat edebilecek taşı var mı (süresi biten rakibe karşı).
    pub fn matlayabilir(&self, beyaz: bool) -> bool {
        let kim = if beyaz { 1 } else { -1 };
        let mut hafif = 0;
        for p in self.t.iter().map(|p| p * kim) {
            match p {
                1 | 4 | 5 => return true,
                2 | 3 => hafif += 1,
                _ => {}
            }
        }
        hafif > 1
    }

    fn malzeme_yok(&self) -> bool {
        let mut filler = [false; 2];
        let mut hafif = 0;
        let mut at = false;
        for (k, p) in self.t.iter().enumerate() {
            match p.abs() {
                1 | 4 | 5 => return false,
                2 => {
                    at = true;
                    hafif += 1;
                }
                3 => {
                    filler[(k / 8 + k % 8) % 2] = true;
                    hafif += 1;
                }
                _ => {}
            }
        }
        hafif < 2 || (!at && !(filler[0] && filler[1]))
    }

    pub fn elli_hamle(&self) -> bool {
        self.yarim >= 100
    }

    /// Türkçe hamle yazımı: "Af3", "exd5", "O-O", "e8=V+", "Kad1", "Vh5#".
    pub fn yaz(&self, h: &Hamle) -> String {
        let p = self.t[h.n as usize].unsigned_abs() as usize;
        let mut s = String::new();
        if p == 6 && h.n.abs_diff(h.v) == 2 {
            s += if h.v > h.n { "O-O" } else { "O-O-O" };
        } else {
            let ad = kare_adi(h.n);
            s += TR[p];
            if p == 1 {
                if self.alinan(h).is_some() {
                    s += &ad[..1];
                }
            } else {
                // Aynı kareye aynı taştan başkası da gidebiliyorsa hangisi olduğu yazılır.
                let l: Vec<u8> = self
                    .yasal()
                    .iter()
                    .filter(|x| {
                        x.v == h.v && x.n != h.n && self.t[x.n as usize] == self.t[h.n as usize]
                    })
                    .map(|x| x.n)
                    .collect();
                if !l.is_empty() {
                    if l.iter().all(|n| n % 8 != h.n % 8) {
                        s += &ad[..1];
                    } else if l.iter().all(|n| n / 8 != h.n / 8) {
                        s += &ad[1..];
                    } else {
                        s += &ad;
                    }
                }
            }
            if self.alinan(h).is_some() {
                s.push('x');
            }
            s += &kare_adi(h.v);
            if h.t > 0 {
                s.push('=');
                s += TR[h.t as usize];
            }
        }
        let y = self.oyna(h);
        if y.sah().is_some() {
            s.push(if y.yasal().is_empty() { '#' } else { '+' });
        }
        s
    }
}

impl Kural for Tahta {
    type H = Hamle;

    fn yasal(&self) -> Vec<Hamle> {
        let kim = self.taraf();
        let mut l = self.sozde();
        l.retain(|h| {
            let y = self.oyna(h);
            !y.saldiri(y.sah_yeri(kim), -kim)
        });
        l
    }

    fn oyna(&self, h: &Hamle) -> Tahta {
        let mut y = self.clone();
        let kim = self.taraf();
        let p = self.t[h.n as usize];
        let alinan = self.alinan(h);
        if let Some(a) = alinan {
            y.t[a as usize] = 0;
        }
        y.t[h.n as usize] = 0;
        y.t[h.v as usize] = if h.t > 0 { h.t as i8 * kim } else { p };
        if p.abs() == 6 && h.n.abs_diff(h.v) == 2 {
            let (kale, yeri) = if h.v > h.n {
                (h.v + 1, h.v - 1)
            } else {
                (h.v - 2, h.v + 1)
            };
            y.t[kale as usize] = 0;
            y.t[yeri as usize] = 4 * kim;
        }
        for (k, hak) in [(60, 3), (63, 1), (56, 2), (4, 12), (7, 4), (0, 8)] {
            if h.n == k || h.v == k {
                y.rok &= !hak;
            }
        }
        y.gecer = None;
        if p.abs() == 1 && h.n.abs_diff(h.v) == 16 {
            let alan = [-1, 1]
                .iter()
                .filter_map(|x| kay(h.v, (0, *x)))
                .any(|k| self.t[k as usize] == -kim);
            if alan {
                y.gecer = Some((h.n + h.v) / 2);
            }
        }
        y.yarim = if p.abs() == 1 || alinan.is_some() {
            0
        } else {
            self.yarim + 1
        };
        y.beyazda = !self.beyazda;
        y
    }

    fn deger(&self) -> i32 {
        let agir: i32 = self
            .t
            .iter()
            .filter(|p| !matches!(p.abs(), 0 | 1 | 6))
            .map(|p| PUAN[p.unsigned_abs() as usize])
            .sum();
        let son = agir < 2_600;
        let mut v = 0;
        let mut fil = [0; 2];
        for (k, &p) in self.t.iter().enumerate() {
            if p == 0 {
                continue;
            }
            let kim = p.signum() as i32;
            // Taşın sahibinin gözünden satır: 0 kendi arka sırası, 7 terfi sırası.
            let r = if p > 0 { 7 - k / 8 } else { k / 8 } as i32;
            let c = (k % 8) as i32;
            // Merkeze yakınlık: 0 kenar … 6 orta.
            let orta = r.min(7 - r) + c.min(7 - c);
            let yan = c.min(7 - c);
            let x = match p.abs() {
                1 => {
                    let mut x = r * 3 + if yan >= 2 { r * 4 } else { 0 };
                    let on = |f: i32| {
                        (0..8).any(|s| {
                            let kr = if p > 0 { 7 - s } else { s };
                            s > r && (0..8).contains(&f) && self.t[(kr * 8 + f) as usize] == -p
                        })
                    };
                    if !on(c - 1) && !on(c) && !on(c + 1) {
                        x += r * r * if son { 5 } else { 2 };
                    }
                    x
                }
                2 => orta * 9 - 24 - if r == 0 { 12 } else { 0 },
                3 => {
                    fil[usize::from(p < 0)] += 1;
                    orta * 5 - 8 - if r == 0 { 12 } else { 0 }
                }
                4 => yan * 3 + if r == 6 { 22 } else { 0 },
                5 => orta * 2,
                _ if son => orta * 10,
                _ => {
                    // Oyunun başında şah köşede, piyonlarının arkasında durur.
                    let siper = [-1, 0, 1]
                        .iter()
                        .filter_map(|x| kay(k as u8, (-p.signum(), *x)))
                        .filter(|k| self.t[*k as usize] == p.signum())
                        .count() as i32;
                    siper * 14 - r * 26
                        + if r == 0 && !(2..=5).contains(&c) {
                            26
                        } else {
                            0
                        }
                }
            };
            v += kim * (PUAN[p.unsigned_abs() as usize] + x);
        }
        v += 30 * (i32::from(fil[0] > 1) - i32::from(fil[1] > 1));
        v * self.taraf() as i32
    }

    fn vurus(&self, h: &Hamle) -> i32 {
        let a = self
            .alinan(h)
            .map_or(0, |k| PUAN[self.t[k as usize].unsigned_abs() as usize]);
        if a == 0 && h.t == 0 {
            return 0;
        }
        // En değerli taşı en değersizle almak önce denenir.
        a * 10 + PUAN[h.t as usize] * 10 + 1_000
            - PUAN[self.t[h.n as usize].unsigned_abs() as usize]
    }

    fn zorda(&self) -> bool {
        self.sah().is_some()
    }
    fn hamlesiz_kaybeder(&self) -> bool {
        self.sah().is_some()
    }
    fn berabere(&self) -> bool {
        self.yarim >= 100 || self.malzeme_yok()
    }
    fn imza(&self) -> u64 {
        let ek = [u8::from(self.beyazda), self.rok, self.gecer.unwrap_or(64)];
        karma(self.t.iter().map(|p| *p as u8).chain(ek))
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::tahta_ara::sec;

    fn say(t: &Tahta, d: u32) -> u64 {
        let l = t.yasal();
        if d == 1 {
            return l.len() as u64;
        }
        l.iter().map(|h| say(&t.oyna(h), d - 1)).sum()
    }

    /// Bilinen konumlarda n hamle sonraki dizi sayısı (herkesçe bilinen perft değerleri).
    #[test]
    fn hamle_sayilari() {
        for (fen, d, n) in [
            (BAS, 3, 8_902),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                97_862,
            ),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4, 43_238),
            (
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                3,
                9_467,
            ),
            (
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                3,
                62_379,
            ),
        ] {
            assert_eq!(say(&Tahta::oku(fen).unwrap(), d), n, "{fen}");
        }
    }

    fn oyna(t: &Tahta, s: &str) -> Tahta {
        let h = t.yasal().into_iter().find(|h| t.yaz(h) == s);
        t.oyna(&h.unwrap_or_else(|| {
            let l: Vec<String> = t.yasal().iter().map(|h| t.yaz(h)).collect();
            panic!("{s} yok: {l:?}")
        }))
    }

    #[test]
    fn yazim_ve_mat() {
        let mut t = Tahta::oku(BAS).unwrap();
        for s in ["e4", "e5", "Fc4", "Ac6", "Vh5", "Af6", "Vxf7#"] {
            t = oyna(&t, s);
        }
        assert!(t.yasal().is_empty() && t.sah().is_some());
        // Kayıt gidip gelince konum aynı.
        let y: Tahta = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!((y.imza(), y.yarim), (t.imza(), t.yarim));
        // Geçerken alma ve rok.
        let mut t = Tahta::oku(BAS).unwrap();
        for s in [
            "e4", "a6", "e5", "d5", "exd6", "Af6", "Af3", "g6", "Fe2", "Fg7", "O-O", "O-O",
        ] {
            t = oyna(&t, s);
        }
        assert_eq!(&t.harfler()[56..], "RNBQ.RK.");
        assert_eq!(&t.harfler()[..8], "rnbq.rk.");
        // Aynı kareye giden iki at ayırt edilir.
        let t = Tahta::oku("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1").unwrap();
        assert!(t.yasal().iter().any(|h| t.yaz(h) == "Abd2"));
        // Pat.
        let t = Tahta::oku("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert!(t.yasal().is_empty() && !t.hamlesiz_kaybeder());
    }

    #[test]
    fn yetersiz_malzeme() {
        for (f, b) in [
            ("8/8/4k3/8/8/3K4/8/8 w - - 0 1", true),
            ("8/8/4k3/8/8/3KN3/8/8 w - - 0 1", true),
            ("8/8/4k3/8/8/3KP3/8/8 w - - 0 1", false),
            ("8/8/4kb2/8/8/3KN3/8/8 w - - 0 1", false),
        ] {
            assert_eq!(Tahta::oku(f).unwrap().berabere(), b, "{f}");
        }
    }

    #[test]
    fn bilgisayar_mati_gorur() {
        // Tek hamlede mat (arka sıra) ve bedava vezir.
        let t = Tahta::oku("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        assert_eq!(t.yaz(&sec(&t, 2, &[]).unwrap()), "Kd8#");
        let t = Tahta::oku("rnb1kbnr/pppp1ppp/8/4p3/4P1q1/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 1");
        let t = t.unwrap();
        assert_ne!(t.yaz(&sec(&t, 1, &[]).unwrap()), "Şe2");
        // İki hamlede mat.
        let t = Tahta::oku("7k/8/8/8/8/8/R7/1R5K w - - 0 1").unwrap();
        let y = t.oyna(&sec(&t, 2, &[]).unwrap());
        let z = y.oyna(&y.yasal()[0]);
        let son = z.oyna(&sec(&z, 2, &[]).unwrap());
        assert!(son.yasal().is_empty() && son.sah().is_some());
    }
}
