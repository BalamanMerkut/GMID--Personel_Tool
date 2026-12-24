// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Birlikte seç: "Bu akşam ne oynasak?" ve "Birlikte ne izlesek?". Biri arkadaşlarını seçer; sunucu hepsinin
//! listesindeki ortak oyunları (ya da izlenecekleri) bulur, herkes en çok üç oy verir, açan kişi sonucu açar.
//! Liste iki yerden gelir: kişinin profilinde zaten paylaştıkları ve oylamaya katılırken uygulamasının yolladığı
//! (yalnız bu oylamada durur). Oylamalar bellektedir, üç saat sonra silinir; sunucu yeniden başlarsa kaldığı
//! yerden sürer (`sakla`).
//!
//! İstemciye: `{"tip":"sec","secim":{…}}` ya da `{"tip":"sec","kapandi":"<id>"}`.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Kullanici};
use crate::sosyal::Profil;
use crate::Sunucu;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const OMUR_MS: i64 = 3 * 3600 * 1000;
/// Sonuç açıldıktan sonra bu kadar daha görünür.
const SONUC_MS: i64 = 30 * 60 * 1000;
const EN_COK_KISI: usize = 9;
const EN_COK_ADAY: usize = 60;
pub const OY_HAKKI: usize = 3;
/// Art arda açıp davet yağdırmasın.
const ARA_MS: i64 = 10_000;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tur {
    Oyun,
    Film,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Esya {
    ad: String,
    #[serde(default)]
    kapak: Option<String>,
    #[serde(default)]
    yil: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SecKisi {
    kisi: Kullanici,
    katildi: bool,
    /// Listesi biliniyor (profilinden ya da katılınca).
    listesi: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Aday {
    anahtar: String,
    ad: String,
    kapak: Option<String>,
    yil: Option<i64>,
    kimde: Vec<String>,
    oylar: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Kazanan {
    anahtar: String,
    /// Eşitlik vardı, aralarından kura çekildi.
    kura: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Secim {
    id: String,
    tur: Tur,
    acan: String,
    zaman: i64,
    kisiler: Vec<SecKisi>,
    adaylar: Vec<Aday>,
    sonuc: Option<Kazanan>,
    #[serde(skip)]
    bitti: Option<i64>,
    #[serde(skip)]
    listeler: HashMap<String, Vec<Esya>>,
    #[serde(skip)]
    oylar: HashMap<String, Vec<String>>,
}

#[derive(Default)]
pub struct Secimler(Mutex<HashMap<String, Secim>>);

/// Aynı şeyin iki bilgisayardaki adı biraz farklı olabilir ("Counter-Strike 2", "Counter Strike 2™").
fn anahtar(e: &Esya) -> String {
    let mut a: String =
        e.ad.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
    if let Some(y) = e.yil {
        a.push_str(&format!(":{y}"));
    }
    a
}

fn temizle(l: Vec<Esya>) -> Vec<Esya> {
    l.into_iter()
        .take(2000)
        .filter_map(|mut x| {
            x.ad = x.ad.trim().chars().take(160).collect();
            x.kapak = x.kapak.filter(|k| {
                k.len() < 400 && (k.starts_with("https://") || k.starts_with("/resim/"))
            });
            (!anahtar(&x).is_empty()).then_some(x)
        })
        .collect()
}

/// Profilde zaten paylaşılanlar.
fn profilden(p: Profil, tur: Tur) -> Vec<Esya> {
    match tur {
        Tur::Oyun => p
            .oyunlar
            .into_iter()
            .map(|o| Esya {
                ad: o.ad,
                kapak: o.kapak,
                yil: None,
            })
            .collect(),
        Tur::Film => p
            .puanlar
            .into_iter()
            .filter(|x| x.tur != "game" && x.durum.as_deref() == Some("watchlist"))
            .map(|x| Esya {
                ad: x.ad,
                kapak: x.kapak,
                yil: x.yil,
            })
            .collect(),
    }
}

impl Secim {
    fn uye(&self, id: &str) -> bool {
        self.kisiler.iter().any(|k| k.kisi.id == id)
    }

    fn suresi_doldu(&self, t: i64) -> bool {
        t - self.zaman > OMUR_MS || self.bitti.is_some_and(|b| t - b > SONUC_MS)
    }

    /// Adayları listelerden yeniden kurar: çok kişide olan önce; oy alan hiç düşmez.
    fn kur(&mut self) {
        let mut m: HashMap<String, Aday> = HashMap::new();
        for k in &mut self.kisiler {
            let l = self.listeler.get(&k.kisi.id);
            k.listesi = l.is_some_and(|l| !l.is_empty());
            for x in l.into_iter().flatten() {
                let a = m.entry(anahtar(x)).or_insert_with_key(|key| Aday {
                    anahtar: key.clone(),
                    ad: x.ad.clone(),
                    kapak: None,
                    yil: x.yil,
                    kimde: vec![],
                    oylar: vec![],
                });
                if !a.kimde.contains(&k.kisi.id) {
                    a.kimde.push(k.kisi.id.clone());
                }
                if a.kapak.is_none() {
                    a.kapak.clone_from(&x.kapak);
                }
            }
        }
        for (kisi, l) in &self.oylar {
            for o in l {
                if let Some(a) = m.get_mut(o) {
                    a.oylar.push(kisi.clone());
                }
            }
        }
        // Bir oyun tek kişide varsa birlikte oynanamaz; film ise birinin listesinden de seçilebilir.
        let en_az = if self.tur == Tur::Oyun { 2 } else { 1 };
        let mut l: Vec<Aday> = m
            .into_values()
            .filter(|a| a.kimde.len() >= en_az || !a.oylar.is_empty())
            .collect();
        // Oylar sırayı değiştirmez: basarken kapaklar yerinden oynamasın.
        l.sort_by_cached_key(|a| (std::cmp::Reverse(a.kimde.len()), a.ad.to_lowercase()));
        let mut n = 0;
        l.retain(|a| {
            n += 1;
            n <= EN_COK_ADAY || !a.oylar.is_empty()
        });
        self.adaylar = l;
    }

    fn oy(&mut self, kisi: &str, aday: &str) -> Result<(), &'static str> {
        if !self.adaylar.iter().any(|a| a.anahtar == aday) {
            return Err("Bu artık listede yok");
        }
        let l = self.oylar.entry(kisi.to_string()).or_default();
        if let Some(i) = l.iter().position(|x| x == aday) {
            l.remove(i);
        } else if l.len() >= OY_HAKKI {
            return Err("Üç oy hakkın var; önce birini geri al");
        } else {
            l.push(aday.to_string());
        }
        self.kur();
        Ok(())
    }

    /// En çok oyu alan; eşitlikte `zar(n)` ile kura.
    fn bitir(&mut self, zar: impl Fn(usize) -> usize, t: i64) -> Result<(), &'static str> {
        let en = self.adaylar.iter().map(|a| a.oylar.len()).max();
        let Some(en) = en.filter(|n| *n > 0) else {
            return Err("Henüz kimse oy vermedi");
        };
        let l: Vec<&Aday> = self
            .adaylar
            .iter()
            .filter(|a| a.oylar.len() == en)
            .collect();
        let k = l[zar(l.len()) % l.len()].anahtar.clone();
        self.sonuc = Some(Kazanan {
            anahtar: k,
            kura: l.len() > 1,
        });
        self.bitti = Some(t);
        Ok(())
    }
}

fn rastgele(n: usize) -> usize {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    u32::from_le_bytes(b) as usize % n.max(1)
}

impl Secimler {
    fn ic(&self) -> std::sync::MutexGuard<'_, HashMap<String, Secim>> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let t = simdi();
        m.retain(|_, s| !s.suresi_doldu(t));
        m
    }
}

// ---------------- yeniden açılış ----------------

/// Kayıttaki oylama: uygulamaya gitmeyen alanlarıyla (listeler ve oylar) birlikte.
#[derive(Serialize, Deserialize)]
struct Kayit {
    secim: Secim,
    bitti: Option<i64>,
    listeler: HashMap<String, Vec<Esya>>,
    oylar: HashMap<String, Vec<String>>,
}

impl Secimler {
    fn yaz(&self) -> String {
        let l: Vec<Kayit> = self
            .ic()
            .values()
            .map(|x| Kayit {
                secim: x.clone(),
                bitti: x.bitti,
                listeler: x.listeler.clone(),
                oylar: x.oylar.clone(),
            })
            .collect();
        serde_json::to_string(&l).unwrap_or_default()
    }

    /// Kayıttakileri yerine koyar (süresi dolanlar `ic` içinde düşer); kaç oylama sürüyor.
    fn yukle(&self, kayit: &str) -> usize {
        let l: Vec<Kayit> = serde_json::from_str(kayit).unwrap_or_default();
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for k in l {
            let mut x = k.secim;
            (x.bitti, x.listeler, x.oylar) = (k.bitti, k.listeler, k.oylar);
            m.insert(x.id.clone(), x);
        }
        drop(m);
        self.ic().len()
    }
}

/// Sunucu kendini güncelleyince ya da kapatılıp açılınca süren oylama kaybolmasın: değiştikçe (en çok üç
/// saniyede bir) kaydedilir, açılışta geri konur.
pub fn sakla(s: Arc<Sunucu>) {
    const AD: &str = "secimler";
    let eski = s.db().ayar_oku(AD);
    if let Some(k) = eski {
        let n = s.secimler.yukle(&k);
        if n > 0 {
            eprintln!("{n} oylama kaldığı yerden sürüyor");
        }
    }
    tokio::spawn(async move {
        // Görünen hâli değişmediyse (listeler yalnız katılınca değişir) bütün listeler yeniden yazılmaz.
        let hal = |s: &Sunucu| -> String {
            let m = s.secimler.ic();
            let mut l: Vec<&Secim> = m.values().collect();
            l.sort_by(|a, b| a.id.cmp(&b.id));
            serde_json::to_string(&l).unwrap_or_default()
        };
        let mut son = hal(&s);
        let mut t = crate::aralikli(std::time::Duration::from_secs(3));
        loop {
            t.tick().await;
            let simdiki = hal(&s);
            if simdiki != son {
                let k = s.secimler.yaz();
                s.db().ayar_yaz(AD, &k);
                son = simdiki;
            }
        }
    });
}

fn yay(s: &Sunucu, x: &Secim) {
    let v = json!({ "tip": "sec", "secim": x });
    for k in &x.kisiler {
        s.durum.kisiye(&k.kisi.id, &v);
    }
}

fn kapandi(s: &Sunucu, x: &Secim) {
    let v = json!({ "tip": "sec", "kapandi": x.id });
    for k in &x.kisiler {
        s.durum.kisiye(&k.kisi.id, &v);
    }
}

fn kotu(m: &str) -> (StatusCode, Json<Value>) {
    hata(StatusCode::BAD_REQUEST, m)
}

fn yok() -> (StatusCode, Json<Value>) {
    hata(StatusCode::NOT_FOUND, "Bu oylama kapanmış")
}

/// Oylamayı değiştirir ve herkese yollar.
fn degistir(
    s: &Sunucu,
    id: &str,
    ben: &str,
    f: impl FnOnce(&mut Secim) -> Result<(), &'static str>,
) -> Sonuc {
    let x = {
        let mut m = s.secimler.ic();
        let x = m.get_mut(id).filter(|x| x.uye(ben)).ok_or_else(yok)?;
        if x.sonuc.is_some() {
            return Err(kotu("Sonuç açıldı, oylama bitti"));
        }
        f(x).map_err(kotu)?;
        x.clone()
    };
    yay(s, &x);
    Ok(Json(json!({ "secim": x })))
}

#[derive(Deserialize)]
pub struct AcIstek {
    tur: Tur,
    kisiler: Vec<String>,
    #[serde(default)]
    liste: Vec<Esya>,
}

/// POST /api/sec: arkadaşlarla oylama aç. Kişinin açık oylaması varsa yerine geçer.
pub async fn ac(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<AcIstek>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let mut kisiler = vec![SecKisi {
        kisi: ben.clone(),
        katildi: true,
        listesi: false,
    }];
    let mut listeler = HashMap::new();
    {
        let db = s.db();
        for id in &i.kisiler {
            if kisiler.iter().any(|k| k.kisi.id == *id) {
                continue;
            }
            if !db.arkadas_mi(&ben.id, id) {
                return Err(hata(
                    StatusCode::FORBIDDEN,
                    "Yalnız arkadaşlarını çağırabilirsin",
                ));
            }
            let Some(kisi) = db.kullanici(id) else {
                continue;
            };
            if let Some((p, _)) = db.profil(id) {
                listeler.insert(id.clone(), temizle(profilden(p, i.tur)));
            }
            kisiler.push(SecKisi {
                kisi,
                katildi: false,
                listesi: false,
            });
        }
    }
    if kisiler.len() < 2 {
        return Err(kotu("En az bir arkadaşını seç"));
    }
    if kisiler.len() > EN_COK_KISI + 1 {
        return Err(kotu("En çok 9 arkadaş çağırabilirsin"));
    }
    listeler.insert(ben.id.clone(), temizle(i.liste));
    let t = simdi();
    let mut x = Secim {
        id: format!("{:08x}{:08x}", rastgele(usize::MAX), rastgele(usize::MAX)),
        tur: i.tur,
        acan: ben.id.clone(),
        zaman: t,
        kisiler,
        adaylar: vec![],
        sonuc: None,
        bitti: None,
        listeler,
        oylar: HashMap::new(),
    };
    x.kur();
    let eski = {
        let mut m = s.secimler.ic();
        let eski = m.values().find(|e| e.acan == ben.id).map(|e| e.id.clone());
        if let Some(e) = eski.as_ref().and_then(|e| m.get(e)) {
            if t - e.zaman < ARA_MS {
                return Err(hata(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Az önce bir oylama açtın, birkaç saniye bekle",
                ));
            }
        }
        let eski = eski.and_then(|e| m.remove(&e));
        m.insert(x.id.clone(), x.clone());
        eski
    };
    if let Some(e) = eski {
        kapandi(&s, &e);
    }
    yay(&s, &x);
    Ok(Json(json!({ "secim": x })))
}

/// GET /api/sec: çağrıldığım ve katıldığım oylamalar, en yeni önce.
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    let mut l: Vec<Secim> = {
        let m = s.secimler.ic();
        m.values().filter(|x| x.uye(&ben.id)).cloned().collect()
    };
    l.sort_by_key(|x| std::cmp::Reverse(x.zaman));
    Ok(Json(json!({ "secimler": l })))
}

#[derive(Deserialize)]
pub struct KatilIstek {
    #[serde(default)]
    liste: Vec<Esya>,
}

/// POST /api/sec/{id}/katil: listem bu oylamaya eklenir.
pub async fn katil(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(i): Json<KatilIstek>,
) -> Sonuc {
    let ben = kim(&s, &h)?;
    let l = temizle(i.liste);
    degistir(&s, &id, &ben.id, |x| {
        for k in &mut x.kisiler {
            if k.kisi.id == ben.id {
                k.katildi = true;
            }
        }
        if !l.is_empty() {
            x.listeler.insert(ben.id.clone(), l);
        }
        x.kur();
        Ok(())
    })
}

#[derive(Deserialize)]
pub struct OyIstek {
    aday: String,
}

/// POST /api/sec/{id}/oy: oy ver ya da geri al.
pub async fn oy(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(i): Json<OyIstek>,
) -> Sonuc {
    let ben = kim(&s, &h)?;
    degistir(&s, &id, &ben.id, |x| {
        if !x.kisiler.iter().any(|k| k.kisi.id == ben.id && k.katildi) {
            return Err("Önce oylamaya katıl");
        }
        x.oy(&ben.id, &i.aday)
    })
}

/// POST /api/sec/{id}/bitir: açan kişi sonucu açar.
pub async fn bitir(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<String>) -> Sonuc {
    let ben = kim(&s, &h)?;
    degistir(&s, &id, &ben.id, |x| {
        if x.acan != ben.id {
            return Err("Sonucu oylamayı açan kişi açar");
        }
        x.bitir(rastgele, simdi())
    })
}

/// DELETE /api/sec/{id}: açan kişi kapatır; çağrılan kişi ayrılır.
pub async fn cik(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<String>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let (x, kapat) = {
        let mut m = s.secimler.ic();
        let x = m.get_mut(&id).filter(|x| x.uye(&ben.id)).ok_or_else(yok)?;
        // Tek başına kalınca da oylamanın anlamı yok.
        if x.acan == ben.id || (x.kisiler.len() <= 2 && x.sonuc.is_none()) {
            (m.remove(&id).ok_or_else(yok)?, true)
        } else {
            x.kisiler.retain(|k| k.kisi.id != ben.id);
            x.listeler.remove(&ben.id);
            x.oylar.remove(&ben.id);
            // Sonuç açıldıysa kazanan listede kalmalı.
            if x.sonuc.is_none() {
                x.kur();
            }
            (x.clone(), false)
        }
    };
    if kapat {
        kapandi(&s, &x);
    } else {
        yay(&s, &x);
        s.durum
            .kisiye(&ben.id, &json!({ "tip": "sec", "kapandi": id }));
    }
    Ok(Json(json!({})))
}

#[cfg(test)]
mod testler {
    use super::*;

    fn e(ad: &str) -> Esya {
        Esya {
            ad: ad.into(),
            kapak: None,
            yil: None,
        }
    }

    fn secim(tur: Tur, l: &[(&str, &[&str])]) -> Secim {
        let mut s = Secim {
            id: "a".into(),
            tur,
            acan: l[0].0.into(),
            zaman: 0,
            kisiler: l
                .iter()
                .map(|(k, _)| SecKisi {
                    kisi: Kullanici {
                        id: k.to_string(),
                        ad: k.to_string(),
                        avatar: None,
                    },
                    katildi: true,
                    listesi: false,
                })
                .collect(),
            adaylar: vec![],
            sonuc: None,
            bitti: None,
            listeler: l
                .iter()
                .map(|(k, x)| (k.to_string(), x.iter().map(|a| e(a)).collect()))
                .collect(),
            oylar: HashMap::new(),
        };
        s.kur();
        s
    }

    fn adlar(s: &Secim) -> Vec<&str> {
        s.adaylar.iter().map(|a| a.ad.as_str()).collect()
    }

    #[test]
    fn ortak_oyunlar_hepsinde_olan_once() {
        let s = secim(
            Tur::Oyun,
            &[
                ("1", &["Counter-Strike 2", "Valheim", "Hades"]),
                ("2", &["Counter Strike 2™", "Valheim"]),
                ("3", &["counter-strike 2", "Rust"]),
            ],
        );
        assert_eq!(
            adlar(&s),
            ["Counter-Strike 2", "Valheim"],
            "tek kişide olan çıkmaz"
        );
        assert_eq!(s.adaylar[0].kimde, ["1", "2", "3"]);
        let f = secim(Tur::Film, &[("1", &["Dune"]), ("2", &["Alien", "Dune"])]);
        assert_eq!(
            adlar(&f),
            ["Dune", "Alien"],
            "filmde birinin istediği de aday"
        );
    }

    #[test]
    fn oy_hakki_uc_kazanan_ve_kura() {
        let hepsi: &[&str] = &["A1", "B1", "C1", "D1"];
        let mut s = secim(Tur::Oyun, &[("1", hepsi), ("2", hepsi)]);
        assert!(s.bitir(|_| 0, 1).is_err(), "oy yokken sonuç açılmaz");
        for x in ["a1", "b1", "c1"] {
            s.oy("1", x).unwrap();
        }
        assert!(s.oy("1", "d1").is_err());
        s.oy("1", "c1").unwrap();
        s.oy("1", "d1").unwrap();
        assert!(s.oy("2", "yok").is_err());
        s.oy("2", "b1").unwrap();
        let mut t = s.clone();
        t.bitir(|_| 7, 1).unwrap();
        let k = t.sonuc.as_ref().unwrap();
        assert_eq!((k.anahtar.as_str(), k.kura), ("b1", false));
        s.oy("2", "a1").unwrap();
        s.bitir(|n| n - 1, 1).unwrap();
        assert!(s.sonuc.as_ref().unwrap().kura, "iki oyun da 2 oy aldı");
        assert!(s.suresi_doldu(1 + SONUC_MS + 1));
    }

    #[test]
    fn yeniden_acilista_oylama_surer() {
        let hepsi: &[&str] = &["A1", "B1"];
        let mut s = secim(Tur::Oyun, &[("1", hepsi), ("2", hepsi)]);
        s.zaman = simdi();
        s.oy("1", "a1").unwrap();
        let mut eski = s.clone();
        (eski.id, eski.zaman) = ("eski".into(), simdi() - OMUR_MS - 1);
        let a = Secimler::default();
        a.ic().insert("a".into(), s);
        let kayit = a.yaz();
        a.ic().insert("eski".into(), eski);
        let b = Secimler::default();
        assert_eq!(b.yukle(&kayit), 1);
        let mut m = b.ic();
        let x = m.get_mut("a").unwrap();
        // Listeler ve oylar da döndü: oy vermeye devam edilir.
        x.oy("2", "a1").unwrap();
        assert_eq!(x.adaylar[0].oylar.len(), 2);
        assert_eq!(x.adaylar.len(), 2);
        drop(m);
        assert_eq!(Secimler::default().yukle("bozuk"), 0);
    }

    #[test]
    fn profilden_yalniz_izlenecekler() {
        let p: Profil = serde_json::from_value(json!({ "puanlar": [
            { "anahtar": "a", "tur": "movie", "ad": "Dune", "yil": 2021, "durum": "watchlist" },
            { "anahtar": "b", "tur": "movie", "ad": "Alien", "durum": "watched" },
            { "anahtar": "c", "tur": "game", "ad": "Rust", "durum": "watchlist" }] }))
        .unwrap();
        let l = profilden(p, Tur::Film);
        assert_eq!(l.len(), 1);
        assert_eq!(anahtar(&l[0]), "dune:2021");
        let kotu = temizle(vec![Esya {
            ad: "x".into(),
            kapak: Some("javascript:1".into()),
            yil: None,
        }]);
        assert!(kotu[0].kapak.is_none());
    }
}
