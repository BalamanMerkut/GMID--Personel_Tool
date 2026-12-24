// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sunucuyu toparlama. Bot güncellenince bir kez kendiliğinden, sonra `/kur düzenle` ile:
//!
//! 1. Eksik GMID kanallarını kurar (`duzen`).
//! 2. Sıraya koyar: 🏰 GİRİŞ en üstte, içinde önce hoş-geldin; GMID kanalları kendi kategorilerine taşınır.
//! 3. hoş-geldin kanalında karşılama yazısı yoksa koyar, `#sunucu-durumu` kartını atar.
//! 4. Yeni gelenin giriş ekranını kurar (`giris`, yalnız kendiliğinden toparlarken).
//! 5. Botla ilgisi olmayan kanal, kategori ve rolleri **listeler**; ancak yönetici "Sil"e basınca siler.
//!
//! Silinmeden önce yalnız kartta adı yazanlar silinir; listeden sonra adı değişen ya da içinde biri olan ses
//! odası atlanır. Silinenlerin ayarları saklanır: "Geri aç" kanalları ve rolleri boş olarak yeniden kurar
//! (mesajlar geri gelmez).

use super::duzen::{icerir, konu, rol_uretici, KATEGORILER};
use super::lfg::gizli;
use super::temizlik::kimlik_zamani;
use super::{destek, karsilama, Bot, BOT};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

/// Bir kartta en çok bu kadar öğe (Discord'un yazı ve seçim sınırı); kalanlar sonraki kartta.
const EN_COK: usize = 50;
/// Düzen değişince artırılır: bot bir kez daha kendiliğinden toparlar.
const SURUM: &str = "3";
/// Sonradan gelen kanallar: (geldiği sürüm, ad). Eski sunucuya yalnız bunlar eklenir; bilerek silinmiş ötekiler
/// geri açılmaz.
const SONRADAN: [(&str, &str); 3] = [
    ("2", "kurallar"),
    ("3", "➕ Sohbet Odası Kur"),
    ("3", "oyun-sohbet"),
];
/// Aynı anda tek toparlama.
static KILIT: Mutex<()> = Mutex::new(());

pub(super) fn kilit() -> MutexGuard<'static, ()> {
    KILIT.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Tur {
    Kanal,
    Ses,
    Kategori,
    Rol,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Aday {
    id: String,
    ad: String,
    tur: Tur,
    /// Son mesajın zamanı (sn; yoksa 0).
    son: u64,
}

impl Aday {
    fn etiket(&self) -> String {
        match self.tur {
            Tur::Kanal => format!("#{}", self.ad),
            Tur::Ses => format!("🔊 {}", self.ad),
            Tur::Kategori => format!("📁 {}", self.ad),
            Tur::Rol => format!("@{}", self.ad),
        }
    }
}

/// Yöneticinin önündeki liste.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Teklif {
    mesaj: String,
    aday: Vec<Aday>,
    kalsin: Vec<String>,
    /// Karta sığmayanlar.
    fazla: usize,
}

/// Silinenlerin Discord'daki tam kaydı ("Geri aç" için).
#[derive(Serialize, Deserialize, Default)]
struct Yedek {
    kanallar: Vec<Value>,
    roller: Vec<Value>,
}

/// Sunucunun o anki hali (Discord'un yanıtları olduğu gibi).
struct Hal {
    sunucu: Value,
    kanallar: Vec<Value>,
    roller: Vec<Value>,
    /// Botun en yüksek rolünün sırası: üstündekilere dokunamaz.
    bot_sirasi: i64,
}

fn metin<'a>(v: &'a Value, ad: &str) -> &'a str {
    v[ad].as_str().unwrap_or("")
}

fn liste(v: Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a,
        _ => Vec::new(),
    }
}

/// Bot kullanmasa da silinmesi teklif edilmeyen kanallar: kurallar, duyurular, müzik, açık destek talepleri.
fn hep_kalir(ad: &str) -> bool {
    icerir(
        ad,
        &[
            "kural", "rules", "duyuru", "announce", "müzik", "muzik", "music", "talep-",
        ],
    )
}

/// Silinmesi teklif edilecekler. `bilinen`: botun kullandığı kanal ve kategoriler.
fn adaylar(h: &Hal, bilinen: &HashSet<String>, kalsin: &HashSet<String>) -> Vec<Aday> {
    // Topluluk sunucusunun zorunlu kanalları (Discord da sildirmez).
    let ozel: HashSet<&str> = [
        "rules_channel_id",
        "public_updates_channel_id",
        "safety_alerts_channel_id",
        "afk_channel_id",
        "system_channel_id",
    ]
    .iter()
    .filter_map(|a| h.sunucu[*a].as_str())
    .collect();
    let kalir = |c: &Value| {
        let id = metin(c, "id");
        bilinen.contains(id)
            || ozel.contains(id)
            || kalsin.contains(id)
            || (c["type"] != 4 && hep_kalir(metin(c, "name")))
    };
    // İçinde kalacak kanal olan kategori de kalır.
    let dolu: HashSet<&str> = h
        .kanallar
        .iter()
        .filter(|c| c["type"] != 4 && kalir(c))
        .filter_map(|c| c["parent_id"].as_str())
        .collect();
    let mut v: Vec<Aday> = h
        .kanallar
        .iter()
        .filter(|c| !kalir(c) && !dolu.contains(metin(c, "id")))
        .map(|c| Aday {
            id: metin(c, "id").into(),
            ad: metin(c, "name").into(),
            tur: match c["type"].as_u64() {
                Some(4) => Tur::Kategori,
                Some(2 | 13) => Tur::Ses,
                _ => Tur::Kanal,
            },
            son: c["last_message_id"]
                .as_str()
                .map_or(0, |m| kimlik_zamani(m) / 1000),
        })
        .collect();
    v.extend(
        h.roller
            .iter()
            .filter(|r| {
                let (id, ad) = (metin(r, "id"), metin(r, "name"));
                let izin: u64 = metin(r, "permissions").parse().unwrap_or(0);
                id != metin(&h.sunucu, "id")
                    && r["managed"] != true
                    && r["position"].as_i64().unwrap_or(0) < h.bot_sirasi
                    && izin & destek::ROL_YETKI == 0
                    && !destek::adi_yetkili(ad)
                    && !rol_uretici(ad)
                    && !karsilama::ROLLER.iter().any(|(x, _, _)| *x == ad)
                    && !kalsin.contains(id)
            })
            .map(|r| Aday {
                id: metin(r, "id").into(),
                ad: metin(r, "name").into(),
                tur: Tur::Rol,
                son: 0,
            }),
    );
    v.sort_by(|a, b| {
        a.tur
            .partial_cmp(&b.tur)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    v
}

fn kart(t: &Teklif, sahip: Option<&str>) -> Value {
    let silinecek: Vec<&Aday> = t
        .aday
        .iter()
        .filter(|a| !t.kalsin.contains(&a.id))
        .collect();
    let satirlar = |rol: bool| -> String {
        silinecek
            .iter()
            .filter(|a| (a.tur == Tur::Rol) == rol)
            .map(|a| {
                let ek = if a.son > 0 {
                    format!(" · son mesaj <t:{}:R>", a.son)
                } else {
                    String::new()
                };
                let ad: String = a.etiket().replace('`', "'").chars().take(40).collect();
                format!("`{ad}`{ek}\n")
            })
            .collect()
    };
    let mut s = String::from(
        "Efendim, malikâneyi sıraya koydum. Şunlar botla ilgili görünmüyor; **onayınız olmadan hiçbirine dokunmam.**\n",
    );
    for (baslik, v) in [("Kanallar", satirlar(false)), ("Roller", satirlar(true))] {
        if !v.is_empty() {
            s += &format!("\n**{baslik}**\n{v}");
        }
    }
    if silinecek.is_empty() {
        s += "\nHepsi kalacak.";
    }
    if t.fazla > 0 {
        s += &format!(
            "\n-# {} öğe daha var; bunlardan sonra onları da göstereceğim.",
            t.fazla
        );
    }
    s += "\n-# Silinen kanalın mesajları geri gelmez. Silinen rol, taşıyanlardan da kalkar.";
    let mut satir: Vec<Value> = t
        .aday
        .chunks(25)
        .enumerate()
        .map(|(i, p)| {
            json!({ "type": 1, "components": [{
                "type": 3, "custom_id": format!("toparla:kalsin:{i}"),
                "placeholder": if i == 0 { "Kalsın istediklerinizi seçin" } else { "Kalsın istediklerinizi seçin (devamı)" },
                "min_values": 0, "max_values": p.len(),
                "options": p.iter().map(|a| json!({
                    "label": a.etiket().chars().take(100).collect::<String>(),
                    "value": a.id, "default": t.kalsin.contains(&a.id),
                })).collect::<Vec<_>>(),
            }] })
        })
        .collect();
    satir.push(json!({ "type": 1, "components": [
        { "type": 2, "style": 4, "custom_id": "toparla:sil", "disabled": silinecek.is_empty(),
          "label": format!("Listedekileri sil ({})", silinecek.len()), "emoji": { "name": "🧹" } },
        { "type": 2, "style": 2, "custom_id": "toparla:birak", "label": "Hepsi kalsın" },
    ] }));
    let mut v = json!({
        "embeds": [{ "title": "🧹 Bunları kaldırayım mı?", "description": s, "color": 0xE3C270 }],
        "components": satir,
        "allowed_mentions": { "parse": [] },
    });
    if let Some(u) = sahip {
        v["content"] = json!(format!("<@{u}>"));
        v["allowed_mentions"] = json!({ "users": [u] });
    }
    v
}

fn sonuc_karti(baslik: &str, yazi: &str, geri: bool) -> Value {
    let dugme = json!([{ "type": 1, "components": [
        { "type": 2, "style": 2, "custom_id": "toparla:geri", "label": "Geri aç", "emoji": { "name": "↩️" } } ] }]);
    json!({
        "content": "",
        "embeds": [{ "title": baslik, "description": yazi, "color": 0xE3C270 }],
        "components": if geri { dugme } else { json!([]) },
        "allowed_mentions": { "parse": [] },
    })
}

fn fazla_yazisi(v: &[Aday]) -> String {
    if v.is_empty() {
        return "✨ Şablon dışında kanal yok.".into();
    }
    let mut s = format!("**Şablonda olmayanlar ({})**\n", v.len());
    for a in v.iter().take(12) {
        let ad: String = a.etiket().replace('`', "'").chars().take(40).collect();
        s += &format!("❔ `{ad}`\n");
    }
    if v.len() > 12 {
        s += &format!("… ve {} tane daha\n", v.len() - 12);
    }
    s + "Kaldırmak isterseniz `/kur düzenle`: listeden seçersiniz, onaylamadan hiçbir şey silinmez."
}

/// Kartın düğmesi ya da seçimi: `toparla:<iş>`.
pub fn dugme(d: &Value) -> Option<&str> {
    d["data"]["custom_id"].as_str()?.strip_prefix("toparla:")
}

/// Yeni sıra: önce GMID kategorileri, içlerinde önce planın kanalları; gerisi kendi sırasıyla.
fn yeni_sira(
    kanallar: &[Value],
    kategoriler: &HashMap<&'static str, String>,
    plan_sirasi: &HashMap<String, usize>,
) -> Vec<String> {
    let kat_sirasi = |id: &str| {
        KATEGORILER
            .iter()
            .position(|(a, _, _)| kategoriler.get(a).is_some_and(|k| k == id))
            .unwrap_or(KATEGORILER.len())
    };
    let mut v: Vec<&Value> = kanallar.iter().collect();
    v.sort_by_key(|c| {
        let id = metin(c, "id");
        let konum = c["position"].as_i64().unwrap_or(0);
        if c["type"] == 4 {
            (0, kat_sirasi(id), konum)
        } else {
            (1, plan_sirasi.get(id).copied().unwrap_or(usize::MAX), konum)
        }
    });
    v.iter().map(|c| metin(c, "id").to_string()).collect()
}

impl Bot {
    fn sunucu_hali(&self, g: &str) -> Result<Hal, String> {
        let al = |yol: String| self.rest.iste("GET", &yol, None);
        let bot = self.durum().kendi_id.clone();
        let sunucu = al(format!("/guilds/{g}"))?;
        let kanallar = liste(al(format!("/guilds/{g}/channels"))?);
        let roller = liste(al(format!("/guilds/{g}/roles"))?);
        let ben = al(format!("/guilds/{g}/members/{bot}"))?;
        let benim: Vec<&str> = ben["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str())
            .collect();
        let bot_sirasi = roller
            .iter()
            .filter(|r| benim.contains(&metin(r, "id")))
            .filter_map(|r| r["position"].as_i64())
            .max()
            .unwrap_or(0);
        Ok(Hal {
            sunucu,
            kanallar,
            roller,
            bot_sirasi,
        })
    }

    /// Botun kullandığı her kanal ve GMID kategorileri.
    fn bilinenler(&self, g: &str) -> HashSet<String> {
        let mut v: HashSet<String> = {
            let d = self.durum();
            d.plan(g)
                .into_iter()
                .flat_map(|o| o.kanallar)
                .chain(d.gmid_kategorileri(g).into_values())
                .chain(d.odalar.keys().cloned())
                .chain(d.ilanlar.values().map(|i| i.kanal.clone()))
                .collect()
        };
        let db = self.s.db();
        for sql in [
            "SELECT kanal FROM bot_duello_oda",
            "SELECT kanal FROM bot_talepler WHERE kapandi = 0",
        ] {
            if let Ok(mut q) = db.0.prepare(sql) {
                if let Ok(l) = q.query_map([], |r| r.get::<_, String>(0)) {
                    v.extend(l.flatten());
                }
            };
        }
        v
    }

    fn kalsinlar(&self, g: &str) -> HashSet<String> {
        self.s
            .db()
            .ayar_oku(&format!("toparla-kalsin:{g}"))
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default()
    }

    fn kalsin_ekle(&self, g: &str, yeni: impl IntoIterator<Item = String>) {
        let mut v = self.kalsinlar(g);
        v.extend(yeni);
        self.s
            .db()
            .ayar_yaz(&format!("toparla-kalsin:{g}"), &json!(v).to_string());
    }

    /// GMID kanallarını kategorilerine taşır, her şeyi sıraya koyar.
    fn sirala(&self, g: &str) -> Result<(), String> {
        self.kategorileri_tamamla(g)?;
        let (plan, kategoriler) = {
            let d = self.durum();
            (d.plan(g), d.gmid_kategorileri(g))
        };
        let mut kanallar = liste(
            self.rest
                .iste("GET", &format!("/guilds/{g}/channels"), None)?,
        );
        let mut plan_sirasi: HashMap<String, usize> = HashMap::new();
        let mut hedef: HashMap<String, &'static str> = HashMap::new();
        for (i, o) in plan.iter().enumerate() {
            for k in &o.kanallar {
                plan_sirasi.entry(k.clone()).or_insert(i);
                hedef.entry(k.clone()).or_insert(o.kategori);
            }
        }
        let gmid: HashSet<&String> = kategoriler.values().collect();
        // Açıklaması boş olan şablon kanallarına tek cümlelik açıklama; yazılmış olana dokunulmaz.
        for o in plan.iter().filter(|o| o.tur == 0) {
            let (Some(k), Some(id)) = (konu(o.ad), o.kanallar.first()) else {
                continue;
            };
            let bos = |c: &Value| metin(c, "id") == id && metin(c, "topic").is_empty();
            if kanallar.iter().any(bos) {
                let _ = self.rest.iste(
                    "PATCH",
                    &format!("/channels/{id}"),
                    Some(&json!({ "topic": k })),
                );
            }
        }
        for c in kanallar.iter_mut().filter(|c| c["type"] != 4) {
            let id = metin(c, "id").to_string();
            let ust = c["parent_id"].as_str().map(String::from);
            // Zaten bir GMID kategorisindeyse yeri değişmez. Kategorisiz kanallar Discord'da hep en üstte
            // durur: hoş-geldin'in üstünde kalmasınlar diye ilgisizler de sohbete iner.
            let yeni = match (hedef.get(&id), &ust) {
                (_, Some(u)) if gmid.contains(u) => continue,
                (Some(k), _) => kategoriler.get(k),
                (None, None) => kategoriler.get(if hep_kalir(metin(c, "name")) {
                    "giriş"
                } else {
                    "sohbet"
                }),
                (None, Some(_)) => continue,
            };
            let Some(yeni) = yeni else { continue };
            self.rest.iste(
                "PATCH",
                &format!("/channels/{id}"),
                Some(&json!({ "parent_id": yeni })),
            )?;
            c["parent_id"] = json!(yeni);
        }
        let sira = yeni_sira(&kanallar, &kategoriler, &plan_sirasi);
        let govde: Vec<Value> = sira
            .iter()
            .enumerate()
            .map(|(i, id)| json!({ "id": id, "position": i }))
            .collect();
        self.rest
            .iste(
                "PATCH",
                &format!("/guilds/{g}/channels"),
                Some(&json!(govde)),
            )
            .map(|_| ())
    }

    /// hoş-geldin kanalında karşılama yazısı (rol seçme paneli) yoksa koyar.
    fn karsilama_yazisi(&self, g: &str) {
        let (Some(k), ben) = ({
            let d = self.durum();
            (d.karsilama_kanali(g), d.kendi_id.clone())
        }) else {
            return;
        };
        let ilkler = self.rest.iste(
            "GET",
            &format!("/channels/{k}/messages?after=0&limit=100"),
            None,
        );
        let var = |m: &Value| {
            m["author"]["id"] == json!(ben)
                && m["embeds"][0]["title"] == json!(karsilama::PANEL_BASLIGI)
        };
        match ilkler {
            Ok(v) if v.as_array().is_some_and(|a| a.iter().any(var)) => {
                // Eski yazı güncellenir.
                let eski = v.as_array().into_iter().flatten().find(|m| {
                    var(m) && m["embeds"][0]["description"] != json!(karsilama::PANEL_YAZISI)
                });
                if let Some(m) = eski.and_then(|m| m["id"].as_str()) {
                    self.kart_yenile(&k, m, &karsilama::panel_mesaji());
                }
            }
            Ok(_) => {
                let yol = format!("/channels/{k}/messages");
                if let Err(e) = self
                    .rest
                    .iste("POST", &yol, Some(&karsilama::panel_mesaji()))
                {
                    eprintln!("[bot] Karşılama yazısı konamadı: {e}");
                }
            }
            Err(e) => eprintln!("[bot] Karşılama kanalı okunamadı: {e}"),
        }
    }

    pub(super) fn yetkili_kanali(&self, g: &str) -> Option<String> {
        self.plan_kanali(g, "yetkili-sohbet")
            .or_else(|| self.durum().kayit_kanali(g))
    }

    /// Silinecekler listesini yetkili kanalına koyar. Dönüş: kartın kanalı (ilgisiz bir şey yoksa `None`).
    fn temizlik_karti(&self, g: &str) -> Result<Option<String>, String> {
        let hal = self.sunucu_hali(g)?;
        let mut aday = adaylar(&hal, &self.bilinenler(g), &self.kalsinlar(g));
        if aday.is_empty() {
            return Ok(None);
        }
        let kanal = self.yetkili_kanali(g).ok_or("yetkili kanalı yok")?;
        let fazla = aday.len().saturating_sub(EN_COK);
        aday.truncate(EN_COK);
        let mut t = Teklif {
            aday,
            fazla,
            ..Default::default()
        };
        let v = self.rest.iste(
            "POST",
            &format!("/channels/{kanal}/messages"),
            Some(&kart(&t, hal.sunucu["owner_id"].as_str())),
        )?;
        t.mesaj = metin(&v, "id").to_string();
        self.teklif_yaz(g, &t);
        Ok(Some(kanal))
    }

    /// `/kur öneri`nin sonu: şablonda olmayan kanallar ve boş kategoriler (yalnız listeler).
    pub(super) fn fazlalar_yazisi(&self, g: &str) -> String {
        let Ok(hal) = self.sunucu_hali(g) else {
            return String::new();
        };
        let v: Vec<Aday> = adaylar(&hal, &self.bilinenler(g), &self.kalsinlar(g))
            .into_iter()
            .filter(|a| a.tur != Tur::Rol)
            .collect();
        fazla_yazisi(&v)
    }

    fn teklif_yaz(&self, g: &str, t: &Teklif) {
        self.s
            .db()
            .ayar_yaz(&format!("toparla:{g}"), &json!(t).to_string());
    }

    /// Hepsi sırayla; dönüş: yöneticiye özet.
    fn toparla(&self, g: &str) -> Result<String, String> {
        let (kurulan, _) = self.kurulum_yap(g);
        self.sirala(g)
            .map_err(|e| format!("Sıralanamadı: {e}. Botun Kanalları Yönet izni olmalı."))?;
        self.karsilama_yazisi(g);
        self.oyun_durumu();
        let kart = self
            .temizlik_karti(g)
            .map_err(|e| format!("Liste çıkarılamadı: {e}"))?;
        Ok(format!(
            "{kurulan}\n🏰 Sıraya koydum: en üstte hoş-geldin. {}",
            match kart {
                Some(k) => format!("İlgisiz görünenlerin listesi <#{k}> kanalında; oradan tek düğmeyle silebilirsiniz."),
                None => "İlgisiz kanal ya da rol yok, efendim.".to_string(),
            }
        ))
    }

    /// Bot yeni düzenle ilk kez açıldığında bir kez kendiliğinden toparlar; giriş ekranı kurulana kadar her
    /// bağlanışta denenir.
    pub(super) fn oto_duzen(&self, g: &str) {
        let g = g.to_string();
        std::thread::spawn(move || {
            let Some(b) = BOT.get() else { return };
            let _k = kilit();
            // Sunucu ayarları değiştiği için sonuçlar yetkililere de yazılır.
            let yaz = |m: String| {
                eprintln!("[bot] {m}");
                if let Some(k) = b.yetkili_kanali(&g) {
                    let govde = json!({ "content": m, "allowed_mentions": { "parse": [] } });
                    let _ = b
                        .rest
                        .iste("POST", &format!("/channels/{k}/messages"), Some(&govde));
                }
            };
            let ad = format!("toparla-surum:{g}");
            let eski = b.s.db().ayar_oku(&ad);
            if eski.as_deref() != Some(SURUM) {
                // Önceki sürümle toparlandıysa yalnız yeni gelenler: silinen kanallar geri açılmaz, liste yeniden sorulmaz.
                let sonuc = if let Some(e) = &eski {
                    let yeni: Vec<&str> = SONRADAN
                        .iter()
                        .filter(|(s, _)| *s > e.as_str())
                        .map(|(_, ad)| *ad)
                        .collect();
                    for ad in &yeni {
                        b.kurulum_yap_yalniz(&g, Some(ad));
                    }
                    b.sirala(&g).map(|_| {
                        b.karsilama_yazisi(&g);
                        format!("yeni kanallar: {}", yeni.join(", "))
                    })
                } else {
                    b.toparla(&g)
                };
                match sonuc {
                    Ok(m) => {
                        b.s.db().ayar_yaz(&ad, SURUM);
                        eprintln!("[bot] Sunucu toparlandı: {m}");
                    }
                    // Bir sonraki bağlanışta yeniden denenir.
                    Err(e) => {
                        eprintln!("[bot] Sunucu toparlanamadı: {e}");
                        return;
                    }
                }
                if eski.as_deref() == Some("2") {
                    yaz("🏰 **Malikâneyi yeni düzene geçirdim, efendim.** Haberler ve yayıncılar üstte, destek ortada, sohbet ve oyun altta.\n\
                         ➕ Eklenenler: **oyun-sohbet** ve **Sohbet Odası Kur** (içine girene sohbet odası açılır, boşalınca silinir).\n\
                         -# Hiçbir kanal silinmedi. Şablonda olmayanları görmek için `/kur öneri`, onaylayıp kaldırmak için `/kur düzenle`."
                        .to_string());
                }
            }
            if let Some(m) = b.giris_denetle(&g) {
                yaz(m);
            }
        });
    }

    pub(super) fn duzenle_komutu(&self, id: &str, token: &str, g: &str) {
        self.sonra_yanitla(id, token, g, |b, g| {
            b.toparla(g).unwrap_or_else(|e| format!("⚠️ {e}"))
        });
    }

    pub(super) fn toparla_dugmesi(&self, d: &Value) {
        let (Some(is), Some(id), Some(token), Some(g)) = (
            dugme(d),
            d["id"].as_str(),
            d["token"].as_str(),
            d["guild_id"].as_str(),
        ) else {
            return;
        };
        let yanit = |govde: Value| {
            let yol = format!("/interactions/{id}/{token}/callback");
            self.rest
                .iste("POST", &yol, Some(&govde))
                .map_err(|e| eprintln!("[bot] Yanıt verilemedi: {e}"))
                .is_ok()
        };
        let izin: u64 = metin(&d["member"], "permissions").parse().unwrap_or(0);
        if izin & 8 == 0 {
            yanit(gizli("Bunu yalnız sunucu yöneticisi yapabilir, efendim."));
            return;
        }
        let kanal = metin(d, "channel_id").to_string();
        let mesaj = metin(&d["message"], "id").to_string();
        if is == "geri" {
            if yanit(
                json!({ "type": 7, "data": sonuc_karti("↩️ Geri açılıyor…", "Birazdan hazır, efendim.", false) }),
            ) {
                let g = g.to_string();
                std::thread::spawn(move || {
                    let Some(b) = BOT.get() else { return };
                    let _k = kilit();
                    let m = b.geri_ac(&g);
                    b.kart_yenile(&kanal, &mesaj, &sonuc_karti("↩️ Geri açıldı", &m, false));
                });
            }
            return;
        }
        let teklif: Option<Teklif> = self
            .s
            .db()
            .ayar_oku(&format!("toparla:{g}"))
            .and_then(|v| serde_json::from_str(&v).ok());
        // Yalnız önündeki kartta yazanlar silinsin: eski kartın düğmesi yeni listeyi silmesin.
        let Some(mut t) = teklif.filter(|t| !mesaj.is_empty() && t.mesaj == mesaj) else {
            yanit(gizli(
                "Bu liste eski, efendim. `/kur düzenle` yazarsanız yenisini çıkarırım.",
            ));
            return;
        };
        match is {
            "birak" => {
                self.kalsin_ekle(g, t.aday.iter().map(|a| a.id.clone()));
                self.teklif_yaz(g, &Teklif::default());
                yanit(
                    json!({ "type": 7, "data": sonuc_karti("👍 Hepsi kaldı", "Hiçbirine dokunmadım, bir daha da sormam efendim.", false) }),
                );
            }
            "sil" => {
                self.teklif_yaz(g, &Teklif::default());
                if !yanit(
                    json!({ "type": 7, "data": sonuc_karti("🧹 Siliniyor…", "Birazdan hazır, efendim.", false) }),
                ) {
                    // Karta "siliniyor" yazılamadıysa hiçbir şey silinmez; düğme yeniden çalışsın.
                    self.teklif_yaz(g, &t);
                    return;
                }
                let g = g.to_string();
                std::thread::spawn(move || {
                    let Some(b) = BOT.get() else { return };
                    let _k = kilit();
                    let (m, geri) = b.temizle_yap(&g, &t);
                    b.kart_yenile(&kanal, &mesaj, &sonuc_karti("🧹 Temizlendi", &m, geri));
                    if t.fazla > 0 {
                        if let Err(e) = b.temizlik_karti(&g) {
                            eprintln!("[bot] Sıradaki liste çıkarılamadı: {e}");
                        }
                    }
                });
            }
            _ => {
                let Some(i) = is
                    .strip_prefix("kalsin:")
                    .and_then(|i| i.parse::<usize>().ok())
                else {
                    return;
                };
                let secilen: HashSet<&str> = d["data"]["values"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str())
                    .collect();
                for a in t.aday.iter().skip(i * 25).take(25) {
                    t.kalsin.retain(|k| *k != a.id);
                    if secilen.contains(a.id.as_str()) {
                        t.kalsin.push(a.id.clone());
                    }
                }
                self.teklif_yaz(g, &t);
                yanit(json!({ "type": 7, "data": kart(&t, None) }));
            }
        }
    }

    fn kart_yenile(&self, kanal: &str, mesaj: &str, govde: &Value) {
        let yol = format!("/channels/{kanal}/messages/{mesaj}");
        if let Err(e) = self.rest.iste("PATCH", &yol, Some(govde)) {
            eprintln!("[bot] Kart güncellenemedi: {e}");
        }
    }

    /// Onaylanan listeyi siler; (özet, geri açılabilecek bir şey var mı).
    fn temizle_yap(&self, g: &str, t: &Teklif) -> (String, bool) {
        let hal = match self.sunucu_hali(g) {
            Ok(h) => h,
            Err(e) => return (format!("Hiçbir şey silinmedi: {e}"), false),
        };
        self.kalsin_ekle(g, t.kalsin.iter().cloned());
        let bul = |a: &Aday| {
            let l = if a.tur == Tur::Rol {
                &hal.roller
            } else {
                &hal.kanallar
            };
            l.iter()
                .find(|v| metin(v, "id") == a.id && metin(v, "name") == a.ad)
                .cloned()
        };
        let (mut silinen, mut kalan) = (Vec::new(), Vec::new());
        let mut giden: HashSet<String> = HashSet::new();
        let mut yedek = Yedek::default();
        for a in t.aday.iter().filter(|a| !t.kalsin.contains(&a.id)) {
            let Some(v) = bul(a) else {
                kalan.push(format!("{} (adı değişmiş ya da zaten yok)", a.etiket()));
                continue;
            };
            if a.tur == Tur::Ses && !self.durum().bos_mu(&a.id) {
                kalan.push(format!("{} (içinde biri var)", a.etiket()));
                continue;
            }
            let icinde_var =
                |c: &Value| metin(c, "parent_id") == a.id && !giden.contains(metin(c, "id"));
            if a.tur == Tur::Kategori && hal.kanallar.iter().any(icinde_var) {
                kalan.push(format!("{} (içinde kalan kanal var)", a.etiket()));
                continue;
            }
            let yol = if a.tur == Tur::Rol {
                yedek.roller.push(v);
                format!("/guilds/{g}/roles/{}", a.id)
            } else {
                yedek.kanallar.push(v);
                format!("/channels/{}", a.id)
            };
            // Önce kaydı yazılır: silme sırasında program kapansa da geri açılabilsin.
            self.s
                .db()
                .ayar_yaz(&format!("toparla-silinen:{g}"), &json!(yedek).to_string());
            match self.rest.iste("DELETE", &yol, None) {
                Ok(_) => {
                    giden.insert(a.id.clone());
                    silinen.push(a.etiket());
                }
                Err(e) => {
                    if a.tur == Tur::Rol {
                        yedek.roller.pop();
                    } else {
                        yedek.kanallar.pop();
                    }
                    kalan.push(format!("{} ({e})", a.etiket()));
                }
            }
        }
        self.s
            .db()
            .ayar_yaz(&format!("toparla-silinen:{g}"), &json!(yedek).to_string());
        let mut m = format!("**{}** öğe silindi, efendim.", silinen.len());
        for (baslik, v) in [("Silinenler", &silinen), ("Kalanlar", &kalan)] {
            if !v.is_empty() {
                let l: String = v.join(", ").chars().take(1700).collect();
                m += &format!("\n\n**{baslik}:** {l}");
            }
        }
        if !silinen.is_empty() {
            m += "\n\n-# Yanlış silinen varsa **Geri aç**: kanallar ve roller aynı ad ve izinlerle, boş olarak yeniden açılır.";
        }
        (m, !silinen.is_empty())
    }

    /// Son temizlikte silinenleri yeniden açar.
    fn geri_ac(&self, g: &str) -> String {
        let anahtar = format!("toparla-silinen:{g}");
        let kayit = self.s.db().ayar_oku(&anahtar);
        let y: Yedek = kayit
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        if y.kanallar.is_empty() && y.roller.is_empty() {
            return "Geri açılacak bir şey yok, efendim.".into();
        }
        // İkinci basış aynılarından bir daha açmasın.
        self.s.db().ayar_yaz(&anahtar, "{}");
        let mut roller: HashSet<String> = self
            .rest
            .iste("GET", &format!("/guilds/{g}/roles"), None)
            .map(liste)
            .unwrap_or_default()
            .iter()
            .map(|r| metin(r, "id").to_string())
            .collect();
        let mut yeni: HashMap<String, String> = HashMap::new();
        let (mut acilan, mut hata) = (0, Vec::new());
        for r in &y.roller {
            let govde = json!({ "name": r["name"], "color": r["color"], "hoist": r["hoist"],
                "mentionable": r["mentionable"], "permissions": r["permissions"] });
            match self
                .rest
                .iste("POST", &format!("/guilds/{g}/roles"), Some(&govde))
            {
                Ok(v) => {
                    acilan += 1;
                    roller.insert(metin(&v, "id").into());
                    yeni.insert(metin(r, "id").into(), metin(&v, "id").into());
                }
                Err(e) => hata.push(format!("@{}: {e}", metin(r, "name"))),
            }
        }
        // Önce kategoriler: kanallar içine açılacak.
        let (kat, diger): (Vec<&Value>, Vec<&Value>) =
            y.kanallar.iter().partition(|c| c["type"] == 4);
        for c in kat.into_iter().chain(diger) {
            let govde = kanal_govdesi(c, &yeni, &roller);
            match self
                .rest
                .iste("POST", &format!("/guilds/{g}/channels"), Some(&govde))
            {
                Ok(v) => {
                    acilan += 1;
                    yeni.insert(metin(c, "id").into(), metin(&v, "id").into());
                }
                Err(e) => hata.push(format!("{}: {e}", metin(c, "name"))),
            }
        }
        // Geri istenen bir daha silinmek üzere önerilmesin.
        self.kalsin_ekle(g, yeni.into_values());
        let mut m = format!("**{acilan}** öğe yeniden açıldı, efendim. Rolleri kişilere yeniden vermeniz gerekir; eski mesajlar geri gelmez.");
        if !hata.is_empty() {
            m += &format!("\n⚠️ Açılamayanlar: {}", hata.join("; "));
        }
        m
    }
}

/// Silinen kanalı yeniden açma isteği; artık olmayan rollerin izinleri atılır, yeniden açılanlarınki taşınır.
fn kanal_govdesi(c: &Value, yeni: &HashMap<String, String>, roller: &HashSet<String>) -> Value {
    let izinler: Vec<Value> = c["permission_overwrites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let mut o = o.clone();
            if o["type"] == 0 {
                let id = metin(&o, "id").to_string();
                match yeni.get(&id) {
                    Some(y) => o["id"] = json!(y),
                    None if roller.contains(&id) => {}
                    None => return None,
                }
            }
            Some(o)
        })
        .collect();
    let mut v = json!({ "name": c["name"], "type": c["type"], "position": c["position"],
        "permission_overwrites": izinler });
    for a in [
        "topic",
        "nsfw",
        "rate_limit_per_user",
        "user_limit",
        "bitrate",
    ] {
        if !c[a].is_null() {
            v[a] = c[a].clone();
        }
    }
    if let Some(u) = c["parent_id"].as_str() {
        v["parent_id"] = json!(yeni.get(u).map_or(u, String::as_str));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hal() -> Hal {
        let k = |id: &str, ad: &str, tur: u64, ust: Option<&str>, p: i64| json!({ "id": id, "name": ad, "type": tur, "parent_id": ust, "position": p });
        let r = |id: &str, ad: &str, p: i64, izin: u64, bot: bool| json!({ "id": id, "name": ad, "position": p, "permissions": izin.to_string(), "managed": bot });
        Hal {
            sunucu: json!({ "id": "g", "afk_channel_id": "15" }),
            kanallar: vec![
                k("10", "eski-oyun", 0, Some("20"), 0),
                k("11", "Genel", 2, Some("20"), 0),
                k("12", "kurallar", 0, Some("21"), 1),
                k("13", "hoş-geldin", 0, Some("22"), 9),
                k("14", "gizli-plan", 0, None, 0),
                k("15", "AFK", 2, None, 0),
                k("20", "Metin Kanalları", 4, None, 0),
                k("21", "Bilgi", 4, None, 1),
                k("22", "🏰 GİRİŞ", 4, None, 2),
            ],
            roller: vec![
                r("g", "@everyone", 0, 0, false),
                r("30", "Eski Klan", 1, 0, false),
                r("31", "Yetkili", 2, 0, false),
                r("32", "Kurucu", 3, 8, false),
                r("33", "MEE6", 4, 0, true),
                r("34", "FPS", 5, 0, false),
                r("35", "Kral", 9, 0, false),
            ],
            bot_sirasi: 8,
        }
    }

    fn kume(l: &[&str]) -> HashSet<String> {
        l.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn yalniz_ilgisizler_onerilir() {
        let idler = |v: Vec<Aday>| v.into_iter().map(|a| a.id).collect::<Vec<_>>();
        let bilinen = kume(&["13", "22"]);
        let v = adaylar(&hal(), &bilinen, &kume(&[]));
        // Kurallar ve içinde durduğu kategori, AFK, yetkili/bot/ilgi rolleri ve botun üstündeki rol kalır.
        assert_eq!(idler(v), ["10", "14", "11", "20", "30"]);
        // Kalsın denen kanalın kategorisi de kalır.
        let v = adaylar(&hal(), &bilinen, &kume(&["10", "30"]));
        assert_eq!(idler(v), ["14", "11"]);
    }

    #[test]
    fn oneri_fazlalari_yazar() {
        let v = adaylar(&hal(), &kume(&["13", "22"]), &kume(&[]));
        let m = fazla_yazisi(&v);
        assert!(m.contains("eski-oyun") && m.contains("onaylamadan"));
        let cok: Vec<Aday> = (0..60)
            .map(|i| Aday {
                id: i.to_string(),
                ad: "ç".repeat(100),
                tur: Tur::Kanal,
                son: 0,
            })
            .collect();
        // Şablonla birlikte tek mesaja (2000) sığar.
        let plan = super::super::duzen::oneri_yazisi(&super::super::Durum::default().plan("g"));
        let toplam = plan.chars().count() + fazla_yazisi(&cok).chars().count();
        assert!(toplam < 1990, "{toplam}");
        assert!(SONRADAN.iter().all(|(s, _)| *s <= SURUM));
    }

    #[test]
    fn giris_en_ustte_hos_geldin_ilk() {
        let kat = HashMap::from([("giriş", "22".to_string())]);
        let plan = HashMap::from([("13".to_string(), 0usize)]);
        let s = yeni_sira(&hal().kanallar, &kat, &plan);
        assert_eq!(s[..3], ["22", "20", "21"]);
        assert_eq!(s[3], "13");
        assert_eq!(s.len(), 9);
    }

    #[test]
    fn kart_sinirlari_ve_secim() {
        let aday = |i: usize| Aday {
            id: i.to_string(),
            ad: "ç".repeat(100),
            tur: if i < 25 { Tur::Kanal } else { Tur::Rol },
            son: 1_700_000_000,
        };
        let mut t = Teklif {
            aday: (0..EN_COK).map(aday).collect(),
            fazla: 7,
            ..Default::default()
        };
        let v = kart(&t, Some("1"));
        let yazi = v["embeds"][0]["description"].as_str().unwrap();
        assert!(yazi.chars().count() <= 4096, "{}", yazi.chars().count());
        let c = v["components"].as_array().unwrap();
        assert!(c.len() == 3 && c[0]["components"][0]["options"].as_array().unwrap().len() == 25);
        t.kalsin = t.aday.iter().map(|a| a.id.clone()).collect();
        let v = kart(&t, None);
        assert_eq!(v["components"][2]["components"][0]["disabled"], true);
    }

    #[test]
    fn geri_acarken_izinler_tasinir() {
        let c = json!({ "name": "a", "type": 0, "parent_id": "20", "topic": null, "permission_overwrites": [
            { "id": "30", "type": 0, "allow": "1024", "deny": "0" },
            { "id": "99", "type": 0, "allow": "1024", "deny": "0" },
            { "id": "u", "type": 1, "allow": "1024", "deny": "0" } ] });
        let yeni = HashMap::from([
            ("30".to_string(), "300".to_string()),
            ("20".to_string(), "200".to_string()),
        ]);
        let v = kanal_govdesi(&c, &yeni, &kume(&["g", "300"]));
        let idler: Vec<&str> = v["permission_overwrites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| metin(o, "id"))
            .collect();
        assert_eq!(idler, ["300", "u"]);
        assert_eq!(v["parent_id"], "200");
        assert!(v.get("topic").is_none());
    }
}
