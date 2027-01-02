// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ortak veri deposu: futbol, fırsatlar, oyun haberleri, film/dizi/oyun bilgisi ve şarkı sözleri kaynağından bir kez
//! çekilir, GMID Tool'ların hepsi (ve bot) buradan okur. Yalnız [`KAYNAKLAR`] listesindeki adresler çekilir: kimse
//! sunucuyu başka yere istek attırmak için kullanamaz. Kimin neyi aradığı yazılmaz.
//!
//! Yanıtlar veritabanının yanındaki `veri` klasöründe durur (dosya adı adresin özeti). Silinse de olur: yeniden çekilir.
//! Sunucuya ulaşamayan uygulama kaynağa kendisi gider (`src-tauri/src/ortak.rs`).

use crate::api::{hata, kim};
use crate::Sunucu;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use tokio::sync::Semaphore;

const DK: u64 = 60;
const SAAT: u64 = 60 * DK;
const GUN: u64 = 24 * SAAT;
/// Oynanan günün skorları.
const CANLI: u64 = 20;

/// Çekilebilen adresler (başlangıcı) ve yanıtın kaç saniye taze sayıldığı.
const KAYNAKLAR: &[(&str, u64)] = &[
    // Futbol
    ("https://site.api.espn.com/apis/", 10 * DK),
    ("https://sports.core.api.espn.com/v2/sports/soccer/", SAAT),
    // Fırsatlar
    ("https://www.gamerpower.com/api/giveaways?", 15 * DK),
    (
        "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?",
        30 * DK,
    ),
    ("https://www.cheapshark.com/api/1.0/", SAAT),
    // Oyun haberleri
    (
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?",
        15 * DK,
    ),
    ("https://www.leagueoflegends.com/tr-tr/news/", 15 * DK),
    ("https://playvalorant.com/tr-tr/news/", 15 * DK),
    ("https://fortnite-api.com/v2/news/br?", 15 * DK),
    // Oyun, film ve dizi bilgisi
    ("https://store.steampowered.com/api/appdetails?", 6 * SAAT),
    ("https://store.steampowered.com/api/storesearch/?", GUN),
    (STEAM_SAYFA, 14 * GUN),
    ("https://displaycatalog.mp.microsoft.com/v7.0/", 7 * GUN),
    ("https://en.wikipedia.org/", 7 * GUN),
    ("https://tr.wikipedia.org/", 7 * GUN),
    ("https://www.wikidata.org/w/api.php?", 7 * GUN),
    ("https://api.tvmaze.com/search/shows?", 7 * GUN),
    ("https://itunes.apple.com/search?", 7 * GUN),
    // Şarkı sözleri
    ("https://lrclib.net/api/search?", 7 * GUN),
];
const STEAM_SAYFA: &str = "https://store.steampowered.com/app/";

/// Depo bu boyu geçerse en eskiler silinir; bu kadar gündür yenilenmeyen zaten silinir.
const SINIR: u64 = 300 * 1024 * 1024;
const OMUR: u64 = 30 * GUN;

static KLASOR: OnceLock<PathBuf> = OnceLock::new();
/// Aynı adresi aynı anda isteyenler tek çekmeyi bekler.
static KILITLER: [Mutex<()>; 256] = [const { Mutex::new(()) }; 256];
/// Aynı anda en çok bu kadar istek işlenir (sunucu küçük).
static AYNI_ANDA: Semaphore = Semaphore::const_new(24);

/// Oynanan (dün, bugün, yarın) günün skor tablosu mu? `dates=20270102` ya da `dates=20270101-20270107`.
fn canli_mi(url: &str, simdi: i64) -> bool {
    let Some((_, soru)) = url.split_once("/scoreboard") else {
        return false;
    };
    let Some((_, d)) = soru.split_once("dates=") else {
        return true;
    };
    let d = d.split('&').next().unwrap_or("");
    let (ilk, son) = d.split_once('-').unwrap_or((d, d));
    let gun = |fark: i64| crate::bot::futbol::tarih(simdi + fark * GUN as i64 * 1000);
    ilk.len() == 8 && ilk <= gun(1).as_str() && son >= gun(-1).as_str()
}

/// Bu adres çekilebiliyorsa yanıtın kaç saniye taze sayıldığı.
fn tazelik(url: &str, simdi: i64) -> Option<u64> {
    if url.len() > 2000 || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let (_, sn) = KAYNAKLAR.iter().find(|(k, _)| url.starts_with(k))?;
    Some(if canli_mi(url, simdi) {
        CANLI
    } else if url.contains("filters=price_overview") {
        SAAT
    } else {
        *sn
    })
}

/// 200 ile gelen hata ve boş yanıt saklanmaz (Vikimedya "yoğunum"u 200 ile söyleyebilir; olmayan sayfa hata değil).
fn gecerli(metin: &str) -> bool {
    let m = metin.trim();
    !m.is_empty()
        && m != "null"
        && (!m.starts_with(r#"{"error""#) || m.contains(r#""missingtitle""#))
}

fn cek(url: &str) -> Result<String, String> {
    static AJAN: OnceLock<ureq::Agent> = OnceLock::new();
    let ajan = AJAN.get_or_init(|| {
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(12)))
            .http_status_as_error(false)
            .user_agent("GMIDTool/0.1 (https://github.com/BalamanMerkut/GMID--Personel_Tool)")
            .build()
            .into()
    });
    let mut istek = ajan.get(url).header("Accept-Language", "tr-TR,tr;q=0.9");
    if url.starts_with(STEAM_SAYFA) {
        // Yaş sorusu sorulmasın.
        istek = istek.header(
            "Cookie",
            "birthtime=0; lastagecheckage=1-0-1990; wants_mature_content=1",
        );
    }
    let mut r = istek.call().map_err(|e| e.to_string())?;
    if r.status().as_u16() != 200 {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    let metin = r
        .body_mut()
        .with_config()
        .limit(24 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    if gecerli(&metin) {
        Ok(metin)
    } else {
        Err("Kaynak boş yanıt verdi".into())
    }
}

/// Depodaki yanıt ve yaşı (saniye).
fn oku(dosya: &Path) -> Option<(u64, String)> {
    let an = std::fs::metadata(dosya).ok()?.modified().ok()?;
    let yas = SystemTime::now()
        .duration_since(an)
        .map_or(0, |d| d.as_secs());
    Some((yas, std::fs::read_to_string(dosya).ok()?))
}

fn yaz(dosya: &Path, metin: &str) {
    let gecici = dosya.with_extension("yeni");
    let r = std::fs::write(&gecici, metin).and_then(|()| std::fs::rename(&gecici, dosya));
    if let Err(e) = r {
        eprintln!("[veri] Yazılamadı: {e}");
    }
}

/// Depoda tazesi varsa o, yoksa `cek`. Kaynak yanıt vermezse eldeki eski kopya verilir (canlı skor hariç).
fn depodan(
    dosya: Option<&Path>,
    taze: u64,
    cek: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    let mut eski = None;
    if let Some((yas, metin)) = dosya.and_then(oku) {
        // Boş sonuç ("[]": söz bulunamadı) en geç ertesi gün yeniden sorulur.
        let taze = if metin.len() <= 2 {
            taze.min(GUN)
        } else {
            taze
        };
        if yas < taze {
            return Ok(metin);
        }
        eski = (taze > CANLI).then_some(metin);
    }
    match cek() {
        Ok(metin) => {
            if let Some(d) = dosya {
                yaz(d, &metin);
            }
            Ok(metin)
        }
        Err(e) => eski.ok_or(e),
    }
}

/// Listedeki bir adresin yanıtı; listede yoksa `None`. Ağ bekler.
pub fn getir(url: &str) -> Option<Result<String, String>> {
    let taze = tazelik(url, crate::db::simdi())?;
    let ozet = Sha256::digest(url.as_bytes());
    let ad: String = ozet.iter().map(|b| format!("{b:02x}")).collect();
    let dosya = KLASOR.get().map(|k| k.join(ad));
    let _tek = KILITLER[usize::from(ozet[0])]
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    Some(depodan(dosya.as_deref(), taze, || cek(url)))
}

#[derive(Deserialize)]
pub struct Istek {
    u: String,
}

/// GET /api/veri?u=<adres>: kaynağın yanıtı aynen.
pub async fn ver(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Query(i): Query<Istek>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    kim(&s, &h)?;
    let _sira = AYNI_ANDA.acquire().await;
    let r = tokio::task::spawn_blocking(move || getir(&i.u))
        .await
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    match r {
        Some(Ok(metin)) => {
            let tur = [(header::CONTENT_TYPE, "text/plain; charset=utf-8")];
            Ok((tur, metin).into_response())
        }
        Some(Err(e)) => Err(hata(StatusCode::BAD_GATEWAY, e)),
        None => Err(hata(StatusCode::FORBIDDEN, "Bu kaynak verilmez")),
    }
}

/// Uzun süredir yenilenmeyenleri siler; depo `sinir`ı aşıyorsa en eskilerden başlayarak küçültür.
fn temizle(klasor: &Path, omur: Duration, sinir: u64) {
    let simdi = SystemTime::now();
    let mut kalan: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for g in std::fs::read_dir(klasor).into_iter().flatten().flatten() {
        let Ok(m) = g.metadata() else { continue };
        let an = m.modified().unwrap_or(simdi);
        if simdi.duration_since(an).is_ok_and(|d| d > omur) {
            let _ = std::fs::remove_file(g.path());
        } else {
            kalan.push((an, m.len(), g.path()));
        }
    }
    kalan.sort();
    let mut toplam: u64 = kalan.iter().map(|k| k.1).sum();
    for (_, boy, yol) in kalan {
        if toplam <= sinir {
            break;
        }
        if std::fs::remove_file(yol).is_ok() {
            toplam -= boy;
        }
    }
}

/// Depo klasörünü hazırlar ve 6 saatte bir temizler.
pub fn baslat(s: &Sunucu) {
    let k = s
        .ayar
        .veritabani
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("veri");
    if let Err(e) = std::fs::create_dir_all(&k) {
        eprintln!("[veri] Depo klasörü açılamadı: {e}");
        return;
    }
    let _ = KLASOR.set(k.clone());
    std::thread::spawn(move || loop {
        temizle(&k, Duration::from_secs(OMUR), SINIR);
        std::thread::sleep(Duration::from_secs(6 * SAAT));
    });
}

#[cfg(test)]
mod testler {
    use super::*;

    const AN: i64 = 1_797_872_400_000; // 21 Aralık 2026

    #[test]
    fn yalniz_listedeki_adresler() {
        let kok = "https://site.api.espn.com/apis/site/v2/sports/soccer/tur.1/scoreboard";
        let skor = |d: &str| format!("{kok}?dates={d}");
        assert_eq!(tazelik(&skor("20261221&limit=200"), AN), Some(CANLI));
        assert_eq!(tazelik(&skor("20261219-20261225"), AN), Some(CANLI));
        assert_eq!(tazelik(&skor("20261101"), AN), Some(10 * DK));
        assert_eq!(tazelik(&skor("202612"), AN), Some(10 * DK));
        assert_eq!(
            tazelik("https://lrclib.net/api/search?q=kuzu", AN),
            Some(7 * GUN)
        );
        for kotu in [
            "http://127.0.0.1:8780/api/ben",
            "https://site.api.espn.com.kotu.site/apis/",
            "https://lrclib.net@kotu.site/api/search?q=a",
            "https://lrclib.net/api/search?q=a b",
            "file:///etc/passwd",
        ] {
            assert_eq!(tazelik(kotu, AN), None, "{kotu}");
        }
    }

    #[test]
    fn hata_saklanmaz() {
        assert!(gecerli("[]") && gecerli(r#"{"query":{}}"#));
        assert!(gecerli(r#"{"error":{"code":"missingtitle"}}"#));
        assert!(!gecerli(r#"{"error":{"code":"maxlag"}}"#));
        assert!(!gecerli(" null ") && !gecerli(""));
    }

    #[test]
    fn depo_tazeyi_verir_eskiyi_yeniler() {
        let k = std::env::temp_dir().join(format!("gmid-veri-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        let d = k.join("a");
        let kapali = || Err::<String, String>("kapalı".into());
        assert_eq!(depodan(Some(&d), 60, || Ok("bir".into())).unwrap(), "bir");
        assert_eq!(depodan(Some(&d), CANLI, kapali).unwrap(), "bir");
        // Tazeliği geçti, kaynak kapalı: eski kopya. Canlı skorda eskisi verilmez.
        let on_dk = SystemTime::now() - Duration::from_secs(600);
        let dosya = std::fs::File::options().write(true).open(&d).unwrap();
        dosya.set_modified(on_dk).unwrap();
        assert_eq!(depodan(Some(&d), 60, kapali).unwrap(), "bir");
        assert!(depodan(Some(&d), CANLI, kapali).is_err());
        assert_eq!(depodan(Some(&d), 60, || Ok("iki".into())).unwrap(), "iki");
        temizle(&k, Duration::from_secs(60), 2);
        assert!(!d.exists(), "sınırı aşan en eski silinir");
        let _ = std::fs::remove_dir_all(&k);
    }
}
