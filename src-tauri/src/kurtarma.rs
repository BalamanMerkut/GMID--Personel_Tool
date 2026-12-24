// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Bozulan veritabanından kurtulma. Elektrik kesilince ya da disk hata verince `gmid.db` okunamaz hâle gelebilir;
//! eskiden uygulama hiç açılmazdı. Şimdi bozuk dosya `Yedekler` klasörüne kaldırılır ve en yeni sağlam yedek
//! yerine konur. Yalnız dosya gerçekten bozuksa yapılır: kilitli, izinsiz ya da dolu disk bunun sebebi olamaz.

use crate::db::Db;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use std::path::{Path, PathBuf};

/// Arayüzün bir kez göstereceği bilgi: `{ "yedek": "2026-12-23 09:00" | null }`.
pub const BILGI: &str = "veri.kurtarma";

/// Dosya açılıyor ve SQLite'ın hızlı denetiminden geçiyor mu.
pub fn saglam(p: &Path) -> bool {
    p.is_file()
        && Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .is_ok_and(|c| denetle(&c).unwrap_or(false))
}

fn denetle(c: &Connection) -> rusqlite::Result<bool> {
    c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
        .map(|s| s == "ok")
}

fn bozuk_mu(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// Veritabanını açar; bozuksa en yeni sağlam yedekle açar. Kurtarma olduysa yedekten sonraki notlar da
/// `notlar` klasöründeki kopyalarından geri alınır.
pub fn ac(yol: &Path, yedekler: &Path, notlar: &Path) -> Result<Db, String> {
    let (db, kurtarildi) = ac_ya_da_kurtar(yol, yedekler)?;
    if kurtarildi {
        let n = crate::notes::kopyalardan_al(&db, notlar);
        crate::log!("{n} not klasördeki kopyasından geri alındı");
    }
    Ok(db)
}

/// İkinci değer: bozuk bulunup kurtarıldı mı.
fn ac_ya_da_kurtar(yol: &Path, yedekler: &Path) -> Result<(Db, bool), String> {
    let hata = |e: rusqlite::Error| format!("Veritabanı açılamadı: {e}");
    // Düzgün kapanan veritabanının yanında -wal kalmaz; kalmışsa son sefer yarıda kesilmiştir, içi de denetlenir.
    let yarim = PathBuf::from(format!("{}-wal", yol.display())).is_file();
    match Db::open(yol) {
        Ok(db) => {
            let iyi = !yarim
                || match denetle(&db.conn()) {
                    Ok(x) => x,
                    Err(e) => !bozuk_mu(&e),
                };
            if iyi {
                return Ok((db, false));
            }
        }
        Err(e) if bozuk_mu(&e) => {}
        Err(e) => return Err(hata(e)),
    }
    crate::log!("Veritabanı bozuk; yedekten kurtarılıyor");
    let an = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    std::fs::create_dir_all(yedekler).map_err(|e| e.to_string())?;
    crate::restore::tasi_db(yol, &yedekler.join(format!("bozuk-{an}.db")))
        .map_err(|e| format!("Bozuk veritabanı kenara alınamadı: {e}"))?;
    for y in crate::backup::backup_files(yedekler) {
        if !saglam(&y) || std::fs::copy(&y, yol).is_err() {
            continue;
        }
        if let Ok(db) = Db::open(yol) {
            let ad = y.file_stem().unwrap_or_default().to_string_lossy();
            crate::log!("Veritabanı {ad} yedeğinden kurtarıldı");
            // "gmid-2026-12-23_09-00-12" → "2026-12-23 09:00"
            let zaman = ad
                .get(5..21)
                .and_then(|z| z.split_once('_'))
                .map(|(g, s)| format!("{g} {}", s.replace('-', ":")));
            let _ = db.set_setting(BILGI, &serde_json::json!({ "yedek": zaman }).to_string());
            return Ok((db, true));
        }
    }
    let _ = std::fs::remove_file(yol);
    let db = Db::open(yol).map_err(hata)?;
    crate::log!("Sağlam yedek yok; veritabanı baştan kuruldu");
    let _ = db.set_setting(BILGI, &serde_json::json!({ "yedek": null }).to_string());
    Ok((db, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kur(ad: &str) -> (PathBuf, PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("gmid-kurtar-{ad}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let y = d.join("Yedekler");
        std::fs::create_dir_all(&y).unwrap();
        (d.join("gmid.db"), y, d)
    }

    /// Başlığı sağlam bırakıp içini bozar: açılır ama okunurken hata verir.
    fn icini_boz(p: &Path) {
        let mut b = std::fs::read(p).unwrap();
        let n = b.len();
        b[4096..n].fill(0xAB);
        std::fs::write(p, b).unwrap();
    }

    #[test]
    fn bozuk_veritabani_en_yeni_saglam_yedekten_acilir() {
        for tam in [true, false] {
            let (yol, y, d) = kur(if tam { "tam" } else { "ic" });
            let db = Db::open(&yol).unwrap();
            db.set_setting("not", "\"eski\"").unwrap();
            let b = crate::backup::backup_now(&db, &y).unwrap();
            assert!(saglam(&b));
            std::fs::rename(&b, y.join("gmid-2026-12-22_09-00-12.db")).unwrap();
            // En yeni yedek de bozuksa atlanır.
            std::fs::write(y.join("gmid-2026-12-23_09-00-12.db"), b"yarim").unwrap();
            drop(db);
            if tam {
                std::fs::write(&yol, vec![0u8; 9000]).unwrap();
            } else {
                icini_boz(&yol);
                std::fs::write(format!("{}-wal", yol.display()), b"").unwrap();
            }
            let db = ac(&yol, &y, &d).unwrap();
            assert_eq!(db.setting("not").unwrap().as_deref(), Some("\"eski\""));
            assert_eq!(
                db.setting(BILGI).unwrap().as_deref(),
                Some(r#"{"yedek":"2026-12-22 09:00"}"#)
            );
            let bozuk = |y: &Path| {
                std::fs::read_dir(y)
                    .unwrap()
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with("bozuk-"))
                    .count()
            };
            assert!(bozuk(&y) >= 1);
            drop(db);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn yedek_yoksa_bos_acilir_saglamsa_dokunulmaz() {
        let (yol, y, d) = kur("yok");
        std::fs::write(d.join("Liste.md"), "# Liste\n\nçay\n").unwrap();
        std::fs::write(
            &yol,
            b"bu bir veritabani degil, en az bir sayfa kadar uzun olmali".repeat(100),
        )
        .unwrap();
        let db = ac(&yol, &y, &d).unwrap();
        assert_eq!(
            db.setting(BILGI).unwrap().as_deref(),
            Some(r#"{"yedek":null}"#)
        );
        let notlar = crate::notes::list(&db, false).unwrap();
        assert_eq!((notlar.len(), notlar[0].title.as_str()), (1, "Liste"));
        db.set_setting(BILGI, "null").unwrap();
        db.set_setting("a", "1").unwrap();
        // Yarıda kesilmiş ama sağlam: WAL'daki son kayıt da durur.
        let kopya = d.join("kopya.db");
        for ek in ["", "-wal"] {
            std::fs::copy(
                format!("{}{ek}", yol.display()),
                format!("{}{ek}", kopya.display()),
            )
            .unwrap();
        }
        let k = ac(&kopya, &y, &d).unwrap();
        assert_eq!(k.setting("a").unwrap().as_deref(), Some("1"));
        assert_eq!(k.setting(BILGI).unwrap().as_deref(), Some("null"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn listeden_secilen_yedek_geri_yuklenir() {
        let (yol, y, d) = kur("liste");
        let db = Db::open(&yol).unwrap();
        db.set_setting("a", "1").unwrap();
        let b = crate::backup::backup_now(&db, &y).unwrap();
        db.set_setting("a", "2").unwrap();
        drop(db);
        let ad = b.file_name().unwrap().to_string_lossy().into_owned();
        assert!(crate::restore::stage_daily("../gmid.db", &d).is_err());
        crate::restore::stage_daily(&ad, &d).unwrap();
        crate::restore::confirm(&d).unwrap();
        assert!(crate::restore::apply_pending(&d).unwrap());
        let db = ac(&yol, &y, &d).unwrap();
        assert_eq!(db.setting("a").unwrap().as_deref(), Some("1"));
        assert_eq!(db.setting(BILGI).unwrap(), None);
        drop(db);
        std::fs::write(&b, b"yarim").unwrap();
        assert!(crate::restore::stage_daily(&ad, &d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
