// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! GMID Discord botu (Faz 11). Yalnız `GMID_BOT_TOKEN` doluysa açılır; boşsa sunucu botsuz çalışır.
//!
//! Ses odası oluşturucu: adında "oda kur" / "oda oluştur" / "oda aç" geçen ses kanalına giren kişiye
//! aynı kategoride kendine ait bir ses odası açılır ve oraya taşınır. Oda sahibi odasının adını, kişi
//! sınırını değiştirebilir, kişi çıkarabilir. Oda boşalınca silinir. Açılan odalar veritabanında tutulur:
//! bot kapalıyken boşalan odalar bir sonraki açılışta silinir.
//!
//! Bayrak tepkisiyle çeviri: bkz. `ceviri`.
//! Kayıt botu: bkz. `kayit` (denetim kaydı → "denetim-kaydı" kanalı).
//! Oyuncu aranıyor: bkz. `lfg` (`/lfg`, kart, ➕ Katıl ile odaya alma).
//! Müzik botu: bkz. `muzik` ve `api` (GMID Tool'dan gönderilen şarkılar, `/p`, `/s`, `/q`, `/dc`, düğmeli panel: `calar`).
//! Destek talepleri: bkz. `destek` (`/destek panel`, özel talep kanalı, döküm).
//! Yayıncılar: bkz. `yayin`.
//! Sunucu düzeni: bkz. `duzen` (`/kur öneri|yap`) ve `toparla` (`/kur düzenle`: sıralama, ilgisizleri silme).
//! İlk giriş ekranı (kural onayı, ilgi alanı seçimi): bkz. `giris` (`/kur giriş|kurallar`).
//! Oyun sunucularının canlı durumu: bkz. `oyun_durum` (`#sunucu-durumu`).
//! Gece temizliği: bkz. `temizlik` (bot komutları kanalı 03:00'te boşalır; `/sil`).
//! Duyurular: bkz. `duyuru` (ücretsiz oyunlar, Steam yama notları, GMID Tool sürümleri; `/yama`).

mod afis;
mod anket;
pub mod api;
pub(crate) mod bakiye;
mod blackjack;
mod calar;
mod ceviri;
mod cizim;
mod davet;
mod destek;
mod duello;
mod duello_oda;
mod duyuru;
mod duzen;
mod futbol;
mod giris;
mod istatistik;
mod karsilama;
mod kayit;
mod lfg;
mod lobi;
mod malikane;
pub mod masa_karti;
mod muzik;
mod oda;
mod odul;
mod oyun_durum;
mod profil;
mod puan;
mod slot;
mod temizlik;
mod toparla;
mod usak;
mod yardimci;
mod yayin;
mod yilbasi;
mod ytdlp;

use crate::Sunucu;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

const API: &str = "https://discord.com/api/v10";
const GECIT: &str = "wss://gateway.discord.gg/?v=10&encoding=json";

/// Deneme için başka adrese yönlendirilebilir (sahte Discord ile uçtan uca test).
fn adres(ad: &str, varsayilan: &str) -> String {
    std::env::var(ad).unwrap_or_else(|_| varsayilan.to_string())
}
/// GUILDS + GUILD_MODERATION + GUILD_VOICE_STATES (hiçbiri ayrıcalıklı değil).
/// Sunucular, moderasyon (denetim kaydı), ses durumları, sunucu mesajları, tepkiler (bayrakla çeviri).
const NIYETLER: u64 = 1 | (1 << 2) | (1 << 7) | (1 << 9) | (1 << 10);
/// Ayrıcalıklı niyetler (Developer Portal'da açılır): üyeler (katıldı/ayrıldı) ve mesaj içeriği (silinen
/// mesajın içeriği). Açık değilse Discord 4014 ile reddeder; bot onlarsız yeniden bağlanır.
const AYRICALIKLI: u64 = (1 << 1) | (1 << 15);
static AYRICALIK_VAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Bellekte tutulan son mesaj sayısı (silinen/düzenlenen mesajın içeriği için).
const MESAJ_BELLEGI: usize = 5000;
/// Davet bağlantısındaki izin: Yönetici. Bot kanal, rol, yasak, temizlik… her işi kendisi yapsın
/// (sahibin isteği). Rol sıralaması yine geçerli: botun rolü, yöneteceği rollerin üstünde olmalı.
pub const DAVET_IZINLERI: u64 = 1 << 3;
/// Oda sahibine verilen izinler: Kanalları Gör, Bağlan, Kanalı Yönet (ad, kişi sınırı), Üyeleri Taşı.
const SAHIP_IZINLERI: u64 = (1 << 10) | (1 << 20) | (1 << 4) | (1 << 24);
const SES_KANALI: u64 = 2;

#[derive(Clone, Debug, PartialEq)]
struct Kanal {
    sunucu: String,
    ad: String,
    tur: u64,
    ust: Option<String>,
    izinler: Value,
}

#[derive(Clone, Debug, PartialEq)]
struct Oda {
    sunucu: String,
    sahip: String,
}

#[derive(Default)]
struct Durum {
    kendi_id: String,
    /// Yardımcı müzik botlarının kimlikleri (kişi sayılmazlar).
    yardimcilar: HashSet<String>,
    kanallar: HashMap<String, Kanal>,
    /// (sunucu, kullanıcı) → bulunduğu ses kanalı.
    ses: HashMap<(String, String), String>,
    /// Botun açtığı odalar: kanal → sahibi.
    odalar: HashMap<String, Oda>,
    uygulama: String,
    /// Oyuncu arama ilanları: ilan (komutun etkileşim kimliği) → ilan.
    ilanlar: HashMap<String, lfg::Ilan>,
    /// Kişi → son ilanının zamanı (dakikada bir ilan).
    son_ilan: HashMap<String, i64>,
    /// Oyuncu arama panelinin altında biriken mesaj sayısı (kanal → sayı).
    panel_alti: HashMap<String, u32>,
    /// Sunucu rolleri (destek talebinde yetkilileri bulmak için).
    roller: HashMap<String, destek::Rol>,
    /// Sunucu → (ad, simge adresi): kayıt kartlarının başlığı.
    sunucular: HashMap<String, (String, Option<String>)>,
    /// Son mesajlar (kimlik → mesaj) ve geliş sırası.
    mesajlar: HashMap<String, kayit::Mesaj>,
    mesaj_sirasi: std::collections::VecDeque<String>,
    /// Bot temizliği yapılan kanallar → bitiş (ms): o arada silinenler kayda yazılmaz.
    temizlenen: HashMap<String, i64>,
    /// Sunucu → üye sayısı (karşılama kartındaki "N. sakin").
    uye_sayisi: HashMap<String, u64>,
}

#[derive(Debug, PartialEq)]
enum Is {
    OdaAc {
        sunucu: String,
        kullanici: String,
        ad: String,
        kur_kanal: String,
    },
    Tasi {
        sunucu: String,
        kullanici: String,
        kanal: String,
    },
    Sil {
        kanal: String,
    },
    Unut {
        kanal: String,
    },
    /// Kayıt kanalına mesaj.
    Yaz {
        kanal: String,
        govde: Value,
    },
    /// Çizilmiş afişli duyuru.
    YazAfis {
        kanal: String,
        kart: afis::Kart,
    },
    /// Etkileşime (komut, düğme) yanıt; 3 saniye içinde gitmeli.
    Cevap {
        id: String,
        token: String,
        govde: Value,
    },
    /// `/p şarkı`.
    MuzikCal {
        id: String,
        token: String,
        kullanici: String,
        kanal: String,
        sorgu: String,
    },
    /// Müzik panelindeki düğme.
    MuzikDugme {
        id: String,
        token: String,
        sunucu: String,
        kullanici: String,
        mesaj: String,
        eylem: String,
    },
    /// `/puan` ya da `/öner` (etkileşimin tamamı).
    Puan(Value),
    /// `/uşak …` (etkileşimin tamamı).
    Usak(Value),
    /// Kanalda bota seslenildi.
    Seslenis {
        kanal: String,
        mesaj: String,
        kisi: String,
        soru: String,
    },
    /// Mesaja bayrak tepkisi kondu.
    Cevir {
        kanal: String,
        mesaj: String,
        kisi: String,
        dil: &'static str,
    },
    /// `/futbol …` (etkileşimin tamamı).
    Futbol(Value),
    /// `/anket` komutu ya da anket düğmesi (etkileşimin tamamı).
    Anket(Value),
    /// `/bakiye [kişi]`.
    Bakiye {
        id: String,
        token: String,
        kim: String,
        ad: String,
        resim: Option<String>,
    },
    /// Müzik düğmelerinin simgeleri (uygulama emojileri).
    MuzikSimgeleri,
    /// Yeni üyeye karşılama kartı.
    Karsilama {
        kanal: String,
        uye: String,
        ad: String,
        resim: Option<String>,
        sira: Option<u64>,
    },
    /// `/düello` ya da kartındaki Kabul / Vazgeç (etkileşimin tamamı).
    Duello(Value),
    /// `/slot` ya da kartındaki "Yine çevir" (etkileşimin tamamı).
    Slot(Value),
    /// `/davet` ya da kartındaki "Bağlan" (etkileşimin tamamı).
    Davet(Value),
    /// Masa kartındaki "Masaya otur".
    MasaDugmesi(Value),
    /// `/blackjack` ya da kartındaki düğmeler (etkileşimin tamamı).
    Blackjack(Value),
    /// `/profil [kişi]` (etkileşimin tamamı).
    Profil(Value),
    Oduller(Value),
    /// `/istatistik [kişi]` (etkileşimin tamamı).
    Istatistik(Value),
    /// `/malikane` ya da kartındaki "Topla" (etkileşimin tamamı).
    Malikane(Value),
    /// Karşılama rol düğmesi (etkileşimin tamamı).
    KarsilamaRol(Value),
    /// Oda paneli işlemi.
    OdaAyar {
        id: String,
        token: String,
        sunucu: String,
        kanal: String,
        kullanici: String,
        islem: oda::Islem,
    },
    KomutKaydet {
        uygulama: String,
    },
    /// Botun profil resmini (resim değişince bir kez) ve adını koyar.
    Avatar {
        /// Botun şu an resmi yok: daha önce yüklenmiş görünse de yeniden yüklenir.
        yok: bool,
    },
    IlanAc {
        id: String,
    },
    /// `/yama ekle|çıkar|liste` (Steam'e soracağı için önce "düşünüyor" yanıtı, sonra düzenleme).
    Yama {
        id: String,
        token: String,
        sunucu: String,
        eylem: String,
        oyun: String,
    },
    /// `/yayın ekle|çıkar|liste` (Yama gibi: önce "düşünüyor", sonra düzenleme).
    Yayinci {
        id: String,
        token: String,
        sunucu: String,
        eylem: String,
        platform: String,
        kanal: String,
    },
    /// Bot bir sunucuyu ilk kez görünce GMID düzenini kendisi kurar (bir kez; var olana dokunmaz).
    OtoKurulum {
        sunucu: String,
    },
    /// Destek talebi işleri (panel, aç, kapat, ekle).
    Destek {
        id: String,
        token: String,
        talep: destek::Talep,
    },
    /// `/kur öneri|yap`.
    Kurulum {
        id: String,
        token: String,
        sunucu: String,
        eylem: String,
    },
    /// Temizlik kartındaki seçim ya da düğme (etkileşimin tamamı).
    Toparla(Value),
    /// `/kur kurallar` penceresinin yanıtı.
    Kurallar(Value),
    /// `/sil [adet]`.
    Temizle {
        id: String,
        token: String,
        kanal: String,
        adet: u64,
        /// Kanalı silip aynısını açar: her şey anında gider.
        hepsi: bool,
    },
    /// `/s`, `/q`, `/dc`.
    Muzik {
        id: String,
        token: String,
        sunucu: String,
        kullanici: String,
        eylem: String,
    },
    IlanGuncelle {
        id: String,
    },
    /// Kadro doldu / süre doldu: sahibine ses odasının sohbetinden sorulur.
    IlanSor {
        id: String,
    },
    /// Kapanan ilanın kartı silinir.
    IlanSil {
        id: String,
    },
    /// Oyuncu arama paneli kanalın en altında dursun.
    LfgPaneli {
        sunucu: String,
    },
    /// Bot yeniden başlamadan önce açık kalan ilan kartı: düğmeleri kaldırılır.
    EskiIlan {
        kanal: String,
        mesaj: String,
    },
}

/// "Oda kur" kanalı mı? Büyük/küçük harf ve baştaki simgeler önemsiz.
fn kur_kanali_mi(k: &Kanal) -> bool {
    if k.tur != SES_KANALI {
        return false;
    }
    let ad = k.ad.to_lowercase();
    [
        "oda kur",
        "odası kur",
        "odasi kur",
        "oda oluştur",
        "oda olustur",
        "oda aç",
        "oda ac",
    ]
    .iter()
    .any(|x| ad.contains(x))
}

/// "Sohbet Odası Kur": oyun odası değil, sohbet odası açar.
fn sohbet_odasi_mi(ad: &str) -> bool {
    ad.to_lowercase().contains("sohbet")
}

/// Türkçe iyelik eki: "Merkut" → "Merkut'un odası", "Ali" → "Ali'nin odası".
fn oda_adi(ad: &str) -> String {
    let ad: String = ad.trim().chars().take(80).collect();
    let kucuk = ad.to_lowercase();
    let unlu = |c: char| "aeıioöuü".contains(c);
    let son_unlu = kucuk.chars().rev().find(|&c| unlu(c));
    let ek = match son_unlu {
        Some('a' | 'ı') => "ın",
        Some('e' | 'i') => "in",
        Some('o' | 'u') => "un",
        Some('ö' | 'ü') => "ün",
        _ => return format!("🔊 {ad} · oda"),
    };
    let tampon = if kucuk.chars().last().is_some_and(unlu) {
        "n"
    } else {
        ""
    };
    format!("🔊 {ad}'{tampon}{ek} odası")
}

fn uye_adi(uye: &Value, kullanici: &str) -> String {
    let u = &uye["user"];
    [&uye["nick"], &u["global_name"], &u["username"]]
        .iter()
        .find_map(|v| v.as_str().filter(|s| !s.trim().is_empty()))
        .unwrap_or(kullanici)
        .to_string()
}

fn kanal_oku(v: &Value, sunucu: &str) -> Option<(String, Kanal)> {
    Some((
        v["id"].as_str()?.to_string(),
        Kanal {
            sunucu: v["guild_id"].as_str().unwrap_or(sunucu).to_string(),
            ad: v["name"].as_str().unwrap_or("").to_string(),
            tur: v["type"].as_u64().unwrap_or(0),
            ust: v["parent_id"].as_str().map(String::from),
            izinler: v["permission_overwrites"].clone(),
        },
    ))
}

impl Durum {
    /// Botun kendisi ya da yardımcı müzik botu mu?
    fn muzisyen_mi(&self, u: &str) -> bool {
        u == self.kendi_id || self.yardimcilar.contains(u)
    }

    fn bos_mu(&self, kanal: &str) -> bool {
        !self.ses.values().any(|k| k == kanal)
    }

    fn karsilama_kanali(&self, sunucu: &str) -> Option<String> {
        self.kanallar
            .iter()
            .filter(|(_, k)| k.sunucu == sunucu && karsilama::kanal_mi(&k.ad, k.tur))
            .map(|(id, _)| id.clone())
            .min()
    }

    fn kayit_kanali(&self, sunucu: &str) -> Option<String> {
        self.kanallar
            .iter()
            .filter(|(_, k)| k.sunucu == sunucu && kayit::kanal_mi(&k.ad, k.tur))
            .map(|(id, _)| id.clone())
            .min()
    }

    fn sahibin_odasi(&self, sunucu: &str, kullanici: &str) -> Option<String> {
        self.odalar
            .iter()
            .find(|(k, o)| {
                o.sunucu == sunucu && o.sahip == kullanici && self.kanallar.contains_key(*k)
            })
            .map(|(k, _)| k.clone())
    }

    /// Ağ geçidinden gelen bir olayı işler; yapılacak işleri döndürür.
    fn isle(&mut self, tur: &str, d: &Value) -> Vec<Is> {
        let mut isler = Vec::new();
        match tur {
            "READY" => {
                self.kendi_id = d["user"]["id"].as_str().unwrap_or("").to_string();
                self.uygulama = d["application"]["id"].as_str().unwrap_or("").to_string();
                if !self.uygulama.is_empty() {
                    isler.push(Is::KomutKaydet {
                        uygulama: self.uygulama.clone(),
                    });
                    isler.push(Is::Avatar {
                        yok: d["user"]["avatar"].is_null(),
                    });
                    isler.push(Is::MuzikSimgeleri);
                }
            }
            "INTERACTION_CREATE" if d["data"]["name"] == "yama" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    let alt = &d["data"]["options"][0];
                    isler.push(Is::Yama {
                        id: id.to_string(),
                        token: token.to_string(),
                        sunucu: d["guild_id"].as_str().unwrap_or("").to_string(),
                        eylem: alt["name"].as_str().unwrap_or("liste").to_string(),
                        oyun: alt["options"][0]["value"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
            "INTERACTION_CREATE" if d["data"]["name"] == "yayın" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    let alt = &d["data"]["options"][0];
                    let secenek = |ad: &str| {
                        alt["options"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .find(|o| o["name"] == ad)
                            .and_then(|o| o["value"].as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    isler.push(Is::Yayinci {
                        id: id.to_string(),
                        token: token.to_string(),
                        sunucu: d["guild_id"].as_str().unwrap_or("").to_string(),
                        eylem: alt["name"].as_str().unwrap_or("liste").to_string(),
                        platform: secenek("platform"),
                        kanal: secenek("kanal"),
                    });
                }
            }
            "INTERACTION_CREATE" if d["data"]["name"] == "kur" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    isler.push(Is::Kurulum {
                        id: id.to_string(),
                        token: token.to_string(),
                        sunucu: d["guild_id"].as_str().unwrap_or("").to_string(),
                        eylem: d["data"]["options"][0]["name"]
                            .as_str()
                            .unwrap_or("öneri")
                            .to_string(),
                    });
                }
            }
            "INTERACTION_CREATE" if d["data"]["name"] == "sil" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    let secenek = |ad: &str| {
                        d["data"]["options"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .find(|o| o["name"] == ad)
                            .map(|o| o["value"].clone())
                            .unwrap_or(Value::Null)
                    };
                    isler.push(Is::Temizle {
                        id: id.to_string(),
                        token: token.to_string(),
                        kanal: d["channel_id"].as_str().unwrap_or("").to_string(),
                        adet: secenek("adet").as_u64().unwrap_or(100).clamp(1, 1000),
                        hepsi: secenek("hepsi").as_bool().unwrap_or(false),
                    });
                }
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == "anket")
                    || (d["type"] == 3
                        && d["data"]["custom_id"]
                            .as_str()
                            .is_some_and(|c| c.starts_with("anket:"))) =>
            {
                isler.push(Is::Anket(d.clone()));
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == "malikane")
                    || (d["type"] == 3 && malikane::topla_sahibi(d).is_some()) =>
            {
                isler.push(Is::Malikane(d.clone()));
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == duello::AD)
                    || (d["type"] == 3 && duello::Dugme::oku(d).is_some()) =>
            {
                isler.push(Is::Duello(d.clone()));
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == "slot")
                    || (d["type"] == 3 && slot::yine(d).is_some()) =>
            {
                isler.push(Is::Slot(d.clone()));
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == "davet")
                    || (d["type"] == 3 && davet::dugme_mi(d)) =>
            {
                isler.push(Is::Davet(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 3 && masa_karti::dugme_mi(d) => {
                isler.push(Is::MasaDugmesi(d.clone()));
            }
            "INTERACTION_CREATE"
                if (d["type"] == 2 && d["data"]["name"] == "blackjack")
                    || (d["type"] == 3 && blackjack::dugme(d).is_some()) =>
            {
                isler.push(Is::Blackjack(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "istatistik" => {
                isler.push(Is::Istatistik(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "profil" => {
                isler.push(Is::Profil(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "ödüller" => {
                isler.push(Is::Oduller(d.clone()));
            }
            "INTERACTION_CREATE" if giris::form_mu(d) => {
                isler.push(Is::Kurallar(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 3 && toparla::dugme(d).is_some() => {
                isler.push(Is::Toparla(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 3 && karsilama::rol_secimi(d).is_some() => {
                isler.push(Is::KarsilamaRol(d.clone()));
            }
            "INTERACTION_CREATE"
                if d["type"] == 2
                    && (d["data"]["name"] == "puan" || d["data"]["name"] == "öner") =>
            {
                isler.push(Is::Puan(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "uşak" => {
                isler.push(Is::Usak(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "futbol" => {
                isler.push(Is::Futbol(d.clone()));
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "bakiye" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    let ben = &d["member"]["user"];
                    let hedef = d["data"]["options"][0]["value"].as_str();
                    let k = match hedef {
                        Some(h) => &d["data"]["resolved"]["users"][h],
                        None => ben,
                    };
                    let kim = hedef.or(ben["id"].as_str()).unwrap_or("").to_string();
                    isler.push(Is::Bakiye {
                        id: id.to_string(),
                        token: token.to_string(),
                        ad: k["global_name"]
                            .as_str()
                            .or(k["username"].as_str())
                            .unwrap_or("Üye")
                            .to_string(),
                        resim: kayit::avatar(k),
                        kim,
                    });
                }
            }
            "INTERACTION_CREATE" if d["type"] == 2 && d["data"]["name"] == "p" => {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    isler.push(Is::MuzikCal {
                        id: id.to_string(),
                        token: token.to_string(),
                        kullanici: d["member"]["user"]["id"].as_str().unwrap_or("").to_string(),
                        kanal: d["channel_id"].as_str().unwrap_or("").to_string(),
                        sorgu: d["data"]["options"][0]["value"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
            "INTERACTION_CREATE"
                if d["type"] == 2
                    && matches!(d["data"]["name"].as_str(), Some("s" | "q" | "dc")) =>
            {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    isler.push(Is::Muzik {
                        id: id.to_string(),
                        token: token.to_string(),
                        sunucu: d["guild_id"].as_str().unwrap_or("").to_string(),
                        kullanici: d["member"]["user"]["id"].as_str().unwrap_or("").to_string(),
                        eylem: match d["data"]["name"].as_str() {
                            Some("s") => "geç",
                            Some("dc") => "durdur",
                            _ => "sıra",
                        }
                        .to_string(),
                    });
                }
            }
            "INTERACTION_CREATE"
                if d["type"] == 3
                    && d["data"]["custom_id"]
                        .as_str()
                        .is_some_and(|c| c.starts_with("muzik:")) =>
            {
                if let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) {
                    isler.push(Is::MuzikDugme {
                        id: id.to_string(),
                        token: token.to_string(),
                        sunucu: d["guild_id"].as_str().unwrap_or("").to_string(),
                        kullanici: d["member"]["user"]["id"].as_str().unwrap_or("").to_string(),
                        mesaj: d["message"]["id"].as_str().unwrap_or("").to_string(),
                        eylem: d["data"]["custom_id"]
                            .as_str()
                            .unwrap_or("")
                            .trim_start_matches("muzik:")
                            .to_string(),
                    });
                }
            }
            "INTERACTION_CREATE" => {
                isler = match self.oda_etkilesim(d).or_else(|| self.destek_etkilesim(d)) {
                    Some(x) => x,
                    None => self.etkilesim(d, crate::db::simdi()),
                }
            }
            "GUILD_CREATE" => {
                let Some(g) = d["id"].as_str() else {
                    return isler;
                };
                let simge = d["icon"]
                    .as_str()
                    .map(|h| format!("https://cdn.discordapp.com/icons/{g}/{h}.png?size=128"));
                self.sunucular.insert(
                    g.to_string(),
                    (d["name"].as_str().unwrap_or("Sunucu").to_string(), simge),
                );
                if let Some(n) = d["member_count"].as_u64() {
                    self.uye_sayisi.insert(g.to_string(), n);
                }
                self.kanallar.retain(|_, k| k.sunucu != g);
                self.ses.retain(|(s, _), _| s != g);
                self.roller.retain(|_, r| r.sunucu != g);
                for r in d["roles"].as_array().into_iter().flatten() {
                    if let Some((id, rol)) = destek::rol_oku(r, g) {
                        self.roller.insert(id, rol);
                    }
                }
                for c in d["channels"].as_array().into_iter().flatten() {
                    if let Some((id, k)) = kanal_oku(c, g) {
                        self.kanallar.insert(id, k);
                    }
                }
                for v in d["voice_states"].as_array().into_iter().flatten() {
                    if let (Some(u), Some(c)) = (v["user_id"].as_str(), v["channel_id"].as_str()) {
                        self.ses
                            .insert((g.to_string(), u.to_string()), c.to_string());
                    }
                }
                isler.push(Is::OtoKurulum {
                    sunucu: g.to_string(),
                });
                // Bot kapalıyken silinen ya da boşalan odalar.
                for (kanal, o) in &self.odalar {
                    if o.sunucu != g {
                        continue;
                    }
                    if !self.kanallar.contains_key(kanal) {
                        isler.push(Is::Unut {
                            kanal: kanal.clone(),
                        });
                    } else if self.bos_mu(kanal) {
                        isler.push(Is::Sil {
                            kanal: kanal.clone(),
                        });
                    }
                }
            }
            "GUILD_DELETE" => {
                if let Some(g) = d["id"].as_str() {
                    self.kanallar.retain(|_, k| k.sunucu != g);
                    self.ses.retain(|(s, _), _| s != g);
                    self.roller.retain(|_, r| r.sunucu != g);
                }
            }
            "GUILD_ROLE_CREATE" | "GUILD_ROLE_UPDATE" => {
                if let Some((id, r)) =
                    destek::rol_oku(&d["role"], d["guild_id"].as_str().unwrap_or(""))
                {
                    self.roller.insert(id, r);
                }
            }
            "GUILD_ROLE_DELETE" => {
                if let Some(id) = d["role_id"].as_str() {
                    self.roller.remove(id);
                }
            }
            "GUILD_AUDIT_LOG_ENTRY_CREATE" => {
                let g = d["guild_id"].as_str().unwrap_or("");
                // Botun kendi açtığı odalardaki işleri (izin, ad, sınır) kayda düşmez.
                if d["user_id"].as_str() == Some(self.kendi_id.as_str())
                    && d["target_id"]
                        .as_str()
                        .is_some_and(|t| self.odalar.contains_key(t))
                {
                    return isler;
                }
                if let (Some(kanal), Some(govde)) =
                    (self.kayit_kanali(g), kayit::mesaj(d, &self.kendi_id))
                {
                    let (ad, simge) = self.sunucular.get(g).cloned().unwrap_or_default();
                    let govde = kayit::yazar(govde, &ad, simge);
                    isler.push(Is::Yaz { kanal, govde });
                }
            }
            "GUILD_MEMBER_ADD" | "GUILD_MEMBER_REMOVE" => {
                let g = d["guild_id"].as_str().unwrap_or("");
                let simdi = crate::db::simdi();
                let govde = if tur == "GUILD_MEMBER_ADD" {
                    kayit::uye_katildi(d, simdi)
                } else {
                    kayit::uye_ayrildi(d, simdi)
                };
                if let (Some(kanal), Some(govde)) = (self.kayit_kanali(g), govde) {
                    isler.push(Is::Yaz { kanal, govde });
                }
                let n = self.uye_sayisi.entry(g.to_string()).or_insert(0);
                if tur == "GUILD_MEMBER_ADD" {
                    *n += 1;
                } else {
                    *n = n.saturating_sub(1);
                }
                let sira = (*n > 0).then_some(*n);
                let u = &d["user"];
                if tur == "GUILD_MEMBER_ADD" && u["bot"] != true {
                    if let (Some(kanal), Some(uye)) = (self.karsilama_kanali(g), u["id"].as_str()) {
                        isler.push(Is::Karsilama {
                            kanal,
                            uye: uye.to_string(),
                            ad: d["nick"]
                                .as_str()
                                .or(u["global_name"].as_str())
                                .or(u["username"].as_str())
                                .unwrap_or("Yeni sakin")
                                .to_string(),
                            resim: kayit::avatar(u),
                            sira,
                        });
                    }
                }
            }
            "MESSAGE_REACTION_ADD" if !d["guild_id"].is_null() => {
                if let (Some(dil), Some(kanal), Some(mesaj), Some(kisi)) = (
                    d["emoji"]["name"].as_str().and_then(ceviri::dil),
                    d["channel_id"].as_str(),
                    d["message_id"].as_str(),
                    d["user_id"].as_str(),
                ) {
                    if d["member"]["user"]["bot"] != true && !self.muzisyen_mi(kisi) {
                        isler.push(Is::Cevir {
                            kanal: kanal.into(),
                            mesaj: mesaj.into(),
                            kisi: kisi.into(),
                            dil,
                        });
                    }
                }
            }
            "MESSAGE_CREATE" => {
                isler.extend(self.lfg_mesaj(d));
                if let Some((id, m)) = kayit::mesaj_oku(d) {
                    self.mesajlar.insert(id.clone(), m);
                    self.mesaj_sirasi.push_back(id);
                    while self.mesaj_sirasi.len() > MESAJ_BELLEGI {
                        if let Some(eski) = self.mesaj_sirasi.pop_front() {
                            self.mesajlar.remove(&eski);
                        }
                    }
                }
            }
            "MESSAGE_UPDATE" => {
                let (Some(id), Some(g)) = (d["id"].as_str(), d["guild_id"].as_str()) else {
                    return isler;
                };
                let Some(eski) = self.mesajlar.get(id).cloned() else {
                    return isler;
                };
                if let (Some(kanal), Some(govde)) = (
                    self.kayit_kanali(g),
                    kayit::mesaj_duzenlendi(d, &eski, crate::db::simdi()),
                ) {
                    isler.push(Is::Yaz { kanal, govde });
                }
                if let (Some(m), Some(c)) = (self.mesajlar.get_mut(id), d["content"].as_str()) {
                    m.icerik = c.to_string();
                }
            }
            "MESSAGE_DELETE" | "MESSAGE_DELETE_BULK" => {
                let (Some(g), Some(c)) = (d["guild_id"].as_str(), d["channel_id"].as_str()) else {
                    return isler;
                };
                let simdi = crate::db::simdi();
                let ids: Vec<String> = match tur {
                    "MESSAGE_DELETE" => d["id"].as_str().map(String::from).into_iter().collect(),
                    _ => d["ids"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect(),
                };
                let bilinen: Vec<(String, Option<kayit::Mesaj>)> = ids
                    .iter()
                    .map(|i| (i.clone(), self.mesajlar.remove(i)))
                    .collect();
                let temizlik = self.temizlenen.get(c).is_some_and(|t| *t > simdi);
                let Some(kanal) = self.kayit_kanali(g) else {
                    return isler;
                };
                // Kayıt kanalının kendisi ve bot temizliği yazılmaz.
                if kanal == c || temizlik {
                    return isler;
                }
                if tur == "MESSAGE_DELETE_BULK" {
                    isler.push(Is::Yaz {
                        kanal,
                        govde: kayit::toplu_silindi(c, ids.len(), simdi),
                    });
                } else if let Some((id, m)) = bilinen.into_iter().next() {
                    isler.push(Is::Yaz {
                        kanal,
                        govde: kayit::mesaj_silindi(&id, c, m.as_ref(), simdi),
                    });
                }
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                if let Some((id, k)) = kanal_oku(d, "") {
                    self.kanallar.insert(id, k);
                }
            }
            "CHANNEL_DELETE" => {
                if let Some(id) = d["id"].as_str() {
                    self.kanallar.remove(id);
                    isler.extend(self.lfg_kanal_silindi(id, crate::db::simdi()));
                    if self.odalar.contains_key(id) {
                        isler.push(Is::Unut {
                            kanal: id.to_string(),
                        });
                    }
                }
            }
            "VOICE_STATE_UPDATE" => {
                let (Some(g), Some(u)) = (d["guild_id"].as_str(), d["user_id"].as_str()) else {
                    return isler;
                };
                let anahtar = (g.to_string(), u.to_string());
                let eski = match d["channel_id"].as_str() {
                    Some(c) => self.ses.insert(anahtar, c.to_string()),
                    None => self.ses.remove(&anahtar),
                };
                let yeni = d["channel_id"].as_str();
                if eski.as_deref() == yeni {
                    return isler;
                }
                let bot =
                    d["member"]["user"]["bot"].as_bool().unwrap_or(false) || self.muzisyen_mi(u);
                isler.extend(self.lfg_ses(g, u, yeni, bot, crate::db::simdi()));
                if !bot {
                    if let (Some(kanal), Some(govde)) = (
                        self.kayit_kanali(g),
                        kayit::ses(&d["member"], u, eski.as_deref(), yeni, crate::db::simdi()),
                    ) {
                        isler.push(Is::Yaz { kanal, govde });
                    }
                }
                let mut donulen = None;
                if let Some(c) = yeni {
                    if !bot && self.kanallar.get(c).is_some_and(kur_kanali_mi) {
                        match self.sahibin_odasi(g, u) {
                            Some(oda) => {
                                donulen = Some(oda.clone());
                                isler.push(Is::Tasi {
                                    sunucu: g.to_string(),
                                    kullanici: u.to_string(),
                                    kanal: oda,
                                });
                            }
                            None => isler.push(Is::OdaAc {
                                sunucu: g.to_string(),
                                kullanici: u.to_string(),
                                ad: {
                                    let ad = oda_adi(&uye_adi(&d["member"], u));
                                    match self.kanallar.get(c) {
                                        Some(k) if sohbet_odasi_mi(&k.ad) => {
                                            ad.replacen('🔊', "💬", 1)
                                        }
                                        _ => ad,
                                    }
                                },
                                kur_kanal: c.to_string(),
                            }),
                        }
                    }
                }
                if let Some(e) = eski {
                    // Sahibi "Oda Kur"dan bu odaya geri alınıyor: şimdi silinirse kişi sesten düşer. Taşınamazsa
                    // `Is::Tasi` siler.
                    if self.odalar.contains_key(&e)
                        && self.bos_mu(&e)
                        && donulen.as_ref() != Some(&e)
                    {
                        isler.push(Is::Sil { kanal: e });
                    }
                }
            }
            _ => {}
        }
        isler
    }
}

/// Odayı açarken kullanılan izinler: "oda kur" kanalınınkiler (kategori gizliyse oda da gizli kalır)
/// ve oda sahibine ek izinler.
fn oda_izinleri(kur: Option<&Kanal>, sahip: &str) -> Value {
    let mut liste: Vec<Value> = kur
        .and_then(|k| k.izinler.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o["id"].as_str() != Some(sahip))
        .collect();
    liste.push(json!({ "id": sahip, "type": 1, "allow": SAHIP_IZINLERI.to_string(), "deny": "0" }));
    Value::Array(liste)
}

struct Rest {
    ajan: ureq::Agent,
    yetki: String,
    /// İnternet kesikken gönderilemeyen duyurular; dakikada bir sırayla yeniden denenir.
    bekleyen: Mutex<std::collections::VecDeque<Bekleyen>>,
}

struct Bekleyen {
    kanal: String,
    govde: Value,
    dosya: Option<(&'static str, Arc<Vec<u8>>)>,
    /// Bundan sonra yazmanın anlamı kalmaz ("yayında", "gol").
    son: Instant,
}

/// Bekleyen duyuru sınırı: uzun kesintiden sonra kanallar dolmasın.
const EN_COK_BEKLEYEN: usize = 40;

/// Yeniden denemenin yararı yok mu (izin yok, kanal silinmiş…)? İnternet ve sunucu hataları geçicidir.
fn kalici_hata(e: &str) -> bool {
    e.starts_with("HTTP 4")
}

/// Bir kez yazılacak duyuru: yanıtı kaybolan istek yinelenirse Discord ikinci mesajı açmaz.
fn tek_sefer(mut govde: Value, kimlik: &str) -> Value {
    govde["nonce"] = kimlik.chars().take(25).collect::<String>().into();
    govde["enforce_nonce"] = true.into();
    govde
}

impl Rest {
    fn new(token: &str) -> Rest {
        Rest {
            ajan: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(15)))
                .http_status_as_error(false)
                .build()
                .into(),
            yetki: format!("Bot {token}"),
            bekleyen: Mutex::default(),
        }
    }

    /// Kanala duyuru: internet yoksa kaybolmaz, `omur` içinde gelirse yazılır. Bekleyen varsa sırasını bozmaz.
    fn duyur(
        &self,
        kanal: &str,
        govde: Value,
        dosya: Option<(&'static str, Arc<Vec<u8>>)>,
        omur: Duration,
    ) -> Result<(), String> {
        let mut r = [0u8; 12];
        let _ = getrandom::fill(&mut r);
        let kimlik: String = r.iter().map(|b| format!("{b:02x}")).collect();
        let b = Bekleyen {
            kanal: kanal.into(),
            govde: tek_sefer(govde, &kimlik),
            dosya,
            son: Instant::now() + omur,
        };
        if self.sira().is_empty() {
            match self.gonder(&b) {
                Err(e) if !kalici_hata(&e) => eprintln!("[bot] Duyuru bekletiliyor: {e}"),
                r => return r,
            }
        }
        let mut s = self.sira();
        if s.len() >= EN_COK_BEKLEYEN {
            s.pop_front();
        }
        s.push_back(b);
        Ok(())
    }

    fn sira(&self) -> std::sync::MutexGuard<'_, std::collections::VecDeque<Bekleyen>> {
        self.bekleyen.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn gonder(&self, b: &Bekleyen) -> Result<(), String> {
        let yol = format!("/channels/{}/messages", b.kanal);
        match &b.dosya {
            Some((ad, p)) => self.iste_dosya("POST", &yol, &b.govde, ad, p),
            None => self.iste("POST", &yol, Some(&b.govde)),
        }
        .map(|_| ())
    }

    /// Bekleyen duyuruları sırayla yazar; internet hâlâ yoksa ilkinde durur.
    fn bekleyenleri_yaz(&self) {
        loop {
            let Some(b) = self.sira().pop_front() else {
                return;
            };
            if Instant::now() >= b.son {
                continue;
            }
            if let Err(e) = self.gonder(&b) {
                if !kalici_hata(&e) {
                    self.sira().push_front(b);
                    return;
                }
                eprintln!("[bot] Bekleyen duyuru yazılamadı: {e}");
            }
        }
    }

    /// Tek istek; hız sınırına takılırsa bir kez bekleyip yeniden dener. Başarılıysa yanıt gövdesi.
    fn iste(&self, yontem: &str, yol: &str, govde: Option<&Value>) -> Result<Value, String> {
        for _ in 0..2 {
            let url = format!("{}{yol}", adres("GMID_BOT_API", API));
            let r = match (yontem, govde) {
                ("POST", Some(b)) => self
                    .ajan
                    .post(&url)
                    .header("Authorization", &self.yetki)
                    .send_json(b),
                ("PUT", Some(b)) => self
                    .ajan
                    .put(&url)
                    .header("Authorization", &self.yetki)
                    .send_json(b),
                ("PATCH", Some(b)) => self
                    .ajan
                    .patch(&url)
                    .header("Authorization", &self.yetki)
                    .send_json(b),
                ("GET", _) => self
                    .ajan
                    .get(&url)
                    .header("Authorization", &self.yetki)
                    .call(),
                _ => self
                    .ajan
                    .delete(&url)
                    .header("Authorization", &self.yetki)
                    .call(),
            };
            let mut r = r.map_err(|e| e.to_string())?;
            let kod = r.status().as_u16();
            let v: Value = r.body_mut().read_json().unwrap_or(Value::Null);
            if kod == 429 {
                let bekle = v["retry_after"].as_f64().unwrap_or(1.0).clamp(0.1, 30.0);
                std::thread::sleep(Duration::from_secs_f64(bekle));
                continue;
            }
            if (200..300).contains(&kod) {
                return Ok(v);
            }
            let mesaj = v["message"].as_str().unwrap_or("bilinmeyen hata");
            return Err(format!("HTTP {kod}: {mesaj}"));
        }
        Err("hız sınırı".into())
    }

    /// Dosyalı istek (multipart): `payload_json` + `files[0]`.
    fn iste_dosya(
        &self,
        yontem: &str,
        yol: &str,
        govde: &Value,
        ad: &str,
        dosya: &[u8],
    ) -> Result<Value, String> {
        let sinir = format!(
            "gmid{:016x}",
            crate::db::simdi() as u64 ^ 0x9E37_79B9_7F4A_7C15
        );
        let mime = if ad.ends_with(".jpg") {
            "image/jpeg"
        } else {
            "image/png"
        };
        let mut b = Vec::with_capacity(dosya.len() + 1024);
        b.extend_from_slice(
            format!(
                "--{sinir}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n{govde}\r\n--{sinir}\r\nContent-Disposition: form-data; name=\"files[0]\"; filename=\"{ad}\"\r\nContent-Type: {mime}\r\n\r\n"
            )
            .as_bytes(),
        );
        b.extend_from_slice(dosya);
        b.extend_from_slice(format!("\r\n--{sinir}--\r\n").as_bytes());
        let tur = format!("multipart/form-data; boundary={sinir}");
        for _ in 0..2 {
            let url = format!("{}{yol}", adres("GMID_BOT_API", API));
            let r = if yontem == "PATCH" {
                self.ajan
                    .patch(&url)
                    .header("Authorization", &self.yetki)
                    .header("Content-Type", &tur)
                    .send(&b[..])
            } else {
                self.ajan
                    .post(&url)
                    .header("Authorization", &self.yetki)
                    .header("Content-Type", &tur)
                    .send(&b[..])
            };
            let mut r = r.map_err(|e| e.to_string())?;
            let kod = r.status().as_u16();
            let v: Value = r.body_mut().read_json().unwrap_or(Value::Null);
            if kod == 429 {
                let bekle = v["retry_after"].as_f64().unwrap_or(1.0).clamp(0.1, 30.0);
                std::thread::sleep(Duration::from_secs_f64(bekle));
                continue;
            }
            if (200..300).contains(&kod) {
                return Ok(v);
            }
            return Err(format!(
                "HTTP {kod}: {}",
                v["message"].as_str().unwrap_or("bilinmeyen hata")
            ));
        }
        Err("hız sınırı".into())
    }
}

struct Bot {
    s: Arc<Sunucu>,
    rest: Rest,
    durum: Mutex<Durum>,
    /// Müzisyenler: ilki botun kendisi, ötekiler `GMID_MUZIK2_TOKEN` ile gelen yardımcılar.
    muzikler: Vec<muzik::Muzik>,
    usak: usak::Usak,
    ceviri: ceviri::Ceviri,
    /// Sıradaki işler ayrı bir iş parçacığında; müzik işleri bu çalışma zamanında yürür.
    rt: tokio::runtime::Handle,
}

pub use odul::kart as odul_karti;

/// Şu an bir sunucuda müzik çalıyor mu (güncelleme o sırada beklesin).
pub fn muzik_caliyor() -> bool {
    BOT.get()
        .is_some_and(|b| b.muzikler.iter().any(|m| m.calisiyor()))
}

/// Botun bütün eğik çizgi komutları (uşak dışında; o yalnız anahtar varsa eklenir).
fn tum_komutlar() -> Vec<Value> {
    let mut a = lfg::komutlar().as_array().cloned().unwrap_or_default();
    a.extend(muzik::komutlar());
    a.extend([
        bakiye::komut(),
        malikane::komut(),
        slot::komut(),
        davet::komut(),
        blackjack::komut(),
        profil::komut(),
        istatistik::komut(),
        odul::komut(),
        duello::komut(),
        anket::komut(),
        futbol::komut(),
    ]);
    a.extend(puan::komutlar());
    a.extend([
        duyuru::komut(),
        yayin::komut(),
        destek::komut(),
        temizlik::komut(),
        duzen::komut(),
    ]);
    a
}

fn usakla(is: impl FnOnce(&Bot) + Send + 'static) {
    if let Some(b) = BOT.get().cloned() {
        std::thread::spawn(move || is(&b));
    }
}

/// Müzik adresleri (`api`) bota buradan ulaşır.
static BOT: std::sync::OnceLock<Arc<Bot>> = std::sync::OnceLock::new();

/// Botun bulunduğu Discord sunucularının kimlikleri (bot kapalıysa boş).
pub fn sunuculari() -> Vec<String> {
    BOT.get()
        .map(|b| b.durum().sunucular.keys().cloned().collect())
        .unwrap_or_default()
}

/// Yönetim panelinden: kişiyi botun bulunduğu bütün Discord sunucularından yasaklar (ya da yasağı kaldırır),
/// kayıt kanalına not düşer. Kaç sunucuda yapıldığını döndürür.
pub fn discord_yasak(
    kullanici: &str,
    sebep: &str,
    yasakla: bool,
    yonetici: &str,
) -> Result<usize, String> {
    let bot = BOT
        .get()
        .ok_or("GMID botu açık değil (sunucu ayarında GMID_BOT_TOKEN yok)")?;
    if !kullanici.chars().all(|c| c.is_ascii_digit()) || kullanici.is_empty() {
        return Err("Geçersiz Discord kimliği".into());
    }
    let sunucular: Vec<(String, Option<String>)> = {
        let d = bot.durum();
        let mut s: Vec<String> = d.kanallar.values().map(|k| k.sunucu.clone()).collect();
        s.sort();
        s.dedup();
        s.into_iter()
            .map(|g| {
                let k = d.kayit_kanali(&g);
                (g, k)
            })
            .collect()
    };
    if sunucular.is_empty() {
        return Err("Bot hiçbir sunucuda değil".into());
    }
    let mut tamam = 0;
    let mut son_hata = String::new();
    for (g, kayit) in sunucular {
        let yol = format!("/guilds/{g}/bans/{kullanici}");
        let r = if yasakla {
            bot.rest
                .iste("PUT", &yol, Some(&json!({ "delete_message_seconds": 0 })))
        } else {
            bot.rest.iste("DELETE", &yol, None)
        };
        match r {
            Ok(_) => {
                tamam += 1;
                if let Some(k) = kayit {
                    let metin = if yasakla {
                        format!("🔨 <@{kullanici}> GMID Altın Salonu yönetiminden **{yonetici}** tarafından yasaklandı. Sebep: {sebep}")
                    } else {
                        format!(
                            "♻️ <@{kullanici}> için yasak **{yonetici}** tarafından kaldırıldı."
                        )
                    };
                    let _ = bot.rest.iste(
                        "POST",
                        &format!("/channels/{k}/messages"),
                        Some(&json!({ "content": metin, "allowed_mentions": { "parse": [] } })),
                    );
                }
            }
            Err(e) => son_hata = e,
        }
    }
    if tamam == 0 {
        return Err(format!("yapılamadı ({son_hata}). Botun Üyeleri Yasakla izni var mı, rolü kişinin rolünden yukarıda mı?"));
    }
    Ok(tamam)
}

impl Bot {
    /// İlan kartını lobi resmiyle gönderir/günceller; resim gitmezse resimsiz kart.
    fn ilan_yaz(&self, yontem: &str, yol: &str, id: &str, i: &lfg::Ilan) -> Result<Value, String> {
        let kart = lfg::kart(id, i);
        let png = self.lobi_resmi(i);
        match self
            .rest
            .iste_dosya(yontem, yol, &kart, lfg::LOBI_DOSYASI, &png)
        {
            Ok(v) => Ok(v),
            Err(e) => {
                eprintln!("[bot] Lobi resmi gönderilemedi ({e}); resimsiz kart.");
                let mut k = kart;
                k["embeds"][0].as_object_mut().map(|e| e.remove("image"));
                k["attachments"] = json!([]);
                self.rest.iste(yontem, yol, Some(&k))
            }
        }
    }

    /// Kişinin bulunduğu (sunucu, ses kanalı).
    fn ses_kanali(&self, kullanici: &str) -> Option<(String, String)> {
        self.durum()
            .ses
            .iter()
            .find(|((_, u), _)| u == kullanici)
            .map(|((g, _), c)| (g.clone(), c.clone()))
    }

    /// Kanalda bot dışında kaç kişi var.
    fn dinleyici(&self, sunucu: &str, kanal: &str) -> usize {
        let d = self.durum();
        d.ses
            .iter()
            .filter(|((g, u), c)| g == sunucu && *c == kanal && !d.muzisyen_mi(u))
            .count()
    }

    fn kanal_adi(&self, kanal: &str) -> String {
        self.durum()
            .kanallar
            .get(kanal)
            .map(|k| k.ad.clone())
            .unwrap_or_else(|| "ses kanalı".into())
    }

    fn durum(&self) -> std::sync::MutexGuard<'_, Durum> {
        self.durum.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn oda_kaydet(&self, kanal: &str, o: &Oda) {
        let _ = self.s.db().0.execute(
            "INSERT OR REPLACE INTO bot_odalar (kanal, sunucu, sahip, acilis) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![kanal, o.sunucu, o.sahip, crate::db::simdi()],
        );
        self.durum().odalar.insert(kanal.to_string(), o.clone());
    }

    fn oda_unut(&self, kanal: &str) {
        let _ = self
            .s
            .db()
            .0
            .execute("DELETE FROM bot_odalar WHERE kanal = ?1", [kanal]);
        self.durum().odalar.remove(kanal);
    }

    fn tasi(&self, sunucu: &str, kullanici: &str, kanal: &str) -> Result<Value, String> {
        self.rest.iste(
            "PATCH",
            &format!("/guilds/{sunucu}/members/{kullanici}"),
            Some(&json!({ "channel_id": kanal })),
        )
    }

    fn sil(&self, kanal: &str) {
        // Bu arada biri girdiyse silme.
        if !self.durum().bos_mu(kanal) {
            return;
        }
        match self
            .rest
            .iste("DELETE", &format!("/channels/{kanal}"), None)
        {
            Ok(_) => eprintln!("[bot] Boşalan oda silindi ({kanal})"),
            // 10003: kanal zaten yok.
            Err(e) if e.starts_with("HTTP 404") => {}
            Err(e) => {
                eprintln!("[bot] Oda silinemedi ({kanal}): {e}");
                return;
            }
        }
        self.oda_unut(kanal);
    }

    fn calistir(&self, is: Is) {
        match is {
            Is::Unut { kanal } => self.oda_unut(&kanal),
            Is::Karsilama {
                kanal,
                uye,
                ad,
                resim,
                sira,
            } => self.karsilama(&kanal, &uye, &ad, resim, sira),
            Is::Malikane(d) => self.malikane(&d),
            Is::Slot(d) => self.slot(&d),
            Is::Davet(d) => self.davet(&d),
            Is::MasaDugmesi(d) => self.masa_dugmesi(&d),
            Is::Blackjack(d) => self.blackjack(&d),
            Is::Profil(d) => self.profil(&d),
            Is::Oduller(d) => self.oduller(&d),
            Is::Istatistik(d) => self.istatistik(&d),
            Is::Duello(d) => self.duello(&d),
            Is::KarsilamaRol(d) => self.karsilama_rol(&d),
            Is::Cevap { id, token, govde } => {
                let yol = format!("/interactions/{id}/{token}/callback");
                if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
                    eprintln!("[bot] Yanıt verilemedi: {e}");
                }
            }
            Is::KomutKaydet { uygulama } => {
                let yol = format!("/applications/{uygulama}/commands");
                let mut komutlar = tum_komutlar();
                if usak::acik() {
                    komutlar.push(usak::komut());
                }
                let komutlar = Value::Array(komutlar);
                match self.rest.iste("PUT", &yol, Some(&komutlar)) {
                    Ok(_) => eprintln!("[bot] Eğik çizgi komutları hazır"),
                    Err(e) => eprintln!("[bot] Komutlar kaydedilemedi: {e}"),
                }
            }
            Is::Avatar { yok } => {
                self.avatar_yukle(yok);
                self.adini_koy();
            }
            Is::MuzikSimgeleri => self.muzik_simgeleri(),
            Is::Anket(d) => self.anket(&d),
            // Yanıt uzun sürebilir: diğer işler beklemesin.
            Is::Usak(d) => usakla(move |b| b.usak_komutu(&d)),
            Is::Seslenis {
                kanal,
                mesaj,
                kisi,
                soru,
            } => usakla(move |b| b.usak_seslenis(&kanal, &mesaj, &kisi, &soru)),
            Is::Cevir {
                kanal,
                mesaj,
                kisi,
                dil,
            } => usakla(move |b| b.cevir(&kanal, &mesaj, &kisi, dil)),
            Is::Futbol(d) => self.futbol_komutu(&d),
            Is::Puan(d) => self.puan_komutu(&d),
            Is::Bakiye {
                id,
                token,
                kim,
                ad,
                resim,
            } => self.bakiye_komutu(&id, &token, &kim, &ad, resim),
            Is::MuzikCal {
                id,
                token,
                kullanici,
                kanal,
                sorgu,
            } => self.muzik_cal(&id, &token, &kullanici, &kanal, sorgu),
            Is::MuzikDugme {
                id,
                token,
                sunucu,
                kullanici,
                mesaj,
                eylem,
            } => self.muzik_dugme(&id, &token, &sunucu, &kullanici, &mesaj, &eylem),
            Is::OdaAyar {
                id,
                token,
                sunucu,
                kanal,
                kullanici,
                islem,
            } => self.oda_ayar(&id, &token, &sunucu, &kanal, &kullanici, islem),
            Is::Destek { id, token, talep } => self.destek(id, token, talep),
            Is::Kurulum {
                id,
                token,
                sunucu,
                eylem,
            } => self.kurulum(&id, &token, &sunucu, &eylem),
            Is::OtoKurulum { sunucu } => {
                self.oto_kurulum(&sunucu);
                self.oto_duzen(&sunucu);
                self.lfg_paneli(&sunucu, false);
            }
            Is::Toparla(d) => self.toparla_dugmesi(&d),
            Is::Kurallar(d) => self.kural_kaydet(&d),
            Is::Temizle {
                id,
                token,
                kanal,
                adet,
                hepsi,
            } => {
                if hepsi {
                    self.kanali_yenile_komutu(&id, &token, kanal)
                } else {
                    self.temizle_komutu(&id, &token, kanal, adet as usize)
                }
            }
            Is::Muzik {
                id,
                token,
                sunucu,
                kullanici,
                eylem,
            } => {
                let calici = self.odadaki_muzisyen(&sunucu, &kullanici);
                let metin = match (eylem.as_str(), calici) {
                    ("geç" | "durdur", None) => {
                        "Müziği yalnız botla aynı odadakiler yönetebilir.".to_string()
                    }
                    ("geç", Some(i)) => {
                        self.rt.block_on(self.muzikler[i].gec(&sunucu));
                        "⏭️ Sıradaki şarkıya geçildi.".to_string()
                    }
                    ("durdur", Some(i)) => {
                        self.rt.block_on(self.muzikler[i].durdur(&sunucu));
                        "⏹️ Müzik durduruldu.".to_string()
                    }
                    (_, i) => self.sira_yazisi(&sunucu, i),
                };
                let govde = json!({ "type": 4, "data": {
                    "content": metin, "flags": 64, "allowed_mentions": { "parse": [] } } });
                let yol = format!("/interactions/{id}/{token}/callback");
                if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
                    eprintln!("[bot] Yanıt verilemedi: {e}");
                }
                if let Some(i) = calici {
                    self.muzik_paneli(i, &sunucu);
                }
            }
            Is::IlanAc { id } => {
                let Some(i) = self.durum().ilanlar.get(&id).cloned() else {
                    return;
                };
                let yol = format!("/channels/{}/messages", i.kanal);
                match self.ilan_yaz("POST", &yol, &id, &i) {
                    Ok(v) => {
                        let Some(m) = v["id"].as_str() else { return };
                        let _ = self.s.db().0.execute(
                            "INSERT OR REPLACE INTO bot_ilanlar (id, kanal, mesaj) VALUES (?1, ?2, ?3)",
                            [&id, &i.kanal, m],
                        );
                        if let Some(i) = self.durum().ilanlar.get_mut(&id) {
                            i.mesaj = Some(m.to_string());
                        }
                        eprintln!("[bot] Oyuncu ilanı: {} · {}", i.sahip_ad, i.oyun);
                        self.lfg_paneli(&i.sunucu, true);
                    }
                    Err(e) => {
                        eprintln!("[bot] İlan kartı gönderilemedi: {e} (botun o kanala yazma izni var mı?)");
                        self.durum().ilanlar.remove(&id);
                    }
                }
            }
            Is::IlanGuncelle { id } => {
                let Some(i) = self.durum().ilanlar.get(&id).cloned() else {
                    return;
                };
                if let Some(m) = &i.mesaj {
                    let yol = format!("/channels/{}/messages/{m}", i.kanal);
                    if let Err(e) = self.ilan_yaz("PATCH", &yol, &id, &i) {
                        eprintln!("[bot] İlan kartı güncellenemedi: {e}");
                    }
                }
            }
            Is::IlanSor { id } => self.ilan_sor(&id),
            Is::IlanSil { id } => self.ilan_sil(&id),
            Is::LfgPaneli { sunucu } => self.lfg_paneli(&sunucu, true),
            Is::EskiIlan { kanal, mesaj } => {
                self.kart_sil(&kanal, &mesaj);
            }
            Is::Yaz { kanal, govde } => {
                let omur = Duration::from_secs(3 * 3600);
                if let Err(e) = self.rest.duyur(&kanal, govde, None, omur) {
                    eprintln!("[bot] Kanala yazılamadı: {e} (botun o kanalı görme, Mesaj Gönder ve Bağlantı Yerleştir izni var mı?)");
                }
            }
            Is::YazAfis { kanal, kart } => {
                if let Err(e) = self.kart_gonder(&kanal, &kart) {
                    eprintln!("[bot] Duyuru yazılamadı: {e} (botun o kanalda Mesaj Gönder, Bağlantı Yerleştir ve Dosya Ekle izni var mı?)");
                }
            }
            Is::Sil { kanal } => self.sil(&kanal),
            Is::Yama {
                id,
                token,
                sunucu,
                eylem,
                oyun,
            } => {
                let bekle = json!({ "type": 5, "data": { "flags": 64 } });
                let yol = format!("/interactions/{id}/{token}/callback");
                if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
                    return;
                }
                let on = self.kanal_yoksa_kur(&sunucu, &eylem, "yama-notları");
                let metin = on + &self.yama_komutu(&eylem, &oyun);
                let uyg = self.durum().uygulama.clone();
                let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
                let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
                if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde)) {
                    eprintln!("[bot] Yanıt verilemedi: {e}");
                }
            }
            Is::Yayinci {
                id,
                token,
                sunucu,
                eylem,
                platform,
                kanal,
            } => {
                let bekle = json!({ "type": 5, "data": { "flags": 64 } });
                let yol = format!("/interactions/{id}/{token}/callback");
                if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
                    return;
                }
                let on = self.kanal_yoksa_kur(&sunucu, &eylem, "yayın-bildirim");
                let metin = on + &self.yayinci_komutu(&eylem, &platform, &kanal);
                let uyg = self.durum().uygulama.clone();
                let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
                let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
                if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde)) {
                    eprintln!("[bot] Yanıt verilemedi: {e}");
                }
            }
            Is::Tasi {
                sunucu,
                kullanici,
                kanal,
            } => {
                if let Err(e) = self.tasi(&sunucu, &kullanici, &kanal) {
                    eprintln!("[bot] Kişi odasına taşınamadı: {e}");
                    // Bot odası boş kaldıysa kapanır (içinde biri varsa `sil` dokunmaz).
                    if self.durum().odalar.contains_key(&kanal) {
                        self.sil(&kanal);
                    }
                }
            }
            Is::OdaAc {
                sunucu,
                kullanici,
                ad,
                kur_kanal,
            } => {
                let kur = self.durum().kanallar.get(&kur_kanal).cloned();
                // Sahibin kaydettiği ayar varsa oda onunla açılır.
                let kayit = self.oda_kayit(&sunucu, &kullanici).unwrap_or_default();
                let ad = kayit.ad.clone().unwrap_or(ad);
                let mut govde = json!({
                    "name": ad,
                    "type": SES_KANALI,
                    "user_limit": kayit.sinir,
                    "permission_overwrites": oda::kayitla_izinler(
                        oda_izinleri(kur.as_ref(), &kullanici),
                        &sunucu,
                        &kayit
                    ),
                });
                if let Some(ust) = kur.as_ref().and_then(|k| k.ust.clone()) {
                    govde["parent_id"] = json!(ust);
                }
                let yol = format!("/guilds/{sunucu}/channels");
                let yanit = self.rest.iste("POST", &yol, Some(&govde)).or_else(|e| {
                    // Botun "Rolleri Yönet" izni yoksa sahibe ek izin verilemez: odayı izinsiz aç.
                    eprintln!("[bot] Oda sahibine izin verilemedi ({e}); izinsiz açılıyor");
                    govde["permission_overwrites"] =
                        kur.as_ref().map(|k| k.izinler.clone()).unwrap_or(json!([]));
                    self.rest.iste("POST", &yol, Some(&govde))
                });
                let kanal = match yanit {
                    Ok(v) => match v["id"].as_str() {
                        Some(id) => id.to_string(),
                        None => return,
                    },
                    Err(e) => {
                        eprintln!("[bot] Oda açılamadı: {e} (botun Kanalları Yönet izni var mı?)");
                        return;
                    }
                };
                self.oda_kaydet(
                    &kanal,
                    &Oda {
                        sunucu: sunucu.clone(),
                        sahip: kullanici.clone(),
                    },
                );
                eprintln!("[bot] Oda açıldı: {ad}");
                if let Err(e) = self.tasi(&sunucu, &kullanici, &kanal) {
                    // Kişi bu arada çıktıysa oda boş kalmasın.
                    eprintln!("[bot] Kişi odaya taşınamadı ({e}); oda siliniyor");
                    self.sil(&kanal);
                    return;
                }
                // Odanın kendi sohbetine kontrol paneli (sahibi etiketlenir).
                if let Some(h) = self.oda_hali(&sunucu, &kanal, None) {
                    let mut m = oda::panel(&h);
                    m["content"] = json!(format!("<@{kullanici}>"));
                    m["allowed_mentions"] = json!({ "users": [kullanici] });
                    let _ =
                        self.rest
                            .iste("POST", &format!("/channels/{kanal}/messages"), Some(&m));
                }
            }
        }
    }
}

enum Son {
    /// Yeniden bağlanılabilir.
    Kopukluk(String),
    /// Yanlış şifre, izin verilmeyen niyet…: yeniden denemenin anlamı yok.
    Kalici(String),
}

/// Discord ağ geçidine bağlanır. Süre sınırı şart: internet yarım koptuğunda bağlantı isteği hiç dönmeyebilir ve
/// bot sunucu yeniden başlatılana kadar kapalı kalırdı.
async fn gecide_baglan() -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    String,
> {
    let istek = tokio_tungstenite::connect_async(adres("GMID_BOT_GECIT", GECIT));
    match tokio::time::timeout(Duration::from_secs(20), istek).await {
        Ok(Ok((ws, _))) => Ok(ws),
        Ok(Err(e)) => Err(format!("bağlanılamadı: {e}")),
        Err(_) => Err("bağlanılamadı: Discord yanıt vermiyor".into()),
    }
}

async fn baglan(bot: &Arc<Bot>, token: &str, kuyruk: &std::sync::mpsc::Sender<Is>) -> Son {
    let ws = match gecide_baglan().await {
        Ok(ws) => ws,
        Err(e) => return Son::Kopukluk(e),
    };
    let (mut tx, mut rx) = ws.split();
    // Müzik botunun ses kanalına girme/çıkma istekleri (op 4) bu bağlantıdan gider.
    let (gtx, mut grx) = tokio::sync::mpsc::unbounded_channel::<String>();
    *bot.muzikler[0]
        .gecit
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(gtx);
    let mut sira: Option<u64> = None;
    let mut cevap_geldi = true;
    let mut kalp: Option<tokio::time::Interval> = None;
    let son_selam = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let kalp_yok = kalp.is_none();
        let atis = async {
            match kalp.as_mut() {
                Some(k) => {
                    k.tick().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        tokio::select! {
            // Bağlandı ama Discord hiç selam vermedi: kalp atışı da olmadığı için sonsuza kadar beklenirdi.
            _ = tokio::time::sleep_until(son_selam), if kalp_yok => {
                return Son::Kopukluk("Discord selam vermedi".into());
            }
            _ = atis => {
                if !cevap_geldi {
                    return Son::Kopukluk("Discord yanıt vermiyor".into());
                }
                cevap_geldi = false;
                let m = json!({ "op": 1, "d": sira }).to_string();
                if tx.send(Message::Text(m.into())).await.is_err() {
                    return Son::Kopukluk("gönderilemedi".into());
                }
            }
            Some(m) = grx.recv() => {
                if tx.send(Message::Text(m.into())).await.is_err() {
                    return Son::Kopukluk("gönderilemedi".into());
                }
            }
            m = rx.next() => {
                let metin = match m {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(c))) => {
                        let kod = c.as_ref().map(|c| u16::from(c.code)).unwrap_or(0);
                        return match kod {
                            4004 => Son::Kalici("bot şifresi (token) yanlış".into()),
                            4014 if AYRICALIK_VAR.swap(false, std::sync::atomic::Ordering::Relaxed) => {
                                eprintln!("[bot] Üye ve mesaj içeriği izinleri kapalı; onlarsız devam ediliyor. \
                                    Üye katıldı/ayrıldı ve silinen mesajın içeriği de kaydedilsin istersen: Discord Developer \
                                    Portal → uygulaman → Bot → \"Server Members Intent\" ve \"Message Content Intent\"i aç, \
                                    sunucuyu yeniden başlat.");
                                Son::Kopukluk("niyetler daraltıldı".into())
                            }
                            4013 | 4014 => Son::Kalici("istenen izinler (niyetler) verilmemiş".into()),
                            4010..=4012 => Son::Kalici(format!("Discord bağlantıyı reddetti ({kod})")),
                            _ => Son::Kopukluk(format!("Discord bağlantıyı kapattı ({kod})")),
                        };
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return Son::Kopukluk(e.to_string()),
                    None => return Son::Kopukluk("bağlantı koptu".into()),
                };
                let Ok(v) = serde_json::from_str::<Value>(metin.as_str()) else { continue };
                match v["op"].as_u64() {
                    Some(10) => {
                        let ms = v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250);
                        let aralik = Duration::from_millis(ms);
                        kalp = Some(tokio::time::interval_at(tokio::time::Instant::now() + aralik, aralik));
                        let kimlik = json!({ "op": 2, "d": {
                            "token": token,
                            "intents": if AYRICALIK_VAR.load(std::sync::atomic::Ordering::Relaxed) {
                                NIYETLER | AYRICALIKLI
                            } else {
                                NIYETLER
                            },
                            "properties": { "os": std::env::consts::OS, "browser": "gmid", "device": "gmid" },
                        }});
                        if tx.send(Message::Text(kimlik.to_string().into())).await.is_err() {
                            return Son::Kopukluk("gönderilemedi".into());
                        }
                    }
                    Some(11) => cevap_geldi = true,
                    Some(1) => {
                        let m = json!({ "op": 1, "d": sira }).to_string();
                        let _ = tx.send(Message::Text(m.into())).await;
                    }
                    Some(7) => return Son::Kopukluk("Discord yeniden bağlanmamızı istedi".into()),
                    Some(9) => {
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        return Son::Kopukluk("oturum geçersiz".into());
                    }
                    Some(0) => {
                        if let Some(n) = v["s"].as_u64() {
                            sira = Some(n);
                        }
                        let tur = v["t"].as_str().unwrap_or("");
                        let d = &v["d"];
                        if tur == "READY" {
                            bot.muzikler[0].gecit_yenilendi();
                            let ad = d["user"]["username"].as_str().unwrap_or("?");
                            let uyg = d["application"]["id"].as_str().unwrap_or("");
                            let n = d["guilds"].as_array().map_or(0, |g| g.len());
                            eprintln!("[bot] Discord'a bağlandı: {ad} ({n} sunucu)");
                            eprintln!(
                                "[bot] Sunucuna eklemek için: https://discord.com/oauth2/authorize?client_id={uyg}&scope=bot%20applications.commands&permissions={DAVET_IZINLERI}"
                            );
                        }
                        if tur == "VOICE_SERVER_UPDATE" {
                            let m = &bot.muzikler[0];
                            m.siraya(m.ses_sunucusu(d));
                        }
                        let kendi = bot.durum().kendi_id.clone();
                        if tur == "VOICE_STATE_UPDATE" && d["user_id"].as_str() == Some(kendi.as_str()) {
                            let m = &bot.muzikler[0];
                            m.siraya(m.kendi_ses_durumu(d));
                        }
                        // İşler tek sırada yapılır: kayıtlar olduğu sırayla yazılsın.
                        for is in bot.durum().isle(tur, d) {
                            let _ = kuyruk.send(is);
                        }
                        if tur == "MESSAGE_CREATE" && usak::acik() {
                            if let (Some(soru), Some(kanal), Some(mesaj), Some(kisi)) = (
                                usak::seslenis(d, &kendi, &bot.usak.yanitlar()),
                                d["channel_id"].as_str(),
                                d["id"].as_str(),
                                d["author"]["id"].as_str(),
                            ) {
                                let _ = kuyruk.send(Is::Seslenis {
                                    kanal: kanal.into(),
                                    mesaj: mesaj.into(),
                                    kisi: kisi.into(),
                                    soru,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// `GMID_BOT_TOKEN` doluysa botu arka planda başlatır.
pub fn baslat(s: Arc<Sunucu>) -> bool {
    let Some(token) = std::env::var("GMID_BOT_TOKEN")
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
    else {
        return false;
    };
    let yardimci_sifreleri = yardimci::sifreler(&token);
    let mut durum = Durum::default();
    let mut eski_ilanlar: Vec<(String, String)> = Vec::new();
    {
        let db = s.db();
        let _ = db.0.execute_batch(
            &(oda::TABLO.to_string() + lfg::TABLO + masa_karti::TABLO + duello_oda::TABLO + anket::TABLO + futbol::TAKIM_TABLOSU + "CREATE TABLE IF NOT EXISTS bot_odalar (
               kanal TEXT PRIMARY KEY, sunucu TEXT NOT NULL, sahip TEXT NOT NULL, acilis INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS bot_ilanlar (
               id TEXT PRIMARY KEY, kanal TEXT NOT NULL, mesaj TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS bot_yama (appid INTEGER PRIMARY KEY, ad TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS bot_kurulan (sunucu TEXT PRIMARY KEY, zaman INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS bot_gorulen (anahtar TEXT PRIMARY KEY, zaman INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS bot_yayinci (
               platform TEXT NOT NULL, kimlik TEXT NOT NULL, ad TEXT NOT NULL, PRIMARY KEY (platform, kimlik));
             CREATE TABLE IF NOT EXISTS bot_talepler (
               kanal TEXT PRIMARY KEY, sunucu TEXT NOT NULL, sahip TEXT NOT NULL, no INTEGER NOT NULL,
               konu TEXT NOT NULL, acilis INTEGER NOT NULL, kapandi INTEGER NOT NULL DEFAULT 0);
             INSERT INTO bot_yama (appid, ad) SELECT 730, 'Counter-Strike 2'
               WHERE NOT EXISTS (SELECT 1 FROM bot_gorulen WHERE anahtar = 'yama-tohum');
             INSERT OR IGNORE INTO bot_gorulen (anahtar, zaman) VALUES ('yama-tohum', 0);"),
        );
        if let Ok(mut q) = db.0.prepare("SELECT kanal, mesaj FROM bot_ilanlar") {
            if let Ok(satirlar) = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                eski_ilanlar.extend(satirlar.flatten());
            }
        };
        if let Ok(mut q) = db.0.prepare("SELECT kanal, sunucu, sahip FROM bot_odalar") {
            if let Ok(satirlar) = q.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Oda {
                        sunucu: r.get(1)?,
                        sahip: r.get(2)?,
                    },
                ))
            }) {
                durum.odalar.extend(satirlar.flatten());
            }
        };
    }
    let _ = std::fs::remove_dir_all(api::gecici_klasor(&s));
    let bot = Arc::new(Bot {
        s,
        rest: Rest::new(&token),
        durum: Mutex::new(durum),
        muzikler: (0..=yardimci_sifreleri.len())
            .map(|_| muzik::Muzik::default())
            .collect(),
        usak: Default::default(),
        ceviri: Default::default(),
        rt: tokio::runtime::Handle::current(),
    });
    let _ = BOT.set(bot.clone());
    let (kuyruk, gelen) = std::sync::mpsc::channel::<Is>();
    let isci = bot.clone();
    std::thread::spawn(move || {
        while let Ok(is) = gelen.recv() {
            isci.calistir(is);
        }
    });
    for (kanal, mesaj) in eski_ilanlar {
        let _ = kuyruk.send(Is::EskiIlan { kanal, mesaj });
    }
    // Duyurular: açılıştan 1 dk sonra (kanallar öğrenilsin), sonra yarım saatte bir.
    let (b4, k4) = (bot.clone(), kuyruk.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let mut t = crate::aralikli(Duration::from_secs(30 * 60));
        let mut tur = 0u64;
        loop {
            t.tick().await;
            let b = b4.clone();
            if let Ok(isler) = tokio::task::spawn_blocking(move || b.duyuru_tara(tur)).await {
                for is in isler {
                    let _ = k4.send(is);
                }
            }
            tur += 1;
        }
    });
    temizlik::zamanla(bot.clone());
    oyun_durum::zamanla(bot.clone());
    duello_oda::zamanla(bot.clone());
    masa_karti::zamanla(bot.clone());
    // Yayıncılar: açılıştan 1 dk sonra, sonra 3 dakikada bir (YouTube 9 dakikada bir).
    let (b5, k5) = (bot.clone(), kuyruk.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let mut t = crate::aralikli(Duration::from_secs(3 * 60));
        let mut tur = 0u64;
        loop {
            t.tick().await;
            let b = b5.clone();
            if let Ok(isler) = tokio::task::spawn_blocking(move || b.yayin_tara(tur)).await {
                for is in isler {
                    let _ = k5.send(is);
                }
            }
            tur += 1;
        }
    });
    for (i, m) in bot.muzikler.iter().enumerate() {
        let (b, mut olaylar) = (bot.clone(), m.olay_sirasi());
        tokio::spawn(async move {
            while let Some(o) = olaylar.recv().await {
                b.muzikler[i].ses_olayi(o).await;
            }
        });
    }
    // Müzik: biten şarkılar silinir, boş/yalnız kalan odadan çıkılır, kopan bağlantı yenilenir.
    let b3 = bot.clone();
    tokio::spawn(async move {
        let mut t = crate::aralikli(Duration::from_secs(5));
        loop {
            t.tick().await;
            for (i, m) in b3.muzikler.iter().enumerate() {
                m.denetle(|g, k| b3.dinleyici(g, k)).await;
                // Şarkı değişti ya da müzik bitti: çalar paneli yenilenir.
                for g in m.degisenler().await {
                    let b = b3.clone();
                    tokio::task::spawn_blocking(move || b.muzik_paneli(i, &g));
                }
            }
        }
    });
    yardimci::baslat(&bot, yardimci_sifreleri);
    // Süper Lig: 2 dakikada bir (açılıştan 90 sn sonra).
    let b6 = bot.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(90));
        loop {
            b6.futbol_tara();
            std::thread::sleep(Duration::from_secs(120));
        }
    });
    // Süresi dolan anketler dakikada bir kapatılır.
    let b4 = bot.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(60));
        b4.rest.bekleyenleri_yaz();
        b4.anket_suresi_dolan();
        b4.yilbasi_kutla();
        b4.odul_duyur();
    });
    // Oyuncu ilanlarının süresi (soru, kapanış, kartın silinmesi).
    let (b2, k2) = (bot.clone(), kuyruk.clone());
    tokio::spawn(async move {
        let mut t = crate::aralikli(Duration::from_secs(20));
        loop {
            t.tick().await;
            for is in b2.durum().lfg_suresi_dolan(crate::db::simdi()) {
                let _ = k2.send(is);
            }
        }
    });
    tokio::spawn(async move {
        let mut bekle = 2u64;
        loop {
            let basla = std::time::Instant::now();
            match baglan(&bot, &token, &kuyruk).await {
                Son::Kalici(e) => {
                    eprintln!("[bot] Durdu: {e}. Ayarı düzeltip sunucuyu yeniden başlat.");
                    return;
                }
                Son::Kopukluk(e) => eprintln!("[bot] {e}; yeniden bağlanılıyor"),
            }
            // Uzun süre bağlı kaldıysa hemen, art arda kopuyorsa giderek daha geç dene.
            bekle = if basla.elapsed() > Duration::from_secs(60) {
                2
            } else {
                (bekle * 2).min(60)
            };
            tokio::time::sleep(Duration::from_secs(bekle)).await;
        }
    });
    true
}

/// Botun profil resmi (GMID logosu).
/// Uygulamadaki sesli uşakla aynı kişi: adı `usak::AD`.
const BOT_ADI: &str = "GMID - Edgar";
const AVATAR: &[u8] = include_bytes!("../varlik/bot-avatar.png");

/// Botun portresi (afişlerde).
fn kimlik_resmi() -> &'static [u8] {
    AVATAR
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for p in b.chunks(3) {
        let n = (u32::from(p[0]) << 16)
            | (u32::from(*p.get(1).unwrap_or(&0)) << 8)
            | u32::from(*p.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= p.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

impl Bot {
    /// Botun adını bir kez koyar; yönetici sonradan değiştirirse dokunulmaz.
    fn adini_koy(&self) {
        let anahtar = format!("ad:{BOT_ADI}");
        if self.goruldu(&anahtar) {
            return;
        }
        let govde = json!({ "username": BOT_ADI });
        match self.rest.iste("PATCH", "/users/@me", Some(&govde)) {
            Ok(_) => {
                self.gor(&anahtar);
                eprintln!("[bot] Botun adı {BOT_ADI} yapıldı");
            }
            // Discord ad değişimini sık yaptırmaz: bir sonraki bağlanışta yeniden denenir.
            Err(e) => eprintln!("[bot] Botun adı değiştirilemedi: {e}"),
        }
    }

    fn avatar_yukle(&self, yok: bool) {
        use sha2::Digest;
        let ozet: String = sha2::Sha256::digest(AVATAR)
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        let anahtar = format!("avatar:{ozet}");
        if !yok && self.goruldu(&anahtar) {
            return;
        }
        let govde = json!({ "avatar": format!("data:image/png;base64,{}", base64(AVATAR)) });
        match self.rest.iste("PATCH", "/users/@me", Some(&govde)) {
            Ok(_) => {
                self.gor(&anahtar);
                eprintln!("[bot] Profil resmi GMID kâhyası yapıldı");
            }
            Err(e) => eprintln!("[bot] Profil resmi değiştirilemedi: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sahte Discord önce hata verir, sonra düzelir: duyurular sırayla ve birer kez gider.
    #[test]
    fn gonderilemeyen_duyuru_bekler() {
        use std::io::{Read, Write};
        let d = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        std::env::set_var(
            "GMID_BOT_API",
            format!("http://{}", d.local_addr().unwrap()),
        );
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let kod = Arc::new(std::sync::atomic::AtomicU16::new(503));
        let k2 = kod.clone();
        std::thread::spawn(move || {
            for mut c in d.incoming().flatten() {
                let (mut b, mut p) = (Vec::new(), [0u8; 4096]);
                while !String::from_utf8_lossy(&b).contains('}') {
                    match c.read(&mut p) {
                        Ok(n) if n > 0 => b.extend_from_slice(&p[..n]),
                        _ => break,
                    }
                }
                let y = String::from_utf8_lossy(&b).to_string();
                let ad = y
                    .split_once("\"ad\"")
                    .and_then(|x| x.1.chars().find(|c| c.is_ascii_alphabetic()));
                let kod = k2.load(std::sync::atomic::Ordering::SeqCst);
                let _ = tx.send(format!("{}{kod}", ad.unwrap_or('?')));
                let _ = write!(
                    c,
                    "HTTP/1.1 {kod} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                );
            }
        });
        let r = Rest::new("t");
        let saat = Duration::from_secs(3600);
        let yaz = |ad: &str, omur| r.duyur("1", json!({ "ad": ad }), None, omur);
        assert!(yaz("a", saat).is_ok());
        assert!(yaz("b", Duration::ZERO).is_ok());
        assert!(yaz("c", saat).is_ok());
        r.bekleyenleri_yaz();
        assert_eq!(r.sira().len(), 3);
        kod.store(200, std::sync::atomic::Ordering::SeqCst);
        r.bekleyenleri_yaz();
        assert!(r.sira().is_empty());
        // Süresi geçen "b" yazılmaz; izin hatası bekletilmez.
        kod.store(403, std::sync::atomic::Ordering::SeqCst);
        assert!(yaz("d", saat).is_err());
        assert!(r.sira().is_empty());
        std::env::remove_var("GMID_BOT_API");
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            ["a503", "a503", "a200", "c200", "d403"]
        );
    }

    #[test]
    fn base64_dogru() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    fn sunucu() -> Value {
        json!({
            "id": "g1",
            "channels": [
                { "id": "kat", "name": "Sesli", "type": 4 },
                { "id": "kur", "name": "➕ Oda Kur", "type": 2, "parent_id": "kat",
                  "permission_overwrites": [{ "id": "g1", "type": 0, "allow": "0", "deny": "1024" }] },
                { "id": "genel", "name": "Genel", "type": 2, "parent_id": "kat" },
                { "id": "yazi", "name": "oda kur", "type": 0 },
            ],
            "voice_states": [{ "user_id": "u9", "channel_id": "genel" }],
        })
    }

    fn ses(u: &str, c: Option<&str>) -> Value {
        json!({ "guild_id": "g1", "user_id": u, "channel_id": c,
                "member": { "nick": null, "user": { "username": "merkut", "global_name": "Merkut" } } })
    }

    #[test]
    fn oda_kur_kanalina_girene_oda_acilir_bosalinca_silinir() {
        let mut d = Durum::default();
        d.isle("READY", &json!({ "user": { "id": "bot" } }));
        assert_eq!(
            d.isle("GUILD_CREATE", &sunucu()),
            vec![Is::OtoKurulum {
                sunucu: "g1".into()
            }]
        );
        let isler = d.isle("VOICE_STATE_UPDATE", &ses("u1", Some("kur")));
        assert_eq!(
            isler,
            vec![Is::OdaAc {
                sunucu: "g1".into(),
                kullanici: "u1".into(),
                ad: "🔊 Merkut'un odası".into(),
                kur_kanal: "kur".into(),
            }]
        );
        // Oda açıldı, kişi taşındı.
        d.odalar.insert(
            "oda1".into(),
            Oda {
                sunucu: "g1".into(),
                sahip: "u1".into(),
            },
        );
        d.isle(
            "CHANNEL_CREATE",
            &json!({ "id": "oda1", "guild_id": "g1", "name": "x", "type": 2 }),
        );
        assert!(d
            .isle("VOICE_STATE_UPDATE", &ses("u1", Some("oda1")))
            .is_empty());
        // Biri daha girdi, sahip çıktı: oda kalır.
        d.isle("VOICE_STATE_UPDATE", &ses("u2", Some("oda1")));
        assert!(d.isle("VOICE_STATE_UPDATE", &ses("u1", None)).is_empty());
        // Sahip yeniden "oda kur"a girerse yeni oda açılmaz, kendi odasına taşınır.
        assert_eq!(
            d.isle("VOICE_STATE_UPDATE", &ses("u1", Some("kur"))),
            vec![Is::Tasi {
                sunucu: "g1".into(),
                kullanici: "u1".into(),
                kanal: "oda1".into(),
            }]
        );
        d.isle("VOICE_STATE_UPDATE", &ses("u1", Some("genel")));
        // Son kişi de çıkınca silinir.
        assert_eq!(
            d.isle("VOICE_STATE_UPDATE", &ses("u2", None)),
            vec![Is::Sil {
                kanal: "oda1".into()
            }]
        );
        // Sıradan kanaldan çıkmak bir şey yapmaz; yazı kanalı "oda kur" sayılmaz.
        assert!(d.isle("VOICE_STATE_UPDATE", &ses("u9", None)).is_empty());
        let mut bot = ses("b2", Some("kur"));
        bot["member"]["user"]["bot"] = json!(true);
        assert!(d.isle("VOICE_STATE_UPDATE", &bot).is_empty());
    }

    #[test]
    fn kendi_odasi_varken_oda_kura_girince_oda_silinmez() {
        let mut d = Durum {
            kendi_id: "bot".into(),
            ..Durum::default()
        };
        d.isle(
            "GUILD_CREATE",
            &json!({ "id": "g", "channels": [
                { "id": "kur", "name": "➕ Oda Kur", "type": 2 },
                { "id": "oda", "name": "Ali'nin odası", "type": 2 },
                { "id": "log", "name": "denetim-kaydı", "type": 0 } ],
                "voice_states": [{ "user_id": "ali", "channel_id": "oda" }] }),
        );
        d.odalar.insert(
            "oda".into(),
            Oda {
                sunucu: "g".into(),
                sahip: "ali".into(),
            },
        );
        let gec = |c: Value| json!({ "guild_id": "g", "user_id": "ali", "channel_id": c, "member": { "user": {} } });
        let isler = d.isle("VOICE_STATE_UPDATE", &gec(json!("kur")));
        assert!(isler.contains(&Is::Tasi {
            sunucu: "g".into(),
            kullanici: "ali".into(),
            kanal: "oda".into()
        }));
        assert!(!isler.iter().any(|i| matches!(i, Is::Sil { .. })));
        d.isle("VOICE_STATE_UPDATE", &gec(json!("oda")));
        let isler = d.isle("VOICE_STATE_UPDATE", &gec(json!(null)));
        assert!(isler.contains(&Is::Sil {
            kanal: "oda".into()
        }));
        // Botun açıp sildiği ses odası kayda düşmez; açtığı yazı kanalı ve başkasının sildiği oda düşer.
        let kayit = |yapan: &str, kod: u64, tur: u64| {
            json!({ "guild_id": "g", "id": "1", "user_id": yapan, "action_type": kod, "target_id": "z",
                "changes": [{ "key": "name", "old_value": "x" }, { "key": "type", "old_value": tur }] })
        };
        let yazildi =
            |d: &mut Durum, v: Value| !d.isle("GUILD_AUDIT_LOG_ENTRY_CREATE", &v).is_empty();
        assert!(!yazildi(&mut d, kayit("bot", 12, 2)));
        assert!(!yazildi(&mut d, kayit("bot", 26, 2)));
        assert!(yazildi(&mut d, kayit("bot", 12, 0)));
        assert!(yazildi(&mut d, kayit("ali", 12, 2)));
    }

    #[test]
    fn bot_kapaliyken_bosalan_odalar_acilista_silinir() {
        let mut d = Durum::default();
        for k in ["genel", "yok"] {
            d.odalar.insert(
                k.into(),
                Oda {
                    sunucu: "g1".into(),
                    sahip: "u1".into(),
                },
            );
        }
        d.odalar.insert(
            "kur".into(),
            Oda {
                sunucu: "g1".into(),
                sahip: "u1".into(),
            },
        );
        let mut isler = d.isle("GUILD_CREATE", &sunucu());
        isler.retain(|i| !matches!(i, Is::OtoKurulum { .. }));
        isler.sort_by_key(|i| format!("{i:?}"));
        // "genel"de biri var: kalır. "kur" boş: silinir. "yok" artık yok: unutulur.
        assert_eq!(
            isler,
            vec![
                Is::Sil {
                    kanal: "kur".into()
                },
                Is::Unut {
                    kanal: "yok".into()
                }
            ]
        );
    }

    #[test]
    fn oda_adlari_turkce_ekli() {
        assert_eq!(oda_adi("Merkut"), "🔊 Merkut'un odası");
        assert_eq!(oda_adi("Ali"), "🔊 Ali'nin odası");
        assert_eq!(oda_adi("Ayşe"), "🔊 Ayşe'nin odası");
        assert_eq!(oda_adi("Kaan"), "🔊 Kaan'ın odası");
        assert_eq!(oda_adi("Gökçe"), "🔊 Gökçe'nin odası");
        assert_eq!(oda_adi("Ömür"), "🔊 Ömür'ün odası");
        assert_eq!(oda_adi("xyz"), "🔊 xyz · oda");
        assert!(kur_kanali_mi(&Kanal {
            sunucu: "g".into(),
            ad: "➕ ODA OLUŞTUR".into(),
            tur: 2,
            ust: None,
            izinler: Value::Null,
        }));
    }

    #[test]
    fn oda_izinleri_kur_kanalindan_gelir_ve_sahibe_eklenir() {
        let k = Kanal {
            sunucu: "g".into(),
            ad: "oda kur".into(),
            tur: 2,
            ust: None,
            izinler: json!([{ "id": "g", "type": 0, "deny": "1024" }, { "id": "u1", "type": 1 }]),
        };
        let v = oda_izinleri(Some(&k), "u1");
        let a = v.as_array().unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["id"], "g");
        assert_eq!(a[1]["allow"], SAHIP_IZINLERI.to_string());
    }
}
