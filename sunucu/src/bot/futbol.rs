// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Süper Lig, Türk takımlarının Avrupa maçları ve Milli Takım bildirimleri (ESPN'in herkese açık skor verisi; anahtar gerekmez). Adında "futbol", "süper-lig",
//! ya da "maç-sonuç" geçen yazı kanalına:
//!
//! - **Maç başladı** (kısa kart), **GOL!** ve **kırmızı kart** (canlı, 2 dakikada bir bakılır),
//! - **Maç sonu**: yeşil saha zeminli skor kartı (iki takımın logosu, skor, golcüler, stat).
//!
//! `/futbol takım` ile yalnız seçilen takımların maçları bildirilir (boşsa hepsi). `/futbol fikstür` sıradaki
//! maç günlerini (saatler herkesin kendi saatiyle), `/futbol puan` logolu puan tablosunu gösterir.

use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::duyuru::al;
use super::lfg::gizli;
use super::Bot;
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};
use std::sync::Arc;

const LIG: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer/tur.1";
const KOK: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer";
/// Bakılan turnuvalar: (ESPN kodu, görünen ad). İlki dışındakilerde yalnız Süper Lig takımlarının ve
/// Türkiye'nin maçları.
const TURNUVALAR: [(&str, &str); 9] = [
    ("tur.1", "Trendyol Süper Lig"),
    ("uefa.champions", "Şampiyonlar Ligi"),
    ("uefa.europa", "Avrupa Ligi"),
    ("uefa.europa.conf", "Konferans Ligi"),
    ("uefa.euroq", "EURO elemeleri"),
    ("uefa.nations", "Uluslar Ligi"),
    ("fifa.friendly", "Hazırlık maçı"),
    ("fifa.worldq.uefa", "Dünya Kupası elemeleri"),
    ("fifa.world", "Dünya Kupası"),
];
const TURKIYE: (&str, &str) = ("465", "Türkiye");
const TABLO: &str = "https://site.api.espn.com/apis/v2/sports/soccer/tur.1/standings";
pub const TAKIM_TABLOSU: &str =
    "CREATE TABLE IF NOT EXISTS bot_futbol_takim (sunucu TEXT NOT NULL, takim TEXT NOT NULL, ad TEXT NOT NULL, PRIMARY KEY (sunucu, takim));";

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let ad = ad.to_lowercase();
    tur == 0
        && [
            "futbol",
            "süper-lig",
            "super-lig",
            "süperlig",
            "superlig",
            "maç-sonuç",
            "mac-sonuc",
            "spor",
        ]
        .iter()
        .any(|x| ad.contains(x))
}

/// ESPN'in İngilizce yazdığı takım ve ülke adları → Türkçe (uygulamayla ortak liste).
pub fn turkce(ad: &str) -> String {
    include_str!("../../../src-tauri/assets/takim-adlari.txt")
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(e, _)| *e == ad)
        .map(|(_, y)| y.to_string())
        .unwrap_or_else(|| ad.to_string())
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Takim {
    pub id: String,
    pub ad: String,
    pub logo: Option<String>,
    pub skor: i64,
    pub renk: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OlayTuru {
    Gol,
    Kirmizi,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Olay {
    pub tur: OlayTuru,
    pub dakika: String,
    pub takim: String,
    pub oyuncu: String,
    pub kendi: bool,
    pub penalti: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hal {
    Once,
    Canli,
    Bitti,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mac {
    pub id: String,
    pub zaman: i64,
    pub hal: Hal,
    pub dakika: String,
    pub ev: Takim,
    pub dep: Takim,
    pub olaylar: Vec<Olay>,
    pub stat: Option<String>,
    /// Turnuvanın adı.
    pub lig: &'static str,
}

impl Mac {
    pub fn baslik(&self) -> String {
        format!(
            "{} {} – {} {}",
            self.ev.ad, self.ev.skor, self.dep.skor, self.dep.ad
        )
    }
    fn takim(&self, id: &str) -> &Takim {
        if self.dep.id == id {
            &self.dep
        } else {
            &self.ev
        }
    }
}

/// "2026-12-21T17:00Z" → unix ms.
fn zaman(s: &str) -> i64 {
    let s = if s.len() == 17 {
        format!("{}:00Z", &s[..16])
    } else {
        s.to_string()
    };
    super::kayit::unix(&s).unwrap_or(0) * 1000
}

pub fn maclar(v: &Value) -> Vec<Mac> {
    let mut v2 = Vec::new();
    for e in v["events"].as_array().into_iter().flatten() {
        let c = &e["competitions"][0];
        let takim = |yer: &str| {
            let t = c["competitors"]
                .as_array()?
                .iter()
                .find(|t| t["homeAway"] == yer)?;
            Some(Takim {
                id: t["team"]["id"].as_str()?.to_string(),
                ad: turkce(t["team"]["displayName"].as_str().unwrap_or("?")),
                logo: t["team"]["logo"].as_str().map(String::from),
                skor: t["score"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0),
                renk: t["team"]["color"]
                    .as_str()
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .unwrap_or(0x2E7D32),
            })
        };
        let (Some(ev), Some(dep), Some(id)) = (takim("home"), takim("away"), e["id"].as_str())
        else {
            continue;
        };
        let durum = &c["status"]["type"];
        let hal = match durum["state"].as_str() {
            Some("in") => Hal::Canli,
            Some("post") => Hal::Bitti,
            _ => Hal::Once,
        };
        let olaylar = c["details"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| {
                let metin = x["type"]["text"].as_str().unwrap_or("");
                let tur = if x["scoringPlay"].as_bool() == Some(true) {
                    OlayTuru::Gol
                } else if x["redCard"].as_bool() == Some(true) || metin.contains("Red Card") {
                    OlayTuru::Kirmizi
                } else {
                    return None;
                };
                Some(Olay {
                    tur,
                    dakika: x["clock"]["displayValue"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    takim: x["team"]["id"].as_str().unwrap_or("").to_string(),
                    oyuncu: x["athletesInvolved"][0]["displayName"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    kendi: x["ownGoal"].as_bool().unwrap_or(false),
                    penalti: x["penaltyKick"].as_bool().unwrap_or(false),
                })
            })
            .collect();
        v2.push(Mac {
            id: id.to_string(),
            zaman: zaman(e["date"].as_str().unwrap_or("")),
            hal,
            dakika: c["status"]["displayClock"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            ev,
            dep,
            olaylar,
            stat: c["venue"]["fullName"].as_str().map(String::from),
            lig: TURNUVALAR[0].1,
        });
    }
    v2
}

fn rgb(r: u32) -> [u8; 3] {
    [(r >> 16) as u8, (r >> 8) as u8, r as u8]
}

/// Yeşil saha zemini: degrade, biçilmiş çim şeritleri, orta çizgi ve orta yuvarlak.
fn saha(gen: u32, yuk: u32) -> RgbaImage {
    let mut t = RgbaImage::from_pixel(gen, yuk, Rgba([0, 0, 0, 0]));
    let serit = gen / 12;
    let zemin = RgbaImage::from_fn(gen, yuk, |x, y| {
        let o = y as f32 / yuk as f32;
        let acik = if (x / serit.max(1)).is_multiple_of(2) {
            1.0
        } else {
            0.93
        };
        let k = |a: f32, b: f32| ((a * (1.0 - o) + b * o) * acik) as u8;
        Rgba([k(30.0, 14.0), k(104.0, 58.0), k(62.0, 34.0), 255])
    });
    cizim::kutu(&mut t, 0, 0, gen, yuk, 28.0, &|x, y| *zemin.get_pixel(x, y));
    // Çizgiler (soluk beyaz).
    let cizgi = Rgba([255, 255, 255, 34]);
    let (mx, my) = (gen as f32 / 2.0, yuk as f32 / 2.0 + 10.0);
    for y in 0..yuk {
        for x in 0..gen {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((fx - mx).powi(2) + (fy - my).powi(2)).sqrt();
            let mut a = (1.5 - (d - 92.0).abs()).clamp(0.0, 1.0);
            a = a.max((1.5 - (fx - mx).abs()).clamp(0.0, 1.0));
            if a > 0.0 && t.get_pixel(x, y)[3] == 255 {
                let p = t.get_pixel_mut(x, y);
                *p = cizim::karistir(*p, cizgi, a);
            }
        }
    }
    t
}

/// Skor kartı resmi. `etiket` üstteki şerit ("MAÇ SONU", "GOL!"), `alt` alttaki satır, `vurgu` gol atan takım.
/// Türkçe büyük harf (i → İ).
fn buyuk(s: &str) -> String {
    s.replace('i', "İ").to_uppercase()
}

pub fn mac_resmi(
    m: &Mac,
    etiket: &str,
    alt: &str,
    vurgu: Option<&str>,
    logolar: [Option<RgbaImage>; 2],
) -> Vec<u8> {
    let (gen, yuk) = (960u32, 380u32);
    let mut t = saha(gen, yuk);
    // Üst şerit.
    let et = format!("{}  ·  {etiket}", buyuk(m.lig));
    let eg = cizim::genislik(&et, Yazi::Yari, 18.0) as u32 + 40;
    cizim::kutu_renk(
        &mut t,
        ((gen - eg) / 2) as i64,
        22,
        eg,
        38,
        19.0,
        Rgba([0, 0, 0, 120]),
    );
    cizim::yaz_orta(&mut t, &et, gen as f32 / 2.0, 48.0, Yazi::Yari, 18.0, ALTIN);
    // Logolar: beyaz yuvarlak zemin üstünde; gol atan takımın zemini altın halkalı.
    let disk = 176u32;
    for (i, (takim, logo)) in [(&m.ev, &logolar[0]), (&m.dep, &logolar[1])]
        .into_iter()
        .enumerate()
    {
        let ox = if i == 0 { 90 } else { gen - 90 - disk };
        let oy = 92u32;
        let orta = (ox + disk / 2) as f32;
        if vurgu == Some(takim.id.as_str()) {
            cizim::kutu_renk(
                &mut t,
                ox as i64 - 6,
                oy as i64 - 6,
                disk + 12,
                disk + 12,
                (disk + 12) as f32 / 2.0,
                ALTIN,
            );
        }
        cizim::kutu_renk(
            &mut t,
            ox as i64,
            oy as i64,
            disk,
            disk,
            disk as f32 / 2.0,
            Rgba([250, 250, 248, 245]),
        );
        match logo {
            Some(l) => {
                cizim::yapistir_sigdir(&mut t, l, (ox + 28) as i64, (oy + 28) as i64, disk - 56)
            }
            None => {
                let harf: String = takim.ad.chars().take(2).collect::<String>().to_uppercase();
                let c = rgb(takim.renk);
                cizim::yaz_orta(
                    &mut t,
                    &harf,
                    orta,
                    (oy + disk / 2 + 20) as f32,
                    Yazi::Kalin,
                    56.0,
                    Rgba([c[0], c[1], c[2], 255]),
                );
            }
        }
        let ad = cizim::sigdir(&takim.ad, Yazi::Kalin, 26.0, 280.0);
        cizim::yaz_golgeli(
            &mut t,
            &ad,
            orta,
            (oy + disk + 44) as f32,
            Yazi::Kalin,
            26.0,
            BEYAZ,
        );
    }
    // Skor.
    let skor = format!("{}  –  {}", m.ev.skor, m.dep.skor);
    cizim::yaz_golgeli(
        &mut t,
        &skor,
        gen as f32 / 2.0,
        218.0,
        Yazi::Kalin,
        104.0,
        BEYAZ,
    );
    let saat = match m.hal {
        Hal::Bitti => "MS".to_string(),
        Hal::Canli => m.dakika.clone(),
        Hal::Once => String::new(),
    };
    if !saat.is_empty() {
        cizim::yaz_orta(
            &mut t,
            &saat,
            gen as f32 / 2.0,
            262.0,
            Yazi::Yari,
            24.0,
            Rgba([0xDC, 0xF0, 0xE2, 230]),
        );
    }
    if !alt.is_empty() {
        let a = cizim::sigdir(alt, Yazi::Yari, 22.0, gen as f32 - 80.0);
        cizim::yaz_golgeli(&mut t, &a, gen as f32 / 2.0, 350.0, Yazi::Yari, 22.0, ALTIN);
    }
    cizim::png(t)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sira {
    /// Takımın ESPN kimliği.
    pub id: String,
    pub sira: i64,
    pub ad: String,
    pub logo: Option<String>,
    pub o: i64,
    pub g: i64,
    pub b: i64,
    pub m: i64,
    pub av: String,
    pub p: i64,
    pub renk: Option<u32>,
}

pub fn puan_durumu(v: &Value) -> Vec<Sira> {
    let mut s: Vec<Sira> = v["children"][0]["standings"]["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let st = |ad: &str| {
                e["stats"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|x| x["name"] == ad)
                    .and_then(|x| x["displayValue"].as_str())
                    .unwrap_or("0")
                    .to_string()
            };
            let n = |ad: &str| st(ad).parse::<i64>().unwrap_or(0);
            Sira {
                id: e["team"]["id"].as_str().unwrap_or("").to_string(),
                sira: n("rank"),
                ad: turkce(e["team"]["displayName"].as_str().unwrap_or("?")),
                logo: e["team"]["logos"][0]["href"].as_str().map(String::from),
                o: n("gamesPlayed"),
                g: n("wins"),
                b: n("ties"),
                m: n("losses"),
                av: st("pointDifferential"),
                p: n("points"),
                renk: e["note"]["color"]
                    .as_str()
                    .and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()),
            }
        })
        .collect();
    s.sort_by_key(|x| x.sira);
    s
}

/// Logolu puan tablosu resmi.
pub fn puan_resmi(s: &[Sira], logolar: &[Option<RgbaImage>]) -> Vec<u8> {
    let (gen, satir, ust) = (820u32, 40u32, 112u32);
    let yuk = ust + satir * s.len() as u32 + 24;
    let mut t = RgbaImage::from_pixel(gen, yuk, Rgba([0, 0, 0, 0]));
    let zemin = cizim::degrade(gen, yuk, [0x1C, 0x3B, 0x2A], [0x15, 0x17, 0x1A]);
    cizim::kutu(&mut t, 0, 0, gen, yuk, 26.0, &|x, y| *zemin.get_pixel(x, y));
    cizim::kutu_renk(
        &mut t,
        24,
        0,
        gen - 48,
        3,
        1.5,
        Rgba([0xE3, 0xC2, 0x70, 200]),
    );
    cizim::yaz(
        &mut t,
        "Trendyol Süper Lig",
        28.0,
        50.0,
        Yazi::Kalin,
        28.0,
        ALTIN,
    );
    cizim::yaz(&mut t, "Puan durumu", 30.0, 78.0, Yazi::Yari, 17.0, SOLUK);
    let sutunlar: [(&str, f32); 6] = [
        ("O", 520.0),
        ("G", 572.0),
        ("B", 624.0),
        ("M", 676.0),
        ("AV", 734.0),
        ("P", 790.0),
    ];
    for (b, x) in sutunlar {
        let g = cizim::genislik(b, Yazi::Yari, 15.0);
        cizim::yaz(&mut t, b, x - g, 102.0, Yazi::Yari, 15.0, SOLUK);
    }
    for (i, r) in s.iter().enumerate() {
        let y = ust + i as u32 * satir;
        if i % 2 == 0 {
            cizim::kutu_renk(
                &mut t,
                16,
                y as i64,
                gen - 32,
                satir,
                10.0,
                Rgba([255, 255, 255, 10]),
            );
        }
        if let Some(c) = r.renk {
            let c = rgb(c);
            cizim::kutu_renk(
                &mut t,
                16,
                y as i64 + 6,
                5,
                satir - 12,
                2.5,
                Rgba([c[0], c[1], c[2], 255]),
            );
        }
        let taban = (y + 27) as f32;
        let sira = r.sira.to_string();
        let g = cizim::genislik(&sira, Yazi::Kalin, 17.0);
        cizim::yaz(&mut t, &sira, 52.0 - g, taban, Yazi::Kalin, 17.0, BEYAZ);
        if let Some(Some(l)) = logolar.get(i) {
            cizim::yapistir_sigdir(&mut t, l, 66, y as i64 + 6, 28);
        }
        let ad = cizim::sigdir(&r.ad, Yazi::Yari, 18.0, 380.0);
        cizim::yaz(&mut t, &ad, 106.0, taban, Yazi::Yari, 18.0, BEYAZ);
        let degerler = [
            r.o.to_string(),
            r.g.to_string(),
            r.b.to_string(),
            r.m.to_string(),
            r.av.clone(),
            r.p.to_string(),
        ];
        for ((_, x), d) in sutunlar.iter().zip(degerler.iter()) {
            let kalin = d == &r.p.to_string() && *x == 790.0;
            let y2 = if kalin { Yazi::Kalin } else { Yazi::Yari };
            let g = cizim::genislik(d, y2, 17.0);
            cizim::yaz(
                &mut t,
                d,
                x - g,
                taban,
                y2,
                17.0,
                if kalin { ALTIN } else { BEYAZ },
            );
        }
    }
    cizim::png(t)
}

/// Türkiye saatiyle "Cmt 27 Ara".
fn gun_adi(ms: i64) -> String {
    let tr = ms + 3 * 3_600_000;
    let gun = tr.div_euclid(86_400_000);
    let haftanin = ((gun + 4).rem_euclid(7)) as usize; // 1970-01-01 Perşembe
    let iso = super::kayit::iso(tr);
    let ay: usize = iso[5..7].parse().unwrap_or(1);
    const G: [&str; 7] = ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"];
    const A: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    format!(
        "{} {} {}",
        G[haftanin],
        iso[8..10].trim_start_matches('0'),
        A[ay - 1]
    )
}

/// Türkiye saatiyle "20261221".
fn tarih(ms: i64) -> String {
    super::kayit::iso(ms + 3 * 3_600_000)[..10].replace('-', "")
}

pub fn komut() -> Value {
    json!({
        "name": "futbol",
        "type": 1,
        "description": "Süper Lig, Avrupa ve Milli Takım: fikstür, puan durumu, takip",
        "contexts": [0],
        "options": [
            { "type": 1, "name": "fikstür", "description": "Sıradaki maçlar (saatler kendi saatinizle)" },
            { "type": 1, "name": "puan", "description": "Puan durumu" },
            { "type": 1, "name": "takım", "description": "Yalnız seçtiğiniz takımların maçları bildirilsin (yeniden yazınca çıkar)", "options": [
                { "type": 3, "name": "ad", "description": "Takım adı (boş bırakırsanız liste)", "required": false, "max_length": 40 } ] },
        ],
    })
}

fn sade(s: &str) -> String {
    s.to_lowercase()
        .replace('ı', "i")
        .replace("i\u{307}", "i")
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

impl Bot {
    fn futbol_kanallari(&self) -> Vec<(String, String)> {
        let d = self.durum();
        let mut m: std::collections::HashMap<&str, &str> = Default::default();
        for (id, k) in &d.kanallar {
            if kanal_mi(&k.ad, k.tur) {
                let e = m.entry(k.sunucu.as_str()).or_insert(id.as_str());
                if id.as_str() < *e {
                    *e = id.as_str();
                }
            }
        }
        m.into_iter()
            .map(|(s, k)| (s.to_string(), k.to_string()))
            .collect()
    }

    fn futbol_takipte(&self, sunucu: &str) -> Vec<(String, String)> {
        let db = self.s.db();
        let Ok(mut q) =
            db.0.prepare("SELECT takim, ad FROM bot_futbol_takim WHERE sunucu = ?1 ORDER BY ad")
        else {
            return Vec::new();
        };
        q.query_map([sunucu], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|x| x.flatten().collect())
            .unwrap_or_default()
    }

    fn takim_logosu(&self, t: &Takim) -> Option<RgbaImage> {
        t.logo.as_deref().and_then(cizim::resim_indir)
    }

    fn mac_gonder(
        &self,
        kanallar: &[(String, String)],
        m: &Mac,
        govde: Value,
        png: Option<Vec<u8>>,
    ) {
        let png = png.map(Arc::new);
        for (sunucu, kanal) in kanallar {
            let takip = self.futbol_takipte(sunucu);
            if !takip.is_empty()
                && !takip
                    .iter()
                    .any(|(id, _)| *id == m.ev.id || *id == m.dep.id)
            {
                continue;
            }
            let r = self.rest.duyur(
                kanal,
                govde.clone(),
                png.clone().map(|p| ("mac.png", p)),
                std::time::Duration::from_secs(3600),
            );
            if let Err(e) = r {
                eprintln!("[bot] Futbol bildirimi gönderilemedi: {e}");
            }
        }
    }

    /// Süper Lig takımlarının ve Türkiye'nin ESPN kimlikleri (günde bir tazelenir).
    fn bizim_takimlar(&self) -> Vec<String> {
        static ELDE: std::sync::Mutex<(i64, Vec<String>)> = std::sync::Mutex::new((0, Vec::new()));
        let simdi = crate::db::simdi();
        {
            let e = ELDE.lock().unwrap_or_else(|e| e.into_inner());
            if simdi - e.0 < 24 * 3_600_000 {
                return e.1.clone();
            }
        }
        let mut l: Vec<String> = al(TABLO)
            .map(|v| puan_durumu(&v))
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.id)
            .collect();
        let tamam = !l.is_empty();
        l.push(TURKIYE.0.into());
        let mut e = ELDE.lock().unwrap_or_else(|e| e.into_inner());
        // Tablo alınamadıysa on dakika sonra yeniden denenir.
        let an = if tamam {
            simdi
        } else {
            simdi - 24 * 3_600_000 + 600_000
        };
        *e = (an, l.clone());
        l
    }

    /// 2 dakikada bir: Süper Lig. Diğer turnuvalara, bizimkilerden birinin maçı yakınsa ya da oynanıyorsa
    /// yine 2 dakikada bir, değilse 10 dakikada bir bakılır.
    pub(super) fn futbol_tara(&self) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static TUR: AtomicU32 = AtomicU32::new(0);
        static YAKIN: std::sync::Mutex<[bool; TURNUVALAR.len()]> =
            std::sync::Mutex::new([true; TURNUVALAR.len()]);
        let kanallar = self.futbol_kanallari();
        if kanallar.is_empty() {
            return;
        }
        let tur = TUR.fetch_add(1, Ordering::Relaxed);
        let simdi = crate::db::simdi();
        for (i, (kod, ad)) in TURNUVALAR.iter().enumerate() {
            let sik = i == 0 || YAKIN.lock().unwrap_or_else(|e| e.into_inner())[i];
            if !sik && !tur.is_multiple_of(5) {
                continue;
            }
            // Gece yarısını geçen maç yarıda kalmasın: gün Türkiye saatiyle 04.00'te değişir.
            let gun = tarih(simdi - 4 * 3_600_000);
            let Ok(v) = al(&format!("{KOK}/{kod}/scoreboard?dates={gun}")) else {
                continue;
            };
            let mut liste = maclar(&v);
            if i > 0 {
                let bizim = self.bizim_takimlar();
                liste.retain(|m| bizim.contains(&m.ev.id) || bizim.contains(&m.dep.id));
            }
            for m in &mut liste {
                m.lig = ad;
            }
            YAKIN.lock().unwrap_or_else(|e| e.into_inner())[i] = liste.iter().any(|m| {
                m.hal == Hal::Canli
                    || (m.zaman - 12 * 60_000..m.zaman + 4 * 3_600_000).contains(&simdi)
            });
            self.maclari_bildir(&kanallar, &liste, if i == 0 { "fb:" } else { "fb2:" });
        }
    }

    fn maclari_bildir(&self, kanallar: &[(String, String)], liste: &[Mac], onek: &str) {
        // İlk bakışta bugünün olayları yağmasın.
        let ilk = self.ilk_bakis(onek);
        for m in liste {
            let mut yeni = Vec::new();
            let anahtar = |k: String| {
                let var = self.goruldu(&k);
                if !var {
                    self.gor(&k);
                }
                !var && !ilk
            };
            if m.hal != Hal::Once && anahtar(format!("{onek}bas:{}", m.id)) {
                yeni.push(0usize);
            }
            for (i, o) in m.olaylar.iter().enumerate() {
                if anahtar(format!(
                    "{onek}o:{}:{}:{}:{}",
                    m.id, o.takim, o.dakika, o.oyuncu
                )) {
                    yeni.push(i + 1);
                }
            }
            let bitti = m.hal == Hal::Bitti && anahtar(format!("{onek}son:{}", m.id));
            for n in yeni {
                if n == 0 {
                    // Maç başladı: kısa kart.
                    let g = json!({ "embeds": [{ "color": 0x2E7D32,
                        "author": { "name": format!("{} · Maç başladı", m.lig) },
                        "title": format!("🟢 {} – {}", m.ev.ad, m.dep.ad),
                        "footer": { "text": m.stat.clone().unwrap_or_default() } }] });
                    self.mac_gonder(kanallar, m, g, None);
                    continue;
                }
                let o = &m.olaylar[n - 1];
                let takim = m.takim(&o.takim);
                match o.tur {
                    OlayTuru::Gol => {
                        let ek = if o.kendi {
                            " (k.k.)"
                        } else if o.penalti {
                            " (pen.)"
                        } else {
                            ""
                        };
                        let alt = format!("GOL  ·  {}  ·  {}{ek}", o.dakika, o.oyuncu);
                        let png = mac_resmi(
                            m,
                            "GOL!",
                            &alt,
                            Some(&takim.id),
                            [self.takim_logosu(&m.ev), self.takim_logosu(&m.dep)],
                        );
                        let g = json!({
                            "embeds": [{ "color": takim.renk, "title": format!("⚽ GOL! {}", takim.ad),
                                "description": format!("**{}**\n{} {}{ek}", m.baslik(), o.dakika, o.oyuncu),
                                "image": { "url": "attachment://mac.png" } }],
                            "attachments": [{ "id": 0, "filename": "mac.png" }],
                        });
                        self.mac_gonder(kanallar, m, g, Some(png));
                    }
                    OlayTuru::Kirmizi => {
                        let g = json!({ "embeds": [{ "color": 0xD32F2F,
                            "title": format!("🟥 Kırmızı kart · {}", takim.ad),
                            "description": format!("{} {}\n{}", o.dakika, o.oyuncu, m.baslik()) }] });
                        self.mac_gonder(kanallar, m, g, None);
                    }
                }
            }
            if bitti {
                let golcu: Vec<String> = m
                    .olaylar
                    .iter()
                    .filter(|o| o.tur == OlayTuru::Gol)
                    .map(|o| {
                        let ek = if o.kendi {
                            " (k.k.)"
                        } else if o.penalti {
                            " (pen.)"
                        } else {
                            ""
                        };
                        format!(
                            "⚽ {} {}{ek} · {}",
                            o.dakika,
                            o.oyuncu,
                            m.takim(&o.takim).ad
                        )
                    })
                    .collect();
                let kazanan = if m.ev.skor > m.dep.skor {
                    Some(&m.ev)
                } else if m.dep.skor > m.ev.skor {
                    Some(&m.dep)
                } else {
                    None
                };
                let alt = m.stat.clone().unwrap_or_default();
                let png = mac_resmi(
                    m,
                    "MAÇ SONU",
                    &alt,
                    None,
                    [self.takim_logosu(&m.ev), self.takim_logosu(&m.dep)],
                );
                let g = json!({
                    "embeds": [{ "color": kazanan.map(|k| k.renk).unwrap_or(0x8B8D98),
                        "title": format!("🏁 Maç sonu · {}", m.baslik()),
                        "description": if golcu.is_empty() { "Gol yok.".to_string() } else { golcu.join("\n") },
                        "image": { "url": "attachment://mac.png" } }],
                    "attachments": [{ "id": 0, "filename": "mac.png" }],
                });
                self.mac_gonder(kanallar, m, g, Some(png));
            }
        }
        // Bakıldığı işaretlenir: ilk gerçek olay "ilk bakış" sanılıp atlanmasın.
        self.gor(&format!("{onek}+"));
    }

    /// `/futbol …` (önce "düşünüyor", sonra yanıt).
    pub(super) fn futbol_komutu(&self, d: &Value) {
        let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return;
        };
        let alt = &d["data"]["options"][0];
        let sunucu = d["guild_id"].as_str().unwrap_or("");
        if alt["name"] == "takım" {
            let cevap =
                self.futbol_takim(sunucu, alt["options"][0]["value"].as_str().unwrap_or(""));
            let _ = self.rest.iste(
                "POST",
                &format!("/interactions/{id}/{token}/callback"),
                Some(&gizli(&cevap)),
            );
            return;
        }
        let _ = self.rest.iste(
            "POST",
            &format!("/interactions/{id}/{token}/callback"),
            Some(&json!({ "type": 5 })),
        );
        let uyg = self.durum().uygulama.clone();
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        let r = if alt["name"] == "puan" {
            match al(TABLO).map(|v| puan_durumu(&v)) {
                Ok(s) if !s.is_empty() => {
                    let logolar: Vec<Option<RgbaImage>> = s
                        .iter()
                        .map(|r| r.logo.as_deref().and_then(cizim::resim_indir))
                        .collect();
                    let png = puan_resmi(&s, &logolar);
                    let g = json!({ "embeds": [{ "color": 0x2E7D32, "image": { "url": "attachment://puan.png" } }],
                                    "attachments": [{ "id": 0, "filename": "puan.png" }] });
                    self.rest.iste_dosya("PATCH", &yol, &g, "puan.png", &png)
                }
                _ => self.rest.iste(
                    "PATCH",
                    &yol,
                    Some(&json!({ "content": "Puan durumuna şu an ulaşılamadı, efendim." })),
                ),
            }
        } else {
            let g = self.fikstur();
            self.rest.iste("PATCH", &yol, Some(&g))
        };
        if let Err(e) = r {
            eprintln!("[bot] /futbol yanıtı verilemedi: {e}");
        }
    }

    fn futbol_takim(&self, sunucu: &str, ad: &str) -> String {
        if ad.trim().is_empty() {
            let l = self.futbol_takipte(sunucu);
            return if l.is_empty() {
                "Süper Lig'in bütün maçları, Türk takımlarının Avrupa maçları ve Milli Takım bildiriliyor, efendim. Yalnız bazıları için `/futbol takım ad:Galatasaray` ya da `ad:Türkiye`.".into()
            } else {
                format!(
                    "Bildirilen takımlar: {}. Çıkarmak için adını yeniden yazın.",
                    l.iter()
                        .map(|(_, a)| a.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
        }
        let Ok(v) = al(TABLO) else {
            return "Süper Lig verisine şu an ulaşılamadı, efendim.".into();
        };
        let aranan = sade(ad);
        let bulunan = v["children"][0]["standings"]["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|e| {
                let t = &e["team"];
                let ad = turkce(t["displayName"].as_str()?);
                let id = t["id"].as_str()?.to_string();
                (sade(&ad).contains(&aranan)
                    || sade(t["abbreviation"].as_str().unwrap_or("")) == aranan)
                    .then_some((id, ad))
            })
            .or_else(|| {
                ["turkiye", "milli", "millitakim"]
                    .contains(&aranan.as_str())
                    .then(|| (TURKIYE.0.to_string(), TURKIYE.1.to_string()))
            });
        let Some((tid, tad)) = bulunan else {
            return format!("\"{ad}\" adında bir Süper Lig takımı bulamadım, efendim.");
        };
        let db = self.s.db();
        let silindi =
            db.0.execute(
                "DELETE FROM bot_futbol_takim WHERE sunucu = ?1 AND takim = ?2",
                [sunucu, &tid],
            )
            .unwrap_or(0);
        if silindi > 0 {
            return format!("**{tad}** bildirim listesinden çıktı.");
        }
        let _ = db.0.execute(
            "INSERT INTO bot_futbol_takim (sunucu, takim, ad) VALUES (?1, ?2, ?3)",
            [sunucu, &tid, &tad],
        );
        format!("✅ **{tad}** maçları bildirilecek (liste boşken bütün maçlar bildirilir).")
    }

    fn fikstur(&self) -> Value {
        let simdi = crate::db::simdi();
        let takvim: Vec<i64> = al(&format!("{LIG}/scoreboard"))
            .ok()
            .and_then(|v| v["leagues"][0]["calendar"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|x| x.as_str().map(zaman))
            .collect();
        let bugun = tarih(simdi);
        let mut gunler: Vec<String> = takvim
            .into_iter()
            .map(tarih)
            .filter(|g| *g >= bugun)
            .collect();
        gunler.sort();
        gunler.dedup();
        let mut satirlar = Vec::new();
        for g in gunler.iter().take(4) {
            let Ok(v) = al(&format!("{LIG}/scoreboard?dates={g}")) else {
                continue;
            };
            let l = maclar(&v);
            if l.is_empty() {
                continue;
            }
            satirlar.push(format!("\n**{}**", gun_adi(l[0].zaman)));
            for m in l {
                satirlar.push(match m.hal {
                    Hal::Once => format!("<t:{}:t> · {} – {}", m.zaman / 1000, m.ev.ad, m.dep.ad),
                    Hal::Canli => format!("🔴 {} · **{}**", m.dakika, m.baslik()),
                    Hal::Bitti => format!("MS · {}", m.baslik()),
                });
            }
        }
        // Türk takımlarının Avrupa maçları ve Milli Takım: bu ay ve sonraki ay.
        let bizim = self.bizim_takimlar();
        let bu_ay = bugun[..6].to_string();
        let sonraki = tarih(simdi + 31 * 86_400_000)[..6].to_string();
        let mut dis: Vec<Mac> = Vec::new();
        for (kod, ad) in &TURNUVALAR[1..] {
            for ay in [&bu_ay, &sonraki] {
                let Ok(v) = al(&format!("{KOK}/{kod}/scoreboard?dates={ay}&limit=1000")) else {
                    continue;
                };
                for mut m in maclar(&v) {
                    if m.zaman > simdi && (bizim.contains(&m.ev.id) || bizim.contains(&m.dep.id)) {
                        m.lig = ad;
                        dis.push(m);
                    }
                }
            }
        }
        dis.sort_by_key(|m| m.zaman);
        dis.dedup_by(|a, b| a.id == b.id);
        if !dis.is_empty() {
            satirlar.push("\n**Avrupa ve Milli Takım**".into());
            for m in dis.iter().take(8) {
                satirlar.push(format!(
                    "<t:{}:f> · {} – {} · *{}*",
                    m.zaman / 1000,
                    m.ev.ad,
                    m.dep.ad,
                    m.lig
                ));
            }
        }
        if satirlar.is_empty() {
            return json!({ "content": "Yakın tarihte Süper Lig maçı görünmüyor, efendim." });
        }
        json!({ "embeds": [{ "color": 0x2E7D32, "author": { "name": "Fikstür" },
                              "description": satirlar.join("\n").trim().to_string(),
                              "footer": { "text": "Saatler sizin saatinizle gösterilir" } }] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ornek() -> Value {
        json!({ "events": [{ "id": "401888220", "date": "2026-12-21T17:00Z", "competitions": [{
            "status": { "displayClock": "90'+6'", "type": { "state": "post", "completed": true } },
            "venue": { "fullName": "Papara Park" },
            "competitors": [
                { "homeAway": "home", "score": "0", "team": { "id": "997", "displayName": "Trabzonspor", "color": "5699eb", "logo": "x" } },
                { "homeAway": "away", "score": "1", "team": { "id": "995", "displayName": "Kocaelispor", "color": "000000" } } ],
            "details": [
                { "type": { "text": "Yellow Card" }, "clock": { "displayValue": "36'" }, "team": { "id": "997" }, "athletesInvolved": [{ "displayName": "A" }] },
                { "type": { "text": "Goal" }, "scoringPlay": true, "clock": { "displayValue": "90'+5'" }, "team": { "id": "995" },
                  "athletesInvolved": [{ "displayName": "Tobias Gulliksen" }] } ] }] }] })
    }

    #[test]
    fn maclar_okunur() {
        let l = maclar(&ornek());
        assert_eq!(l.len(), 1);
        let m = &l[0];
        assert_eq!(m.hal, Hal::Bitti);
        assert_eq!(m.zaman, 1_797_872_400_000);
        assert_eq!(m.baslik(), "Trabzonspor 0 – 1 Kocaelispor");
        assert_eq!(m.olaylar.len(), 1);
        assert_eq!(m.olaylar[0].oyuncu, "Tobias Gulliksen");
        assert_eq!(m.takim("995").ad, "Kocaelispor");
        assert_eq!(turkce("Besiktas"), "Beşiktaş");
        assert_eq!(turkce("Belgium"), "Belçika");
        assert_eq!(buyuk("Şampiyonlar Ligi"), "ŞAMPİYONLAR LİGİ");
        assert_eq!(sade("Fenerbahçe"), "fenerbahce");
        assert_eq!(gun_adi(1_797_872_400_000), "Pzt 21 Ara");
        assert_eq!(tarih(1_797_872_400_000 + 4 * 3_600_000), "20261222");
        assert!(kanal_mi("⚽│futbol", 0) && !kanal_mi("genel", 0));
        let png = mac_resmi(m, "MAÇ SONU", "Papara Park", None, [None, None]);
        assert!(image::load_from_memory(&png).is_ok());
        if let Ok(yol) = std::env::var("FUTBOL_ORNEK") {
            let l = image::open("varlik/bot-avatar.png")
                .ok()
                .map(|r| r.to_rgba8());
            let png = mac_resmi(
                m,
                "GOL!",
                "GOL  ·  90'+5'  ·  Tobias Gulliksen",
                Some("995"),
                [l.clone(), l],
            );
            std::fs::write(yol, png).unwrap();
        }
    }

    /// Gerçek ESPN (ağ ister): bizimkilerin Avrupa ve milli maçları okunuyor mu.
    #[test]
    #[ignore]
    fn avrupa_canli() {
        let bizim: Vec<String> = puan_durumu(&al(TABLO).unwrap())
            .into_iter()
            .map(|s| s.id)
            .chain([TURKIYE.0.to_string()])
            .collect();
        assert!(bizim.len() > 15);
        for (kod, ay) in [
            ("uefa.champions", "202612"),
            ("uefa.europa", "202612"),
            ("uefa.nations", "202611"),
            ("uefa.euroq", "202703"),
        ] {
            let v = al(&format!("{KOK}/{kod}/scoreboard?dates={ay}&limit=1000")).unwrap();
            for m in maclar(&v) {
                if bizim.contains(&m.ev.id) || bizim.contains(&m.dep.id) {
                    println!("{kod} {} {}", super::super::kayit::iso(m.zaman), m.baslik());
                }
            }
        }
    }

    #[test]
    fn puan_tablosu() {
        let v = json!({ "children": [{ "standings": { "entries": [
            { "team": { "displayName": "Besiktas" }, "note": { "color": "#B5E7CE" }, "stats": [
                { "name": "rank", "displayValue": "2" }, { "name": "points", "displayValue": "35" }, { "name": "pointDifferential", "displayValue": "+22" } ] },
            { "team": { "displayName": "Galatasaray" }, "stats": [ { "name": "rank", "displayValue": "1" }, { "name": "points", "displayValue": "39" } ] } ] } }] });
        let s = puan_durumu(&v);
        assert_eq!(s[0].ad, "Galatasaray");
        assert_eq!(
            (s[1].ad.as_str(), s[1].p, s[1].av.as_str(), s[1].renk),
            ("Beşiktaş", 35, "+22", Some(0xB5E7CE))
        );
        let png = puan_resmi(&s, &[None, None]);
        assert!(image::load_from_memory(&png).is_ok());
    }
}
