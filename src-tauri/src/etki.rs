// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! "GMID oyunu yavaşlatıyor mu?" testi: oyun öndeyken GMID'i açık → uykuda → açık sırasıyla dener (uykuda klip
//! kaydı ve sesli komut durur, pencereler çizilmez), her birinde kare sürelerini (PresentMon) toplar ve farkı
//! söyler. GMID açıkken hangi parçasının ne kadar yorduğu da ölçülür.
//!
//! Sıra açık-kapalı-kapalı-açık: oyunun sahnesi yavaş yavaş ağırlaşır ya da hafiflerse iki tarafa eşit yansır.
//! İki "açık" ölçüm birbirinden çok farklıysa sahne değişmiştir; sonuç güvenilmez sayılır.

use crate::fps::Frame;
use crate::replay::Replay;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const KEY: &str = "fps.etki2";
/// Kayıt durduktan ya da başladıktan sonra oyunun oturması için beklenen süre.
const OTURMA: Duration = Duration::from_secs(4);
/// Bir ölçümün süresi (kapalı ölçüm iki katı sürer).
const OLCUM: Duration = Duration::from_secs(12);
/// Oyuna geçilmesi en çok bu kadar beklenir.
const BEKLEME: Duration = Duration::from_secs(5 * 60);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sonuc {
    pub at: i64,
    pub oyun: String,
    /// GMID açıkken / uykudayken ortalama FPS.
    pub acik: f32,
    pub kapali: f32,
    /// En yavaş yüzde 1'lik karelerin FPS'i (takılmalar burada görünür).
    pub acik_dip: f32,
    pub kapali_dip: f32,
    /// GMID'in götürdüğü pay (yüzde; eksi çıkarsa 0).
    pub kayip: f32,
    /// Klip kaydının o sıradaki kare hızı (0: kayıt kapalı).
    pub kayit_fps: u32,
    /// Kaydı sıkıştıran: "NVIDIA" / "AMD" / "Intel" / "İşlemci".
    #[serde(default)]
    pub kodlayici: String,
    /// yok | az | belirgin | belirsiz | sinir
    pub karar: String,
    /// GMID açıkken parçalarının yükü (en çok yoran önce).
    #[serde(default)]
    pub yuk: Vec<crate::yuk::Yuk>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Durum {
    /// bos | bekliyor | olcuyor | bitti | hata
    pub asama: &'static str,
    /// Ölçülürken yapılan iş ve ilerleme (0–100).
    pub yazi: String,
    pub yuzde: u32,
    pub sonuc: Option<Sonuc>,
}

#[derive(Default)]
struct Ic {
    durum: Durum,
    calisiyor: bool,
    iptal: bool,
}

#[derive(Default)]
pub struct Etki {
    ic: Mutex<Ic>,
}

/// Kare sürelerinden ortalama FPS ve en yavaş yüzde 1'in FPS'i.
pub fn ozet(ms: &[f64]) -> Option<(f32, f32)> {
    if ms.len() < 50 {
        return None;
    }
    let ort = 1000.0 * ms.len() as f64 / ms.iter().sum::<f64>();
    let mut s = ms.to_vec();
    s.sort_by(f64::total_cmp);
    let kac = (s.len() / 100).max(1);
    let dip = 1000.0 * kac as f64 / s[s.len() - kac..].iter().sum::<f64>();
    Some((ort as f32, dip as f32))
}

/// Üç ölçümden (açık, kapalı, açık) sonuç. `hz`: ekranların yenileme hızları.
pub fn degerlendir(
    oyun: String,
    a1: &[f64],
    b: &[f64],
    a2: &[f64],
    (kayit_fps, kodlayici): (u32, String),
    hz: &[u32],
) -> Option<Sonuc> {
    let (f1, _) = ozet(a1)?;
    let (f2, _) = ozet(a2)?;
    let (kapali, kapali_dip) = ozet(b)?;
    let hepsi: Vec<f64> = a1.iter().chain(a2).copied().collect();
    let (_, acik_dip) = ozet(&hepsi)?;
    // Kare sayısıyla değil süreyle eşit pay: iki açık ölçümün ortalaması.
    let acik = (f1 + f2) / 2.0;
    let kayip = ((kapali - acik) / kapali * 100.0).max(0.0);
    let oynama = (f1 - f2).abs() / acik * 100.0;
    let sinirda = |f: f32| hz.iter().any(|h| *h > 0 && (f - *h as f32).abs() <= 1.5);
    let karar = if sinirda(acik) && sinirda(kapali) {
        "sinir"
    } else if oynama > 12.0 && oynama > kayip {
        "belirsiz"
    } else if kayip < 3.0 {
        "yok"
    } else if kayip < 8.0 {
        "az"
    } else {
        "belirgin"
    };
    Some(Sonuc {
        at: crate::util::now_ms(),
        oyun,
        acik,
        kapali,
        acik_dip,
        kapali_dip,
        kayip,
        kayit_fps,
        kodlayici,
        karar: karar.into(),
        yuk: Vec::new(),
    })
}

/// Sonucun tek cümlesi (oyunun üstünde çıkan bildirim).
fn cumle(s: &Sonuc) -> String {
    let f = format!("GMID açıkken {:.0}, uykudayken {:.0} FPS", s.acik, s.kapali);
    match s.karar.as_str() {
        "yok" => format!("GMID oyununu yavaşlatmıyor. {f}."),
        "az" => format!("GMID'in etkisi küçük (%{:.0}). {f}.", s.kayip),
        "belirgin" => format!(
            "GMID FPS'i %{:.0} düşürüyor. {f}. Hangi parçası olduğu Oyun Modu'nda yazıyor.",
            s.kayip
        ),
        "sinir" => {
            format!("Oyunun kare hızı ekranının hızında sabit; GMID onu düşürmüyor. {f}.")
        }
        _ => "Ölçüm sırasında sahne çok değişti; sabit bir yerde durup yeniden dene.".into(),
    }
}

/// Üç ölçümde de yeterince kare gönderen program: öndeki, o değilse en çok kare gönderen.
fn sec(ondeki: u32, olcumler: &[HashMap<u32, Vec<f64>>; 3]) -> Option<u32> {
    let yeter = |p: u32| {
        olcumler
            .iter()
            .all(|m| m.get(&p).is_some_and(|v| v.len() >= 50))
    };
    if yeter(ondeki) {
        return Some(ondeki);
    }
    olcumler[0]
        .iter()
        .filter(|(p, _)| yeter(**p))
        .max_by_key(|(_, v)| v.len())
        .map(|(p, _)| *p)
}

impl Etki {
    fn kilit(&self) -> std::sync::MutexGuard<'_, Ic> {
        self.ic.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Şu anki durum; test hiç çalışmadıysa kayıtlı son sonuç.
    pub fn durum(&self, app: &AppHandle) -> Durum {
        let mut d = self.kilit().durum.clone();
        if d.asama.is_empty() {
            d.asama = "bos";
        }
        if d.sonuc.is_none() {
            d.sonuc = app.state::<crate::db::Db>().setting_json(KEY);
        }
        d
    }

    fn yaz(&self, app: &AppHandle, asama: &'static str, yazi: impl Into<String>, yuzde: u32) {
        {
            let mut g = self.kilit();
            g.durum = Durum {
                asama,
                yazi: yazi.into(),
                yuzde,
                sonuc: None,
            };
        }
        let _ = app.emit("fps-etki", self.durum(app));
    }

    /// Test şu an ölçüyor mu (oyun beklenirken değil): ölçüm aracını başkası kapatmasın.
    pub fn olcuyor(&self) -> bool {
        let g = self.kilit();
        g.calisiyor && g.durum.asama == "olcuyor"
    }

    pub fn iptal(&self) {
        self.kilit().iptal = true;
    }

    fn iptal_mi(&self) -> bool {
        self.kilit().iptal
    }

    pub fn basla(&self, app: &AppHandle) -> Result<(), String> {
        {
            let mut g = self.kilit();
            if g.calisiyor {
                return Ok(());
            }
            g.calisiyor = true;
            g.iptal = false;
        }
        self.yaz(app, "bekliyor", "Oyununa geç ve sabit bir yerde dur.", 0);
        let app = app.clone();
        std::thread::spawn(move || {
            let me = app.state::<Etki>();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.calis(&app)))
                .unwrap_or_else(|_| Err("Test beklenmedik durdu".into()));
            // Ne olursa olsun GMID uyanır, kayıt geri gelir, ölçüm aracı kapanır.
            crate::uyku::durgun_yap(&app, false);
            app.state::<Replay>().devam(&app);
            let root = app.state::<crate::paths::DataDir>().root().to_path_buf();
            app.state::<crate::perf::Perf>().presentmon.stop(&root);
            match r {
                Ok(s) => {
                    crate::log!("FPS etkisi: {s:?}");
                    if let Ok(j) = serde_json::to_string(&s) {
                        let _ = app.state::<crate::db::Db>().set_setting(KEY, &j);
                    }
                    crate::overlay::show_toast(&app, "bolt", "FPS testi bitti", cumle(&s));
                    me.yaz(&app, "bitti", "", 100);
                }
                Err(e) => {
                    crate::log!("FPS etkisi ölçülemedi: {e}");
                    let iptal = me.iptal_mi();
                    if !iptal {
                        crate::overlay::show_toast(&app, "bolt", "FPS testi yarıda kaldı", &*e);
                    }
                    me.yaz(&app, if iptal { "bos" } else { "hata" }, e, 0);
                }
            }
            me.kilit().calisiyor = false;
        });
        Ok(())
    }

    /// Oyun öne gelene kadar bekler: kütüphanedeki bir oyun ya da ekranı kaplayan bir program.
    fn oyunu_bekle(&self, app: &AppHandle) -> Result<u32, String> {
        let basla = Instant::now();
        let mut son = None;
        while basla.elapsed() < BEKLEME {
            if self.iptal_mi() {
                return Err("İptal edildi".into());
            }
            std::thread::sleep(Duration::from_secs(1));
            let onde = crate::panel::ondeki_program().filter(|p| {
                Some(*p) == son
                    || crate::panel::foreground_fullscreen()
                    || app
                        .state::<crate::games::Games>()
                        .oyun_mu(&app.state::<crate::db::Db>(), *p)
            });
            // İki saniye üst üste aynı pencere (Alt+Tab arasında yanlış pencere seçilmesin).
            if onde.is_some() && onde == son {
                return Ok(onde.unwrap_or_default());
            }
            son = onde;
        }
        Err("Beş dakika içinde öne gelen bir oyun görülmedi".into())
    }

    /// `sure` boyunca kare sürelerini program program toplar. Önce `OTURMA` kadar bekler.
    fn topla(
        &self,
        app: &AppHandle,
        pid: u32,
        sure: Duration,
        (yazi, bas, son): (&str, u32, u32),
    ) -> Result<HashMap<u32, Vec<f64>>, String> {
        let perf = app.state::<crate::perf::Perf>();
        let root = app.state::<crate::paths::DataDir>().root().to_path_buf();
        let mut out: HashMap<u32, Vec<f64>> = HashMap::new();
        let basla = Instant::now();
        let bitis = OTURMA + sure;
        let mut gorulen = basla + OTURMA;
        let mut disarida = 0;
        while basla.elapsed() < bitis {
            if self.iptal_mi() {
                return Err("İptal edildi".into());
            }
            let _ = perf.presentmon.sample(&root, Some(pid));
            let st = perf.presentmon.status(&root, false);
            if matches!(
                st.state,
                crate::fps::State::Permission | crate::fps::State::Error
            ) {
                return Err(st.message.unwrap_or_else(|| "FPS ölçülemedi".into()));
            }
            let yeni: Vec<Frame> = perf.presentmon.kareler(gorulen);
            if let Some(f) = yeni.last() {
                gorulen = f.at;
            }
            for f in yeni {
                out.entry(f.pid).or_default().push(f.ms);
            }
            disarida = if crate::panel::ondeki_program() == Some(pid) {
                0
            } else {
                disarida + 1
            };
            if disarida > 6 {
                return Err("Oyundan çıkıldı; test bitene kadar oyunda kal".into());
            }
            let oran = basla.elapsed().as_secs_f32() / bitis.as_secs_f32();
            self.yaz(
                app,
                "olcuyor",
                yazi,
                bas + ((son - bas) as f32 * oran.min(1.0)) as u32,
            );
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(out)
    }

    fn calis(&self, app: &AppHandle) -> Result<Sonuc, String> {
        let pid = self.oyunu_bekle(app)?;
        self.yaz(app, "olcuyor", "Hazırlanıyor", 0);
        crate::overlay::show_toast(
            app,
            "bolt",
            "FPS testi başladı",
            "Bir dakika sabit bir yerde dur; bitince haber vereceğim.",
        );
        let kayit = app.state::<Replay>();
        // Klip kaydı açıksa oyunla birlikte başlamasına ya da hafiflemesine zaman tanınır.
        let bekle = Instant::now();
        while kayit.acik_mi(app)
            && !crate::oyunda::etkin()
            && !kayit.oyuna_hazir(app)
            && bekle.elapsed() < Duration::from_secs(15)
        {
            if self.iptal_mi() {
                return Err("İptal edildi".into());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let kayit_var = kayit.kaydediyor();
        let st = kayit.status(app);
        let kayit_bilgi = if kayit_var {
            (st.fps, st.encoder.unwrap_or_default())
        } else {
            (0, String::new())
        };
        // Test panelden başlatıldıysa panelin az önce kapattığı ölçüm aracının kapanışı bitsin: geç kalan kapatma
        // yeni ölçümü de durdururdu.
        std::thread::sleep(Duration::from_secs(3));
        // Bildirim ekrandan gitsin, ölçüm aracı açılsın.
        let root = app.state::<crate::paths::DataDir>().root().to_path_buf();
        let perf = app.state::<crate::perf::Perf>();
        let _ = perf.presentmon.sample(&root, Some(pid));
        std::thread::sleep(OTURMA);
        let olcum = crate::yuk::Olcum::basla();
        let a1 = self.topla(app, pid, OLCUM, ("GMID açık", 0, 24))?;
        let yuk = olcum.bitir();
        crate::uyku::durgun_yap(app, true);
        if kayit_var {
            kayit.askiya_al(app);
        }
        let b = self.topla(app, pid, OLCUM * 2, ("GMID uykuda", 24, 70))?;
        crate::uyku::durgun_yap(app, false);
        kayit.devam(app);
        if kayit_var && !kayit.kaydediyor() {
            return Err("Klip kaydı yeniden başlamadı".into());
        }
        let a2 = self.topla(app, pid, OLCUM, ("GMID yine açık", 70, 100))?;
        let hepsi = [a1, b, a2];
        let p = sec(pid, &hepsi).ok_or(
            "Oyundan kare bilgisi gelmedi; Oyun Modu'ndaki \"FPS'i dene\" nedenini gösterir",
        )?;
        let ad = perf.presentmon.adi(p).unwrap_or_default();
        let ad = ad
            .strip_suffix(".exe")
            .or_else(|| ad.strip_suffix(".EXE"))
            .unwrap_or(&ad)
            .to_string();
        degerlendir(
            ad,
            &hepsi[0][&p],
            &hepsi[1][&p],
            &hepsi[2][&p],
            kayit_bilgi,
            &crate::replay::monitor_hz(),
        )
        .map(|s| Sonuc { yuk, ..s })
        .ok_or_else(|| "Yeterli kare toplanamadı".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sabit(fps: f64, n: usize) -> Vec<f64> {
        vec![1000.0 / fps; n]
    }

    #[test]
    fn ozet_ortalama_ve_en_yavas_kareler() {
        let mut v = sabit(100.0, 990);
        v.extend(sabit(20.0, 10));
        let (ort, dip) = ozet(&v).unwrap();
        assert!((ort - 96.15).abs() < 0.1, "{ort}");
        assert!((dip - 20.0).abs() < 0.1, "{dip}");
        assert!(ozet(&sabit(60.0, 20)).is_none());
    }

    #[test]
    fn kararlar() {
        let d = |a1: f64, b: f64, a2: f64, hz: &[u32]| {
            degerlendir(
                "oyun".into(),
                &sabit(a1, 600),
                &sabit(b, 1200),
                &sabit(a2, 600),
                (72, "NVIDIA".into()),
                hz,
            )
            .unwrap()
        };
        let s = d(90.0, 120.0, 90.0, &[144]);
        assert_eq!(s.karar, "belirgin");
        assert!((s.kayip - 25.0).abs() < 0.1);
        assert_eq!(d(114.0, 120.0, 114.0, &[144]).karar, "az");
        // Kayıt açıkken biraz yüksek çıkması gürültüdür: kayıp eksi gösterilmez.
        let s = d(121.0, 120.0, 121.0, &[144]);
        assert_eq!((s.karar.as_str(), s.kayip), ("yok", 0.0));
        // Sahne değişti: iki açık ölçüm birbirini tutmuyor.
        assert_eq!(d(80.0, 120.0, 150.0, &[60]).karar, "belirsiz");
        // Ekran hızına kilitli.
        assert_eq!(d(143.6, 144.0, 143.8, &[144, 60]).karar, "sinir");
    }

    #[test]
    fn oyun_ondeki_degilse_en_cok_kare_gonderen() {
        let m = |l: &[(u32, usize)]| -> HashMap<u32, Vec<f64>> {
            l.iter().map(|(p, n)| (*p, sabit(60.0, *n))).collect()
        };
        let o = [
            m(&[(1, 900), (2, 300)]),
            m(&[(1, 900), (2, 300)]),
            m(&[(1, 900), (2, 300)]),
        ];
        assert_eq!(sec(2, &o), Some(2));
        assert_eq!(sec(9, &o), Some(1));
        // Bir ölçümde hiç kare göndermeyen seçilmez.
        let o = [m(&[(1, 900)]), m(&[]), m(&[(1, 900)])];
        assert_eq!(sec(1, &o), None);
    }
}
