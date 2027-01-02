// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! HTTP uçları: giriş, ben kimim, çıkış, çevrim içi listesi.

use crate::db::Kullanici;
use crate::{discord, Sunucu};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub type Sonuc = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub fn hata(kod: StatusCode, mesaj: impl Into<String>) -> (StatusCode, Json<Value>) {
    (kod, Json(json!({ "hata": mesaj.into() })))
}

fn anahtar(h: &HeaderMap) -> Option<&str> {
    h.get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

pub fn kim(s: &Sunucu, h: &HeaderMap) -> Result<Kullanici, (StatusCode, Json<Value>)> {
    anahtar(h)
        .and_then(|a| s.oturum(a))
        .ok_or_else(|| hata(StatusCode::UNAUTHORIZED, "Giriş gerekli"))
}

pub async fn saglik(State(s): State<Arc<Sunucu>>) -> Json<Value> {
    Json(json!({
        "durum": "ok",
        "surum": env!("CARGO_PKG_VERSION"),
        "giris": s.ayar.discord.is_some(),
        // Masaüstü uygulama Discord giriş sayfasını bununla açar (gizli değildir; gizli anahtar burada kalır).
        "discord": s.ayar.discord.as_ref().map(|d| d.client_id.clone()),
        "cevrimici": s.durum.liste().len(),
        // Kendiliğinden güncelleme müziği kesmesin (kurulum/guncelle.sh bakar).
        "muzik": crate::bot::muzik_caliyor(),
    }))
}

#[derive(Deserialize)]
pub struct GirisIstek {
    kod: String,
    donus: String,
}

pub async fn giris(State(s): State<Arc<Sunucu>>, Json(i): Json<GirisIstek>) -> Sonuc {
    let Some(d) = s.ayar.discord.clone() else {
        return Err(hata(
            StatusCode::SERVICE_UNAVAILABLE,
            "Discord ile giriş henüz ayarlanmadı",
        ));
    };
    // Dışarı açıkken adresi ele geçiren herkes giremesin: ayarda sunucu kimliği yoksa botun bulunduğu
    // Discord sunucularının üyeliği aranır.
    let ayarli = d.sunucu_id.is_some();
    let izinli: Vec<String> = match &d.sunucu_id {
        Some(g) => vec![g.clone()],
        None if s.tunel.istenen() => crate::bot::sunuculari(),
        None => Vec::new(),
    };
    let kapali = s.tunel.istenen() && izinli.is_empty();
    let (k, uye) =
        tokio::task::spawn_blocking(move || discord::giris(&d, &i.kod, &i.donus, &izinli))
            .await
            .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .map_err(|e| hata(StatusCode::FORBIDDEN, e))?;
    // Daha önce girmiş olanlar (ör. sunucu sahibi) bot kapalıyken de girebilir.
    if (!uye || kapali) && (ayarli || !s.db().taniniyor(&k.id)) {
        return Err(hata(
            StatusCode::FORBIDDEN,
            "Yalnız GMID Discord sunucusunun üyeleri girebilir",
        ));
    }
    let a = s
        .db()
        .giris(&k)
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    eprintln!("Giriş: {} ({})", k.ad, k.id);
    Ok(Json(json!({ "anahtar": a, "kullanici": k })))
}

pub async fn ben(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let k = kim(&s, &h)?;
    let yonetici = s.yonetici_mi(&k.id);
    let acik = s.db().oturum_sayisi(&k.id, 3 * 24 * 3_600_000);
    Ok(Json(
        json!({ "id": k.id, "ad": k.ad, "avatar": k.avatar, "yonetici": yonetici, "acik": acik }),
    ))
}

/// POST /api/cikis/diger: hesabın bu bilgisayar dışındaki oturumları kapanır (davet bağlantısı başkasının eline
/// geçtiyse onun hesabıyla giren de çıkar). Canlı bağlantılar da hemen kesilir.
pub async fn digerlerinden_cikis(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let k = kim(&s, &h)?;
    let n = s
        .db()
        .digerlerini_kapat(&k.id, anahtar(&h).unwrap_or_default())
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    s.tunel.davetleri_sil(&k.id);
    s.durum.baglantilari_kes(&k.id);
    eprintln!("Diğer oturumlar kapatıldı: {} ({n})", k.ad);
    Ok(Json(json!({ "kapanan": n })))
}

pub async fn cikis(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> StatusCode {
    if let Some(a) = anahtar(&h) {
        s.db().cikis(a);
    }
    StatusCode::NO_CONTENT
}

pub async fn cevrimici(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    kim(&s, &h)?;
    Ok(Json(json!({ "kisiler": s.durum.liste() })))
}
