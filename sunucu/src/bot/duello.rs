// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/düello @kişi <bahis>`: iki üye ortaya aynı miktarda altın koyar, ikişer zar atar; büyük atan alır (eşitlikte
//! yeniden atılır). Meydan okunan "Kabul" demeden altın yer değiştirmez; davet 10 dakika geçerli. Kart yeşil
//! çuhalı masa olarak çizilir. Durum düğmenin kimliğinde taşınır; aynı mesaj ikinci kez oynanamaz.
//! Oyun, yalnız iki oyuncunun gördüğü geçici kanalda geçer (`duello_oda.rs`); kanal açılamazsa komutun yazıldığı
//! yerde oynanır.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::duello_oda::{Bitti, Oda};
use super::slot::{daire, renk, sekil, sembol, yuvarlak};
use super::{kayit, lfg, Bot};
use crate::salon::{self, Hata, EN_AZ_BAHIS, EN_COK_BAHIS};
use image::RgbaImage;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;

pub const AD: &str = "düello";
const DOSYA: &str = "duello.png";
const G: u32 = 960;
const Y: u32 = 440;
const GECERLI_SN: i64 = 600;

pub fn komut() -> Value {
    json!({
        "name": AD,
        "type": 1,
        "description": "Birine zar düellosu teklif et: büyük atan ortadaki altını alır",
        "contexts": [0],
        "options": [
            { "type": 6, "name": "kişi", "description": "Kime meydan okuyorsun", "required": true },
            { "type": 4, "name": "bahis", "description": "İki tarafın da koyacağı altın (10 ile 100.000 arası)",
              "required": true, "min_value": EN_AZ_BAHIS, "max_value": EN_COK_BAHIS },
        ],
    })
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Eylem {
    Kabul,
    Vazgec,
    Rovans,
    /// Düello odasını hemen kapat.
    Kapat,
}

/// Düğmenin kimliği: `duello:<eylem>:<isteyen>:<rakip>:<bahis>:<saniye>`.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Dugme<'a> {
    eylem: Eylem,
    isteyen: &'a str,
    rakip: &'a str,
    bahis: i64,
    zaman: i64,
}

impl<'a> Dugme<'a> {
    pub fn oku(d: &'a Value) -> Option<Dugme<'a>> {
        let mut p = d["data"]["custom_id"]
            .as_str()?
            .strip_prefix("duello:")?
            .split(':');
        let eylem = match p.next()? {
            "k" => Eylem::Kabul,
            "v" => Eylem::Vazgec,
            "r" => Eylem::Rovans,
            "o" => Eylem::Kapat,
            _ => return None,
        };
        Some(Dugme {
            eylem,
            isteyen: p.next()?,
            rakip: p.next()?,
            bahis: p.next()?.parse().ok()?,
            zaman: p.next()?.parse().ok()?,
        })
    }
}

/// `bitti` yoksa davet düğmeleri; varsa Rövanş (odadaysa yanında "Odayı kapat").
fn dugmeler(isteyen: &str, rakip: &str, bahis: i64, sn: i64, bitti: bool, odada: bool) -> Value {
    let k = |e: &str| format!("duello:{e}:{isteyen}:{rakip}:{bahis}:{sn}");
    let b = if bitti {
        let mut l = vec![
            json!({ "type": 2, "style": 1, "label": "Rövanş", "emoji": { "name": "🎲" }, "custom_id": k("r") }),
        ];
        if odada {
            l.push(json!({ "type": 2, "style": 2, "label": "Odayı kapat", "custom_id": k("o") }));
        }
        json!(l)
    } else {
        json!([
            { "type": 2, "style": 3, "label": format!("Kabul ({})", binlik(bahis)), "emoji": { "name": "⚔️" }, "custom_id": k("k") },
            { "type": 2, "style": 2, "label": "Vazgeç", "custom_id": k("v") },
        ])
    };
    json!([{ "type": 1, "components": b }])
}

/// Karttaki oyuncu.
pub struct Oyuncu {
    ad: String,
    resim: Option<RgbaImage>,
}

impl Oyuncu {
    fn yeni(u: &Value) -> Oyuncu {
        Oyuncu {
            ad: ad(u).to_string(),
            resim: kayit::avatar(u).and_then(|a| cizim::resim_indir(&a)),
        }
    }
}

fn ad(u: &Value) -> &str {
    u["global_name"]
        .as_str()
        .or(u["username"].as_str())
        .unwrap_or("Üye")
}

type Zarlar = [[u32; 2]; 2];

/// Eşitlik bozulana kadar atar; (son zarlar, kaç kez berabere kaldı).
fn at() -> (Zarlar, u32) {
    let mut esit = 0;
    loop {
        let z = [[0; 2]; 2].map(|c: [u32; 2]| c.map(|_| salon::zar(6) + 1));
        if z[0].iter().sum::<u32>() != z[1].iter().sum::<u32>() {
            return (z, esit);
        }
        esit += 1;
    }
}

fn zar_ciz(t: &mut RgbaImage, x: u32, y: u32, boy: u32, deger: Option<u32>, c: u32) {
    // Gölge, gövde, üst parıltı.
    cizim::kutu_renk(
        t,
        x as i64 + 5,
        y as i64 + 7,
        boy,
        boy,
        18.0,
        renk(0x0C2A1C),
    );
    let k = (x, y, boy);
    sekil(t, k, c, &|u, v| {
        yuvarlak(u, v, [0.0, 0.0, 100.0, 100.0], 19.0)
    });
    let Some(d) = deger else {
        cizim::yaz_orta(
            t,
            "?",
            (x + boy / 2) as f32,
            (y + boy / 2) as f32 + 19.0,
            Yazi::Kalin,
            54.0,
            BEYAZ,
        );
        return;
    };
    let (a, o, b) = (26.0, 50.0, 74.0);
    let noktalar: &[(f32, f32)] = match d {
        1 => &[(o, o)],
        2 => &[(a, a), (b, b)],
        3 => &[(a, a), (o, o), (b, b)],
        4 => &[(a, a), (b, a), (a, b), (b, b)],
        5 => &[(a, a), (b, a), (o, o), (a, b), (b, b)],
        _ => &[(a, a), (b, a), (a, o), (b, o), (a, b), (b, b)],
    };
    sekil(t, k, 0xFFFFFF, &|u, v| {
        noktalar.iter().any(|(x, y)| daire(u, v, *x, *y, 10.0))
    });
}

/// Masa: solda isteyen, sağda rakip. `zarlar` yoksa davet kartı.
pub fn ciz(o: [&Oyuncu; 2], bahis: i64, zarlar: Option<Zarlar>) -> Vec<u8> {
    let mut t = cizim::degrade(G, Y, [58, 34, 18], [40, 23, 12]);
    // Ahşap kenar, altın şerit, çuha.
    cizim::kutu_renk(&mut t, 16, 16, G - 32, Y - 32, 40.0, renk(0xB8892A));
    let cuha = cizim::degrade(G - 38, Y - 38, [30, 104, 68], [16, 66, 43]);
    cizim::yapistir_kapla(&mut t, &cuha, 19, 19, G - 38, Y - 38, 37.0);
    let toplam = zarlar.map(|z| z.map(|c| c.iter().sum::<u32>()));
    let kazanan = toplam.map(|s| usize::from(s[1] > s[0]));
    for i in 0..2 {
        let orta = if i == 0 { 150.0 } else { G as f32 - 150.0 };
        let (ox, boy) = (orta as i64 - 70, 140u32);
        let sen = kazanan == Some(i);
        let cerceve = if sen { 0xF2CE62 } else { 0x0F3D28 };
        cizim::kutu_renk(&mut t, ox - 7, 95, boy + 14, boy + 14, 77.0, renk(cerceve));
        match &o[i].resim {
            Some(r) => cizim::yapistir_yuvarlak(&mut t, r, ox, 102, boy, 70.0),
            None => {
                cizim::kutu_renk(&mut t, ox, 102, boy, boy, 70.0, renk(0x3A3F4A));
                let harf: String = o[i].ad.chars().take(1).collect();
                cizim::yaz_orta(
                    &mut t,
                    &harf.to_uppercase(),
                    orta,
                    196.0,
                    Yazi::Kalin,
                    64.0,
                    BEYAZ,
                );
            }
        }
        if sen {
            sembol(&mut t, 1, (orta as u32 - 40, 30, 80));
        }
        let isim = cizim::sigdir(&o[i].ad, Yazi::Kalin, 27.0, 236.0);
        let c = if sen { ALTIN } else { BEYAZ };
        cizim::yaz_orta(&mut t, &isim, orta, 292.0, Yazi::Kalin, 27.0, c);
        if let Some(s) = toplam {
            cizim::yaz_orta(&mut t, &s[i].to_string(), orta, 344.0, Yazi::Kalin, 46.0, c);
        }
        // Zarlar: her tarafın kendi rengi, ortaya yakın.
        let zx = if i == 0 { 274 } else { G - 274 - 88 };
        let zc = if i == 0 { 0xB3302E } else { 0x2B57A5 };
        for (n, zy) in [84u32, 190].into_iter().enumerate() {
            zar_ciz(&mut t, zx, zy, 88, zarlar.map(|z| z[i][n]), zc);
        }
    }
    let orta = G as f32 / 2.0;
    cizim::yaz_orta(&mut t, "VS", orta, 176.0, Yazi::Kalin, 60.0, ALTIN);
    cizim::yaz_orta(&mut t, "ORTADA", orta, 224.0, Yazi::Yari, 17.0, SOLUK);
    cizim::yaz_orta(
        &mut t,
        &binlik(bahis * 2),
        orta,
        258.0,
        Yazi::Kalin,
        32.0,
        ALTIN,
    );
    let alt = match kazanan {
        Some(k) => format!(
            "{} kazandı · +{} altın",
            cizim::sigdir(&o[k].ad, Yazi::Kalin, 28.0, 420.0),
            binlik(bahis)
        ),
        None => "Zarlar hazır, cevap bekleniyor".to_string(),
    };
    cizim::yaz_orta(
        &mut t,
        &alt,
        orta,
        396.0,
        Yazi::Kalin,
        28.0,
        if kazanan.is_some() { ALTIN } else { BEYAZ },
    );
    cizim::png(t)
}

/// Davetin yazısı ve düğmeleri.
fn davet(a: &str, b: &str, bahis: i64) -> (String, Value) {
    let sn = crate::db::simdi() / 1000;
    let yazi = format!(
        "⚔️ <@{a}> meydan okuyor: **{}** altınlık zar düellosu.\nDavet <t:{}:R> düşer.",
        binlik(bahis),
        sn + GECERLI_SN
    );
    (yazi, dugmeler(a, b, bahis, sn, false, false))
}

/// Mesaj gövdesi; `resimli` ise kart ayrıca eklenir.
fn govde(yazi: &str, etiket: Option<&str>, dugme: Value, resimli: bool) -> Value {
    let mut e = json!({
        "color": super::oda::RENK,
        "description": yazi,
        "footer": { "text": "İkişer zar, büyük atan alır · Eşitlikte yeniden atılır · Gerçek para yok" },
    });
    let mut ekler = json!([]);
    if resimli {
        e["image"] = json!({ "url": format!("attachment://{DOSYA}") });
        ekler = json!([{ "id": 0, "filename": DOSYA }]);
    }
    let kimler: Vec<&str> = etiket.into_iter().collect();
    json!({
        "content": etiket.map(|k| format!("<@{k}>")).unwrap_or_default(),
        "embeds": [e],
        "attachments": ekler,
        "allowed_mentions": { "users": kimler },
        "components": dugme,
    })
}

/// Mesaj daha önce sonuçlandıysa `false` (hızlı çift tıklama altını iki kez taşımasın).
fn ilk_kez(mesaj: &str) -> bool {
    static BITEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let mut b = BITEN.lock().unwrap_or_else(|e| e.into_inner());
    let b = b.get_or_insert_with(HashSet::new);
    if b.len() > 2000 {
        b.clear();
    }
    b.insert(mesaj.to_string())
}

impl Bot {
    pub(super) fn duello(&self, d: &Value) {
        let basan = &d["member"]["user"];
        let (Some(id), Some(token), Some(uyg), Some(kim)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["application_id"].as_str(),
            basan["id"].as_str(),
        ) else {
            return;
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        let asil = format!("/webhooks/{uyg}/{token}/messages/@original");
        let sonuc = match Dugme::oku(d) {
            None => {
                let s = &d["data"]["options"];
                let bul = |ad: &str| {
                    s.as_array()
                        .and_then(|a| a.iter().find(|o| o["name"] == ad))
                        .map(|o| &o["value"])
                };
                let bahis = bul("bahis").and_then(Value::as_i64).unwrap_or(0);
                let rakip = bul("kişi").and_then(Value::as_str).unwrap_or("");
                let r = &d["data"]["resolved"]["users"][rakip];
                self.duello_baslat(d, &yol, &asil, basan, r, bahis)
            }
            Some(b) => {
                let mesaj = d["message"]["id"].as_str().unwrap_or("");
                let oda = d["channel_id"].as_str().and_then(|k| self.duello_odasi(k));
                match b.eylem {
                    Eylem::Kabul => self.duello_kabul(&yol, &asil, mesaj, kim, b, oda),
                    Eylem::Vazgec => self.duello_vazgec(&yol, mesaj, kim, b, oda),
                    Eylem::Kapat => match oda {
                        Some(o) if kim == o.a || kim == o.b => {
                            let v = lfg::gizli("Oda kapanıyor, efendim.");
                            let _ = self.rest.iste("POST", &yol, Some(&v));
                            self.duello_oda_sil(&o);
                            Ok(())
                        }
                        _ => Err("Bu odayı yalnız düello edenler kapatabilir, efendim.".into()),
                    },
                    Eylem::Rovans if kim != b.isteyen && kim != b.rakip => {
                        Err("Rövanşı yalnız düello edenler isteyebilir, efendim.".into())
                    }
                    Eylem::Rovans => {
                        let r = if kim == b.isteyen { b.rakip } else { b.isteyen };
                        match self.rest.iste("GET", &format!("/users/{r}"), None) {
                            Ok(r) => self.duello_rovans(d, &yol, &asil, mesaj, &r, b.bahis, oda),
                            Err(_) => Err("Rakip bulunamadı, efendim.".into()),
                        }
                    }
                }
            }
        };
        if let Err(neden) = sonuc {
            if let Err(e) = self.rest.iste("POST", &yol, Some(&lfg::gizli(&neden))) {
                eprintln!("[bot] Düello yanıtı gönderilemedi: {e}");
            }
        }
    }

    /// İki tarafın da oynayabildiğini denetler; engel varsa nedeni.
    fn duello_engeli(&self, kisiler: [&str; 2], sen: &str, bahis: i64) -> Option<String> {
        let db = self.s.db();
        let t = crate::db::simdi();
        for k in kisiler {
            let (kimin, kim) = if k == sen {
                ("Kasanızda".to_string(), "Siz".to_string())
            } else {
                (format!("<@{k}> kasasında"), format!("<@{k}>"))
            };
            match db.yasak(k, t) {
                Ok(Some(_)) => {
                    return Some(format!(
                        "{kim}: Altın Salonu'ndan uzaklaştırılmış; düello yapılamaz, efendim."
                    ))
                }
                Err(_) => return Some("Kasalar şu an okunamadı, efendim.".into()),
                Ok(None) => {}
            }
            match db.altin(k) {
                Ok(a) if a >= bahis => {}
                Ok(_) => return Some(format!("{kimin} {} altın yok, efendim.", binlik(bahis))),
                Err(_) => {
                    return Some(format!(
                        "{kim}: kasa henüz açılmamış, efendim. GMID Tool'da bir kez Discord ile giriş yapmak yeterli."
                    ))
                }
            }
        }
        None
    }

    /// Davet edilemiyorsa nedeni.
    fn duello_davet_engeli(&self, a: &str, rakip: &Value, bahis: i64) -> Option<String> {
        let Some(b) = rakip["id"].as_str() else {
            return Some("Rakip bulunamadı, efendim.".into());
        };
        if a == b {
            return Some("Kendinizle düello edemezsiniz, efendim. Bir rakip seçin.".into());
        }
        if rakip["bot"] == true {
            return Some("Botların kasası yok, efendim. Bir üye seçin.".into());
        }
        self.duello_engeli([a, b], a, bahis)
    }

    /// `/düello`: iki kişilik oda açılır, davet oraya düşer; komutun yazıldığı yerde tek satır kalır.
    fn duello_baslat(
        &self,
        d: &Value,
        yol: &str,
        asil: &str,
        ben: &Value,
        rakip: &Value,
        bahis: i64,
    ) -> Result<(), String> {
        let a = ben["id"].as_str().unwrap_or("");
        if let Some(n) = self.duello_davet_engeli(a, rakip, bahis) {
            return Err(n);
        }
        let b = rakip["id"].as_str().unwrap_or("");
        let sunucu = d["guild_id"].as_str().unwrap_or("");
        // Aynı ikilinin açık odası varsa davet oraya gider; başka rakiple açık oda önce bitmeli.
        if let Some(o) = self.duello_acik_oda(sunucu, a, b) {
            let ayni = [&o.a, &o.b].iter().all(|k| *k == a || *k == b);
            if !ayni {
                return Err(format!(
                    "Açık bir düellonuz var, efendim: <#{}>. Önce onu bitirin ya da \"Odayı kapat\" deyin.",
                    o.kanal
                ));
            }
            match self.duello_karti_gonder(&o.kanal, ben, rakip, bahis) {
                Ok(()) => {
                    self.duello_oda_uzat(&o.kanal, GECERLI_SN + 30);
                    let v = lfg::gizli(&format!("Davet düello odanızda, efendim: <#{}>", o.kanal));
                    let _ = self.rest.iste("POST", yol, Some(&v));
                    return Ok(());
                }
                // Oda elle silinmiş: kaydı da gitsin, yenisi açılsın.
                Err(_) => self.duello_oda_unut(&o.kanal),
            }
        }
        if let Err(e) = self.rest.iste("POST", yol, Some(&json!({ "type": 5 }))) {
            eprintln!("[bot] Düello yanıtı gönderilemedi: {e}");
            return Ok(());
        }
        // Konu dizisinde (thread) üst kanal kategori değildir.
        let ust = (d["channel"]["type"] == 0)
            .then(|| d["channel"]["parent_id"].as_str())
            .flatten();
        let ad_kisa = |u: &Value| -> String { ad(u).replace(' ', "-").chars().take(24).collect() };
        let oda = self
            .ozel_kanal_ac(
                sunucu,
                &format!("⚔️{}-{}", ad_kisa(ben), ad_kisa(rakip)),
                "Zar düellosu odası: yalnız iki oyuncu görür, düello bitince kendiliğinden silinir.",
                ust,
                &[a, b],
                &[],
            )
            .and_then(|k| {
                self.duello_karti_gonder(&k, ben, rakip, bahis).inspect_err(|_| {
                    let _ = self.rest.iste("DELETE", &format!("/channels/{k}"), None);
                })?;
                Ok(k)
            });
        let satir = |m: &str| json!({ "content": m, "allowed_mentions": { "parse": [] } });
        match oda {
            Ok(kanal) => {
                let m = format!(
                    "⚔️ <@{a}> → <@{b}> · **{}** altınlık zar düellosu <#{kanal}> odasında.",
                    binlik(bahis)
                );
                let ana = self
                    .rest
                    .iste("PATCH", asil, Some(&satir(&m)))
                    .ok()
                    .and_then(|v| v["id"].as_str().map(String::from));
                self.duello_oda_yaz(&Oda {
                    kanal,
                    sunucu: sunucu.into(),
                    a: a.into(),
                    b: b.into(),
                    ana_kanal: d["channel_id"].as_str().unwrap_or("").into(),
                    ana_mesaj: ana.unwrap_or_default(),
                    ga: 0,
                    gb: 0,
                    net_a: 0,
                });
            }
            Err(e) => {
                eprintln!("[bot] Düello odası açılamadı: {e}");
                let m = "Düello odası açamadım (botun Kanalları Yönet ve Rolleri Yönet izni olmalı); düelloyu buradan yapalım.";
                let _ = self.rest.iste("PATCH", asil, Some(&satir(m)));
                let yeni = asil.trim_end_matches("/messages/@original");
                if let Err(e) = self.duello_karti_yolla(yeni, ben, rakip, bahis) {
                    eprintln!("[bot] Düello daveti gönderilemedi: {e}");
                }
            }
        }
        Ok(())
    }

    fn duello_karti_gonder(
        &self,
        kanal: &str,
        ben: &Value,
        rakip: &Value,
        bahis: i64,
    ) -> Result<(), String> {
        self.duello_karti_yolla(&format!("/channels/{kanal}/messages"), ben, rakip, bahis)
    }

    /// Davet kartını yeni mesaj olarak gönderir.
    fn duello_karti_yolla(
        &self,
        yol: &str,
        ben: &Value,
        rakip: &Value,
        bahis: i64,
    ) -> Result<(), String> {
        let (a, b) = (
            ben["id"].as_str().unwrap_or(""),
            rakip["id"].as_str().unwrap_or(""),
        );
        let (yazi, dugme) = davet(a, b, bahis);
        let png = ciz([&Oyuncu::yeni(ben), &Oyuncu::yeni(rakip)], bahis, None);
        let g = govde(&yazi, Some(b), dugme, true);
        self.rest.iste_dosya("POST", yol, &g, DOSYA, &png)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn duello_rovans(
        &self,
        d: &Value,
        yol: &str,
        asil: &str,
        mesaj: &str,
        rakip: &Value,
        bahis: i64,
        oda: Option<Oda>,
    ) -> Result<(), String> {
        let ben = &d["member"]["user"];
        let a = ben["id"].as_str().unwrap_or("");
        if let Some(n) = self.duello_davet_engeli(a, rakip, bahis) {
            return Err(n);
        }
        if !ilk_kez(&format!("{mesaj}:rovans")) {
            return Err("Rövanş zaten istendi, efendim; aşağıdaki karta bakın.".into());
        }
        let Some(o) = oda else {
            return self.duello_baslat(d, yol, asil, ben, rakip, bahis);
        };
        self.duello_oda_uzat(&o.kanal, GECERLI_SN + 30);
        let b = rakip["id"].as_str().unwrap_or("");
        let (yazi, dugme) = davet(a, b, bahis);
        // Önce yazı (etiket haber versin, yanıt gecikmesin), sonra resimli kart.
        let ilk = json!({ "type": 4, "data": govde(&yazi, Some(b), dugme.clone(), false) });
        if let Err(e) = self.rest.iste("POST", yol, Some(&ilk)) {
            eprintln!("[bot] Düello daveti gönderilemedi: {e}");
            return Ok(());
        }
        let png = ciz([&Oyuncu::yeni(ben), &Oyuncu::yeni(rakip)], bahis, None);
        let tam = govde(&yazi, Some(b), dugme, true);
        if let Err(e) = self.rest.iste_dosya("PATCH", asil, &tam, DOSYA, &png) {
            eprintln!("[bot] Düello kartı eklenemedi: {e}");
        }
        Ok(())
    }

    fn duello_kabul(
        &self,
        yol: &str,
        asil: &str,
        mesaj: &str,
        kim: &str,
        b: Dugme,
        oda: Option<Oda>,
    ) -> Result<(), String> {
        if kim != b.rakip {
            return Err(
                "Bu düello size değil, efendim. Kendi düellonuz için `/düello` yazın.".into(),
            );
        }
        if crate::db::simdi() / 1000 > b.zaman + GECERLI_SN {
            let v = govde(
                "⌛ Davetin süresi doldu, kimse altın kaybetmedi.",
                None,
                json!([]),
                false,
            );
            let _ = self
                .rest
                .iste("POST", yol, Some(&json!({ "type": 7, "data": v })));
            return Ok(());
        }
        if let Some(n) = self.duello_engeli([b.isteyen, b.rakip], kim, b.bahis) {
            return Err(n);
        }
        if !ilk_kez(mesaj) {
            return Err("Bu düello çoktan bitti, efendim.".into());
        }
        let (zarlar, esit) = at();
        let s = zarlar.map(|z| z.iter().sum::<u32>());
        let (kazanan, kaybeden, z) = if s[0] > s[1] {
            (b.isteyen, b.rakip, zarlar)
        } else {
            (b.rakip, b.isteyen, [zarlar[1], zarlar[0]])
        };
        let (cok, az) = match self.s.db().duello(kazanan, kaybeden, b.bahis, z) {
            Ok(v) => v,
            Err(Hata::Yetersiz) => {
                return Err("Kasalardan birinde yeterli altın kalmamış, efendim.".into())
            }
            Err(_) => return Err("Düello şu an yapılamadı, efendim; altınlar yerinde.".into()),
        };
        let mut yazi = format!(
            "🏆 <@{kazanan}> **{}** altın kazandı! Kasası: {}\n<@{kaybeden}> kasası: {}",
            binlik(b.bahis),
            binlik(cok),
            binlik(az)
        );
        if esit > 0 {
            yazi += &format!("\n🎲 {esit} kez berabere kaldınız, zarlar yeniden atıldı.");
        }
        if let Ok((g, m)) = self.s.db().duello_skoru(b.isteyen, b.rakip) {
            if g + m > 1 {
                yazi += &format!(
                    "\n📊 Aranızdaki skor: <@{}> **{g} – {m}** <@{}>",
                    b.isteyen, b.rakip
                );
            }
        }
        let bitti = Bitti::Sonuc {
            kazanan,
            bahis: b.bahis,
        };
        let bitis = oda.as_ref().map(|o| self.duello_oda_bitti(o, bitti));
        if let Some((silinme, _)) = &bitis {
            yazi += &format!("\n⏳ Oda <t:{silinme}:R> silinir; rövanş isterseniz açık kalır.");
        }
        let dugme = dugmeler(b.isteyen, b.rakip, b.bahis, b.zaman, true, oda.is_some());
        let ilk = json!({ "type": 7, "data": govde(&yazi, None, dugme.clone(), false) });
        if let Err(e) = self.rest.iste("POST", yol, Some(&ilk)) {
            eprintln!("[bot] Düello sonucu gönderilemedi: {e}");
        }
        if let Some((_, satir)) = bitis {
            self.duello_satiri(satir);
        }
        let kisi = |k: &str| {
            self.rest
                .iste("GET", &format!("/users/{k}"), None)
                .unwrap_or(json!({}))
        };
        let o = [Oyuncu::yeni(&kisi(b.isteyen)), Oyuncu::yeni(&kisi(b.rakip))];
        let png = ciz([&o[0], &o[1]], b.bahis, Some(zarlar));
        let tam = govde(&yazi, None, dugme, true);
        if let Err(e) = self.rest.iste_dosya("PATCH", asil, &tam, DOSYA, &png) {
            eprintln!("[bot] Düello kartı eklenemedi: {e}");
        }
        Ok(())
    }

    fn duello_vazgec(
        &self,
        yol: &str,
        mesaj: &str,
        kim: &str,
        b: Dugme,
        oda: Option<Oda>,
    ) -> Result<(), String> {
        if kim != b.rakip && kim != b.isteyen {
            return Err("Bu düello size değil, efendim.".into());
        }
        if !ilk_kez(mesaj) {
            return Err("Bu düello çoktan bitti, efendim.".into());
        }
        let mut yazi = if kim == b.isteyen {
            format!("<@{kim}> meydan okumasını geri çekti.")
        } else {
            format!("🛡️ <@{kim}> düelloyu geri çevirdi. Kimse altın kaybetmedi.")
        };
        let bitis = oda
            .as_ref()
            .map(|o| self.duello_oda_bitti(o, Bitti::Vazgecti { kim }));
        if let Some((silinme, _)) = &bitis {
            yazi += &format!("\n⏳ Oda <t:{silinme}:R> silinir.");
        }
        let v = json!({ "type": 7, "data": govde(&yazi, None, json!([]), false) });
        if let Err(e) = self.rest.iste("POST", yol, Some(&v)) {
            eprintln!("[bot] Düello yanıtı gönderilemedi: {e}");
        }
        if let Some((_, satir)) = bitis {
            self.duello_satiri(satir);
        }
        Ok(())
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dugme_kimligi() {
        let v = dugmeler(
            "111111111111111111",
            "222222222222222222",
            100_000,
            1_797_000_000,
            false,
            false,
        );
        let k = v[0]["components"][0]["custom_id"].as_str().unwrap();
        assert!(k.len() <= 100);
        let d = json!({ "data": { "custom_id": k } });
        let b = Dugme::oku(&d).unwrap();
        assert_eq!((b.eylem, b.bahis), (Eylem::Kabul, 100_000));
        assert_eq!(
            (b.isteyen, b.rakip),
            ("111111111111111111", "222222222222222222")
        );
        assert!(Dugme::oku(&json!({ "data": { "custom_id": "duello:x:1:2:3:4" } })).is_none());
    }

    #[test]
    fn mesaj_bir_kez_oynanir() {
        assert!(ilk_kez("deneme-1"));
        assert!(!ilk_kez("deneme-1"));
    }

    #[test]
    fn zarlar_esit_bitmez() {
        for _ in 0..500 {
            let (z, _) = at();
            assert!(z.iter().flatten().all(|n| (1..=6).contains(n)));
            assert_ne!(z[0][0] + z[0][1], z[1][0] + z[1][1]);
        }
    }

    #[test]
    fn kart_cizilir() {
        let o = |ad: &str| Oyuncu {
            ad: ad.into(),
            resim: None,
        };
        for (n, z) in [None, Some([[3, 5], [6, 1]]), Some([[2, 1], [4, 6]])]
            .into_iter()
            .enumerate()
        {
            let png = ciz([&o("Emirhan"), &o("Çok Uzun Adlı Bir Arkadaş")], 2_500, z);
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(k) = std::env::var_os("GMID_DUELLO_ORNEK") {
                let _ =
                    std::fs::write(std::path::Path::new(&k).join(format!("duello{n}.png")), png);
            }
        }
    }
}
