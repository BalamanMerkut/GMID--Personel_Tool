// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Uşağın sesi. Sözler bir kez seslendirilip programa konmuştur: internete bir şey gitmez, beklenmez. Bildirimde
//! yazan değişken bölüm ("Valorant açılıyor") okunmaz, yerine genel söz söylenir. Ayar `dictation.usakSes`.

#![cfg_attr(not(windows), allow(dead_code))]

use super::usak::Emir;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use tauri::{AppHandle, Manager};

macro_rules! sesler {
    ($($ad:literal),* $(,)?) => {
        const SESLER: &[(&str, &[u8])] = &[$(($ad, include_bytes!(concat!("../../sesler/edgar/", $ad, ".wav")))),*];
    };
}
sesler!(
    "buyurun-1",
    "buyurun-2",
    "hazir-1",
    "hazir-2",
    "aciyorum-1",
    "aciyorum-2",
    "oyun",
    "kapatiyorum",
    "bulamadim",
    "ariyorum",
    "bilgisayar-kapat",
    "yeniden-baslat",
    "uyku",
    "vazgectim",
    "kilitle",
    "klip",
    "ekran",
    "oyun-modu-ac",
    "oyun-modu-kapat",
    "tahta",
    "not",
    "sayac",
    "hatirlat",
    "sayac-bitti",
    "rica",
    "gunaydin",
    "iyi-geceler",
    "merhaba",
    "nasilsin",
    "kimsin",
    "buradayim",
    "yardim",
    "anlamadim",
    "yapamadim"
);

/// Bu işte ne denir. Aynı sözün birkaç söylenişi varsa ("aciyorum-1", "aciyorum-2") sırayla kullanılır; `None`:
/// iş kendini belli eder (ses değişir, şarkı durur) ya da yanıt ekranda okunur.
fn soz(e: &Emir, yanit: &str) -> Option<&'static str> {
    if yanit.starts_with("Yapamadım") {
        return Some("yapamadim");
    }
    if yanit.contains("bulamadım") || yanit.contains("açık görünmüyor") {
        return Some("bulamadim");
    }
    Some(match e {
        Emir::Bekle => "buyurun",
        Emir::Vazgec if yanit.contains("açık kalıyor") => "vazgectim",
        Emir::Vazgec => return None,
        Emir::Guc("shutdown", _) => "bilgisayar-kapat",
        Emir::Guc("restart", _) => "yeniden-baslat",
        Emir::Guc(..) => "uyku",
        Emir::Kilitle => "kilitle",
        Emir::Klip => "klip",
        Emir::Ekran => "ekran",
        Emir::OyunModu(true) => "oyun-modu-ac",
        Emir::OyunModu(false) => "oyun-modu-kapat",
        Emir::Cizim => "tahta",
        Emir::Not(n) if n.is_empty() => "hazir",
        Emir::Not(_) => "not",
        Emir::Sayac(_, ad) if ad.is_empty() => "sayac",
        Emir::Sayac(..) => "hatirlat",
        Emir::Ara(..) => "ariyorum",
        Emir::Ac(_) if yanit.contains("İyi oyunlar") => "oyun",
        Emir::Ac(_) => "aciyorum",
        Emir::Kapat(_) => "kapatiyorum",
        Emir::Yardim => "yardim",
        Emir::Anlasilmadi => "anlamadim",
        Emir::Soz(s) => sohbet(s)?,
        Emir::Ses(_)
        | Emir::SesSeviye(_)
        | Emir::SesKes(_)
        | Emir::Medya(_)
        | Emir::Mikrofon(_)
        | Emir::Saat
        | Emir::Hesap(..) => return None,
    })
}

fn sohbet(s: &str) -> Option<&'static str> {
    [
        ("Ne demek", "rica"),
        ("Günaydın", "gunaydin"),
        ("İyi geceler", "iyi-geceler"),
        ("Hoş geldiniz", "merhaba"),
        ("Gümüşler", "nasilsin"),
        ("GMID Malikânesi", "kimsin"),
        ("Buradayım", "buradayim"),
    ]
    .into_iter()
    .find_map(|(bas, ad)| s.starts_with(bas).then_some(ad))
}

fn bul(ad: &str, sira: usize) -> Option<&'static [u8]> {
    let l: Vec<&[u8]> = SESLER
        .iter()
        .filter(|(a, _)| {
            a.strip_prefix(ad)
                .is_some_and(|k| k.is_empty() || k.starts_with('-') && k.len() == 2)
        })
        .map(|(_, s)| *s)
        .collect();
    (!l.is_empty()).then(|| l[sira % l.len()])
}

/// Konuşmanın süresi: 22 050 Hz, 16 bit, tek kanal.
fn sure_ms(ses: &[u8]) -> u64 {
    ses.len() as u64 * 1000 / 44_100
}

/// Uşağın sustuğu an (ms). O ana kadar tuşsuz dinleyici bekler: hoparlörden kendi sözünü duyup komut sanmasın.
static SUSACAK: AtomicU64 = AtomicU64::new(0);

pub fn konusuyor() -> bool {
    (crate::util::now_ms() as u64) < SUSACAK.load(Ordering::Relaxed)
}

pub fn acik(db: &crate::db::Db) -> bool {
    db.setting_json::<bool>("dictation.usakSes").unwrap_or(true)
}

pub fn soyle(app: &AppHandle, e: &Emir, yanit: &str) {
    if !acik(&app.state::<crate::db::Db>()) {
        return;
    }
    // Yalnız adı söylenip hemen devam edildiyse lafa girmez: araya girerse söylenen iş duyulmaz.
    if *e == Emir::Bekle && super::voice::canli().konusuyor {
        return;
    }
    if let Some(ad) = soz(e, yanit) {
        cal(app, ad);
    }
}

/// Kullanıcının kendi komutu ("Edgar, müzik aç") açılınca söylenenler; sırayla.
const KENDI: [&str; 4] = ["hazir-1", "aciyorum-1", "hazir-2", "aciyorum-2"];

/// Kullanıcının kendi komutu çalıştı (`oldu`) ya da açılamadı.
pub fn kendi_komutu(app: &AppHandle, oldu: bool) {
    static SIRA: AtomicUsize = AtomicUsize::new(0);
    if !acik(&app.state::<crate::db::Db>()) {
        return;
    }
    let ad = if oldu {
        KENDI[SIRA.fetch_add(1, Ordering::Relaxed) % KENDI.len()]
    } else {
        "yapamadim"
    };
    cal(app, ad);
}

/// Sözü çalar, süresini döner (ms). Süren sözü keser; çalan hatırlatıcı melodisini kesmez.
pub fn cal(app: &AppHandle, ad: &str) -> u64 {
    static SIRA: AtomicUsize = AtomicUsize::new(0);
    if crate::alarm::caliyor(app) {
        return 0;
    }
    let Some(s) = bul(ad, SIRA.fetch_add(1, Ordering::Relaxed)) else {
        return 0;
    };
    let ms = sure_ms(s) + 150;
    SUSACAK.store(crate::util::now_ms() as u64 + ms, Ordering::Relaxed);
    #[cfg(windows)]
    crate::dictation::ses_cal(s);
    ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_sozun_sesi_var() {
        let s = |x: &str| x.to_string();
        let isler = [
            (Emir::Bekle, ""),
            (Emir::Vazgec, "Vazgeçtim, bilgisayar açık kalıyor."),
            (Emir::Guc("shutdown", None), ""),
            (Emir::Guc("restart", None), ""),
            (Emir::Guc("sleep", None), ""),
            (Emir::Kilitle, ""),
            (Emir::Klip, ""),
            (Emir::Ekran, ""),
            (Emir::OyunModu(true), ""),
            (Emir::OyunModu(false), ""),
            (Emir::Cizim, ""),
            (Emir::Not(s("")), ""),
            (Emir::Not(s("süt")), ""),
            (Emir::Sayac(60, s("")), ""),
            (Emir::Sayac(60, s("çay")), ""),
            (Emir::Ara("google", s("hava")), ""),
            (Emir::Ac(s("valorant")), "Valorant açılıyor. İyi oyunlar."),
            (Emir::Ac(s("discord")), "Discord açılıyor."),
            (Emir::Ac(s("xyz")), "xyz diye bir şey bulamadım."),
            (Emir::Kapat(s("discord")), "Discord kapanıyor."),
            (Emir::Yardim, ""),
            (Emir::Anlasilmadi, ""),
            (Emir::Kilitle, "Yapamadım: hata"),
        ];
        for (e, y) in isler {
            let ad = soz(&e, y).unwrap_or_else(|| panic!("{e:?}"));
            assert!(bul(ad, 0).is_some() && bul(ad, 1).is_some(), "{ad}");
        }
        for ad in [
            "rica",
            "gunaydin",
            "iyi-geceler",
            "merhaba",
            "nasilsin",
            "kimsin",
            "buradayim",
            "sayac-bitti",
        ] {
            assert!(bul(ad, 0).is_some(), "{ad}");
        }
        for ad in KENDI {
            assert!(bul(ad, 0).is_some() && bul(ad, 0) == bul(ad, 1), "{ad}");
        }
        // "oyun" derken "oyun-modu-ac" çalmasın.
        assert_eq!(bul("oyun", 0), bul("oyun", 1));
        assert_ne!(bul("aciyorum", 0), bul("aciyorum", 1));
        assert_eq!(soz(&Emir::Ses(10), "Ses %40."), None);
    }

    #[test]
    fn sesler_beklenen_bicimde() {
        for (ad, s) in SESLER {
            assert_eq!(&s[..4], b"RIFF", "{ad}");
            assert_eq!(
                s[22..28],
                [1, 0, 0x22, 0x56, 0, 0],
                "{ad}: 22 050 Hz, tek kanal"
            );
            assert!((300..8000).contains(&sure_ms(s)), "{ad}: {} ms", sure_ms(s));
        }
    }
}
