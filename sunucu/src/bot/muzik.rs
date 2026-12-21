// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Müzik botu. GMID Tool'da indirilen bir şarkı "Discord'da çal" ile sunucuya gönderilir; bot şarkıyı
//! gönderen kişinin bulunduğu ses kanalına gelip çalar, sonrakiler sıraya girer.
//!
//! - Bot bir Discord sunucusunda aynı anda tek ses kanalında olabilir. Aynı odadan ikinci kişi şarkı
//!   gönderirse bot yeniden girmez, şarkı sıraya eklenir. Bot başka bir odada dinleyicilere çalıyorsa
//!   "meşgul" denir; o oda boşsa ya da çalacak bir şey kalmadıysa yeni odaya geçer.
//! - Sıra bitince 2 dakika, odada kimse kalmayınca 30 saniye sonra çıkar.
//! - Ses bağlantısı songbird ile (DAVE uçtan uca şifreleme dahil); bağlantı bilgisi ana ağ geçidinden:
//!   op 4 ile kanala girilir, Discord'un VOICE_STATE_UPDATE (oturum) ve VOICE_SERVER_UPDATE (anahtar,
//!   adres) olayları beklenir.

use serde_json::{json, Value};
use songbird::id::{ChannelId, GuildId, UserId};
use songbird::input::{File, Input};
use songbird::{Config, ConnectionInfo, Driver};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

pub const DOSYA_SINIRI: usize = 60 * 1024 * 1024;
const BOS_SURE: Duration = Duration::from_secs(120);
const YALNIZ_SURE: Duration = Duration::from_secs(30);

pub struct Parca {
    pub ad: String,
    pub isteyen: String,
    pub dosya: PathBuf,
}

struct Calar {
    driver: Driver,
    kanal: String,
    /// Parça kimliği (songbird) → parça.
    parcalar: HashMap<String, Parca>,
    bos_beri: Option<Instant>,
    yalniz_beri: Option<Instant>,
}

#[derive(Default)]
struct Bekleyen {
    oturum: Option<String>,
    sunucu: Option<(String, String)>,
    gonder: Option<oneshot::Sender<(String, String, String)>>,
}

#[derive(Debug, PartialEq)]
pub enum Hata {
    /// Bot başka bir odada dinleyicilere çalıyor.
    Mesgul(String),
    Baglanti(String),
}

#[derive(Default)]
pub struct Muzik {
    calarlar: tokio::sync::Mutex<HashMap<String, Calar>>,
    bekleyen: Mutex<HashMap<String, Bekleyen>>,
    /// Ana ağ geçidine mesaj (op 4) göndermek için; bağlantı her kurulduğunda yenilenir.
    pub gecit: Mutex<Option<mpsc::UnboundedSender<String>>>,
}

fn id(s: &str) -> Result<NonZeroU64, Hata> {
    s.parse::<u64>()
        .ok()
        .and_then(NonZeroU64::new)
        .ok_or_else(|| Hata::Baglanti(format!("geçersiz kimlik: {s}")))
}

/// Dosyanın ses türü (uzantısı); tanınmıyorsa `None`.
pub fn ses_turu(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"ID3") || (b.len() > 1 && b[0] == 0xFF && b[1] & 0xE0 == 0xE0) {
        Some("mp3")
    } else if b.len() > 8 && &b[4..8] == b"ftyp" {
        Some("m4a")
    } else if b.starts_with(b"OggS") {
        Some("ogg")
    } else if b.starts_with(b"fLaC") {
        Some("flac")
    } else if b.starts_with(b"RIFF") && b.len() > 12 && &b[8..12] == b"WAVE" {
        Some("wav")
    } else {
        None
    }
}

impl Muzik {
    fn gecite(&self, v: Value) {
        if let Some(t) = self
            .gecit
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let _ = t.send(v.to_string());
        }
    }

    fn ses_kanalina(&self, g: &str, kanal: Option<&str>) {
        self.gecite(json!({ "op": 4, "d": {
            "guild_id": g, "channel_id": kanal, "self_mute": false, "self_deaf": true,
        }}));
    }

    fn tamamla(b: &mut Bekleyen) {
        if let (Some(o), Some((t, e))) = (&b.oturum, &b.sunucu) {
            if let Some(g) = b.gonder.take() {
                let _ = g.send((o.clone(), t.clone(), e.clone()));
            }
        }
    }

    /// Botun kendi ses durumu (ana ağ geçidinden). Bir moderatör botu sesten atarsa çalar kapanır.
    /// Dönüş: kapatılması gereken sunucu.
    pub fn kendi_ses_durumu(&self, d: &Value) -> Option<String> {
        let g = d["guild_id"].as_str()?;
        let mut b = self.bekleyen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = b.get_mut(g) {
            if let Some(o) = d["session_id"].as_str() {
                x.oturum = Some(o.to_string());
                Self::tamamla(x);
            }
            return None;
        }
        d["channel_id"].is_null().then(|| g.to_string())
    }

    pub fn ses_sunucusu(&self, d: &Value) {
        let (Some(g), Some(t), Some(e)) = (
            d["guild_id"].as_str(),
            d["token"].as_str(),
            d["endpoint"].as_str(),
        ) else {
            return;
        };
        let mut b = self.bekleyen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = b.get_mut(g) {
            x.sunucu = Some((t.to_string(), e.to_string()));
            Self::tamamla(x);
        }
    }

    async fn baglan(&self, g: &str, kanal: &str, kendi: &str) -> Result<Driver, Hata> {
        let (tx, rx) = oneshot::channel();
        self.bekleyen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                g.to_string(),
                Bekleyen {
                    gonder: Some(tx),
                    ..Default::default()
                },
            );
        self.ses_kanalina(g, Some(kanal));
        let sonuc = tokio::time::timeout(Duration::from_secs(10), rx).await;
        self.bekleyen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(g);
        let (oturum, token, endpoint) = match sonuc {
            Ok(Ok(x)) => x,
            _ => {
                self.ses_kanalina(g, None);
                return Err(Hata::Baglanti(
                    "Discord ses sunucusu yanıt vermedi (botun bu kanala Bağlan izni var mı?)"
                        .into(),
                ));
            }
        };
        let mut driver = Driver::new(Config::default());
        let bilgi = ConnectionInfo {
            channel_id: ChannelId(id(kanal)?),
            endpoint,
            guild_id: GuildId(id(g)?),
            session_id: oturum,
            token,
            user_id: UserId(id(kendi)?),
        };
        if let Err(e) = driver.connect(bilgi).await {
            self.ses_kanalina(g, None);
            return Err(Hata::Baglanti(format!("Ses bağlantısı kurulamadı: {e}")));
        }
        Ok(driver)
    }

    fn birak(&self, g: &str, mut c: Calar) {
        c.driver.queue().stop();
        c.driver.leave();
        self.ses_kanalina(g, None);
        for p in c.parcalar.values() {
            let _ = std::fs::remove_file(&p.dosya);
        }
    }

    /// Şarkıyı sıraya ekler; dönüş: önünde kaç şarkı var (0 = hemen çalıyor).
    /// `dinleyici(kanal)`: o kanalda bot dışında kaç kişi var.
    pub async fn ekle(
        &self,
        g: &str,
        kanal: &str,
        kendi: &str,
        parca: Parca,
        dinleyici: impl Fn(&str) -> usize,
    ) -> Result<usize, Hata> {
        let mut m = self.calarlar.lock().await;
        if let Some(c) = m.get(g) {
            if c.kanal != kanal {
                if !c.driver.queue().is_empty() && dinleyici(&c.kanal) > 0 {
                    let _ = std::fs::remove_file(&parca.dosya);
                    return Err(Hata::Mesgul(c.kanal.clone()));
                }
                if let Some(c) = m.remove(g) {
                    self.birak(g, c);
                }
            }
        }
        if !m.contains_key(g) {
            let driver = match self.baglan(g, kanal, kendi).await {
                Ok(d) => d,
                Err(e) => {
                    let _ = std::fs::remove_file(&parca.dosya);
                    return Err(e);
                }
            };
            m.insert(
                g.to_string(),
                Calar {
                    driver,
                    kanal: kanal.to_string(),
                    parcalar: HashMap::new(),
                    bos_beri: None,
                    yalniz_beri: None,
                },
            );
        }
        let Some(c) = m.get_mut(g) else {
            return Err(Hata::Baglanti("çalar bulunamadı".into()));
        };
        let girdi: Input = File::new(parca.dosya.clone()).into();
        let h = c.driver.enqueue_input(girdi).await;
        c.parcalar.insert(h.uuid().to_string(), parca);
        c.bos_beri = None;
        Ok(c.driver.queue().len().saturating_sub(1))
    }

    /// Botun bu sunucuda bulunduğu ses kanalı.
    pub async fn kanal(&self, g: &str) -> Option<String> {
        self.calarlar.lock().await.get(g).map(|c| c.kanal.clone())
    }

    /// Çalan ve sıradaki şarkılar (ad, isteyen).
    pub async fn liste(&self, g: &str) -> Vec<(String, String)> {
        let m = self.calarlar.lock().await;
        let Some(c) = m.get(g) else {
            return Vec::new();
        };
        c.driver
            .queue()
            .current_queue()
            .iter()
            .filter_map(|h| c.parcalar.get(&h.uuid().to_string()))
            .map(|p| (p.ad.clone(), p.isteyen.clone()))
            .collect()
    }

    pub async fn gec(&self, g: &str) -> bool {
        let m = self.calarlar.lock().await;
        m.get(g).is_some_and(|c| c.driver.queue().skip().is_ok())
    }

    pub async fn durdur(&self, g: &str) -> bool {
        let mut m = self.calarlar.lock().await;
        match m.remove(g) {
            Some(c) => {
                self.birak(g, c);
                true
            }
            None => false,
        }
    }

    /// Biten parçaların dosyalarını siler; sıra boş kalan ya da dinleyicisi kalmayan odadan çıkar.
    pub async fn denetle(&self, dinleyici: impl Fn(&str, &str) -> usize) {
        let mut m = self.calarlar.lock().await;
        let simdi = Instant::now();
        let mut cik = Vec::new();
        for (g, c) in m.iter_mut() {
            let canli: HashSet<String> = c
                .driver
                .queue()
                .current_queue()
                .iter()
                .map(|h| h.uuid().to_string())
                .collect();
            c.parcalar.retain(|k, p| {
                let kalsin = canli.contains(k);
                if !kalsin {
                    let _ = std::fs::remove_file(&p.dosya);
                }
                kalsin
            });
            c.bos_beri = if c.driver.queue().is_empty() {
                c.bos_beri.or(Some(simdi))
            } else {
                None
            };
            c.yalniz_beri = if dinleyici(g, &c.kanal) == 0 {
                c.yalniz_beri.or(Some(simdi))
            } else {
                None
            };
            if c.bos_beri.is_some_and(|t| simdi - t >= BOS_SURE)
                || c.yalniz_beri.is_some_and(|t| simdi - t >= YALNIZ_SURE)
            {
                cik.push(g.clone());
            }
        }
        for g in cik {
            if let Some(c) = m.remove(&g) {
                eprintln!("[bot] Müzik bitti, ses kanalından çıkıldı");
                self.birak(&g, c);
            }
        }
    }

    /// Bot sesten atıldı: çalar kapatılır (sese yeniden girmeye çalışmadan).
    pub async fn atildi(&self, g: &str) {
        if let Some(mut c) = self.calarlar.lock().await.remove(g) {
            c.driver.queue().stop();
            c.driver.leave();
            for p in c.parcalar.values() {
                let _ = std::fs::remove_file(&p.dosya);
            }
        }
    }
}

/// `/müzik` komutu.
pub fn komut() -> Value {
    json!({
        "name": "müzik",
        "type": 1,
        "description": "GMID müzik botu (şarkıyı GMID Tool'dan \"Discord'da çal\" ile gönder)",
        "contexts": [0],
        "options": [
            { "type": 1, "name": "sıra", "description": "Çalan ve sıradaki şarkılar" },
            { "type": 1, "name": "geç", "description": "Sıradaki şarkıya geç (botla aynı odada olmalısın)" },
            { "type": 1, "name": "durdur", "description": "Müziği durdur, bot odadan çıksın (botla aynı odada olmalısın)" },
        ],
    })
}

/// Sıra listesinin yazısı.
pub fn liste_yazisi(kanal: Option<&str>, liste: &[(String, String)]) -> String {
    let Some(k) = kanal else {
        return "Şu an çalan bir şey yok. GMID Tool'da bir şarkıya \"Discord'da çal\" de.".into();
    };
    if liste.is_empty() {
        return format!("🔊 <#{k}> · sıra boş");
    }
    let mut s = format!("🔊 <#{k}>\n▶️ **{}** · <@{}>", liste[0].0, liste[0].1);
    for (i, (ad, kim)) in liste.iter().enumerate().skip(1).take(10) {
        s += &format!("\n{i}. {ad} · <@{kim}>");
    }
    if liste.len() > 11 {
        s += &format!("\n… ve {} şarkı daha", liste.len() - 11);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ses_turleri_taninir() {
        assert_eq!(ses_turu(b"ID3\x04\0\0"), Some("mp3"));
        assert_eq!(ses_turu(&[0xFF, 0xFB, 0x90, 0x00]), Some("mp3"));
        assert_eq!(ses_turu(b"\0\0\0\x20ftypM4A "), Some("m4a"));
        assert_eq!(ses_turu(b"OggS\0\x02"), Some("ogg"));
        assert_eq!(ses_turu(b"RIFF\0\0\0\0WAVEfmt "), Some("wav"));
        assert_eq!(ses_turu(b"<html>"), None);
    }

    #[test]
    fn liste_yazisi_bicimi() {
        assert!(liste_yazisi(None, &[]).contains("Discord'da çal"));
        let l = vec![
            ("A".to_string(), "u1".to_string()),
            ("B".to_string(), "u2".to_string()),
        ];
        assert_eq!(
            liste_yazisi(Some("k"), &l),
            "🔊 <#k>\n▶️ **A** · <@u1>\n1. B · <@u2>"
        );
    }

    #[test]
    fn bekleyen_iki_olay_gelince_tamamlanir() {
        let m = Muzik::default();
        let (tx, mut rx) = oneshot::channel();
        m.bekleyen.lock().unwrap().insert(
            "g".into(),
            Bekleyen {
                gonder: Some(tx),
                ..Default::default()
            },
        );
        m.ses_sunucusu(&json!({ "guild_id": "g", "token": "t", "endpoint": "e:443" }));
        assert!(rx.try_recv().is_err());
        assert_eq!(
            m.kendi_ses_durumu(&json!({ "guild_id": "g", "session_id": "o", "channel_id": "k" })),
            None
        );
        assert_eq!(
            rx.try_recv().unwrap(),
            ("o".into(), "t".into(), "e:443".into())
        );
        // Beklenmeyen "kanal yok": bot atıldı.
        m.bekleyen.lock().unwrap().clear();
        assert_eq!(
            m.kendi_ses_durumu(&json!({ "guild_id": "g", "session_id": "o", "channel_id": null })),
            Some("g".into())
        );
    }
}
