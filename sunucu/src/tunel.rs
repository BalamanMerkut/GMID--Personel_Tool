// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Dışarı açma: CGNAT arkasındaki bilgisayarda port açmadan arkadaşların bağlanması. Cloudflare'in resmî
//! `cloudflared` programı dışarı doğru bir bağlantı kurar ve geçici bir `https://….trycloudflare.com` adresi
//! verir (hesap gerekmez). Yalnız yönetici GMID Tool'dan açınca çalışır; seçim hatırlanır.
//!
//! Adres, bilgisayar ya da `cloudflared` yeniden başlayınca değişir. Sunucu kendini güncellerken `cloudflared`
//! açık bırakılır ve yeni sürüm onu devralır: adres korunur. Arkadaşlar adresi elle yazmaz; Discord'daki davet
//! kartı (`bot/davet.rs`) her basışta o anki adresi ve kişiye özel tek kullanımlık kodu verir.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db, Kullanici};
use crate::{bot, Sunucu};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const INDIR: &str = "https://github.com/cloudflare/cloudflared/releases/latest/download/";
const PROGRAM: &str = if cfg!(windows) {
    "cloudflared.exe"
} else {
    "cloudflared"
};
/// `cloudflared` durumunu yalnız bu bilgisayara bu kapıdan bildirir.
const OLCUM: u16 = 8783;
/// İndirilen program bu kadar eskiyince yenilenir.
const TAZE: Duration = Duration::from_secs(30 * 24 * 3600);
/// Bağlantı bu kadar kopuk kalırsa program yeniden başlatılır.
const KOPUK_SINIRI: Duration = Duration::from_secs(180);
/// Davet kodunun ömrü.
const DAVET_OMRU_MS: i64 = 15 * 60 * 1000;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS sunucu_ayar (ad TEXT PRIMARY KEY, deger TEXT NOT NULL);",
    )
}

impl Db {
    /// Küçük kalıcı değerler (ör. botun tek duran kartının mesaj kimliği).
    pub fn ayar_oku(&self, ad: &str) -> Option<String> {
        self.0
            .query_row("SELECT deger FROM sunucu_ayar WHERE ad = ?1", [ad], |r| {
                r.get(0)
            })
            .ok()
    }

    pub fn ayar_yaz(&self, ad: &str, deger: &str) {
        if let Err(e) = self.0.execute(
            "INSERT OR REPLACE INTO sunucu_ayar (ad, deger) VALUES (?1, ?2)",
            [ad, deger],
        ) {
            eprintln!("Ayar kaydedilemedi ({ad}): {e}");
        }
    }

    fn tunel_istenen(&self) -> bool {
        self.0
            .query_row(
                "SELECT deger FROM sunucu_ayar WHERE ad = 'tunel'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .is_some_and(|d| d == "1")
    }

    fn tunel_yaz(&self, acik: bool) -> Result<(), String> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO sunucu_ayar (ad, deger) VALUES ('tunel', ?1)",
                [if acik { "1" } else { "0" }],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Daha önce giriş yapmış biri mi?
    pub fn taniniyor(&self, id: &str) -> bool {
        self.0
            .query_row("SELECT 1 FROM kullanicilar WHERE id = ?1", [id], |_| Ok(()))
            .is_ok()
    }
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Asama {
    #[default]
    Kapali,
    Indiriliyor,
    Aciliyor,
    Acik,
    Hata,
}

#[derive(Default)]
struct Ic {
    istenen: bool,
    asama: Asama,
    adres: Option<String>,
    hata: Option<String>,
}

#[derive(Default)]
pub struct Tunel {
    ic: Mutex<Ic>,
    uyan: Condvar,
    /// Kiralık sunucudaki kalıcı adres; varsa `cloudflared` hiç çalışmaz, sunucu hep dışarı açıktır.
    sabit: Option<String>,
    /// Tek kullanımlık davet kodları: kod → (kişi, son geçerlilik).
    davetler: Mutex<HashMap<String, (Kullanici, i64)>>,
}

impl Tunel {
    pub fn sabit(adres: Option<String>) -> Tunel {
        Tunel {
            sabit: adres,
            ..Tunel::default()
        }
    }

    fn ic(&self) -> MutexGuard<'_, Ic> {
        self.ic.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Dışarıdan ulaşılan adres (yalnız gerçekten açıkken).
    pub fn adres(&self) -> Option<String> {
        if self.sabit.is_some() {
            return self.sabit.clone();
        }
        let i = self.ic();
        (i.asama == Asama::Acik).then(|| i.adres.clone()).flatten()
    }

    /// Yönetici dışarı açmayı seçti mi (adres henüz hazır olmasa da).
    pub fn istenen(&self) -> bool {
        self.sabit.is_some() || self.ic().istenen
    }

    fn iste(&self, acik: bool) {
        let mut i = self.ic();
        i.istenen = acik;
        i.hata = None;
        i.asama = if acik { Asama::Aciliyor } else { Asama::Kapali };
        i.adres = None;
        drop(i);
        self.uyan.notify_all();
    }

    fn yaz(&self, asama: Asama, adres: Option<String>, hata: Option<String>) {
        let mut i = self.ic();
        // Bu arada kapatıldıysa eski sonuç yazılmaz.
        if i.istenen {
            (i.asama, i.adres, i.hata) = (asama, adres, hata);
        }
    }

    /// Bekler; açma/kapama istenince erken uyanır.
    fn bekle(&self, sure: Duration) {
        let i = self.ic();
        let once = i.istenen;
        let _ = self.uyan.wait_timeout_while(i, sure, |i| i.istenen == once);
    }

    fn gorunum(&self) -> Value {
        if let Some(a) = &self.sabit {
            return json!({
                "acik": true, "asama": "acik", "adres": a, "hata": null, "sabit": true,
                "bot": !bot::sunuculari().is_empty(),
                "surum": env!("CARGO_PKG_VERSION"),
                "guncelleme": crate::guncelle::son_sonuc(),
            });
        }
        let i = self.ic();
        json!({
            "acik": i.istenen,
            "asama": match i.asama {
                Asama::Kapali => "kapali",
                Asama::Indiriliyor => "indiriliyor",
                Asama::Aciliyor => "aciliyor",
                Asama::Acik => "acik",
                Asama::Hata => "hata",
            },
            "adres": i.adres,
            "hata": i.hata,
            "bot": !bot::sunuculari().is_empty(),
        })
    }

    /// Discord'da düğmeye basan kişi için tek kullanımlık kod.
    pub fn davet_yaz(&self, k: Kullanici, t: i64) -> Result<String, String> {
        let kod = crate::db::yeni_anahtar()?;
        let mut d = self.davetler.lock().unwrap_or_else(|e| e.into_inner());
        // Kişinin eski kodu ve süresi geçenler düşer.
        d.retain(|_, (kisi, son)| *son > t && kisi.id != k.id);
        d.insert(kod.clone(), (k, t + DAVET_OMRU_MS));
        Ok(kod)
    }

    /// Kişinin henüz kullanılmamış davetleri geçersiz olur.
    pub fn davetleri_sil(&self, kisi: &str) {
        self.davetler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, (k, _)| k.id != kisi);
    }

    /// Kod kimin adına (kod harcanmaz).
    fn davet_bak(&self, kod: &str, t: i64) -> Option<Kullanici> {
        let d = self.davetler.lock().unwrap_or_else(|e| e.into_inner());
        d.get(kod)
            .filter(|(_, son)| *son > t)
            .map(|(k, _)| k.clone())
    }

    fn davet_al(&self, kod: &str, t: i64) -> Option<Kullanici> {
        let mut d = self.davetler.lock().unwrap_or_else(|e| e.into_inner());
        let (k, son) = d.remove(kod)?;
        (son > t).then_some(k)
    }
}

// ---------------------------------------------------------------- cloudflared

fn klasor(s: &Sunucu) -> PathBuf {
    let k = s.ayar.veritabani.parent().unwrap_or(Path::new("."));
    let k = if k.as_os_str().is_empty() {
        Path::new(".")
    } else {
        k
    };
    std::path::absolute(k).unwrap_or_else(|_| k.to_path_buf())
}

/// Bu bilgisayar için resmî dosyanın adı.
fn dosya_adi() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("cloudflared-windows-amd64.exe"),
        ("linux", "x86_64") => Some("cloudflared-linux-amd64"),
        ("linux", "aarch64") => Some("cloudflared-linux-arm64"),
        _ => None,
    }
}

fn program_mi(b: &[u8]) -> bool {
    b.len() > 5_000_000 && (b.starts_with(b"MZ") || b.starts_with(b"\x7fELF"))
}

fn indir(hedef: &Path) -> Result<(), String> {
    let ad = dosya_adi().ok_or("Bu bilgisayar türü için cloudflared yok")?;
    eprintln!("[dışarı aç] Cloudflare'in resmî bağlantı programı indiriliyor (cloudflared)…");
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();
    let b = ajan
        .get(format!("{INDIR}{ad}"))
        .call()
        .map_err(|e| format!("cloudflared indirilemedi: {e}"))?
        .into_body()
        .with_config()
        .limit(200 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("cloudflared indirilemedi: {e}"))?;
    if !program_mi(&b) {
        return Err("İndirilen cloudflared dosyası bozuk".into());
    }
    let gecici = hedef.with_extension("yeni");
    std::fs::write(&gecici, &b).map_err(|e| format!("cloudflared kaydedilemedi: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&gecici, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&gecici, hedef).map_err(|e| format!("cloudflared kaydedilemedi: {e}"))
}

/// Çalıştırılacak program; yoksa indirilir, eskidiyse yenilenir (yenilenemezse eskisi kullanılır).
fn program(s: &Sunucu) -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("GMID_CLOUDFLARED") {
        return Ok(PathBuf::from(p));
    }
    let yol = klasor(s).join(PROGRAM);
    let yas = std::fs::metadata(&yol)
        .and_then(|m| m.modified())
        .ok()
        .map(|t| t.elapsed().unwrap_or_default());
    match yas {
        Some(y) if y < TAZE => {}
        Some(_) => {
            if let Err(e) = indir(&yol) {
                eprintln!("[dışarı aç] {e}; eldeki sürüm kullanılıyor");
            }
        }
        None => {
            s.tunel.yaz(Asama::Indiriliyor, None, None);
            indir(&yol)?;
        }
    }
    Ok(yol)
}

/// `cloudflared`in yerel durum sayfası.
fn olcum(yol: &str) -> Option<String> {
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .into();
    ajan.get(format!("http://127.0.0.1:{OLCUM}/{yol}"))
        .call()
        .ok()?
        .into_body()
        .read_to_string()
        .ok()
}

/// `/quicktunnel` yanıtından adres. Yalnız Cloudflare'in geçici adresleri kabul edilir.
fn adres_oku(metin: &str) -> Option<String> {
    let v: Value = serde_json::from_str(metin).ok()?;
    let ad = v["hostname"].as_str()?.trim_start_matches("https://");
    let on = ad.strip_suffix(".trycloudflare.com")?;
    (!on.is_empty() && on.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| format!("https://{ad}"))
}

fn baslat(s: &Sunucu) -> Result<Child, String> {
    let p = program(s)?;
    let k = klasor(s);
    // Bilgisayarda eski bir cloudflared ayarı varsa karışmasın diye boş ayar dosyası verilir.
    let bos = k.join("cloudflared-bos.yml");
    std::fs::write(&bos, "").map_err(|e| format!("Ayar dosyası yazılamadı: {e}"))?;
    let gunluk = k.join("cloudflared.log");
    let _ = std::fs::remove_file(&gunluk);
    let cocuk = Command::new(&p)
        .arg("tunnel")
        .arg("--config")
        .arg(&bos)
        .arg("--no-autoupdate")
        .args(["--metrics", &format!("127.0.0.1:{OLCUM}")])
        .args(["--loglevel", "warn"])
        .arg("--logfile")
        .arg(&gunluk)
        .args([
            "--url",
            &format!("http://127.0.0.1:{}", s.ayar.adres.port()),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cloudflared başlatılamadı: {e}"))?;
    // Güncellemeden sonra yeni sürüm bu süreci devralıp kapatabilsin.
    let _ = std::fs::write(k.join("cloudflared.pid"), cocuk.id().to_string());
    Ok(cocuk)
}

/// Çalışan `cloudflared`i kapatır: kendi başlattığımızı ya da güncellemeden önceki sürümden kalanı.
fn durdur(s: &Sunucu, cocuk: &mut Option<Child>) {
    let pid = klasor(s).join("cloudflared.pid");
    if let Some(mut c) = cocuk.take() {
        let _ = c.kill();
        let _ = c.wait();
    } else if olcum("quicktunnel").is_some() {
        // Durum sayfası yanıt veriyor: pid dosyasındaki süreç bizim cloudflared.
        if let Some(n) = std::fs::read_to_string(&pid)
            .ok()
            .and_then(|m| m.trim().parse::<u32>().ok())
        {
            let n = n.to_string();
            let mut k = if cfg!(windows) {
                let mut k = Command::new("taskkill");
                k.args(["/F", "/PID", &n]);
                k
            } else {
                let mut k = Command::new("kill");
                k.arg(&n);
                k
            };
            let _ = k.stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
    let _ = std::fs::remove_file(pid);
}

/// Sunucu kapanırken (güncellemede değil) bağlantı da kapanır.
pub fn kapat(s: &Sunucu) {
    if klasor(s).join("cloudflared.pid").exists() {
        durdur(s, &mut None);
    }
}

/// Arka plan işi: istenen duruma getirir, koparsa yeniden kurar.
/// Bilgisayarı uyanık tutma isteği (yalnız Windows; ekran yine kapanabilir). İstek çağıran iş parçacığına aittir:
/// hep aynı yerden çağrılmalı, program kapanınca kendiliğinden kalkar.
fn uyanik_tut(evet: bool) {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetThreadExecutionState(bayrak: u32) -> u32;
        }
        const SUREKLI: u32 = 0x8000_0000;
        const SISTEM: u32 = 1;
        let bayrak = if evet { SUREKLI | SISTEM } else { SUREKLI };
        // SAFETY: yalnız bir sayı alır, bellek paylaşmaz.
        unsafe { SetThreadExecutionState(bayrak) };
    }
    #[cfg(not(windows))]
    let _ = evet;
}

/// Yöneticiden başka bağlı biri var mı?
fn misafir_var(s: &Sunucu) -> bool {
    s.durum.liste().iter().any(|k| !s.yonetici_mi(&k.id))
}

pub fn calis(s: Arc<Sunucu>) {
    if let Some(a) = s.tunel.adres() {
        eprintln!("[dışarı aç] Kalıcı adres: {a}");
        return;
    }
    if s.db().tunel_istenen() {
        s.tunel.iste(true);
    }
    std::thread::spawn(move || {
        let mut cocuk: Option<Child> = None;
        // Sağlıklı görüldüğü (ya da başlatıldığı) son an.
        let mut saglam = Instant::now();
        let mut soylenen: Option<String> = None;
        let mut uyanik = false;
        loop {
            // Arkadaşlar bağlıyken bilgisayar uykuya geçip herkesi düşürmesin.
            let gerek = s.tunel.istenen() && misafir_var(&s);
            if gerek != uyanik {
                uyanik = gerek;
                uyanik_tut(gerek);
                eprintln!(
                    "[dışarı aç] {}",
                    if gerek {
                        "Arkadaşların bağlı: bilgisayar uykuya geçmeyecek (ekran kapanabilir)."
                    } else {
                        "Bağlı arkadaş kalmadı: bilgisayar yine her zamanki gibi uyuyabilir."
                    }
                );
            }
            if !s.tunel.istenen() {
                if cocuk.is_some() || soylenen.is_some() {
                    eprintln!("[dışarı aç] Kapatıldı: artık yalnız bu bilgisayardan ulaşılır.");
                }
                kapat_varsa(&s, &mut cocuk);
                soylenen = None;
                s.tunel.bekle(Duration::from_secs(3600));
                saglam = Instant::now();
                continue;
            }
            let adres = olcum("quicktunnel").as_deref().and_then(adres_oku);
            // `/ready` yalnız Cloudflare'e bağlantı varken 200 döner.
            let hazir = adres.is_some() && olcum("ready").is_some();
            if let (Some(a), true) = (&adres, hazir) {
                saglam = Instant::now();
                if soylenen.as_ref() != Some(a) {
                    eprintln!("[dışarı aç] Arkadaşların bağlanabilir: {a}");
                    eprintln!("[dışarı aç] Discord'da /davet yazıp kartı paylaş; adresi elle vermen gerekmez.");
                    soylenen = Some(a.clone());
                }
                s.tunel.yaz(Asama::Acik, Some(a.clone()), None);
                s.tunel.bekle(Duration::from_secs(15));
                continue;
            }
            let bitti = match &mut cocuk {
                Some(c) => !matches!(c.try_wait(), Ok(None)),
                // Devralınan süreç: durum sayfası yanıt vermiyorsa yok say.
                None => adres.is_none(),
            };
            if !bitti && saglam.elapsed() < KOPUK_SINIRI {
                s.tunel.yaz(Asama::Aciliyor, None, None);
                s.tunel.bekle(Duration::from_secs(1));
                continue;
            }
            // Program kendiliğinden kapandıysa (ör. internet yok) biraz bekleyip yeniden dene.
            let kapandi = bitti && cocuk.is_some();
            durdur(&s, &mut cocuk);
            if kapandi {
                hata_bekle(
                    &s,
                    "Cloudflare'e bağlanılamadı (internet kesik ya da geçici yoğunluk)",
                );
                if !s.tunel.istenen() {
                    continue;
                }
            }
            s.tunel.yaz(Asama::Aciliyor, None, None);
            match baslat(&s) {
                Ok(c) => cocuk = Some(c),
                Err(e) => hata_bekle(&s, &e),
            }
            saglam = Instant::now();
        }
    });
}

fn kapat_varsa(s: &Sunucu, cocuk: &mut Option<Child>) {
    if cocuk.is_some() || klasor(s).join("cloudflared.pid").exists() {
        durdur(s, cocuk);
    }
}

fn hata_bekle(s: &Sunucu, e: &str) {
    eprintln!("[dışarı aç] {e}; yarım dakika sonra yeniden denenecek");
    s.tunel.yaz(Asama::Hata, None, Some(e.to_string()));
    s.tunel.bekle(Duration::from_secs(30));
}

// ---------------------------------------------------------------- HTTP

pub fn yonetici(s: &Sunucu, h: &HeaderMap) -> Result<(), (StatusCode, Json<Value>)> {
    let k = kim(s, h)?;
    if s.yonetici_mi(&k.id) {
        Ok(())
    } else {
        Err(hata(
            StatusCode::FORBIDDEN,
            "Bunu yalnız yönetici yapabilir",
        ))
    }
}

/// GET /api/tunel (yönetici)
pub async fn durum(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    yonetici(&s, &h)?;
    Ok(Json(s.tunel.gorunum()))
}

#[derive(Deserialize)]
pub struct AcIstek {
    pub acik: bool,
}

/// POST /api/tunel {acik} (yönetici)
pub async fn ayarla(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<AcIstek>) -> Sonuc {
    yonetici(&s, &h)?;
    if s.tunel.sabit.is_some() {
        return Ok(Json(s.tunel.gorunum()));
    }
    s.db()
        .tunel_yaz(i.acik)
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if s.tunel.istenen() != i.acik {
        s.tunel.iste(i.acik);
    }
    Ok(Json(s.tunel.gorunum()))
}

#[derive(Deserialize)]
pub struct DavetIstek {
    kod: String,
}

fn gecersiz_davet() -> (StatusCode, Json<Value>) {
    hata(
        StatusCode::FORBIDDEN,
        "Bu davetin süresi geçmiş ya da kullanılmış; Discord'daki karttan yeniden Bağlan'a bas",
    )
}

/// POST /api/davet/kim {kod}: bağlanmadan önce "Ege olarak gireceksin" yazılsın; başkasının bağlantısını açan
/// onun hesabına girdiğini görsün.
pub async fn davet_kimin(State(s): State<Arc<Sunucu>>, Json(i): Json<DavetIstek>) -> Sonuc {
    let k = s
        .tunel
        .davet_bak(i.kod.trim(), simdi())
        .ok_or_else(gecersiz_davet)?;
    Ok(Json(json!({ "kullanici": k })))
}

/// POST /api/davet {kod}: Discord'dan alınan tek kullanımlık kodla giriş.
pub async fn davet(State(s): State<Arc<Sunucu>>, Json(i): Json<DavetIstek>) -> Sonuc {
    let k = s
        .tunel
        .davet_al(i.kod.trim(), simdi())
        .ok_or_else(gecersiz_davet)?;
    let a = s
        .db()
        .giris(&k)
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    eprintln!("Davetle giriş: {} ({})", k.ad, k.id);
    Ok(Json(json!({ "anahtar": a, "kullanici": k })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adres_yalniz_cloudflare() {
        let a = |h: &str| adres_oku(&json!({ "hostname": h }).to_string());
        let beklenen = Some("https://mavi-kale-uc.trycloudflare.com".to_string());
        assert_eq!(a("mavi-kale-uc.trycloudflare.com"), beklenen);
        assert_eq!(a("https://mavi-kale-uc.trycloudflare.com"), beklenen);
        assert_eq!(a(""), None);
        assert_eq!(a(".trycloudflare.com"), None);
        assert_eq!(a("kotu.site/x.trycloudflare.com"), None);
        assert_eq!(adres_oku("404 page not found"), None);
    }

    #[test]
    fn davet_bir_kez_gecer() {
        let t = Tunel::default();
        let k = |id: &str| Kullanici {
            id: id.into(),
            ad: "Ali".into(),
            avatar: None,
        };
        let a = t.davet_yaz(k("1"), 0).unwrap();
        assert_eq!(t.davet_al("yanlis", 1), None);
        assert_eq!(t.davet_al(&a, 1), Some(k("1")));
        assert_eq!(t.davet_al(&a, 1), None);
        // Yeni kod eskisini düşürür; süresi geçen kullanılamaz.
        let b = t.davet_yaz(k("1"), 0).unwrap();
        let c = t.davet_yaz(k("1"), 0).unwrap();
        assert_eq!(t.davet_al(&b, 1), None);
        assert_eq!(t.davet_al(&c, DAVET_OMRU_MS + 1), None);
    }

    #[test]
    fn sabit_adres_hep_acik() {
        let t = Tunel::sabit(Some("https://1-2-3-4.sslip.io".into()));
        assert!(t.istenen());
        assert_eq!(t.adres().as_deref(), Some("https://1-2-3-4.sslip.io"));
        assert_eq!(t.gorunum()["sabit"], true);
        assert!(Tunel::sabit(None).adres().is_none());
    }

    #[test]
    fn uyanik_tutma_cokmez() {
        uyanik_tut(true);
        uyanik_tut(false);
    }

    #[test]
    fn secim_hatirlanir() {
        let db = Db::bellekte();
        assert!(!db.tunel_istenen());
        db.tunel_yaz(true).unwrap();
        assert!(db.tunel_istenen());
        db.tunel_yaz(false).unwrap();
        assert!(!db.tunel_istenen());
    }
}
