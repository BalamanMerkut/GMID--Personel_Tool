// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/istatistik [kişi]`: Altın Salonu karnesi. Oyun oyun galibiyet, altın farkı ve seri; en çok düello edilen rakip
//! ve (başkasına bakılıyorsa) aradaki skor. Veri `crate::istatistik` defterinden gelir.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::slot::renk;
use super::{kayit, lfg, Bot};
use crate::istatistik::Satir;
use image::RgbaImage;
use serde_json::{json, Value};

const DOSYA: &str = "istatistik.png";
const G: u32 = 960;
const UST: u32 = 250;
const SATIR: u32 = 56;

pub fn komut() -> Value {
    json!({
        "name": "istatistik",
        "type": 1,
        "description": "Altın Salonu karnesi: düello, slot, rulet… galibiyetler, altın, seriler",
        "contexts": [0],
        "options": [{ "type": 6, "name": "kişi", "description": "Kimin karnesi", "required": false }],
    })
}

type Karne = Vec<(&'static str, &'static str, Satir)>;

fn isaretli(n: i64) -> String {
    format!("{}{}", if n > 0 { "+" } else { "" }, binlik(n))
}

/// Artı yeşil, eksi kırmızı, sıfır soluk.
fn net_rengi(n: i64) -> image::Rgba<u8> {
    match n {
        1.. => renk(0x7FD6A0),
        0 => SOLUK,
        _ => renk(0xF0897F),
    }
}

fn sagdan(t: &mut RgbaImage, m: &str, x: f32, y: f32, tip: Yazi, boy: f32, c: image::Rgba<u8>) {
    let g = cizim::genislik(m, tip, boy);
    cizim::yaz(t, m, x - g, y, tip, boy, c);
}

pub fn ciz(ad: &str, avatar: Option<&RgbaImage>, l: &Karne) -> Vec<u8> {
    let yuk = UST + 40 + SATIR * l.len() as u32 + 24;
    let mut t = cizim::degrade(G, yuk, [38, 33, 28], [22, 21, 22]);
    // Üst şerit: avatar, ad, toplamlar.
    cizim::kutu_renk(&mut t, 0, 0, G, 6, 0.0, ALTIN);
    cizim::kutu_renk(&mut t, 32, 32, 92, 92, 46.0, ALTIN);
    match avatar {
        Some(r) => cizim::yapistir_yuvarlak(&mut t, r, 36, 36, 84, 42.0),
        None => {
            cizim::kutu_renk(&mut t, 36, 36, 84, 84, 42.0, renk(0x3A3F4A));
            let h: String = ad.chars().take(1).collect();
            cizim::yaz_orta(
                &mut t,
                &h.to_uppercase(),
                78.0,
                93.0,
                Yazi::Kalin,
                42.0,
                BEYAZ,
            );
        }
    }
    let isim = cizim::sigdir(ad, Yazi::Kalin, 38.0, 780.0);
    cizim::yaz(&mut t, &isim, 146.0, 78.0, Yazi::Kalin, 38.0, BEYAZ);
    cizim::yaz(
        &mut t,
        "Altın Salonu karnesi",
        147.0,
        110.0,
        Yazi::Yari,
        20.0,
        SOLUK,
    );
    let top = |f: fn(&Satir) -> i64| l.iter().map(|x| f(&x.2)).sum::<i64>();
    let net = top(Satir::net);
    let hepsi = Satir {
        kazanan: top(|s| s.kazanan),
        kaybeden: top(|s| s.kaybeden),
        ..Satir::default()
    };
    let oran = hepsi.oran().map_or("–".into(), |o| format!("%{o}"));
    let en = |f: fn(&Satir) -> i64| l.iter().map(|x| f(&x.2)).max().unwrap_or(0);
    let kutular = [
        ("oyun", binlik(top(|s| s.oynanan)), BEYAZ),
        ("kazanma", oran, BEYAZ),
        ("altın farkı", isaretli(net), net_rengi(net)),
        ("en büyük kazanç", binlik(en(|s| s.en_buyuk)), BEYAZ),
        ("en uzun seri", binlik(en(|s| s.en_seri)), BEYAZ),
    ];
    let gen = (G - 64 - 4 * 12) / 5;
    for (i, (etiket, deger, c)) in kutular.iter().enumerate() {
        let x = 32 + i as u32 * (gen + 12);
        cizim::kutu_renk(&mut t, x as i64, 146, gen, 82, 16.0, renk(0x141414));
        let orta = x as f32 + gen as f32 / 2.0;
        let d = cizim::sigdir(deger, Yazi::Kalin, 28.0, gen as f32 - 14.0);
        cizim::yaz_orta(&mut t, &d, orta, 185.0, Yazi::Kalin, 28.0, *c);
        cizim::yaz_orta(&mut t, etiket, orta, 212.0, Yazi::Yari, 16.0, SOLUK);
    }
    // Tablo: oyun, galibiyet çubuğu, G–M, seri, altın farkı.
    let y0 = UST as f32 + 26.0;
    cizim::yaz(&mut t, "Oyun", 48.0, y0, Yazi::Yari, 16.0, SOLUK);
    cizim::yaz(
        &mut t,
        "Kazandı / kaybetti",
        236.0,
        y0,
        Yazi::Yari,
        16.0,
        SOLUK,
    );
    sagdan(&mut t, "En uzun seri", 742.0, y0, Yazi::Yari, 16.0, SOLUK);
    sagdan(&mut t, "Altın", 912.0, y0, Yazi::Yari, 16.0, SOLUK);
    for (i, (_, oyun, s)) in l.iter().enumerate() {
        let y = UST + 40 + i as u32 * SATIR;
        if i % 2 == 0 {
            cizim::kutu_renk(&mut t, 32, y as i64, G - 64, SATIR, 12.0, renk(0x201E1C));
        }
        let taban = y as f32 + 36.0;
        cizim::yaz(&mut t, oyun, 48.0, taban, Yazi::Kalin, 22.0, BEYAZ);
        // Çubuk: yeşil kazanılan, kırmızı kaybedilen.
        let n = s.kazanan + s.kaybeden;
        let (bx, by, bg) = (236i64, y as i64 + 21, 200u32);
        let zemin = if n > 0 { 0xB4554D } else { 0x3A3834 };
        cizim::kutu_renk(&mut t, bx, by, bg, 14, 7.0, renk(zemin));
        if s.kazanan > 0 {
            let g = ((bg as i64 * s.kazanan / n) as u32).max(14);
            cizim::kutu_renk(&mut t, bx, by, g, 14, 7.0, renk(0x5CC08A));
        }
        let gm = format!("{} – {}", binlik(s.kazanan), binlik(s.kaybeden));
        cizim::yaz(&mut t, &gm, 452.0, taban - 1.0, Yazi::Yari, 20.0, BEYAZ);
        sagdan(
            &mut t,
            &binlik(s.en_seri),
            742.0,
            taban,
            Yazi::Yari,
            20.0,
            BEYAZ,
        );
        let net = s.net();
        sagdan(
            &mut t,
            &isaretli(net),
            912.0,
            taban,
            Yazi::Kalin,
            22.0,
            net_rengi(net),
        );
    }
    cizim::png(t)
}

impl Bot {
    pub(super) fn istatistik(&self, d: &Value) {
        let (Some(id), Some(token), Some(basan)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["member"]["user"]["id"].as_str(),
        ) else {
            return;
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        let hedef = d["data"]["options"][0]["value"].as_str();
        let kim = hedef.unwrap_or(basan);
        let u = match hedef {
            Some(h) => &d["data"]["resolved"]["users"][h],
            None => &d["member"]["user"],
        };
        let ad = u["global_name"]
            .as_str()
            .or(u["username"].as_str())
            .unwrap_or("Üye");
        let (l, rakipler, skor) = {
            let db = self.s.db();
            (
                db.istatistik(kim).unwrap_or_default(),
                db.duello_rakipleri(kim, 3).unwrap_or_default(),
                db.duello_skoru(basan, kim).unwrap_or_default(),
            )
        };
        let sonuc = if l.is_empty() {
            let m = if kim == basan {
                "Karneniz henüz boş, efendim. `/slot` ya da `/düello` ile başlayabilirsiniz; sayım bu sürümden itibaren tutuluyor.".to_string()
            } else {
                format!("<@{kim}> Altın Salonu'nda henüz oynamamış, efendim.")
            };
            self.rest.iste("POST", &yol, Some(&lfg::gizli(&m)))
        } else {
            let mut yazi = Vec::new();
            if kim != basan && skor != (0, 0) {
                yazi.push(format!(
                    "⚔️ Aranızdaki skor: <@{basan}> **{} – {}** <@{kim}>",
                    skor.0, skor.1
                ));
            }
            if !rakipler.is_empty() {
                let r: Vec<String> = rakipler
                    .iter()
                    .map(|r| format!("<@{}> **{} – {}**", r.id, r.galibiyet, r.maglubiyet))
                    .collect();
                yazi.push(format!("🎲 En çok düello ettikleri: {}", r.join(" · ")));
            }
            let avatar = kayit::avatar(u).and_then(|a| cizim::resim_indir(&a));
            let png = ciz(ad, avatar.as_ref(), &l);
            let g = json!({ "type": 4, "data": {
                "embeds": [{
                    "color": super::oda::RENK,
                    "description": yazi.join("\n"),
                    "image": { "url": format!("attachment://{DOSYA}") },
                    "footer": { "text": "Ayrıntısı uygulamada: Altın Salonu → İstatistik · Gerçek para yok" },
                }],
                "attachments": [{ "id": 0, "filename": DOSYA }],
                "allowed_mentions": { "parse": [] },
            } });
            self.rest.iste_dosya("POST", &yol, &g, DOSYA, &png)
        };
        if let Err(e) = sonuc {
            eprintln!("[bot] İstatistik kartı gönderilemedi: {e}");
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kart_cizilir() {
        let s = |kazanan, kaybeden, kazanc, kayip, en_seri| Satir {
            oynanan: kazanan + kaybeden,
            kazanan,
            kaybeden,
            kazanc,
            kayip,
            en_buyuk: kazanc / 3,
            seri: 1,
            en_seri,
        };
        let l: Karne = vec![
            ("duello", "Düello", s(14, 9, 6_200, 3_900, 5)),
            ("blackjack", "Blackjack", s(31, 40, 18_400, 21_050, 4)),
            ("slot", "Slot", s(210, 396, 41_000, 38_200, 6)),
            ("rulet", "Rulet", s(12, 12, 1_500, 1_500, 3)),
            ("okey", "Okey", s(0, 3, 0, 300, 0)),
        ];
        for (n, l) in [l.clone(), l[..1].to_vec()].iter().enumerate() {
            let png = ciz("Emirhan", None, l);
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(k) = std::env::var_os("GMID_KARNE_ORNEK") {
                let _ = std::fs::write(std::path::Path::new(&k).join(format!("karne{n}.png")), png);
            }
        }
    }
}
