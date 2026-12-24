// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Gece yedeği: veritabanının (gönderiler, beğeniler, yorumlar, arkadaşlıklar, profiller, mesajlar) tam bir
//! kopyası her gün `yedek/gmid-YYYY-AA-GG.db` olarak alınır; en yeni 7 gün saklanır. SQLite'ın `VACUUM INTO`
//! komutu sunucu çalışırken tutarlı bir kopya yazar. Resimler ve klipler yedeklenmez (klipler zaten 7 günlük).
//!
//! Veritabanı bozulursa (elektrik kesintisi, disk hatası) sunucu açılırken en yeni sağlam yedeğe kendi geçer;
//! bozuk dosya silinmez, `yedek/bozuk-….db` olarak durur. Elle dönmek için: sunucuyu kapat, yedeği `gmid.db`
//! yerine kopyala, sunucuyu aç.

use crate::db::Db;
use crate::Sunucu;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use std::path::{Path, PathBuf};

/// Kaç günlük yedek saklanır.
pub const SAKLA: usize = 7;

/// Gün sayısından (1970-01-01'den beri) takvim tarihi (Howard Hinnant'ın algoritması).
pub fn tarih(gun: i64) -> (i64, u32, u32) {
    let z = gun + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub fn klasor(s: &Sunucu) -> PathBuf {
    yaninda(&s.ayar.veritabani)
}

fn yaninda(veritabani: &Path) -> PathBuf {
    veritabani
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("yedek")
}

fn denetle(c: &Connection) -> rusqlite::Result<bool> {
    c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
        .map(|s| s == "ok")
}

fn saglam(p: &Path) -> bool {
    Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .is_ok_and(|c| denetle(&c).unwrap_or(false))
}

/// Yalnız dosyanın gerçekten bozuk olduğunu söyleyen hatalar; kilit, izin ve dolu disk değil.
fn bozuk_mu(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// Veritabanını açar; bozuksa en yeni sağlam yedekle açar. Sağlam yedek yoksa boş başlamaz, hatayı döner:
/// altınlar ve puanlar sessizce sıfırlanmasın.
pub fn ac(yol: &Path) -> Result<Db, String> {
    let yan = |p: &Path, ek: &str| PathBuf::from(format!("{}{ek}", p.display()));
    // Düzgün kapanan veritabanının yanında -wal kalmaz; kalmışsa son sefer yarıda kesilmiştir, içi de denetlenir.
    let yarim = yan(yol, "-wal").is_file();
    let hata = match Db::ac(yol) {
        Ok(db) if !yarim => return Ok(db),
        Ok(db) => match denetle(&db.0) {
            Ok(true) => return Ok(db),
            Ok(false) => "dosyanın içi bozuk".to_string(),
            Err(e) if bozuk_mu(&e) => e.to_string(),
            Err(_) => return Ok(db),
        },
        Err(e) if bozuk_mu(&e) => e.to_string(),
        Err(e) => return Err(e.to_string()),
    };
    let k = yaninda(yol);
    let Some(iyi) = yedekler(&k).into_iter().rev().find(|p| saglam(p)) else {
        return Err(format!("{hata}; sağlam yedek de yok"));
    };
    let an = crate::db::simdi();
    let kenar = k.join(format!("bozuk-{an}.db"));
    for ek in ["", "-wal", "-shm"] {
        if yan(yol, ek).is_file() {
            std::fs::rename(yan(yol, ek), yan(&kenar, ek)).map_err(|e| e.to_string())?;
        }
    }
    std::fs::copy(&iyi, yol).map_err(|e| e.to_string())?;
    let db = Db::ac(yol).map_err(|e| e.to_string())?;
    eprintln!(
        "Veritabanı bozulmuştu ({hata}); {} yedeğinden kurtarıldı. Bozuk dosya: {}",
        iyi.display(),
        kenar.display()
    );
    Ok(db)
}

/// Yedek dosyaları, en eskisi başta (adlar tarih sırasında).
fn yedekler(k: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(k)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("gmid-") && n.ends_with(".db"))
        })
        .collect();
    l.sort();
    l
}

/// Bugünün yedeği yoksa alır, eskileri siler. Dönen: alınan yedeğin yolu (bugün zaten varsa `None`).
pub fn al(s: &Sunucu, simdi_ms: i64) -> Result<Option<PathBuf>, String> {
    if s.ayar.veritabani.as_os_str() == ":memory:" {
        return Ok(None);
    }
    let k = klasor(s);
    std::fs::create_dir_all(&k).map_err(|e| e.to_string())?;
    let (y, m, d) = tarih(simdi_ms.div_euclid(86_400_000));
    let yol = k.join(format!("gmid-{y:04}-{m:02}-{d:02}.db"));
    let yeni = if yol.exists() {
        None
    } else {
        let gecici = k.join(format!("gmid-{y:04}-{m:02}-{d:02}.db.yeni"));
        let _ = std::fs::remove_file(&gecici);
        s.db()
            .yedekle(&gecici)
            .map_err(|e| format!("yedek alınamadı: {e}"))?;
        std::fs::rename(&gecici, &yol).map_err(|e| e.to_string())?;
        Some(yol)
    };
    temizle(&k);
    Ok(yeni)
}

/// En yeni `SAKLA` yedek kalır (adlar tarih sırasında).
fn temizle(k: &Path) {
    let l = yedekler(k);
    let fazla = l.len().saturating_sub(SAKLA);
    for p in &l[..fazla] {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takvim() {
        assert_eq!(tarih(0), (1970, 1, 1));
        assert_eq!(tarih(19_723), (2024, 1, 1));
        assert_eq!(tarih(20_759), (2026, 11, 2));
        assert_eq!(tarih(19_782), (2024, 2, 29));
    }

    #[test]
    fn bozulunca_yedekten_acilir() {
        let k = std::env::temp_dir().join(format!("gmid-kurtar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(k.join("yedek")).unwrap();
        let yol = k.join("gmid.db");
        let db = ac(&yol).unwrap();
        db.0.execute(
            "INSERT INTO kullanicilar VALUES ('1', 'Ali', NULL, 1, 1)",
            [],
        )
        .unwrap();
        db.yedekle(&k.join("yedek/gmid-2026-12-22.db")).unwrap();
        // En yeni yedek yarım kalmışsa atlanır.
        std::fs::write(k.join("yedek/gmid-2026-12-23.db"), b"yarim").unwrap();
        drop(db);
        let say = |db: &Db| -> i64 {
            db.0.query_row("SELECT COUNT(*) FROM kullanicilar", [], |r| r.get(0))
                .unwrap()
        };
        // Başlığı bozuk.
        std::fs::write(&yol, vec![0u8; 9000]).unwrap();
        assert_eq!(say(&ac(&yol).unwrap()), 1);
        // Başlığı sağlam, içi bozuk ve son sefer yarıda kesilmiş.
        let mut b = std::fs::read(&yol).unwrap();
        b[4096..].fill(0xAB);
        std::fs::write(&yol, b).unwrap();
        std::fs::write(k.join("gmid.db-wal"), b"").unwrap();
        assert_eq!(say(&ac(&yol).unwrap()), 1);
        // Yedek yoksa boş başlamaz ve dosyaya dokunmaz.
        std::fs::remove_file(k.join("yedek/gmid-2026-12-22.db")).unwrap();
        std::fs::write(&yol, vec![0u8; 9000]).unwrap();
        assert!(ac(&yol).is_err());
        assert_eq!(std::fs::metadata(&yol).unwrap().len(), 9000);
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn yedi_gun_kalir() {
        let k = std::env::temp_dir().join(format!("gmid-yedek-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        for g in 1..=10 {
            std::fs::write(k.join(format!("gmid-2026-11-{g:02}.db")), b"x").unwrap();
        }
        std::fs::write(k.join("baska.txt"), b"x").unwrap();
        temizle(&k);
        let mut kalan: Vec<String> = std::fs::read_dir(&k)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        kalan.sort();
        assert_eq!(kalan.len(), SAKLA + 1);
        assert_eq!(kalan[0], "baska.txt");
        assert_eq!(kalan[1], "gmid-2026-11-04.db");
        let _ = std::fs::remove_dir_all(&k);
    }
}
