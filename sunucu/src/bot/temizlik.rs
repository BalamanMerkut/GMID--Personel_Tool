// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Gece temizliği: adında "bot-komut", "komutlar", "bot-command" geçen yazı kanalları her gece 03:00'te
//! (Türkiye saati) boşaltılır; kanal kalır, **sabitlenmiş mesajlar kalır** (kurallar notu gibi).
//!
//! 14 günden yeni mesajlar 100'erli toplu silinir; daha eskiler tek tek (Discord sınırı), gecede en çok 300.
//! `/sil [adet]` (Mesajları Yönet izni): bulunduğu kanalda son mesajları hemen siler.

use super::{Bot, BOT};
use serde_json::{json, Value};
use std::time::Duration;

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let ad = ad.to_lowercase();
    tur == 0
        && [
            "bot-komut",
            "bot komut",
            "botkomut",
            "komutlar",
            "bot-command",
            "bot-cmd",
        ]
        .iter()
        .any(|x| ad.contains(x))
}

/// Şimdiden (unix saniye) bir sonraki 03:00'e (UTC+3) kaç saniye var.
pub fn gece_ucune(simdi: u64) -> u64 {
    const GUN: u64 = 86_400;
    let yerel = simdi + 3 * 3600;
    let mut hedef = yerel / GUN * GUN + 3 * 3600;
    if hedef <= yerel {
        hedef += GUN;
    }
    hedef - yerel
}

/// Discord kimliğinden oluşturulma zamanı (ms).
pub fn kimlik_zamani(id: &str) -> u64 {
    (id.parse::<u64>().unwrap_or(0) >> 22) + 1_420_070_400_000
}

/// Silinecek mesajlar: (toplu silinebilecek yeniler, tek tek silinecek eskiler). Sabitlenenler atlanır.
pub fn ayir(mesajlar: &[Value], simdi_ms: u64) -> (Vec<String>, Vec<String>) {
    // 14 gün sınırına 1 saat pay.
    let sinir = simdi_ms.saturating_sub(14 * 86_400_000 - 3_600_000);
    let mut yeni = Vec::new();
    let mut eski = Vec::new();
    for m in mesajlar {
        if m["pinned"].as_bool() == Some(true) {
            continue;
        }
        let Some(id) = m["id"].as_str() else { continue };
        if kimlik_zamani(id) >= sinir {
            yeni.push(id.to_string());
        } else {
            eski.push(id.to_string());
        }
    }
    (yeni, eski)
}

impl Bot {
    fn temizlik_kanallari(&self) -> Vec<String> {
        self.durum()
            .kanallar
            .iter()
            .filter(|(_, k)| kanal_mi(&k.ad, k.tur))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Kanaldaki (sabitlenmemiş) mesajları siler; en çok `adet` mesaj, eskilerden en çok `eski_sinir`.
    /// Silinen sayısı ya da hata.
    pub(super) fn kanal_temizle(
        &self,
        kanal: &str,
        adet: usize,
        eski_sinir: usize,
    ) -> Result<usize, String> {
        // Bu arada silinen mesajlar tek tek kayda yazılmasın.
        self.durum()
            .temizlenen
            .insert(kanal.to_string(), crate::db::simdi() + 30 * 60 * 1000);
        let mut once: Option<String> = None;
        let mut yeniler = Vec::new();
        let mut eskiler = Vec::new();
        while yeniler.len() + eskiler.len() < adet {
            let mut yol = format!("/channels/{kanal}/messages?limit=100");
            if let Some(o) = &once {
                yol += &format!("&before={o}");
            }
            let v = self.rest.iste("GET", &yol, None)?;
            let liste = v.as_array().cloned().unwrap_or_default();
            if liste.is_empty() {
                break;
            }
            once = liste
                .last()
                .and_then(|m| m["id"].as_str())
                .map(String::from);
            let (y, e) = ayir(&liste, crate::db::simdi() as u64);
            yeniler.extend(y);
            eskiler.extend(e);
            // `eski_sinir` 0 ise eskilere varınca durulur (yalnız hızlı toplu silme).
            if liste.len() < 100
                || (eski_sinir == 0 && !eskiler.is_empty())
                || (eski_sinir > 0 && eskiler.len() >= eski_sinir)
            {
                break;
            }
        }
        yeniler.truncate(adet);
        eskiler.truncate(adet.saturating_sub(yeniler.len()).min(eski_sinir));
        let mut silinen = 0;
        for parca in yeniler.chunks(100) {
            let r = if parca.len() == 1 {
                self.rest.iste(
                    "DELETE",
                    &format!("/channels/{kanal}/messages/{}", parca[0]),
                    None,
                )
            } else {
                self.rest.iste(
                    "POST",
                    &format!("/channels/{kanal}/messages/bulk-delete"),
                    Some(&json!({ "messages": parca })),
                )
            };
            match r {
                Ok(_) => silinen += parca.len(),
                Err(e) if silinen == 0 => return Err(e),
                Err(_) => break,
            }
        }
        for id in eskiler {
            if self
                .rest
                .iste("DELETE", &format!("/channels/{kanal}/messages/{id}"), None)
                .is_ok()
            {
                silinen += 1;
            }
        }
        Ok(silinen)
    }

    /// Gece 03:00 turu.
    pub(super) fn gece_temizligi(&self) {
        for kanal in self.temizlik_kanallari() {
            match self.kanal_temizle(&kanal, 10_000, 300) {
                Ok(n) => eprintln!("[bot] Gece temizliği: {kanal} kanalında {n} mesaj silindi"),
                Err(e) => eprintln!(
                    "[bot] Gece temizliği yapılamadı ({kanal}): {e} (botun Mesajları Yönet izni var mı?)"
                ),
            }
        }
    }

    /// `/sil`: önce "düşünüyor"; son 14 günün mesajları topluca hemen silinir ve yanıt verilir, daha eskiler
    /// (Discord tek tek ve yavaş sildirir) arkada silinmeye devam eder.
    pub(super) fn temizle_komutu(&self, id: &str, token: &str, kanal: String, adet: usize) {
        let bekle = json!({ "type": 5, "data": { "flags": 64 } });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
            return;
        }
        let uyg = self.durum().uygulama.clone();
        let token = token.to_string();
        std::thread::spawn(move || {
            let Some(b) = BOT.get() else { return };
            let ilk = b.kanal_temizle(&kanal, adet, 0);
            let kalan = match &ilk {
                Ok(n) => adet.saturating_sub(*n),
                Err(_) => 0,
            };
            let metin = match ilk {
                Ok(0) if kalan > 0 => "🧹 Eski mesajlar siliniyor; Discord bunları tek tek sildirdiği için biraz sürer.".to_string(),
                Ok(0) => "Silinecek mesaj yok.".to_string(),
                Ok(n) => format!("🧹 {n} mesaj silindi, efendim. Eskiler varsa arkada siliniyor."),
                Err(e) => format!("Silinemedi: {e}. Botun bu kanalda Mesajları Yönet izni var mı?"),
            };
            let govde = json!({ "content": format!("{metin}\n-# Sabitlenmiş mesajlar kalır. Bu yanıt gibi \"yalnız sen görebilirsin\" yazanlar kanalda değildir; \"Bu mesajı sil\" ile kapanır."), "allowed_mentions": { "parse": [] } });
            let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
            if let Err(e) = b.rest.iste("PATCH", &yol, Some(&govde)) {
                eprintln!("[bot] Yanıt verilemedi: {e}");
            }
            if kalan > 0 {
                if let Err(e) = b.kanal_temizle(&kanal, kalan, 100) {
                    eprintln!("[bot] Eski mesajlar silinemedi: {e}");
                }
            }
        });
    }
}

impl Bot {
    /// `/sil hepsi:True`: kanalın aynısını (ad, konu, kategori, sıra, izinler) açıp eskisini siler.
    /// Discord eski mesajları tek tek ve yavaş sildirdiği için kalabalık kanalda en hızlı yol budur.
    pub(super) fn kanali_yenile_komutu(&self, id: &str, token: &str, kanal: String) {
        let yanit = json!({ "type": 4, "data": { "flags": 64,
            "content": "🧹 Kanal baştan açılıyor, efendim; birkaç saniye içinde yenisi gelecek." } });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&yanit)).is_err() {
            return;
        }
        std::thread::spawn(move || {
            let Some(b) = BOT.get() else { return };
            if let Err(e) = b.kanali_yenile(&kanal) {
                eprintln!("[bot] Kanal yenilenemedi: {e}");
            }
        });
    }

    fn kanali_yenile(&self, kanal: &str) -> Result<String, String> {
        let k = self.rest.iste("GET", &format!("/channels/{kanal}"), None)?;
        let sunucu = k["guild_id"].as_str().ok_or("sunucu kanalı değil")?;
        let mut govde = json!({
            "name": k["name"], "type": k["type"], "topic": k["topic"], "nsfw": k["nsfw"],
            "rate_limit_per_user": k["rate_limit_per_user"], "position": k["position"],
            "permission_overwrites": k["permission_overwrites"],
        });
        if let Some(u) = k["parent_id"].as_str() {
            govde["parent_id"] = json!(u);
        }
        let yeni = self
            .rest
            .iste("POST", &format!("/guilds/{sunucu}/channels"), Some(&govde))?;
        let yeni_id = yeni["id"]
            .as_str()
            .ok_or("yeni kanal açılamadı")?
            .to_string();
        self.rest
            .iste("DELETE", &format!("/channels/{kanal}"), None)?;
        let not =
            json!({ "content": "🧹 Kanal temizlendi, efendim. Malikânenin bu odası tertemiz." });
        let _ = self
            .rest
            .iste("POST", &format!("/channels/{yeni_id}/messages"), Some(&not));
        Ok(yeni_id)
    }
}

/// Gece 03:00 zamanlayıcısı.
pub(super) fn zamanla(bot: std::sync::Arc<Bot>) {
    tokio::spawn(async move {
        loop {
            let simdi = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            tokio::time::sleep(Duration::from_secs(gece_ucune(simdi).max(60))).await;
            let b = bot.clone();
            let _ = tokio::task::spawn_blocking(move || b.gece_temizligi()).await;
        }
    });
}

pub fn komut() -> Value {
    json!({
        "name": "sil",
        "type": 1,
        "description": "Bu kanaldaki son mesajları sil (sabitlenmişler kalır)",
        "contexts": [0],
        "default_member_permissions": "8192",
        "options": [
            { "type": 4, "name": "adet", "description": "Kaç mesaj? (varsayılan 100)", "required": false,
              "min_value": 1, "max_value": 1000 },
            { "type": 5, "name": "hepsi", "required": false,
              "description": "Anında hepsini sil: kanal silinip aynısı açılır (sabitlenmişler de gider)" } ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gece_ucu_hesaplanir() {
        // 2026-12-21 00:00 UTC = 03:00 TR → bir sonraki 03:00 tam 24 saat sonra.
        let gece = 1_797_811_200;
        assert_eq!(gece_ucune(gece), 86_400);
        // 23:59:00 UTC (02:59 TR) → 60 sn.
        assert_eq!(gece_ucune(gece - 60), 60);
        // 12:00 UTC (15:00 TR) → 12 saat.
        assert_eq!(gece_ucune(gece + 12 * 3600), 12 * 3600);
    }

    #[test]
    fn mesajlar_ayrilir() {
        let simdi = 1_797_811_200_000u64;
        let kimlik = |ms: u64| ((ms - 1_420_070_400_000) << 22).to_string();
        let m = vec![
            json!({ "id": kimlik(simdi - 1000) }),
            json!({ "id": kimlik(simdi - 2000), "pinned": true }),
            json!({ "id": kimlik(simdi - 20 * 86_400_000) }),
        ];
        let (y, e) = ayir(&m, simdi);
        assert_eq!(y, vec![kimlik(simdi - 1000)]);
        assert_eq!(e, vec![kimlik(simdi - 20 * 86_400_000)]);
        assert!(kanal_mi("🤖bot-komutları", 0));
        assert!(!kanal_mi("bot-komutları", 2));
        assert!(!kanal_mi("genel", 0));
    }
}
