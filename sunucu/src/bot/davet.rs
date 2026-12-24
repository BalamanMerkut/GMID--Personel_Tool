// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/davet`: GMID Tool'u olanların bu sunucuya bağlanacağı kart. Kart bir kez atılır; "Bağlan"a basan kişiye
//! yalnız onun gördüğü, o anki adresi ve tek kullanımlık giriş kodunu taşıyan bağlantı verilir (yöneticiye hesap taşımayan bağlantı). Adres değişse
//! de kart geçerli kalır.

use super::{lfg, Bot};
use crate::discord;
use serde_json::{json, Value};

const DUGME: &str = "davet:al";

pub fn komut() -> Value {
    json!({
        "name": "davet",
        "type": 1,
        "description": "GMID Tool ile bu sunucuya bağlanma kartını bu kanala atar",
        "default_member_permissions": "32",
        "contexts": [0],
    })
}

pub fn dugme_mi(d: &Value) -> bool {
    d["data"]["custom_id"] == DUGME
}

fn kart() -> Value {
    json!({
        "embeds": [{
            "color": super::oda::RENK,
            "title": "🏰 Malikâneye bağlan",
            "description": "GMID Tool'daki sohbet, akış, dinleme odaları ve Altın Salonu bu sunucudan yürüyor.\n\n**1.** GMID Tool kurulu değilse ya da eskiyse **İndir**'e basıp kurun.\n**2.** **Bağlan**'a basın; size özel bağlantı gelir.\n**3.** Açılan sayfada **GMID Tool'u aç** deyin. Bu kadar.\n\nBağlantı koparsa yine buradan **Bağlan**'a basmanız yeterli, efendim.",
            "footer": { "text": "Port açmak ya da başka program kurmak gerekmez" },
        }],
        "allowed_mentions": { "parse": [] },
        "components": [{ "type": 1, "components": [
            { "type": 2, "style": 3, "label": "Bağlan", "emoji": { "name": "🔑" }, "custom_id": DUGME },
            { "type": 2, "style": 5, "label": "İndir", "url": crate::sayfa::KURULUM },
        ] }],
    })
}

/// Hesap taşımayan bağlantı: açan kendi Discord hesabıyla girer, başkasına da verilebilir.
fn acik_baglanti(adres: &str) -> String {
    format!("{adres}/baglan#d=1")
}

/// Kişiye özel bağlantı. Kod `#`ten sonra durur: tarayıcı onu sunucuya ya da başka siteye göndermez.
fn baglanti(adres: &str, kod: &str) -> String {
    format!("{adres}/baglan#k={kod}")
}

impl Bot {
    pub(super) fn davet(&self, d: &Value) {
        let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return;
        };
        let govde = if dugme_mi(d) {
            self.davet_baglantisi(&d["member"]["user"])
        } else {
            json!({ "type": 4, "data": kart() })
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
            eprintln!("[bot] Davet gönderilemedi: {e}");
        }
    }

    fn hesapsiz(&self, u: &Value) -> bool {
        self.s.ayar.discord.is_some() && u["id"].as_str().is_some_and(|id| self.s.yonetici_mi(id))
    }

    /// Kişiye özel, tek kullanımlık bağlantı; verilemiyorsa nedenini söyleyen yanıt.
    pub(super) fn davet_adresi(&self, u: &Value) -> Result<String, Value> {
        let Some(adres) = self.s.tunel.adres() else {
            return Err(lfg::gizli(if self.s.tunel.istenen() {
                "Sunucu şu an dışarı açılıyor, efendim. Yarım dakika sonra yeniden basın."
            } else {
                "Sunucu şu an dışarıya kapalı, efendim. Sunucu sahibi GMID Tool → Ayarlar → Hesap ve paylaşım'dan açabilir."
            }));
        };
        // Yöneticinin bağlantısı başkasına verilirse o kişi yönetici olarak girerdi: hesabını taşıyan kod hiç
        // üretilmez. (Discord girişi ayarlı değilse başka yol yok, kod verilir.)
        if self.hesapsiz(u) {
            return Ok(acik_baglanti(&adres));
        }
        discord::kullanici_oku(u)
            .ok_or_else(|| "kişi okunamadı".to_string())
            .and_then(|k| self.s.tunel.davet_yaz(k, crate::db::simdi()))
            .map(|kod| baglanti(&adres, &kod))
            .map_err(|e| {
                eprintln!("[bot] Davet kodu üretilemedi: {e}");
                lfg::gizli("Davet hazırlanamadı, efendim; yeniden deneyin.")
            })
    }

    fn davet_baglantisi(&self, u: &Value) -> Value {
        let url = match self.davet_adresi(u) {
            Ok(u) => u,
            Err(e) => return e,
        };
        let bas = if self.hesapsiz(u) {
            "Bağlantınız hazır, efendim. Yönetici olduğunuz için hesabınızı taşımaz; arkadaşınıza da verebilirsiniz, açan kendi Discord hesabıyla girer."
        } else {
            "Bağlantınız hazır, efendim. **Sizin hesabınızla** giriş yapar, 15 dakika ve bir kez geçerli. Başkasına vermeyin: o kişi siz olarak girer. Arkadaşınız karttaki **Bağlan**'a kendisi bassın."
        };
        let mut v = lfg::gizli(&format!(
            "{bas}\n\nSayfa GMID Tool'u açmazsa şunu kopyalayıp GMID Tool → Ayarlar → Hesap ve paylaşım → **Davetle bağlan** kutusuna yapıştırın:\n```\n{url}\n```"
        ));
        v["data"]["components"] = json!([{ "type": 1, "components": [
            { "type": 2, "style": 5, "label": "GMID Tool'da aç", "url": url },
        ] }]);
        v
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kart_ve_baglanti() {
        let k = kart();
        assert_eq!(k["components"][0]["components"][0]["custom_id"], DUGME);
        assert!(dugme_mi(&json!({ "data": { "custom_id": "davet:al" } })));
        assert_eq!(
            baglanti("https://a.trycloudflare.com", "ab12"),
            "https://a.trycloudflare.com/baglan#k=ab12"
        );
        // Yöneticinin bağlantısında hesap kodu yok.
        assert_eq!(
            acik_baglanti("https://a.trycloudflare.com"),
            "https://a.trycloudflare.com/baglan#d=1"
        );
    }
}
