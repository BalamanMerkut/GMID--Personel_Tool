// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! "Sıra sende" haberi: Altın Salonu masalarında (okey, tavla, emlak, poker) sıra birine geçince ona canlı bağlantıdan
//! haber verilir. Uygulama bunu yalnız kişi masaya bakmıyorsa gösterir: başka ekranda ya da başka pencerede olan sırasını
//! kaçırmasın. Masaya kimse bakmıyorken saati de buradan işler (bilgisayar oyuncuları beklemeden oynar).

use crate::db::{simdi, Db};
use crate::poker::Rng;
use crate::salon_oda::Bekleyen;
use crate::Sunucu;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

const ARALIK: Duration = Duration::from_secs(1);
/// Masa bundan uzun süredir işlenmediyse ona bakan yok (bakan uygulama saniyede bir yeniler).
const BAKAN_YOK_MS: i64 = 1_500;

/// (poker mi, masa): poker masaları ayrı numaralanır.
type Masa = (bool, i64);

#[derive(Clone, Debug, PartialEq)]
struct Sirada {
    kisi: String,
    oyun: &'static str,
    /// Sıra değil, takas teklifi bekliyor.
    teklif: bool,
}

impl Db {
    /// Şu an hamlesi beklenen kişiler.
    fn siradakiler(&self) -> HashMap<Masa, Sirada> {
        let t = simdi();
        let mut l = HashMap::new();
        for id in self.masa_idleri("salon_oda") {
            let Ok(Some((mut o, son))) = self.oda(id) else {
                continue;
            };
            if t - son > BAKAN_YOK_MS {
                match self.oda_isle(id, None) {
                    Ok(Some(yeni)) => o = yeni,
                    _ => continue,
                }
            }
            let (koltuk, teklif) = match o.o().bekleyen() {
                Some(Bekleyen::Sira(i)) => (i, false),
                Some(Bekleyen::Teklif(i)) => (i, true),
                None => continue,
            };
            let kisi = o.o().koltuklar().get(koltuk).and_then(|k| k.as_ref());
            if let Some(kisi) = kisi.and_then(|k| k.kullanici.clone()) {
                let oyun = o.ad();
                l.insert((false, id), Sirada { kisi, oyun, teklif });
            }
        }
        for id in self.masa_idleri("salon_masa") {
            let Ok(Some((mut m, son))) = self.masa_ani(id) else {
                continue;
            };
            if t - son > BAKAN_YOK_MS {
                match self.masa_isle(id, None, &mut Rng::yeni()) {
                    Ok(Some(yeni)) => m = yeni,
                    _ => continue,
                }
            }
            if m.asama >= 4 {
                continue;
            }
            if let Some(kisi) = m.oyuncular.get(m.sira).and_then(|o| o.kullanici.clone()) {
                let oyun = "poker";
                let teklif = false;
                l.insert((true, id), Sirada { kisi, oyun, teklif });
            }
        }
        l
    }

    fn masa_idleri(&self, tablo: &str) -> Vec<i64> {
        self.0
            .prepare_cached(&format!("SELECT id FROM {tablo}"))
            .and_then(|mut q| Ok(q.query_map([], |r| r.get(0))?.flatten().collect()))
            .unwrap_or_default()
    }
}

/// Önceki bakıştan beri sırası gelenler.
fn yeniler(once: &HashMap<Masa, Sirada>, simdiki: &HashMap<Masa, Sirada>) -> Vec<(Masa, Sirada)> {
    simdiki
        .iter()
        .filter(|(m, s)| once.get(m) != Some(s))
        .map(|(m, s)| (*m, s.clone()))
        .collect()
}

pub fn baslat(s: Arc<Sunucu>) {
    tokio::spawn(async move {
        let mut t = crate::aralikli(ARALIK);
        let mut once = HashMap::new();
        loop {
            t.tick().await;
            let s2 = s.clone();
            let Ok(yeni) = tokio::task::spawn_blocking(move || s2.db().siradakiler()).await else {
                continue;
            };
            for ((_, id), x) in yeniler(&once, &yeni) {
                s.durum.kisiye(
                    &x.kisi,
                    &json!({ "tip": "sira", "oyun": x.oyun, "masa": id, "teklif": x.teklif }),
                );
            }
            once = yeni;
        }
    });
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::db::Kullanici;
    use serde_json::Value;

    fn kisi(id: &str) -> Kullanici {
        Kullanici {
            id: id.into(),
            ad: id.to_uppercase(),
            avatar: None,
        }
    }

    fn hazir() -> Db {
        let d = Db::bellekte();
        for k in ["u", "v"] {
            d.0.execute(
                "INSERT INTO kullanicilar (id, ad, ilk, son) VALUES (?1, ?1, 0, 0)",
                [k],
            )
            .unwrap();
        }
        d
    }

    #[test]
    fn sirasi_gelen_bulunur() {
        let d = hazir();
        let id = d.oda_ac(&kisi("u"), "emlak", &Value::Null).unwrap();
        assert!(d.siradakiler().is_empty(), "oyun başlamadı");
        d.oda_hamle(id, &kisi("v"), &json!({ "eylem": "otur" }))
            .unwrap();
        d.oda_hamle(id, &kisi("u"), &json!({ "eylem": "basla" }))
            .unwrap();
        let bos = HashMap::new();
        let l = d.siradakiler();
        let x = &l[&(false, id)];
        assert!(x.oyun == "emlak" && !x.teklif && ["u", "v"].contains(&x.kisi.as_str()));
        assert_eq!(yeniler(&bos, &l).len(), 1);
        // Sıra aynı kişideyken yeniden söylenmez; karşıya geçince ona söylenir.
        assert!(yeniler(&l, &d.siradakiler()).is_empty());
        let mut sonra = l.clone();
        sonra.get_mut(&(false, id)).unwrap().kisi = "öteki".into();
        assert_eq!(yeniler(&l, &sonra)[0].1.kisi, "öteki");
    }

    #[test]
    fn rulette_sira_yok_pokerde_var() {
        let d = hazir();
        d.oda_ac(&kisi("u"), "rulet", &Value::Null).unwrap();
        assert!(d.siradakiler().is_empty());
        let id = d.masa_ac(&kisi("u"), 5, 600, true).unwrap();
        assert!(d.siradakiler().is_empty(), "el başlamadı");
        d.masa_hamle(id, &kisi("v"), "otur", 600).unwrap();
        d.masa_hamle(id, &kisi("u"), "basla", 0).unwrap();
        assert_eq!(d.siradakiler()[&(true, id)].oyun, "poker");
    }

    #[test]
    fn kimse_bakmazken_saat_isler() {
        let d = hazir();
        let id = d
            .oda_ac(&kisi("u"), "okey", &json!({ "giris": 0, "bot": true }))
            .unwrap();
        d.oda_hamle(id, &kisi("u"), &json!({ "eylem": "basla" }))
            .unwrap();
        // Son bakan 2 saniye önce ayrılmış gibi.
        d.0.execute("UPDATE salon_oda SET guncelleme = guncelleme - 2000", [])
            .unwrap();
        let once: i64 =
            d.0.query_row(
                "SELECT guncelleme FROM salon_oda WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        d.siradakiler();
        let sonra: i64 =
            d.0.query_row(
                "SELECT guncelleme FROM salon_oda WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(sonra > once, "masanın saati işlemedi");
    }
}
