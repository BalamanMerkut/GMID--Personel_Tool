// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyuncu aranıyor (LFG). `/oyuncu-ara oyun:<ad> kişi:<sayı> not:<yazı>` yalnız sesli kanaldayken açılır.
//! Bot küçük bir kart atar ("oyuncu-ara" / "lfg" adlı kanal varsa oraya, yoksa komutun yazıldığı kanala).
//! Karttaki ➕ Katıl'a basan kişi ilan sahibinin ses odasına taşınır. İlan sahibi sesten çıkınca,
//! aranan kişi sayısı dolunca (kart "doldu" olur), "Kapat"a basılınca ya da 1 saat sonra kapanır.

use super::{Durum, Is};
use serde_json::{json, Value};

pub const SURE_MS: i64 = 60 * 60 * 1000;
const YESIL: u64 = 0x46A758;
const SARI: u64 = 0xF5B841;
const GRI: u64 = 0x8B8D98;

#[derive(Clone, Debug, PartialEq)]
pub struct Ilan {
    pub sunucu: String,
    pub sahip: String,
    pub sahip_ad: String,
    pub oyun: String,
    pub kisi: Option<u64>,
    pub not: Option<String>,
    pub ses: String,
    pub kanal: String,
    pub mesaj: Option<String>,
    pub katilanlar: Vec<String>,
    pub acilis: i64,
    pub kapandi: bool,
}

impl Ilan {
    fn doldu(&self) -> bool {
        self.kisi.is_some_and(|k| self.katilanlar.len() as u64 >= k)
    }
}

/// Discord'a kaydedilen eğik çizgi komutu.
pub fn komutlar() -> Value {
    json!([{
        "name": "oyuncu-ara",
        "type": 1,
        "description": "Oyun için oyuncu ara (önce bir sesli kanala gir)",
        "contexts": [0],
        "options": [
            { "type": 3, "name": "oyun", "description": "Hangi oyun?", "required": true, "max_length": 60 },
            { "type": 4, "name": "kişi", "description": "Kaç kişi arıyorsun?", "required": false,
              "min_value": 1, "max_value": 20 },
            { "type": 3, "name": "not", "description": "Kısa not (rank, mod, mikrofon…)", "required": false,
              "max_length": 120 },
        ],
    }])
}

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let ad = ad.to_lowercase();
    tur == 0
        && ["oyuncu-ara", "lfg", "takım-ara", "takim-ara"]
            .iter()
            .any(|x| ad.contains(x))
}

fn kisa(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// Kartın mesaj gövdesi (gönderirken ve güncellerken aynı).
pub fn kart(id: &str, i: &Ilan) -> Value {
    let mut satir = vec![
        format!("**{}** oyuncu arıyor", i.sahip_ad),
        format!("🔊 <#{}>", i.ses),
    ];
    let n = i.katilanlar.len();
    match i.kisi {
        Some(k) => satir.push(format!("👥 {n}/{k} kişi katıldı")),
        None if n > 0 => satir.push(format!("👥 {n} kişi katıldı")),
        None => {}
    }
    if n > 0 {
        let adlar: Vec<String> = i.katilanlar.iter().map(|k| format!("<@{k}>")).collect();
        satir.push(adlar.join(" "));
    }
    if let Some(not) = &i.not {
        satir.push(format!("📝 {not}"));
    }
    let kapat =
        json!({ "type": 2, "style": 2, "label": "Kapat", "custom_id": format!("lfg:x:{id}") });
    let katil = json!({ "type": 2, "style": 3, "label": "Katıl", "emoji": { "name": "➕" },
                        "custom_id": format!("lfg:k:{id}") });
    let (baslik, renk, butonlar) = if i.kapandi {
        (format!("🎮 {} · kapandı", i.oyun), GRI, json!([]))
    } else if i.doldu() {
        (
            format!("🎮 {} · doldu", i.oyun),
            SARI,
            json!([{ "type": 1, "components": [kapat] }]),
        )
    } else {
        (
            format!("🎮 {}", i.oyun),
            YESIL,
            json!([{ "type": 1, "components": [katil, kapat] }]),
        )
    };
    let mut gomulu = json!({ "title": baslik, "color": renk, "description": satir.join("\n") });
    if !i.kapandi && !i.doldu() {
        gomulu["footer"] = json!({ "text": "➕ Katıl'a bas, seni odaya alayım (önce herhangi bir sesli kanalda ol)" });
    }
    json!({ "embeds": [gomulu], "components": butonlar, "allowed_mentions": { "parse": [] } })
}

/// Yalnız basan kişinin göreceği kısa yanıt.
pub(super) fn gizli(metin: &str) -> Value {
    json!({ "type": 4, "data": { "content": metin, "flags": 64, "allowed_mentions": { "parse": [] } } })
}

fn uye_adi(uye: &Value, yedek: &str) -> String {
    let u = &uye["user"];
    [&uye["nick"], &u["global_name"], &u["username"]]
        .iter()
        .find_map(|v| v.as_str().filter(|s| !s.trim().is_empty()))
        .unwrap_or(yedek)
        .to_string()
}

impl Durum {
    fn lfg_kanali(&self, sunucu: &str) -> Option<String> {
        self.kanallar
            .iter()
            .filter(|(_, k)| k.sunucu == sunucu && kanal_mi(&k.ad, k.tur))
            .map(|(id, _)| id.clone())
            .min()
    }

    fn kapat(&mut self, id: &str) -> Option<Is> {
        let i = self.ilanlar.get_mut(id)?;
        if i.kapandi {
            return None;
        }
        i.kapandi = true;
        Some(Is::IlanGuncelle { id: id.to_string() })
    }

    /// Eğik çizgi komutu ya da karttaki düğme.
    pub(super) fn etkilesim(&mut self, d: &Value, simdi: i64) -> Vec<Is> {
        let (Some(iid), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return Vec::new();
        };
        let cevap = |govde: Value| Is::Cevap {
            id: iid.to_string(),
            token: token.to_string(),
            govde,
        };
        let g = d["guild_id"].as_str().unwrap_or("");
        let uye = &d["member"];
        let u = uye["user"]["id"].as_str().unwrap_or("");
        let ses = self.ses.get(&(g.to_string(), u.to_string())).cloned();
        match d["type"].as_u64() {
            Some(2) if d["data"]["name"] == "oyuncu-ara" => {
                let Some(ses) = ses else {
                    return vec![cevap(gizli(
                        "İlan açmak için önce bir sesli kanala gir, sonra yeniden dene.",
                    ))];
                };
                let sec = |ad: &str| {
                    d["data"]["options"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|o| o["name"] == ad)
                        .map(|o| o["value"].clone())
                        .unwrap_or(Value::Null)
                };
                let oyun = sec("oyun")
                    .as_str()
                    .map(|s| kisa(s, 60))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Oyun".into());
                let kisi = sec("kişi").as_u64().map(|k| k.clamp(1, 20));
                let not = sec("not")
                    .as_str()
                    .map(|s| kisa(s, 120))
                    .filter(|s| !s.is_empty());
                let kanal = self
                    .lfg_kanali(g)
                    .unwrap_or_else(|| d["channel_id"].as_str().unwrap_or("").to_string());
                let mut isler = vec![cevap(gizli(&format!(
                    "İlanın açıldı: <#{kanal}>. Sesten çıkınca ya da 1 saat sonra kendiliğinden kapanır."
                )))];
                // Kişi başı tek açık ilan.
                let eskiler: Vec<String> = self
                    .ilanlar
                    .iter()
                    .filter(|(_, i)| i.sahip == u && i.sunucu == g && !i.kapandi)
                    .map(|(id, _)| id.clone())
                    .collect();
                isler.extend(eskiler.iter().filter_map(|id| self.kapat(id)));
                self.ilanlar.insert(
                    iid.to_string(),
                    Ilan {
                        sunucu: g.to_string(),
                        sahip: u.to_string(),
                        sahip_ad: uye_adi(uye, u),
                        oyun,
                        kisi,
                        not,
                        ses,
                        kanal,
                        mesaj: None,
                        katilanlar: Vec::new(),
                        acilis: simdi,
                        kapandi: false,
                    },
                );
                isler.push(Is::IlanAc {
                    id: iid.to_string(),
                });
                isler
            }
            Some(3) => {
                let cid = d["data"]["custom_id"].as_str().unwrap_or("");
                let Some((eylem, id)) = cid.strip_prefix("lfg:").and_then(|r| r.split_once(':'))
                else {
                    return Vec::new();
                };
                let Some(i) = self.ilanlar.get(id).filter(|i| !i.kapandi).cloned() else {
                    return vec![cevap(gizli("Bu ilan kapandı."))];
                };
                match eylem {
                    "x" => {
                        // İlanı açan ya da mesajları yönetebilen yetkili kapatabilir.
                        let izin = uye["permissions"]
                            .as_str()
                            .and_then(|p| p.parse::<u64>().ok())
                            .unwrap_or(0);
                        if u != i.sahip && izin & ((1 << 3) | (1 << 13)) == 0 {
                            return vec![cevap(gizli("Bu ilanı yalnız açan kişi kapatabilir."))];
                        }
                        let mut isler = vec![cevap(gizli("İlan kapatıldı."))];
                        isler.extend(self.kapat(id));
                        isler
                    }
                    "k" => {
                        if u == i.sahip {
                            return vec![cevap(gizli("Bu senin ilanın 🙂"))];
                        }
                        if ses.as_deref() == Some(i.ses.as_str()) {
                            return vec![cevap(gizli("Zaten odadasın."))];
                        }
                        if i.doldu() {
                            return vec![cevap(gizli("Bu ilan doldu."))];
                        }
                        if ses.is_none() {
                            return vec![cevap(gizli(&format!(
                                "Seni odaya alabilmem için önce herhangi bir sesli kanala gir, sonra yeniden ➕ bas. Ya da doğrudan gir: <#{}>",
                                i.ses
                            )))];
                        }
                        if let Some(i) = self.ilanlar.get_mut(id) {
                            if !i.katilanlar.iter().any(|k| k == u) {
                                i.katilanlar.push(u.to_string());
                            }
                        }
                        vec![
                            cevap(gizli(&format!("Odaya alınıyorsun: <#{}>", i.ses))),
                            Is::Tasi {
                                sunucu: g.to_string(),
                                kullanici: u.to_string(),
                                kanal: i.ses.clone(),
                            },
                            Is::IlanGuncelle { id: id.to_string() },
                        ]
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// İlan sahibi sesten çıkınca ilan kapanır; başka odaya geçerse kart yeni odayı gösterir.
    pub(super) fn lfg_ses(&mut self, g: &str, u: &str, yeni: Option<&str>) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| i.sunucu == g && i.sahip == u && !i.kapandi)
            .map(|(id, _)| id.clone())
            .collect();
        let mut isler = Vec::new();
        for id in ids {
            match yeni {
                None => isler.extend(self.kapat(&id)),
                Some(c) => {
                    if let Some(i) = self.ilanlar.get_mut(&id) {
                        if i.ses != c {
                            i.ses = c.to_string();
                            isler.push(Is::IlanGuncelle { id });
                        }
                    }
                }
            }
        }
        isler
    }

    /// Silinen ses kanalındaki ilanlar kapanır.
    pub(super) fn lfg_kanal_silindi(&mut self, kanal: &str) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| i.ses == kanal)
            .map(|(id, _)| id.clone())
            .collect();
        ids.iter().filter_map(|id| self.kapat(id)).collect()
    }

    /// Süresi dolan ilanlar.
    pub(super) fn lfg_suresi_dolan(&mut self, simdi: i64) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| !i.kapandi && simdi - i.acilis >= SURE_MS)
            .map(|(id, _)| id.clone())
            .collect();
        ids.iter().filter_map(|id| self.kapat(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn durum() -> Durum {
        let mut d = Durum::default();
        d.isle(
            "GUILD_CREATE",
            &json!({ "id": "g", "channels": [
                { "id": "lfg", "name": "🎮oyuncu-ara", "type": 0 },
                { "id": "s1", "name": "Sesli 1", "type": 2 },
                { "id": "s2", "name": "Sesli 2", "type": 2 },
            ], "voice_states": [{ "user_id": "sahip", "channel_id": "s1" }, { "user_id": "b", "channel_id": "s2" }] }),
        );
        d
    }

    fn komut(u: &str) -> Value {
        json!({ "id": "i1", "token": "t", "type": 2, "guild_id": "g", "channel_id": "genel",
                "member": { "user": { "id": u, "username": "merkut" }, "permissions": "0" },
                "data": { "name": "oyuncu-ara", "options": [
                    { "name": "oyun", "value": "CS2" }, { "name": "kişi", "value": 1 }] } })
    }

    fn dugme(u: &str, cid: &str) -> Value {
        json!({ "id": "i2", "token": "t2", "type": 3, "guild_id": "g",
                "member": { "user": { "id": u }, "permissions": "0" }, "data": { "custom_id": cid } })
    }

    fn icerik(is: &Is) -> String {
        match is {
            Is::Cevap { govde, .. } => govde["data"]["content"].as_str().unwrap_or("").to_string(),
            _ => String::new(),
        }
    }

    #[test]
    fn sesli_kanalda_degilsen_ilan_acilmaz() {
        let mut d = durum();
        let isler = d.etkilesim(&komut("yok"), 0);
        assert_eq!(isler.len(), 1);
        assert!(icerik(&isler[0]).contains("önce bir sesli kanala gir"));
        assert!(d.ilanlar.is_empty());
    }

    #[test]
    fn ilan_ac_katil_dol_kapan() {
        let mut d = durum();
        let isler = d.etkilesim(&komut("sahip"), 0);
        assert!(icerik(&isler[0]).contains("<#lfg>"));
        assert_eq!(isler[1], Is::IlanAc { id: "i1".into() });
        let i = &d.ilanlar["i1"];
        assert_eq!(
            (i.oyun.as_str(), i.kisi, i.ses.as_str()),
            ("CS2", Some(1), "s1")
        );
        assert_eq!(
            kart("i1", i)["components"][0]["components"][0]["custom_id"],
            "lfg:k:i1"
        );
        // Seste olmayan biri: yönlendirme yanıtı, taşıma yok.
        let isler = d.etkilesim(&dugme("c", "lfg:k:i1"), 1);
        assert_eq!(isler.len(), 1);
        assert!(icerik(&isler[0]).contains("<#s1>"));
        // Seste olan biri: yanıt + taşıma + kart güncellemesi; ilan doldu.
        let isler = d.etkilesim(&dugme("b", "lfg:k:i1"), 1);
        assert_eq!(
            isler[1],
            Is::Tasi {
                sunucu: "g".into(),
                kullanici: "b".into(),
                kanal: "s1".into()
            }
        );
        assert!(d.ilanlar["i1"].doldu());
        let k = kart("i1", &d.ilanlar["i1"]);
        assert!(k["embeds"][0]["title"].as_str().unwrap().ends_with("doldu"));
        assert_eq!(
            k["components"][0]["components"].as_array().unwrap().len(),
            1
        );
        // Başkası kapatamaz, sahip kapatır.
        assert!(icerik(&d.etkilesim(&dugme("b", "lfg:x:i1"), 2)[0]).contains("yalnız açan"));
        let isler = d.etkilesim(&dugme("sahip", "lfg:x:i1"), 2);
        assert_eq!(isler[1], Is::IlanGuncelle { id: "i1".into() });
        assert_eq!(kart("i1", &d.ilanlar["i1"])["components"], json!([]));
        assert!(icerik(&d.etkilesim(&dugme("b", "lfg:k:i1"), 3)[0]).contains("kapandı"));
    }

    #[test]
    fn sahip_sesten_cikinca_ya_da_sure_dolunca_kapanir() {
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        // Başka odaya geçti: kart güncellenir.
        let isler = d.isle(
            "VOICE_STATE_UPDATE",
            &json!({ "guild_id": "g", "user_id": "sahip", "channel_id": "s2", "member": { "user": {} } }),
        );
        assert_eq!(isler, vec![Is::IlanGuncelle { id: "i1".into() }]);
        assert_eq!(d.ilanlar["i1"].ses, "s2");
        assert!(d.lfg_suresi_dolan(SURE_MS - 1).is_empty());
        assert_eq!(d.lfg_suresi_dolan(SURE_MS).len(), 1);
        // Yeni ilan açınca eskisi kapanır (kişi başı tek ilan).
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        let mut k2 = komut("sahip");
        k2["id"] = json!("i9");
        let isler = d.etkilesim(&k2, 5);
        assert!(isler.contains(&Is::IlanGuncelle { id: "i1".into() }));
        let isler = d.isle(
            "VOICE_STATE_UPDATE",
            &json!({ "guild_id": "g", "user_id": "sahip", "channel_id": null, "member": { "user": {} } }),
        );
        assert_eq!(isler, vec![Is::IlanGuncelle { id: "i9".into() }]);
    }
}
