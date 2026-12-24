// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Discord'dan müzik: `/p` ile şarkı bulunup çalınır; düğmeli "şimdi çalıyor" paneli (duraklat, geç, durdur,
//! tekrar, karıştır, sıra) her şarkı değişince kendini yeniler. Düğme simgeleri GMID'in neon simgeleridir;
//! bot ilk açılışta bunları uygulama emojisi olarak bir kez yükler.

use super::lfg::gizli;
use super::muzik::{self, Hata, Parca};
use super::{base64, ytdlp, Bot, BOT};
use serde_json::{json, Value};
use std::time::Duration;

const SIMGE_DOSYALARI: [(&str, &[u8]); 7] = [
    ("gmid_logo", include_bytes!("../../varlik/bot-avatar.png")),
    ("gmid_play", include_bytes!("../../varlik/muzik/play.png")),
    ("gmid_pause", include_bytes!("../../varlik/muzik/pause.png")),
    ("gmid_stop", include_bytes!("../../varlik/muzik/stop.png")),
    ("gmid_skip", include_bytes!("../../varlik/muzik/skip.png")),
    ("gmid_loop", include_bytes!("../../varlik/muzik/loop.png")),
    (
        "gmid_shuffle",
        include_bytes!("../../varlik/muzik/shuffle.png"),
    ),
];

impl Bot {
    /// Düğme simgelerini uygulama emojisi olarak yükler (varsa yalnız kimliklerini okur).
    pub(super) fn muzik_simgeleri(&self) {
        let uyg = self.durum().uygulama.clone();
        let mut var: std::collections::HashMap<String, String> = self
            .rest
            .iste("GET", &format!("/applications/{uyg}/emojis"), None)
            .ok()
            .and_then(|v| v["items"].as_array().cloned())
            .into_iter()
            .flatten()
            .filter_map(|e| {
                Some((
                    e["name"].as_str()?.to_string(),
                    e["id"].as_str()?.to_string(),
                ))
            })
            .collect();
        for (ad, png) in SIMGE_DOSYALARI {
            // Simge değiştiyse (yeni çizim) eskisi silinip yenisi yüklenir.
            use sha2::Digest;
            let ozet: String = sha2::Sha256::digest(png)
                .iter()
                .take(6)
                .map(|b| format!("{b:02x}"))
                .collect();
            let anahtar = format!("simge:{ad}:{ozet}");
            if let Some(id) = var.get(ad).cloned() {
                if self.goruldu(&anahtar) {
                    continue;
                }
                let _ = self
                    .rest
                    .iste("DELETE", &format!("/applications/{uyg}/emojis/{id}"), None);
                var.remove(ad);
            }
            let govde =
                json!({ "name": ad, "image": format!("data:image/png;base64,{}", base64(png)) });
            match self
                .rest
                .iste("POST", &format!("/applications/{uyg}/emojis"), Some(&govde))
            {
                Ok(v) => {
                    if let Some(id) = v["id"].as_str() {
                        var.insert(ad.to_string(), id.to_string());
                        self.gor(&anahtar);
                    }
                }
                Err(e) => eprintln!("[bot] Müzik simgesi yüklenemedi ({ad}): {e}"),
            }
        }
        *self.muzikler[0]
            .emojiler
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = var;
    }

    fn panel_govdesi(&self, i: usize, g: &str) -> (Value, Option<String>) {
        let s = self.rt.block_on(self.muzikler[i].simdi(g));
        let em = self.muzikler[0]
            .emojiler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        (muzik::panel_govdesi(s.as_ref(), &em), s.map(|s| s.kimlik))
    }

    /// Çalar panelini yeniler: yoksa açar, şarkı değiştiyse düzenler, müzik bittiyse "bitti" yapar.
    pub(super) fn muzik_paneli(&self, i: usize, g: &str) {
        let muzik = &self.muzikler[i];
        let _k = muzik.panel_kilidi.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut p) = muzik.panel(g) else {
            return;
        };
        let (govde, kimlik) = self.panel_govdesi(i, g);
        if p.gosterilen.is_some() && p.gosterilen == kimlik {
            return;
        }
        let duzenlendi = p.mesaj.as_ref().is_some_and(|m| {
            self.rest
                .iste(
                    "PATCH",
                    &format!("/channels/{}/messages/{m}", p.kanal),
                    Some(&govde),
                )
                .is_ok()
        });
        if kimlik.is_none() {
            // Müzik bitti: panel "bitti" olarak kalır, kayıt silinir.
            muzik.panel_yaz(g, None);
            return;
        }
        if !duzenlendi {
            match self.rest.iste(
                "POST",
                &format!("/channels/{}/messages", p.kanal),
                Some(&govde),
            ) {
                Ok(v) => p.mesaj = v["id"].as_str().map(str::to_string),
                Err(e) => eprintln!("[bot] Müzik paneli açılamadı: {e}"),
            }
        }
        p.gosterilen = kimlik;
        muzik.panel_yaz(g, Some(p));
    }

    fn cevapla(&self, id: &str, token: &str, govde: &Value) {
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(govde)) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }

    /// `/p şarkı`.
    pub(super) fn muzik_cal(
        &self,
        id: &str,
        token: &str,
        kullanici: &str,
        kanal: &str,
        sorgu: String,
    ) {
        let Some((g, ses)) = self.ses_kanali(kullanici) else {
            self.cevapla(
                id,
                token,
                &gizli("Önce bir ses kanalına girin efendim, şarkıyı oraya getireyim."),
            );
            return;
        };
        self.cevapla(id, token, &json!({ "type": 5 }));
        let (token, kanal, kullanici) =
            (token.to_string(), kanal.to_string(), kullanici.to_string());
        // İndirme birkaç saniye sürer; botun öteki işleri beklemesin.
        std::thread::spawn(move || {
            let Some(bot) = BOT.get().cloned() else {
                return;
            };
            let (metin, calici) = bot.muzik_indir_ekle(&g, &ses, &kullanici, &kanal, &sorgu);
            let uyg = bot.durum().uygulama.clone();
            let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
            let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
            if let Err(e) = bot.rest.iste("PATCH", &yol, Some(&govde)) {
                eprintln!("[bot] Yanıt verilemedi: {e}");
            }
            if let Some(i) = calici {
                bot.muzik_paneli(i, &g);
            }
        });
    }

    fn muzik_indir_ekle(
        &self,
        g: &str,
        ses: &str,
        kullanici: &str,
        kanal: &str,
        sorgu: &str,
    ) -> (String, Option<usize>) {
        let klasor = super::api::gecici_klasor(&self.s);
        let b = match ytdlp::indir(sorgu, &klasor) {
            Ok(b) => b,
            Err(e) => return (format!("🎵 {e}"), None),
        };
        let ad = b.ad.clone();
        let parca = Parca {
            ad: b.ad,
            isteyen: kullanici.to_string(),
            dosya: b.dosya,
            sure: b.sure,
            resim: b.resim,
            baglanti: b.baglanti,
        };
        let metin = match self.rt.block_on(self.sarki_ekle(g, ses, parca)) {
            Ok((i, onunde)) => {
                self.muzikler[i].panel_kanali(g, kanal);
                eprintln!("[bot] Müzik (/p): {ad}");
                let m = if onunde == 0 {
                    format!("🎶 **{ad}** çalınıyor, efendim.")
                } else {
                    format!("🎶 **{ad}** sıraya eklendi, efendim (önünde {onunde} şarkı var).")
                };
                return (m, Some(i));
            }
            Err(Hata::Mesgul(k)) => format!(
                "Şu an <#{k}> odasında çalıyorum ve aynı anda tek odada olabiliyorum, efendim. Orası bitince ya da boşalınca `/p` yazmanız yeter; isterseniz o odaya da geçebilirsiniz."
            ),
            Err(Hata::Baglanti(e)) => format!("🎵 {e}"),
            Err(Hata::Dolu) => format!(
                "Sırada {} şarkı var, daha fazlasını alamıyorum efendim.",
                muzik::SIRA_SINIRI
            ),
        };
        (metin, None)
    }

    /// Şarkıyı uygun müzisyene verir: odada çalan varsa ona, yoksa boştaki ilkine. Dönüş: (müzisyen, önündeki
    /// şarkı sayısı).
    pub(super) async fn sarki_ekle(
        &self,
        g: &str,
        kanal: &str,
        parca: Parca,
    ) -> Result<(usize, usize), Hata> {
        let mut aday = Vec::new();
        for (i, m) in self.muzikler.iter().enumerate() {
            if let Some(kendi) = self.muzisyen_kimligi(i, g) {
                let bos = m.bos_mu(g, |k| self.dinleyici(g, k)).await;
                aday.push((i, m.kanal(g).await, bos, kendi));
            }
        }
        let durumlar: Vec<(Option<&str>, bool)> =
            aday.iter().map(|a| (a.1.as_deref(), a.2)).collect();
        let (i, _, _, kendi) = &aday[muzik::sec(&durumlar, kanal)];
        self.muzikler[*i]
            .ekle(g, kanal, kendi, parca, |k| self.dinleyici(g, k))
            .await
            .map(|n| (*i, n))
    }

    /// Müzisyenin Discord kimliği; yardımcı bu sunucuda yoksa `None`.
    fn muzisyen_kimligi(&self, i: usize, g: &str) -> Option<String> {
        if i == 0 {
            return Some(self.durum().kendi_id.clone());
        }
        self.muzikler[i].yardimci_kimligi(g)
    }

    /// Kişiyle aynı odada çalan müzisyen.
    pub(super) fn odadaki_muzisyen(&self, g: &str, kullanici: &str) -> Option<usize> {
        let (gs, kanal) = self.ses_kanali(kullanici)?;
        if gs != g {
            return None;
        }
        self.rt.block_on(self.kanaldaki_muzisyen(g, &kanal))
    }

    pub(super) async fn kanaldaki_muzisyen(&self, g: &str, kanal: &str) -> Option<usize> {
        for (i, m) in self.muzikler.iter().enumerate() {
            if m.kanal(g).await.as_deref() == Some(kanal) {
                return Some(i);
            }
        }
        None
    }

    /// Sıra: kişinin odasındaki müzisyenin, yoksa çalan hepsinin.
    pub(super) fn sira_yazisi(&self, g: &str, calici: Option<usize>) -> String {
        let hepsi: Vec<usize> = match calici {
            Some(i) => vec![i],
            None => (0..self.muzikler.len()).collect(),
        };
        let v: Vec<String> = hepsi
            .into_iter()
            .filter_map(|i| {
                let m = &self.muzikler[i];
                let k = self.rt.block_on(m.kanal(g))?;
                Some(muzik::liste_yazisi(Some(&k), &self.rt.block_on(m.liste(g))))
            })
            .collect();
        if v.is_empty() {
            return muzik::liste_yazisi(None, &[]);
        }
        v.join("\n\n")
    }

    /// Paneldeki düğmeler: hangi panele basıldıysa o müzisyen.
    pub(super) fn muzik_dugme(
        &self,
        id: &str,
        token: &str,
        g: &str,
        kullanici: &str,
        mesaj: &str,
        eylem: &str,
    ) {
        let panelin = self.muzikler.iter().position(|m| {
            m.panel(g)
                .is_some_and(|p| p.mesaj.as_deref() == Some(mesaj))
        });
        let benim = self.odadaki_muzisyen(g, kullanici);
        if eylem == "sira" {
            self.cevapla(id, token, &gizli(&self.sira_yazisi(g, panelin.or(benim))));
            return;
        }
        let i = match (panelin, benim) {
            (Some(p), Some(b)) if p == b => p,
            (None, Some(b)) => b,
            _ => {
                let caliyor =
                    panelin.is_some_and(|p| self.rt.block_on(self.muzikler[p].kanal(g)).is_some());
                let m = if caliyor {
                    "Müziği yalnız botla aynı odadakiler yönetebilir, efendim."
                } else {
                    "Şu an çalan bir şey yok, efendim. `/p şarkı adı` yazmanız yeterli."
                };
                self.cevapla(id, token, &gizli(m));
                return;
            }
        };
        let muzik = &self.muzikler[i];
        let _k = muzik.panel_kilidi.lock().unwrap_or_else(|e| e.into_inner());
        match eylem {
            "dur" => {
                self.rt.block_on(muzik.duraklat(g));
            }
            "dongu" => {
                self.rt.block_on(muzik.dongu(g));
            }
            "karistir" => {
                self.rt.block_on(muzik.karistir(g));
            }
            "gec" => {
                self.rt.block_on(muzik.gec(g));
                // Sıradaki şarkının başlaması bir an sürer.
                std::thread::sleep(Duration::from_millis(600));
            }
            "bitir" => {
                self.rt.block_on(muzik.durdur(g));
            }
            _ => return,
        }
        let (govde, kimlik) = self.panel_govdesi(i, g);
        // Düğmenin bulunduğu mesaj yerinde güncellenir.
        self.cevapla(id, token, &json!({ "type": 7, "data": govde }));
        let mut p = muzik.panel(g);
        if let Some(p) = p.as_mut() {
            p.gosterilen = kimlik.clone();
        }
        muzik.panel_yaz(g, if kimlik.is_some() { p } else { None });
    }
}
