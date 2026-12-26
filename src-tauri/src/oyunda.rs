// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! "Oyun açıkken GMID": kullanıcı "En hafif"i seçtiyse oyun boyunca klip kaydı, sesli komut dinleme ve indirmeler
//! durur, oyun kapanınca kaldığı yerden sürer. İki kipte de oyun boyunca dakikada bir GMID'in kendi yükü ölçülür:
//! "oyunum yavaş" denince hangi parçanın yorduğu, test başlatmadan görülebilsin.

use crate::db::Db;
use crate::yuk::{Surec, Yuk};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const KIP: &str = "oyunda.hafif";
const SON: &str = "oyunda.son";
/// En hafif kipin duraklattığı indirmeler (GMID bu arada kapanırsa unutulmasın).
const INDIRMELER: &str = "oyunda.indirmeler";

/// Son bildirimin günü.
const BILDIRIM: &str = "oyunda.bildirim";

const TUR: Duration = Duration::from_secs(2);
/// Oyun açıldıktan sonra ilk ölçüme kadar (yükleme ekranı sayılmasın) ve ölçümler arası.
const ILK_OLCUM: Duration = Duration::from_secs(60);
const OLCUM_ARASI: Duration = Duration::from_secs(60);
/// Bir ölçümün uzunluğu.
const OLCUM: Duration = Duration::from_secs(3);

/// Şu an en hafif kipte mi (oyun açık ve seçili).
static ETKIN: AtomicBool = AtomicBool::new(false);

/// Aynı ölçümlerde oyun ve GMID dışındaki programların ortalaması; adları saklanmaz, GMID kapanınca silinir.
static DIGERLERI: Mutex<Option<Vec<Yuk>>> = Mutex::new(None);

/// O oyunun üstünde duran pencereler; bu da yalnız bellekte.
static USTTE: Mutex<Option<crate::ustte::Sayim>> = Mutex::new(None);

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
    /// Son oyunda GMID'den başka en çok yoran programlar.
    pub digerleri: Vec<Yuk>,
    /// Son oyunda oyunun üstünde duran pencerelerin sahibi programlar.
    pub ustte: Vec<crate::ustte::Ustteki>,
    pub karar: Option<Karar>,
}

/// Raporun tek cümlesi.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Karar {
    pub iyi: bool,
    pub yazi: String,
}

/// Ekran kartının ya da işlemcinin bu kadarı (yüzde) oyunda fark edilebilir.
const BELIRGIN: f32 = 8.0;

///
/// `digerleri` `None`: GMID o oyundan sonra yeniden açıldı, öbür programlar artık bilinmiyor; onlar hakkında bir şey denmez.
fn karar(r: &Rapor, digerleri: Option<&[Yuk]>) -> Option<Karar> {
    if r.olcum == 0 {
        return None;
    }
    let en_cok = |y: &Yuk| y.ekran.max(y.islemci);
    let ekran: f32 = r.yuk.iter().map(|y| y.ekran).sum();
    let islemci: f32 = r.yuk.iter().map(|y| y.islemci).sum();
    let gmid = ekran.max(islemci);
    let baska = digerleri
        .unwrap_or_default()
        .iter()
        .max_by(|a, b| en_cok(a).total_cmp(&en_cok(b)))
        .filter(|y| en_cok(y) >= BELIRGIN);
    let yazi = match (r.yuk.first(), baska) {
        (_, Some(b)) if en_cok(b) > gmid => {
            let (ne, v) = if b.ekran >= b.islemci {
                ("ekran kartı", b.ekran)
            } else {
                ("işlemci", b.islemci)
            };
            format!("Arkada en çok {} yormuş ({ne} %{v:.0}).", b.ad)
        }
        (Some(y), _) if gmid >= BELIRGIN => format!(
            "GMID epey yer kaplamış, en çok da {}.{}",
            y.ad,
            if r.hafif { "" } else { " En hafif'i dene." }
        ),
        _ => {
            return Some(Karar {
                iyi: true,
                yazi: if digerleri.is_some() {
                    "Arkada oyununu belirgin yoran bir program görünmedi."
                } else {
                    "GMID oyununu belirgin yormamış."
                }
                .into(),
            })
        }
    };
    Some(Karar { iyi: false, yazi })
}

/// Oyun kapanınca, belirgin yoran bir şey varsa günde bir kez kısa bildirim.
fn bildir(app: &AppHandle, r: &Rapor) {
    let gun = crate::util::now_ms() / 86_400_000;
    let db = app.state::<Db>();
    let l = DIGERLERI.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Kısa oyunda ölçüm az, sonuç yanıltıcı olabilir.
    let Some(k) = karar(r, l.as_deref()).filter(|k| !k.iyi && r.olcum >= 5) else {
        return;
    };
    if db.setting_json::<i64>(BILDIRIM) == Some(gun) {
        return;
    }
    let _ = db.set_setting(BILDIRIM, &gun.to_string());
    crate::overlay::show_toast(app, "bolt", "Oyunda en çok yoran", k.yazi);
}

pub fn durum(app: &AppHandle) -> Durum {
    let son: Option<Rapor> = app.state::<Db>().setting_json(SON);
    let digerleri = DIGERLERI
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_deref()
        .map(digerleri);
    Durum {
        karar: son.as_ref().and_then(|r| karar(r, digerleri.as_deref())),
        hafif: hafif(app),
        etkin: etkin(),
        oyun: crate::panel::oyun_acik(app).then(|| oyun_adi(app)),
        son,
        digerleri: digerleri.unwrap_or_default(),
        ustte: USTTE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| s.duranlar())
            .unwrap_or_default(),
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

pub fn oyun_adi(app: &AppHandle) -> String {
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

/// Kullanıcıya gösterilecekler: belirgin yük bindiren ilk üç program.
fn digerleri(l: &[Yuk]) -> Vec<Yuk> {
    l.iter()
        .filter(|y| y.islemci >= 2.0 || y.ekran >= 2.0)
        .take(3)
        .cloned()
        .collect()
}

/// Oyun ve GMID dışındaki programlar.
fn yabancilar(l: Vec<Surec>, oyun: &[u32]) -> Vec<Yuk> {
    let l = l
        .into_iter()
        .filter(|s| !s.gmid && !oyun.contains(&s.pid))
        .collect();
    crate::hekim::en_yoranlar(l)
        .into_iter()
        .map(|p| Yuk {
            ad: p.ad,
            islemci: p.islemci,
            ekran: p.ekran,
        })
        .collect()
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
                            bildir(&app, &r);
                        }
                        yay(&app);
                    }
                    continue;
                }
                let simdi = Instant::now();
                let (basla, sonraki, rapor) = oyun.get_or_insert_with(|| {
                    *DIGERLERI.lock().unwrap_or_else(|e| e.into_inner()) = Some(Vec::new());
                    *USTTE.lock().unwrap_or_else(|e| e.into_inner()) = None;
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
                let o = crate::yuk::Olcum::herkes();
                std::thread::sleep(OLCUM);
                let hepsi = o.ham();
                let yeni = crate::yuk::bizimkiler(&hepsi);
                // Oyunun kendisi listeye girmesin: kütüphanedeki oyun ve tam ekran çalışan program.
                let mut oyunlar = app
                    .state::<crate::games::Games>()
                    .surecler(&app.state::<Db>());
                oyunlar.extend(crate::games::procs::tam_ekran_oyun());
                if let Some(l) = crate::ustte::bak(&oyunlar) {
                    USTTE
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_or_insert_with(Default::default)
                        .ekle(&l);
                }
                ortala(
                    DIGERLERI
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_or_insert_with(Vec::new),
                    rapor.olcum,
                    &yabancilar(hepsi, &oyunlar),
                );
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

    #[test]
    fn tek_cumlelik_karar() {
        let r = |yuk: Vec<Yuk>| Rapor {
            at: 0,
            oyun: "CS2".into(),
            dakika: 30,
            olcum: 20,
            hafif: false,
            yuk,
        };
        let az = r(vec![y("Klip kaydı", 0.5, 3.0)]);
        assert!(karar(&az, Some(&[])).unwrap().yazi.starts_with("Arkada"));
        // Yeniden açılınca öbür programlar bilinmez: onlar için söz verilmez.
        let k = karar(&az, None).unwrap();
        assert!(k.iyi && k.yazi.starts_with("GMID"), "{k:?}");
        let k = karar(&az, Some(&[y("Discord", 9.0, 1.0), y("Chrome", 3.0, 14.6)])).unwrap();
        assert_eq!(k.yazi, "Arkada en çok Chrome yormuş (ekran kartı %15).");
        // Parçaların toplamı belirginse GMID kendini saklamaz.
        let cok = r(vec![
            y("Klip kaydı", 0.5, 7.0),
            y("GMID pencereleri", 0.1, 5.0),
        ]);
        let k = karar(&cok, Some(&[y("Chrome", 1.0, 9.0)])).unwrap();
        assert!(!k.iyi && k.yazi.contains("Klip kaydı"), "{k:?}");
        assert!(karar(&Rapor { olcum: 0, ..cok }, Some(&[])).is_none());
    }

    #[test]
    fn oyun_ve_gmid_baska_program_sayilmaz() {
        let s = |pid, exe: &str, ekran, gmid| Surec {
            pid,
            exe: exe.into(),
            islemci: 0.0,
            ekran,
            gmid,
        };
        let l = vec![
            s(1, "cs2.exe", 80.0, false),
            s(2, "gmid-tool.exe", 5.0, true),
            s(3, "chrome.exe", 4.0, false),
            s(4, "chrome.exe", 5.0, false),
            s(5, "notepad.exe", 1.5, false),
        ];
        let v = yabancilar(l, &[1]);
        assert_eq!(v, vec![y("Chrome", 0.0, 9.0), y("Notepad", 0.0, 1.5)]);
        assert_eq!(digerleri(&v), vec![y("Chrome", 0.0, 9.0)]);
    }
}
