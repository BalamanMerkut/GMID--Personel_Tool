// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! VB-CABLE'ı tek tıkla kurma. Program resmî siteden (vb-audio.com) iner, imzası denetlenir, kurulumu Windows'un
//! yönetici izniyle çalışır (izin penceresi bir kez çıkar). Kurulum varsayılan hoparlörü ya da mikrofonu kabloya
//! çevirirse eskisine döndürülür. GMID kabloyu hiç kaldırmaz; yalnız kendi indirdiği kurulum dosyasını siler.

use crate::audio::{Audio, AudioState};
use crate::downloader::tools;
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const SAYFA: &str = "https://vb-audio.com/Cable/";
const DEPO: &str = "https://download.vb-audio.com/Download_CABLE/";
/// Sayfa okunamazsa bilinen paket.
const BILINEN: &str = "VBCABLE_Driver_Pack43.zip";
const KURULUM: &str = "VBCABLE_Setup_x64.exe";
const IMZASIZ: u32 = 41;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sonuc {
    /// Kablo göründü; değilse bilgisayar yeniden başlatılmalı.
    pub hazir: bool,
}

/// Sayfadaki en yeni sürücü paketinin adı.
pub fn paket_adi(html: &str) -> Option<String> {
    const ON: &str = "VBCABLE_Driver_Pack";
    html.match_indices(ON)
        .filter_map(|(i, _)| {
            let kalan = &html[i + ON.len()..];
            let n: String = kalan.chars().take_while(char::is_ascii_digit).collect();
            (kalan[n.len()..].starts_with(".zip") && n.len() < 5)
                .then(|| n.parse::<u32>().ok())
                .flatten()
        })
        .max()
        .map(|n| format!("{ON}{n}.zip"))
}

/// Kurulumdan önceki varsayılanlar; kabloya çevrilmişse (hoparlör, mikrofon) geri konacak aygıtlar.
fn geri_konacaklar(once: &AudioState, simdi: &AudioState) -> Vec<String> {
    let bak = |o: &[crate::audio::Device], s: &[crate::audio::Device]| {
        let eski = o
            .iter()
            .find(|d| d.is_default && !super::is_virtual(&d.name))?;
        let yeni = s.iter().find(|d| d.is_default)?;
        (super::is_virtual(&yeni.name) && s.iter().any(|d| d.id == eski.id))
            .then(|| eski.id.clone())
    };
    [
        bak(&once.outputs, &simdi.outputs),
        bak(&once.inputs, &simdi.inputs),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Paketin bütün dosyaları tek klasöre (sürücü dosyaları kurulum programının yanında olmalı).
fn ac(zip: &Path, hedef: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "İnen dosya bozuk; yeniden dene")?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(ad) = e
            .enclosed_name()
            .and_then(|p| p.file_name().map(|n| n.to_owned()))
        else {
            continue;
        };
        if e.is_dir() {
            continue;
        }
        let mut o = std::fs::File::create(hedef.join(ad)).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut o).map_err(|e| e.to_string())?;
    }
    if !hedef.join(KURULUM).is_file() {
        return Err("İnen pakette kurulum programı yok; sitesinden elle kurabilirsin".into());
    }
    Ok(())
}

fn betik(klasor: &Path) -> String {
    let d = klasor.to_string_lossy().replace('\'', "''");
    format!(
        "# GMID Tool: VB-CABLE sanal ses kablosunu kurar (imzası geçerliyse).\r\n\
         $ErrorActionPreference = 'Stop'\r\n\
         Set-Location -LiteralPath '{d}'\r\n\
         $kurulum = Join-Path '{d}' '{KURULUM}'\r\n\
         if ((Get-AuthenticodeSignature -LiteralPath $kurulum).Status -ne 'Valid') {{ exit {IMZASIZ} }}\r\n\
         $p = Start-Process -FilePath $kurulum -ArgumentList '-i','-h' -Wait -PassThru\r\n\
         exit $p.ExitCode\r\n"
    )
}

pub fn kur(app: &AppHandle, root: &Path) -> Result<Sonuc, String> {
    if !cfg!(windows) {
        return Err("Sanal kablo yalnız Windows'ta kurulur".into());
    }
    if super::devices().cable.is_some() {
        return Ok(Sonuc { hazir: true });
    }
    let bildir = |asama: &str, oran: f64| {
        let _ = app.emit(
            "kablo-kurulum",
            serde_json::json!({ "asama": asama, "oran": oran }),
        );
    };
    let ses = app.state::<Audio>();
    let once = ses.state().unwrap_or_default();
    let klasor = tools::dir(root).join("vbcable");
    let _ = std::fs::remove_dir_all(&klasor);
    std::fs::create_dir_all(&klasor).map_err(|e| e.to_string())?;
    let r = indir_kur(&klasor, &bildir);
    // Kurulum dosyaları artık gerekmez (sürücü Windows'a kopyalandı).
    let _ = std::fs::remove_dir_all(&klasor);
    let kod = r?;
    crate::log!("VB-CABLE kurulumu bitti (kod {kod})");
    bildir("bekle", 0.0);
    let bas = Instant::now();
    while bas.elapsed() < Duration::from_secs(20) {
        if super::devices().cable.is_some() {
            // Windows varsayılanı aygıt göründükten biraz sonra değiştirir.
            std::thread::sleep(Duration::from_millis(1500));
            for id in geri_konacaklar(&once, &ses.state().unwrap_or_default()) {
                if let Err(e) = ses.set_default(id) {
                    crate::log!("VB-CABLE: varsayılan aygıt geri alınamadı: {e}");
                }
            }
            return Ok(Sonuc { hazir: true });
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(Sonuc { hazir: false })
}

fn indir_kur(klasor: &Path, bildir: &dyn Fn(&str, f64)) -> Result<u32, String> {
    bildir("indir", 0.0);
    let ajan = crate::net::agent(Duration::from_secs(10), Duration::from_secs(20));
    let ad = ajan
        .get(SAYFA)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_to_string().ok())
        .and_then(|h| paket_adi(&h))
        .unwrap_or_else(|| BILINEN.to_string());
    let zip = klasor.join("paket.zip");
    tools::download(&format!("{DEPO}{ad}"), &zip, |d, t| {
        bildir("indir", if t > 0 { d as f64 / t as f64 } else { 0.0 })
    })
    .map_err(|e| format!("VB-CABLE indirilemedi: {e}"))?;
    ac(&zip, klasor)?;
    bildir("izin", 0.0);
    match crate::util::run_elevated_ps("vbcable-kur.ps1", &betik(klasor))? {
        IMZASIZ => Err("Kurulum programının imzası doğrulanamadı, çalıştırılmadı. Sitesinden elle kurabilirsin".into()),
        k => Ok(k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Device;

    #[test]
    fn en_yeni_paket() {
        let h = r#"<a href="https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack43.zip">
            <a href="/Download_CABLE/VBCABLE_Driver_Pack45.zip"> VBCABLE_Driver_Pack99.exe VBCABLE_Driver_Pack.zip"#;
        assert_eq!(paket_adi(h).as_deref(), Some("VBCABLE_Driver_Pack45.zip"));
        assert_eq!(paket_adi("<html>"), None);
    }

    #[test]
    fn varsayilan_yalniz_kabloya_gectiyse_donulur() {
        let d = |id: &str, name: &str, is_default| Device {
            id: id.into(),
            name: name.into(),
            is_default,
            level: 1.0,
            muted: false,
        };
        let once = AudioState {
            outputs: vec![d("k", "Kulaklık", true)],
            inputs: vec![d("m", "Mikrofon", true)],
            ..Default::default()
        };
        let simdi = AudioState {
            outputs: vec![d("k", "Kulaklık", false), d("c", "CABLE Input", true)],
            inputs: vec![d("m", "Mikrofon", true), d("o", "CABLE Output", false)],
            ..Default::default()
        };
        assert_eq!(geri_konacaklar(&once, &simdi), ["k"]);
        assert!(geri_konacaklar(&simdi, &simdi).is_empty());
    }

    #[test]
    fn paket_tek_klasore_acilir_ve_betik_kacislidir() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("gmid-kablo-{}", crate::util::new_id()));
        std::fs::create_dir_all(&d).unwrap();
        let yol = d.join("p.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&yol).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("alt/VBCABLE_Setup_x64.exe", o).unwrap();
        z.write_all(b"x").unwrap();
        z.start_file("../../kotu.txt", o).unwrap();
        z.finish().unwrap();
        ac(&yol, &d).unwrap();
        assert!(d.join(KURULUM).is_file());
        assert!(!d.join("kotu.txt").exists());
        std::fs::remove_dir_all(&d).unwrap();
        assert!(betik(Path::new("C:\\O'Neil")).contains("'C:\\O''Neil'"));
    }
}
