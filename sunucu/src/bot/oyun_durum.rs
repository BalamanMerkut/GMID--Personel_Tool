// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Canlı sunucu durumu: `#sunucu-durumu` kanalında tek bir kart durur; topluluğun oyun sunucuları açık mı, kaç kişi
//! var, hangi harita, nasıl girilir ve GMID Tool sunucusu dışarıya açık mı. İki dakikada bir aynı mesaj güncellenir
//! (kanal dolmaz, bildirim gitmez). Liste `topluluk/sunucular.json`: GMID Tool'un Sunucular ekranıyla aynı.

use super::Bot;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LISTE: &str =
    "https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/topluluk/sunucular.json";
/// İnternetten alınamazsa programla gelen liste.
const YEDEK_LISTE: &str = include_str!("../../../topluluk/sunucular.json");
const LISTE_TAZE: Duration = Duration::from_secs(3600);
const BEKLE: Duration = Duration::from_secs(2);
const ARALIK: Duration = Duration::from_secs(120);

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let a: String = ad
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    tur == 0
        && ["sunucudurum", "serverdurum", "serverstatus"]
            .iter()
            .any(|x| a.contains(x))
}

#[derive(Clone, Debug, PartialEq)]
struct Oyun {
    ad: String,
    tur: String,
    host: String,
    port: u16,
    sorgu: u16,
}

#[derive(Clone, Debug, PartialEq, Default)]
struct Hal {
    kisi: u32,
    en_cok: u32,
    harita: String,
}

fn liste_oku(metin: &str) -> Vec<Oyun> {
    let v: Value = serde_json::from_str(metin).unwrap_or(Value::Null);
    let kapi = |x: &Value| x.as_u64().and_then(|p| u16::try_from(p).ok());
    v["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let port = kapi(&s["port"])?;
            let tur = s["game"].as_str()?.to_string();
            Some(Oyun {
                // "Valheim · TR/EU-GMID Community Server" → "Valheim"
                ad: s["name"].as_str()?.split(" · ").next()?.to_string(),
                host: s["host"].as_str()?.to_string(),
                port,
                // Valheim sorguya bir sonraki kapıdan yanıt verir.
                sorgu: kapi(&s["queryPort"]).unwrap_or(port + u16::from(tur == "valheim")),
                tur,
            })
        })
        .collect()
}

fn oyunlar() -> Vec<Oyun> {
    static BELLEK: Mutex<Option<(Instant, Vec<Oyun>)>> = Mutex::new(None);
    let mut b = BELLEK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, l)) = &*b {
        if t.elapsed() < LISTE_TAZE {
            return l.clone();
        }
    }
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let adres = std::env::var("GMID_SUNUCU_LISTESI").unwrap_or_else(|_| LISTE.to_string());
    let l = ajan
        .get(&adres)
        .call()
        .ok()
        .and_then(|r| r.into_body().read_to_string().ok())
        .map(|m| liste_oku(&m))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| liste_oku(YEDEK_LISTE));
    *b = Some((Instant::now(), l.clone()));
    l
}

// ---------------------------------------------------------------- sorgu

fn coz(host: &str, port: u16) -> Option<SocketAddr> {
    let l: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    l.iter().find(|a| a.is_ipv4()).or(l.first()).copied()
}

/// Sıfırla biten yazı ve gerisi.
fn yazi(b: &[u8]) -> Option<(String, &[u8])> {
    let n = b.iter().position(|x| *x == 0)?;
    Some((String::from_utf8_lossy(&b[..n]).into_owned(), &b[n + 1..]))
}

fn a2s_oku(b: &[u8]) -> Option<Hal> {
    let (tur, mut b) = (*b.get(4)?, b.get(5..)?);
    match tur {
        0x49 => b = b.get(1..)?,
        // Eski GoldSrc: önce adres.
        0x6D => b = yazi(b)?.1,
        _ => return None,
    }
    let (_, b) = yazi(b)?;
    let (harita, b) = yazi(b)?;
    let (_, b) = yazi(b)?;
    let (_, b) = yazi(b)?;
    let b = if tur == 0x49 { b.get(2..)? } else { b };
    Some(Hal {
        kisi: u32::from(*b.first()?),
        en_cok: u32::from(*b.get(1)?),
        harita,
    })
}

fn a2s(host: &str, port: u16) -> Option<Hal> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.set_read_timeout(Some(BEKLE)).ok()?;
    s.connect(coz(host, port)?).ok()?;
    let istek = b"\xFF\xFF\xFF\xFFTSource Engine Query\0";
    let mut b = [0u8; 4096];
    s.send(istek).ok()?;
    let mut n = s.recv(&mut b).ok()?;
    // Önce doğrulama sayısı isteyen sunucular (0x41): sayı eklenip yeniden sorulur.
    if n >= 9 && b[4] == 0x41 {
        s.send(&[istek.as_slice(), &b[5..9]].concat()).ok()?;
        n = s.recv(&mut b).ok()?;
    }
    a2s_oku(&b[..n])
}

fn sayi_yaz(out: &mut Vec<u8>, mut v: u32) {
    while v > 0x7F {
        out.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn sayi_oku(r: &mut impl Read) -> Option<u32> {
    let mut v = 0u32;
    for i in 0..5 {
        let mut b = [0u8];
        r.read_exact(&mut b).ok()?;
        v |= u32::from(b[0] & 0x7F) << (7 * i);
        if b[0] & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn minecraft(host: &str, port: u16) -> Option<Hal> {
    let mut s = TcpStream::connect_timeout(&coz(host, port)?, BEKLE).ok()?;
    s.set_read_timeout(Some(BEKLE)).ok()?;
    s.set_write_timeout(Some(BEKLE)).ok()?;
    let mut g = vec![0u8];
    sayi_yaz(&mut g, u32::MAX); // sürüm: "bilmiyorum"
    sayi_yaz(&mut g, host.len() as u32);
    g.extend_from_slice(host.as_bytes());
    g.extend_from_slice(&port.to_be_bytes());
    g.push(1);
    let mut istek = Vec::new();
    sayi_yaz(&mut istek, g.len() as u32);
    istek.extend(g);
    istek.extend([1, 0]);
    s.write_all(&istek).ok()?;
    sayi_oku(&mut s)?;
    if sayi_oku(&mut s)? != 0 {
        return None;
    }
    let n = sayi_oku(&mut s)?;
    if n > 2_000_000 {
        return None;
    }
    let mut b = vec![0u8; n as usize];
    s.read_exact(&mut b).ok()?;
    let v: Value = serde_json::from_slice(&b).ok()?;
    let sayi = |x: &Value| x.as_u64().unwrap_or(0) as u32;
    Some(Hal {
        kisi: sayi(&v["players"]["online"]),
        en_cok: sayi(&v["players"]["max"]),
        harita: String::new(),
    })
}

fn sor(o: &Oyun) -> Option<Hal> {
    let bir = || match o.tur.as_str() {
        "minecraft" => minecraft(&o.host, o.sorgu),
        _ => a2s(&o.host, o.sorgu),
    };
    // UDP yanıtı yolda kaybolabilir: bir kez daha sorulur.
    bir().or_else(bir)
}

// ---------------------------------------------------------------- kart

/// GMID Tool sunucusunun satırı: (dışarıya açık mı, çevrim içi kişi).
fn kart(oyunlar: &[(Oyun, Option<Hal>)], gmid: (bool, usize), simdi_sn: i64) -> Value {
    let acik = oyunlar.iter().filter(|(_, h)| h.is_some()).count();
    let mut alanlar: Vec<Value> = oyunlar
        .iter()
        .map(|(o, h)| {
            let durum = match h {
                Some(h) => {
                    let mut s = format!("**{}/{}** oyuncu", h.kisi, h.en_cok);
                    if !h.harita.is_empty() {
                        s += &format!(" · {}", h.harita);
                    }
                    s
                }
                None => "Şu an kapalı".to_string(),
            };
            json!({
                "name": format!("{} {}", if h.is_some() { "🟢" } else { "🔴" }, o.ad),
                "value": format!("{durum}\n`{}:{}`", o.host, o.port),
                "inline": false,
            })
        })
        .collect();
    alanlar.push(json!({
        "name": "🏰 GMID Tool",
        "value": if gmid.0 {
            format!("Dışarıya açık · **{}** kişi çevrim içi\nBağlanmak için `/davet` kartındaki **Bağlan**", gmid.1)
        } else {
            format!("Şu an yalnız ev içinde · **{}** kişi çevrim içi", gmid.1)
        },
        "inline": false,
    }));
    json!({
        "embeds": [{
            "color": if acik > 0 { 0xE3C270 } else { 0x6B7280 },
            "title": "🎮 Sunucularımız",
            "description": format!("{} sunucudan **{acik}** tanesi açık efendim. Adresi kopyalayıp oyunda bağlanabilir ya da GMID Tool → Sunucular'dan tek tıkla girebilirsiniz.\n-# Son bakış: <t:{simdi_sn}:R>", oyunlar.len()),
            "fields": alanlar,
        }],
        "allowed_mentions": { "parse": [] },
    })
}

impl Bot {
    /// Durum kanalı olan her sunucuda kartı günceller (yoksa bir kez atar).
    pub(super) fn oyun_durumu(&self) {
        // Zamanlayıcı ile düzenleme aynı anda çağırırsa iki kart atılmasın.
        static KILIT: Mutex<()> = Mutex::new(());
        let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
        let kanallar: Vec<(String, String)> = {
            let d = self.durum();
            let mut v: Vec<(String, String)> = d
                .kanallar
                .iter()
                .filter(|(_, k)| kanal_mi(&k.ad, k.tur))
                .map(|(id, k)| (k.sunucu.clone(), id.clone()))
                .collect();
            v.sort();
            v.dedup_by(|a, b| a.0 == b.0);
            v
        };
        if kanallar.is_empty() {
            return;
        }
        let l = oyunlar();
        let haller: Vec<(Oyun, Option<Hal>)> = std::thread::scope(|sc| {
            let isler: Vec<_> = l.iter().map(|o| sc.spawn(move || sor(o))).collect();
            l.iter()
                .cloned()
                .zip(isler.into_iter().map(|i| i.join().unwrap_or(None)))
                .collect()
        });
        let gmid = (self.s.tunel.adres().is_some(), self.s.durum.liste().len());
        let govde = kart(&haller, gmid, crate::db::simdi() / 1000);
        for (_, kanal) in kanallar {
            self.kalici_kart(&kanal, "durum-karti", &govde);
        }
    }

    /// Kanalda tek duran kart: bilinen mesaj güncellenir, silinmişse yenisi atılır.
    pub(super) fn kalici_kart(&self, kanal: &str, ad: &str, govde: &Value) {
        let anahtar = format!("{ad}:{kanal}");
        let eski = self.s.db().ayar_oku(&anahtar);
        if let Some(m) = eski {
            match self.rest.iste(
                "PATCH",
                &format!("/channels/{kanal}/messages/{m}"),
                Some(govde),
            ) {
                Err(e) if e.starts_with("HTTP 404") => {}
                // Geçici hata: bir sonraki turda yeniden denenir, ikinci kart atılmaz.
                _ => return,
            }
        }
        match self
            .rest
            .iste("POST", &format!("/channels/{kanal}/messages"), Some(govde))
        {
            Ok(v) => {
                if let Some(m) = v["id"].as_str() {
                    self.s.db().ayar_yaz(&anahtar, m);
                }
            }
            Err(e) => eprintln!("[bot] Sunucu durumu yazılamadı: {e}"),
        }
    }
}

pub(super) fn zamanla(bot: Arc<Bot>) {
    tokio::spawn(async move {
        // Kanallar öğrenilsin.
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let b = bot.clone();
            let _ = tokio::task::spawn_blocking(move || b.oyun_durumu()).await;
            tokio::time::sleep(ARALIK).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liste_ve_kapilar() {
        let l = liste_oku(YEDEK_LISTE);
        assert!(l.len() >= 5);
        let bul = |a: &str| l.iter().find(|o| o.ad == a).unwrap();
        assert_eq!(bul("Valheim").sorgu, 2457);
        assert_eq!(bul("Unturned").sorgu, 27031);
        assert_eq!(bul("Counter-Strike 1.6").sorgu, 27015);
    }

    #[test]
    fn yanitlar_okunur() {
        let yeni = b"\xFF\xFF\xFF\xFFI\x30GMID\0de_dust2\0cstrike\0CS\0\x0A\x00\x05\x18\x00dl";
        let eski = b"\xFF\xFF\xFF\xFFm1.2.3.4:27015\0GMID\0de_dust2\0cstrike\0CS\0\x05\x18\x2Fdl";
        for b in [yeni.as_slice(), eski.as_slice()] {
            let h = a2s_oku(b).unwrap();
            assert_eq!((h.kisi, h.en_cok, h.harita.as_str()), (5, 24, "de_dust2"));
        }
        assert_eq!(a2s_oku(b"\xFF\xFF\xFF\xFFI\x30GMID"), None);
        assert_eq!(a2s_oku(b""), None);
    }

    #[test]
    fn kart_acik_ve_kapali() {
        let l = liste_oku(YEDEK_LISTE);
        let h = Hal {
            kisi: 3,
            en_cok: 24,
            harita: "fy_iceworld16".into(),
        };
        let v = kart(
            &[(l[0].clone(), Some(h)), (l[1].clone(), None)],
            (false, 1),
            1,
        );
        let f = &v["embeds"][0]["fields"];
        assert_eq!(f[0]["name"], "🟢 Counter-Strike 1.6");
        assert!(f[0]["value"].as_str().unwrap().contains("**3/24** oyuncu"));
        assert!(f[1]["value"].as_str().unwrap().contains("kapalı"));
        assert!(kanal_mi("📡│sunucu-durumu", 0) && !kanal_mi("sunucu-durumu", 2));
    }
}
