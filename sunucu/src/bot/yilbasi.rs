// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yeni yıla girince (Türkiye saatiyle 00:00) genel sohbete kâhyadan tek bir kutlama; kimse etiketlenmez.

use super::{kalici_hata, tek_sefer, Bot};
use crate::db::simdi;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Genel sohbete uygunluk: küçük olan daha uygun; `None` = değil.
fn puan(ad: &str, tur: u64) -> Option<u8> {
    let a = ad.to_lowercase();
    if tur != 0
        || ["yetkili", "staff", "moderat", "içerik", "icerik", "kayıt"]
            .iter()
            .any(|x| a.contains(x))
    {
        return None;
    }
    if a.contains("genel-sohbet") {
        Some(0)
    } else if a.contains("sohbet") {
        Some(1)
    } else if a.contains("genel") || a.contains("general") {
        Some(2)
    } else {
        None
    }
}

fn kart(yil: i64) -> Value {
    json!({
        "embeds": [{
            "color": super::oda::RENK,
            "title": format!("🎆 {yil} kutlu olsun, efendim"),
            "description": format!(
                "Malikânenin şöminesi yanıyor, kadehler dolu. Yeni yılınız sağlık, keyif ve bol zaferle geçsin.\n\n🎁 Herkese **{yil} altın** yılbaşı hediyesi: GMID Tool → Altın Salonu'ndan bugün gece yarısına kadar alabilirsiniz."
            ),
            "footer": { "text": "GMID Malikânesi" },
        }],
        "allowed_mentions": { "parse": [] },
    })
}

impl Bot {
    /// Her sunucunun genel sohbeti: (sunucu, kanal).
    pub(super) fn sohbet_kanallari(&self) -> Vec<(String, String)> {
        let d = self.durum();
        let mut en: HashMap<&str, (u8, &str)> = HashMap::new();
        for (id, k) in &d.kanallar {
            if let Some(p) = puan(&k.ad, k.tur) {
                let e = en.entry(k.sunucu.as_str()).or_insert((p, id));
                if (p, id.as_str()) < *e {
                    *e = (p, id);
                }
            }
        }
        en.into_iter()
            .map(|(s, (_, k))| (s.to_string(), k.to_string()))
            .collect()
    }

    pub(super) fn yilbasi_kutla(&self) {
        let Some(yil) = crate::yilbasi::kutlama_yili(simdi()) else {
            return;
        };
        for (sunucu, kanal) in self.sohbet_kanallari() {
            let anahtar = format!("yilbasi:{yil}:{sunucu}");
            if self.s.db().ayar_oku(&anahtar).is_some() {
                continue;
            }
            let yol = format!("/channels/{kanal}/messages");
            let govde = tek_sefer(kart(yil), &format!("yb{yil}{sunucu}"));
            if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
                eprintln!("[bot] Yılbaşı kutlaması yazılamadı: {e}");
                if !kalici_hata(&e) {
                    // İnternet yoksa dakika sonra yeniden denenir (sabah altıya kadar).
                    continue;
                }
            }
            self.s.db().ayar_yaz(&anahtar, "1");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dogru_kanal() {
        assert_eq!(puan("💬・genel-sohbet", 0), Some(0));
        assert_eq!(puan("yetkili-sohbet", 0), None);
        assert_eq!(puan("Genel Sohbet", 2), None);
        assert_eq!(puan("kurallar", 0), None);
        assert!(kart(2027)["embeds"][0]["title"]
            .as_str()
            .unwrap()
            .contains("2027"));
    }
}
