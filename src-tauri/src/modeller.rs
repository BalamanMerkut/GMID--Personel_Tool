// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyun Modu ekranındaki "Ses modelleri": kurulu modeller, hangisi kullanılıyor, hangisi şu an bellekte, diskte ne
//! kadar yer tutuyor. Hiçbiri kendiliğinden silinmez.

use crate::db::Db;
use crate::dictation::{engine, Dictation};
use crate::paths::DataDir;
use crate::transcript::whisper;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Yazıyı toparlayan dil modelinin listedeki kimliği.
const TOPARLA: &str = "toparla";

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kullanim {
    /// Seçili olan.
    Secili,
    /// Seçili olan ekran kartına sığmayınca devreye girer.
    Yedek,
    Bos,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Satir {
    id: &'static str,
    ad: &'static str,
    kullanim: Kullanim,
    boyut_mb: u64,
    bellekte: bool,
    silinebilir: bool,
}

/// Seçilenden ağır model hiç yüklenmez (`engine::kart_adaylari`), hafif olanlar yedektir.
fn kullanim(secili: &str, id: &str) -> Kullanim {
    const AGIRDAN: [&str; 4] = ["large-full", "large", "turbo", "small"];
    let sira = |x: &str| AGIRDAN.iter().position(|a| *a == x);
    match sira(id).cmp(&sira(secili)) {
        std::cmp::Ordering::Equal => Kullanim::Secili,
        std::cmp::Ordering::Greater => Kullanim::Yedek,
        std::cmp::Ordering::Less => Kullanim::Bos,
    }
}

fn boyut(yol: &Path) -> u64 {
    let Ok(m) = std::fs::metadata(yol) else {
        return 0;
    };
    if !m.is_dir() {
        return m.len();
    }
    std::fs::read_dir(yol)
        .into_iter()
        .flatten()
        .flatten()
        .map(|g| boyut(&g.path()))
        .sum()
}

fn yolu(root: &Path, id: &str) -> Option<PathBuf> {
    if id == TOPARLA {
        return Some(engine::llama_dir(root));
    }
    let m = whisper::MODELS.iter().find(|m| m.id == id)?;
    Some(whisper::model_path(root, m))
}

pub fn liste(app: &AppHandle) -> Vec<Satir> {
    let (db, dir) = (app.state::<Db>(), app.state::<DataDir>());
    let root = dir.root();
    let secili: String = db.setting_json(whisper::MODEL_KEY).unwrap_or_default();
    let secili = whisper::find_model(&secili).id;
    let bellekte = app.state::<Dictation>().engine.bellekte();
    let satir = |id: &'static str, ad: &'static str, kullanim: Kullanim, etiket: &str| Satir {
        id,
        ad,
        kullanim,
        boyut_mb: yolu(root, id).map_or(0, |y| boyut(&y) / 1_000_000),
        bellekte: bellekte.iter().any(|b| b == etiket),
        // "Hızlı" silinse de gerekince kendiliğinden yeniden iner.
        silinebilir: kullanim != Kullanim::Secili && id != "small",
    };
    let mut l: Vec<Satir> = whisper::MODELS
        .iter()
        .filter(|m| whisper::model_path(root, m).is_file())
        .map(|m| satir(m.id, m.label, kullanim(secili, m.id), m.label))
        .collect();
    if engine::llm_ready(root) {
        let mut k = Kullanim::Bos;
        if db.setting_json("dictation.tidy").unwrap_or(false) {
            k = Kullanim::Secili;
        }
        l.push(satir(TOPARLA, "Yazıyı toparlama", k, ""));
    }
    l
}

/// Kullanıcının "Sil" dediği modeli diskten kaldırır; seçili olan silinmez.
pub fn sil(app: &AppHandle, id: &str) -> Result<Vec<Satir>, String> {
    let Some(s) = liste(app).into_iter().find(|s| s.id == id) else {
        return Err("Bu model kurulu değil".into());
    };
    if !s.silinebilir {
        return Err("Bu model kullanılıyor, silinmedi".into());
    }
    let d = app.state::<Dictation>();
    if d.mesgul() {
        return Err("Şu an yazı yazılıyor; bitince yeniden dene".into());
    }
    if s.bellekte {
        d.engine.at("model silinmişti");
    }
    let dir = app.state::<DataDir>();
    let yol = yolu(dir.root(), s.id).ok_or("Bu model kurulu değil")?;
    let r = if yol.is_dir() {
        std::fs::remove_dir_all(&yol)
    } else {
        std::fs::remove_file(&yol)
    };
    r.map_err(|e| format!("Silinemedi: {e}"))?;
    crate::log!("Ses modeli silindi: {} ({} MB)", s.ad, s.boyut_mb);
    Ok(liste(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yalniz_secilenden_agir_olan_kullanilmaz() {
        assert_eq!(kullanim("large", "large-full"), Kullanim::Bos);
        assert_eq!(kullanim("large", "large"), Kullanim::Secili);
        assert_eq!(kullanim("large", "turbo"), Kullanim::Yedek);
        assert_eq!(kullanim("large-full", "large"), Kullanim::Yedek);
        // Listeye yeni model eklenirse sırası da yazılsın.
        for m in whisper::MODELS {
            assert_eq!(kullanim(m.id, m.id), Kullanim::Secili);
            assert!(m.id == "small" || kullanim(m.id, "small") == Kullanim::Yedek);
        }
    }
}
