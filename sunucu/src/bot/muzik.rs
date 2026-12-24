// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Müzik botu. GMID Tool'da indirilen bir şarkı "Discord'da çal" ile sunucuya gönderilir; bot şarkıyı
//! gönderen kişinin bulunduğu ses kanalına gelip çalar, sonrakiler sıraya girer.
//!
//! - Bot bir Discord sunucusunda aynı anda tek ses kanalında olabilir. Aynı odadan ikinci kişi şarkı
//!   gönderirse bot yeniden girmez, şarkı sıraya eklenir. Bot başka bir odada dinleyicilere çalıyorsa
//!   "meşgul" denir; o oda boşsa ya da çalacak bir şey kalmadıysa yeni odaya geçer.
//! - İki odada aynı anda müzik için ikinci bir bot hesabı gerekir (Discord bir hesabı tek odaya alır): bkz.
//!   `yardimci`. Şarkı, odada çalan müzisyene, yoksa boştaki ilk müzisyene verilir (`sec`).
//! - Sıra bitince 2 dakika, odada kimse kalmayınca 30 saniye sonra çıkar.
//! - Ses bağlantısı songbird ile (DAVE uçtan uca şifreleme dahil); bağlantı bilgisi ana ağ geçidinden:
//!   op 4 ile kanala girilir, Discord'un VOICE_STATE_UPDATE (oturum) ve VOICE_SERVER_UPDATE (anahtar,
//!   adres) olayları beklenir.
//! - Bağlantı koparsa (internet, uyuyan bilgisayar, Discord'un ses sunucusunu değiştirmesi, botun başka odaya
//!   taşınması) sıra durur ama silinmez; `denetle` 15 saniyede bir yeniden girer, 5 dakikada olmazsa bırakır.

use serde_json::{json, Value};
use songbird::driver::retry::Retry;
use songbird::id::{ChannelId, GuildId, UserId};
use songbird::input::{File, Input};
use songbird::{Config, ConnectionInfo, CoreEvent, Driver, Event, EventContext, EventHandler};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

pub const DOSYA_SINIRI: usize = 60 * 1024 * 1024;
const BOS_SURE: Duration = Duration::from_secs(120);
pub const SIRA_SINIRI: usize = 50;
const YALNIZ_SURE: Duration = Duration::from_secs(30);
/// Kopan bağlantı bu kadar bekledikten sonra denenir: botu atan moderatörün olayı önce gelsin.
const KOPUK_BEKLE: Duration = Duration::from_secs(3);
const KOPUK_ARA: Duration = Duration::from_secs(15);
const KOPUK_SURE: Duration = Duration::from_secs(300);

pub struct Parca {
    pub ad: String,
    pub isteyen: String,
    pub dosya: PathBuf,
    /// Saniye.
    pub sure: Option<u64>,
    pub resim: Option<String>,
    pub baglanti: Option<String>,
}

/// Çalan şarkının panelde gösterilecek hâli.
#[derive(Debug, Clone, PartialEq)]
pub struct Simdi {
    pub kimlik: String,
    pub ad: String,
    pub isteyen: String,
    pub sure: Option<u64>,
    pub resim: Option<String>,
    pub baglanti: Option<String>,
    pub kanal: String,
    pub sonraki: Vec<String>,
    pub duraklatildi: bool,
    pub dongu: bool,
}

/// Çalar panelinin (düğmeli "şimdi çalıyor" mesajı) yeri.
#[derive(Debug, Clone, Default)]
pub struct Panel {
    pub kanal: String,
    pub mesaj: Option<String>,
    /// Panelde en son gösterilen parça (değişince panel yenilenir).
    pub gosterilen: Option<String>,
}

/// Discord'dan gelen ses olayları; çalara `ses_olayi` ile işlenir.
#[derive(Debug, PartialEq)]
pub enum SesOlayi {
    /// (sunucu, oturum): bot ses kanalında değil.
    Cikti(String, String),
    /// (sunucu, kanal): bot bir kanalda (taşınmış olabilir).
    Kanalda(String, String),
    /// Çalarken ses sunucusu değişti.
    Sunucu {
        g: String,
        token: String,
        adres: String,
    },
}

/// Ses kanalına girince Discord'un verdiği bilgiler.
#[derive(Clone, PartialEq)]
struct Giris {
    kanal: String,
    oturum: String,
    token: String,
    adres: String,
}

/// Ses bağlantısı kopunca işaretler (songbird kendi denemelerini bitirdikten sonra).
struct Koptu(Arc<AtomicBool>);

#[async_trait::async_trait]
impl EventHandler for Koptu {
    async fn act(&self, _: &EventContext<'_>) -> Option<Event> {
        self.0.store(true, Ordering::SeqCst);
        None
    }
}

struct Calar {
    driver: Driver,
    /// Botun bulunduğu oda (bir moderatör taşıdıysa yeni oda).
    kanal: String,
    kendi: String,
    /// Kurulu ses bağlantısının bilgileri.
    giris: Giris,
    baglandi: Instant,
    koptu: Arc<AtomicBool>,
    kopuk_beri: Option<Instant>,
    denendi: Option<Instant>,
    /// Parça kimliği (songbird) → parça.
    parcalar: HashMap<String, Parca>,
    bos_beri: Option<Instant>,
    yalniz_beri: Option<Instant>,
    duraklatildi: bool,
    dongu: bool,
    son: Option<String>,
}

#[derive(Default)]
struct Bekleyen {
    oturum: Option<String>,
    sunucu: Option<(String, String)>,
    kanal: String,
    gonder: Option<oneshot::Sender<Giris>>,
}

#[derive(Debug, PartialEq)]
pub enum Hata {
    /// Bot başka bir odada dinleyicilere çalıyor.
    Mesgul(String),
    Baglanti(String),
    /// Sırada `SIRA_SINIRI` şarkı var.
    Dolu,
}

#[derive(Default)]
pub struct Muzik {
    calarlar: tokio::sync::Mutex<HashMap<String, Calar>>,
    bekleyen: Mutex<HashMap<String, Bekleyen>>,
    /// Ana ağ geçidine mesaj (op 4) göndermek için; bağlantı her kurulduğunda yenilenir.
    pub gecit: Mutex<Option<mpsc::UnboundedSender<String>>>,
    /// Ses olayları sırayla işlenir (taşınma + yeni ses sunucusu art arda gelir).
    olaylar: Mutex<Option<mpsc::UnboundedSender<SesOlayi>>>,
    /// Discord'a en son ne zaman (yeniden) bağlanıldı: bundan eski ses bağlantıları geçersizdir.
    gecit_zamani: Mutex<Option<Instant>>,
    paneller: Mutex<HashMap<String, Panel>>,
    /// Paneli aynı anda iki yerden yazmamak için.
    pub panel_kilidi: Mutex<()>,
    /// Yardımcı müzik botunun kimliği ve bulunduğu sunucular (botun kendisinde boş).
    pub yardimci: Mutex<(String, HashSet<String>)>,
    /// Düğme simgeleri (uygulama emojileri): ad → kimlik.
    pub emojiler: Mutex<HashMap<String, String>>,
}

/// Şarkı hangi müzisyene gitsin? `d`: (bulunduğu oda, boşta mı). Hepsi meşgulse ilki ("meşgul" der).
pub fn sec(d: &[(Option<&str>, bool)], kanal: &str) -> usize {
    d.iter()
        .position(|(k, _)| *k == Some(kanal))
        .or_else(|| d.iter().position(|(k, _)| k.is_none()))
        .or_else(|| d.iter().position(|(_, bos)| *bos))
        .unwrap_or(0)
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

fn baglanti_bilgisi(g: &str, kendi: &str, x: &Giris) -> Result<ConnectionInfo, Hata> {
    Ok(ConnectionInfo {
        channel_id: ChannelId(id(&x.kanal)?),
        endpoint: x.adres.clone(),
        guild_id: GuildId(id(g)?),
        session_id: x.oturum.clone(),
        token: x.token.clone(),
        user_id: UserId(id(kendi)?),
    })
}

impl Calar {
    fn yeni(kendi: &str, giris: Giris) -> Calar {
        // Kopunca songbird iki kez kendisi dener; sonrası `denetle`nin işi (kilit uzun tutulmasın).
        let ayar = Config::default().driver_retry(Retry {
            retry_limit: std::num::NonZeroU8::new(2),
            ..Default::default()
        });
        let mut driver = Driver::new(ayar);
        let koptu = Arc::new(AtomicBool::new(false));
        driver.add_global_event(
            Event::Core(CoreEvent::DriverDisconnect),
            Koptu(koptu.clone()),
        );
        Calar {
            driver,
            kanal: giris.kanal.clone(),
            kendi: kendi.to_string(),
            giris,
            baglandi: Instant::now(),
            koptu,
            kopuk_beri: None,
            denendi: None,
            parcalar: HashMap::new(),
            bos_beri: None,
            yalniz_beri: None,
            duraklatildi: false,
            dongu: false,
            son: None,
        }
    }

    /// Aynı çalar (ve sırası) yeni bilgilerle bağlanır.
    async fn baglan(&mut self, g: &str, giris: Giris) -> Result<(), Hata> {
        let bilgi = baglanti_bilgisi(g, &self.kendi, &giris)?;
        self.koptu.store(false, Ordering::SeqCst);
        if let Err(e) = self.driver.connect(bilgi).await {
            self.koptu.store(true, Ordering::SeqCst);
            return Err(Hata::Baglanti(format!("Ses bağlantısı kurulamadı: {e}")));
        }
        self.giris = giris;
        self.baglandi = Instant::now();
        self.kopuk_beri = None;
        self.denendi = None;
        Ok(())
    }

    fn kopuk(&self, gecit_zamani: Option<Instant>) -> bool {
        self.koptu.load(Ordering::SeqCst)
            || self.giris.kanal != self.kanal
            || gecit_zamani.is_some_and(|t| self.baglandi < t)
    }
}

impl Muzik {
    /// Ağ geçidi oturumu yenilendi (READY): Discord eski oturumun ses bağlantısını kapatır.
    pub fn gecit_yenilendi(&self) {
        *self.gecit_zamani.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    fn gecit_zamani(&self) -> Option<Instant> {
        *self.gecit_zamani.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Discord bağlantısı şu an açık mı.
    fn gecit_acik(&self) -> bool {
        self.gecit
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|t| !t.is_closed())
    }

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
                let _ = g.send(Giris {
                    kanal: b.kanal.clone(),
                    oturum: o.clone(),
                    token: t.clone(),
                    adres: e.clone(),
                });
            }
        }
    }

    /// Botun kendi ses durumu (ana ağ geçidinden). Bir moderatör botu sesten atarsa çalar kapanır, taşırsa
    /// yeni odada çalar.
    pub fn kendi_ses_durumu(&self, d: &Value) -> Option<SesOlayi> {
        let g = d["guild_id"].as_str()?;
        let oturum = d["session_id"].as_str().unwrap_or("");
        let kanal = d["channel_id"].as_str();
        let mut b = self.bekleyen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = b.get_mut(g) {
            // Yeniden girerken önce çıkılır; o çıkışın olayı beklenen cevap değildir.
            if kanal.is_some() && !oturum.is_empty() {
                x.oturum = Some(oturum.to_string());
                Self::tamamla(x);
            }
            return None;
        }
        Some(match kanal {
            Some(k) => SesOlayi::Kanalda(g.into(), k.into()),
            None => SesOlayi::Cikti(g.into(), oturum.into()),
        })
    }

    pub fn ses_sunucusu(&self, d: &Value) -> Option<SesOlayi> {
        let (g, t, e) = (
            d["guild_id"].as_str()?,
            d["token"].as_str()?,
            d["endpoint"].as_str()?,
        );
        let mut b = self.bekleyen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = b.get_mut(g) {
            x.sunucu = Some((t.to_string(), e.to_string()));
            Self::tamamla(x);
            return None;
        }
        Some(SesOlayi::Sunucu {
            g: g.into(),
            token: t.into(),
            adres: e.into(),
        })
    }

    /// Ses olaylarının sırası; dönen alıcı `ses_olayi` ile boşaltılır.
    pub fn olay_sirasi(&self) -> mpsc::UnboundedReceiver<SesOlayi> {
        let (tx, rx) = mpsc::unbounded_channel();
        *self.olaylar.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        rx
    }

    pub fn siraya(&self, o: Option<SesOlayi>) {
        let t = self.olaylar.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(o), Some(t)) = (o, t.as_ref()) {
            let _ = t.send(o);
        }
    }

    /// Ses olayını çalana işler; o sunucuda çalar yoksa bir şey yapmaz.
    pub async fn ses_olayi(&self, o: SesOlayi) {
        let mut m = self.calarlar.lock().await;
        match o {
            SesOlayi::Cikti(g, oturum) => {
                // Kopan eski oturumun "çıktı" haberi: bot atılmadı, `denetle` yeniden girer.
                let eski = m.get(&g).is_some_and(|c| {
                    let t = self.gecit_zamani();
                    // Sonuçsuz denemeden sonra odadan biz çıktık.
                    let biz = c.denendi.is_some_and(|d| d.elapsed() < KOPUK_ARA);
                    biz || t.is_some_and(|t| {
                        c.baglandi < t
                            || (t.elapsed() < Duration::from_secs(60) && c.giris.oturum != oturum)
                    })
                });
                if !eski {
                    if let Some(c) = m.remove(&g) {
                        Self::kapat(c);
                    }
                }
            }
            SesOlayi::Kanalda(g, kanal) => {
                if let Some(c) = m.get_mut(&g) {
                    c.kanal = kanal;
                }
            }
            SesOlayi::Sunucu { g, token, adres } => {
                if let Some(c) = m.get_mut(&g) {
                    let giris = Giris {
                        kanal: c.kanal.clone(),
                        oturum: c.giris.oturum.clone(),
                        token,
                        adres,
                    };
                    if giris != c.giris {
                        if let Err(e) = c.baglan(&g, giris).await {
                            eprintln!("[bot] Müzik: ses sunucusu değişti, {e:?}");
                        }
                    }
                }
            }
        }
    }

    /// Ses kanalına girer; Discord'un bağlantı bilgilerini döner. `once_cik`: zaten içerideyse Discord
    /// bilgileri yeniden vermez, önce çıkılır.
    async fn katil(&self, g: &str, kanal: &str, once_cik: bool) -> Result<Giris, Hata> {
        let (tx, rx) = oneshot::channel();
        self.bekleyen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                g.to_string(),
                Bekleyen {
                    kanal: kanal.to_string(),
                    gonder: Some(tx),
                    ..Default::default()
                },
            );
        if once_cik {
            self.ses_kanalina(g, None);
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.ses_kanalina(g, Some(kanal));
        let sonuc = tokio::time::timeout(Duration::from_secs(10), rx).await;
        self.bekleyen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(g);
        match sonuc {
            Ok(Ok(x)) => Ok(x),
            _ => {
                self.ses_kanalina(g, None);
                Err(Hata::Baglanti(
                    "Discord ses sunucusu yanıt vermedi (botun bu kanala Bağlan izni var mı?)"
                        .into(),
                ))
            }
        }
    }

    async fn yeni_calar(&self, g: &str, kanal: &str, kendi: &str) -> Result<Calar, Hata> {
        let giris = self.katil(g, kanal, false).await?;
        let mut c = Calar::yeni(kendi, giris.clone());
        if let Err(e) = c.baglan(g, giris).await {
            self.ses_kanalina(g, None);
            return Err(e);
        }
        Ok(c)
    }

    fn birak(&self, g: &str, c: Calar) {
        Self::kapat(c);
        self.ses_kanalina(g, None);
    }

    /// Çalar susar ve şarkı dosyaları silinir.
    fn kapat(mut c: Calar) {
        c.driver.queue().stop();
        c.driver.leave();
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
            match self.yeni_calar(g, kanal, kendi).await {
                Ok(c) => m.insert(g.to_string(), c),
                Err(e) => {
                    let _ = std::fs::remove_file(&parca.dosya);
                    return Err(e);
                }
            };
        }
        let Some(c) = m.get_mut(g) else {
            return Err(Hata::Baglanti("çalar bulunamadı".into()));
        };
        if c.driver.queue().len() >= SIRA_SINIRI {
            let _ = std::fs::remove_file(&parca.dosya);
            return Err(Hata::Dolu);
        }
        let girdi: Input = File::new(parca.dosya.clone()).into();
        let h = c.driver.enqueue_input(girdi).await;
        c.parcalar.insert(h.uuid().to_string(), parca);
        c.bos_beri = None;
        Ok(c.driver.queue().len().saturating_sub(1))
    }

    /// Herhangi bir sunucuda çalar açık mı (kilit o an alınamıyorsa açık sayılır).
    pub fn calisiyor(&self) -> bool {
        self.calarlar.try_lock().map_or(true, |m| !m.is_empty())
    }

    /// Çalmıyor ya da odasında dinleyen yok: başka odaya geçebilir.
    pub async fn bos_mu(&self, g: &str, dinleyici: impl Fn(&str) -> usize) -> bool {
        self.calarlar
            .lock()
            .await
            .get(g)
            .is_none_or(|c| c.driver.queue().is_empty() || dinleyici(&c.kanal) == 0)
    }

    /// Yardımcı bot bu sunucudaysa kimliği.
    pub fn yardimci_kimligi(&self, g: &str) -> Option<String> {
        let y = self.yardimci.lock().unwrap_or_else(|e| e.into_inner());
        (!y.0.is_empty() && y.1.contains(g)).then(|| y.0.clone())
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
            let simdiki = c.driver.queue().current();
            let kimlik = simdiki.as_ref().map(|h| h.uuid().to_string());
            if kimlik != c.son {
                // Yeni şarkı başladı: duraklatma biter, tekrar açıksa bu şarkı da tekrarlanır.
                c.son = kimlik;
                c.duraklatildi = false;
            }
            if let (true, Some(h)) = (c.dongu, simdiki) {
                let _ = h.enable_loop();
            }
            c.bos_beri = if c.driver.queue().is_empty() {
                c.bos_beri.or(Some(simdi))
            } else {
                None
            };
            let yalniz = dinleyici(g, &c.kanal) == 0;
            c.yalniz_beri = if yalniz {
                c.yalniz_beri.or(Some(simdi))
            } else {
                None
            };
            if c.kopuk(self.gecit_zamani()) {
                let beri = *c.kopuk_beri.get_or_insert(simdi);
                if simdi - beri >= KOPUK_SURE {
                    eprintln!("[bot] Müzik: ses bağlantısı 5 dakikadır kurulamadı, bırakıldı");
                    cik.push(g.clone());
                    continue;
                }
                let sirasi =
                    simdi - beri >= KOPUK_BEKLE && c.denendi.is_none_or(|t| simdi - t >= KOPUK_ARA);
                if sirasi && !yalniz && c.bos_beri.is_none() && self.gecit_acik() {
                    c.denendi = Some(simdi);
                    let kanal = c.kanal.clone();
                    let sonuc = match self.katil(g, &kanal, true).await {
                        Ok(giris) => c.baglan(g, giris).await,
                        Err(e) => Err(e),
                    };
                    match sonuc {
                        Ok(()) => eprintln!("[bot] Müzik: kopan ses bağlantısı yeniden kuruldu"),
                        Err(e) => {
                            c.denendi = Some(Instant::now());
                            eprintln!("[bot] Müzik: yeniden bağlanılamadı ({e:?})");
                        }
                    }
                }
            } else {
                c.kopuk_beri = None;
            }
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

    pub async fn simdi(&self, g: &str) -> Option<Simdi> {
        let m = self.calarlar.lock().await;
        let c = m.get(g)?;
        let sira = c.driver.queue().current_queue();
        let h = sira.first()?;
        let kimlik = h.uuid().to_string();
        let p = c.parcalar.get(&kimlik)?;
        Some(Simdi {
            kimlik,
            ad: p.ad.clone(),
            isteyen: p.isteyen.clone(),
            sure: p.sure,
            resim: p.resim.clone(),
            baglanti: p.baglanti.clone(),
            kanal: c.kanal.clone(),
            sonraki: sira
                .iter()
                .skip(1)
                .filter_map(|h| c.parcalar.get(&h.uuid().to_string()))
                .map(|p| p.ad.clone())
                .collect(),
            duraklatildi: c.duraklatildi,
            dongu: c.dongu,
        })
    }

    /// Duraklat / devam; dönüş: şimdi duraklatılmış mı.
    pub async fn duraklat(&self, g: &str) -> Option<bool> {
        let mut m = self.calarlar.lock().await;
        let c = m.get_mut(g)?;
        c.duraklatildi = !c.duraklatildi;
        let q = c.driver.queue();
        let _ = if c.duraklatildi {
            q.pause()
        } else {
            q.resume()
        };
        Some(c.duraklatildi)
    }

    /// Çalan şarkıyı tekrarla aç/kapat.
    pub async fn dongu(&self, g: &str) -> Option<bool> {
        let mut m = self.calarlar.lock().await;
        let c = m.get_mut(g)?;
        c.dongu = !c.dongu;
        if let Some(h) = c.driver.queue().current() {
            let _ = if c.dongu {
                h.enable_loop()
            } else {
                h.disable_loop()
            };
        }
        Some(c.dongu)
    }

    /// Sıradaki şarkıları karıştırır (çalan yerinde kalır).
    pub async fn karistir(&self, g: &str) -> usize {
        let m = self.calarlar.lock().await;
        let Some(c) = m.get(g) else { return 0 };
        c.driver.queue().modify_queue(|q| {
            let n = q.len();
            for i in (2..n).rev() {
                let mut r = [0u8; 4];
                let _ = getrandom::fill(&mut r);
                let j = 1 + (u32::from_le_bytes(r) as usize) % i;
                q.swap(i, j);
            }
            n.saturating_sub(1)
        })
    }

    fn paneller(&self) -> std::sync::MutexGuard<'_, HashMap<String, Panel>> {
        self.paneller.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Panel yoksa bu kanala açılacak diye kaydeder.
    pub fn panel_kanali(&self, g: &str, kanal: &str) {
        self.paneller()
            .entry(g.to_string())
            .or_insert_with(|| Panel {
                kanal: kanal.to_string(),
                ..Default::default()
            });
    }

    pub fn panel(&self, g: &str) -> Option<Panel> {
        self.paneller().get(g).cloned()
    }

    pub fn panel_yaz(&self, g: &str, p: Option<Panel>) {
        match p {
            Some(p) => self.paneller().insert(g.to_string(), p),
            None => self.paneller().remove(g),
        };
    }

    /// Paneli yenilenmesi gereken sunucular (şarkı değişti ya da müzik bitti).
    pub async fn degisenler(&self) -> Vec<String> {
        let paneller: Vec<(String, Option<String>)> = self
            .paneller()
            .iter()
            .map(|(g, p)| (g.clone(), p.gosterilen.clone()))
            .collect();
        let m = self.calarlar.lock().await;
        paneller
            .into_iter()
            .filter(|(g, gosterilen)| {
                let simdiki = m
                    .get(g)
                    .and_then(|c| c.driver.queue().current())
                    .map(|h| h.uuid().to_string());
                simdiki != *gosterilen
            })
            .map(|(g, _)| g)
            .collect()
    }
}

/// Müzik komutları: `/p`, `/s`, `/q`, `/dc`.
pub fn komutlar() -> Vec<Value> {
    let k = |ad: &str, aciklama: &str| json!({ "name": ad, "type": 1, "description": aciklama, "contexts": [0] });
    let mut p = k("p", "Şarkı çal: adını yaz ya da YouTube / Spotify bağlantısı yapıştır (ses kanalında olmalısın)");
    p["options"] = json!([{ "type": 3, "name": "şarkı", "description": "Şarkı adı ya da bağlantı", "required": true, "max_length": 300 }]);
    vec![
        p,
        k("s", "Sıradaki şarkıya geç (botla aynı odada olmalısın)"),
        k("q", "Çalan ve sıradaki şarkılar"),
        k(
            "dc",
            "Müziği durdur, bot odadan çıksın (botla aynı odada olmalısın)",
        ),
    ]
}

/// Düğme simgeleri: (düğme, uygulama emojisi adı, yedek).
pub const SIMGELER: [(&str, &str, &str); 6] = [
    ("oynat", "gmid_play", "▶️"),
    ("dur", "gmid_pause", "⏸️"),
    ("bitir", "gmid_stop", "⏹️"),
    ("gec", "gmid_skip", "⏭️"),
    ("dongu", "gmid_loop", "🔁"),
    ("karistir", "gmid_shuffle", "🔀"),
];

pub fn sure_yazisi(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "Şimdi çalıyor" paneli (GMID altın çerçeve, düğmeler); `None` = müzik bitti.
pub fn panel_govdesi(s: Option<&Simdi>, emojiler: &HashMap<String, String>) -> Value {
    let simge = |dugme: &str| {
        let (_, ad, yedek) = SIMGELER
            .iter()
            .find(|x| x.0 == dugme)
            .copied()
            .unwrap_or(("", "", "🎵"));
        match emojiler.get(ad) {
            Some(id) => json!({ "id": id, "name": ad }),
            None => json!({ "name": yedek }),
        }
    };
    let resim = |dugme: &str| {
        let (_, ad, _) = SIMGELER
            .iter()
            .find(|x| x.0 == dugme)
            .copied()
            .unwrap_or(("", "", ""));
        emojiler
            .get(ad)
            .map(|id| json!({ "url": format!("https://cdn.discordapp.com/emojis/{id}.png") }))
    };
    let Some(s) = s else {
        let mut e = json!({ "color": super::oda::RENK, "title": "⏹️ Müzik bitti",
            "description": "Salon sessizliğe büründü, efendim. Yeni bir şarkı için `/p` yazmanız yeterli.",
            "footer": { "text": "GMID Malikânesi · Müzik salonu" } });
        if let Some(r) = resim("bitir") {
            e["thumbnail"] = r;
        }
        return json!({ "content": "", "embeds": [e], "components": [] });
    };
    let (baslik, durum) = if s.duraklatildi {
        ("⏸️ Duraklatıldı", "oynat")
    } else if s.dongu {
        ("🔁 Tekrar çalıyor", "dongu")
    } else {
        ("🎶 Şimdi çalıyor", "oynat")
    };
    let ad = match &s.baglanti {
        Some(b) => format!("**[{}]({b})**", s.ad.replace(['[', ']'], "")),
        None => format!("**{}**", s.ad),
    };
    let mut aciklama = format!("{ad}\n\n");
    if let Some(t) = s.sure {
        aciklama += &format!("⏱️ {} · ", sure_yazisi(t));
    }
    aciklama += &format!("İsteyen: <@{}> · 🔊 <#{}>", s.isteyen, s.kanal);
    let mut e = json!({ "color": super::oda::RENK, "title": baslik, "description": aciklama,
        "footer": { "text": "GMID Malikânesi · Müzik salonu · /p ile şarkı ekleyin" } });
    if !s.sonraki.is_empty() {
        let mut liste: String = s
            .sonraki
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, a)| format!("`{}.` {a}\n", i + 1))
            .collect();
        if s.sonraki.len() > 5 {
            liste += &format!("… ve {} şarkı daha", s.sonraki.len() - 5);
        }
        e["fields"] =
            json!([{ "name": format!("Sıradakiler ({})", s.sonraki.len()), "value": liste }]);
    }
    if let Some(r) = resim(durum) {
        e["thumbnail"] = r;
    }
    if let Some(r) = &s.resim {
        e["image"] = json!({ "url": r });
    }
    let dugme = |id: &str, simge_adi: &str, stil: u8| json!({ "type": 2, "style": stil, "custom_id": format!("muzik:{id}"), "emoji": simge(simge_adi) });
    json!({
        "content": "",
        "allowed_mentions": { "parse": [] },
        "embeds": [e],
        "components": [{ "type": 1, "components": [
            dugme("dur", if s.duraklatildi { "oynat" } else { "dur" }, 1),
            dugme("gec", "gec", 2),
            // Kırmızı durdur simgesi gri düğmede seçilsin.
            dugme("bitir", "bitir", 2),
            dugme("dongu", "dongu", if s.dongu { 3 } else { 2 }),
            dugme("karistir", "karistir", 2),
        ] }, { "type": 1, "components": [
            { "type": 2, "style": 2, "custom_id": "muzik:sira", "label": "Sıra", "emoji": { "name": "📜" } },
        ] }],
    })
}

/// Sıra listesinin yazısı.
pub fn liste_yazisi(kanal: Option<&str>, liste: &[(String, String)]) -> String {
    let Some(k) = kanal else {
        return "Şu an çalan bir şey yok. `/p şarkı adı` yazın ya da GMID Tool'da bir şarkıya \"Discord'da çal\" deyin.".into();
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
    fn sarki_uygun_muzisyene_gider() {
        // Tek bot: odada, boşta ya da meşgul; hep o.
        assert_eq!(sec(&[(Some("a"), false)], "b"), 0);
        // İki bot: aynı odadaki, sonra boştaki, sonra dinleyeni kalmayan.
        assert_eq!(sec(&[(Some("a"), false), (Some("b"), false)], "b"), 1);
        assert_eq!(sec(&[(Some("a"), false), (None, true)], "b"), 1);
        assert_eq!(sec(&[(Some("a"), false), (Some("c"), true)], "b"), 1);
        assert_eq!(sec(&[(None, true), (None, true)], "b"), 0);
        assert_eq!(sec(&[(Some("a"), false), (Some("c"), false)], "b"), 0);
    }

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
    fn panel_govdesi_bicimi() {
        let mut s = Simdi {
            kimlik: "k".into(),
            ad: "Şarkı".into(),
            isteyen: "u".into(),
            sure: Some(225),
            resim: Some("https://i.ytimg.com/x.jpg".into()),
            baglanti: Some("https://youtu.be/x".into()),
            kanal: "c".into(),
            sonraki: vec!["B".into()],
            duraklatildi: false,
            dongu: false,
        };
        let mut em = HashMap::new();
        let p = panel_govdesi(Some(&s), &em);
        assert!(p["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("3:45"));
        assert_eq!(p["components"][0]["components"][0]["emoji"]["name"], "⏸️");
        em.insert("gmid_play".to_string(), "99".to_string());
        s.duraklatildi = true;
        let p = panel_govdesi(Some(&s), &em);
        assert_eq!(p["components"][0]["components"][0]["emoji"]["id"], "99");
        assert_eq!(
            p["embeds"][0]["thumbnail"]["url"],
            "https://cdn.discordapp.com/emojis/99.png"
        );
        assert_eq!(panel_govdesi(None, &em)["components"], json!([]));
        assert_eq!(sure_yazisi(3725), "1:02:05");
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
                kanal: "k".into(),
                gonder: Some(tx),
                ..Default::default()
            },
        );
        // Yeniden girerken önceki çıkışın haberi oturum sayılmaz.
        assert_eq!(
            m.kendi_ses_durumu(
                &json!({ "guild_id": "g", "session_id": "eski", "channel_id": null })
            ),
            None
        );
        m.ses_sunucusu(&json!({ "guild_id": "g", "token": "t", "endpoint": "e:443" }));
        assert!(rx.try_recv().is_err());
        assert_eq!(
            m.kendi_ses_durumu(&json!({ "guild_id": "g", "session_id": "o", "channel_id": "k" })),
            None
        );
        let x = rx.try_recv().unwrap();
        assert_eq!(
            [&x.kanal, &x.oturum, &x.token, &x.adres],
            ["k", "o", "t", "e:443"]
        );
        // Beklenmeyen "kanal yok": bot atıldı.
        m.bekleyen.lock().unwrap().clear();
        assert_eq!(
            m.kendi_ses_durumu(&json!({ "guild_id": "g", "session_id": "o", "channel_id": null })),
            Some(SesOlayi::Cikti("g".into(), "o".into()))
        );
    }

    fn deneme_calar() -> Calar {
        Calar::yeni(
            "1",
            Giris {
                kanal: "10".into(),
                oturum: "o".into(),
                token: "t".into(),
                adres: "e".into(),
            },
        )
    }

    #[tokio::test]
    async fn atilinca_kapanir_kopunca_beklenir() {
        let m = Muzik::default();
        m.calarlar.lock().await.insert("5".into(), deneme_calar());
        assert!(!m.calarlar.lock().await["5"].kopuk(m.gecit_zamani()));
        // Discord bağlantısı yenilendi: eski oturumun "çıktı" haberi çaları kapatmaz.
        tokio::time::sleep(Duration::from_millis(5)).await;
        m.gecit_yenilendi();
        m.ses_olayi(SesOlayi::Cikti("5".into(), "o".into())).await;
        assert!(m.calarlar.lock().await["5"].kopuk(m.gecit_zamani()));
        // Yeni oturumla girildikten sonra atılırsa kapanır.
        tokio::time::sleep(Duration::from_millis(5)).await;
        m.calarlar.lock().await.get_mut("5").unwrap().baglandi = Instant::now();
        m.ses_olayi(SesOlayi::Cikti("5".into(), "eski".into()))
            .await;
        assert!(m.kanal("5").await.is_some());
        // Sonuçsuz bir yeniden girme denemesinin çıkışı da kapatmaz.
        m.calarlar.lock().await.get_mut("5").unwrap().denendi = Some(Instant::now());
        m.ses_olayi(SesOlayi::Cikti("5".into(), "o".into())).await;
        assert!(m.kanal("5").await.is_some());
        m.calarlar.lock().await.get_mut("5").unwrap().denendi = None;
        m.ses_olayi(SesOlayi::Cikti("5".into(), "o".into())).await;
        assert!(m.kanal("5").await.is_none());
    }

    #[tokio::test]
    async fn tasininca_yeni_odaya_baglanir() {
        let m = Arc::new(Muzik::default());
        let (tx, mut rx) = mpsc::unbounded_channel();
        *m.gecit.lock().unwrap() = Some(tx);
        let mut c = deneme_calar();
        c.kopuk_beri = Instant::now().checked_sub(Duration::from_secs(5));
        let mut wav = b"RIFF\x24\x77\x01\x00WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\0\x77\x01\0".to_vec();
        wav.resize(44 + 96_000, 0);
        let h = c.driver.enqueue_input(wav.into()).await;
        m.calarlar.lock().await.insert("5".into(), c);
        m.ses_olayi(SesOlayi::Kanalda("5".into(), "11".into()))
            .await;
        assert_eq!(m.kanal("5").await.as_deref(), Some("11"));
        // Bağlantı yokken şarkı ilerlemez, sırada kalır (parça yarım saniyelik).
        tokio::time::sleep(Duration::from_millis(900)).await;
        assert_eq!(
            m.calarlar.lock().await["5"]
                .driver
                .queue()
                .current()
                .map(|x| x.uuid()),
            Some(h.uuid())
        );
        let m2 = m.clone();
        let is = tokio::spawn(async move { m2.denetle(|_, _| 1).await });
        let ilk: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
        let sonra: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
        assert!(ilk["d"]["channel_id"].is_null());
        assert_eq!(sonra["d"]["channel_id"], "11");
        is.abort();
    }

    #[tokio::test]
    async fn bes_dakika_kurulamazsa_birakir() {
        let m = Muzik::default();
        let mut c = deneme_calar();
        c.koptu.store(true, Ordering::SeqCst);
        c.kopuk_beri = Some(Instant::now());
        m.calarlar.lock().await.insert("5".into(), c);
        m.denetle(|_, _| 1).await;
        assert!(m.kanal("5").await.is_some());
        let Some(eski) = Instant::now().checked_sub(KOPUK_SURE) else {
            return;
        };
        m.calarlar.lock().await.get_mut("5").unwrap().kopuk_beri = Some(eski);
        m.denetle(|_, _| 1).await;
        assert!(m.kanal("5").await.is_none());
    }
}
