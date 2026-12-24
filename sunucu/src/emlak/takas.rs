// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikâne Emlak'ta takas: sırası gelen, başka bir oyuncuya mülk ve para karşılığı mülk önerir. Teklif yanıtlanana
//! kadar sıranın süresi durur; insan 25 saniyede, bilgisayar birkaç saniyede yanıtlar. Köşklü semt takas edilemez.
//! Bilgisayar oyuncular da bir semti tamamlayacak mülk için ara sıra teklif verir.

use super::*;

/// İnsanın yanıtlama süresi.
pub const YANIT_MS: i64 = 25_000;
const BOT_YANIT_MS: i64 = 2_600;
/// Bir sırada en çok bu kadar teklif.
pub const TEKLIF_HAKKI: u8 = 3;
/// Bilgisayar en sık bu kadar turda bir teklif verir.
const BOT_ARASI: u32 = 4;
/// Takas hazırlarken sıraya bir kez eklenen süre.
const DUSUNME_MS: i64 = 45_000;
/// Yanıttan sonra sırası olana en az bu kadar süre kalır.
const EN_AZ_MS: i64 = 12_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Teklif {
    pub kimden: usize,
    pub kime: usize,
    /// Teklif edenin verdiği mülkler.
    pub ver: Vec<usize>,
    /// Karşılığında istedikleri.
    pub al: Vec<usize>,
    /// Üste para: artıysa teklif eden öder, eksiyse karşı taraf.
    pub para: i64,
    /// Teklif anında sıranın kalan süresi.
    pub sira_kalan: i64,
}

impl Masa {
    /// Takas edilebilir mi: birinin mülkü ve semtinde hiç köşk yok.
    pub(super) fn takas_olur(&self, k: usize) -> bool {
        let x = &TAHTA[k];
        self.sahiplik[k].is_some()
            && (0..28)
                .all(|j| TAHTA[j].tur != x.tur || TAHTA[j].grup != x.grup || self.seviye[j] == 0)
    }

    fn teklif_denetle(&self, t: &Teklif) -> Result<(), &'static str> {
        if t.kimden == t.kime || t.kime >= KOLTUK || !self.aktif(t.kime) || !self.aktif(t.kimden) {
            return Err("Bu oyuncuyla takas yapılamaz");
        }
        if t.ver.is_empty() && t.al.is_empty() {
            return Err("Takas için en az bir mülk seç");
        }
        for (l, kim) in [(&t.ver, t.kimden), (&t.al, t.kime)] {
            for (n, &k) in l.iter().enumerate() {
                if l[..n].contains(&k) || self.sahiplik.get(k).copied().flatten() != Some(kim) {
                    return Err("Mülklerden biri artık o oyuncuda değil");
                }
                if !self.takas_olur(k) {
                    return Err("Köşk dikili semtin mülkü takas edilemez");
                }
            }
        }
        if t.para > self.oyuncular[t.kimden].para {
            return Err("Paran bu teklife yetmiyor");
        }
        if -t.para > self.oyuncular[t.kime].para {
            return Err("Karşı tarafın parası bu teklife yetmiyor");
        }
        Ok(())
    }

    /// Mülklerin kişiye değeri: tamamlanan semt neredeyse iki kat eder (kira katlanır, köşk dikilir).
    fn deger(&self, sahiplik: &[Option<usize>], kim: usize) -> i64 {
        (0..28)
            .filter(|&k| sahiplik[k] == Some(kim))
            .map(|k| {
                let x = &TAHTA[k];
                let tam = (0..28)
                    .filter(|&j| TAHTA[j].tur == x.tur && TAHTA[j].grup == x.grup)
                    .all(|j| sahiplik[j] == Some(kim));
                let kat = match (tam, x.tur) {
                    (true, Tur::Mulk) => 190,
                    (true, _) => 150,
                    _ => 100,
                };
                x.fiyat * kat / 100
            })
            .sum()
    }

    /// Takasın iki tarafa kazancı (teklif eden, karşı taraf).
    fn kazanclar(&self, t: &Teklif) -> (i64, i64) {
        let mut sonra = self.sahiplik.clone();
        for &k in &t.ver {
            sonra[k] = Some(t.kime);
        }
        for &k in &t.al {
            sonra[k] = Some(t.kimden);
        }
        let fark = |kim| self.deger(&sonra, kim) - self.deger(&self.sahiplik, kim);
        (fark(t.kimden) - t.para, fark(t.kime) + t.para)
    }

    /// Bilgisayar bu teklifi kabul eder mi: kendi kazancına bakar, rakibi çok güçlendiren takasa pahalı der.
    fn bot_kabul(&self, t: &Teklif) -> bool {
        let (onun, benim) = self.kazanclar(t);
        let kalan = self.oyuncular[t.kime].para + t.para;
        benim - onun.max(0) * 35 / 100 >= 15 && (t.para >= 0 || kalan >= 100)
    }

    /// Teklifi masaya koyar; sıranın süresi durur.
    pub(super) fn teklif_ver(&mut self, mut t: Teklif, x: i64) -> Result<(), &'static str> {
        if self.teklif.is_some() {
            return Err("Önce açık teklif yanıtlansın");
        }
        if self.teklif_sayisi >= TEKLIF_HAKKI {
            return Err("Bu sırada teklif hakkın bitti");
        }
        self.teklif_denetle(&t)?;
        t.sira_kalan = (self.bitis - x).max(0);
        self.bitis = x + if self.bot_mu(t.kime) {
            BOT_YANIT_MS
        } else {
            YANIT_MS
        };
        self.teklif_sayisi += 1;
        let (a, b) = (self.ad(t.kimden), self.ad(t.kime));
        self.olay(format!("🤝 {a}, {} takas teklif etti", yonelme(&b)));
        self.teklif = Some(t);
        Ok(())
    }

    /// Açık teklifi kapatır; sıra kaldığı yerden sürer.
    pub(super) fn teklif_kapat(&mut self, kabul: bool, yazi: &str, x: i64) {
        let Some(t) = self.teklif.take() else { return };
        let (a, b) = (self.ad(t.kimden), self.ad(t.kime));
        if kabul && self.teklif_denetle(&t).is_ok() {
            for &k in &t.ver {
                self.sahiplik[k] = Some(t.kime);
            }
            for &k in &t.al {
                self.sahiplik[k] = Some(t.kimden);
            }
            self.oyuncular[t.kimden].para -= t.para;
            self.oyuncular[t.kime].para += t.para;
            let adlar = |l: &[usize]| {
                l.iter()
                    .map(|&k| TAHTA[k].ad)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut parca = Vec::new();
            if !t.al.is_empty() {
                parca.push(format!(
                    "{} artık {bulunma_a}",
                    adlar(&t.al),
                    bulunma_a = bulunma(&a)
                ));
            }
            if !t.ver.is_empty() {
                parca.push(format!(
                    "{} {bulunma_b}",
                    adlar(&t.ver),
                    bulunma_b = bulunma(&b)
                ));
            }
            self.olay(format!("🤝 Takas tamam: {}", parca.join(", ")));
            self.takas_no += 1;
        } else {
            self.olay(format!("{b} {yazi}"));
        }
        let bot = self.bot_mu(self.sira);
        self.bitis = x + if bot {
            BOT_MS
        } else {
            t.sira_kalan.max(EN_AZ_MS)
        };
    }

    /// Yanıt süresi doldu: bilgisayar karar verir, insan yanıtlamamış sayılır.
    pub(super) fn teklif_suresi(&mut self, x: i64) {
        let Some(t) = self.teklif.clone() else { return };
        if self.bot_mu(t.kime) {
            let kabul = self.bot_kabul(&t);
            self.teklif_kapat(kabul, "takası az buldu", x);
        } else {
            self.teklif_kapat(false, "teklifi yanıtlamadı", x);
        }
    }

    /// Bilgisayarın teklifi: bir semti tamamlayacak mülk başkasındaysa önce karşılıklı takas, olmazsa para önerir.
    pub(super) fn bot_teklifi(&self, i: usize) -> Option<Teklif> {
        if self.teklif_sayisi > 0 || self.tur_no < self.bot_teklif_turu[i] + BOT_ARASI {
            return None;
        }
        let es = |k: usize| {
            (0..28).find(|&j| j != k && TAHTA[j].tur == Tur::Mulk && TAHTA[j].grup == TAHTA[k].grup)
        };
        let mulk = |kim: usize| {
            (0..28).filter(move |&k| {
                TAHTA[k].tur == Tur::Mulk && self.sahiplik[k] == Some(kim) && self.takas_olur(k)
            })
        };
        let kasa = self.oyuncular[i].para - 200;
        let mut en_iyi: Option<(i64, Teklif)> = None;
        for benim in mulk(i) {
            let Some(k) = es(benim) else { continue };
            let Some(j) = self.sahiplik[k].filter(|&j| j != i && self.aktif(j)) else {
                continue;
            };
            // Karşılıklı: onun semtini tamamlayacak mülküm varsa onu da koy.
            let karsilik =
                mulk(i).find(|&m| m != benim && es(m).is_some_and(|e| self.sahiplik[e] == Some(j)));
            for ver in [karsilik.map(|m| vec![m]), Some(vec![])]
                .into_iter()
                .flatten()
            {
                let mut t = Teklif {
                    kimden: i,
                    kime: j,
                    ver,
                    al: vec![k],
                    para: 0,
                    sira_kalan: 0,
                };
                // Karşı tarafın da kabul edeceği en düşük para.
                while !self.bot_kabul(&t) && t.para <= kasa {
                    t.para += 10;
                }
                let kazanc = self.kazanclar(&t).0;
                if t.para <= kasa.max(0) && kazanc >= 30 && self.teklif_denetle(&t).is_ok() {
                    if en_iyi.as_ref().is_none_or(|(g, _)| kazanc > *g) {
                        en_iyi = Some((kazanc, t));
                    }
                    break;
                }
            }
        }
        en_iyi.map(|(_, t)| t)
    }

    /// Oyuncunun takas hamleleri: takas_dusun, teklif, geri_cek (sırası olan), kabul, reddet (teklifi alan).
    pub(super) fn takas_hamlesi(
        &mut self,
        i: usize,
        eylem: &str,
        e: &Value,
        x: i64,
    ) -> Result<(), &'static str> {
        match eylem {
            "kabul" | "reddet" | "geri_cek" => {
                let t = self.teklif.as_ref().ok_or("Bu teklif artık yok")?;
                let kim = if eylem == "geri_cek" {
                    t.kimden
                } else {
                    t.kime
                };
                if kim != i {
                    return Err("Bu teklif sana değil");
                }
                if eylem == "kabul" {
                    self.teklif_denetle(t)?;
                }
                let yazi = if eylem == "reddet" {
                    "takası istemedi"
                } else {
                    "ile takas geri çekildi"
                };
                self.teklif_kapat(eylem == "kabul", yazi, x);
                Ok(())
            }
            _ if self.sira != i => Err("Takası kendi sıranda teklif edebilirsin"),
            "takas_dusun" => {
                if !self.dusundu && self.teklif.is_none() {
                    self.dusundu = true;
                    self.bitis += DUSUNME_MS;
                }
                Ok(())
            }
            _ => {
                let liste = |ad: &str| -> Vec<usize> {
                    e[ad]
                        .as_array()
                        .map(|l| {
                            l.iter()
                                .filter_map(|k| k.as_u64())
                                .map(|k| k as usize)
                                .take(28)
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let t = Teklif {
                    kimden: i,
                    kime: e["kime"].as_u64().map_or(KOLTUK, |k| k as usize),
                    ver: liste("ver"),
                    al: liste("al"),
                    para: e["para"].as_i64().unwrap_or(0).clamp(-1_000_000, 1_000_000),
                    sira_kalan: 0,
                };
                self.teklif_ver(t, x)
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn masa() -> Masa {
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        for id in ["a", "b"] {
            let k = Kullanici {
                id: id.into(),
                ad: id.to_uppercase(),
                avatar: None,
            };
            m.otur(&k, None, 0, 0).unwrap();
        }
        m.koltuklar[2] = Some(Koltuk::bot("Bay Celal"));
        m.baslat(0, &|_| 0).unwrap();
        m.sira = 0;
        m.bitis = 20_000;
        // 1. semt: a ve b'de birer; 8. semt: a ve bilgisayarda birer.
        let g = |g: u8| {
            (0..28)
                .filter(|&k| TAHTA[k].tur == Tur::Mulk && TAHTA[k].grup == g)
                .collect::<Vec<_>>()
        };
        m.sahiplik[g(1)[0]] = Some(0);
        m.sahiplik[g(1)[1]] = Some(1);
        m.sahiplik[g(8)[0]] = Some(0);
        m.sahiplik[g(8)[1]] = Some(2);
        m
    }
    fn semt(g: u8, n: usize) -> usize {
        (0..28)
            .filter(|&k| TAHTA[k].tur == Tur::Mulk && TAHTA[k].grup == g)
            .nth(n)
            .unwrap()
    }

    #[test]
    fn insanla_takas() {
        let mut m = masa();
        let (x, y) = (semt(1, 1), semt(8, 0));
        let toplam: i64 = m.oyuncular.iter().map(|o| o.para).sum();
        let e = json!({"eylem": "teklif", "kime": 1, "ver": [y], "al": [x], "para": -100});
        assert!(m.hamle("b", &e, 0, 5_000).is_err());
        m.hamle("a", &e, 0, 5_000).unwrap();
        assert_eq!(m.bitis, 5_000 + YANIT_MS);
        assert_eq!(m.gorunum(Some("b"), 5_000)["teklif"]["kimden"], 0);
        // Yanıt beklerken sıra ilerlemez; teklifi alan dışında kimse kabul edemez.
        assert!(m.hamle("a", &json!({"eylem": "zar"}), 0, 6_000).is_err());
        assert!(m.hamle("a", &json!({"eylem": "kabul"}), 0, 6_000).is_err());
        m.hamle("b", &json!({"eylem": "kabul"}), 0, 9_000).unwrap();
        assert_eq!((m.sahiplik[x], m.sahiplik[y]), (Some(0), Some(1)));
        assert_eq!(m.oyuncular[0].para, BASLANGIC + 100);
        assert_eq!(m.oyuncular[1].para, BASLANGIC - 100);
        assert_eq!(toplam, m.oyuncular.iter().map(|o| o.para).sum::<i64>());
        // Sıranın kalan 15 saniyesi geri geldi.
        assert_eq!((m.sira, m.bitis), (0, 9_000 + 15_000));
        assert!(m.hamle("b", &json!({"eylem": "kabul"}), 0, 9_500).is_err());
    }

    #[test]
    fn gecersiz_teklifler() {
        let mut m = masa();
        let (x, y) = (semt(1, 1), semt(1, 0));
        let dene = |m: &mut Masa, v: Value| m.hamle("a", &v, 0, 0).unwrap_err();
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [], "al": [], "para": 50}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 0, "ver": [y], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 5, "ver": [y], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 99, "ver": [y], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [x], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [y, y], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [200], "al": [], "para": 0}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [], "al": [x], "para": 99_999}),
        );
        dene(
            &mut m,
            json!({"eylem": "teklif", "kime": 1, "ver": [y], "al": [], "para": -99_999}),
        );
        m.sahiplik[x] = Some(0);
        m.seviye[x] = 1;
        assert_eq!(
            dene(
                &mut m,
                json!({"eylem": "teklif", "kime": 1, "ver": [y], "al": [], "para": 0})
            ),
            "Köşk dikili semtin mülkü takas edilemez"
        );
        assert!(m.teklif.is_none());
    }

    #[test]
    fn yanitsiz_ve_hak_siniri() {
        let mut m = masa();
        let e = json!({"eylem": "teklif", "kime": 1, "ver": [], "al": [semt(1, 1)], "para": 10});
        let mut t = 0;
        for _ in 0..TEKLIF_HAKKI {
            m.hamle("a", &e, 0, t).unwrap();
            t += YANIT_MS;
            m.zaman(t, &|_| 0);
            assert!(m.teklif.is_none());
            assert_eq!(m.sira, 0);
        }
        assert!(m.hamle("a", &e, 0, t).is_err());
        assert_eq!(m.sahiplik[semt(1, 1)], Some(1));
    }

    #[test]
    fn bilgisayar_degerlendirir() {
        let al = semt(8, 1);
        let f = TAHTA[al].fiyat;
        for (para, olur) in [(f, false), (f * 2, true)] {
            let mut m = masa();
            let e = json!({"eylem": "teklif", "kime": 2, "ver": [], "al": [al], "para": para});
            m.hamle("a", &e, 0, 0).unwrap();
            m.zaman(BOT_YANIT_MS, &|_| 0);
            assert_eq!(m.sahiplik[al] == Some(0), olur, "{para}");
        }
    }

    #[test]
    fn bilgisayar_teklif_verir_ve_kalkan_teklifi_kapatir() {
        let mut m = masa();
        m.sira = 2;
        m.faz = Faz::Son;
        m.tur_no = 6;
        m.bitis = 0;
        m.zaman(0, &|_| 0);
        let t = m.teklif.clone().unwrap();
        assert_eq!((t.kimden, t.kime, t.al.clone()), (2, 0, vec![semt(8, 0)]));
        assert!(t.para > TAHTA[semt(8, 0)].fiyat);
        // Kısa sürede yeniden sormaz.
        m.hamle("a", &json!({"eylem": "reddet"}), 0, 100).unwrap();
        assert!(m.bot_teklifi(2).is_none());
        m.teklif = Some(t);
        m.kalk("a", 200);
        assert!(m.teklif.is_none());
    }
}
