// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/p` için şarkı bulma: yt-dlp ile YouTube'da arar (ya da verilen bağlantıyı açar) ve sesini indirir.
//! Spotify şarkı bağlantısında önce sayfadan "şarkı - sanatçı" okunur, YouTube'da o aranır.
//!
//! yt-dlp sırasıyla: `GMID_YTDLP`, sunucu .exe'sinin yanı, GMID Tool'un `Belgeler\GMID Tool\Araclar`
//! klasörü (oradaki Deno da kullanılır), PATH. Hiçbiri yoksa resmi GitHub sürümü .exe'nin yanına indirilir.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct Bulunan {
    pub ad: String,
    pub dosya: PathBuf,
    pub sure: Option<u64>,
    pub resim: Option<String>,
    pub baglanti: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Hedef {
    Spotify(String),
    Baglanti(String),
    Ara(String),
}

pub fn hedef(s: &str) -> Hedef {
    let s = s.trim();
    let kucuk = s.to_lowercase();
    if kucuk.starts_with("https://") || kucuk.starts_with("http://") {
        if kucuk.contains("open.spotify.com/") || kucuk.contains("spotify.link/") {
            Hedef::Spotify(s.to_string())
        } else {
            Hedef::Baglanti(s.to_string())
        }
    } else {
        Hedef::Ara(s.to_string())
    }
}

fn exe_klasoru() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

const AD: &str = if cfg!(windows) {
    "yt-dlp.exe"
} else {
    "yt-dlp"
};
const INDIR: &str = if cfg!(windows) {
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
} else {
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
};

/// (yt-dlp yolu, PATH'e eklenecek araç klasörü, kendi indirdiğimiz mi)
fn bul() -> Option<(PathBuf, Option<PathBuf>, bool)> {
    if let Some(p) = std::env::var_os("GMID_YTDLP").map(PathBuf::from) {
        if p.is_file() {
            return Some((p, None, false));
        }
    }
    let yan = exe_klasoru().join(AD);
    if yan.is_file() {
        return Some((yan, None, true));
    }
    if let Some(ev) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let ev = PathBuf::from(ev);
        for b in [
            "Documents",
            "OneDrive/Documents",
            "OneDrive/Belgeler",
            "Belgeler",
        ] {
            let k = ev.join(b).join("GMID Tool").join("Araclar");
            if k.join(AD).is_file() {
                return Some((k.join(AD), Some(k), false));
            }
        }
    }
    let path_ta = Command::new(AD.trim_end_matches(".exe"))
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    path_ta.then(|| (PathBuf::from(AD.trim_end_matches(".exe")), None, false))
}

fn indir_ytdlp() -> Result<PathBuf, String> {
    let hedef = exe_klasoru().join(AD);
    eprintln!("[bot] yt-dlp bulunamadı; resmi sürümü indiriliyor: {INDIR}");
    let yanit = ureq::get(INDIR)
        .call()
        .map_err(|e| format!("yt-dlp indirilemedi: {e}"))?;
    let mut okuyucu = yanit.into_body().into_reader();
    let gecici = hedef.with_extension("indiriliyor");
    let mut f = std::fs::File::create(&gecici).map_err(|e| format!("yt-dlp kaydedilemedi: {e}"))?;
    std::io::copy(&mut okuyucu, &mut f).map_err(|e| format!("yt-dlp indirilemedi: {e}"))?;
    drop(f);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&gecici, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&gecici, &hedef).map_err(|e| format!("yt-dlp kaydedilemedi: {e}"))?;
    Ok(hedef)
}

/// HTML'de kaçırılmış harfler.
fn html_coz(s: &str) -> String {
    s.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Sayfadaki `<meta property="og:…" content="…">` değeri (özelliklerin sırası fark etmez).
fn og(html: &str, ad: &str) -> Option<String> {
    let anahtar = format!("\"og:{ad}\"");
    let i = html.find(&anahtar)?;
    let bas = html[..i].rfind("<meta")?;
    let son = i + html[i..].find('>')?;
    let etiket = &html[bas..son];
    let c = etiket.find("content=\"")? + 9;
    let deger = html_coz(&etiket[c..c + etiket[c..].find('"')?]);
    (!deger.trim().is_empty()).then(|| deger.trim().to_string())
}

/// Bağlantıdaki ya da sayfadaki şarkı kimliği (22 harf/rakam).
fn spotify_kimligi(s: &str) -> Option<String> {
    ["/track/", "spotify:track:"].iter().find_map(|a| {
        s.match_indices(a).find_map(|(i, _)| {
            let k: String = s[i + a.len()..]
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            (k.len() == 22).then_some(k)
        })
    })
}

/// Gömülü çalar sayfasındaki veriden "sanatçı şarkı".
fn spotify_gomulu(html: &str) -> Option<String> {
    let i = html.find("__NEXT_DATA__")?;
    let bas = i + html[i..].find('>')? + 1;
    let son = bas + html[bas..].find("</script>")?;
    let v: serde_json::Value = serde_json::from_str(&html[bas..son]).ok()?;
    let e = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let ad = e["name"].as_str().or(e["title"].as_str())?.trim();
    if ad.is_empty() {
        return None;
    }
    let sanatci: Vec<&str> = e["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect();
    Some(format!("{} {ad}", sanatci.join(" ")).trim().to_string())
}

/// Şarkı sayfasının paylaşım bilgisinden "sanatçı şarkı" (açıklama: "Sanatçı · Albüm · Song · 2020").
fn spotify_paylasim(html: &str) -> Option<String> {
    let ad = og(html, "title").filter(|t| !t.starts_with("Spotify"))?;
    let sanatci = og(html, "description")
        .filter(|d| d.contains('·'))
        .and_then(|d| d.split('·').next().map(|s| s.trim().to_string()))
        .unwrap_or_default();
    Some(format!("{sanatci} {ad}").trim().to_string())
}

fn spotify_adi(url: &str) -> Result<String, String> {
    if ["/playlist/", "/album/", "/artist/", "/episode/", "/show/"]
        .iter()
        .any(|x| url.contains(x))
    {
        return Err("Spotify'dan şimdilik yalnız tek şarkı bağlantısı çalabiliyorum (liste ya da albüm değil), efendim.".into());
    }
    // Tarayıcı gibi görünen isteğe Spotify boş bir uygulama sayfası yollar; önizleme botlarına bilgileri verir.
    let al = |adres: &str| -> Result<String, String> {
        ureq::get(adres)
            .header(
                "User-Agent",
                "Mozilla/5.0 (compatible; Discordbot/2.0; +https://discordapp.com)",
            )
            .config()
            .timeout_global(Some(std::time::Duration::from_secs(8)))
            .build()
            .call()
            .map_err(|e| e.to_string())?
            .into_body()
            .read_to_string()
            .map_err(|e| e.to_string())
    };
    let mut hatalar = Vec::new();
    let mut dene = |adres: &str| al(adres).map_err(|e| hatalar.push(e)).ok();
    // Kısa bağlantı (spotify.link) şarkı sayfasına götürür.
    let kimlik = match spotify_kimligi(url) {
        Some(k) => k,
        None => dene(url)
            .and_then(|s| spotify_kimligi(&s))
            .ok_or("Bu Spotify bağlantısında bir şarkı bulamadım, efendim.")?,
    };
    let sayfa = format!("https://open.spotify.com/track/{kimlik}");
    let bulunan = dene(&format!("https://open.spotify.com/embed/track/{kimlik}"))
        .and_then(|s| spotify_gomulu(&s))
        .or_else(|| dene(&sayfa).and_then(|s| spotify_paylasim(&s)))
        .or_else(|| {
            // Son çare: yalnız şarkı adını veren resmî önizleme adresi.
            let v = dene(&format!("https://open.spotify.com/oembed?url={sayfa}"))?;
            let v: serde_json::Value = serde_json::from_str(&v).ok()?;
            v["title"].as_str().map(String::from)
        });
    bulunan.ok_or_else(|| {
        eprintln!("[bot] Spotify adı okunamadı ({kimlik}): {hatalar:?}");
        "Spotify bu şarkının adını vermedi, efendim. `/p` ardından şarkının adını yazarsanız çalarım.".into()
    })
}

/// Sorguyu çözer, sesi `klasor`e indirir.
pub fn indir(sorgu: &str, klasor: &Path) -> Result<Bulunan, String> {
    let hedef_adres = match hedef(sorgu) {
        Hedef::Spotify(u) => format!("ytsearch1:{}", spotify_adi(&u)?),
        Hedef::Baglanti(u) => u,
        Hedef::Ara(s) => format!("ytsearch1:{s}"),
    };
    let (yol, araclar, kendimiz) = match bul() {
        Some(x) => x,
        None => (indir_ytdlp()?, None, true),
    };
    std::fs::create_dir_all(klasor).map_err(|e| e.to_string())?;
    match calistir(&yol, araclar.as_deref(), &hedef_adres, klasor) {
        Ok(b) => Ok(b),
        Err(e) if kendimiz => {
            // YouTube değiştiyse yt-dlp eskimiş olabilir: bir kez güncelleyip yeniden dene.
            eprintln!("[bot] yt-dlp başarısız ({e}); güncelleniyor");
            let _ = Command::new(&yol).arg("-U").output();
            calistir(&yol, araclar.as_deref(), &hedef_adres, klasor)
        }
        Err(e) => Err(e),
    }
}

fn calistir(
    yol: &Path,
    araclar: Option<&Path>,
    hedef: &str,
    klasor: &Path,
) -> Result<Bulunan, String> {
    let mut r = [0u8; 8];
    let _ = getrandom::fill(&mut r);
    let ad: String = r.iter().map(|b| format!("{b:02x}")).collect();
    let mut c = Command::new(yol);
    // Sunucu oyun oynanan bilgisayarda çalışıyor olabilir: indirme işlemciyi oyundan sonra alsın.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_4000); // penceresiz, normalin altı öncelik
    }
    if let Some(a) = araclar {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut yollar = vec![a.to_path_buf()];
        yollar.extend(std::env::split_paths(&path));
        if let Ok(j) = std::env::join_paths(yollar) {
            c.env("PATH", j);
        }
    }
    let cikti = c
        .args([
            "--ignore-config",
            "--no-color",
            "--encoding",
            "utf-8",
            "--no-playlist",
        ])
        .args([
            "--no-warnings",
            "--socket-timeout",
            "20",
            "--max-filesize",
            "60M",
        ])
        .args(["-f", "bestaudio[ext=m4a]/bestaudio[acodec=opus]/bestaudio"])
        .args(["--match-filter", "!is_live & duration <? 3600"])
        .arg("-o")
        .arg(klasor.join(format!("{ad}.%(ext)s")))
        .args([
            "--no-simulate",
            "--print",
            "%(title)s\t%(duration)s\t%(thumbnail)s\t%(webpage_url)s",
        ])
        .args(["--print", "after_move:filepath", hedef])
        .output()
        .map_err(|e| format!("yt-dlp çalıştırılamadı: {e}"))?;
    let yazi = String::from_utf8_lossy(&cikti.stdout);
    let satirlar: Vec<&str> = yazi.lines().filter(|l| !l.trim().is_empty()).collect();
    let (Some(bilgi), Some(dosya)) = (satirlar.first(), satirlar.get(1)) else {
        let hata = String::from_utf8_lossy(&cikti.stderr);
        let son = hata
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .unwrap_or("")
            .trim();
        return Err(if satirlar.is_empty() && son.is_empty() {
            "Bulunamadı (canlı yayınlar ve bir saatten uzun videolar çalınmaz), efendim.".into()
        } else if son.is_empty() {
            "Şarkı indirilemedi (60 MB'tan büyük olabilir).".into()
        } else {
            format!("yt-dlp: {}", son.trim_start_matches("ERROR:").trim())
        });
    };
    let p: Vec<&str> = bilgi.split('\t').collect();
    let al = |i: usize| {
        p.get(i)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "NA")
    };
    Ok(Bulunan {
        ad: al(0).unwrap_or("Şarkı").chars().take(100).collect(),
        dosya: PathBuf::from(dosya.trim()),
        sure: al(1).and_then(|s| s.parse::<f64>().ok()).map(|s| s as u64),
        resim: al(2)
            .filter(|s| s.starts_with("https://"))
            .map(str::to_string),
        baglanti: al(3)
            .filter(|s| s.starts_with("https://"))
            .map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hedef_ayrilir() {
        assert_eq!(
            hedef("tarkan kuzu kuzu"),
            Hedef::Ara("tarkan kuzu kuzu".into())
        );
        assert!(matches!(
            hedef("https://open.spotify.com/track/abc"),
            Hedef::Spotify(_)
        ));
        assert!(matches!(hedef(" https://youtu.be/x "), Hedef::Baglanti(_)));
    }

    /// Bildirilen bağlantı gerçek Spotify'dan: `cargo test spotify_canli -- --ignored --nocapture`
    #[test]
    #[ignore = "internet ister"]
    fn spotify_canli() {
        let ad = spotify_adi(
            "https://open.spotify.com/track/4Q6TWuCGjt9qdZfXQyDOqd?si=c9fadfb2fc9d4904",
        );
        println!("{ad:?}");
        assert!(ad.is_ok_and(|a| a.len() > 3));
    }

    #[test]
    fn spotify_adi_uc_yoldan_okunur() {
        let k = "4Q6TWuCGjt9qdZfXQyDOqd";
        for u in [
            format!("https://open.spotify.com/track/{k}?si=c9fa"),
            format!("https://open.spotify.com/intl-tr/track/{k}"),
            format!("<a href=\"x\">spotify:track:{k}</a>"),
        ] {
            assert_eq!(spotify_kimligi(&u).as_deref(), Some(k));
        }
        assert_eq!(spotify_kimligi("https://spotify.link/abc"), None);
        let g = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Kuzu Kuzu","artists":[{"name":"Tarkan"}]}}}}}}</script>"#;
        assert_eq!(spotify_gomulu(g).as_deref(), Some("Tarkan Kuzu Kuzu"));
        assert_eq!(spotify_gomulu("<html></html>"), None);
        let p = r#"<meta property="og:title" content="Don&#x27;t Stop"/><meta content="Queen · Album · Song · 1978" property="og:description"/>"#;
        assert_eq!(spotify_paylasim(p).as_deref(), Some("Queen Don't Stop"));
        assert_eq!(
            spotify_paylasim(r#"<meta property="og:title" content="Spotify – Web Player">"#),
            None
        );
    }
}
