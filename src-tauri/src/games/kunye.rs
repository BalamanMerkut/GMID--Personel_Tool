// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyunun künyesi: tasarımcı, yönetmen, geliştirici, yayımcı.
//!
//! Steam yalnızca firmaları söyler. Kişiler İngilizce Vikipedi'deki oyun kutusundan, orada yoksa Wikidata'dan
//! gelir; Steam'de olmayan oyunların (VALORANT, Minecraft…) firmaları da oradan tamamlanır. Anahtar gerekmez.

use crate::titles::{claim_ids, claim_year, enc};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

/// Uygulamadan elle düzeltme de bu biçimde gelir.
#[derive(Debug, Default, Clone, PartialEq, serde::Deserialize)]
pub struct Kunye {
    pub tasarimci: Vec<String>,
    pub yonetmen: Vec<String>,
    pub gelistirici: Vec<String>,
    pub yayimci: Vec<String>,
}

/// Bir satırda en çok bu kadar ad: künye kısa kalsın.
const EN_COK: usize = 6;

fn ekle(liste: &mut Vec<String>, ad: &str) {
    let ad = ad.trim().trim_matches([',', ';', '·', '•']).trim();
    let var = liste.iter().any(|x| x.to_lowercase() == ad.to_lowercase());
    if !ad.is_empty() && !var && liste.len() < EN_COK && ad.chars().count() <= 80 {
        liste.push(ad.to_string());
    }
}

/// Vikimedya'ya sorar. "Çok istek" (429) derse söylediği kadar bekleyip yeniden dener; olmazsa `Err`: oyun
/// "bulunamadı" sayılmaz, sonraki açılışta yeniden sorulur.
fn sor(url: &str) -> Result<Value, String> {
    if let Some(v) = crate::ortak::json(url) {
        return Ok(v);
    }
    let agent = crate::net::agent(Duration::from_secs(10), Duration::from_secs(30));
    for deneme in 1..=5u64 {
        let mut r = agent
            .get(url)
            .header("User-Agent", crate::titles::UA)
            .call()
            .map_err(|e| e.to_string())?;
        let durum = r.status().as_u16();
        if durum == 429 || durum == 503 {
            let bekle = r
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(2);
            std::thread::sleep(Duration::from_secs((bekle + deneme).min(20)));
            continue;
        }
        if durum != 200 {
            return Err(format!("Vikimedya {durum} döndü"));
        }
        let metin = r
            .body_mut()
            .with_config()
            .limit(8 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let j: Value = serde_json::from_str(&metin).map_err(|e| e.to_string())?;
        // Hatayı 200 ile de söyleyebilir; olmayan sayfa hata değildir.
        return match j["error"]["code"].as_str() {
            Some("missingtitle") | None => Ok(j),
            Some(kod) => Err(format!("Vikimedya: {kod}")),
        };
    }
    Err("Vikimedya şu an yoğun".into())
}

fn normal(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Wikidata aramasının sonucundaki kimlikler (Q…).
pub fn arama_kimlikleri(json: &Value) -> Vec<String> {
    json["query"]["search"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x["title"].as_str())
                .filter(|t| t.starts_with('Q'))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn ara(sorgu: &str) -> Result<Vec<String>, String> {
    Ok(arama_kimlikleri(&sor(&format!(
        "https://www.wikidata.org/w/api.php?action=query&format=json&list=search&srlimit=6&srsearch={}",
        enc(sorgu)
    ))?))
}

fn varliklar(kimlikler: &[String]) -> Result<Value, String> {
    sor(&format!(
        "https://www.wikidata.org/w/api.php?action=wbgetentities&format=json&ids={}\
         &props=labels%7Caliases%7Cclaims%7Csitelinks&languages=en%7Ctr&sitefilter=enwiki",
        kimlikler.join("%7C")
    ))
}

/// Adaylardan adı birebir tutan oyun; birkaç tane varsa (yeniden yapımlar) yılı en yakın olan.
pub fn sec(json: &Value, kimlikler: &[String], ad: &str, yil: Option<i64>) -> Option<String> {
    let aranan = normal(ad);
    let adi_tutar = |e: &Value| {
        ["en", "tr"].iter().any(|d| {
            e["labels"][d]["value"]
                .as_str()
                .is_some_and(|x| normal(x) == aranan)
                || e["aliases"][d].as_array().is_some_and(|a| {
                    a.iter()
                        .filter_map(|x| x["value"].as_str())
                        .any(|x| normal(x) == aranan)
                })
        })
    };
    let uygun: Vec<&String> = kimlikler
        .iter()
        .filter(|k| adi_tutar(&json["entities"][k.as_str()]))
        .collect();
    match yil {
        // Eşitlikte aramanın sırası korunur (min_by_key ilkini döndürür).
        Some(y) => uygun
            .into_iter()
            .min_by_key(|k| {
                claim_year(&json["entities"][k.as_str()], "P577").map_or(50, |x| (x - y).abs())
            })
            .cloned(),
        None => uygun.first().map(|k| k.to_string()),
    }
}

/// Künyeyi internetten toplar. Bulunamazsa boş döner; `Err` yalnızca bağlantı yoksa.
pub fn getir(ad: &str, appid: Option<i64>, yil: Option<i64>) -> Result<Kunye, String> {
    let mut varlik: Option<(String, Value)> = None;
    if let Some(a) = appid {
        // P1733: Steam uygulama kimliği. Ad benzerliğine gerek kalmaz.
        if let Some(k) = ara(&format!("haswbstatement:P1733={a}"))?
            .into_iter()
            .next()
        {
            varlik = Some((k.clone(), varliklar(&[k])?));
        }
    }
    if varlik.is_none() {
        let kimlikler = ara(&format!("{ad} haswbstatement:P31=Q7889"))?;
        if !kimlikler.is_empty() {
            let json = varliklar(&kimlikler)?;
            varlik = sec(&json, &kimlikler, ad, yil).map(|k| (k, json));
        }
    }
    let Some((kimlik, json)) = varlik else {
        return Ok(Kunye::default());
    };
    let e = &json["entities"][kimlik.as_str()];
    let mut out = match e["sitelinks"]["enwiki"]["title"].as_str() {
        Some(baslik) => sor(&format!(
            "https://en.wikipedia.org/w/api.php?action=parse&format=json&formatversion=2&prop=wikitext\
             &section=0&redirects=1&page={}",
            enc(baslik)
        ))?["parse"]["wikitext"]
            .as_str()
            .map(kutu)
            .unwrap_or_default(),
        None => Kunye::default(),
    };

    // Kutuda olmayanlar Wikidata'dan (P287 tasarımcı, P57 yönetmen, P178 geliştirici, P123 yayımcı).
    let eksik: Vec<(usize, Vec<String>)> = [
        (&out.tasarimci, "P287"),
        (&out.yonetmen, "P57"),
        (&out.gelistirici, "P178"),
        (&out.yayimci, "P123"),
    ]
    .iter()
    .enumerate()
    .filter(|(_, (dolu, _))| dolu.is_empty())
    .map(|(i, (_, p))| (i, claim_ids(e, p, 4)))
    .filter(|(_, ids)| !ids.is_empty())
    .collect();
    if !eksik.is_empty() {
        let hepsi: Vec<&str> = eksik
            .iter()
            .flat_map(|(_, ids)| ids.iter().map(String::as_str))
            .collect();
        let adlar = etiketler(&sor(&format!(
            "https://www.wikidata.org/w/api.php?action=wbgetentities&format=json&ids={}\
             &props=labels&languages=en%7Cmul%7Ctr",
            hepsi.join("%7C")
        ))?);
        for (i, ids) in &eksik {
            let hedef = match i {
                0 => &mut out.tasarimci,
                1 => &mut out.yonetmen,
                2 => &mut out.gelistirici,
                _ => &mut out.yayimci,
            };
            for ad in ids.iter().filter_map(|k| adlar.get(k)) {
                ekle(hedef, ad);
            }
        }
    }
    Ok(out)
}

/// Kimlik → özel ad. Kişi ve firma adları çevrilmez: önce İngilizce, sonra ortak ad, sonra Türkçe.
fn etiketler(json: &Value) -> HashMap<String, String> {
    json["entities"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, e)| {
                    ["en", "mul", "tr"]
                        .iter()
                        .find_map(|d| e["labels"][d]["value"].as_str())
                        .map(|v| (k.clone(), v.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---- Vikipedi oyun kutusu ----

/// "{{Infobox video game | designer = … }}" içinden künye.
pub fn kutu(metin: &str) -> Kunye {
    let mut out = Kunye::default();
    let kucuk = metin.to_ascii_lowercase();
    let Some(bas) = ["{{infobox video game", "{{infobox vg"]
        .iter()
        .find_map(|k| kucuk.find(k))
    else {
        return out;
    };
    for alan in alanlar(&metin[bas..]) {
        let Some((ad, deger)) = alan.split_once('=') else {
            continue;
        };
        let (hedef, kisi) = match ad.trim().to_ascii_lowercase().as_str() {
            "designer" | "designers" => (&mut out.tasarimci, true),
            "director" | "directors" => (&mut out.yonetmen, true),
            "developer" | "developers" => (&mut out.gelistirici, false),
            "publisher" | "publishers" => (&mut out.yayimci, false),
            _ => continue,
        };
        for x in adlar(deger, kisi) {
            ekle(hedef, &x);
        }
    }
    out
}

/// Kutunun en dıştaki `|` ile ayrılmış alanları; iç şablon ve bağlantılardaki `|` ayırmaz.
fn alanlar(kutu: &str) -> Vec<&str> {
    let b = kutu.as_bytes();
    let (mut sablon, mut bag, mut son, mut i) = (0i32, 0i32, None::<usize>, 0usize);
    let mut out = Vec::new();
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            (b'{', Some(b'{')) => {
                sablon += 1;
                i += 2;
                continue;
            }
            (b'}', Some(b'}')) => {
                sablon -= 1;
                if sablon == 0 {
                    if let Some(s) = son {
                        out.push(&kutu[s..i]);
                    }
                    return out;
                }
                i += 2;
                continue;
            }
            (b'[', Some(b'[')) => {
                bag += 1;
                i += 2;
                continue;
            }
            (b']', Some(b']')) => {
                bag -= 1;
                i += 2;
                continue;
            }
            (b'|', _) if sablon == 1 && bag <= 0 => {
                if let Some(s) = son {
                    out.push(&kutu[s..i]);
                }
                son = Some(i + 1);
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// `bas` ile başlayıp `son` ile biten parçaları siler (iç içe olmayanlar için).
fn sil(s: &str, bas: &str, son: &str) -> String {
    let mut out = String::new();
    let mut kalan = s;
    while let Some(i) = kalan.find(bas) {
        out.push_str(&kalan[..i]);
        match kalan[i..].find(son) {
            Some(j) => kalan = &kalan[i + j + son.len()..],
            None => return out,
        }
    }
    out.push_str(kalan);
    out
}

/// `<ref …>…</ref>` ve `<ref … />` notlarını siler.
fn notsuz(s: &str) -> String {
    let mut out = String::new();
    let mut kalan = s;
    while let Some(i) = kalan.find("<ref") {
        out.push_str(&kalan[..i]);
        let Some(j) = kalan[i..].find('>') else {
            return out;
        };
        if kalan[i..i + j].ends_with('/') {
            kalan = &kalan[i + j + 1..];
        } else {
            match kalan[i..].find("</ref>") {
                Some(k) => kalan = &kalan[i + k + 6..],
                None => return out,
            }
        }
    }
    out.push_str(kalan);
    out
}

/// `[[Sayfa|Görünen]]` → "Görünen". Resimler atılır.
fn baglantisiz(s: &str) -> String {
    let mut out = String::new();
    let mut kalan = s;
    while let Some(i) = kalan.find("[[") {
        out.push_str(&kalan[..i]);
        let Some(j) = kalan[i..].find("]]") else {
            return out;
        };
        let ic = &kalan[i + 2..i + j];
        if !ic.starts_with("File:") && !ic.starts_with("Image:") {
            out.push_str(ic.rsplit('|').next().unwrap_or(ic));
        }
        kalan = &kalan[i + j + 2..];
    }
    out.push_str(kalan);
    out
}

/// Çıkış listelerindeki bölge kodları.
const BOLGE: [&str; 16] = [
    "WW", "NA", "EU", "JP", "PAL", "AU", "AUS", "UK", "US", "CN", "TW", "KR", "KO", "HK", "ROW",
    "BR",
];

/// Liste şablonlarını satırlara açar; dipnot, bayrak gibi ötekileri siler. En içtekinden başlar.
fn sablonsuz(s: &str) -> String {
    let mut s = s.to_string();
    while let Some(i) = s.rfind("{{") {
        let Some(j) = s[i..].find("}}") else {
            s.truncate(i);
            break;
        };
        let ic = s[i + 2..i + j].to_string();
        let ad = ic
            .split(['|', '\n'])
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let satirici = ["nowrap", "nobold", "longitem", "small"].contains(&ad.as_str());
        let liste = [
            "ubl",
            "ublist",
            "unbulleted list",
            "plainlist",
            "plain list",
            "flatlist",
            "hlist",
            "collapsible list",
            "video game release",
            "vgrelease",
        ]
        .contains(&ad.as_str());
        let yerine = if satirici || liste {
            let ic = ic
                .split('|')
                .skip(1)
                // "JP|Bandai|WW|FromSoftware": bölge kodları ad değildir.
                .filter(|x| !x.contains('=') && !BOLGE.contains(&x.trim()))
                .collect::<Vec<_>>()
                .join("\n");
            // Liste öncesindeki yazıya yapışmasın ("Riot Games{{Video game release|CN|…").
            if liste {
                format!("\n{ic}\n")
            } else {
                ic
            }
        } else {
            String::new()
        };
        s.replace_range(i..i + j + 2, &yerine);
    }
    s
}

fn adlar(deger: &str, kisi: bool) -> Vec<String> {
    let s = sil(deger, "<!--", "-->");
    let s = notsuz(&s);
    let s = sil(&s, "<small>", "</small>");
    let s = sablonsuz(&baglantisiz(&s));
    // <br>, <br />, <BR/> ve kalan bütün etiketler satır sonu sayılır.
    let mut duz = String::new();
    let mut icinde = false;
    for c in s.replace("&nbsp;", " ").replace("&amp;", "&").chars() {
        match c {
            '<' => icinde = true,
            '>' if icinde => {
                icinde = false;
                duz.push('\n');
            }
            _ if !icinde => duz.push(c),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for satir in duz.lines() {
        let satir = satir.trim().trim_start_matches('*').trim();
        // Tamamı kalın olan satır başlıktır ("'''Konsol'''"), ad değil.
        if satir.starts_with("'''") && satir.ends_with("'''") {
            continue;
        }
        let satir = satir.replace("'''", "").replace("''", "");
        // "Hidetaka Miyazaki (yönetmen)" → parantezsiz.
        let satir = match satir.find(" (") {
            Some(i) => satir[..i].to_string(),
            None => satir,
        };
        if kisi {
            // Firmalarda virgül ada dahildir ("Koei Tecmo Games Co., Ltd."); kişilerde ayraçtır.
            out.extend(
                satir
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !["Jr.", "Sr.", "II", "III"].contains(x))
                    .map(str::to_string),
            );
        } else {
            out.push(satir);
        }
    }
    out.retain(|x| !x.trim().is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn oyun_kutusu_okunur() {
        let m = r#"{{Short description|2022 video game}}
{{Infobox video game
| title = Elden Ring
| image = File:Elden Ring Box art.jpg
| caption = Cover art featuring [[X|Y]]
| developer = [[FromSoftware]]<ref name="a">{{cite web |title=x |url=https://x/?a=b}}</ref>
| publisher = {{ubl|[[Bandai Namco Entertainment]]|FromSoftware (Japan)<ref name="b" />}}
| director = {{Unbulleted list|[[Hidetaka Miyazaki]]|Yui Tanimura}}
| producer =
| designer = {{Collapsible list|title={{nobold|3 designers}}|Yuji Kaneko|Hiroshi Yoshida<!-- not -->|Kaneko|yuji kaneko}}
| engine =
}}
'''''Elden Ring''''' is a game with designer = Nobody."#;
        let k = kutu(m);
        assert_eq!(k.gelistirici, ["FromSoftware"]);
        assert_eq!(k.yayimci, ["Bandai Namco Entertainment", "FromSoftware"]);
        assert_eq!(k.yonetmen, ["Hidetaka Miyazaki", "Yui Tanimura"]);
        assert_eq!(k.tasarimci, ["Yuji Kaneko", "Hiroshi Yoshida", "Kaneko"]);
    }

    #[test]
    fn oyun_kutusu_farkli_yazimlar() {
        let m = "{{infobox video game\n|developer={{Plainlist|\n* '''PC'''\n* [[Koei Tecmo Games Co., Ltd.]]\n* [[Team Ninja]] <small>(PS5)</small>\n}}\n|designer=[[Greg Street]], [[Christina Norman (designer)|Christina Norman]]<br />Jeff Kaplan}}";
        let k = kutu(m);
        assert_eq!(k.gelistirici, ["Koei Tecmo Games Co., Ltd.", "Team Ninja"]);
        assert_eq!(
            k.tasarimci,
            ["Greg Street", "Christina Norman", "Jeff Kaplan"]
        );
        // Bölgeli yayımcı listesi: kodlar düşer, öndeki ad yapışmaz (VALORANT, Elden Ring).
        let k = kutu("{{Infobox video game | publisher = Riot Games{{Video game release|CN|[[Tencent Games]]<ref name=\"cn\" />|TW|[[Taiwan Mobile]] (since 2020)}} | director={{ubl|Andy Ho|Joe Ziegler (former)}} }}");
        assert_eq!(k.yayimci, ["Riot Games", "Tencent Games", "Taiwan Mobile"]);
        assert_eq!(k.yonetmen, ["Andy Ho", "Joe Ziegler"]);
        assert_eq!(kutu("{{Infobox film | director = X }}"), Kunye::default());
        // Yarım kalmış metin çökertmez.
        assert_eq!(
            kutu("{{Infobox video game | designer = {{ubl|[[A"),
            Kunye::default()
        );
        assert!(adlar("{{ubl|[[Ç|Şule", true).is_empty());
    }

    #[test]
    fn dogru_oyun_secilir() {
        let ids: Vec<String> = ["Q1", "Q2", "Q3"].map(String::from).to_vec();
        let j = json!({"entities":{
            "Q1":{"labels":{"en":{"value":"Resident Evil 4 VR"}}},
            "Q2":{"labels":{"en":{"value":"Resident Evil 4"}},"claims":{"P577":[{"mainsnak":{"datavalue":{"value":{"time":"+2005-01-11T00:00:00Z"}}}}]}},
            "Q3":{"labels":{"en":{"value":"Resident Evil 4 Remake"}},"aliases":{"en":[{"value":"Resident Evil 4"}]},
                  "claims":{"P577":[{"mainsnak":{"datavalue":{"value":{"time":"+2023-03-24T00:00:00Z"}}}}]}}
        }});
        let s = |y| sec(&j, &ids, "Resident Evil™ 4", y);
        assert_eq!(s(Some(2023)).as_deref(), Some("Q3"));
        assert_eq!(s(Some(2005)).as_deref(), Some("Q2"));
        assert_eq!(s(None).as_deref(), Some("Q2"));
        assert_eq!(sec(&j, &ids, "Başka", None), None);
        let arama = json!({"query":{"search":[{"title":"Q42"},{"title":"Property:P1"}]}});
        assert_eq!(arama_kimlikleri(&arama), ["Q42"]);
    }

    #[test]
    fn kisi_adlari_cevrilmez() {
        let j = json!({"entities":{"Q1":{"labels":{"tr":{"value":"T"},"en":{"value":"E"}}},"Q2":{"labels":{"tr":{"value":"Yalnız"}}}}});
        let e = etiketler(&j);
        assert_eq!(e["Q1"], "E");
        assert_eq!(e["Q2"], "Yalnız");
    }

    /// Gerçek kaynaklarla deneme: `cargo test canli_kunye -- --ignored --nocapture`
    #[test]
    #[ignore = "internet ister"]
    fn canli_kunye() {
        for (ad, id, yil) in [
            ("ELDEN RING", Some(1245620), Some(2022)),
            ("Hades II", Some(1145350), Some(2025)),
            ("Hollow Knight", Some(367520), Some(2017)),
            ("The Witcher 3: Wild Hunt", Some(292030), Some(2015)),
            ("Counter-Strike 2", Some(730), Some(2012)),
            ("Rust", Some(252490), Some(2018)),
            ("VALORANT", None, None),
            ("Minecraft", None, None),
            ("League of Legends", None, None),
            ("Red Dead Redemption 2", None, Some(2019)),
            ("Unturned", Some(304930), Some(2017)),
            ("Stardew Valley", Some(413150), Some(2016)),
            ("Fortnite", None, None),
        ] {
            println!("{ad}: {:?}", getir(ad, id, yil));
        }
    }
}
