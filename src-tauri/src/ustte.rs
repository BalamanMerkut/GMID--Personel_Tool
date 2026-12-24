// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyunun üstünde duran pencereler. Tam ekran oyunun üstünde (saydam bile olsa) bir pencere varsa Windows görüntüyü
//! ekrana doğrudan veremez; bu FPS'i düşürebilir ama hiçbir programın ekran kartı yüzdesinde görünmez.

use serde::Serialize;

/// Oyunun üstünde duran bir programın kaç bakışta orada olduğu.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ustteki {
    pub ad: String,
    /// Bakışların yüzdesi.
    pub oran: u32,
}

/// Bir oyun boyunca toplanan bakışlar.
#[derive(Clone, Debug, Default)]
pub struct Sayim {
    bakis: u32,
    l: Vec<(String, u32)>,
}

impl Sayim {
    /// Bir bakışta görülen exe adlarını ekler (aynı programın birden çok penceresi bir sayılır).
    pub fn ekle(&mut self, exeler: &[String]) {
        self.bakis += 1;
        let mut adlar: Vec<String> = exeler.iter().map(|e| ad(e)).collect();
        adlar.sort();
        adlar.dedup();
        for a in adlar {
            match self.l.iter_mut().find(|(x, _)| *x == a) {
                Some((_, n)) => *n += 1,
                None => self.l.push((a, 1)),
            }
        }
    }

    /// Gelip geçen bildirimler değil, en az üç bakışın üçte birinde orada duranlar.
    pub fn duranlar(&self) -> Vec<Ustteki> {
        if self.bakis < 3 {
            return Vec::new();
        }
        let mut v: Vec<Ustteki> = self
            .l
            .iter()
            .map(|(ad, n)| Ustteki {
                ad: ad.clone(),
                oran: n * 100 / self.bakis,
            })
            .filter(|u| u.oran >= 33)
            .collect();
        v.sort_by(|a, b| b.oran.cmp(&a.oran).then_with(|| a.ad.cmp(&b.ad)));
        v.truncate(4);
        v
    }
}

fn ad(exe: &str) -> String {
    let e = exe.to_lowercase();
    if e.starts_with("gmid") {
        "GMID".into()
    } else if e == "explorer.exe" {
        "Windows görev çubuğu".into()
    } else {
        crate::hekim::program_adi(&e)
    }
}

/// Öndeki tam ekran oyunun üstünde görünen pencerelerin exe adları. Önde tam ekran oyun yoksa `None`.
#[cfg(windows)]
pub fn bak(oyunlar: &[u32]) -> Option<Vec<String>> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible,
    };

    struct Gezi {
        oyun: HWND,
        kutu: RECT,
        bulundu: bool,
        pidler: Vec<u32>,
    }
    fn sahibi(h: HWND) -> u32 {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        pid
    }
    // Pencereler üstten alta gelir: oyuna varınca durulur.
    unsafe extern "system" fn her(h: HWND, p: LPARAM) -> BOOL {
        let g = &mut *(p.0 as *mut Gezi);
        if h == g.oyun {
            g.bulundu = true;
            return false.into();
        }
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return true.into();
        }
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED,
            &mut gizli as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
        let mut r = RECT::default();
        if gizli != 0 || GetWindowRect(h, &mut r).is_err() {
            return true.into();
        }
        let en = r.right.min(g.kutu.right) - r.left.max(g.kutu.left);
        let boy = r.bottom.min(g.kutu.bottom) - r.top.max(g.kutu.top);
        // Birkaç piksellik yardımcı pencereler görünmez sayılır.
        if en > 8 && boy > 8 {
            g.pidler.push(sahibi(h));
        }
        true.into()
    }

    let (pid, _) = crate::games::procs::foreground_fullscreen()?;
    if !oyunlar.contains(&pid) {
        return None;
    }
    let mut g = unsafe {
        let oyun = GetForegroundWindow();
        let mut kutu = RECT::default();
        if sahibi(oyun) != pid || GetWindowRect(oyun, &mut kutu).is_err() {
            return None;
        }
        Gezi {
            oyun,
            kutu,
            bulundu: false,
            pidler: Vec::new(),
        }
    };
    // Erken durunca hata döner; sonucu `bulundu` söyler.
    let _ = unsafe { EnumWindows(Some(her), LPARAM(&mut g as *mut _ as isize)) };
    g.bulundu.then(|| {
        g.pidler
            .iter()
            .filter(|p| **p != pid)
            .filter_map(|p| crate::games::procs::exe_of(*p))
            .collect()
    })
}

#[cfg(not(windows))]
pub fn bak(_oyunlar: &[u32]) -> Option<Vec<String>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duran_pencere_gelip_gecenden_ayrilir() {
        let mut s = Sayim::default();
        let e = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        s.ekle(&e(&["discord.exe", "Discord.exe", "explorer.exe"]));
        s.ekle(&e(&["discord.exe"]));
        assert!(s.duranlar().is_empty(), "iki bakış yetmez");
        s.ekle(&e(&["discord.exe", "gmid-tool.exe"]));
        s.ekle(&e(&["gmid-tool.exe"]));
        assert_eq!(
            s.duranlar(),
            vec![
                Ustteki {
                    ad: "Discord".into(),
                    oran: 75
                },
                Ustteki {
                    ad: "GMID".into(),
                    oran: 50
                },
            ]
        );
    }
}
