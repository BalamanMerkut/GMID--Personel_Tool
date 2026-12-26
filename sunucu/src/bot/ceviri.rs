// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Bayrakla çeviri: bir mesaja 🇬🇧 gibi bayrak tepkisi verilince bot, mesajın o dildeki hâlini yanıt olarak yazar.
//!
//! Yalnız bayrak konan mesajın yazısı Google Çeviri'ye gider; kişi, rol, kanal etiketleri ve özel emojiler
//! yerlerine numara konarak saklanır, çeviriden sonra geri yazılır. Kimin istediği gitmez.

use super::Bot;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;

/// Bir kişi dakikada en çok bu kadar çeviri ister (kanal dolmasın).
const KISI_DAKIKA: usize = 6;
const DAKIKA_MS: i64 = 60_000;
/// Çevrilmişler (mesaj + dil) bellekte bu kadar tutulur: aynı bayrağa ikinci kişi basınca yinelenmez.
const HATIRLANAN: usize = 500;
/// Çeviriye giden en uzun yazı (Discord'da Nitro ile 4000 harf).
const EN_UZUN: usize = 4_000;

#[derive(Default)]
struct Hafiza {
    yapilan: VecDeque<(String, &'static str)>,
    istekler: VecDeque<(String, i64)>,
}

#[derive(Default)]
pub struct Ceviri(Mutex<Hafiza>);

impl Ceviri {
    /// Bu çeviri şimdi yapılsın mı? Yapılacaksa yapılmış sayılır.
    fn basla(&self, mesaj: &str, dil: &'static str, kisi: &str, simdi: i64) -> bool {
        let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner());
        while h
            .istekler
            .front()
            .is_some_and(|(_, z)| simdi - z > DAKIKA_MS)
        {
            h.istekler.pop_front();
        }
        if h.yapilan.iter().any(|(m, d)| m == mesaj && *d == dil)
            || h.istekler.iter().filter(|(k, _)| k == kisi).count() >= KISI_DAKIKA
        {
            return false;
        }
        h.istekler.push_back((kisi.into(), simdi));
        h.yapilan.push_back((mesaj.into(), dil));
        if h.yapilan.len() > HATIRLANAN {
            h.yapilan.pop_front();
        }
        true
    }

    /// Çeviri olmadı: bayrak yeniden konursa bir daha denensin.
    fn olmadi(&self, mesaj: &str, dil: &str) {
        let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner());
        h.yapilan.retain(|(m, d)| m != mesaj || *d != dil);
    }
}

/// Bayrak emojisinin ülke kodu ("🇬🇧" → "GB"). İngiltere, İskoçya ve Galler'in ayrı bayrakları da Birleşik Krallık.
fn ulke(emoji: &str) -> Option<String> {
    let h: Vec<u32> = emoji.chars().map(u32::from).collect();
    if h.len() > 2 && h[0] == 0x1F3F4 && h[1..3] == [0xE0067, 0xE0062] {
        return Some("GB".into());
    }
    if h.len() != 2 {
        return None;
    }
    h.iter()
        .map(|c| match c {
            0x1F1E6..=0x1F1FF => char::from_u32(c - 0x1F1E6 + u32::from('A')),
            _ => None,
        })
        .collect()
}

/// Dil kodu → Türkçe adı ve gösterilecek bayrağı.
const DILLER: &[(&str, &str, &str)] = &[
    ("tr", "Türkçe", "🇹🇷"),
    ("en", "İngilizce", "🇬🇧"),
    ("de", "Almanca", "🇩🇪"),
    ("fr", "Fransızca", "🇫🇷"),
    ("es", "İspanyolca", "🇪🇸"),
    ("it", "İtalyanca", "🇮🇹"),
    ("pt", "Portekizce", "🇵🇹"),
    ("ru", "Rusça", "🇷🇺"),
    ("uk", "Ukraynaca", "🇺🇦"),
    ("ja", "Japonca", "🇯🇵"),
    ("ko", "Korece", "🇰🇷"),
    ("zh-CN", "Çince", "🇨🇳"),
    ("zh-TW", "Geleneksel Çince", "🇹🇼"),
    ("ar", "Arapça", "🇸🇦"),
    ("fa", "Farsça", "🇮🇷"),
    ("az", "Azerbaycanca", "🇦🇿"),
    ("kk", "Kazakça", "🇰🇿"),
    ("uz", "Özbekçe", "🇺🇿"),
    ("nl", "Felemenkçe", "🇳🇱"),
    ("pl", "Lehçe", "🇵🇱"),
    ("el", "Yunanca", "🇬🇷"),
    ("sv", "İsveççe", "🇸🇪"),
    ("no", "Norveççe", "🇳🇴"),
    ("da", "Danca", "🇩🇰"),
    ("fi", "Fince", "🇫🇮"),
    ("ro", "Rumence", "🇷🇴"),
    ("bg", "Bulgarca", "🇧🇬"),
    ("hu", "Macarca", "🇭🇺"),
    ("cs", "Çekçe", "🇨🇿"),
    ("sq", "Arnavutça", "🇦🇱"),
    ("sr", "Sırpça", "🇷🇸"),
    ("hr", "Hırvatça", "🇭🇷"),
    ("bs", "Boşnakça", "🇧🇦"),
    ("ka", "Gürcüce", "🇬🇪"),
    ("hy", "Ermenice", "🇦🇲"),
    ("hi", "Hintçe", "🇮🇳"),
    ("id", "Endonezce", "🇮🇩"),
    ("vi", "Vietnamca", "🇻🇳"),
    ("th", "Tayca", "🇹🇭"),
];

/// Bayrak emojisi → çevrilecek dil. Bayrak değilse ya da dili belli değilse `None`.
pub fn dil(emoji: &str) -> Option<&'static str> {
    let u = ulke(emoji)?;
    let k = match u.as_str() {
        "GB" | "US" | "AU" | "CA" | "IE" | "NZ" => "en",
        "AT" | "CH" => "de",
        "MX" | "AR" | "CO" | "CL" => "es",
        "BR" => "pt",
        "AE" | "EG" | "QA" | "KW" | "IQ" | "SY" | "MA" => "ar",
        "HK" => "zh-TW",
        _ => {
            return DILLER
                .iter()
                .find(|(_, _, b)| ulke(b).as_deref() == Some(u.as_str()))
                .map(|d| d.0)
        }
    };
    Some(k)
}

/// Google'ın dil kodundan bayraklı Türkçe ad ("tr" → "🇹🇷 Türkçe"); bilinmeyen dil boş kalır.
fn dil_adi(kod: &str) -> String {
    DILLER
        .iter()
        .find(|(k, ..)| *k == kod)
        .map(|(_, ad, b)| format!("{b} {ad}"))
        .unwrap_or_default()
}

/// `<@123>`, `<#45>`, `<:kedi:67>`, `<t:…>` yerine ⟦0⟧, ⟦1⟧… koyar; kimlikler dışarı gitmez.
fn sakla(s: &str) -> (String, Vec<String>) {
    let (mut c, mut saklanan) = (String::new(), Vec::new());
    let mut kalan = s;
    while let Some(i) = kalan.find('<') {
        c.push_str(&kalan[..i]);
        let son = &kalan[i..];
        let imli = son[1..].starts_with(['@', '#', ':', 'a', 't']);
        match son.find('>').filter(|b| imli && *b <= 60) {
            Some(b) if !son[..b].contains(char::is_whitespace) => {
                c.push_str(&format!("⟦{}⟧", saklanan.len()));
                saklanan.push(son[..=b].to_string());
                kalan = &son[b + 1..];
            }
            _ => {
                c.push('<');
                kalan = &son[1..];
            }
        }
    }
    c.push_str(kalan);
    (c, saklanan)
}

/// Numaraların yerine saklananları geri yazar (çeviri araya boşluk koymuş olabilir).
fn geri_koy(s: &str, saklanan: &[String]) -> String {
    let mut s = s.to_string();
    for (i, e) in saklanan.iter().enumerate() {
        for bicim in [format!("⟦{i}⟧"), format!("⟦ {i} ⟧"), format!("[{i}]")] {
            s = s.replace(&bicim, e);
        }
    }
    s
}

/// Mesajın çevrilecek yazısı: kendi metni, yoksa kartının başlığı ve açıklaması.
fn yazi(m: &Value) -> String {
    let metin = m["content"].as_str().unwrap_or("").trim();
    let ham = if metin.is_empty() {
        let k = &m["embeds"][0];
        [&k["title"], &k["description"]]
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        metin.to_string()
    };
    ham.chars().take(EN_UZUN).collect()
}

/// Yalnız emoji, sayı, bağlantı olan mesajda çevrilecek söz yoktur.
fn soz_var(s: &str) -> bool {
    s.split_whitespace()
        .filter(|k| !k.starts_with("http") && !k.starts_with('⟦'))
        .any(|k| k.chars().any(char::is_alphabetic))
}

/// Google Çeviri'nin yanıtı: (çeviri, asıl dil).
fn yanit_oku(v: &Value) -> Option<(String, String)> {
    let metin: String = v[0]
        .as_array()?
        .iter()
        .filter_map(|p| p[0].as_str())
        .collect();
    let metin = metin.trim().to_string();
    (!metin.is_empty()).then(|| (metin, v[2].as_str().unwrap_or("").to_string()))
}

fn cevir(metin: &str, hedef: &str) -> Result<(String, String), String> {
    let adres = super::adres("GMID_CEVIRI_ADRES", "https://translate.googleapis.com");
    let mut r = super::duyuru::ajan()
        .post(format!(
            "{adres}/translate_a/single?client=gtx&sl=auto&tl={hedef}&dt=t"
        ))
        .send_form([("q", metin)])
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    yanit_oku(&v).ok_or_else(|| "boş yanıt".into())
}

fn kart(ceviri: &str, asil: &str, hedef: &str) -> Value {
    let (a, h) = (dil_adi(asil), dil_adi(hedef));
    let alt = if a.is_empty() {
        h
    } else {
        format!("{a}  →  {h}")
    };
    json!({ "embeds": [{
        "color": 0xE3C270,
        "description": ceviri.chars().take(4_090).collect::<String>(),
        "footer": { "text": alt },
    }] })
}

impl Bot {
    /// `mesaj`a bayrak kondu: çevirisi o mesaja yanıt olarak yazılır.
    pub(super) fn cevir(&self, kanal: &str, mesaj: &str, kisi: &str, hedef: &'static str) {
        if !self.ceviri.basla(mesaj, hedef, kisi, crate::db::simdi()) {
            return;
        }
        let yanitla = |mut g: Value| {
            g["message_reference"] = json!({ "message_id": mesaj, "fail_if_not_exists": false });
            g["allowed_mentions"] = json!({ "parse": [], "replied_user": false });
            let yol = format!("/channels/{kanal}/messages");
            if let Err(e) = self.rest.iste("POST", &yol, Some(&g)) {
                eprintln!("[bot] Çeviri yazılamadı: {e}");
            }
        };
        let yol = format!("/channels/{kanal}/messages/{mesaj}");
        let m = match self.rest.iste("GET", &yol, None) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("[bot] Çevrilecek mesaj okunamadı: {e}");
                self.ceviri.olmadi(mesaj, hedef);
                return;
            }
        };
        let ham = yazi(&m);
        if ham.is_empty() && !super::AYRICALIK_VAR.load(std::sync::atomic::Ordering::Relaxed) {
            self.ceviri.olmadi(mesaj, hedef);
            yanitla(
                json!({ "content": "Mesajı okuyamıyorum, efendim: Discord Developer Portal'da botun \"Message Content Intent\" izni kapalı." }),
            );
            return;
        }
        let (metin, saklanan) = sakla(&ham);
        if !soz_var(&metin) {
            return;
        }
        match cevir(&metin, hedef) {
            // Mesaj zaten o dilde (Türkçe mesaja sevinçten konan 🇹🇷 gibi): susulur.
            Ok((c, asil)) if asil == hedef || c == metin => {}
            Ok((c, asil)) => yanitla(kart(&geri_koy(&c, &saklanan), &asil, hedef)),
            Err(e) => {
                eprintln!("[bot] Çeviri yapılamadı: {e}");
                self.ceviri.olmadi(mesaj, hedef);
                yanitla(
                    json!({ "content": "Çeviri servisi şu an yanıt vermiyor, efendim. Biraz sonra bayrağı kaldırıp yeniden koyunuz." }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bayrak_dile_cevrilir() {
        for (b, d) in [
            ("🇬🇧", "en"),
            ("🇺🇸", "en"),
            ("🏴󠁧󠁢󠁥󠁮󠁧󠁿", "en"),
            ("🇹🇷", "tr"),
            ("🇩🇪", "de"),
            ("🇧🇷", "pt"),
            ("🇯🇵", "ja"),
        ] {
            assert_eq!(dil(b), Some(d), "{b}");
        }
        for b in ["👍", "🏴", "🏴‍☠️", "🏳️‍🌈", "🇦🇶", "kedi", ""] {
            assert_eq!(dil(b), None, "{b}");
        }
        // Tablodaki her bayrak kendi dilini açar.
        for (k, _, b) in DILLER {
            assert_eq!(dil(b), Some(*k), "{b}");
        }
    }

    #[test]
    fn kimlikler_disari_gitmez() {
        let asil = "Selam <@123>, <#45> kanalına <a:dans:67> gel. 3 < 5 ve <b> kalın";
        let (s, l) = sakla(asil);
        assert_eq!(s, "Selam ⟦0⟧, ⟦1⟧ kanalına ⟦2⟧ gel. 3 < 5 ve <b> kalın");
        assert_eq!(geri_koy(&s, &l), asil);
        assert_eq!(geri_koy("Hi ⟦ 0 ⟧!", &l), "Hi <@123>!");
    }

    #[test]
    fn yazisiz_mesaj_cevrilmez() {
        assert!(!soz_var("👍 123 https://ornek.com/abc ⟦0⟧"));
        assert!(soz_var("gel 👍"));
        assert_eq!(
            yazi(
                &json!({ "content": "", "embeds": [{ "title": "Patch", "description": "Fixed" }] })
            ),
            "Patch\nFixed"
        );
        assert_eq!(
            yazi(&json!({ "content": " a ", "embeds": [{ "title": "b" }] })),
            "a"
        );
    }

    #[test]
    fn yanit_okunur() {
        let v = json!([
            [["Hello ", "Selam ", null], ["world", "dünya", null]],
            null,
            "tr"
        ]);
        assert_eq!(yanit_oku(&v), Some(("Hello world".into(), "tr".into())));
        assert_eq!(yanit_oku(&json!([null, null, "tr"])), None);
        assert_eq!(
            kart("Hi", "tr", "en")["embeds"][0]["footer"]["text"],
            "🇹🇷 Türkçe  →  🇬🇧 İngilizce"
        );
    }

    #[test]
    fn ayni_ceviri_bir_kez() {
        let c = Ceviri::default();
        assert!(c.basla("m", "en", "a", 0));
        assert!(!c.basla("m", "en", "b", 1));
        assert!(c.basla("m", "de", "b", 1));
        c.olmadi("m", "en");
        assert!(c.basla("m", "en", "b", 2));
        // Bir kişi kanalı çeviriyle dolduramaz; bir dakika sonra yine isteyebilir.
        for i in 0..KISI_DAKIKA {
            assert!(c.basla(&format!("x{i}"), "en", "z", 10));
        }
        assert!(!c.basla("y", "en", "z", 11));
        assert!(c.basla("y", "en", "z", 11 + DAKIKA_MS));
    }
}
