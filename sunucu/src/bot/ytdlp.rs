// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/p` için şarkı bulma: yt-dlp ile YouTube'da arar (ya da verilen bağlantıyı açar) ve sesini indirir.
//! Spotify şarkı bağlantısında önce sayfadan "şarkı - sanatçı" okunur, YouTube'da o aranır.
//!
//! yt-dlp sırasıyla: `GMID_YTDLP`, sunucu .exe'sinin yanı, GMID Tool'un `Belgeler\GMID Tool\Araclar`
//! klasörü (oradaki Deno da kullanılır), PATH. Hiçbiri yoksa resmi GitHub sürümü .exe'nin yanına (oraya
//! yazılamıyorsa veri klasörüne) indirilir.
//!
//! Aynı anda en çok `ESZAMANLI` indirme çalışır (sunucu oyun oynanan bilgisayarda), biri `SURE` içinde
//! bitmezse durdurulur. Ev ağındaki adresler açılmaz.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

const ESZAMANLI: usize = 2;
const SURE: Duration = Duration::from_secs(150);
/// Sırada bu kadar bekleyen indirme varken yenisi alınmaz.
const EN_COK_BEKLEYEN: usize = 10;
const GUNCELLEME_ARASI: Duration = Duration::from_secs(6 * 3600);

/// (çalışan, bekleyen) indirme sayısı.
static SIRA: (Mutex<(usize, usize)>, Condvar) = (Mutex::new((0, 0)), Condvar::new());
/// yt-dlp'yi aynı anda iki kez indirmemek için; içinde son güncelleme denemesi.
static ARAC: Mutex<Option<Instant>> = Mutex::new(None);

/// İndirme izni; bırakılınca sıradaki başlar.
struct Izin;

impl Izin {
    fn al() -> Option<Izin> {
        let mut k = SIRA.0.lock().unwrap_or_else(|e| e.into_inner());
        if k.0 >= ESZAMANLI {
            if k.1 >= EN_COK_BEKLEYEN {
                return None;
            }
            k.1 += 1;
            k = SIRA
                .1
                .wait_while(k, |k| k.0 >= ESZAMANLI)
                .unwrap_or_else(|e| e.into_inner());
            k.1 -= 1;
        }
        k.0 += 1;
        Some(Izin)
    }
}

impl Drop for Izin {
    fn drop(&mut self) {
        SIRA.0.lock().unwrap_or_else(|e| e.into_inner()).0 -= 1;
        SIRA.1.notify_one();
    }
}

/// Komutu çalıştırır; süre dolarsa çocuklarıyla birlikte durdurur (`None`).
fn sureli(c: &mut Command, sure: Duration) -> std::io::Result<Option<Output>> {
    let mut p = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    fn oku(b: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut b) = b {
                let _ = b.read_to_end(&mut v);
            }
            v
        })
    }
    let (o, e) = (oku(p.stdout.take()), oku(p.stderr.take()));
    let bas = Instant::now();
    loop {
        if let Some(status) = p.try_wait()? {
            return Ok(Some(Output {
                status,
                stdout: o.join().unwrap_or_default(),
                stderr: e.join().unwrap_or_default(),
            }));
        }
        if bas.elapsed() >= sure {
            // yt-dlp.exe asıl işi bir çocuk süreçte yapar.
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &p.id().to_string()])
                    .creation_flags(0x0800_0000)
                    .output();
            }
            let _ = p.kill();
            let _ = p.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Bağlantı ev ağını ya da bu bilgisayarı mı gösteriyor?
fn yerel_adres(url: &str) -> bool {
    let Some(k) = url.split_once("://").map(|x| x.1) else {
        return true;
    };
    let k = k.split(['/', '?', '#', '\\']).next().unwrap_or("");
    let k = k.rsplit('@').next().unwrap_or("").to_lowercase();
    if k.starts_with('[') {
        return true;
    }
    let ad = k.split(':').next().unwrap_or("").trim_end_matches('.');
    // Son parçası sayı olan ad IP adresidir ("127.1", "0x7f.1" dahil); müzik siteleri adla açılır.
    let son = ad.rsplit('.').next().unwrap_or("");
    !ad.contains('.')
        || son.starts_with(|c: char| c.is_ascii_digit())
        || [
            ".local",
            ".localhost",
            ".lan",
            ".home",
            ".internal",
            ".arpa",
        ]
        .iter()
        .any(|x| ad.ends_with(x))
}

/// yt-dlp'nin İngilizce hatası → kullanıcıya bir cümle.
fn hata_yazisi(e: &str) -> String {
    let k = e.to_lowercase();
    let var = |l: &[&str]| l.iter().any(|x| k.contains(x));
    let m = if var(&["not a bot", "http error 429", "http error 403"]) {
        "YouTube şu an indirmeye izin vermiyor, efendim. Birkaç dakika sonra yeniden deneyin."
    } else if var(&["confirm your age", "age-restricted", "inappropriate"]) {
        "Bu video yaş sınırlı, çalamıyorum efendim."
    } else if var(&["private video", "members-only", "join this channel"]) {
        "Bu video herkese açık değil, efendim."
    } else if var(&["your country", "geo-restrict", "geo restrict"]) {
        "Bu video ülkemizde açılmıyor, efendim."
    } else if var(&["unavailable", "removed", "http error 404", "terminated"]) {
        "Bu video artık yok, efendim."
    } else if var(&["unsupported url", "no video formats", "requested format"]) {
        "Bu bağlantıda çalınacak bir ses bulamadım, efendim."
    } else if var(&[
        "getaddrinfo",
        "timed out",
        "resolve",
        "unable to connect",
        "connection",
    ]) {
        "İnternete ulaşılamadı, efendim. Biraz sonra yeniden deneyin."
    } else {
        "Şarkı indirilemedi, efendim. Adını yazarak ya da başka bir bağlantıyla deneyin."
    };
    m.into()
}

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

/// yt-dlp'nin ineceği yer: programın yanı; oraya yazılamıyorsa (kiralık sunucuda program salt okunur) veri klasörü.
fn arac_klasoru() -> PathBuf {
    let yan = exe_klasoru();
    let dene = yan.join(format!(".yaz-{}", std::process::id()));
    if std::fs::write(&dene, "").is_ok() {
        let _ = std::fs::remove_file(dene);
        return yan;
    }
    std::env::current_dir().unwrap_or(yan)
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
    let veri = std::env::current_dir().unwrap_or_default();
    for k in [exe_klasoru(), veri] {
        let yan = k.join(AD);
        if yan.is_file() {
            return Some((yan, None, true));
        }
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
    let hedef = arac_klasoru().join(AD);
    eprintln!("[bot] yt-dlp bulunamadı; resmi sürümü indiriliyor: {INDIR}");
    let yanit = ureq::get(INDIR)
        .config()
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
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

/// Sorguyu çözer, sırası gelince sesi `klasor`e indirir.
pub fn indir(sorgu: &str, klasor: &Path) -> Result<Bulunan, String> {
    let hedef_adres = match hedef(sorgu) {
        Hedef::Spotify(u) => format!("ytsearch1:{}", spotify_adi(&u)?),
        Hedef::Baglanti(u) if yerel_adres(&u) => {
            return Err("Bu adresi açamam, efendim. YouTube ya da Spotify bağlantısı verin.".into())
        }
        Hedef::Baglanti(u) => u,
        Hedef::Ara(s) => format!("ytsearch1:{s}"),
    };
    let _izin =
        Izin::al().ok_or("Çok fazla şarkı istendi, efendim. Öndekiler inince yeniden yazın.")?;
    let (yol, araclar, kendimiz) = {
        let _k = ARAC.lock().unwrap_or_else(|e| e.into_inner());
        match bul() {
            Some(x) => x,
            None => (indir_ytdlp()?, None, true),
        }
    };
    std::fs::create_dir_all(klasor).map_err(|e| e.to_string())?;
    match calistir(&yol, araclar.as_deref(), &hedef_adres, klasor) {
        Ok(b) => Ok(b),
        Err((yazi, true)) if kendimiz => {
            // YouTube değiştiyse yt-dlp eskimiş olabilir: güncelleyip bir kez yeniden dene.
            {
                let mut son = ARAC.lock().unwrap_or_else(|e| e.into_inner());
                if son.is_some_and(|t| t.elapsed() < GUNCELLEME_ARASI) {
                    return Err(yazi);
                }
                *son = Some(Instant::now());
                eprintln!("[bot] yt-dlp güncelleniyor");
                let _ = sureli(Command::new(&yol).arg("-U"), SURE);
            }
            calistir(&yol, araclar.as_deref(), &hedef_adres, klasor).map_err(|e| e.0)
        }
        Err((yazi, _)) => Err(yazi),
    }
}

/// Yarım kalan indirmenin dosyalarını siler.
fn artik_sil(klasor: &Path, ad: &str) {
    for d in std::fs::read_dir(klasor).into_iter().flatten().flatten() {
        if d.file_name().to_string_lossy().starts_with(ad) {
            let _ = std::fs::remove_file(d.path());
        }
    }
}

/// Hata: (kullanıcıya yazı, yt-dlp eskimiş olabilir mi).
fn calistir(
    yol: &Path,
    araclar: Option<&Path>,
    hedef: &str,
    klasor: &Path,
) -> Result<Bulunan, (String, bool)> {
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
    c.args([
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
    .args(["--print", "after_move:filepath", hedef]);
    let cikti = match sureli(&mut c, SURE) {
        Ok(Some(c)) => c,
        Ok(None) => {
            eprintln!(
                "[bot] yt-dlp {} saniyede bitmedi, durduruldu",
                SURE.as_secs()
            );
            artik_sil(klasor, &ad);
            return Err((
                "Şarkı çok yavaş indi, vazgeçtim efendim. Biraz sonra yeniden deneyin.".into(),
                false,
            ));
        }
        Err(e) => return Err((format!("yt-dlp çalıştırılamadı: {e}"), false)),
    };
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
        artik_sil(klasor, &ad);
        if !son.is_empty() {
            eprintln!("[bot] yt-dlp: {son}");
            return Err((hata_yazisi(son), true));
        }
        let yazi = if satirlar.is_empty() {
            "Bulunamadı (canlı yayınlar ve bir saatten uzun videolar çalınmaz), efendim."
        } else {
            "Bu şarkı çok büyük (60 MB'tan fazla), çalamıyorum efendim."
        };
        return Err((yazi.into(), false));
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

    #[test]
    fn ev_agi_acilmaz() {
        for u in [
            "http://127.0.0.1:8780/api",
            "http://localhost/x",
            "http://192.168.1.1/",
            "http://a@10.0.0.1",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://[::1]/",
            "http://yazici.local/x",
            "http://youtube.com@127.0.0.1/",
        ] {
            assert!(yerel_adres(u), "{u}");
        }
        for u in [
            "https://youtu.be/abc?t=1",
            "https://www.youtube.com/watch?v=x",
            "https://soundcloud.com:443/a@b",
        ] {
            assert!(!yerel_adres(u), "{u}");
        }
    }

    #[test]
    fn hata_turkce() {
        assert!(hata_yazisi("ERROR: [youtube] x: Video unavailable").contains("artık yok"));
        assert!(hata_yazisi("ERROR: Sign in to confirm you’re not a bot").contains("izin vermiyor"));
        assert!(hata_yazisi("ERROR: Unsupported URL: https://a.b").contains("ses bulamadım"));
        assert!(!hata_yazisi("ERROR: bilinmeyen").contains("ERROR"));
    }

    #[cfg(unix)]
    #[test]
    fn takilan_indirme_durdurulur() {
        use std::os::unix::fs::PermissionsExt;
        let t = Instant::now();
        assert!(
            sureli(Command::new("sleep").arg("30"), Duration::from_millis(300))
                .unwrap()
                .is_none()
        );
        assert!(t.elapsed() < Duration::from_secs(5));

        // Sahte yt-dlp: başarılı, hatalı ve yarım dosya bırakan.
        let k = std::env::temp_dir().join(format!("gmid-ytdlp-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        let dene = |govde: &str| {
            let p = k.join("yt.sh");
            std::fs::write(&p, format!("#!/bin/bash\n{govde}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            calistir(&p, None, "ytsearch1:x", &k)
        };
        let b = dene(r#"printf 'Kuzu\t61.4\tNA\thttps://y.b/1\n/tmp/a.m4a\n'"#).unwrap();
        assert_eq!((b.ad.as_str(), b.sure, b.resim), ("Kuzu", Some(61), None));
        let e = dene(
            r#"while [ "$1" != -o ]; do shift; done; touch "${2/\%(ext)s/part}"; echo 'ERROR: Video unavailable' >&2; exit 1"#,
        )
        .unwrap_err();
        assert!(e.1 && e.0.contains("artık yok"));
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1);
        assert!(!dene("exit 0").unwrap_err().1);
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn ayni_anda_en_cok_iki_indirme() {
        let en_cok = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    let _i = Izin::al().unwrap();
                    let n = SIRA.0.lock().unwrap().0;
                    en_cok.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                });
            }
        });
        assert_eq!(en_cok.into_inner(), ESZAMANLI);
        assert_eq!(*SIRA.0.lock().unwrap(), (0, 0));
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
