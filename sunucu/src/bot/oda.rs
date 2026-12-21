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
    Kaydet,
    Sifirla,
}

/// Odanın şu anki hâli (panelde gösterilir).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OdaHali {
    pub ad: String,
    pub sahip: String,
    pub sinir: i64,
    pub kilitli: bool,
    pub gizli: bool,
    pub kisi: usize,
    /// Son yapılan işlem (panelin altında tek satır).
    pub son: Option<String>,
    /// Sahibin kayıtlı ayarı var mı.
    pub kayitli: bool,
}

/// Sahibin kaydettiği oda ayarı: bir sonraki odası böyle açılır.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kayit {
    pub ad: Option<String>,
    pub sinir: i64,
    pub kilitli: bool,
    pub gizli: bool,
}

/// Oda paneli: her işlemde yeni mesaj atılmaz, bu mesaj yerinde güncellenir.
pub fn panel(h: &OdaHali) -> Value {
    let dugme = |id: &str, etiket: &str, stil: u8| json!({ "type": 2, "style": stil, "custom_id": format!("oda:{id}"), "label": etiket });
    let sinir = if h.sinir == 0 {
        "sınırsız".to_string()
    } else {
        format!("{} / {}", h.kisi, h.sinir)
    };
    let mut aciklama = format!(
        "Malikânenin bu odası <@{}> efendimizin. Değişiklikler hemen uygulanır; **💾 Kaydet** derseniz bir sonraki odanız da böyle açılır.",
        h.sahip
    );
    if let Some(son) = &h.son {
        aciklama += &format!("\n\n> {son}");
    }
    json!({
        "content": "",
        "allowed_mentions": { "parse": [] },
        "embeds": [{
            "color": RENK,
            "title": format!("🕯️ {}", h.ad),
            "description": aciklama,
            "fields": [
                { "name": "Kapı", "value": if h.kilitli { "🔒 Kilitli" } else { "🔓 Açık" }, "inline": true },
                { "name": "Görünürlük", "value": if h.gizli { "👻 Gizli" } else { "👁️ Görünür" }, "inline": true },
                { "name": "Kişi", "value": format!("👥 {sinir}"), "inline": true },
            ],
            "footer": { "text": if h.kayitli {
                "GMID Malikânesi · Kayıtlı ayarınız var · Oda herkes çıkınca kapanır"
            } else {
                "GMID Malikânesi · Oda herkes çıkınca kendiliğinden kapanır"
            } },
        }],
        "components": [
            { "type": 1, "components": [
                if h.kilitli { dugme("ac", "🔓 Kilidi aç", 3) } else { dugme("kilit", "🔒 Kilitle", 2) },
                if h.gizli { dugme("goster", "👁️ Göster", 3) } else { dugme("gizle", "👻 Gizle", 2) },
                dugme("ad", "✏️ Ad", 2),
                dugme("kaydet", "💾 Kaydet", 1),
                dugme("sifirla", "↺ Sıfırla", 4) ] },
            { "type": 1, "components": [
                dugme("eksi", "➖", 2), dugme("sinir", "👥 Sınır", 2), dugme("arti", "➕", 2),
                dugme("sahiplen", "👑 Sahiplen", 2) ] },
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
            "kaydet" => Islem::Kaydet,
            "sifirla" => Islem::Sifirla,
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

/// `bot_oda_ayar` tablosu.
pub const TABLO: &str = "CREATE TABLE IF NOT EXISTS bot_oda_ayar (
    sunucu TEXT NOT NULL, sahip TEXT NOT NULL, ad TEXT, sinir INTEGER NOT NULL,
    kilitli INTEGER NOT NULL, gizli INTEGER NOT NULL, PRIMARY KEY (sunucu, sahip));";

/// Odayı açarken @everyone kaydına kayıtlı kilit/gizlilik eklenir.
pub fn kayitla_izinler(mut izinler: Value, sunucu: &str, k: &Kayit) -> Value {
    let mut bit = 0;
    if k.kilitli {
        bit |= BAGLAN;
    }
    if k.gizli {
        bit |= GOR;
    }
    if bit == 0 {
        return izinler;
    }
    let (a, d) = herkes_izni(&izinler, sunucu, bit, true);
    if let Some(l) = izinler.as_array_mut() {
        l.retain(|o| o["id"].as_str() != Some(sunucu));
        l.push(json!({ "id": sunucu, "type": 0, "allow": a.to_string(), "deny": d.to_string() }));
    }
    izinler
}

impl Bot {
    /// Üyenin sunucudaki görünen adı (Discord'dan okunur).
    fn uye_adi_kimlikten(&self, sunucu: &str, kullanici: &str) -> String {
        let v = self
            .rest
            .iste(
                "GET",
                &format!("/guilds/{sunucu}/members/{kullanici}"),
                None,
            )
            .unwrap_or_default();
        super::uye_adi(&v, kullanici)
    }

    pub(super) fn oda_kayit(&self, sunucu: &str, sahip: &str) -> Option<Kayit> {
        self.s
            .db()
            .0
            .query_row(
                "SELECT ad, sinir, kilitli, gizli FROM bot_oda_ayar WHERE sunucu = ?1 AND sahip = ?2",
                [sunucu, sahip],
                |r| {
                    Ok(Kayit {
                        ad: r.get(0)?,
                        sinir: r.get(1)?,
                        kilitli: r.get::<_, i64>(2)? != 0,
                        gizli: r.get::<_, i64>(3)? != 0,
                    })
                },
            )
            .ok()
    }

    /// Kanalın şu anki hâli (Discord'dan okunur).
    pub(super) fn oda_hali(
        &self,
        sunucu: &str,
        kanal: &str,
        son: Option<String>,
    ) -> Option<OdaHali> {
        let k = self
            .rest
            .iste("GET", &format!("/channels/{kanal}"), None)
            .ok()?;
        let (_, d) = izin_degerleri(&k["permission_overwrites"], sunucu);
        let (sahip, kisi) = {
            let durum = self.durum();
            let sahip = durum
                .odalar
                .get(kanal)
                .map(|o| o.sahip.clone())
                .unwrap_or_default();
            let kisi = durum.ses.values().filter(|c| *c == kanal).count();
            (sahip, kisi)
        };
        Some(OdaHali {
            ad: k["name"].as_str().unwrap_or("Oda").to_string(),
            kayitli: self.oda_kayit(sunucu, &sahip).is_some(),
            sahip,
            sinir: k["user_limit"].as_i64().unwrap_or(0),
            kilitli: d & BAGLAN != 0,
            gizli: d & GOR != 0,
            kisi,
            son,
        })
    }

    pub(super) fn oda_ayar(
        &self,
        id: &str,
        token: &str,
        sunucu: &str,
        kanal: &str,
        kullanici: &str,
        islem: Islem,
    ) {
        // Paneli yerinde güncellemek için "düşünüyor" yerine sessiz bekleme (yeni mesaj yok).
        let bekle = json!({ "type": 6 });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
            return;
        }
        let son = match self.oda_uygula(sunucu, kanal, kullanici, &islem) {
            Ok(m) => m,
            Err(e) if e.contains("429") || e.to_lowercase().contains("rate") => {
                "⏳ Discord bunu şu an sınırladı (oda adı 10 dakikada en çok 2 kez değişir). Biraz sonra yeniden deneyin, efendim.".into()
            }
            Err(e) => format!("⚠️ Yapılamadı: {e}"),
        };
        let Some(h) = self.oda_hali(sunucu, kanal, Some(son)) else {
            return;
        };
        let uyg = self.durum().uygulama.clone();
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        if let Err(e) = self.rest.iste("PATCH", &yol, Some(&panel(&h))) {
            eprintln!("[bot] Oda paneli güncellenemedi: {e}");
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
        let kim = format!("<@{kullanici}>");
        Ok(match islem {
            Islem::Kilit(kapat) => {
                let (a, d) = herkes_izni(izinler, sunucu, BAGLAN, *kapat);
                self.izin_yaz(kanal, sunucu, 0, a, d)?;
                if *kapat {
                    format!("🔒 {kim} kapıyı kilitledi; birine izin vermek için ✅ İzin ver.")
                } else {
                    format!("🔓 {kim} kapıyı açtı.")
                }
            }
            Islem::Gizle(kapat) => {
                let (a, d) = herkes_izni(izinler, sunucu, GOR, *kapat);
                self.izin_yaz(kanal, sunucu, 0, a, d)?;
                if *kapat {
                    format!("👻 {kim} odayı gizledi.")
                } else {
                    format!("👁️ {kim} odayı görünür yaptı.")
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
                    format!("👥 {kim} kişi sınırını kaldırdı.")
                } else {
                    format!("👥 {kim} kişi sınırını {yeni} yaptı.")
                }
            }
            Islem::Ad(ad) => {
                self.rest.iste(
                    "PATCH",
                    &format!("/channels/{kanal}"),
                    Some(&json!({ "name": ad })),
                )?;
                format!("✏️ {kim} odanın adını değiştirdi.")
            }
            Islem::Kaydet => {
                let sahip = self
                    .durum()
                    .odalar
                    .get(kanal)
                    .map(|o| o.sahip.clone())
                    .unwrap_or_default();
                let (_, d) = izin_degerleri(izinler, sunucu);
                let _ = self.s.db().0.execute(
                    "INSERT OR REPLACE INTO bot_oda_ayar (sunucu, sahip, ad, sinir, kilitli, gizli)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![
                        sunucu,
                        sahip,
                        k["name"].as_str(),
                        sinir,
                        (d & BAGLAN != 0) as i64,
                        (d & GOR != 0) as i64
                    ],
                );
                "💾 Kaydedildi, efendim: bir sonraki odanız bu ad, sınır, kilit ve görünürlükle açılacak.".into()
            }
            Islem::Sifirla => {
                let sahip = self
                    .durum()
                    .odalar
                    .get(kanal)
                    .map(|o| o.sahip.clone())
                    .unwrap_or_default();
                let _ = self.s.db().0.execute(
                    "DELETE FROM bot_oda_ayar WHERE sunucu = ?1 AND sahip = ?2",
                    [sunucu, sahip.as_str()],
                );
                let (a, d) = herkes_izni(izinler, sunucu, BAGLAN | GOR, false);
                self.izin_yaz(kanal, sunucu, 0, a, d)?;
                let mut govde = json!({ "user_limit": 0 });
                let varsayilan = super::oda_adi(&self.uye_adi_kimlikten(sunucu, &sahip));
                if k["name"].as_str() != Some(varsayilan.as_str()) {
                    govde["name"] = json!(varsayilan);
                }
                // Ad değişimi sınırlıysa en azından sınır ve izinler sıfırlansın.
                if self
                    .rest
                    .iste("PATCH", &format!("/channels/{kanal}"), Some(&govde))
                    .is_err()
                {
                    self.rest.iste(
                        "PATCH",
                        &format!("/channels/{kanal}"),
                        Some(&json!({ "user_limit": 0 })),
                    )?;
                }
                "↺ Varsayılana dönüldü ve kayıtlı ayar silindi: açık, görünür, sınırsız.".into()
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
                format!("👑 Oda artık {kim} efendimizin.")
            }
            Islem::Izin(h) => {
                let (a, d) = izin_degerleri(izinler, h);
                self.izin_yaz(kanal, h, 1, a | GOR | BAGLAN, d & !(GOR | BAGLAN))?;
                format!("✅ <@{h}> kilitli ya da gizliyken de girebilir.")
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
        let mut h = OdaHali {
            ad: "Oda".into(),
            sahip: "u1".into(),
            ..Default::default()
        };
        let p = panel(&h);
        assert_eq!(p["components"].as_array().unwrap().len(), 4);
        assert!(p["components"][0]["components"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["custom_id"] == "oda:kilit"));
        h.kilitli = true;
        h.sinir = 5;
        h.kisi = 2;
        let p = panel(&h);
        assert_eq!(p["components"][0]["components"][0]["custom_id"], "oda:ac");
        assert_eq!(p["embeds"][0]["fields"][2]["value"], "👥 2 / 5");
        let iz = kayitla_izinler(
            json!([{ "id": "g", "type": 0, "deny": "1024" }]),
            "g",
            &Kayit {
                kilitli: true,
                ..Default::default()
            },
        );
        assert_eq!(iz[0]["deny"], (BAGLAN | GOR).to_string());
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
