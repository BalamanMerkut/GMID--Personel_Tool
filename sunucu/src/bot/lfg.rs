// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyuncu aranıyor (LFG). `#oyuncu-ara` kanalının en altında hep bir panel durur: oyunu seçince ya da düğmeye
//! basınca sorular pencerede açılır, gönderilince ilan kartı kanala düşer. `/lfg` de aynı işi yapar. İlan yalnız
//! sesli kanaldayken açılır.
//!
//! Kartta lobi resmi (`lobi.rs`) ve altında her boş koltuk için bir düğme var: basan kişi ilan sahibinin ses
//! odasına taşınır. Odaya kendiliğinden giren de koltuğa oturur, çıkan kalkar; ilan açılırken odada olanlar baştan
//! oturur ve aranan kişi sayısı bunlara eklenir (2 kişiyle açıp 3 kişi arayan 6 koltuklu lobi açar).
//!
//! Kapanma: kadro dolunca ilan hemen kapanmaz, sahibinden onay istenir (biri yalnız bir şey sormaya girmiş
//! olabilir). 5 dakikada yanıt gelmezse kapanır; biri çıkarsa arama kaldığı yerden sürer. Boş yer varken 30 dakika
//! kimse girip çıkmazsa "hâlâ arıyor musunuz?" diye sorulur, yanıt yoksa kapanır. Sahip sesten çıkınca da kapanır.
//! Kapanan kart 5 dakika sonra silinir. Aynı kişi dakikada bir ilan açabilir; onay için en çok 10 dakikada bir
//! seslenilir.

use super::{kur_kanali_mi, Bot, Durum, Is};
use serde_json::{json, Value};

const DK: i64 = 60 * 1000;
/// Boş yer varken: bu kadar süre kimse girip çıkmazsa sorulur.
pub const ARAMA_MS: i64 = 30 * DK;
/// Onay beklerken: yanıt gelmezse ilan kapanır.
pub const ONAY_MS: i64 = 5 * DK;
/// "Aramaya devam" denince.
const DEVAM_MS: i64 = 10 * DK;
const KAPALI_MS: i64 = 5 * DK;
const SESLENME_ARASI: i64 = 10 * DK;
const ILAN_ARASI: i64 = DK;
/// Panelin altında bu kadar mesaj birikince panel yeniden en alta konur.
const PANEL_ALTI: u32 = 6;
/// Karttaki lobi resminin dosya adı.
pub const LOBI_DOSYASI: &str = "lobi.png";
const YESIL: u64 = 0x46A758;
const SARI: u64 = 0xF5B841;
const GRI: u64 = 0x8B8D98;
const ALTIN: u64 = 0xE3C270;
/// Paneldeki hazır oyunlar.
const OYUNLAR: [&str; 14] = [
    "Counter-Strike 2",
    "Valorant",
    "League of Legends",
    "Fortnite",
    "PUBG",
    "GTA V",
    "Minecraft",
    "Rocket League",
    "Apex Legends",
    "EA SPORTS FC",
    "Dead by Daylight",
    "Rust",
    "Roblox",
    "Euro Truck Simulator 2",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onay {
    /// Kadro doldu.
    Dolu,
    /// Uzun süredir kimse girip çıkmadı.
    Sure,
}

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
    /// Sahip dışındaki koltuk sayısı (açılışta odada olanlar + aranan). Yoksa sınırsız.
    pub kapasite: Option<u64>,
    /// Sahibinden yanıt bekleniyor.
    pub onay: Option<Onay>,
    /// Sıradaki aşamanın zamanı: arıyorken soru, onay beklerken kapanış, kapalıyken kartın silinmesi.
    pub bitis: i64,
    /// Sahibe ses odasının sohbetinden en son ne zaman seslenildi.
    pub seslenis: i64,
    pub kapandi: bool,
}

impl Ilan {
    fn doldu(&self) -> bool {
        self.kapasite
            .is_some_and(|k| self.katilanlar.len() as u64 >= k)
    }

    /// Lobi koltukları: sahip, katılanlar, boş yerler (`None`). En çok 24.
    pub fn koltuklar(&self) -> Vec<Option<String>> {
        let mut v = vec![Some(self.sahip.clone())];
        v.extend(self.katilanlar.iter().cloned().map(Some));
        let bos = match self.kapasite {
            Some(k) => (k as usize).saturating_sub(self.katilanlar.len()),
            None if self.kapandi => 0,
            None => 1,
        };
        v.extend(std::iter::repeat_n(None, bos));
        v.truncate(24);
        v
    }
}

/// Discord'a kaydedilen eğik çizgi komutu.
pub fn komutlar() -> Value {
    json!([{
        "name": "lfg",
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

fn dugme(stil: u8, etiket: &str, simge: &str, id: String) -> Value {
    json!({ "type": 2, "style": stil, "label": etiket, "emoji": { "name": simge }, "custom_id": id })
}

/// Onay düğmeleri: kartta ve ses odasının sohbetinde aynı.
fn onay_dugmeleri(id: &str, neden: Onay) -> Value {
    let kapat = match neden {
        Onay::Dolu => "Kadro tamam, kapat",
        Onay::Sure => "Aramıyorum, kapat",
    };
    json!({ "type": 1, "components": [
        dugme(3, kapat, "✅", format!("lfg:x:{id}")),
        dugme(2, "Aramaya devam", "🔎", format!("lfg:d:{id}")),
    ] })
}

/// `#oyuncu-ara` kanalının en altındaki kalıcı panel.
pub fn panel() -> Value {
    let mut secenekler: Vec<Value> = OYUNLAR
        .iter()
        .map(|o| json!({ "label": o, "value": o }))
        .collect();
    secenekler.push(json!({ "label": "Başka bir oyun", "value": "-", "emoji": { "name": "✏️" } }));
    json!({
        "embeds": [{
            "title": "🎮 Oyuncu mu arıyorsunuz, efendim?",
            "color": ALTIN,
            "description": "**1.** Bir sesli kanala girin.\n**2.** Aşağıdan oyunu seçin, açılan iki soruyu yanıtlayın.\n**3.** İlanınız bu kanala düşer; koltuğa basan odanıza gelir.",
            "footer": { "text": "Kadro dolunca size sorar, onaylarsanız ilan kapanır." },
        }],
        "components": [
            { "type": 1, "components": [{ "type": 3, "custom_id": "lfg:oyun",
                "placeholder": "Hangi oyun?", "options": secenekler }] },
            { "type": 1, "components": [dugme(1, "Oyunu kendim yazacağım", "✏️", "lfg:yeni".into())] },
        ],
        "allowed_mentions": { "parse": [] },
    })
}

/// İlan soruları (pencere). Gönderilince kapanır, kanalda iz bırakmaz.
fn pencere(oyun: &str) -> Value {
    let alan = |id: &str, etiket: &str, ornek: &str, deger: &str, zorunlu: bool, en_cok: u32| {
        let mut a = json!({ "type": 4, "custom_id": id, "label": etiket, "style": 1,
            "placeholder": ornek, "required": zorunlu, "max_length": en_cok });
        if !deger.is_empty() {
            a["value"] = json!(deger);
        }
        json!({ "type": 1, "components": [a] })
    };
    json!({ "type": 9, "data": { "custom_id": "lfg:form", "title": "Oyuncu ara", "components": [
        alan("oyun", "Hangi oyun?", "ör. Counter-Strike 2", oyun, true, 60),
        alan("kisi", "Kaç kişi arıyorsunuz?", "1-20 arası; boş bırakırsanız sınırsız", "", false, 2),
        alan("not", "Not (isteğe bağlı)", "ör. mikrofon şart, Faceit 7+", "", false, 120),
    ] } })
}

/// Kartın mesaj gövdesi (gönderirken ve güncellerken aynı).
pub fn kart(id: &str, i: &Ilan) -> Value {
    let mut satir = vec![
        format!("**{}** oyuncu arıyor", i.sahip_ad),
        format!("🔊 <#{}>", i.ses),
    ];
    let n = i.katilanlar.len();
    match i.kapasite {
        Some(k) => satir.push(format!("👥 {}/{} kişi", n + 1, k + 1)),
        None => satir.push(format!("👥 {} kişi", n + 1)),
    }
    let mut adlar = vec![format!("<@{}> 👑", i.sahip)];
    adlar.extend(i.katilanlar.iter().map(|k| format!("<@{k}>")));
    satir.push(adlar.join(" · "));
    if let Some(not) = &i.not {
        satir.push(format!("📝 {not}"));
    }
    let bitis = i.bitis / 1000;
    let (baslik, renk, butonlar) = if i.kapandi {
        (format!("🎮 {} · kapandı", i.oyun), GRI, json!([]))
    } else if let Some(neden) = i.onay {
        satir.push(match neden {
            Onay::Dolu => format!("\n⏳ Kadro doldu. <@{}> onaylarsa ilan kapanır; yanıt gelmezse <t:{bitis}:R> kendiliğinden kapanır. Biri çıkarsa arama sürer.", i.sahip),
            Onay::Sure => format!("\n⏳ <@{}>, hâlâ arıyor musunuz? Yanıt gelmezse ilan <t:{bitis}:R> kapanır.", i.sahip),
        });
        let ad = if neden == Onay::Dolu {
            "kadro doldu"
        } else {
            "hâlâ arıyor musunuz?"
        };
        let mut satirlar = koltuk_dugmeleri(id, i);
        satirlar.push(onay_dugmeleri(id, neden));
        (format!("🎮 {} · {ad}", i.oyun), SARI, json!(satirlar))
    } else {
        let mut satirlar = koltuk_dugmeleri(id, i);
        satirlar.push(json!({ "type": 1, "components": [
            { "type": 2, "style": 2, "label": "İlanı kapat", "custom_id": format!("lfg:x:{id}") } ] }));
        (
            match i.kapasite.map(|k| k.saturating_sub(n as u64)) {
                Some(k) => format!("🎮 {} · {k} kişi aranıyor", i.oyun),
                None => format!("🎮 {} · oyuncu aranıyor", i.oyun),
            },
            YESIL,
            json!(satirlar),
        )
    };
    let mut gomulu = json!({ "title": baslik, "color": renk, "description": satir.join("\n"),
                             "image": { "url": format!("attachment://{LOBI_DOSYASI}") } });
    if !i.kapandi && !i.doldu() {
        gomulu["footer"] =
            json!({ "text": "Oturmak için boş yerin düğmesine basın ya da odaya girin." });
    }
    json!({ "embeds": [gomulu], "components": butonlar, "allowed_mentions": { "parse": [] },
            "attachments": [{ "id": 0, "filename": LOBI_DOSYASI }] })
}

/// Boş koltukların düğmeleri: resimdeki numarayla aynı. En çok iki sıra.
fn koltuk_dugmeleri(id: &str, i: &Ilan) -> Vec<Value> {
    let bos: Vec<Value> = i
        .koltuklar()
        .iter()
        .enumerate()
        .filter(|(_, k)| k.is_none())
        .take(10)
        .map(|(n, _)| {
            let ad = if i.kapasite.is_some() {
                format!("{}. yer", n + 1)
            } else {
                "Katıl".to_string()
            };
            dugme(3, &ad, "➕", format!("lfg:k:{id}:{n}"))
        })
        .collect();
    bos.chunks(5)
        .map(|s| json!({ "type": 1, "components": s }))
        .collect()
}

/// Sahibe ses odasının sohbetinden sorulan soru.
fn soru(id: &str, i: &Ilan) -> Option<Value> {
    let neden = i.onay?;
    let kart = i
        .mesaj
        .as_ref()
        .map(|m| {
            format!(
                " [İlan](https://discord.com/channels/{}/{}/{m})",
                i.sunucu, i.kanal
            )
        })
        .unwrap_or_default();
    let metin = match neden {
        Onay::Dolu => format!(
            "<@{}>, **{}** kadronuz doldu, efendim. İlanı kapatayım mı?{kart}",
            i.sahip, i.oyun
        ),
        Onay::Sure => format!(
            "<@{}>, **{}** için hâlâ oyuncu arıyor musunuz, efendim?{kart}",
            i.sahip, i.oyun
        ),
    };
    Some(
        json!({ "content": metin, "components": [onay_dugmeleri(id, neden)],
        "allowed_mentions": { "users": [i.sahip] } }),
    )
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

/// İlan soruları: oyun, kişi, not.
struct Istek {
    oyun: String,
    kisi: Option<u64>,
    not: Option<String>,
}

impl Istek {
    fn yeni(oyun: &str, kisi: Option<u64>, not: &str) -> Istek {
        let oyun = kisa(oyun, 60);
        let not = kisa(not, 120);
        Istek {
            oyun: if oyun.is_empty() { "Oyun".into() } else { oyun },
            kisi: kisi.map(|k| k.clamp(1, 20)),
            not: (!not.is_empty()).then_some(not),
        }
    }
}

impl Durum {
    pub(super) fn lfg_kanali(&self, sunucu: &str) -> Option<String> {
        self.kanallar
            .iter()
            .filter(|(_, k)| k.sunucu == sunucu && kanal_mi(&k.ad, k.tur))
            .map(|(id, _)| id.clone())
            .min()
    }

    fn kapat(&mut self, id: &str, simdi: i64) -> Option<Is> {
        let i = self.ilanlar.get_mut(id)?;
        if i.kapandi {
            return None;
        }
        i.kapandi = true;
        i.onay = None;
        i.bitis = simdi + KAPALI_MS;
        Some(Is::IlanGuncelle { id: id.to_string() })
    }

    /// Sahibine sorar: kart sarıya döner; uzun süredir seslenilmediyse odanın sohbetinden de etiketlenir.
    fn onaya_sun(&mut self, id: &str, neden: Onay, simdi: i64) -> Vec<Is> {
        let Some(i) = self.ilanlar.get_mut(id) else {
            return Vec::new();
        };
        i.onay = Some(neden);
        i.bitis = simdi + ONAY_MS;
        let mut v = vec![Is::IlanGuncelle { id: id.to_string() }];
        if simdi - i.seslenis >= SESLENME_ARASI {
            i.seslenis = simdi;
            v.push(Is::IlanSor { id: id.to_string() });
        }
        v
    }

    /// Koltuklar değişti: süre yenilenir; dolduysa onaya sunulur, yer açıldıysa arama sürer.
    fn koltuk_degisti(&mut self, id: &str, simdi: i64) -> Vec<Is> {
        let Some(i) = self.ilanlar.get_mut(id) else {
            return Vec::new();
        };
        if i.doldu() {
            if i.onay != Some(Onay::Dolu) {
                return self.onaya_sun(id, Onay::Dolu, simdi);
            }
        } else {
            i.onay = None;
            i.bitis = simdi + ARAMA_MS;
        }
        vec![Is::IlanGuncelle { id: id.to_string() }]
    }

    /// Kişi ilan açabilir mi: sesli kanalda mı, az önce açmamış mı. Sesli kanalını döndürür.
    fn ilan_izni(&self, g: &str, u: &str, simdi: i64) -> Result<String, String> {
        let Some(ses) = self.ses.get(&(g.to_string(), u.to_string())) else {
            let kur = self
                .kanallar
                .iter()
                .filter(|(_, k)| k.sunucu == g && kur_kanali_mi(k))
                .map(|(id, _)| id.clone())
                .min();
            return Err(match kur {
                Some(k) => format!("İlan için önce bir sesli kanala girin, efendim. Kendi odanız olsun isterseniz: <#{k}>"),
                None => "İlan için önce bir sesli kanala girin, efendim.".into(),
            });
        };
        let gecen = simdi - self.son_ilan.get(u).copied().unwrap_or(i64::MIN / 2);
        if gecen < ILAN_ARASI {
            let sn = (ILAN_ARASI - gecen).div_euclid(1000) + 1;
            return Err(format!(
                "Az önce ilan açtınız, efendim. {sn} saniye sonra yeniden deneyin."
            ));
        }
        Ok(ses.clone())
    }

    /// İlanı açar; `iid` ilanın kimliği olur.
    fn ilan_ac(&mut self, d: &Value, iid: &str, istek: Istek, simdi: i64) -> (Value, Vec<Is>) {
        let g = d["guild_id"].as_str().unwrap_or("");
        let uye = &d["member"];
        let u = uye["user"]["id"].as_str().unwrap_or("");
        let ses = match self.ilan_izni(g, u, simdi) {
            Ok(s) => s,
            Err(e) => return (gizli(&e), Vec::new()),
        };
        let kanal = self
            .lfg_kanali(g)
            .unwrap_or_else(|| d["channel_id"].as_str().unwrap_or("").to_string());
        // Kişi başı tek açık ilan.
        let eskiler: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| i.sahip == u && i.sunucu == g && !i.kapandi)
            .map(|(id, _)| id.clone())
            .collect();
        let mut isler: Vec<Is> = eskiler
            .iter()
            .filter_map(|id| self.kapat(id, simdi))
            .collect();
        let odadakiler = self.odadakiler(g, &ses, u);
        self.son_ilan.retain(|_, t| simdi - *t < ILAN_ARASI);
        self.son_ilan.insert(u.to_string(), simdi);
        self.ilanlar.insert(
            iid.to_string(),
            Ilan {
                sunucu: g.to_string(),
                sahip: u.to_string(),
                sahip_ad: uye_adi(uye, u),
                oyun: istek.oyun,
                kapasite: istek.kisi.map(|k| odadakiler.len() as u64 + k),
                kisi: istek.kisi,
                not: istek.not,
                ses,
                kanal: kanal.clone(),
                mesaj: None,
                katilanlar: odadakiler,
                onay: None,
                bitis: simdi + ARAMA_MS,
                seslenis: i64::MIN / 2,
                kapandi: false,
            },
        );
        isler.push(Is::IlanAc {
            id: iid.to_string(),
        });
        let cevap = gizli(&format!(
            "İlanınız açıldı: <#{kanal}>. Kadro dolunca size soracağım; sesten çıkarsanız ilan kapanır."
        ));
        (cevap, isler)
    }

    /// Eğik çizgi komutu, panel, soru penceresi ya da karttaki düğme.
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
        let cid = d["data"]["custom_id"].as_str().unwrap_or("");
        match d["type"].as_u64() {
            Some(2) if d["data"]["name"] == "lfg" => {
                let sec = |ad: &str| {
                    d["data"]["options"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|o| o["name"] == ad)
                        .map(|o| o["value"].clone())
                        .unwrap_or(Value::Null)
                };
                let istek = Istek::yeni(
                    sec("oyun").as_str().unwrap_or(""),
                    sec("kişi").as_u64(),
                    sec("not").as_str().unwrap_or(""),
                );
                let (c, mut isler) = self.ilan_ac(d, iid, istek, simdi);
                isler.insert(0, cevap(c));
                isler
            }
            Some(5) if cid == "lfg:form" => {
                let alan = |ad: &str| {
                    d["data"]["components"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|s| &s["components"][0])
                        .find(|a| a["custom_id"] == ad)
                        .and_then(|a| a["value"].as_str())
                        .unwrap_or("")
                        .trim()
                };
                let kisi = match alan("kisi") {
                    "" => None,
                    k => match k.parse::<u64>() {
                        Ok(n) if (1..=20).contains(&n) => Some(n),
                        _ => {
                            return vec![cevap(gizli(
                                "Kişi sayısı 1 ile 20 arasında bir sayı olmalı, efendim.",
                            ))]
                        }
                    },
                };
                let istek = Istek::yeni(alan("oyun"), kisi, alan("not"));
                let (c, mut isler) = self.ilan_ac(d, iid, istek, simdi);
                isler.insert(0, cevap(c));
                isler
            }
            Some(3) if cid == "lfg:yeni" || cid == "lfg:oyun" => {
                let oyun = d["data"]["values"][0]
                    .as_str()
                    .filter(|o| *o != "-")
                    .unwrap_or("");
                vec![cevap(match self.ilan_izni(g, u, simdi) {
                    Ok(_) => pencere(oyun),
                    Err(e) => gizli(&e),
                })]
            }
            Some(3) => {
                let mut p = cid.split(':');
                let (Some("lfg"), Some(eylem), Some(id)) = (p.next(), p.next(), p.next()) else {
                    return Vec::new();
                };
                let Some(i) = self.ilanlar.get(id).filter(|i| !i.kapandi).cloned() else {
                    return vec![cevap(gizli("Bu ilan kapandı, efendim."))];
                };
                // Ses odasının sohbetindeki soru yerinde değişir; kartta gizli yanıt verilir.
                let yanit = |m: &str| {
                    if d["message"]["id"].as_str() != i.mesaj.as_deref()
                        && d["message"]["id"].is_string()
                    {
                        cevap(json!({ "type": 7, "data": { "content": m, "components": [],
                            "allowed_mentions": { "parse": [] } } }))
                    } else {
                        cevap(gizli(m))
                    }
                };
                match eylem {
                    "x" | "d" => {
                        // İlanı açan ya da mesajları yönetebilen yetkili.
                        let izin = uye["permissions"]
                            .as_str()
                            .and_then(|p| p.parse::<u64>().ok())
                            .unwrap_or(0);
                        if u != i.sahip && izin & ((1 << 3) | (1 << 13)) == 0 {
                            return vec![cevap(gizli(
                                "Buna yalnız ilanı açan kişi karar verebilir, efendim.",
                            ))];
                        }
                        if eylem == "x" {
                            let mut isler = vec![yanit("✅ İlan kapatıldı. İyi oyunlar, efendim.")];
                            isler.extend(self.kapat(id, simdi));
                            return isler;
                        }
                        if let Some(i) = self.ilanlar.get_mut(id) {
                            i.onay = None;
                            i.bitis = simdi + if i.doldu() { DEVAM_MS } else { ARAMA_MS };
                        }
                        vec![
                            yanit("🔎 Aramaya devam, efendim."),
                            Is::IlanGuncelle { id: id.to_string() },
                        ]
                    }
                    "k" => {
                        let ses = self.ses.get(&(g.to_string(), u.to_string())).cloned();
                        if u == i.sahip {
                            return vec![cevap(gizli("Bu sizin ilanınız, efendim. 🙂"))];
                        }
                        if ses.as_deref() == Some(i.ses.as_str()) {
                            return vec![cevap(gizli("Zaten odadasınız, efendim."))];
                        }
                        if i.doldu() {
                            return vec![cevap(gizli(
                                "Kadro doldu, efendim. Biri çıkarsa yer açılır.",
                            ))];
                        }
                        if ses.is_none() {
                            // Discord, sesli kanalda olmayan birini taşımaya izin vermez.
                            return vec![cevap(gizli(&format!(
                                "Odaya girmek için buna basın, koltuğunuz kendiliğinden ayrılır: <#{}>",
                                i.ses
                            )))];
                        }
                        if let Some(i) = self.ilanlar.get_mut(id) {
                            if !i.katilanlar.iter().any(|k| k == u) {
                                i.katilanlar.push(u.to_string());
                            }
                        }
                        let mut isler = vec![
                            cevap(gizli(&format!(
                                "Buyurun efendim, odaya alıyorum: <#{}>",
                                i.ses
                            ))),
                            Is::Tasi {
                                sunucu: g.to_string(),
                                kullanici: u.to_string(),
                                kanal: i.ses.clone(),
                            },
                        ];
                        isler.extend(self.koltuk_degisti(id, simdi));
                        isler
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// Bir ses odasındaki kişiler (sahip ve bot hariç), sıralı.
    fn odadakiler(&self, g: &str, oda: &str, sahip: &str) -> Vec<String> {
        let mut v: Vec<String> = self
            .ses
            .iter()
            .filter(|((s, k), c)| s == g && c.as_str() == oda && k != sahip && !self.muzisyen_mi(k))
            .map(|((_, k), _)| k.clone())
            .collect();
        v.sort();
        v
    }

    /// İlan sahibi sesten çıkınca ilan kapanır; başka odaya geçerse kart yeni odayı ve oradakileri gösterir.
    /// Başkası ilanın odasına girince koltuğa oturur (yer varsa), çıkınca kalkar.
    pub(super) fn lfg_ses(
        &mut self,
        g: &str,
        u: &str,
        yeni: Option<&str>,
        bot: bool,
        simdi: i64,
    ) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| i.sunucu == g && !i.kapandi)
            .map(|(id, _)| id.clone())
            .collect();
        let mut isler = Vec::new();
        for id in ids {
            let Some(i) = self.ilanlar.get(&id).cloned() else {
                continue;
            };
            if i.sahip == u {
                match yeni {
                    None => isler.extend(self.kapat(&id, simdi)),
                    Some(c) if i.ses != c => {
                        let oradakiler = self.odadakiler(g, c, u);
                        if let Some(i) = self.ilanlar.get_mut(&id) {
                            i.ses = c.to_string();
                            i.katilanlar = oradakiler;
                        }
                        isler.extend(self.koltuk_degisti(&id, simdi));
                    }
                    Some(_) => {}
                }
                continue;
            }
            if bot {
                continue;
            }
            let oturuyor = i.katilanlar.iter().any(|k| k == u);
            if yeni == Some(i.ses.as_str()) && !oturuyor && !i.doldu() {
                if let Some(i) = self.ilanlar.get_mut(&id) {
                    i.katilanlar.push(u.to_string());
                }
                isler.extend(self.koltuk_degisti(&id, simdi));
            } else if yeni != Some(i.ses.as_str()) && oturuyor {
                // Kalkanın yerine, odada ayakta bekleyen varsa o oturur.
                let bekleyen = self
                    .odadakiler(g, &i.ses, &i.sahip)
                    .into_iter()
                    .find(|k| !i.katilanlar.contains(k));
                if let Some(i) = self.ilanlar.get_mut(&id) {
                    i.katilanlar.retain(|k| k != u);
                    i.katilanlar.extend(bekleyen);
                }
                isler.extend(self.koltuk_degisti(&id, simdi));
            }
        }
        isler
    }

    /// Silinen ses kanalındaki ilanlar kapanır.
    pub(super) fn lfg_kanal_silindi(&mut self, kanal: &str, simdi: i64) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| i.ses == kanal)
            .map(|(id, _)| id.clone())
            .collect();
        ids.iter().filter_map(|id| self.kapat(id, simdi)).collect()
    }

    /// Zamanı gelen ilanlar: arayana sorulur, yanıtsız kalan kapanır, kapananın kartı silinir.
    pub(super) fn lfg_suresi_dolan(&mut self, simdi: i64) -> Vec<Is> {
        let ids: Vec<String> = self
            .ilanlar
            .iter()
            .filter(|(_, i)| simdi >= i.bitis)
            .map(|(id, _)| id.clone())
            .collect();
        let mut isler = Vec::new();
        for id in ids {
            let Some((kapandi, onay, doldu)) = self
                .ilanlar
                .get(&id)
                .map(|i| (i.kapandi, i.onay, i.doldu()))
            else {
                continue;
            };
            if kapandi {
                isler.push(Is::IlanSil { id });
            } else if onay.is_some() {
                isler.extend(self.kapat(&id, simdi));
            } else {
                let neden = if doldu { Onay::Dolu } else { Onay::Sure };
                isler.extend(self.onaya_sun(&id, neden, simdi));
            }
        }
        isler
    }

    /// Kanalda konuşulunca panel yukarıda kalmasın: birkaç mesajda bir yeniden en alta konur.
    pub(super) fn lfg_mesaj(&mut self, d: &Value) -> Option<Is> {
        if d["author"]["id"].as_str() == Some(self.kendi_id.as_str()) {
            return None;
        }
        let (g, c) = (d["guild_id"].as_str()?, d["channel_id"].as_str()?);
        let k = self.kanallar.get(c)?;
        if !kanal_mi(&k.ad, k.tur) || self.lfg_kanali(g).as_deref() != Some(c) {
            return None;
        }
        let n = self.panel_alti.entry(c.to_string()).or_insert(0);
        *n += 1;
        if *n < PANEL_ALTI {
            return None;
        }
        *n = 0;
        Some(Is::LfgPaneli {
            sunucu: g.to_string(),
        })
    }
}

impl Bot {
    /// Sahibe ses odasının kendi sohbetinden sorar.
    pub(super) fn ilan_sor(&self, id: &str) {
        let Some(i) = self.durum().ilanlar.get(id).cloned() else {
            return;
        };
        let Some(govde) = soru(id, &i) else { return };
        let yol = format!("/channels/{}/messages", i.ses);
        if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
            // Kartın kendisinde de düğmeler var.
            eprintln!("[bot] Oda sohbetinden sorulamadı: {e}");
        }
    }

    pub(super) fn ilan_sil(&self, id: &str) {
        let i = self.durum().ilanlar.remove(id);
        if let Some((kanal, m)) = i.and_then(|i| i.mesaj.map(|m| (i.kanal, m))) {
            self.kart_sil(&kanal, &m);
        }
    }

    pub(super) fn kart_sil(&self, kanal: &str, mesaj: &str) {
        let yol = format!("/channels/{kanal}/messages/{mesaj}");
        match self.rest.iste("DELETE", &yol, None) {
            Ok(_) => {}
            Err(e) if e.starts_with("HTTP 404") => {}
            Err(e) => eprintln!("[bot] Kapanan ilan kartı silinemedi: {e}"),
        }
        let _ = self
            .s
            .db()
            .0
            .execute("DELETE FROM bot_ilanlar WHERE mesaj = ?1", [mesaj]);
    }

    /// Oyuncu arama paneli kanalın en altında durur. `yenile`: eskisi silinip yeniden konur; değilse yalnız
    /// yoksa konur ya da yazısı güncellenir.
    pub(super) fn lfg_paneli(&self, sunucu: &str, yenile: bool) {
        let Some(kanal) = self.durum().lfg_kanali(sunucu) else {
            return;
        };
        let eski: Option<(String, String)> = self
            .s
            .db()
            .0
            .query_row(
                "SELECT kanal, mesaj FROM bot_lfg_panel WHERE sunucu = ?1",
                [sunucu],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        if let Some((k, m)) = &eski {
            let yol = format!("/channels/{k}/messages/{m}");
            if !yenile && *k == kanal && self.rest.iste("PATCH", &yol, Some(&panel())).is_ok() {
                return;
            }
            let _ = self.rest.iste("DELETE", &yol, None);
        }
        match self.rest.iste(
            "POST",
            &format!("/channels/{kanal}/messages"),
            Some(&panel()),
        ) {
            Ok(v) => {
                if let Some(m) = v["id"].as_str() {
                    let _ = self.s.db().0.execute(
                        "INSERT OR REPLACE INTO bot_lfg_panel (sunucu, kanal, mesaj) VALUES (?1, ?2, ?3)",
                        [sunucu, &kanal, m],
                    );
                }
            }
            Err(e) => eprintln!("[bot] Oyuncu arama paneli konamadı: {e}"),
        }
    }
}

/// Panelin yeri: `bot_lfg_panel` tablosu.
pub const TABLO: &str = "CREATE TABLE IF NOT EXISTS bot_lfg_panel (
    sunucu TEXT PRIMARY KEY, kanal TEXT NOT NULL, mesaj TEXT NOT NULL);";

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
                "data": { "name": "lfg", "options": [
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
        assert!(icerik(&isler[0]).contains("önce bir sesli kanala girin"));
        assert!(d.ilanlar.is_empty());
    }

    fn ses(u: &str, c: Value) -> Value {
        json!({ "guild_id": "g", "user_id": u, "channel_id": c, "member": { "user": {} } })
    }

    fn guncel() -> Is {
        Is::IlanGuncelle { id: "i1".into() }
    }

    #[test]
    fn ilan_ac_otur_dol_onayla() {
        let mut d = durum();
        let isler = d.etkilesim(&komut("sahip"), 0);
        assert!(icerik(&isler[0]).contains("<#lfg>"));
        assert_eq!(isler[1], Is::IlanAc { id: "i1".into() });
        let i = &d.ilanlar["i1"];
        assert_eq!(
            (i.oyun.as_str(), i.kisi, i.ses.as_str()),
            ("CS2", Some(1), "s1")
        );
        let k = kart("i1", i);
        assert_eq!(
            k["components"][0]["components"][0]["custom_id"],
            "lfg:k:i1:1"
        );
        assert_eq!(k["components"][0]["components"][0]["label"], "2. yer");
        // Seste olmayan biri: yönlendirme yanıtı, taşıma yok.
        let isler = d.etkilesim(&dugme("c", "lfg:k:i1:1"), 1);
        assert_eq!(isler.len(), 1);
        assert!(icerik(&isler[0]).contains("<#s1>"));
        // Seste olan biri: yanıt + taşıma; kadro doldu, onaya sunuldu.
        let isler = d.etkilesim(&dugme("b", "lfg:k:i1:1"), 1);
        assert_eq!(
            isler[1],
            Is::Tasi {
                sunucu: "g".into(),
                kullanici: "b".into(),
                kanal: "s1".into()
            }
        );
        assert_eq!(isler[2..], [guncel(), Is::IlanSor { id: "i1".into() }]);
        assert_eq!(d.ilanlar["i1"].onay, Some(Onay::Dolu));
        let k = kart("i1", &d.ilanlar["i1"]);
        assert!(k["embeds"][0]["title"].as_str().unwrap().ends_with("doldu"));
        assert_eq!(k["components"].as_array().unwrap().len(), 1);
        assert_eq!(k["components"][0]["components"][1]["custom_id"], "lfg:d:i1");
        // Başkası karar veremez, sahip onaylar.
        assert!(icerik(&d.etkilesim(&dugme("b", "lfg:x:i1"), 2)[0]).contains("yalnız ilanı açan"));
        let isler = d.etkilesim(&dugme("sahip", "lfg:x:i1"), 2);
        assert_eq!(isler[1], guncel());
        assert_eq!(kart("i1", &d.ilanlar["i1"])["components"], json!([]));
        assert!(icerik(&d.etkilesim(&dugme("b", "lfg:k:i1:1"), 3)[0]).contains("kapandı"));
        // Kapanan kart 5 dakika sonra silinir.
        assert!(d.lfg_suresi_dolan(2 + KAPALI_MS - 1).is_empty());
        assert_eq!(
            d.lfg_suresi_dolan(2 + KAPALI_MS),
            [Is::IlanSil { id: "i1".into() }]
        );
    }

    #[test]
    fn soru_soran_cikinca_arama_surer() {
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        d.ses.insert(("g".into(), "c".into()), "s1".into());
        let isler = d.lfg_ses("g", "c", Some("s1"), false, 1000);
        assert_eq!(isler, [guncel(), Is::IlanSor { id: "i1".into() }]);
        assert_eq!(d.ilanlar["i1"].bitis, 1000 + ONAY_MS);
        // Çıktı: yer açıldı, süre yenilendi.
        d.ses.remove(&("g".to_string(), "c".to_string()));
        assert_eq!(d.lfg_ses("g", "c", None, false, 2000), [guncel()]);
        assert_eq!(d.ilanlar["i1"].onay, None);
        assert_eq!(d.ilanlar["i1"].bitis, 2000 + ARAMA_MS);
        // Yeniden doldu: kart sorar ama sahibine 10 dakikada bir seslenilir.
        assert_eq!(d.lfg_ses("g", "c", Some("s1"), false, 3000), [guncel()]);
        // "Aramaya devam": 10 dakika sonra yeniden sorulur, yanıt yoksa kapanır.
        d.etkilesim(&dugme("sahip", "lfg:d:i1"), 4000);
        assert_eq!(d.ilanlar["i1"].onay, None);
        assert_eq!(d.lfg_suresi_dolan(4000 + DEVAM_MS).len(), 2);
        assert_eq!(d.lfg_suresi_dolan(4000 + DEVAM_MS + ONAY_MS), [guncel()]);
        assert!(d.ilanlar["i1"].kapandi);
    }

    #[test]
    fn panelden_pencereyle_acilir() {
        let mut d = durum();
        let mut sec = dugme("sahip", "lfg:oyun");
        sec["data"]["values"] = json!(["Valorant"]);
        let Is::Cevap { govde, .. } = &d.etkilesim(&sec, 0)[0] else {
            panic!()
        };
        assert_eq!(govde["type"], 9);
        assert_eq!(
            govde["data"]["components"][0]["components"][0]["value"],
            "Valorant"
        );
        assert!(icerik(&d.etkilesim(&dugme("yok", "lfg:yeni"), 0)[0]).contains("sesli kanala"));
        let form = |kisi: &str| {
            json!({ "id": "i1", "token": "t", "type": 5, "guild_id": "g", "channel_id": "lfg",
                "member": { "user": { "id": "sahip", "username": "m" }, "permissions": "0" },
                "data": { "custom_id": "lfg:form", "components": [
                    { "components": [{ "custom_id": "oyun", "value": "Valorant" }] },
                    { "components": [{ "custom_id": "kisi", "value": kisi }] },
                    { "components": [{ "custom_id": "not", "value": "" }] } ] } })
        };
        assert!(icerik(&d.etkilesim(&form("çok"), 0)[0]).contains("1 ile 20"));
        assert_eq!(d.etkilesim(&form("4"), 0).len(), 2);
        assert_eq!(d.ilanlar["i1"].kapasite, Some(4));
        assert_eq!(d.ilanlar["i1"].not, None);
        // Dakikada bir ilan.
        assert!(icerik(&d.etkilesim(&form("4"), 5000)[0]).contains("saniye sonra"));
        assert!(panel()["components"][0]["components"][0]["options"]
            .as_array()
            .is_some_and(|o| o.len() <= 25));
    }

    #[test]
    fn sahip_sesten_cikinca_ya_da_sure_dolunca_kapanir() {
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        // Başka odaya geçti: oradaki "b" koltuğa oturur, kadro dolar.
        let isler = d.isle("VOICE_STATE_UPDATE", &ses("sahip", json!("s2")));
        assert_eq!(isler[0], guncel());
        assert_eq!(d.ilanlar["i1"].ses, "s2");
        assert_eq!(d.ilanlar["i1"].katilanlar, ["b"]);
        d.isle("VOICE_STATE_UPDATE", &ses("b", json!(null)));
        assert!(d.ilanlar["i1"].katilanlar.is_empty());
        d.isle("VOICE_STATE_UPDATE", &ses("c", json!("s2")));
        assert_eq!(
            d.ilanlar["i1"].koltuklar(),
            [Some("sahip".to_string()), Some("c".to_string())]
        );
        // Dolu odaya giren ayakta kalır, biri kalkınca oturur.
        d.isle("VOICE_STATE_UPDATE", &ses("e", json!("s2")));
        d.isle("VOICE_STATE_UPDATE", &ses("c", json!(null)));
        assert_eq!(d.ilanlar["i1"].katilanlar, ["e"]);
        // Uzun süre hareket yok: sorulur, yanıt yoksa kapanır.
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        assert!(d.lfg_suresi_dolan(ARAMA_MS - 1).is_empty());
        assert_eq!(d.lfg_suresi_dolan(ARAMA_MS).len(), 2);
        assert_eq!(d.ilanlar["i1"].onay, Some(Onay::Sure));
        assert_eq!(d.lfg_suresi_dolan(ARAMA_MS + ONAY_MS), [guncel()]);
        // Yeni ilan açınca eskisi kapanır (kişi başı tek ilan).
        let mut d = durum();
        d.etkilesim(&komut("sahip"), 0);
        let mut k2 = komut("sahip");
        k2["id"] = json!("i9");
        assert!(d.etkilesim(&k2, ILAN_ARASI).contains(&guncel()));
        let isler = d.isle("VOICE_STATE_UPDATE", &ses("sahip", json!(null)));
        assert_eq!(isler, vec![Is::IlanGuncelle { id: "i9".into() }]);
    }
}
