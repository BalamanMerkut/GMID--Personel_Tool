// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Tarayıcı eklentisinin dosyaları uygulamanın içinde gelir; "Eklentiyi kur" denince
//! `GMID Tool\Eklenti` klasörüne yazılır (Chrome/Opera'da "Paketlenmemiş öğe yükle" ile bu klasör seçilir).
//! Uygulama güncellenince dosyalar da güncellenir; tarayıcıda eklentiyi bir kez yenilemek yeterli.

use std::path::Path;

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../eklenti/", $name)) as &[u8])),*]
    };
}

const FILES: &[(&str, &[u8])] = files![
    "manifest.json",
    "background.js",
    "content.js",
    "sniff.js",
    "relay.js",
    "translate.js",
    "yt-cc.js",
    "secim.js",
    "reklam.js",
    "popup.html",
    "popup.css",
    "popup.js",
    "OKU-BENI.txt",
    "icons/16.png",
    "icons/32.png",
    "icons/48.png",
    "icons/128.png",
    "web-accessible-resources/redirects/1x1-transparent.gif",
    "web-accessible-resources/redirects/2x2-transparent.png",
    "web-accessible-resources/redirects/32x32-transparent.png",
    "web-accessible-resources/redirects/amazon-apstag.js",
    "web-accessible-resources/redirects/gemius.js",
    "web-accessible-resources/redirects/google-analytics.js",
    "web-accessible-resources/redirects/google-ima3-dai.js",
    "web-accessible-resources/redirects/google-ima3.js",
    "web-accessible-resources/redirects/googlesyndication-adsbygoogle.js",
    "web-accessible-resources/redirects/googletagservices-gpt.js",
    "web-accessible-resources/redirects/noopcss.css",
    "web-accessible-resources/redirects/noopframe.html",
    "web-accessible-resources/redirects/noopjs.js",
    "web-accessible-resources/redirects/noopjson.json",
    "web-accessible-resources/redirects/noopmp3.mp3",
    "web-accessible-resources/redirects/noopmp4.mp4",
    "web-accessible-resources/redirects/nooptext.js",
    "web-accessible-resources/redirects/noopvast02.xml",
    "web-accessible-resources/redirects/noopvast03.xml",
    "web-accessible-resources/redirects/noopvast04.xml",
    "web-accessible-resources/redirects/noopvmap01.xml",
    "web-accessible-resources/redirects/prebid-ads.js",
    "web-accessible-resources/redirects/prevent-fab-3.2.0.js",
];

/// Reklam kuralları uygulamanın içinde sıkıştırılmış durur (~10 MB → 1,7 MB); kurulurken açılır.
macro_rules! gz_files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../eklenti/", $name, ".gz")) as &[u8])),*]
    };
}

const GZ_FILES: &[(&str, &[u8])] = gz_files!["reklam/genel.json", "reklam/tr.json"];

fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_end(&mut out)
        .map_err(|e| format!("Reklam kuralları açılamadı: {e}"))?;
    Ok(out)
}

/// Klasördeki eklentinin sürümü; dosyaların tamamı yazılınca belli olur (eklenti yarım dosyayla yenilenmesin).
static KURULU: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn kurulu_surum() -> Option<String> {
    KURULU.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn surum() -> Option<String> {
    let m: serde_json::Value = serde_json::from_slice(FILES[0].1).ok()?;
    m["version"].as_str().map(str::to_string)
}

/// Dosyaları yazar (değişmeyenlere dokunmaz) ve klasörün yolunu döner.
pub fn install(dir: &Path) -> Result<String, String> {
    let mut all: Vec<(&str, std::borrow::Cow<[u8]>)> = FILES
        .iter()
        .map(|(n, b)| (*n, std::borrow::Cow::Borrowed(*b)))
        .collect();
    for (name, gz) in GZ_FILES {
        all.push((name, std::borrow::Cow::Owned(gunzip(gz)?)));
    }
    for (name, bytes) in &all {
        let bytes: &[u8] = bytes;
        let path = dir.join(name);
        if std::fs::read(&path).is_ok_and(|old| old == bytes) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("Eklenti yazılamadı: {e}"))?;
    }
    *KURULU.lock().unwrap_or_else(|e| e.into_inner()) = surum();
    Ok(dir.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_is_valid_json_with_matching_version() {
        let (_, bytes) = super::FILES[0];
        let m: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(m["manifest_version"], 3);
        assert_eq!(super::surum().as_deref(), m["version"].as_str());
        // Eklenti köprüye (127.0.0.1) erişebilmeli ve portlar uygulamanınkilerle aynı olmalı.
        let hosts = m["host_permissions"].to_string();
        assert!(hosts.contains("<all_urls>") || hosts.contains("127.0.0.1"));
        let (_, bg) = super::FILES[1];
        let bg = String::from_utf8_lossy(bg);
        for p in super::super::bridge::PORTS {
            assert!(bg.contains(&p.to_string()), "{p}");
        }
    }

    #[test]
    fn manifest_files_ship_with_the_app() {
        let (_, bytes) = super::FILES[0];
        let m: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        let has = |n: &str| super::FILES.iter().any(|(f, _)| *f == n);
        for c in m["content_scripts"].as_array().unwrap() {
            for js in c["js"].as_array().unwrap() {
                assert!(has(js.as_str().unwrap()), "{js}");
            }
        }
        // Kural setleri açılabiliyor, geçerli JSON ve yönlendirdikleri yedek dosyalar da geliyor.
        for r in m["declarative_net_request"]["rule_resources"]
            .as_array()
            .unwrap()
        {
            let path = r["path"].as_str().unwrap();
            let (_, gz) = super::GZ_FILES
                .iter()
                .find(|(f, _)| *f == path)
                .expect(path);
            let rules: Vec<serde_json::Value> =
                serde_json::from_slice(&super::gunzip(gz).unwrap()).unwrap();
            assert!(rules.len() > 500, "{path}");
            for rule in &rules {
                if let Some(p) = rule["action"]["redirect"]["extensionPath"].as_str() {
                    assert!(has(p.trim_start_matches('/')), "{p}");
                }
                assert!(rule["priority"].as_i64().unwrap_or(1) < 2_000_000);
            }
        }
    }
}
