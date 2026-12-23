// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! A4 Sayfa'nın "Tara" düğmesi: yazıcının tarayıcısını Windows'un kendi arabirimiyle (WIA) çalıştırır; kaliteyi ve
//! alanı uygulama seçer. Yalnız kullanıcı basınca tarar. Taranan resim (kimlik olabilir) geçici dosyadan okunur
//! okunmaz silinir; saklanmaz, günlüğe yalnız hata kodu yazılır.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BETIK: &str = include_str!("tara.ps1");
/// Yavaş ağ yazıcısında 600 dpi bile bu sürede biter.
const SURE: Duration = Duration::from_secs(180);
/// Kullanıcı vazgeçti: arayüz bunu hata diye göstermez.
const VAZGECILDI: &str = "vazgecildi";

/// Süren taramanın işlem numarası (yoksa 0).
static ISLEM: AtomicU32 = AtomicU32::new(0);
/// Her "Vazgeç"te artar: başında okuduğu sayı değişen tarama iptal edilmiştir.
static IPTAL: AtomicU64 = AtomicU64::new(0);
/// Tarayıcı aynı anda tek iş yapar.
static SIRA: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tarayici {
    pub id: String,
    pub ad: String,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Sonuc {
    liste: Vec<Tarayici>,
    dpi: u32,
    hata: Option<String>,
    yazi: Option<String>,
}

/// Taramanın geçici klasörü; ne olursa olsun içindekilerle silinir.
struct Gecici(PathBuf);
impl Drop for Gecici {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// WIA hata kodunun anlaşılır karşılığı.
fn hata_yazisi(kod: &str) -> &'static str {
    match kod {
        "80210002" => "Yazıcıda kâğıt sıkışmış.",
        "80210003" => "Kâğıt besleyici boş; sayfayı camın üstüne koyup yeniden dene.",
        "80210005" => "Tarayıcı kapalı ya da bağlı değil. Yazıcıyı açıp yeniden dene.",
        "80210006" | "8021000D" => {
            "Tarayıcı şu an meşgul. Başka tarama programı açıksa kapatıp yeniden dene."
        }
        "80210007" => "Tarayıcı ısınıyor, birazdan yeniden dene.",
        "8021000A" => "Tarayıcıyla bağlantı koptu. Kablosunu ya da ağını kontrol et.",
        "80210010" => "Tarayıcının kapağı açık.",
        "80210015" => "Bağlı tarayıcı bulunamadı.",
        _ => "Tarama yapılamadı. Yazıcıyı kapatıp açtıktan sonra yeniden dene.",
    }
}

fn calistir(is: &str, klasor: &Path, ek: &[(&str, String)]) -> Result<Sonuc, String> {
    if !cfg!(windows) {
        return Err("Yalnızca Windows'ta".into());
    }
    let betik = crate::util::write_script("tara", BETIK)?;
    let dosya = klasor.join("sonuc.json");
    let mut cmd = Command::new("powershell");
    cmd.args(crate::util::ps_file_args(&betik))
        .env("GMID_IS", is)
        .env("GMID_SONUC", &dosya)
        .envs(ek.iter().map(|(k, v)| (*k, v.as_str())))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::util::hide_console(&mut cmd);
    let iptal = IPTAL.load(Ordering::SeqCst);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Tarama başlatılamadı: {e}"))?;
    ISLEM.store(child.id(), Ordering::SeqCst);
    let t0 = Instant::now();
    let bitti = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if t0.elapsed() < SURE && IPTAL.load(Ordering::SeqCst) == iptal => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => break false,
        }
    };
    if !bitti {
        crate::util::kill_tree(child.id());
        let _ = child.wait();
    }
    ISLEM.store(0, Ordering::SeqCst);
    if IPTAL.load(Ordering::SeqCst) != iptal {
        return Err(VAZGECILDI.into());
    }
    if !bitti {
        return Err("Tarayıcı 3 dakikada yanıt vermedi. Yazıcıyı kapatıp yeniden dene.".into());
    }
    let s: Sonuc = std::fs::read(&dosya)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("Tarama yapılamadı: Windows'tan yanıt gelmedi.")?;
    if let Some(kod) = &s.hata {
        crate::log!(
            "Tarama ({is}) hatası {kod}: {}",
            s.yazi.as_deref().unwrap_or_default()
        );
        return Err(hata_yazisi(kod).into());
    }
    Ok(s)
}

fn klasor() -> Result<Gecici, String> {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let d = std::env::temp_dir().join(format!("gmid-tara-{}-{ms}", std::process::id()));
    std::fs::create_dir_all(&d).map_err(|e| format!("Geçici klasör açılamadı: {e}"))?;
    Ok(Gecici(d))
}

/// BMP başlığına gerçek çözünürlüğü yazar: her tarayıcı yazmıyor, arayüz kart boyunu bundan hesaplıyor.
fn dpi_yaz(b: &mut [u8], dpi: u32) {
    if dpi == 0 || b.len() < 54 || &b[..2] != b"BM" {
        return;
    }
    let m = ((f64::from(dpi) / 0.0254).round() as u32).to_le_bytes();
    b[38..42].copy_from_slice(&m);
    b[42..46].copy_from_slice(&m);
}

pub fn liste() -> Result<Vec<Tarayici>, String> {
    let _sira = SIRA.lock().unwrap_or_else(|e| e.into_inner());
    let k = klasor()?;
    Ok(calistir("liste", &k.0, &[])?.liste)
}

/// Camın köşesinden `en`×`boy` mm'yi tarar; resmin baytları (BMP).
pub fn tara(aygit: &str, dpi: u32, en: f64, boy: f64) -> Result<Vec<u8>, String> {
    let _sira = SIRA
        .try_lock()
        .map_err(|_| "Zaten bir tarama sürüyor.".to_string())?;
    let k = klasor()?;
    let resim = k.0.join("sayfa.bmp");
    let s = calistir(
        "tara",
        &k.0,
        &[
            ("GMID_AYGIT", aygit.to_string()),
            ("GMID_DPI", dpi.clamp(100, 1200).to_string()),
            ("GMID_EN", format!("{:.0}", en.clamp(20.0, 216.0))),
            ("GMID_BOY", format!("{:.0}", boy.clamp(20.0, 356.0))),
            ("GMID_RESIM", resim.to_string_lossy().into_owned()),
        ],
    )?;
    let mut b = std::fs::read(&resim).map_err(|e| format!("Taranan resim okunamadı: {e}"))?;
    dpi_yaz(&mut b, s.dpi);
    Ok(b)
}

pub fn iptal() {
    if ISLEM.load(Ordering::SeqCst) != 0 {
        IPTAL.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_basliga_yazilir() {
        let mut b = vec![0u8; 60];
        b[..2].copy_from_slice(b"BM");
        dpi_yaz(&mut b, 600);
        assert_eq!(u32::from_le_bytes(b[38..42].try_into().unwrap()), 23622);
        assert_eq!(b[42..46], b[38..42]);
        let mut png = vec![9u8; 60];
        dpi_yaz(&mut png, 600);
        assert_eq!(png, vec![9u8; 60]);
    }

    #[test]
    fn betik_sonucu_okunur() {
        let s: Sonuc = serde_json::from_str(r#"{"liste":[{"ad":"HP","id":"{x}\\0001"}]}"#).unwrap();
        assert_eq!(s.liste[0].ad, "HP");
        let h: Sonuc = serde_json::from_str(r#"{"hata":"80210006","yazi":"meşgul"}"#).unwrap();
        assert!(hata_yazisi(h.hata.as_deref().unwrap()).contains("meşgul"));
    }

    #[test]
    fn gecici_klasor_silinir() {
        let k = klasor().unwrap();
        let d = k.0.clone();
        std::fs::write(d.join("sayfa.bmp"), b"x").unwrap();
        drop(k);
        assert!(!d.exists());
    }
}
