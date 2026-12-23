// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! GMID'in hangi parçası bilgisayarı ne kadar yoruyor: kendi süreçlerinin (ve bu bilgisayarda çalışıyorsa GMID
//! sunucusunun) iki an arasındaki işlemci ve ekran kartı kullanımı. `herkes` ile bütün programlar.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Yuk {
    pub ad: String,
    /// Bütün işlemcinin yüzdesi.
    pub islemci: f32,
    /// Ekran kartının yüzdesi.
    pub ekran: f32,
}

/// Bir sürecin iki an arasındaki yükü (yüzde).
#[derive(Clone, Debug)]
pub struct Surec {
    pub pid: u32,
    pub exe: String,
    pub islemci: f64,
    pub ekran: f64,
    pub gmid: bool,
}

/// GMID'in kendi süreçleri, parça parça.
pub fn bizimkiler(l: &[Surec]) -> Vec<Yuk> {
    topla(
        l.iter()
            .filter(|s| s.gmid)
            .map(|s| (s.exe.clone(), s.islemci, s.ekran)),
    )
}

/// Süreç adından anlaşılır parça adı.
fn parca(exe: &str) -> &'static str {
    let e = exe.to_lowercase();
    let var = |s: &str| e.contains(s);
    if var("msedgewebview2") {
        "GMID pencereleri"
    } else if var("ffmpeg") {
        "Klip kaydı"
    } else if var("whisper") || var("llama") {
        "Sesle yazma modeli"
    } else if var("gmid-sunucu") {
        "Sunucu ve Discord botu"
    } else if var("cloudflared") {
        "Arkadaş tüneli"
    } else if var("yt-dlp") || var("aria2") || var("deno") {
        "İndirici"
    } else if var("gmid") {
        "GMID çekirdeği (ses dinleme dahil)"
    } else {
        "Diğer yardımcılar"
    }
}

/// Aynı parçanın süreçleri toplanır; en çok yoran önce, yok denecek kadar azı listelenmez.
fn topla(l: impl IntoIterator<Item = (String, f64, f64)>) -> Vec<Yuk> {
    let mut v: Vec<Yuk> = Vec::new();
    for (exe, i, e) in l {
        let ad = parca(&exe);
        match v.iter_mut().find(|y| y.ad == ad) {
            Some(y) => {
                y.islemci += i as f32;
                y.ekran += e as f32;
            }
            None => v.push(Yuk {
                ad: ad.into(),
                islemci: i as f32,
                ekran: e as f32,
            }),
        }
    }
    v.retain(|y| y.islemci >= 0.1 || y.ekran >= 0.1);
    v.sort_by(|a, b| (b.islemci + b.ekran).total_cmp(&(a.islemci + a.ekran)));
    v
}

#[cfg(windows)]
pub use win::Olcum;

#[cfg(windows)]
mod win {
    use super::{bizimkiler, Surec, Yuk};
    use std::collections::HashMap;
    use std::time::Instant;
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// Süreç: adı, harcadığı işlemci süresi (100 ns), GMID'in mi.
    type Surecler = HashMap<u32, (String, u64, bool)>;

    /// Ölçümün başı; `bitir` farkı söyler.
    pub struct Olcum {
        an: Instant,
        sureler: Surecler,
        ekran: Option<crate::perf::EkranSayaci>,
        /// Yalnız GMID değil, bütün programlar.
        herkes: bool,
    }

    fn sureler(herkes: bool) -> Surecler {
        let l = crate::oncelik::surecler();
        let bizim = crate::oncelik::soy(&l, std::process::id());
        // Sunucunun başlattıkları (şarkı indirme) da onun yüküdür.
        let sunucu: Vec<u32> = l
            .iter()
            .filter(|(_, _, ad)| ad.to_lowercase().starts_with("gmid-sunucu"))
            .flat_map(|(p, _, _)| crate::oncelik::soy(&l, *p))
            .collect();
        l.into_iter()
            .filter(|(p, _, ad)| *p != 0 && !ad.eq_ignore_ascii_case("PresentMon.exe"))
            .filter_map(|(p, _, ad)| {
                let ad = if sunucu.contains(&p) {
                    "gmid-sunucu".into()
                } else {
                    ad
                };
                let gmid = bizim.contains(&p) || sunucu.contains(&p);
                (herkes || gmid).then_some(())?;
                Some((p, (ad, sure(p)?, gmid)))
            })
            .collect()
    }

    /// Sürecin harcadığı işlemci süresi (100 ns).
    fn sure(pid: u32) -> Option<u64> {
        let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut t = [FILETIME::default(); 4];
            let [a, b, c, d] = &mut t;
            let ok = GetProcessTimes(h, a, b, c, d).is_ok();
            let _ = CloseHandle(h);
            ok.then(|| n(t[2]) + n(t[3]))
        }
    }

    impl Olcum {
        fn yeni(herkes: bool) -> Self {
            Self {
                an: Instant::now(),
                sureler: sureler(herkes),
                ekran: crate::perf::EkranSayaci::ac(),
                herkes,
            }
        }

        pub fn basla() -> Self {
            Self::yeni(false)
        }

        /// Bütün programlar için ("Bilgisayarın oyuna hazır mı?").
        pub fn herkes() -> Self {
            Self::yeni(true)
        }

        pub fn bitir(self) -> Vec<Yuk> {
            bizimkiler(&self.ham())
        }

        pub fn ham(self) -> Vec<Surec> {
            let gecen = self.an.elapsed().as_secs_f64().max(0.1);
            let cekirdek = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
            let ekran = self.ekran.map(|e| e.oku()).unwrap_or_default();
            sureler(self.herkes)
                .into_iter()
                .map(|(p, (ad, son, gmid))| {
                    let ilk = self.sureler.get(&p).map_or(son, |(_, i, _)| *i);
                    let i = son.saturating_sub(ilk) as f64 / 1e7 / gecen / cekirdek * 100.0;
                    Surec {
                        pid: p,
                        exe: ad,
                        islemci: i,
                        ekran: ekran.get(&p).copied().unwrap_or(0.0),
                        gmid,
                    }
                })
                .collect()
        }
    }
}

#[cfg(not(windows))]
pub struct Olcum;

#[cfg(not(windows))]
impl Olcum {
    pub fn basla() -> Self {
        Self
    }
    pub fn herkes() -> Self {
        Self
    }
    pub fn bitir(self) -> Vec<Yuk> {
        Vec::new()
    }
    pub fn ham(self) -> Vec<Surec> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parcalar_toplanir_ve_siralanir() {
        let l = [
            ("gmid-tool.exe", 0.4, 0.0),
            ("msedgewebview2.exe", 1.0, 3.0),
            ("msedgewebview2.exe", 0.5, 6.0),
            ("gmid-sunucu-windows-x64.exe", 0.2, 0.0),
            ("whisper-server.exe", 0.0, 0.01),
        ];
        let v = topla(l.map(|(a, i, e)| (a.to_string(), i, e)));
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v[0].ad, "GMID pencereleri");
        assert!((v[0].ekran - 9.0).abs() < 0.01 && (v[0].islemci - 1.5).abs() < 0.01);
        assert_eq!(v[1].ad, "GMID çekirdeği (ses dinleme dahil)");
        assert_eq!(v[2].ad, "Sunucu ve Discord botu");
    }
}
