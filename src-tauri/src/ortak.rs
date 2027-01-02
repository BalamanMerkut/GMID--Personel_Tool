// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! GMID sunucusunun ortak veri deposu (`sunucu/src/veri.rs`): futbol, fırsatlar, oyun haberleri, film/dizi/oyun
//! bilgisi, şarkı sözleri ve topluluk oyun sunucularının hali önce oradan sorulur. Giriş yapılmadıysa ya da sunucu
//! yanıt vermezse `None` döner ve çağıran, veriyi kaynağından kendisi çeker: sunucu kapalıyken de her şey çalışır.

use serde::de::DeserializeOwned;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Oturum anahtarının ayarı (`social.svelte.ts` yazar).
pub const AYAR: &str = "social.token";
/// Derlemede gelen sunucu adresi (arayüzdeki `SUNUCU_ADRESI` ile aynı); geliştirmede yok.
const ADRES: Option<&str> = option_env!("VITE_GMID_SUNUCU");

static ANAHTAR: Mutex<Option<String>> = Mutex::new(None);
/// Ulaşılamayan sunucuya bu ana kadar yeniden sorulmaz: her veri için ayrı ayrı beklenmesin.
static KAPALI: Mutex<Option<Instant>> = Mutex::new(None);

/// Ayardaki JSON değeri: giriş yapınca anahtar, çıkınca `null`.
fn anahtar_coz(ayar: Option<&str>) -> Option<String> {
    serde_json::from_str::<Option<String>>(ayar?).ok()?
}

/// Açılışta ve her giriş/çıkışta çağrılır.
pub fn anahtar_yaz(ayar: Option<&str>) {
    *ANAHTAR.lock().unwrap_or_else(|e| e.into_inner()) = anahtar_coz(ayar);
    *KAPALI.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn ara_ver(sn: u64) {
    let an = Instant::now() + Duration::from_secs(sn);
    *KAPALI.lock().unwrap_or_else(|e| e.into_inner()) = Some(an);
}

fn iste(yol: &str) -> Option<String> {
    static AJAN: OnceLock<ureq::Agent> = OnceLock::new();
    let adres = ADRES.filter(|a| a.starts_with("https://"))?;
    let kapali = *KAPALI.lock().unwrap_or_else(|e| e.into_inner());
    if kapali.is_some_and(|an| Instant::now() < an) {
        return None;
    }
    let anahtar = ANAHTAR.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let (baglanti, yanit) = (Duration::from_secs(4), Duration::from_secs(20));
    let ajan = AJAN.get_or_init(|| crate::net::agent(baglanti, yanit));
    let Ok(mut r) = ajan
        .get(format!("{}{yol}", adres.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {anahtar}"))
        .call()
    else {
        ara_ver(60);
        return None;
    };
    match r.status().as_u16() {
        200 => r
            .body_mut()
            .with_config()
            .limit(24 * 1024 * 1024)
            .read_to_string()
            .ok(),
        // Oturum kapanmış ya da sunucu eski sürüm.
        401 | 404 => {
            ara_ver(600);
            None
        }
        // Yalnız bu kaynak yanıt vermedi.
        _ => None,
    }
}

/// Kaynağın yanıtı, olduğu gibi.
pub fn metin(url: &str) -> Option<String> {
    iste(&format!("/api/veri?u={}", crate::titles::enc(url)))
}

pub fn json(url: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&metin(url)?).ok()
}

/// Topluluk oyun sunucularının hali.
pub fn oyun_sunuculari<T: DeserializeOwned>() -> Option<T> {
    serde_json::from_str(&iste("/api/oyun-sunuculari")?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anahtar_ayardan_okunur() {
        assert_eq!(anahtar_coz(Some("\"abc\"")).as_deref(), Some("abc"));
        assert_eq!(anahtar_coz(Some("null")), None);
        assert_eq!(anahtar_coz(Some("bozuk")), None);
        assert_eq!(anahtar_coz(None), None);
    }
}
