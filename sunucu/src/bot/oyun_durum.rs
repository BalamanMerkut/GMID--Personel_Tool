// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Canlı sunucu durumu: `#sunucu-durumu` kanalında tek bir kart durur; topluluğun oyun sunucuları açık mı, kaç kişi
//! var, hangi harita, nasıl girilir ve GMID Tool sunucusu dışarıya açık mı. İki dakikada bir aynı mesaj güncellenir
//! (kanal dolmaz, bildirim gitmez). Haller `oyun_sunucu`dan: GMID Tool'un Sunucular ekranıyla aynı.

use super::Bot;
use crate::oyun_sunucu::{haller, Hal};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ARALIK: Duration = Duration::from_secs(120);

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let a: String = ad
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    tur == 0
        && ["sunucudurum", "serverdurum", "serverstatus"]
            .iter()
            .any(|x| a.contains(x))
}

// ---------------------------------------------------------------- kart

/// GMID Tool sunucusunun satırı: (dışarıya açık mı, çevrim içi kişi).
fn kart(oyunlar: &[Hal], gmid: (bool, usize), simdi_sn: i64) -> Value {
    let acik = oyunlar.iter().filter(|(_, h)| h.is_ok()).count();
    let mut alanlar: Vec<Value> = oyunlar
        .iter()
        .map(|(o, h)| {
            let durum = match h {
                Ok(h) => {
                    let mut s = format!("**{}/{}** oyuncu", h.players, h.max_players);
                    if !h.map.is_empty() {
                        s += &format!(" · {}", h.map);
                    }
                    s
                }
                Err(_) => "Şu an kapalı".to_string(),
            };
            json!({
                "name": format!("{} {}", if h.is_ok() { "🟢" } else { "🔴" }, o.ad),
                "value": format!("{durum}\n`{}:{}`", o.host, o.port),
                "inline": false,
            })
        })
        .collect();
    alanlar.push(json!({
        "name": "🏰 GMID Tool",
        "value": if gmid.0 {
            format!("Açık · **{}** kişi çevrim içi\nGMID Tool'u açınca kendiliğinden bağlanır", gmid.1)
        } else {
            format!("Şu an yalnız ev içinde · **{}** kişi çevrim içi", gmid.1)
        },
        "inline": false,
    }));
    json!({
        "embeds": [{
            "color": if acik > 0 { 0xE3C270 } else { 0x6B7280 },
            "title": "🎮 Sunucularımız",
            "description": format!("{} sunucudan **{acik}** tanesi açık efendim. Adresi kopyalayıp oyunda bağlanabilir ya da GMID Tool → Sunucular'dan tek tıkla girebilirsiniz.\n-# Son bakış: <t:{simdi_sn}:R>", oyunlar.len()),
            "fields": alanlar,
        }],
        "allowed_mentions": { "parse": [] },
    })
}

impl Bot {
    /// Durum kanalı olan her sunucuda kartı günceller (yoksa bir kez atar).
    pub(super) fn oyun_durumu(&self) {
        // Zamanlayıcı ile düzenleme aynı anda çağırırsa iki kart atılmasın.
        static KILIT: Mutex<()> = Mutex::new(());
        let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
        let kanallar: Vec<(String, String)> = {
            let d = self.durum();
            let mut v: Vec<(String, String)> = d
                .kanallar
                .iter()
                .filter(|(_, k)| kanal_mi(&k.ad, k.tur))
                .map(|(id, k)| (k.sunucu.clone(), id.clone()))
                .collect();
            v.sort();
            v.dedup_by(|a, b| a.0 == b.0);
            v
        };
        if kanallar.is_empty() {
            return;
        }
        let gmid = (self.s.tunel.adres().is_some(), self.s.durum.liste().len());
        let govde = kart(&haller(), gmid, crate::db::simdi() / 1000);
        for (_, kanal) in kanallar {
            self.kalici_kart(&kanal, "durum-karti", &govde);
        }
    }

    /// Kanalda tek duran kart: bilinen mesaj güncellenir, silinmişse yenisi atılır.
    pub(super) fn kalici_kart(&self, kanal: &str, ad: &str, govde: &Value) {
        let anahtar = format!("{ad}:{kanal}");
        let eski = self.s.db().ayar_oku(&anahtar);
        if let Some(m) = eski {
            match self.rest.iste(
                "PATCH",
                &format!("/channels/{kanal}/messages/{m}"),
                Some(govde),
            ) {
                Err(e) if e.starts_with("HTTP 404") => {}
                // Geçici hata: bir sonraki turda yeniden denenir, ikinci kart atılmaz.
                _ => return,
            }
        }
        match self
            .rest
            .iste("POST", &format!("/channels/{kanal}/messages"), Some(govde))
        {
            Ok(v) => {
                if let Some(m) = v["id"].as_str() {
                    self.s.db().ayar_yaz(&anahtar, m);
                }
            }
            Err(e) => eprintln!("[bot] Sunucu durumu yazılamadı: {e}"),
        }
    }
}

pub(super) fn zamanla(bot: Arc<Bot>) {
    tokio::spawn(async move {
        // Kanallar öğrenilsin.
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let b = bot.clone();
            let _ = tokio::task::spawn_blocking(move || b.oyun_durumu()).await;
            tokio::time::sleep(ARALIK).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oyun_sunucu::query::Info;

    #[test]
    fn kart_acik_ve_kapali() {
        let l = crate::oyun_sunucu::ornek();
        let h = Info {
            players: 3,
            max_players: 24,
            map: "fy_iceworld16".into(),
            ..Default::default()
        };
        let v = kart(
            &[(l[0].clone(), Ok(h)), (l[1].clone(), Err(String::new()))],
            (false, 1),
            1,
        );
        let f = &v["embeds"][0]["fields"];
        assert_eq!(f[0]["name"], "🟢 Counter-Strike 1.6");
        assert!(f[0]["value"].as_str().unwrap().contains("**3/24** oyuncu"));
        assert!(f[1]["value"].as_str().unwrap().contains("kapalı"));
        assert!(kanal_mi("📡│sunucu-durumu", 0) && !kanal_mi("sunucu-durumu", 2));
    }
}
