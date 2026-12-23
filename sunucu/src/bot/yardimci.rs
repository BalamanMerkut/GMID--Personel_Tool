// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yardımcı müzik botu. Discord bir bot hesabını aynı sunucuda tek ses odasına alır; iki oda aynı anda müzik
//! dinlesin diye ikinci bir bot hesabı kullanılır (`gmid-sunucu.env` → `GMID_MUZIK2_TOKEN`, istenirse
//! `GMID_MUZIK3_TOKEN`). Yardımcının işi yalnız çalmaktır: komutlar, paneller, kartlar hep ana bottandır.
//! Şifre yoksa hiçbir şey açılmaz.

use super::{adres, Bot, GECIT};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

/// Sunucular + ses durumları.
const NIYETLER: u64 = 1 | (1 << 7);
/// Kanalı gör, bağlan, konuş.
const IZINLER: u64 = (1 << 10) | (1 << 20) | (1 << 21);

/// Ayar dosyasındaki yardımcı şifreleri (ana botunki yanlışlıkla ikinci kez yazıldıysa sayılmaz).
pub fn sifreler(ana: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for ad in ["GMID_MUZIK2_TOKEN", "GMID_MUZIK3_TOKEN"] {
        let t = std::env::var(ad).unwrap_or_default().trim().to_string();
        if !t.is_empty() && t != ana && !v.contains(&t) {
            v.push(t);
        }
    }
    v
}

/// Yardımcılar `bot.muzikler` içinde 1'den başlar.
pub fn baslat(bot: &Arc<Bot>, sifreler: Vec<String>) {
    for (n, sifre) in sifreler.into_iter().enumerate() {
        let (bot, i) = (bot.clone(), n + 1);
        tokio::spawn(async move {
            let mut bekle = 3u64;
            loop {
                let basla = std::time::Instant::now();
                let (neden, kalici) = baglan(&bot, i, &sifre).await;
                eprintln!("[müzik {}] {neden}", i + 1);
                if kalici {
                    return;
                }
                // Uzun süre bağlı kaldıysa bekleme baştan başlar.
                bekle = if basla.elapsed() > Duration::from_secs(120) {
                    3
                } else {
                    (bekle * 2).min(300)
                };
                tokio::time::sleep(Duration::from_secs(bekle)).await;
            }
        });
    }
}

/// Bağlantı bitene kadar döner: (neden, yeniden denemek anlamsız mı).
async fn baglan(bot: &Arc<Bot>, i: usize, sifre: &str) -> (String, bool) {
    let ws = match tokio_tungstenite::connect_async(adres("GMID_BOT_GECIT", GECIT)).await {
        Ok((ws, _)) => ws,
        Err(e) => return (format!("bağlanılamadı: {e}"), false),
    };
    let (mut tx, mut rx) = ws.split();
    let (gtx, mut grx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let muzik = &bot.muzikler[i];
    *muzik.gecit.lock().unwrap_or_else(|e| e.into_inner()) = Some(gtx);
    let mut sira: Option<u64> = None;
    let mut cevap_geldi = true;
    let mut kalp = tokio::time::interval(Duration::from_secs(41));
    kalp.tick().await;
    loop {
        let gonder = tokio::select! {
            _ = kalp.tick() => {
                if !cevap_geldi {
                    return ("Discord yanıt vermiyor".into(), false);
                }
                cevap_geldi = false;
                json!({ "op": 1, "d": sira }).to_string()
            }
            Some(m) = grx.recv() => m,
            m = rx.next() => {
                let metin = match m {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(c))) => {
                        let kod = c.as_ref().map_or(0, |c| u16::from(c.code));
                        return match kod {
                            4004 => ("bot şifresi (GMID_MUZIK2_TOKEN) yanlış".into(), true),
                            4010..=4014 => (format!("Discord bağlantıyı reddetti ({kod})"), true),
                            _ => (format!("Discord bağlantıyı kapattı ({kod})"), false),
                        };
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return (e.to_string(), false),
                    None => return ("bağlantı koptu".into(), false),
                };
                let Ok(v) = serde_json::from_str::<Value>(metin.as_str()) else { continue };
                match v["op"].as_u64() {
                    Some(10) => {
                        let ms = v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250);
                        let aralik = Duration::from_millis(ms.max(1000));
                        kalp = tokio::time::interval_at(tokio::time::Instant::now() + aralik, aralik);
                        json!({ "op": 2, "d": { "token": sifre, "intents": NIYETLER,
                            "properties": { "os": std::env::consts::OS, "browser": "gmid", "device": "gmid" } } })
                            .to_string()
                    }
                    Some(11) => {
                        cevap_geldi = true;
                        continue;
                    }
                    Some(1) => json!({ "op": 1, "d": sira }).to_string(),
                    Some(7) => return ("Discord yeniden bağlanmamızı istedi".into(), false),
                    Some(9) => return ("oturum geçersiz".into(), false),
                    Some(0) => {
                        sira = v["s"].as_u64().or(sira);
                        olay(bot, i, v["t"].as_str().unwrap_or(""), &v["d"]);
                        continue;
                    }
                    _ => continue,
                }
            }
        };
        if tx.send(Message::Text(gonder.into())).await.is_err() {
            return ("gönderilemedi".into(), false);
        }
    }
}

fn olay(bot: &Arc<Bot>, i: usize, tur: &str, d: &Value) {
    let muzik = &bot.muzikler[i];
    let mut y = muzik.yardimci.lock().unwrap_or_else(|e| e.into_inner());
    match tur {
        "READY" => {
            let kimlik = d["user"]["id"].as_str().unwrap_or("").to_string();
            let ad = d["user"]["username"].as_str().unwrap_or("?");
            let uyg = d["application"]["id"].as_str().unwrap_or("");
            eprintln!(
                "[müzik {}] Yardımcı müzik botu bağlandı: {ad}. Sunucuna eklemek için: \
                 https://discord.com/oauth2/authorize?client_id={uyg}&scope=bot&permissions={IZINLER}",
                i + 1
            );
            bot.durum().yardimcilar.insert(kimlik.clone());
            *y = (kimlik, Default::default());
        }
        "GUILD_CREATE" => {
            if let Some(g) = d["id"].as_str() {
                y.1.insert(g.to_string());
            }
        }
        // `unavailable`: Discord kesintisi, bot hâlâ sunucuda.
        "GUILD_DELETE" if d["unavailable"] != true => {
            if let Some(g) = d["id"].as_str() {
                y.1.remove(g);
            }
        }
        "VOICE_SERVER_UPDATE" => muzik.ses_sunucusu(d),
        "VOICE_STATE_UPDATE" if d["user_id"].as_str() == Some(y.0.as_str()) => {
            if let Some(g) = muzik.kendi_ses_durumu(d) {
                let b = bot.clone();
                tokio::spawn(async move { b.muzikler[i].atildi(&g).await });
            }
        }
        _ => {}
    }
}
