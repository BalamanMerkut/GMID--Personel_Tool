// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Canlı bağlantı (WebSocket): GMID açıkken bağlı kalır. İlk mesaj giriş anahtarıdır; sonra kişi
//! "şu oyunu oynuyorum" der, sunucu da herkesin durumunu anlık iletir.
//!
//! İstemci → sunucu: `{"tip":"merhaba","anahtar":"…"}`, `{"tip":"durum","oyun":"CS2"|null}`
//! Sunucu → istemci: `liste`, `geldi`, `gitti`, `durum`, `akis` (akış değişti), `mesaj` (özel mesaj),
//! `bildirim` (olayıma beğeni/yorum), `masaya` (Discord'da "Masaya otur"a bastı), `hata`

use crate::durum::oyun_adi;
use crate::Sunucu;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

/// Bağlantısı kopan kişinin dinleme odasındaki yeri bu kadar bekler (GMID Tool birkaç saniyede yeniden bağlanır).
const KOPMA_PAYI: Duration = Duration::from_secs(45);

pub async fn baglan(ws: WebSocketUpgrade, State(s): State<Arc<Sunucu>>) -> Response {
    ws.max_message_size(16 * 1024)
        .on_upgrade(move |sock| oturum(sock, s))
}

async fn gonder(sock: &mut WebSocket, metin: String) -> bool {
    sock.send(Message::Text(metin.into())).await.is_ok()
}

async fn oturum(mut sock: WebSocket, s: Arc<Sunucu>) {
    // Giriş: 10 sn içinde anahtar gelmezse kapatılır.
    let anahtar = match tokio::time::timeout(Duration::from_secs(10), sock.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(&t)
            .ok()
            .filter(|v| v["tip"] == "merhaba")
            .and_then(|v| v["anahtar"].as_str().map(str::to_string)),
        _ => None,
    };
    // Giriş mesajı hiç gelmediyse (yavaş ya da kopan internet) yalnız bağlantı kapanır: uygulama yeniden dener.
    // "Giriş geçersiz" yalnız gerçekten geçersiz anahtarda söylenir; uygulama buna çıkış yaparak karşılık verir.
    let Some(anahtar) = anahtar else { return };
    let Some(kisi) = s.oturum(&anahtar) else {
        gonder(
            &mut sock,
            json!({"tip": "hata", "mesaj": "Giriş geçersiz"}).to_string(),
        )
        .await;
        return;
    };

    // Önce "geldi" (başkalarına), sonra abone olunur: kişi kendi gelişini ayrıca almaz; arada olan her
    // değişiklik zaten hemen ardından gönderilen tam listede vardır.
    s.durum.geldi(&kisi);
    let mut rx = s.durum.abone();
    let (ozel_tx, mut ozel) = tokio::sync::mpsc::unbounded_channel::<String>();
    s.durum.kaydol(&kisi.id, ozel_tx.clone());
    let mut nabiz = tokio::time::interval(Duration::from_secs(30));
    nabiz.tick().await;
    let mut son_ses = std::time::Instant::now();
    let nabiz_mesaji = json!({ "tip": "nabiz" }).to_string();
    if let Some(v) = crate::bot::masa_karti::bekleyen(&kisi.id, crate::db::simdi()) {
        s.durum.kisiye(&kisi.id, &v);
    }
    // İlk nabız hemen: uygulama bu sunucunun nabız yolladığını baştan bilsin.
    if gonder(&mut sock, s.durum.liste_mesaji()).await
        && gonder(&mut sock, nabiz_mesaji.clone()).await
    {
        loop {
            tokio::select! {
                gelen = sock.recv() => {
                    son_ses = std::time::Instant::now();
                    match gelen {
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&t) {
                            if v["tip"] == "yayin-sinyal" {
                                crate::oda::sinyal(&s, &kisi.id, &v);
                            } else if v["tip"] == "durum" {
                                let oyun = oyun_adi(v["oyun"].as_str());
                                if s.durum.oyun(&kisi.id, oyun.clone()) {
                                    // Oyuna girdi: akışa "X oynuyor" (aynı oyun 12 saatte bir).
                                    if let Some(o) = oyun {
                                        if s.db().oyun_basladi(&kisi.id, &o).unwrap_or(false) {
                                            s.durum.yay(json!({ "tip": "akis" }));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                    }
                },
                giden = rx.recv() => match giden {
                    Ok(m) => if !gonder(&mut sock, m).await { break },
                    // Çok geride kaldıysa baştan tam liste.
                    Err(RecvError::Lagged(_)) => if !gonder(&mut sock, s.durum.liste_mesaji()).await { break },
                    Err(RecvError::Closed) => break,
                },
                Some(m) = ozel.recv() => if m == crate::durum::KES || !gonder(&mut sock, m).await { break },
                // Arada modem/proxy bağlantıyı sessizce kesmesin.
                // Uygulama ping'e kendiliğinden yanıt verir: 100 sn hiç ses yoksa karşı bilgisayar uyumuş ya da
                // interneti gitmiştir, "çevrimiçi" kalmasın. `nabiz` mesajı uygulamanın aynı şeyi anlaması içindir.
                _ = nabiz.tick() => {
                    if son_ses.elapsed() > Duration::from_secs(100)
                        || sock.send(Message::Ping(Vec::new().into())).await.is_err()
                        || !gonder(&mut sock, nabiz_mesaji.clone()).await
                    {
                        break;
                    }
                }
            }
        }
    }
    s.durum.birak(&kisi.id, &ozel_tx);
    s.durum.ayrildi(&kisi.id);
    // Son bağlantısı da kapandıysa dinleme odasından çıkar; internet bir anlığına kesildiyse oda dağılmasın.
    if s.durum.kisi(&kisi.id).is_none() {
        let gelis = s.durum.gelis(&kisi.id);
        tokio::spawn(async move {
            tokio::time::sleep(KOPMA_PAYI).await;
            if s.durum.gelis(&kisi.id) == gelis {
                crate::dinle::kisi_gitti(&s, &kisi.id);
                crate::oda::kisi_gitti(&s, &kisi.id);
            }
        });
    }
}
