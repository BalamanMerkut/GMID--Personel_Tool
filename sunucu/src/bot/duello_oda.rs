// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Düello odaları: `/düello` yazılınca açılan, yalnız iki oyuncunun gördüğü geçici kanallar. Sonuç kartından
//! 3 dakika sonra silinir (rövanş istenirse süre baştan başlar), cevapsız davette davetle birlikte kapanır.
//! Komutun yazıldığı kanalda tek satır kalır ve skorla güncellenir. Kayıt veritabanında: bot yeniden başlasa da
//! açık kalmış oda silinir. Yalnız bu tablodaki, botun kendi açtığı kanallar silinir.

use super::bakiye::binlik;
use super::Bot;
use rusqlite::{params, OptionalExtension, Row};
use serde_json::json;
use std::time::Duration;

/// Sonuçtan sonra odanın açık kaldığı süre.
const SONUC_SN: i64 = 180;
/// Davet geri çevrilince.
const VAZGEC_SN: i64 = 20;
/// Cevap beklenen davet (davetin 10 dakikası + pay).
const DAVET_SN: i64 = 630;
/// Silinemeyen odanın kaydı bu kadar sonra bırakılır.
const UNUT_MS: i64 = 86_400_000;

pub const TABLO: &str = "CREATE TABLE IF NOT EXISTS bot_duello_oda (
    kanal TEXT PRIMARY KEY, sunucu TEXT NOT NULL, a TEXT NOT NULL, b TEXT NOT NULL,
    ana_kanal TEXT NOT NULL, ana_mesaj TEXT NOT NULL,
    ga INTEGER NOT NULL DEFAULT 0, gb INTEGER NOT NULL DEFAULT 0, net_a INTEGER NOT NULL DEFAULT 0,
    sil INTEGER NOT NULL, acilis INTEGER NOT NULL);";

const SUTUNLAR: &str = "kanal, sunucu, a, b, ana_kanal, ana_mesaj, ga, gb, net_a";

/// Açık bir düello odası. `ga`/`gb`: odadaki galibiyetler, `net_a`: a'nın altın farkı.
#[derive(Clone, Debug, PartialEq)]
pub struct Oda {
    pub kanal: String,
    pub sunucu: String,
    pub a: String,
    pub b: String,
    pub ana_kanal: String,
    /// Boşsa ana kanaldaki satır artık güncellenmez.
    pub ana_mesaj: String,
    pub ga: i64,
    pub gb: i64,
    pub net_a: i64,
}

pub enum Bitti<'a> {
    Sonuc { kazanan: &'a str, bahis: i64 },
    Vazgecti { kim: &'a str },
}

/// Komutun yazıldığı kanaldaki satırın yeni hali.
pub struct Satir {
    yol: String,
    metin: String,
}

impl Satir {
    fn yeni(o: &Oda, metin: String) -> Option<Satir> {
        (!o.ana_mesaj.is_empty() && !o.ana_kanal.is_empty()).then(|| Satir {
            yol: format!("/channels/{}/messages/{}", o.ana_kanal, o.ana_mesaj),
            metin,
        })
    }
}

impl Oda {
    fn oku(r: &Row) -> rusqlite::Result<Oda> {
        Ok(Oda {
            kanal: r.get(0)?,
            sunucu: r.get(1)?,
            a: r.get(2)?,
            b: r.get(3)?,
            ana_kanal: r.get(4)?,
            ana_mesaj: r.get(5)?,
            ga: r.get(6)?,
            gb: r.get(7)?,
            net_a: r.get(8)?,
        })
    }

    fn sonuc(&mut self, kazanan: &str, bahis: i64) {
        if kazanan == self.a {
            self.ga += 1;
            self.net_a += bahis;
        } else {
            self.gb += 1;
            self.net_a -= bahis;
        }
    }

    /// Ana kanaldaki satır: "🏆 @a 2 – 1 @b · @a +100 altın".
    fn ozet(&self) -> String {
        let skor = format!("<@{}> **{} – {}** <@{}>", self.a, self.ga, self.gb, self.b);
        match self.net_a {
            0 => format!("🎲 Zar düellosu: {skor} · altınlar başa baş"),
            n => {
                let k = if n > 0 { &self.a } else { &self.b };
                format!(
                    "🏆 Zar düellosu: {skor} · <@{k}> **+{}** altın",
                    binlik(n.abs())
                )
            }
        }
    }
}

impl Bot {
    pub(super) fn duello_odasi(&self, kanal: &str) -> Option<Oda> {
        let sql = format!("SELECT {SUTUNLAR} FROM bot_duello_oda WHERE kanal = ?1");
        let db = self.s.db();
        db.0.query_row(&sql, [kanal], Oda::oku).optional().ok()?
    }

    /// İkilinin açık odası; yoksa `a`nın başka rakiple bitmemiş odası (bitip silinmeyi bekleyen sayılmaz).
    pub(super) fn duello_acik_oda(&self, sunucu: &str, a: &str, b: &str) -> Option<Oda> {
        let sql = format!(
            "SELECT {SUTUNLAR} FROM bot_duello_oda WHERE sunucu = ?1
               AND ((a = ?2 AND b = ?3) OR (a = ?3 AND b = ?2) OR (a = ?2 AND sil > ?4))
             ORDER BY (a = ?2 AND b = ?3) OR (a = ?3 AND b = ?2) DESC LIMIT 1"
        );
        let suren = crate::db::simdi() + SONUC_SN * 1000;
        let db = self.s.db();
        db.0.query_row(&sql, params![sunucu, a, b, suren], Oda::oku)
            .optional()
            .ok()?
    }

    pub(super) fn duello_oda_yaz(&self, o: &Oda) {
        let t = crate::db::simdi();
        let r = self.s.db().0.execute(
            "INSERT OR REPLACE INTO bot_duello_oda
               (kanal, sunucu, a, b, ana_kanal, ana_mesaj, sil, acilis)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                o.kanal,
                o.sunucu,
                o.a,
                o.b,
                o.ana_kanal,
                o.ana_mesaj,
                t + DAVET_SN * 1000,
                t
            ],
        );
        if let Err(e) = r {
            eprintln!("[bot] Düello odası kaydedilemedi: {e}");
        }
    }

    pub(super) fn duello_oda_uzat(&self, kanal: &str, sn: i64) {
        let _ = self.s.db().0.execute(
            "UPDATE bot_duello_oda SET sil = ?2 WHERE kanal = ?1",
            params![kanal, crate::db::simdi() + sn * 1000],
        );
    }

    pub(super) fn duello_oda_unut(&self, kanal: &str) {
        let _ = self
            .s
            .db()
            .0
            .execute("DELETE FROM bot_duello_oda WHERE kanal = ?1", [kanal]);
    }

    /// Düello bitti: skor yazılır, silinme sayacı başlar. Silinme saati (saniye) ve ana kanaldaki satırın yenisi
    /// (etkileşim yanıtından sonra `duello_satiri` ile gönderilir).
    pub(super) fn duello_oda_bitti(&self, oda: &Oda, b: Bitti) -> (i64, Option<Satir>) {
        let mut o = oda.clone();
        let (sn, metin) = match b {
            Bitti::Sonuc { kazanan, bahis } => {
                o.sonuc(kazanan, bahis);
                (SONUC_SN, Some(o.ozet()))
            }
            // İlk davet geri çevrildiyse satır bunu söyler; önceden oynandıysa skor kalır.
            Bitti::Vazgecti { kim } if o.ga + o.gb == 0 => (
                VAZGEC_SN,
                Some(format!(
                    "🛡️ <@{}> → <@{}> düellosu yapılmadı: <@{kim}> vazgeçti.",
                    o.a, o.b
                )),
            ),
            Bitti::Vazgecti { .. } => (VAZGEC_SN, None),
        };
        let sil = crate::db::simdi() + sn * 1000;
        // Vazgeçilen ilk davette satır son halini alır; silinirken bir daha yazılmasın.
        let ana = if o.ga + o.gb == 0 { "" } else { &o.ana_mesaj };
        let _ = self.s.db().0.execute(
            "UPDATE bot_duello_oda SET ga = ?2, gb = ?3, net_a = ?4, sil = ?5, ana_mesaj = ?6 WHERE kanal = ?1",
            params![o.kanal, o.ga, o.gb, o.net_a, sil, ana],
        );
        (sil / 1000, metin.and_then(|m| Satir::yeni(&o, m)))
    }

    pub(super) fn duello_satiri(&self, s: Option<Satir>) {
        let Some(s) = s else {
            return;
        };
        let g = json!({ "content": s.metin, "allowed_mentions": { "parse": [] } });
        if let Err(e) = self.rest.iste("PATCH", &s.yol, Some(&g)) {
            eprintln!("[bot] Düello satırı güncellenemedi: {e}");
        }
    }

    pub(super) fn duello_oda_sil(&self, o: &Oda) {
        let yol = format!("/channels/{}", o.kanal);
        match self.rest.iste("DELETE", &yol, None) {
            Ok(_) => self.duello_oda_unut(&o.kanal),
            Err(e) if e.starts_with("HTTP 404") => self.duello_oda_unut(&o.kanal),
            Err(e) => {
                eprintln!("[bot] Düello odası silinemedi: {e}");
                // Yarım dakikada bir değil, beş dakikada bir yeniden denensin; bir gün sonra bırakılsın.
                self.duello_oda_uzat(&o.kanal, 300);
                let _ = self.s.db().0.execute(
                    "DELETE FROM bot_duello_oda WHERE kanal = ?1 AND acilis < ?2",
                    params![o.kanal, crate::db::simdi() - UNUT_MS],
                );
                return;
            }
        }
        if o.ga + o.gb == 0 {
            let m = format!(
                "⌛ <@{}> → <@{}> düellosu yapılmadı, kimse altın kaybetmedi.",
                o.a, o.b
            );
            self.duello_satiri(Satir::yeni(o, m));
        }
    }

    /// Süresi dolan odaları siler.
    fn duello_odalarini_kapat(&self) {
        let sql = format!("SELECT {SUTUNLAR} FROM bot_duello_oda WHERE sil <= ?1");
        let l: Vec<Oda> = {
            let db = self.s.db();
            let Ok(mut q) = db.0.prepare(&sql) else {
                return;
            };
            q.query_map([crate::db::simdi()], Oda::oku)
                .map(|x| x.flatten().collect())
                .unwrap_or_default()
        };
        for o in l {
            self.duello_oda_sil(&o);
        }
    }
}

/// 10 saniyede bir bakar (açılışta kalmış odalar da böyle temizlenir).
pub fn zamanla(bot: std::sync::Arc<Bot>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        bot.duello_odalarini_kapat();
    });
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn skor_satiri() {
        let mut o = Oda {
            kanal: "k".into(),
            sunucu: "s".into(),
            a: "1".into(),
            b: "2".into(),
            ana_kanal: "c".into(),
            ana_mesaj: "m".into(),
            ga: 0,
            gb: 0,
            net_a: 0,
        };
        o.sonuc("1", 500);
        assert_eq!(
            o.ozet(),
            "🏆 Zar düellosu: <@1> **1 – 0** <@2> · <@1> **+500** altın"
        );
        o.sonuc("2", 500);
        assert!(o.ozet().ends_with("altınlar başa baş"));
        o.sonuc("2", 1_500);
        assert!(o.ozet().contains("**1 – 2** <@2> · <@2> **+1.500** altın"));
    }
}
