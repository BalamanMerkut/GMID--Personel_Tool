// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikâne Ödülleri: yılın enleri (oyun, yapım, klip, düellocu, eleştirmen, ev sahibi, kupa avcısı, şampiyon…).
//! 31 Aralık 20:00'de (Türkiye saati) kesinleşir: sonuç `sunucu_ayar`da saklanır, kazananların profiline kalıcı
//! rozet eklenir, zillerine düşer, akışa kart yazılır; Discord duyurusunu `bot/odul.rs` yapar. Bilgisayar o akşam
//! kapalıysa 7 Ocak'a kadar ilk açılışta açıklanır. Yalnız kişilerin toplulukta zaten paylaştıkları sayılır.

use crate::db::{simdi, Db, Kullanici};
use crate::hafta::SISTEM;
use crate::Sunucu;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

const GUN: i64 = 24 * 3600 * 1000;
const SAAT: i64 = 3600 * 1000;
/// Türkiye saati (UTC+3, yaz saati yok).
const TR: i64 = 3 * SAAT;
/// Tören bu kadar kişi ve ödül yoksa yapılmaz.
const EN_AZ_KISI: i64 = 3;
const EN_AZ_ODUL: usize = 2;
/// Karttaki en çok kişi ödülü.
const KISI_ODULU: usize = 6;

type R<T> = Result<T, String>;

fn e(x: rusqlite::Error) -> String {
    x.to_string()
}

/// Ödüller: rozet kimliği ve adı.
const ADLAR: &[(&str, &str)] = &[
    ("yilin-oyunu", "Yılın Oyunu"),
    ("yilin-yapimi", "Yılın Yapımı"),
    ("yilin-klibi", "Yılın Klibi"),
    ("yilin-duellocusu", "Yılın Düellocusu"),
    ("yilin-elestirmeni", "Yılın Eleştirmeni"),
    ("yilin-ev-sahibi", "Yılın Ev Sahibi"),
    ("yilin-kupa-avcisi", "Yılın Kupa Avcısı"),
    ("yilin-sampiyonu", "Yılın Şampiyonu"),
    ("yilin-gozdesi", "Yılın Gözdesi"),
];

pub fn rozet_adi(id: &str) -> Option<&'static str> {
    ADLAR.iter().find(|a| a.0 == id).map(|a| a.1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Odul {
    pub id: String,
    /// Kazanan kişi; oyun ve yapımda `None`.
    pub kisi: Option<Kullanici>,
    /// Kazananın (kişi ya da yapım) adı.
    pub ad: String,
    pub kapak: Option<String>,
    /// "31 zafer" gibi kısa gerekçe.
    pub neden: String,
}

impl Odul {
    pub fn odul_adi(&self) -> &'static str {
        rozet_adi(&self.id).unwrap_or("Ödül")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Toren {
    pub yil: i64,
    /// Kesinleşti mi; değilse "şimdilik önde olanlar".
    pub kesin: bool,
    pub oduller: Vec<Odul>,
    pub sakin: i64,
    pub puan: i64,
    pub klip: i64,
    pub gece: i64,
}

impl Toren {
    pub fn yeterli(&self) -> bool {
        self.sakin >= EN_AZ_KISI && self.oduller.len() >= EN_AZ_ODUL
    }
}

/// `y` yılının ilk anı (Türkiye saati), ms.
fn yil_basi(y: i64) -> i64 {
    let artik = |n: i64| n.div_euclid(4) - n.div_euclid(100) + n.div_euclid(400);
    ((y - 1970) * 365 + artik(y - 1) - artik(1969)) * GUN - TR
}

/// `y` yılının töreni: 31 Aralık 20:00.
pub fn toren_ani(y: i64) -> i64 {
    yil_basi(y + 1) - 4 * SAAT
}

fn yil_no(t: i64) -> i64 {
    crate::yedek::tarih((t + TR).div_euclid(GUN)).0
}

/// Tören penceresindeysek (31 Aralık 20:00 – 7 Ocak sonu) hangi yılın töreni.
pub fn toren_yili(t: i64) -> Option<i64> {
    let y = yil_no(t - 7 * GUN);
    (t >= toren_ani(y) && t < yil_basi(y + 1) + 7 * GUN).then_some(y)
}

/// Komutun göstereceği yıl: ocakta geçen yıl, sonra içinde bulunulan yıl.
fn gosterilen_yil(t: i64) -> i64 {
    yil_no(t - 31 * GUN)
}

fn anahtar(yil: i64) -> String {
    format!("odul:{yil}")
}

/// 9.25 → "9,3".
fn ondalik(p: f64) -> String {
    let s = format!("{p:.1}").replace('.', ",");
    s.strip_suffix(",0").map(String::from).unwrap_or(s)
}

impl Db {
    /// [bas, son) aralığında `sql`in en çok saydığı kişi. `sql`: (kullanici, n) döndürür; eşitlikte önce gelen satır.
    fn en_cok(&self, sql: &str, bas: i64, son: i64, en_az: i64) -> R<Option<(Kullanici, i64)>> {
        let s = format!(
            "SELECT k.id, k.ad, k.avatar, x.n FROM ({sql}) x JOIN kullanicilar k ON k.id = x.kullanici
             WHERE x.n >= {en_az} AND k.id != '{SISTEM}' ORDER BY x.n DESC, k.ilk, k.id LIMIT 1"
        );
        self.0
            .query_row(&s, params![bas, son], |r| {
                Ok((
                    Kullanici {
                        id: r.get(0)?,
                        ad: r.get(1)?,
                        avatar: r.get(2)?,
                    },
                    r.get(3)?,
                ))
            })
            .optional()
            .map_err(e)
    }

    /// Yılın enleri, `son`a kadar olanlarla.
    pub fn yilin_enleri(&self, yil: i64, son: i64) -> R<Toren> {
        let bas = yil_basi(yil);
        let say = |sql: &str| -> R<i64> {
            self.0
                .query_row(sql, params![bas, son], |r| r.get(0))
                .map_err(e)
        };
        let mut l: Vec<Odul> = Vec::new();
        let yapim = |sql: &str| {
            self.0
                .query_row(sql, params![bas, son], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<f64>>(3)?,
                    ))
                })
                .optional()
                .map_err(e)
        };
        // En çok kişinin oynadığı oyun.
        if let Some((ad, kapak, n, _)) = yapim(
            "SELECT json_extract(veri, '$.ad') AS ad, MAX(json_extract(veri, '$.kapak')), COUNT(DISTINCT kullanici) AS n, NULL
             FROM etkinlikler WHERE tur = 'oyun' AND zaman >= ?1 AND zaman < ?2 AND ad IS NOT NULL
             GROUP BY lower(ad) HAVING n >= 2 ORDER BY n DESC, ad LIMIT 1",
        )? {
            l.push(Odul {
                id: "yilin-oyunu".into(),
                kisi: None,
                ad,
                kapak,
                neden: format!("{n} sakin oynadı"),
            });
        }
        // En az iki kişinin puanladığı, ortalaması en yüksek film ya da dizi.
        if let Some((ad, kapak, n, Some(p))) = yapim(
            "SELECT json_extract(veri, '$.ad') AS ad, MAX(json_extract(veri, '$.kapak')), COUNT(DISTINCT kullanici) AS n,
                    AVG(json_extract(veri, '$.puan')) AS p
             FROM etkinlikler WHERE tur = 'puan' AND zaman >= ?1 AND zaman < ?2 AND ad IS NOT NULL
               AND json_extract(veri, '$.tur') IN ('movie', 'series') AND json_extract(veri, '$.puan') IS NOT NULL
             GROUP BY lower(ad) HAVING n >= 2 ORDER BY p DESC, n DESC, ad LIMIT 1",
        )? {
            l.push(Odul {
                id: "yilin-yapimi".into(),
                kisi: None,
                ad,
                kapak,
                neden: format!("{n} sakinin ortalaması {}", ondalik(p)),
            });
        }
        // En çok beğenilen klip.
        let klip = self
            .0
            .query_row(
                "SELECT k.id, k.ad, k.avatar, e.veri,
                   (SELECT COUNT(*) FROM begeniler b WHERE b.etkinlik = e.id AND b.kullanici != e.kullanici) AS n
                 FROM etkinlikler e JOIN kullanicilar k ON k.id = e.kullanici
                 WHERE e.tur = 'klip' AND e.zaman >= ?1 AND e.zaman < ?2 AND n > 0
                 ORDER BY n DESC, e.zaman LIMIT 1",
                params![bas, son],
                |r| {
                    let k = Kullanici {
                        id: r.get(0)?,
                        ad: r.get(1)?,
                        avatar: r.get(2)?,
                    };
                    Ok((k, r.get::<_, String>(3)?, r.get::<_, i64>(4)?))
                },
            )
            .optional()
            .map_err(e)?;
        let mut kisi = |id: &str, k: Kullanici, neden: String| {
            l.push(Odul {
                id: id.into(),
                ad: k.ad.clone(),
                kisi: Some(k),
                kapak: None,
                neden,
            });
        };
        if let Some((k, veri, n)) = klip {
            let v: serde_json::Value = serde_json::from_str(&veri).unwrap_or_default();
            let oyun = v["oyun"].as_str().filter(|o| !o.is_empty());
            kisi(
                "yilin-klibi",
                k,
                oyun.map_or(format!("{n} beğeni"), |o| format!("{o}, {n} beğeni")),
            );
        }
        /// (rozet, gerekçenin sonu, en az, kişi başı sayan sorgu)
        const SAYILAN: &[(&str, &str, i64, &str)] = &[
            (
                "yilin-duellocusu",
                "düello zaferi",
                3,
                "SELECT kazanan AS kullanici, COUNT(*) AS n FROM salon_duello
                 WHERE zaman >= ?1 AND zaman < ?2 GROUP BY kazanan",
            ),
            (
                "yilin-elestirmeni",
                "yapım puanladı",
                5,
                "SELECT kullanici, COUNT(*) AS n FROM etkinlikler WHERE tur = 'puan' AND zaman >= ?1 AND zaman < ?2
                   AND json_extract(veri, '$.puan') IS NOT NULL GROUP BY kullanici",
            ),
            (
                "yilin-ev-sahibi",
                "oyun gecesi ve turnuva düzenledi",
                2,
                "SELECT olusturan AS kullanici, COUNT(*) AS n FROM (
                   SELECT olusturan FROM geceler WHERE hemen = 0 AND olusturma >= ?1 AND olusturma < ?2
                   UNION ALL SELECT olusturan FROM turnuvalar WHERE olusturma >= ?1 AND olusturma < ?2)
                 GROUP BY olusturan",
            ),
            (
                "yilin-kupa-avcisi",
                "salon kupası kazandı",
                2,
                "SELECT kullanici, COUNT(*) AS n FROM salon_basarim WHERE zaman >= ?1 AND zaman < ?2 GROUP BY kullanici",
            ),
            (
                "yilin-sampiyonu",
                "turnuva kazandı",
                1,
                "SELECT sampiyon AS kullanici, COUNT(*) AS n FROM turnuvalar
                 WHERE sampiyon IS NOT NULL AND bitis >= ?1 AND bitis < ?2 GROUP BY sampiyon",
            ),
            (
                "yilin-gozdesi",
                "beğeni topladı",
                5,
                "SELECT e.kullanici AS kullanici, COUNT(*) AS n FROM begeniler b JOIN etkinlikler e ON e.id = b.etkinlik
                 WHERE b.kullanici != e.kullanici AND b.zaman >= ?1 AND b.zaman < ?2 GROUP BY e.kullanici",
            ),
        ];
        for (id, son_soz, en_az, sql) in SAYILAN {
            if let Some((k, n)) = self.en_cok(sql, bas, son, *en_az)? {
                kisi(id, k, format!("{n} {son_soz}"));
            }
        }
        // Kartta altı kişilik yer var: fazlası sondan düşer.
        let mut kisili = 0;
        l.retain(|o| {
            kisili += usize::from(o.kisi.is_some());
            o.kisi.is_none() || kisili <= KISI_ODULU
        });
        Ok(Toren {
            yil,
            kesin: false,
            oduller: l,
            sakin: say(
                "SELECT COUNT(DISTINCT kullanici) FROM etkinlikler WHERE zaman >= ?1 AND zaman < ?2 AND kullanici != 'gmid'",
            )?,
            puan: say(
                "SELECT COUNT(*) FROM etkinlikler WHERE tur = 'puan' AND zaman >= ?1 AND zaman < ?2
                   AND json_extract(veri, '$.puan') IS NOT NULL",
            )?,
            klip: say(
                "SELECT COUNT(*) FROM etkinlikler WHERE tur = 'klip' AND zaman >= ?1 AND zaman < ?2",
            )?,
            gece: say(
                "SELECT COUNT(*) FROM geceler WHERE hemen = 0 AND olusturma >= ?1 AND olusturma < ?2",
            )?,
        })
    }

    /// Kesinleşmiş sonuç.
    pub fn toren_oku(&self, yil: i64) -> Option<Toren> {
        serde_json::from_str(&self.ayar_oku(&anahtar(yil))?).ok()
    }

    /// Komut için: kesinleşmişse sonuç, değilse şimdilik önde olanlar.
    pub fn yilin_odulleri(&self, t: i64) -> R<Toren> {
        let yil = gosterilen_yil(t);
        match self.toren_oku(yil) {
            Some(x) => Ok(x),
            None => self.yilin_enleri(yil, toren_ani(yil).min(t + 1)),
        }
    }

    /// Tören zamanıysa ve yapılmadıysa sonucu kesinleştirir, rozetleri verir. İkinci kez çağrılınca `None`.
    fn toren_yap(&self, t: i64) -> R<Option<Toren>> {
        let Some(yil) = toren_yili(t) else {
            return Ok(None);
        };
        if self.ayar_oku(&anahtar(yil)).is_some() {
            return Ok(None);
        }
        let mut x = self.yilin_enleri(yil, toren_ani(yil))?;
        x.kesin = true;
        self.ayar_yaz(
            &anahtar(yil),
            &serde_json::to_string(&x).map_err(|h| h.to_string())?,
        );
        if !x.yeterli() {
            return Ok(None);
        }
        self.sistem_hesabi()?;
        for o in &x.oduller {
            if let Some(k) = &o.kisi {
                self.rozet_ver(&k.id, &o.id, Some(&format!("{yil}, {}", o.neden)))?;
            }
        }
        Ok(Some(x))
    }
}

/// Akıştaki yazı.
fn akis_metni(x: &Toren) -> String {
    let satirlar: Vec<String> = x
        .oduller
        .iter()
        .map(|o| format!("{}: {} ({})", o.odul_adi(), o.ad, o.neden))
        .collect();
    format!(
        "{} Malikâne Ödülleri sahiplerini buldu. Kazananları kutlarız!\n\n{}",
        x.yil,
        satirlar.join("\n")
    )
}

/// Kart resmini "/resim/" altına yazar.
fn resim_sakla(s: &Sunucu, png: &[u8]) -> std::io::Result<String> {
    let ozet: String = Sha256::digest(png)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let ad = format!("{ozet}.png");
    std::fs::create_dir_all(s.resim_klasoru())?;
    std::fs::write(s.resim_klasoru().join(&ad), png)?;
    Ok(format!("/resim/{ad}"))
}

/// Dakikada bir: tören zamanı geldiyse yapar.
pub fn kontrol(s: &Sunucu) {
    let t = simdi();
    let sonuc = s.db().toren_yap(t);
    let x = match sonuc {
        Ok(Some(x)) => x,
        Ok(None) => return,
        Err(h) => return eprintln!("Malikâne Ödülleri: {h}"),
    };
    // Resimlerin inmesi sürebilir: veritabanı kilidi tutulmaz.
    let resim = resim_sakla(s, &crate::bot::odul_karti(s, &x))
        .map_err(|h| eprintln!("Ödül kartı yazılamadı: {h}"))
        .ok();
    let r = s.db().etkinlik_yaz(
        SISTEM,
        "gonderi",
        &anahtar(x.yil),
        &json!({ "ad": "", "metin": akis_metni(&x), "resim": resim }),
        t,
    );
    if let Err(h) = r {
        eprintln!("Malikâne Ödülleri akışa yazılamadı: {h}");
    }
    s.durum.yay(json!({ "tip": "akis" }));
    let gmid = json!({ "id": SISTEM, "ad": "GMID", "avatar": null });
    for o in &x.oduller {
        if let Some(k) = &o.kisi {
            let v = json!({ "tip": "bildirim", "tur": "odul", "kisi": gmid, "metin": format!("{} {}", x.yil, o.odul_adi()) });
            crate::bildirim::haber(s, &k.id, &v);
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// 2027-01-01 00:00 TR.
    const YENI_YIL: i64 = 1_798_750_800_000;

    #[test]
    fn toren_zamani() {
        assert_eq!(yil_basi(2027), YENI_YIL);
        assert_eq!(yil_basi(1970), -TR);
        assert_eq!(yil_basi(2025), 1_735_678_800_000);
        assert_eq!(toren_ani(2026), YENI_YIL - 4 * SAAT);
        assert_eq!(toren_yili(YENI_YIL - 4 * SAAT - 1), None);
        assert_eq!(toren_yili(YENI_YIL - 4 * SAAT), Some(2026));
        assert_eq!(toren_yili(YENI_YIL + 3 * GUN), Some(2026));
        assert_eq!(toren_yili(YENI_YIL + 7 * GUN), None);
        assert_eq!(gosterilen_yil(YENI_YIL - 1), 2026);
        assert_eq!(gosterilen_yil(YENI_YIL + 30 * GUN), 2026);
        assert_eq!(gosterilen_yil(YENI_YIL + 32 * GUN), 2027);
    }

    fn kur() -> Db {
        let db = Db::bellekte();
        for i in 1..=4 {
            db.giris(&Kullanici {
                id: i.to_string(),
                ad: format!("K{i}"),
                avatar: None,
            })
            .unwrap();
        }
        let t = YENI_YIL - 100 * GUN;
        for k in ["1", "2", "3"] {
            db.etkinlik_yaz(
                k,
                "oyun",
                "oyun:rust",
                &json!({ "ad": "Rust", "kapak": null }),
                t,
            )
            .unwrap();
        }
        db.etkinlik_yaz("1", "oyun", "oyun:cs2", &json!({ "ad": "CS2" }), t)
            .unwrap();
        for (k, p) in [("1", 9.0), ("2", 9.5)] {
            db.etkinlik_yaz(
                k,
                "puan",
                "puan:dark",
                &json!({ "ad": "Dark", "tur": "series", "puan": p, "kapak": "https://x/d.jpg" }),
                t,
            )
            .unwrap();
        }
        for i in 0..5 {
            db.etkinlik_yaz(
                "3",
                "puan",
                &format!("puan:{i}"),
                &json!({ "ad": format!("Film {i}"), "tur": "movie", "puan": 10 }),
                t,
            )
            .unwrap();
        }
        let klip = db
            .etkinlik_yaz("2", "klip", "klip:a", &json!({ "oyun": "Rust" }), t)
            .unwrap();
        for k in ["2", "3"] {
            db.0.execute(
                "INSERT INTO begeniler (etkinlik, kullanici, zaman) VALUES (?1, ?2, ?3)",
                params![klip, k, t],
            )
            .unwrap();
        }
        // Dört zafer bu yıl; geçen yılın beşi sayılmaz.
        for (kazanan, kaybeden, zaman, kac) in [("4", "1", t, 4), ("1", "4", t - 400 * GUN, 5)] {
            for _ in 0..kac {
                db.0.execute(
                    "INSERT INTO salon_duello (zaman, kazanan, kaybeden, bahis, zar_kazanan, zar_kaybeden)
                     VALUES (?1, ?2, ?3, 10, '6-6', '1-1')",
                    params![zaman, kazanan, kaybeden],
                )
                .unwrap();
            }
        }
        db
    }

    #[test]
    fn enler_ve_toren() {
        let db = kur();
        let x = db.yilin_odulleri(YENI_YIL - 10 * GUN).unwrap();
        assert!(!x.kesin && x.yeterli());
        let bul = |id: &str| x.oduller.iter().find(|o| o.id == id);
        assert_eq!(bul("yilin-oyunu").unwrap().ad, "Rust");
        assert_eq!(bul("yilin-oyunu").unwrap().neden, "3 sakin oynadı");
        // Tek kişinin 10 verdiği filmler değil, iki kişinin puanladığı dizi.
        let y = bul("yilin-yapimi").unwrap();
        assert_eq!(
            (y.ad.as_str(), y.kapak.as_deref()),
            ("Dark", Some("https://x/d.jpg"))
        );
        // Kendi beğenisi sayılmaz.
        assert_eq!(bul("yilin-klibi").unwrap().neden, "Rust, 1 beğeni");
        assert_eq!(bul("yilin-duellocusu").unwrap().ad, "K4");
        assert_eq!(bul("yilin-elestirmeni").unwrap().neden, "5 yapım puanladı");
        assert!(bul("yilin-ev-sahibi").is_none());

        assert!(db.toren_yap(YENI_YIL - 10 * GUN).unwrap().is_none());
        let son = db.toren_yap(YENI_YIL).unwrap().unwrap();
        assert!(son.kesin);
        assert!(db.toren_yap(YENI_YIL + SAAT).unwrap().is_none(), "bir kez");
        assert_eq!(db.yilin_odulleri(YENI_YIL + GUN).unwrap(), son);
        let r = db.rozetler("4");
        let r = r.iter().find(|r| r.id == "yilin-duellocusu").unwrap();
        assert_eq!(r.ad, "Yılın Düellocusu");
        assert!(r.aciklama.contains("2026, 4 düello zaferi"));
        assert!(akis_metni(&son).contains("Yılın Oyunu: Rust"));
    }

    #[test]
    fn bos_malikanede_toren_olmaz() {
        let db = Db::bellekte();
        assert!(db.toren_yap(YENI_YIL).unwrap().is_none());
        assert!(!db.yilin_odulleri(YENI_YIL).unwrap().yeterli());
    }
}
