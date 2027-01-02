// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ayarlar ortam değişkenlerinden okunur (sunucuda `/etc/gmid/sunucu.env`, yalnız root okuyabilir).

use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone)]
pub struct DiscordAyar {
    pub client_id: String,
    pub client_secret: String,
    /// Doluysa yalnız bu Discord sunucusunun (GMID) üyeleri girebilir.
    pub sunucu_id: Option<String>,
}

#[derive(Clone)]
pub struct Ayar {
    pub adres: SocketAddr,
    pub veritabani: PathBuf,
    /// Discord uygulaması henüz açılmadıysa `None`: sunucu çalışır ama giriş kapalıdır.
    pub discord: Option<DiscordAyar>,
    /// Yöneticilerin Discord kimlikleri (`GMID_YONETICILER=123,456`). Boşsa ilk giriş yapan kişi yöneticidir.
    pub yoneticiler: Vec<String>,
    /// Kiralık sunucuda değişmeyen dış adres (`GMID_DIS_ADRES=https://…`): Cloudflare tüneli hiç açılmaz.
    pub dis_adres: Option<String>,
}

/// Dış adres yalnız `https://ad` biçiminde olabilir (yol, kapı ve boşluk olmadan).
fn dis_adres_oku(a: &str) -> Option<String> {
    let a = a.trim().trim_end_matches('/');
    let ad = a.strip_prefix("https://")?;
    (ad.contains('.')
        && ad
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')))
    .then(|| a.to_string())
}

#[cfg_attr(not(windows), allow(dead_code))]
/// `ANAHTAR=değer` satırları (`#` ile başlayanlar açıklama).
pub fn env_satirlari(metin: &str) -> Vec<(String, String)> {
    metin
        .lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(a, d)| (a.trim().to_string(), d.trim().trim_matches('"').to_string()))
        .filter(|(a, _)| !a.is_empty())
        .collect()
}

/// Discord uşağının (yapay zekâ) isteğe bağlı satırı.
const USAK: &str = "\r\n\
# Usak: Discord'da @bot ya da /usak ile sohbet (istege bagli, ucretsiz). Anahtar:\r\n\
# aistudio.google.com -> Get API key. Faturalandirma acma; anahtari kimseyle paylasma.\r\n\
GMID_YZ_ANAHTAR=\r\n";

#[cfg_attr(not(windows), allow(dead_code))]
const MUZIK2: &str = "\r\n\
# Ikinci muzik botu (istege bagli): iki ses odasi ayni anda muzik dinleyebilsin diye. Discord bir botu\r\n\
# ayni anda tek odaya alir. discord.com/developers -> New Application -> Bot -> Reset Token; sifreyi buraya\r\n\
# yapistir, sunucuyu yeniden baslat, siyah pencerede yazan baglantiyla botu Discord sunucuna ekle.\r\n\
GMID_MUZIK2_TOKEN=\r\n";

/// Sonradan gelen ayarlardan dosyada adı hiç geçmeyenler.
#[cfg_attr(not(windows), allow(dead_code))]
fn eksik_ekler(metin: &str) -> String {
    [("GMID_YZ_ANAHTAR", USAK), ("GMID_MUZIK2_TOKEN", MUZIK2)]
        .iter()
        .filter(|(ad, _)| !metin.contains(ad))
        .map(|(_, ek)| *ek)
        .collect()
}

/// Windows'ta yerel deneme: programın yanındaki `gmid-sunucu.env` okunur (çift tıklayıp çalıştırmak için).
/// Dosya yoksa doldurulacak bir örnek oluşturulur. Sunucudaki (Linux) kurulum bunu kullanmaz.
#[cfg(windows)]
pub fn yerel_dosyayi_yukle() -> Result<(), String> {
    let yol = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("gmid-sunucu.env")))
        .unwrap_or_else(|| PathBuf::from("gmid-sunucu.env"));
    match std::fs::read_to_string(&yol) {
        Ok(metin) => {
            // Sonradan gelen ayarın boş satırı dosyanın sonuna eklenir (var olan satırlara dokunulmaz).
            let ek = eksik_ekler(&metin);
            if !ek.is_empty() {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&yol) {
                    let _ = f.write_all(ek.as_bytes());
                }
            }
            for (a, d) in env_satirlari(&metin) {
                if std::env::var_os(&a).is_none() {
                    std::env::set_var(a, d);
                }
            }
            Ok(())
        }
        Err(_) => {
            let ornek = "# GMID sunucusu - yerel deneme ayarlari\r\n\
# Discord Developer Portal -> deneme botun -> Bot -> Reset Token ile aldigin sifreyi\r\n\
# asagida = isaretinin sagina yapistir, kaydet, sonra gmid-sunucu.exe'yi yeniden calistir.\r\n\
# Bu dosyayi kimseyle paylasma.\r\n\
GMID_BOT_TOKEN=\r\n\
\r\n\
# Muzik botunu denemek icin (GMID Tool'dan \"Discord'da cal\"): ayni uygulamanin OAuth2 sayfasindaki\r\n\
# Client ID ve Client Secret; ayrica OAuth2 -> Redirects'e http://127.0.0.1:53682/giris ekle.\r\n\
# GMID Tool'da: Ayarlar -> Hesap -> Gelismis: sunucu adresi = http://127.0.0.1:8780\r\n\
DISCORD_CLIENT_ID=\r\n\
DISCORD_CLIENT_SECRET=\r\n\
\r\n\
# Yayinci bildirimleri (istege bagli; YouTube anahtarsiz calisir):\r\n\
# Twitch: dev.twitch.tv -> Console -> Register Your Application (Client ID + New Secret)\r\n\
GMID_TWITCH_CLIENT_ID=\r\n\
GMID_TWITCH_CLIENT_SECRET=\r\n\
# Kick: kick.com -> Ayarlar -> Developer -> uygulama olustur\r\n\
GMID_KICK_CLIENT_ID=\r\n\
GMID_KICK_CLIENT_SECRET=\r\n";
            let _ = std::fs::write(&yol, format!("{ornek}{USAK}{MUZIK2}"));
            Err(format!(
                "Ayar dosyası oluşturuldu: {}\nNot Defteri ile aç, bot şifresini (token) yapıştır, kaydet ve yeniden çalıştır.",
                yol.display()
            ))
        }
    }
}

fn oku(ad: &str) -> Option<String> {
    std::env::var(ad)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl Ayar {
    pub fn ortamdan() -> Ayar {
        let discord = match (oku("DISCORD_CLIENT_ID"), oku("DISCORD_CLIENT_SECRET")) {
            (Some(client_id), Some(client_secret)) => Some(DiscordAyar {
                client_id,
                client_secret,
                sunucu_id: oku("DISCORD_SUNUCU_ID"),
            }),
            _ => None,
        };
        Ayar {
            // Dışarıya Caddy (https) açılır; program yalnız sunucunun içinden dinler.
            adres: oku("GMID_ADRES")
                .and_then(|a| a.parse().ok())
                .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8780))),
            veritabani: oku("GMID_VERITABANI")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("gmid.db")),
            discord,
            yoneticiler: oku("GMID_YONETICILER")
                .map(|v| {
                    v.split([',', ' '])
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
            dis_adres: oku("GMID_DIS_ADRES").and_then(|a| dis_adres_oku(&a)),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dis_adres_yalniz_https() {
        let d = super::dis_adres_oku;
        assert_eq!(
            d(" https://1-2-3-4.sslip.io/ ").as_deref(),
            Some("https://1-2-3-4.sslip.io")
        );
        for k in [
            "http://a.b",
            "https://",
            "https://a",
            "https://a.b/c",
            "a.b",
        ] {
            assert_eq!(d(k), None, "{k}");
        }
    }

    #[test]
    fn sonradan_gelen_satirlar_bir_kez_eklenir() {
        let ek = super::eksik_ekler("GMID_BOT_TOKEN=a");
        assert!(super::eksik_ekler(&format!("GMID_BOT_TOKEN=a{ek}")).is_empty());
        assert_eq!(super::eksik_ekler("GMID_YZ_ANAHTAR=x"), super::MUZIK2);
        // Son satırın sonunda satır başı yoksa da eski değer bozulmaz.
        let v = super::env_satirlari(&format!("GMID_BOT_TOKEN=a{ek}"));
        assert_eq!(v[0].1, "a");
        assert_eq!(v.last().unwrap().0, "GMID_MUZIK2_TOKEN");
    }

    #[test]
    fn env_satirlari_okunur() {
        let v = super::env_satirlari(
            "\u{feff}# açıklama\r\nGMID_BOT_TOKEN = abc.def \r\n\nBOS=\nX=\"y\"\n=z\n",
        );
        assert_eq!(
            v,
            vec![
                ("GMID_BOT_TOKEN".to_string(), "abc.def".to_string()),
                ("BOS".to_string(), String::new()),
                ("X".to_string(), "y".to_string()),
            ]
        );
    }
}
