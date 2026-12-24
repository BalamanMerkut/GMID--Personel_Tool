// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Müzik botu için GMID Tool'un kullandığı adresler (Discord ile giriş yapmış kişi):
//! `POST /api/muzik?ad=…` (gövde: şarkı dosyası), `GET /api/muzik`, `POST /api/muzik/gec`,
//! `POST /api/muzik/durdur`.

use super::muzik::{self, Hata, Parca};
use super::{Bot, BOT};
use crate::api::{hata, kim, Sonuc};
use crate::Sunucu;
use axum::body::to_bytes;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

type Hatali = (StatusCode, Json<Value>);

/// Yükleme sınırı (gövde okunurken ayrıca denetlenir).
pub const SINIR: usize = muzik::DOSYA_SINIRI + 1024;

#[derive(Deserialize)]
pub struct CalSorgu {
    ad: Option<String>,
}

fn bot() -> Result<Arc<Bot>, Hatali> {
    BOT.get().cloned().ok_or_else(|| {
        hata(
            StatusCode::SERVICE_UNAVAILABLE,
            "Müzik botu bu sunucuda açık değil",
        )
    })
}

fn sesli_degil() -> Hatali {
    hata(
        StatusCode::BAD_REQUEST,
        "Önce Discord'da bir sesli kanala gir",
    )
}

pub fn gecici_klasor(s: &Sunucu) -> std::path::PathBuf {
    s.ayar
        .veritabani
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("muzik-gecici")
}

pub async fn cal(State(s): State<Arc<Sunucu>>, Query(q): Query<CalSorgu>, istek: Request) -> Sonuc {
    // Önce giriş ve ses kanalı: olmayanın 60 MB'lık gövdesi okunmadan geri çevrilir.
    let ben = kim(&s, istek.headers())?;
    let bot = bot()?;
    let (g, kanal) = bot.ses_kanali(&ben.id).ok_or_else(sesli_degil)?;
    let govde = to_bytes(istek.into_body(), muzik::DOSYA_SINIRI)
        .await
        .map_err(|_| {
            hata(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Şarkı çok büyük (en çok 60 MB)",
            )
        })?;
    let tur = muzik::ses_turu(&govde).ok_or_else(|| {
        hata(
            StatusCode::BAD_REQUEST,
            "Ses dosyası tanınmadı (mp3, m4a, ogg, flac ya da wav olmalı)",
        )
    })?;
    let klasor = gecici_klasor(&s);
    let _ = std::fs::create_dir_all(&klasor);
    let mut r = [0u8; 12];
    let _ = getrandom::fill(&mut r);
    let ad: String = r.iter().map(|b| format!("{b:02x}")).collect();
    let dosya = klasor.join(format!("{ad}.{tur}"));
    std::fs::write(&dosya, &govde).map_err(|e| {
        hata(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Şarkı kaydedilemedi: {e}"),
        )
    })?;
    let ad: String =
        q.ad.as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .unwrap_or("Şarkı")
            .chars()
            .take(100)
            .collect();
    let parca = Parca {
        ad: ad.clone(),
        isteyen: ben.id.clone(),
        dosya,
        sure: None,
        resim: None,
        baglanti: None,
    };
    match bot.sarki_ekle(&g, &kanal, parca).await {
        Ok((i, sira)) => {
            eprintln!("[bot] Müzik: {ad} · {}", ben.ad);
            // Düğmeli çalar paneli ses kanalının kendi sohbetine.
            bot.muzikler[i].panel_kanali(&g, &kanal);
            Ok(Json(
                json!({ "sira": sira, "kanal": bot.kanal_adi(&kanal) }),
            ))
        }
        Err(Hata::Mesgul(k)) => Err(hata(
            StatusCode::CONFLICT,
            format!(
                "Müzik botu şu an \"{}\" odasında çalıyor; orası bitince ya da boşalınca senin odana gelir",
                bot.kanal_adi(&k)
            ),
        )),
        Err(Hata::Baglanti(e)) => Err(hata(StatusCode::BAD_GATEWAY, e)),
        Err(Hata::Dolu) => Err(hata(
            StatusCode::CONFLICT,
            "Müzik sırası dolu; birkaç şarkı bitince yeniden gönder",
        )),
    }
}

/// Kişinin bulunduğu Discord sunucusundaki çalma durumu.
pub async fn durum(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    let bot = bot()?;
    let Some((g, benim_kanal)) = bot.ses_kanali(&ben.id) else {
        return Ok(Json(json!({ "kanal": null, "liste": [], "odada": false })));
    };
    // Kişinin odasında çalan müzisyen, yoksa botun kendisi.
    let i = bot.kanaldaki_muzisyen(&g, &benim_kanal).await.unwrap_or(0);
    let kanal = bot.muzikler[i].kanal(&g).await;
    let liste: Vec<Value> = bot.muzikler[i]
        .liste(&g)
        .await
        .into_iter()
        .map(|(ad, kim)| {
            let isteyen = s.db().kullanici(&kim).map(|k| k.ad).unwrap_or_default();
            json!({ "ad": ad, "isteyen": isteyen })
        })
        .collect();
    Ok(Json(json!({
        "kanal": kanal.as_deref().map(|k| bot.kanal_adi(k)),
        "liste": liste,
        "odada": kanal.as_deref() == Some(benim_kanal.as_str()),
    })))
}

/// Geç ve durdur yalnız botla aynı odadakiler içindir.
async fn odadaki(s: &Sunucu, h: &HeaderMap) -> Result<(Arc<Bot>, usize, String), Hatali> {
    let ben = kim(s, h)?;
    let bot = bot()?;
    let (g, kanal) = bot.ses_kanali(&ben.id).ok_or_else(sesli_degil)?;
    match bot.kanaldaki_muzisyen(&g, &kanal).await {
        Some(i) => Ok((bot, i, g)),
        None => Err(hata(
            StatusCode::FORBIDDEN,
            "Müziği yalnız botla aynı odadakiler yönetebilir",
        )),
    }
}

pub async fn gec(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let (bot, i, g) = odadaki(&s, &h).await?;
    bot.muzikler[i].gec(&g).await;
    Ok(Json(json!({ "tamam": true })))
}

pub async fn durdur(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let (bot, i, g) = odadaki(&s, &h).await?;
    bot.muzikler[i].durdur(&g).await;
    Ok(Json(json!({ "tamam": true })))
}
