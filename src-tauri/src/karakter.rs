// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Karakter sesi hazırlama: bir video ya da ses dosyasından konuşma ayrılır (müzik ve gürültü karaoke
//! ayırıcısıyla atılır), sessizliklerden kesilir ve temiz konuşma parçaları olarak saklanır. Parçalar dinlenip
//! elenir, Ses Paneli'ne eklenebilir; ileride yapay zekâlı ses değiştiriciye örnek olarak verilecek.
//! Her şey bilgisayarda kalır: `Karaoke/Karakterler/<id>/`.

use crate::karaoke::{self, Karaoke};
use crate::util::{hide_console, new_id, now_ms};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::AppHandle;

const HZ: usize = 44_100;
/// Bir kaynaktan en çok bu kadarı işlenir (ayırma uzun sürer, bellek ister).
const EN_COK_SN: u32 = 15 * 60;
/// Bir seste en çok bu kadar parça.
const EN_COK_PARCA: usize = 120;
/// Ayırma sırasında kullanılan geçici şarkı kimliği; ilerleme olaylarında da bu görünür.
pub const GECICI: &str = "karakter";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Parca {
    pub dosya: String,
    pub sn: f64,
    /// Tam yol (dosyada saklanmaz).
    #[serde(default)]
    pub yol: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Karakter {
    #[serde(default)]
    pub id: String,
    pub ad: String,
    pub olusturma: i64,
    pub parcalar: Vec<Parca>,
}

fn klasor(root: &Path) -> PathBuf {
    root.join("Karaoke").join("Karakterler")
}

/// Kimlik klasör adı olarak kullanılır: yalnız harf ve rakam.
fn yer(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Geçersiz ses".into());
    }
    Ok(klasor(root).join(id))
}

fn ad_temizle(ad: &str) -> Result<String, String> {
    let ad: String = ad.trim().chars().take(40).collect();
    if ad.is_empty() {
        return Err("Bir ad yaz".into());
    }
    Ok(ad)
}

pub fn oku(root: &Path, id: &str) -> Result<Karakter, String> {
    let d = yer(root, id)?;
    let s = std::fs::read_to_string(d.join("ses.json")).map_err(|_| "Bu ses silinmiş")?;
    let mut k: Karakter = serde_json::from_str(&s).map_err(|_| "Ses kaydı okunamadı")?;
    k.id = id.to_string();
    // Klasörden elle silinenler listede kalmasın.
    k.parcalar.retain_mut(|p| {
        let yol = d.join(&p.dosya);
        p.yol = yol.to_string_lossy().into_owned();
        !p.dosya.contains(['/', '\\']) && yol.is_file()
    });
    Ok(k)
}

fn yaz(root: &Path, k: &Karakter) -> Result<(), String> {
    let d = yer(root, &k.id)?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut k = k.clone();
    for p in &mut k.parcalar {
        p.yol.clear();
    }
    let s = serde_json::to_string_pretty(&k).map_err(|e| e.to_string())?;
    let tmp = d.join("ses.json.yeni");
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, d.join("ses.json")).map_err(|e| e.to_string())
}

/// En yeni önce.
pub fn liste(root: &Path) -> Vec<Karakter> {
    let mut l: Vec<Karakter> = std::fs::read_dir(klasor(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| oku(root, &e.file_name().to_string_lossy()).ok())
        .collect();
    l.sort_by_key(|k| std::cmp::Reverse(k.olusturma));
    l
}

pub fn yeni(root: &Path, ad: &str) -> Result<Karakter, String> {
    let k = Karakter {
        id: new_id(),
        ad: ad_temizle(ad)?,
        olusturma: now_ms(),
        parcalar: vec![],
    };
    yaz(root, &k)?;
    Ok(k)
}

pub fn adlandir(root: &Path, id: &str, ad: &str) -> Result<Karakter, String> {
    let mut k = oku(root, id)?;
    k.ad = ad_temizle(ad)?;
    yaz(root, &k)?;
    oku(root, id)
}

pub fn parca_sil(root: &Path, id: &str, dosya: &str) -> Result<Karakter, String> {
    let mut k = oku(root, id)?;
    // Yalnız listedeki parçalar silinir.
    if let Some(i) = k.parcalar.iter().position(|p| p.dosya == dosya) {
        let p = k.parcalar.remove(i);
        // Dosyası zaten yoksa listeden çıkar.
        if let Err(e) = std::fs::remove_file(&p.yol) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("Parça silinemedi: {e}"));
            }
        }
        yaz(root, &k)?;
    }
    Ok(k)
}

pub fn sil(root: &Path, id: &str) -> Result<(), String> {
    let k = oku(root, id)?;
    let d = yer(root, id)?;
    for p in &k.parcalar {
        let _ = std::fs::remove_file(&p.yol);
    }
    std::fs::remove_file(d.join("ses.json")).map_err(|e| e.to_string())?;
    // İçine başka bir şey konduysa klasör kalır.
    let _ = std::fs::remove_dir(&d);
    Ok(())
}

/// Bir kaynaktan (video ya da ses) konuşma parçaları çıkarıp sese ekler. `ayir`: arkada müzik/gürültü var.
pub fn ekle(
    app: &AppHandle,
    kar: &Karaoke,
    root: &Path,
    id: &str,
    kaynak: &Path,
    ayir: bool,
) -> Result<Karakter, String> {
    oku(root, id)?;
    if !kaynak.is_file() {
        return Err("Dosya bulunamadı".into());
    }
    let gecici = std::env::temp_dir().join(format!("gmid-karakter-{}.wav", new_id()));
    let r = kirp(app, kaynak, &gecici).and_then(|()| {
        if !ayir {
            return karaoke::decode(root, &gecici);
        }
        let st = kar.prepare(app, root, GECICI, &gecici, false)?;
        let v = st.vocals.ok_or("Konuşma ayrılamadı")?;
        karaoke::decode(root, Path::new(&v))
    });
    let _ = std::fs::remove_file(&gecici);
    let _ = std::fs::remove_dir_all(karaoke::song_dir(root, GECICI));
    let ses = r?;
    let mono: Vec<f32> = ses[0]
        .iter()
        .zip(&ses[1])
        .map(|(a, b)| (a + b) * 0.5)
        .collect();
    let aralik = konusmalar(&mono);
    if aralik.is_empty() {
        return Err("Bu kaynakta anlaşılır bir konuşma bulunamadı".into());
    }
    // Uzun sürdü: arada ad değişmiş ya da parça silinmiş olabilir.
    let mut k = oku(root, id)?;
    let d = yer(root, id)?;
    let onek: String =
        k.ad.chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
            .collect();
    let mut no = 1;
    for (a, b) in aralik {
        if k.parcalar.len() >= EN_COK_PARCA {
            break;
        }
        let dosya = loop {
            let ad = format!("{} {no:02}.wav", onek.trim());
            no += 1;
            if !d.join(&ad).exists() {
                break ad;
            }
        };
        std::fs::write(d.join(&dosya), wav(&mono[a..b])).map_err(|e| e.to_string())?;
        k.parcalar.push(Parca {
            dosya,
            sn: ((b - a) as f64 / HZ as f64 * 10.0).round() / 10.0,
            yol: String::new(),
        });
    }
    yaz(root, &k)?;
    oku(root, id)
}

/// Kaynağın ilk 15 dakikasının sesi.
fn kirp(app: &AppHandle, kaynak: &Path, hedef: &Path) -> Result<(), String> {
    let mut cmd = Command::new(karaoke::ffmpeg_path(app)?);
    cmd.args(["-nostdin", "-y", "-loglevel", "error", "-i"])
        .arg(kaynak)
        .args(["-t", &EN_COK_SN.to_string(), "-vn", "-ac", "2", "-ar"])
        .arg(HZ.to_string())
        .arg(hedef)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console(&mut cmd);
    let o = cmd
        .output()
        .map_err(|e| format!("FFmpeg başlatılamadı: {e}"))?;
    if o.status.success() {
        return Ok(());
    }
    let h = String::from_utf8_lossy(&o.stderr);
    Err(format!("Ses okunamadı: {}", h.lines().last().unwrap_or("")))
}

/// Konuşulan aralıklar (örnek olarak): sessizlikten kesilir, 1–12 saniye, başında sonunda azıcık pay.
pub fn konusmalar(x: &[f32]) -> Vec<(usize, usize)> {
    /// 20 ms.
    const K: usize = HZ / 50;
    /// Bu kadar kısa duraklar (300 ms) cümlenin içindendir.
    const DURAK: usize = 15;
    const EN_AZ: usize = 50;
    const EN_COK: usize = 600;
    const PAY: usize = 4;
    let db: Vec<f32> = x
        .chunks_exact(K)
        .map(|c| {
            let e = c
                .iter()
                .map(|v| if v.is_finite() { v * v } else { 0.0 })
                .sum::<f32>()
                / K as f32;
            10.0 * e.max(1e-10).log10()
        })
        .collect();
    if db.is_empty() {
        return vec![];
    }
    let mut s = db.clone();
    s.sort_by(f32::total_cmp);
    let yuzde = |p: usize| s[(s.len() - 1) * p / 100];
    // Taban gürültüsünün belirgin üstünde ve en yüksek konuşmadan çok da alçak olmayan yerler.
    let esik = (yuzde(10) + 9.0).min(yuzde(95) - 8.0).max(yuzde(95) - 26.0);
    if yuzde(95) < -50.0 {
        return vec![];
    }
    let mut l: Vec<(usize, usize)> = vec![];
    for (i, v) in db.iter().enumerate() {
        if *v < esik {
            continue;
        }
        match l.last_mut() {
            Some((_, son)) if i - *son <= DURAK => *son = i + 1,
            _ => l.push((i, i + 1)),
        }
    }
    let mut kesik = vec![];
    for (mut a, b) in l {
        // Çok uzun konuşma, 6–12. saniyeler arasındaki en sessiz yerden bölünür.
        while b - a > EN_COK {
            let orta = (a + EN_COK / 2..a + EN_COK)
                .min_by(|p, q| db[*p].total_cmp(&db[*q]))
                .unwrap_or(a + EN_COK);
            kesik.push((a, orta));
            a = orta;
        }
        kesik.push((a, b));
    }
    kesik
        .into_iter()
        .filter(|(a, b)| b - a >= EN_AZ)
        .map(|(a, b)| (a.saturating_sub(PAY) * K, ((b + PAY) * K).min(x.len())))
        .collect()
}

/// 16 bit tek kanal WAV; kenarlarda 5 ms yumuşatma (çıt sesi olmasın), ses düzeyi eşitlenir.
fn wav(x: &[f32]) -> Vec<u8> {
    let tepe = x
        .iter()
        .filter(|v| v.is_finite())
        .fold(0f32, |m, v| m.max(v.abs()));
    let kat = if tepe > 1e-4 {
        (0.89 / tepe).min(8.0)
    } else {
        1.0
    };
    let kenar = HZ / 200;
    let n = x.len();
    let bayt = (n * 2) as u32;
    let mut o = Vec::with_capacity(44 + n * 2);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&(36 + bayt).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&(HZ as u32).to_le_bytes());
    o.extend_from_slice(&(HZ as u32 * 2).to_le_bytes());
    o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&bayt.to_le_bytes());
    for (i, v) in x.iter().enumerate() {
        let sol = (i as f32 / kenar as f32).min(1.0);
        let sag = ((n - 1 - i) as f32 / kenar as f32).min(1.0);
        let v = if v.is_finite() {
            v * kat * sol.min(sag)
        } else {
            0.0
        };
        o.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `sn` saniyelik, `g` güçlü ton + hafif gürültü.
    fn ses(parcalar: &[(f32, f32)]) -> Vec<f32> {
        let mut v = vec![];
        let mut r = 1u32;
        for (sn, g) in parcalar {
            for i in 0..(sn * HZ as f32) as usize {
                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let gur = (r >> 16) as f32 / 65_536.0 - 0.5;
                v.push((i as f32 * 0.03).sin() * g + gur * 0.002);
            }
        }
        v
    }

    #[test]
    fn konusma_sessizlikten_kesilir() {
        // 2 sn konuşma, 1 sn sessizlik, 0,2 sn duraklı 3 sn konuşma, 0,3 sn'lik kısa ses
        let x = ses(&[
            (1.0, 0.0),
            (2.0, 0.3),
            (1.0, 0.0),
            (1.5, 0.3),
            (0.2, 0.0),
            (1.5, 0.3),
            (1.0, 0.0),
            (0.3, 0.3),
            (1.0, 0.0),
        ]);
        let l = konusmalar(&x);
        assert_eq!(l.len(), 2, "{l:?}");
        let sn = |i: usize| (l[i].1 - l[i].0) as f32 / HZ as f32;
        assert!((sn(0) - 2.0).abs() < 0.3, "{}", sn(0));
        assert!((sn(1) - 3.2).abs() < 0.3, "kısa durak bölmez: {}", sn(1));
        assert!(konusmalar(&ses(&[(3.0, 0.0)])).is_empty());
        assert!(konusmalar(&[]).is_empty());
    }

    #[test]
    fn uzun_konusma_bolunur() {
        let x = ses(&[(1.0, 0.0), (30.0, 0.3), (1.0, 0.0)]);
        let l = konusmalar(&x);
        assert!(l.len() >= 3);
        assert!(l
            .iter()
            .all(|(a, b)| (b - a) as f32 / HZ as f32 <= 12.3 && b > a));
    }

    #[test]
    fn sakla_adlandir_sil() {
        let root = std::env::temp_dir().join(format!("gmid-karakter-test-{}", new_id()));
        let mut k = yeni(&root, "  Geralt ").unwrap();
        assert_eq!(k.ad, "Geralt");
        assert!(yeni(&root, " ").is_err());
        assert!(oku(&root, "../x").is_err());
        let d = yer(&root, &k.id).unwrap();
        let w = wav(&[0.1; HZ]);
        assert_eq!(w.len(), 44 + HZ * 2);
        for f in ["a.wav", "b.wav"] {
            std::fs::write(d.join(f), &w).unwrap();
            k.parcalar.push(Parca {
                dosya: f.into(),
                sn: 1.0,
                yol: String::new(),
            });
        }
        k.parcalar.push(Parca {
            dosya: "yok.wav".into(),
            sn: 1.0,
            yol: String::new(),
        });
        yaz(&root, &k).unwrap();
        assert_eq!(oku(&root, &k.id).unwrap().parcalar.len(), 2);
        assert_eq!(parca_sil(&root, &k.id, "a.wav").unwrap().parcalar.len(), 1);
        assert_eq!(adlandir(&root, &k.id, "Ciri").unwrap().ad, "Ciri");
        assert_eq!(liste(&root).len(), 1);
        std::fs::write(d.join("notum.txt"), "x").unwrap();
        sil(&root, &k.id).unwrap();
        assert!(d.join("notum.txt").is_file(), "yabancı dosyaya dokunulmaz");
        assert!(liste(&root).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
