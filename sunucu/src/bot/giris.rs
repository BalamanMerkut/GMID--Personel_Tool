// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sunucuya ilk giriş: Discord'un kendi ekranları. Yeni gelen önce kuralları onaylar, sonra ilgi alanlarını seçer
//! (rolleri kendiliğinden gelir), ardından sunucuyu görür. `#hoş-geldin` paneli sonradan değiştirmek içindir.
//!
//! Bot yeni sürümle bir kez kendisi kurar, sonra `/kur giriş`; kurallar `/kur kurallar` penceresinden değişir.
//!
//! 1. `#kurallar` (yoksa açılır, kurallar yazılır; kullanıcının kendi yazdığına dokunulmaz)
//! 2. Topluluk özelliği (Discord bu ekranları yalnız topluluk sunucularında açıyor)
//! 3. Kural onayı ekranı. Bu uç Discord'un belgelerinde yok: çalışmazsa onay, ilk zorunlu soru olarak sorulur
//! 4. İlgi alanı sorusu; herkese açık kanalların hepsi yeni gelene açık kalır

use super::destek::form_degeri;
use super::lfg::gizli;
use super::{karsilama, Bot, BOT};
use serde_json::{json, Value};
use std::collections::HashSet;

const VARSAYILAN: [&str; 8] = [
    "Herkese saygılı ol: hakaret, kavga, ırkçılık ve nefret söylemi yok.",
    "Taciz, tehdit ve başkasının kişisel bilgisini paylaşmak yasak.",
    "Spam, reklam ve izinsiz davet bağlantısı atma.",
    "Hile, zararlı dosya ve şüpheli bağlantı paylaşma.",
    "+18, şiddet içeren ve rahatsız edici içerik yok.",
    "Konuları kendi kanalında konuş; film ve dizi sürprizlerini gizleyerek yaz.",
    "Sesli odalarda birbirinizin sözünü kesme, bağırma, rahatsız edici ses açma.",
    "Yetkililerin uyarısına uy; bir sorunun varsa destek kanalından yaz.",
];
/// Discord sınırı: en çok 16 madde, madde başına 300 harf.
const EN_COK_KURAL: usize = 16;

const ONAY_SORUSU: &str = "Sunucu kurallarını okudun mu?";
const ILGI_SORUSU: &str = "Neyle ilgileniyorsun?";

/// İlgi alanlarının giriş ekranındaki açıklaması (`karsilama::ROLLER` sırasıyla).
const ACIKLAMA: [&str; 8] = [
    "CS2, Valorant ve benzerleri",
    "Rust, Valheim, Minecraft, Unturned",
    "Uzun yolculuklar, görevler, loncalar",
    "Kurmak, yönetmek, fethetmek",
    "Dereceli maçlar ve turnuvalar",
    "Süper Lig, maç bildirimleri, FC",
    "Film geceleri ve öneriler",
    "Dinleme odaları ve şarkı önerileri",
];

/// Metinden kural maddeleri: boş satırlar ve baştaki "1." / "-" atılır.
fn kural_oku(metin: &str) -> Vec<String> {
    metin
        .lines()
        .map(|s| {
            let s = s.trim();
            let rakamsiz = s.trim_start_matches(|c: char| c.is_ascii_digit());
            let s = if rakamsiz.len() < s.len() && rakamsiz.starts_with(['.', ')', '-']) {
                &rakamsiz[1..]
            } else {
                s.trim_start_matches(['-', '•', '*'])
            };
            s.trim().chars().take(300).collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .take(EN_COK_KURAL)
        .collect()
}

fn kural_mesaji(k: &[String]) -> Value {
    let v: String = k
        .iter()
        .enumerate()
        .map(|(i, x)| format!("**{}.** {x}\n\n", i + 1))
        .collect();
    json!({
        "embeds": [{ "title": "📜 Malikânenin kuralları", "color": 0xE3C270,
            "description": v.chars().take(4000).collect::<String>(),
            "footer": { "text": "Sunucuya katılan herkes bu kuralları onaylamış sayılır." } }],
        "allowed_mentions": { "parse": [] },
    })
}

fn kural_formu(k: &[String]) -> Value {
    let deger: String = k.join("\n").chars().take(4000).collect();
    json!({ "type": 9, "data": { "custom_id": "giris:kurallar", "title": "Sunucu kuralları", "components": [
        { "type": 1, "components": [{ "type": 4, "custom_id": "kurallar", "style": 2, "required": true,
            "label": "Her satır bir kural (en çok 16)", "min_length": 3, "max_length": 4000, "value": deger }] } ] } })
}

/// Kurallar formunun yanıtı mı?
pub fn form_mu(d: &Value) -> bool {
    d["type"] == 5 && d["data"]["custom_id"] == "giris:kurallar"
}

/// Herkes bu kanalı görebiliyor mu, yazabiliyor mu?
fn herkese(c: &Value, g: &str, taban: u64) -> (bool, bool) {
    let sayi = |v: &Value| v.as_str().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let izin = c["permission_overwrites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"] == g)
        .map_or(taban, |o| (taban & !sayi(&o["deny"])) | sayi(&o["allow"]));
    let gorur = izin & (1 << 10) != 0;
    (gorur, gorur && izin & (1 << 11) != 0)
}

/// Kayıtlı soru, geri gönderilecek biçimde (emoji nesnesi ayrı alanlara açılır).
fn soru_aynen(p: &Value) -> Value {
    let mut p = p.clone();
    for o in p["options"].as_array_mut().into_iter().flatten() {
        let e = o["emoji"].clone();
        if let Some(m) = o.as_object_mut() {
            m.remove("emoji");
            m.insert("emoji_id".into(), e["id"].clone());
            m.insert("emoji_name".into(), e["name"].clone());
            m.insert(
                "emoji_animated".into(),
                json!(e["animated"].as_bool().unwrap_or(false)),
            );
        }
    }
    p
}

/// Bizim sorularımız. `kimlik`: yeni kimlik üretir (Discord yeni soruda da kimlik istiyor).
fn sorular(
    eski: &[Value],
    onay_kanali: Option<&str>,
    roller: &[Option<String>],
    kimlik: &mut dyn FnMut() -> String,
) -> Vec<Value> {
    // Aynı sorunun kimliği korunur: önceden seçenlerin seçimi kaybolmasın.
    let bul = |baslik: &str| eski.iter().find(|p| p["title"] == baslik);
    let mut soru = |baslik: &str, tek: bool, zorunlu: bool, mut secenekler: Vec<Value>| {
        let e = bul(baslik);
        for s in &mut secenekler {
            let onceki = e
                .and_then(|e| e["options"].as_array())
                .and_then(|o| o.iter().find(|o| o["title"] == s["title"]))
                .and_then(|o| o["id"].as_str().map(String::from));
            s["id"] = json!(onceki.unwrap_or_else(&mut *kimlik));
        }
        let id = e
            .and_then(|e| e["id"].as_str().map(String::from))
            .unwrap_or_else(&mut *kimlik);
        json!({ "id": id, "type": 0, "title": baslik, "single_select": tek, "required": zorunlu,
            "in_onboarding": true, "options": secenekler })
    };
    let mut v = Vec::new();
    if let Some(k) = onay_kanali {
        v.push(soru(
            ONAY_SORUSU,
            true,
            true,
            vec![
                json!({ "title": "Okudum, onaylıyorum", "emoji_name": "✅",
                "description": "Kurallar kanalındaki maddelere uyacağım", "channel_ids": [k], "role_ids": [] }),
            ],
        ));
    }
    let ilgi: Vec<Value> = karsilama::ROLLER
        .iter()
        .zip(ACIKLAMA)
        .zip(roller)
        .filter_map(|(((ad, emoji, _), aciklama), rol)| {
            rol.as_ref().map(|r| {
                json!({ "title": ad, "emoji_name": emoji, "description": aciklama,
                    "role_ids": [r], "channel_ids": [] })
            })
        })
        .collect();
    if !ilgi.is_empty() {
        v.push(soru(ILGI_SORUSU, false, false, ilgi));
    }
    v
}

#[derive(Debug, PartialEq)]
enum Hal {
    Acik,
    /// İlgi alanı sorumuz duruyor ama ekran kapalı: yönetici kapatmış.
    Kapatilmis,
    Yok,
}

fn giris_hali(d: &Value) -> Hal {
    let bizim = d["prompts"]
        .as_array()
        .is_some_and(|p| p.iter().any(|p| p["title"] == ILGI_SORUSU));
    match (bizim, d["enabled"] == true) {
        (true, true) => Hal::Acik,
        (true, false) => Hal::Kapatilmis,
        _ => Hal::Yok,
    }
}

fn ozellik(g: &Value, ad: &str) -> bool {
    g["features"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == ad))
}

impl Bot {
    pub(super) fn plan_kanali(&self, g: &str, ad: &str) -> Option<String> {
        self.durum()
            .plan(g)
            .iter()
            .find(|o| o.ad == ad)
            .and_then(|o| o.kanallar.first().cloned())
    }

    fn kayitli_kurallar(&self, g: &str) -> Option<Vec<String>> {
        let v = self.s.db().ayar_oku(&format!("kurallar:{g}"))?;
        serde_json::from_str::<Vec<String>>(&v)
            .ok()
            .filter(|k| !k.is_empty())
    }

    /// Geçerli kurallar; kanal boşsa ya da kurallar pencereden yazıldıysa kanala da konur.
    fn kurallari_koy(&self, g: &str, kanal: &str) -> Result<Vec<String>, String> {
        if let Some(k) = self.kayitli_kurallar(g) {
            self.kalici_kart(kanal, "kurallar-karti", &kural_mesaji(&k));
            return Ok(k);
        }
        let v = self
            .rest
            .iste("GET", &format!("/channels/{kanal}/messages?limit=20"), None)?;
        let ben = self.durum().kendi_id.clone();
        let mut baskasi: Vec<&Value> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["author"]["id"] != json!(ben))
            .collect();
        if baskasi.is_empty() {
            let k: Vec<String> = VARSAYILAN.iter().map(|x| x.to_string()).collect();
            self.kalici_kart(kanal, "kurallar-karti", &kural_mesaji(&k));
            return Ok(k);
        }
        // Kullanıcının kendi kuralları: kanala dokunulmaz, onay ekranında onlar yazar.
        baskasi.reverse();
        let metin: Vec<String> = baskasi
            .iter()
            .flat_map(|m| {
                [
                    m["content"].as_str().unwrap_or("").to_string(),
                    m["embeds"][0]["description"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                ]
            })
            .collect();
        let k = kural_oku(&metin.join("\n"));
        Ok(if k.is_empty() {
            vec!["Kurallar kanalındaki maddeleri okudum, uyacağım.".into()]
        } else {
            k
        })
    }

    /// Topluluk özelliği kapalıysa açar.
    fn topluluk_ac(&self, g: &str, sunucu: &Value, kurallar: &str) -> Result<bool, String> {
        if ozellik(sunucu, "COMMUNITY") {
            return Ok(false);
        }
        let yetkili = self.yetkili_kanali(g).ok_or("yetkili kanalı yok")?;
        let mut ozellikler = sunucu["features"].as_array().cloned().unwrap_or_default();
        ozellikler.push(json!("COMMUNITY"));
        // Discord'un şartları: onaylı e-posta, medya taraması, kurallar ve yönetici kanalı.
        let govde = json!({
            "features": ozellikler,
            "rules_channel_id": kurallar,
            "public_updates_channel_id": yetkili,
            "verification_level": sunucu["verification_level"].as_u64().unwrap_or(0).max(1),
            "explicit_content_filter": 2,
            "default_message_notifications": 1,
            "preferred_locale": "tr",
        });
        self.rest
            .iste("PATCH", &format!("/guilds/{g}"), Some(&govde))?;
        Ok(true)
    }

    /// Discord'un "kuralları okudum, onaylıyorum" ekranı. Dönüş: gerçekten açıldı mı.
    fn kural_onayi(&self, g: &str, kurallar: &[String]) -> bool {
        let yol = format!("/guilds/{g}/member-verification");
        let eski = self.rest.iste("GET", &yol, None).unwrap_or(Value::Null);
        let mut alanlar = vec![json!({ "field_type": "TERMS", "required": true,
            "label": "Sunucu kurallarını oku ve onayla", "values": kurallar })];
        // Yöneticinin eklediği başka sorular kalır.
        alanlar.extend(
            eski["form_fields"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|f| f["field_type"] != "TERMS")
                .cloned(),
        );
        // İstemci dizi, eski belge "yazıya çevrilmiş dizi" diyor: ikisi de denenir.
        for f in [json!(alanlar), json!(json!(alanlar).to_string())] {
            let mut govde = json!({ "enabled": true, "form_fields": f });
            if eski["version"].is_string() {
                govde["version"] = eski["version"].clone();
            }
            match self.rest.iste("PATCH", &yol, Some(&govde)) {
                Ok(_) => break,
                Err(e) => eprintln!("[bot] Kural onayı ekranı açılamadı: {e}"),
            }
        }
        // Belgesiz uç: "tamam" demesine güvenilmez, sunucuda açık mı diye bakılır.
        self.rest
            .iste("GET", &format!("/guilds/{g}"), None)
            .is_ok_and(|s| ozellik(&s, "MEMBER_VERIFICATION_GATE_ENABLED"))
    }

    fn sorulari_kur(
        &self,
        g: &str,
        onay_kanali: Option<&str>,
        zorla: bool,
    ) -> Result<bool, String> {
        let yol = format!("/guilds/{g}/onboarding");
        let eski = self.rest.iste("GET", &yol, None)?;
        let hepsi = eski["prompts"].as_array().cloned().unwrap_or_default();
        let bizim = |p: &Value| p["title"] == ONAY_SORUSU || p["title"] == ILGI_SORUSU;
        let baskasi: Vec<Value> = hepsi.iter().filter(|p| !bizim(p)).map(soru_aynen).collect();
        if !zorla && eski["enabled"] == true && !baskasi.is_empty() && !hepsi.iter().any(bizim) {
            return Ok(false);
        }
        let roller: Vec<Option<String>> = (0..karsilama::ROLLER.len())
            .map(|i| self.ilgi_rolu(g, i))
            .collect();
        let mut son = (crate::db::simdi() as u64).saturating_sub(1_420_070_400_000) << 22;
        let mut kimlik = || {
            son += 1;
            son.to_string()
        };
        let mut yeni = sorular(&hepsi, onay_kanali, &roller, &mut kimlik);
        yeni.extend(baskasi);

        let kanallar = self
            .rest
            .iste("GET", &format!("/guilds/{g}/channels"), None)?;
        let rol = self.rest.iste("GET", &format!("/guilds/{g}/roles"), None)?;
        let taban = rol
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["id"] == g)
            .and_then(|r| r["permissions"].as_str()?.parse().ok())
            .unwrap_or(0);
        let acik = |turler: &[u64]| -> Vec<(String, bool)> {
            kanallar
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c["type"].as_u64().is_some_and(|t| turler.contains(&t)))
                .filter_map(|c| {
                    let (gorur, yazar) = herkese(c, g, taban);
                    gorur.then(|| (c["id"].as_str().unwrap_or("").to_string(), yazar))
                })
                .collect()
        };
        // Varsayılan olmayan kanal yeni gelenin listesinde görünmez: herkese açık olanların hepsi eklenir.
        // Kategoriler de eklenir ki sonradan açılan kanallar görünsün; Discord kabul etmezse yalnız kanallar.
        let yazi = acik(&[0, 5, 15]);
        let yazilan = yazi.iter().filter(|(_, y)| *y).count();
        if yazi.len() < 7 || yazilan < 5 {
            return Err(format!(
                "Discord en az 7 açık kanal istiyor, 5'ine herkes yazabilmeli (şu an {} açık, {yazilan} yazılabilir). `/kur yap` eksikleri kurar",
                yazi.len()
            ));
        }
        let idler = |v: Vec<(String, bool)>| v.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        let onceki: Vec<String> = eski["default_channel_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        let mut son_hata = String::new();
        for v in [idler(acik(&[0, 2, 4, 5, 13, 15])), idler(yazi)] {
            let mut gorulen = HashSet::new();
            let varsayilan: Vec<&String> = v
                .iter()
                .chain(&onceki)
                .filter(|x| gorulen.insert(x.as_str()))
                .collect();
            let govde = json!({ "prompts": yeni, "default_channel_ids": varsayilan,
                "enabled": true, "mode": eski["mode"].as_u64().unwrap_or(0) });
            match self.rest.iste("PUT", &yol, Some(&govde)) {
                Ok(_) => return Ok(true),
                Err(e) => son_hata = e,
            }
        }
        Err(son_hata)
    }

    /// Giriş ekranının tamamını kurar. `zorla`: yöneticinin kendi soruları varsa da bizimkiler eklenir.
    pub(super) fn giris_kur(&self, g: &str, zorla: bool) -> Result<String, String> {
        let kanal = self
            .plan_kanali(g, "kurallar")
            .ok_or("Kurallar kanalı yok; `/kur yap` açar.")?;
        let kurallar = self
            .kurallari_koy(g, &kanal)
            .map_err(|e| format!("Kurallar kanalı okunamadı: {e}"))?;
        let sunucu = self
            .rest
            .iste("GET", &format!("/guilds/{g}"), None)
            .map_err(|e| format!("Sunucu bilgisi alınamadı: {e}"))?;
        let acildi = self.topluluk_ac(g, &sunucu, &kanal).map_err(|e| {
            format!("Topluluk özelliği açılamadı: {e}. Sunucu Ayarları → Topluluğu Etkinleştir'den siz açıp `/kur giriş` yazabilirsiniz.")
        })?;
        let onay = self.kural_onayi(g, &kurallar);
        let sorular = self
            .sorulari_kur(g, (!onay).then_some(kanal.as_str()), zorla)
            .map_err(|e| format!("İlgi alanı soruları kurulamadı: {e}"))?;
        self.s.db().ayar_yaz(&format!("giris-tamam:{g}"), "1");
        let mut m = match (sorular, onay) {
            (true, _) => format!("🚪 **Giriş ekranı hazır, efendim.** Yeni gelen önce <#{kanal}> maddelerini onaylar, sonra ilgi alanlarını seçer; rolleri kendiliğinden gelir."),
            (false, true) => format!("🚪 **Kural onayı hazır, efendim.** Yeni gelen önce <#{kanal}> maddelerini onaylar. Sizin kurduğunuz giriş sorularına dokunmadım; ilgi alanlarını da eklemem için `/kur giriş` yazın."),
            (false, false) => "🚪 Sizin kurduğunuz giriş sorularına dokunmadım, efendim. Kural onayını ve ilgi alanlarını eklemem için `/kur giriş` yazın.".to_string(),
        };
        if acildi {
            m += "\n-# Bunun için sunucuda Topluluk özelliğini açtım: katılanların e-postası onaylı olmalı, resimler taranır, yeni üyelerde bildirim yalnız etiketlenince gelir.";
        }
        m += "\n-# Kuralları değiştirmek için: `/kur kurallar`. Eski üyelere bu ekran çıkmaz.";
        Ok(m)
    }

    /// Bot her bağlandığında: giriş ekranı hiç kurulamadıysa yeniden dener. Kurulduktan sonra karışmaz; yöneticinin
    /// kapattığını kendiliğinden açmaz. Dönüş: yetkililere yazılacak mesaj (aynı hata ikinci kez yazılmaz).
    pub(super) fn giris_denetle(&self, g: &str) -> Option<String> {
        let tamam = format!("giris-tamam:{g}");
        let oku = |k: &str| self.s.db().ayar_oku(k);
        if oku(&tamam).is_some() {
            return None;
        }
        // Discord'a ulaşılamadıysa bir sonraki bağlanışta bakılır.
        let d = self
            .rest
            .iste("GET", &format!("/guilds/{g}/onboarding"), None)
            .ok()?;
        match giris_hali(&d) {
            Hal::Acik => {
                self.s.db().ayar_yaz(&tamam, "1");
                return None;
            }
            Hal::Kapatilmis => {
                self.s.db().ayar_yaz(&tamam, "1");
                return Some("🚪 Giriş ekranı (kural onayı ve ilgi alanı seçimi) hazır ama kapalı duruyor, efendim. Açmak için: `/kur giriş`".into());
            }
            Hal::Yok => {}
        }
        let hata = format!("giris-hata:{g}");
        match self.giris_kur(g, false) {
            Ok(m) => Some(m),
            Err(e) if oku(&hata).as_deref() == Some(e.as_str()) => None,
            Err(e) => {
                self.s.db().ayar_yaz(&hata, &e);
                Some(format!("🚪 Giriş ekranını kuramadım, efendim. {e}\n-# Her açılışta yeniden denerim; hemen denemek için: `/kur giriş`"))
            }
        }
    }

    pub(super) fn giris_komutu(&self, id: &str, token: &str, g: &str) {
        self.sonra_yanitla(id, token, g, |b, g| {
            b.giris_kur(g, true).unwrap_or_else(|e| format!("⚠️ {e}"))
        });
    }

    /// "Düşünüyor" yanıtı, iş bitince sonucu (yalnız yazana görünür).
    pub(super) fn sonra_yanitla(
        &self,
        id: &str,
        token: &str,
        g: &str,
        is: impl FnOnce(&Bot, &str) -> String + Send + 'static,
    ) {
        let bekle = json!({ "type": 5, "data": { "flags": 64 } });
        let yol = format!("/interactions/{id}/{token}/callback");
        if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
            return;
        }
        let (g, token) = (g.to_string(), token.to_string());
        std::thread::spawn(move || {
            let Some(b) = BOT.get() else { return };
            let _k = super::toparla::kilit();
            let m = is(b, &g);
            let uyg = b.durum().uygulama.clone();
            let govde = json!({ "content": m, "allowed_mentions": { "parse": [] } });
            let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
            if let Err(e) = b.rest.iste("PATCH", &yol, Some(&govde)) {
                eprintln!("[bot] Yanıt verilemedi: {e}");
            }
        });
    }

    /// `/kur kurallar`: şimdiki kurallarla dolu pencere.
    pub(super) fn kural_penceresi(&self, id: &str, token: &str, g: &str) {
        let k = self
            .kayitli_kurallar(g)
            .unwrap_or_else(|| VARSAYILAN.iter().map(|x| x.to_string()).collect());
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&kural_formu(&k))) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }

    pub(super) fn kural_kaydet(&self, d: &Value) {
        let (Some(id), Some(token), Some(g)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["guild_id"].as_str(),
        ) else {
            return;
        };
        let izin: u64 = d["member"]["permissions"]
            .as_str()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        let k = kural_oku(&form_degeri(&d["data"], "kurallar"));
        let red = if izin & 8 == 0 {
            Some("Bunu yalnız sunucu yöneticisi yapabilir, efendim.")
        } else if k.is_empty() {
            Some("Hiç kural yazılmamış, efendim.")
        } else {
            None
        };
        if let Some(m) = red {
            let yol = format!("/interactions/{id}/{token}/callback");
            let _ = self.rest.iste("POST", &yol, Some(&gizli(m)));
            return;
        }
        self.s
            .db()
            .ayar_yaz(&format!("kurallar:{g}"), &json!(k).to_string());
        self.sonra_yanitla(id, token, g, |b, g| match b.giris_kur(g, false) {
            Ok(m) => format!("📜 Kurallar kaydedildi.\n{m}"),
            Err(e) => format!("📜 Kurallar kaydedildi.\n⚠️ {e}"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurallar_okunur() {
        assert_eq!(
            kural_oku("1. Saygı\n\n2) Spam yok\n - Reklam yok\n+18 yasak\n16 yaş altı giremez"),
            [
                "Saygı",
                "Spam yok",
                "Reklam yok",
                "+18 yasak",
                "16 yaş altı giremez"
            ]
        );
        assert_eq!(kural_oku(&"a\n".repeat(40)).len(), EN_COK_KURAL);
        assert!(VARSAYILAN.iter().all(|k| k.chars().count() <= 300));
        let f = kural_formu(&VARSAYILAN.map(String::from));
        assert!(
            f["data"]["components"][0]["components"][0]["label"]
                .as_str()
                .unwrap()
                .chars()
                .count()
                <= 45
        );
    }

    #[test]
    fn giris_ekraninin_hali() {
        let d = |acik: bool, b: &str| json!({ "enabled": acik, "prompts": [{ "title": b }] });
        assert_eq!(giris_hali(&d(true, ILGI_SORUSU)), Hal::Acik);
        assert_eq!(giris_hali(&d(false, ILGI_SORUSU)), Hal::Kapatilmis);
        assert_eq!(giris_hali(&d(true, "Başka")), Hal::Yok);
        assert_eq!(
            giris_hali(&json!({ "enabled": false, "prompts": [] })),
            Hal::Yok
        );
    }

    #[test]
    fn herkese_acik_kanal() {
        let c = |a: u64, r: u64| json!({ "permission_overwrites": [{ "id": "g", "allow": a.to_string(), "deny": r.to_string() }] });
        let t = (1 << 10) | (1 << 11);
        assert_eq!(herkese(&json!({}), "g", t), (true, true));
        assert_eq!(herkese(&c(0, 1 << 11), "g", t), (true, false));
        assert_eq!(herkese(&c(0, 1 << 10), "g", t), (false, false));
        assert_eq!(herkese(&c(1 << 10, 0), "g", 0), (true, false));
    }

    #[test]
    fn sorular_kimligini_korur() {
        let mut n = 0;
        let mut kimlik = || {
            n += 1;
            n.to_string()
        };
        let roller: Vec<Option<String>> =
            (0..8).map(|i| (i != 3).then(|| format!("r{i}"))).collect();
        let v = sorular(&[], Some("k"), &roller, &mut kimlik);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0]["required"], true);
        // Açılamayan rolün seçeneği çıkmaz.
        assert_eq!(v[1]["options"].as_array().unwrap().len(), 7);
        let y = sorular(&v, None, &roller, &mut kimlik);
        assert_eq!(y, v[1..]);
        for o in v.iter().flat_map(|p| p["options"].as_array().unwrap()) {
            assert!(o["title"].as_str().unwrap().chars().count() <= 50);
            assert!(o["description"].as_str().unwrap().chars().count() <= 100);
        }
        let p = soru_aynen(
            &json!({ "options": [{ "emoji": { "id": null, "name": "🎯", "animated": false } }] }),
        );
        assert_eq!(p["options"][0]["emoji_name"], "🎯");
        assert!(p["options"][0].get("emoji").is_none());
    }
}
