// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! "Oyun açıkken GMID": kullanıcı "En hafif"i seçtiyse oyun boyunca klip kaydı, sesli komut dinleme ve indirmeler
//! durur, oyun kapanınca kaldığı yerden sürer. İki kipte de oyun boyunca dakikada bir GMID'in kendi yükü ölçülür:
//! "oyunum yavaş" denince hangi parçanın yorduğu, test başlatmadan görülebilsin.

use crate::db::Db;
use crate::yuk::Yuk;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const KIP: &str = "oyunda.hafif";
const SON: &str = "oyunda.son";
/// En hafif kipin duraklattığı indirmeler (GMID bu arada kapanırsa unutulmasın).
const INDIRMELER: &str = "oyunda.indirmeler";

const TUR: Duration = Duration::from_secs(2);
/// Oyun açıldıktan sonra ilk ölçüme kadar (yükleme ekranı sayılmasın) ve ölçümler arası.
const ILK_OLCUM: Duration = Duration::from_secs(60);
const OLCUM_ARASI: Duration = Duration::from_secs(60);
/// Bir ölçümün uzunluğu.
const OLCUM: Duration = Duration::from_secs(3);

/// Şu an en hafif kipte mi (oyun açık ve seçili).
static ETKIN: AtomicBool = AtomicBool::new(false);

pub fn etkin() -> bool {
    ETKIN.load(Ordering::Relaxed)
}

pub fn hafif(app: &AppHandle) -> bool {
    app.state::<Db>().setting_json::<bool>(KIP).unwrap_or(false)
}

/// Son oyunda GMID'in ortalama yükü.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rapor {
    pub at: i64,
    pub oyun: String,
    pub dakika: u32,
    /// Kaç ölçümün ortalaması.
    pub olcum: u32,
    pub hafif: bool,
    pub yuk: Vec<Yuk>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Durum {
    pub hafif: bool,
    pub etkin: bool,
    /// Açık oyunun adı.
    pub oyun: Option<String>,
    pub son: Option<Rapor>,
}

pub fn durum(app: &AppHandle) -> Durum {
    Durum {
        hafif: hafif(app),
        etkin: etkin(),
        oyun: crate::panel::oyun_acik(app).then(|| oyun_adi(app)),
        son: app.state::<Db>().setting_json(SON),
    }
}

pub fn sec(app: &AppHandle, hafif: bool) -> Result<Durum, String> {
    app.state::<Db>()
        .set_setting(KIP, if hafif { "true" } else { "false" })
        .map_err(|e| e.to_string())?;
    gecis(app);
    Ok(durum(app))
}

fn yay(app: &AppHandle) {
    let _ = app.emit("oyunda", durum(app));
}

fn oyun_adi(app: &AppHandle) -> String {
    app.state::<crate::games::Games>()
        .running_ids()
        .first()
        .and_then(|id| {
            app.state::<Db>()
                .conn()
                .query_row("SELECT name FROM games WHERE id = ?1", [id], |r| r.get(0))
                .ok()
        })
        .unwrap_or_else(|| "Tam ekran oyun".into())
}

/// Gerekiyorsa en hafif kipe girer ya da çıkar.
fn gecis(app: &AppHandle) {
    let olmali = hafif(app) && crate::panel::oyun_acik(app);
    if ETKIN.swap(olmali, Ordering::SeqCst) == olmali {
        return;
    }
    crate::log!(
        "Oyunda en hafif kip: {}",
        if olmali {
            "açıldı (klip, sesli komut ve indirmeler durdu)"
        } else {
            "bitti"
        }
    );
    // Klip kaydı ve ses dinleyicisi `etkin()`e kendileri bakar.
    if olmali {
        indirmeleri_durdur(app);
    } else {
        indirmeleri_surdur(app);
    }
    yay(app);
}

fn indirmeleri_durdur(app: &AppHandle) {
    let db = app.state::<Db>();
    // Birleştirme aşamasındakine dokunulmaz: baştan başlardı ve birazdan biter.
    let idler: Vec<String> = db
        .conn()
        .prepare("SELECT id FROM downloads WHERE status = 'downloading'")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|r| r.filter_map(Result::ok).collect())
        })
        .unwrap_or_default();
    if idler.is_empty() {
        return;
    }
    if let Ok(j) = serde_json::to_string(&idler) {
        let _ = db.set_setting(INDIRMELER, &j);
    }
    let d = app.state::<crate::downloader::Downloader>();
    for id in &idler {
        d.pause(app, id);
    }
}

fn indirmeleri_surdur(app: &AppHandle) {
    let db = app.state::<Db>();
    let idler: Vec<String> = db.setting_json(INDIRMELER).unwrap_or_default();
    let d = app.state::<crate::downloader::Downloader>();
    if !idler.is_empty() {
        let _ = db.set_setting(INDIRMELER, "[]");
        // Az önce duraklatıldıysa süreç kapanıp durumu yazsın.
        std::thread::sleep(Duration::from_secs(1));
        for id in &idler {
            d.resume(app, id);
        }
    }
    // Oyun sürerken sıraya eklenenler.
    d.pump(app);
}

/// Günlüğe (ve hata bildirimine) giren tek satır.
fn ozet(r: &Rapor) -> String {
    let parca = r
        .yuk
        .iter()
        .map(|y| format!("{} ekran %{:.1} işlemci %{:.1}", y.ad, y.ekran, y.islemci))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Oyunda GMID'in yükü ({}, {} dk{}): {}",
        r.oyun,
        r.dakika,
        if r.hafif { ", en hafif" } else { "" },
        if parca.is_empty() {
            "ölçülemeyecek kadar az"
        } else {
            &parca
        }
    )
}

/// Yeni ölçümü `n` ölçümün ortalamasına katar.
fn ortala(ort: &mut Vec<Yuk>, n: u32, yeni: &[Yuk]) {
    for y in yeni {
        if !ort.iter().any(|o| o.ad == y.ad) {
            ort.push(Yuk {
                ad: y.ad.clone(),
                islemci: 0.0,
                ekran: 0.0,
            });
        }
    }
    let (n, top) = (n as f32, n as f32 + 1.0);
    for o in ort.iter_mut() {
        let (i, e) = yeni
            .iter()
            .find(|y| y.ad == o.ad)
            .map_or((0.0, 0.0), |y| (y.islemci, y.ekran));
        o.islemci = (o.islemci * n + i) / top;
        o.ekran = (o.ekran * n + e) / top;
    }
    ort.sort_by(|a, b| (b.islemci + b.ekran).total_cmp(&(a.islemci + a.ekran)));
}

pub fn start_watch(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("oyunda-hafif".into())
        .spawn(move || {
            crate::oncelik::is_parcacigini_dusur();
            // GMID geçen sefer oyun sürerken kapandıysa duraklayan indirmeler geri gelir.
            std::thread::sleep(Duration::from_secs(10));
            if !crate::panel::oyun_acik(&app) {
                indirmeleri_surdur(&app);
            }
            let mut oyun: Option<(Instant, Instant, Rapor)> = None;
            loop {
                std::thread::sleep(TUR);
                gecis(&app);
                if !crate::panel::oyun_acik(&app) {
                    if let Some((_, _, r)) = oyun.take() {
                        if r.olcum > 0 {
                            crate::log!("{}", ozet(&r));
                        }
                        yay(&app);
                    }
                    continue;
                }
                let simdi = Instant::now();
                let (basla, sonraki, rapor) = oyun.get_or_insert_with(|| {
                    let r = Rapor {
                        at: 0,
                        oyun: oyun_adi(&app),
                        dakika: 0,
                        olcum: 0,
                        hafif: false,
                        yuk: Vec::new(),
                    };
                    (simdi, simdi + ILK_OLCUM, r)
                });
                // FPS testi sürerken ölçülmez (GMID o sırada bilerek uykuda).
                if simdi < *sonraki || crate::uyku::durgun() {
                    continue;
                }
                let o = crate::yuk::Olcum::basla();
                std::thread::sleep(OLCUM);
                let yeni = o.bitir();
                *sonraki = Instant::now() + OLCUM_ARASI;
                ortala(&mut rapor.yuk, rapor.olcum, &yeni);
                rapor.olcum += 1;
                rapor.at = crate::util::now_ms();
                rapor.dakika = (basla.elapsed().as_secs() / 60) as u32;
                rapor.hafif = etkin();
                if let Ok(j) = serde_json::to_string(rapor) {
                    let _ = app.state::<Db>().set_setting(SON, &j);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn y(ad: &str, islemci: f32, ekran: f32) -> Yuk {
        Yuk {
            ad: ad.into(),
            islemci,
            ekran,
        }
    }

    #[test]
    fn olcumlerin_ortalamasi() {
        let mut o = Vec::new();
        ortala(&mut o, 0, &[y("Klip kaydı", 2.0, 4.0)]);
        // İkinci ölçümde klip yok, yeni bir parça var: ikisi de iki ölçüme bölünür.
        ortala(&mut o, 1, &[y("GMID pencereleri", 1.0, 9.0)]);
        assert_eq!(
            o,
            vec![y("GMID pencereleri", 0.5, 4.5), y("Klip kaydı", 1.0, 2.0)]
        );
        ortala(&mut o, 2, &[]);
        assert!((o[0].ekran - 3.0).abs() < 1e-4);
    }
}
