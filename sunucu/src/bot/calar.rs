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
        *self
            .muzik
            .emojiler
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = var;
    }

    fn panel_govdesi(&self, g: &str) -> (Value, Option<String>) {
        let s = self.rt.block_on(self.muzik.simdi(g));
        let em = self
            .muzik
            .emojiler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        (muzik::panel_govdesi(s.as_ref(), &em), s.map(|s| s.kimlik))
    }

    /// Çalar panelini yeniler: yoksa açar, şarkı değiştiyse düzenler, müzik bittiyse "bitti" yapar.
    pub(super) fn muzik_paneli(&self, g: &str) {
        let _k = self
            .muzik
            .panel_kilidi
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(mut p) = self.muzik.panel(g) else {
            return;
        };
        let (govde, kimlik) = self.panel_govdesi(g);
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
            self.muzik.panel_yaz(g, None);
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
        self.muzik.panel_yaz(g, Some(p));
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
            let metin = bot.muzik_indir_ekle(&g, &ses, &kullanici, &kanal, &sorgu);
            let uyg = bot.durum().uygulama.clone();
            let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
            let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
            if let Err(e) = bot.rest.iste("PATCH", &yol, Some(&govde)) {
                eprintln!("[bot] Yanıt verilemedi: {e}");
            }
            bot.muzik_paneli(&g);
        });
    }

    fn muzik_indir_ekle(
        &self,
        g: &str,
        ses: &str,
        kullanici: &str,
        kanal: &str,
        sorgu: &str,
    ) -> String {
        let klasor = super::api::gecici_klasor(&self.s);
        let b = match ytdlp::indir(sorgu, &klasor) {
            Ok(b) => b,
            Err(e) => return format!("🎵 {e}"),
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
        let kendi = self.durum().kendi_id.clone();
        let sonuc = self.rt.block_on(
            self.muzik
                .ekle(g, ses, &kendi, parca, |k| self.dinleyici(g, k)),
        );
        match sonuc {
            Ok(0) => {
                self.muzik.panel_kanali(g, kanal);
                eprintln!("[bot] Müzik (/p): {ad}");
                format!("🎶 **{ad}** çalınıyor, efendim.")
            }
            Ok(n) => {
                self.muzik.panel_kanali(g, kanal);
                format!("🎶 **{ad}** sıraya eklendi, efendim (önünde {n} şarkı var).")
            }
            Err(Hata::Mesgul(k)) => format!(
                "Müzik botu şu an <#{k}> odasında çalıyor; orası bitince ya da boşalınca sizin odanıza gelir, efendim."
            ),
            Err(Hata::Baglanti(e)) => format!("🎵 {e}"),
        }
    }

    /// Paneldeki düğmeler.
    pub(super) fn muzik_dugme(&self, id: &str, token: &str, g: &str, kullanici: &str, eylem: &str) {
        let kanal = self.rt.block_on(self.muzik.kanal(g));
        if eylem == "sira" {
            let liste = self.rt.block_on(self.muzik.liste(g));
            self.cevapla(
                id,
                token,
                &gizli(&muzik::liste_yazisi(kanal.as_deref(), &liste)),
            );
            return;
        }
        let odada = kanal.is_some() && self.ses_kanali(kullanici).map(|(_, c)| c) == kanal;
        if !odada {
            let m = if kanal.is_none() {
                "Şu an çalan bir şey yok, efendim. `/p şarkı adı` yazmanız yeterli."
            } else {
                "Müziği yalnız botla aynı odadakiler yönetebilir, efendim."
            };
            self.cevapla(id, token, &gizli(m));
            return;
        }
        let _k = self
            .muzik
            .panel_kilidi
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        match eylem {
            "dur" => {
                self.rt.block_on(self.muzik.duraklat(g));
            }
            "dongu" => {
                self.rt.block_on(self.muzik.dongu(g));
            }
            "karistir" => {
                self.rt.block_on(self.muzik.karistir(g));
            }
            "gec" => {
                self.rt.block_on(self.muzik.gec(g));
                // Sıradaki şarkının başlaması bir an sürer.
                std::thread::sleep(Duration::from_millis(600));
            }
            "bitir" => {
                self.rt.block_on(self.muzik.durdur(g));
            }
            _ => return,
        }
        let (govde, kimlik) = self.panel_govdesi(g);
        // Düğmenin bulunduğu mesaj yerinde güncellenir.
        self.cevapla(id, token, &json!({ "type": 7, "data": govde }));
        let mut p = self.muzik.panel(g);
        if let Some(p) = p.as_mut() {
            p.gosterilen = kimlik.clone();
        }
        self.muzik
            .panel_yaz(g, if kimlik.is_some() { p } else { None });
    }
}
