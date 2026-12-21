// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oda kontrol paneli: "➕ Oda Kur" ile açılan odanın kendi yazı sohbetine düğmeli bir panel konur. Oda sahibi
//! (ya da yetkili) odayı kilitler/açar, gizler/gösterir, adını ve kişi sınırını değiştirir, birine izin verir,
//! birini atıp engeller; sahip odadan çıktıysa içerideki biri odayı sahiplenir.

use super::lfg::gizli;
use super::{Bot, Durum, Is, Oda, SAHIP_IZINLERI};
use serde_json::{json, Value};

const GOR: u64 = 1 << 10;
const BAGLAN: u64 = 1 << 20;
/// Yönetici ya da Kanalları Yönet: her odayı yönetebilir.
const YETKILI: u64 = (1 << 3) | (1 << 4);
/// GMID altın rengi.
pub const RENK: u32 = 0xE3C270;

#[derive(Debug, Clone, PartialEq)]
pub enum Islem {
    Kilit(bool),
    Gizle(bool),
    Sinir(i64),
    SinirDegis(i64),
    Ad(String),
    Sahiplen,
    Izin(String),
    At(String),
    Bilgi,
}

/// Oda açılınca sohbetine konan panel.
pub fn panel(sahip: &str) -> Value {
    let dugme = |id: &str, etiket: &str, stil: u8| json!({ "type": 2, "style": stil, "custom_id": format!("oda:{id}"), "label": etiket });
    json!({
        "content": format!("<@{sahip}>"),
        "allowed_mentions": { "users": [sahip] },
        "embeds": [{
            "color": RENK,
            "title": "🕯️ Odanızın anahtarı sizde, efendim",
            "description": "Malikânenin bu odası sizin. Aşağıdaki düğmelerle yönetebilirsiniz:\n\
                🔒 **Kilitle** / 🔓 **Aç**: kimse giremesin / herkes girebilsin\n\
                👻 **Gizle** / 👁️ **Göster**: oda listede görünmesin / görünsün\n\
                ✏️ **Ad**, 👥 **Sınır**, ➖ ➕: adı ve kişi sınırı\n\
                ✅ **İzin ver**: kilitliyken biri girebilsin · 🚪 **At**: biri çıkarılıp engellensin\n\
                👑 **Sahiplen**: sahip odadan çıktıysa oda sizin olsun",
            "footer": { "text": "GMID Malikânesi · Oda herkes çıkınca kendiliğinden kapanır" },
        }],
        "components": [
            { "type": 1, "components": [
                dugme("kilit", "🔒 Kilitle", 2), dugme("ac", "🔓 Aç", 2),
                dugme("gizle", "👻 Gizle", 2), dugme("goster", "👁️ Göster", 2), dugme("ad", "✏️ Ad", 1) ] },
            { "type": 1, "components": [
                dugme("eksi", "➖", 2), dugme("sinir", "👥 Sınır", 1), dugme("arti", "➕", 2),
                dugme("sahiplen", "👑 Sahiplen", 3), dugme("bilgi", "ℹ️ Bilgi", 2) ] },
            { "type": 1, "components": [
                { "type": 5, "custom_id": "oda:izin", "placeholder": "✅ İzin ver: kilitliyken bu kişi girebilsin" } ] },
            { "type": 1, "components": [
                { "type": 5, "custom_id": "oda:at", "placeholder": "🚪 At: bu kişi odadan çıkarılsın ve giremesin" } ] },
        ],
    })
}

fn form(id: &str, baslik: &str, etiket: &str, ornek: &str, en_cok: u32) -> Value {
    json!({ "type": 9, "data": { "custom_id": format!("oda:{id}form"), "title": baslik, "components": [
        { "type": 1, "components": [{ "type": 4, "custom_id": "deger", "label": etiket, "style": 1,
            "placeholder": ornek, "min_length": 1, "max_length": en_cok, "required": true }] } ] } })
}

impl Durum {
    /// Oda paneli etkileşimi (düğme, kişi seçimi, form); değilse `None`.
    pub(super) fn oda_etkilesim(&self, d: &Value) -> Option<Vec<Is>> {
        let cid = d["data"]["custom_id"].as_str()?;
        let eylem = cid.strip_prefix("oda:")?;
        let (id, token) = (d["id"].as_str()?, d["token"].as_str()?);
        let cevap = |govde: Value| {
            Some(vec![Is::Cevap {
                id: id.to_string(),
                token: token.to_string(),
                govde,
            }])
        };
        let kanal = d["channel_id"].as_str().unwrap_or("");
        let g = d["guild_id"].as_str().unwrap_or("");
        let u = d["member"]["user"]["id"].as_str().unwrap_or("");
        let Some(oda) = self.odalar.get(kanal) else {
            return cevap(gizli("Bu oda artık GMID'in yönettiği bir oda değil."));
        };
        let yetkili = d["member"]["permissions"]
            .as_str()
            .and_then(|p| p.parse::<u64>().ok())
            .is_some_and(|p| p & YETKILI != 0);
        let sahip_icerde =
            self.ses.get(&(g.to_string(), oda.sahip.clone())) == Some(&kanal.to_string());
        let deger = || {
            d["data"]["components"][0]["components"][0]["value"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let secilen = || d["data"]["values"][0].as_str().unwrap_or("").to_string();
        let islem = match eylem {
            "sahiplen" => {
                if oda.sahip == u {
                    return cevap(gizli("Oda zaten sizin, efendim."));
                }
                if sahip_icerde && !yetkili {
                    return cevap(gizli(&format!(
                        "Odanın sahibi <@{}> hâlâ içeride; o çıkınca sahiplenebilirsiniz.",
                        oda.sahip
                    )));
                }
                if self.ses.get(&(g.to_string(), u.to_string())) != Some(&kanal.to_string()) {
                    return cevap(gizli("Sahiplenmek için önce odaya girin, efendim."));
                }
                Islem::Sahiplen
            }
            "bilgi" => Islem::Bilgi,
            _ if oda.sahip != u && !yetkili => {
                return cevap(gizli(&format!(
                    "Bu düğmeleri yalnız odanın sahibi <@{}> kullanabilir, efendim.",
                    oda.sahip
                )))
            }
            "ad" => return cevap(form("ad", "Odanın adı", "Yeni ad", "ör. Rust ekibi", 90)),
            "sinir" => {
                return cevap(form(
                    "sinir",
                    "Kişi sınırı",
                    "Kaç kişi? (0 = sınırsız, en çok 99)",
                    "ör. 5",
                    2,
                ))
            }
            "kilit" => Islem::Kilit(true),
            "ac" => Islem::Kilit(false),
            "gizle" => Islem::Gizle(true),
            "goster" => Islem::Gizle(false),
            "eksi" => Islem::SinirDegis(-1),
            "arti" => Islem::SinirDegis(1),
            "adform" => Islem::Ad(deger().chars().take(90).collect()),
            "sinirform" => match deger().parse::<i64>() {
                Ok(n) if (0..=99).contains(&n) => Islem::Sinir(n),
                _ => return cevap(gizli("0 ile 99 arasında bir sayı yazın, efendim.")),
            },
            "izin" => Islem::Izin(secilen()),
            "at" => {
                let h = secilen();
                if h == oda.sahip {
                    return cevap(gizli("Odanın sahibi atılamaz."));
                }
                Islem::At(h)
            }
            _ => return None,
        };
        Some(vec![Is::OdaAyar {
            id: id.to_string(),
            token: token.to_string(),
            sunucu: g.to_string(),
            kanal: kanal.to_string(),
            kullanici: u.to_string(),
            islem,
        }])
    }
}

/// Bir izin kaydının (allow, deny) değerleri.
fn izin_degerleri(izinler: &Value, hedef: &str) -> (u64, u64) {
    izinler
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"].as_str() == Some(hedef))
        .map(|o| {
            let sayi = |v: &Value| {
                v.as_str()
                    .and_then(|s| s.parse().ok())
                    .or_else(|| v.as_u64())
                    .unwrap_or(0)
            };
            (sayi(&o["allow"]), sayi(&o["deny"]))
        })
        .unwrap_or((0, 0))
}

/// @everyone için bir izni kapatır (`kapat`) ya da kapatmayı kaldırır.
pub fn herkes_izni(izinler: &Value, sunucu: &str, bit: u64, kapat: bool) -> (u64, u64) {
    let (allow, deny) = izin_degerleri(izinler, sunucu);
    if kapat {
        (allow & !bit, deny | bit)
    } else {
        (allow, deny & !bit)
    }
}

impl Bot {
    pub(super) fn oda_ayar(
        &self,
        id: &str,
        token: &str,
        sunucu: &str,
        kanal: &str,
        kullanici: &str,
        islem: Islem,
    ) {
        let bekle = json!({ "type": 5, "data": { "flags": 64 } });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
            return;
        }
        let metin = match self.oda_uygula(sunucu, kanal, kullanici, &islem) {
            Ok(m) => m,
            Err(e) if e.contains("429") || e.to_lowercase().contains("rate") => {
                "Discord bu değişikliği şu an sınırladı (ör. ad 10 dakikada en çok 2 kez değişir). Biraz sonra yeniden deneyin, efendim.".into()
            }
            Err(e) => format!("Yapılamadı: {e}"),
        };
        let uyg = self.durum().uygulama.clone();
        let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde)) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }

    fn izin_yaz(
        &self,
        kanal: &str,
        hedef: &str,
        tur: u8,
        allow: u64,
        deny: u64,
    ) -> Result<(), String> {
        let govde = json!({ "type": tur, "allow": allow.to_string(), "deny": deny.to_string() });
        self.rest
            .iste(
                "PUT",
                &format!("/channels/{kanal}/permissions/{hedef}"),
                Some(&govde),
            )
            .map(|_| ())
    }

    fn oda_uygula(
        &self,
        sunucu: &str,
        kanal: &str,
        kullanici: &str,
        islem: &Islem,
    ) -> Result<String, String> {
        let k = self.rest.iste("GET", &format!("/channels/{kanal}"), None)?;
        let izinler = &k["permission_overwrites"];
        let sinir = k["user_limit"].as_i64().unwrap_or(0);
        Ok(match islem {
            Islem::Kilit(kapat) => {
                let (a, d) = herkes_izni(izinler, sunucu, BAGLAN, *kapat);
                self.izin_yaz(kanal, sunucu, 0, a, d)?;
                if *kapat {
                    "🔒 Oda kilitlendi; içeridekiler kalır, yeni kimse giremez. Birine izin vermek için ✅ İzin ver.".into()
                } else {
                    "🔓 Oda açıldı; herkes girebilir.".into()
                }
            }
            Islem::Gizle(kapat) => {
                let (a, d) = herkes_izni(izinler, sunucu, GOR, *kapat);
                self.izin_yaz(kanal, sunucu, 0, a, d)?;
                if *kapat {
                    "👻 Oda gizlendi; listede yalnız izinliler görür.".into()
                } else {
                    "👁️ Oda yeniden görünüyor.".into()
                }
            }
            Islem::Sinir(n) | Islem::SinirDegis(n) => {
                let yeni = match islem {
                    Islem::Sinir(_) => *n,
                    _ => (sinir + n).clamp(0, 99),
                };
                self.rest.iste(
                    "PATCH",
                    &format!("/channels/{kanal}"),
                    Some(&json!({ "user_limit": yeni })),
                )?;
                if yeni == 0 {
                    "👥 Kişi sınırı kaldırıldı.".into()
                } else {
                    format!("👥 Kişi sınırı: {yeni}")
                }
            }
            Islem::Ad(ad) => {
                self.rest.iste(
                    "PATCH",
                    &format!("/channels/{kanal}"),
                    Some(&json!({ "name": ad })),
                )?;
                format!("✏️ Odanın yeni adı: **{ad}**")
            }
            Islem::Sahiplen => {
                let eski = self
                    .durum()
                    .odalar
                    .get(kanal)
                    .map(|o| o.sahip.clone())
                    .unwrap_or_default();
                self.izin_yaz(kanal, kullanici, 1, SAHIP_IZINLERI, 0)?;
                if !eski.is_empty() && eski != kullanici {
                    let _ = self.rest.iste(
                        "DELETE",
                        &format!("/channels/{kanal}/permissions/{eski}"),
                        None,
                    );
                }
                self.oda_kaydet(
                    kanal,
                    &Oda {
                        sunucu: sunucu.to_string(),
                        sahip: kullanici.to_string(),
                    },
                );
                "👑 Oda artık sizin, efendim.".into()
            }
            Islem::Izin(h) => {
                let (a, d) = izin_degerleri(izinler, h);
                self.izin_yaz(kanal, h, 1, a | GOR | BAGLAN, d & !(GOR | BAGLAN))?;
                format!("✅ <@{h}> artık oda kilitli ya da gizliyken de girebilir.")
            }
            Islem::At(h) => {
                let (a, d) = izin_degerleri(izinler, h);
                self.izin_yaz(kanal, h, 1, a & !BAGLAN, d | BAGLAN)?;
                let icerde = self.durum().ses.get(&(sunucu.to_string(), h.clone()))
                    == Some(&kanal.to_string());
                if icerde {
                    self.rest.iste(
                        "PATCH",
                        &format!("/guilds/{sunucu}/members/{h}"),
                        Some(&json!({ "channel_id": null })),
                    )?;
                }
                format!("🚪 <@{h}> odadan çıkarıldı ve bir daha giremez.")
            }
            Islem::Bilgi => {
                let sahip = self
                    .durum()
                    .odalar
                    .get(kanal)
                    .map(|o| o.sahip.clone())
                    .unwrap_or_default();
                let (_, d) = izin_degerleri(izinler, sunucu);
                let kisi = self.durum().ses.values().filter(|c| *c == kanal).count();
                format!(
                    "ℹ️ **{}**\nSahibi: <@{sahip}>\nİçeride: {kisi} kişi · Sınır: {}\nKilit: {} · Görünürlük: {}",
                    k["name"].as_str().unwrap_or(""),
                    if sinir == 0 { "yok".to_string() } else { sinir.to_string() },
                    if d & BAGLAN != 0 { "🔒 kilitli" } else { "🔓 açık" },
                    if d & GOR != 0 { "👻 gizli" } else { "👁️ görünür" },
                )
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herkes_izni_degisir() {
        let iz = json!([{ "id": "g", "type": 0, "allow": "1048576", "deny": "0" }, { "id": "u", "type": 1, "allow": "16", "deny": "0" }]);
        assert_eq!(herkes_izni(&iz, "g", BAGLAN, true), (0, BAGLAN));
        assert_eq!(
            herkes_izni(
                &json!([{ "id": "g", "deny": "1049600" }]),
                "g",
                BAGLAN,
                false
            ),
            (0, GOR)
        );
        assert_eq!(herkes_izni(&json!([]), "g", GOR, true), (0, GOR));
        assert_eq!(izin_degerleri(&iz, "u"), (16, 0));
    }

    #[test]
    fn panel_bes_satir_ve_dugmeler() {
        let p = panel("u1");
        assert_eq!(p["components"].as_array().unwrap().len(), 4);
        assert!(p["components"][0]["components"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["custom_id"] == "oda:kilit"));
    }

    #[test]
    fn yalniz_sahip_yonetir() {
        let mut d = Durum::default();
        d.odalar.insert(
            "oda".into(),
            Oda {
                sunucu: "g".into(),
                sahip: "sahip".into(),
            },
        );
        d.ses.insert(("g".into(), "sahip".into()), "oda".into());
        d.ses.insert(("g".into(), "misafir".into()), "oda".into());
        let tik = |u: &str, cid: &str, izin: &str| {
            json!({ "id": "i", "token": "t", "type": 3, "guild_id": "g", "channel_id": "oda",
                    "member": { "user": { "id": u }, "permissions": izin }, "data": { "custom_id": cid } })
        };
        // Misafir kilitleyemez, sahip kilitler, yetkili de kilitler.
        assert!(matches!(
            &d.oda_etkilesim(&tik("misafir", "oda:kilit", "0")).unwrap()[0],
            Is::Cevap { .. }
        ));
        assert!(matches!(
            &d.oda_etkilesim(&tik("sahip", "oda:kilit", "0")).unwrap()[0],
            Is::OdaAyar {
                islem: Islem::Kilit(true),
                ..
            }
        ));
        assert!(matches!(
            &d.oda_etkilesim(&tik("misafir", "oda:kilit", "8")).unwrap()[0],
            Is::OdaAyar { .. }
        ));
        // Sahip içerideyken sahiplenilemez; çıkınca içerideki misafir sahiplenir.
        assert!(matches!(
            &d.oda_etkilesim(&tik("misafir", "oda:sahiplen", "0"))
                .unwrap()[0],
            Is::Cevap { .. }
        ));
        d.ses.remove(&("g".into(), "sahip".into()));
        assert!(matches!(
            &d.oda_etkilesim(&tik("misafir", "oda:sahiplen", "0"))
                .unwrap()[0],
            Is::OdaAyar {
                islem: Islem::Sahiplen,
                ..
            }
        ));
        // Başka düğmeler bu modüle ait değil.
        assert!(d.oda_etkilesim(&tik("sahip", "destek:ac", "0")).is_none());
    }
}
