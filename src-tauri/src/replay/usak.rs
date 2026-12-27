// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikânenin uşağı: adıyla seslenince verilen işi yapar ("Edgar, bilgisayarı kapat", "Edgar, sesi kıs").
//! Dinlemeyi `voice` yapar, burada yalnız yazıya dökülmüş söz anlaşılır ve iş görülür. Ad söylenmeden hiçbir
//! şey yapılmaz: sohbette geçen söz komut sanılmasın. Her şey bu bilgisayarda olur; yalnız "ara" bir site açar.
//! Kapatma ve yeniden başlatma hemen olmaz: 30 saniyelik geri sayım çıkar, "vazgeç" denince (adı söylemeden de)
//! ya da düğmesine basınca durur.

#![cfg_attr(not(windows), allow(dead_code))]

use super::voice::{benzerlik, sade, sozcuk, uyum};
use tauri::{AppHandle, Emitter, Manager};

pub const AD: &str = "Edgar";

/// Kullanıcının verdiği ad (ayar `dictation.usakAd`): tek sözcük, 3-16 harf; değilse Edgar.
pub fn ad(db: &crate::db::Db) -> String {
    let s = db
        .setting_json::<String>("dictation.usakAd")
        .unwrap_or_default();
    let s = s.trim();
    let uygun = (3..=16).contains(&s.chars().count()) && s.chars().all(char::is_alphabetic);
    if uygun { s } else { AD }.to_string()
}

#[derive(Debug, PartialEq, Clone)]
pub enum Emir {
    /// Yalnız adı söylendi: iş sonraki konuşmada.
    Bekle,
    Vazgec,
    /// shutdown | restart | sleep ve kaç dakika sonra.
    Guc(&'static str, Option<f64>),
    Kilitle,
    /// Yüzde olarak artır/azalt.
    Ses(i32),
    SesSeviye(i32),
    SesKes(bool),
    /// next | prev | dur | cal
    Medya(&'static str),
    Mikrofon(bool),
    Klip,
    Ekran,
    OyunModu(bool),
    Cizim,
    Not(String),
    /// Saniye ve adı.
    Sayac(i64, String),
    Saat,
    Hesap(String, String),
    /// youtube | spotify | google ve aranan.
    Ara(&'static str, String),
    Ac(String),
    Kapat(String),
    Yardim,
    Soz(&'static str),
    Anlasilmadi,
}

/// Sözün sözcükleri: sade hâli ve yazıdaki kaçıncı parçadan geldiği ("YouTube'u" → "youtube", "u").
struct Sozcuk {
    s: String,
    yer: usize,
}

fn ayir(ham: &[&str]) -> Vec<Sozcuk> {
    ham.iter()
        .enumerate()
        .flat_map(|(yer, h)| {
            sade(h)
                .split(' ')
                .filter(|s| !s.is_empty())
                .map(|s| Sozcuk { s: s.into(), yer })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Uşağın adı mı? Whisper "Etgar", "Ed Gar", "Edgâr'a" da yazabiliyor; kısa adda benzerlik aranmaz.
fn adi_mi(duyulan: &str, ad: &str) -> bool {
    duyulan == ad
        || (ad.len() >= 5
            && (benzerlik(duyulan, ad) >= 0.8
                || (duyulan.starts_with(ad) && duyulan.len() <= ad.len() + 4)))
}

/// Yazıda uşağa verilmiş bir iş var mı? `bekleyen`: az önce yalnız adı söylendi. `geri_sayim`: bilgisayar
/// kapanmak üzere, "vazgeç" adı söylemeden de geçer.
pub fn coz(yazi: &str, ad: &str, bekleyen: bool, geri_sayim: bool) -> Option<Emir> {
    let ham: Vec<&str> = yazi.split_whitespace().collect();
    let w = ayir(&ham);
    let ad = sade(ad);
    let bulunan = (0..w.len()).find_map(|i| {
        if adi_mi(&w[i].s, &ad) {
            return Some((i, i + 1));
        }
        let iki = w.get(i + 1).map(|y| format!("{}{}", w[i].s, y.s))?;
        (w[i].s.len() > 1 && iki == ad).then_some((i, i + 2))
    });
    let Some((bas, mut son)) = bulunan else {
        if geri_sayim && w.iter().any(|x| vazgecme(&x.s)) {
            return Some(Emir::Vazgec);
        }
        return (bekleyen && !w.is_empty()).then(|| emir(&w, &ham));
    };
    // "Edgar'a": ek de adın parçası.
    while son < w.len() && w[son].yer == w[son - 1].yer {
        son += 1;
    }
    let is = if son < w.len() { &w[son..] } else { &w[..bas] };
    if is.is_empty() {
        return Some(Emir::Bekle);
    }
    let e = emir(is, &ham);
    // Adı sohbetin ortasında geçtiyse "anlamadım" denmez.
    let seslenis = bas == 0 || ["hey", "ya", "hadi", "peki", "tamam"].contains(&&*w[0].s);
    (e != Emir::Anlasilmadi || seslenis).then_some(e)
}

/// Söz uşağın adıyla mı başlıyor ("Edgar, …", "Hey Edgar, …")?
pub fn adla_baslar(yazi: &str, ad: &str) -> bool {
    let ham: Vec<&str> = yazi.split_whitespace().take(3).collect();
    let (w, ad) = (ayir(&ham), sade(ad));
    let i = usize::from(w.first().is_some_and(|x| x.s == "hey"));
    let ayri = |a: &Sozcuk, b: &Sozcuk| a.s.len() > 1 && format!("{}{}", a.s, b.s) == ad;
    w.get(i).is_some_and(|x| adi_mi(&x.s, &ad))
        || w.get(i..i + 2).is_some_and(|p| ayri(&p[0], &p[1]))
}

/// Sözün uşağın adından sonrası ("Hey Edgar, müzik aç" → "müzik aç"); adıyla başlamıyorsa kendisi.
pub fn adsiz(yazi: &str, ad: &str) -> String {
    if !adla_baslar(yazi, ad) {
        return yazi.to_string();
    }
    let ham: Vec<&str> = yazi.split_whitespace().collect();
    let (w, ad) = (ayir(&ham), sade(ad));
    let i = usize::from(w[0].s == "hey");
    let son = if adi_mi(&w[i].s, &ad) { i } else { i + 1 };
    ham[w[son].yer + 1..].join(" ")
}

/// Kullanıcının tek kelimelik komutu mu söylendi? Adından sonra başka iş geçmemeli: "Edgar, müzik" ve "Edgar,
/// müziği açar mısın" olur, "Edgar, müziği kapat" ve "Edgar, dün müzik dinledim" olmaz.
pub(super) fn tek_kelime(yazi: &str, komut: &str) -> bool {
    let (y, komut) = (sade(yazi), sade(komut));
    let Some(k) = komut.split(' ').find(|x| x.len() > 1) else {
        return false;
    };
    let n = k.chars().count();
    let ayni = |s: &str| {
        let fark = s.chars().count() as i32 - n as i32;
        s == k
            || (n >= 4 && s.starts_with(k) && fark <= 3)
            // "müzik" → "müziği": son harf yumuşar.
            || (n >= 5 && s.starts_with(&k[..k.len() - 1]) && (0..=2).contains(&fark))
            || (n >= 5 && benzerlik(s, k) >= 0.8)
    };
    // Tek harfler kesme işaretli ekler ("Spotify'ı").
    let w: Vec<&str> = y
        .split(' ')
        .filter(|s| s.len() > 1 && (ayni(s) || !(DOLGU.contains(s) || AC.contains(s))))
        .collect();
    !w.is_empty() && (w.iter().all(|s| ayni(s)) || (w.len() == 2 && ayni(&w.concat())))
}

/// Sesle yazma tuşuyla söylenen uşağa mı? Değilse yazı her zamanki gibi yazılır. Söz adıyla başlamalı ya da az
/// önce yalnız adı söylenmiş olmalı; "vazgeç" geri sayımda tek başına geçer. Uşağın bilmediği iş ve sohbet
/// yazılır: Discord'daki uşağa yazılıyor olabilir.
pub fn tusla(yazi: &str, ad: &str, bekleyen: bool, geri_sayim: bool) -> Option<Emir> {
    let n = yazi.split_whitespace().count();
    let adiyla = adla_baslar(yazi, ad);
    if !adiyla && !(bekleyen && n <= 12) && !(geri_sayim && n <= 2) {
        return None;
    }
    let e = coz(yazi, ad, bekleyen, geri_sayim)?;
    let uzun = n > 14 && !matches!(e, Emir::Not(_));
    (!uzun && !matches!(e, Emir::Anlasilmadi | Emir::Soz(_))).then_some(e)
}

fn vazgecme(s: &str) -> bool {
    ["vazgec", "iptal", "bosver"]
        .iter()
        .any(|k| s.starts_with(k))
        || [
            "kapatma",
            "kapatmayin",
            "kapanmasin",
            "kapatmaktan",
            "baslatma",
            "uyutma",
        ]
        .contains(&s)
}

/// Rakam ya da yazıyla sayı ("30", "otuz", "yüz"). `ekli`: "elliye" gibi ek almış olabilir.
fn sayi(s: &str, ekli: bool) -> Option<f64> {
    const S: [(&str, f64); 20] = [
        ("bir", 1.0),
        ("iki", 2.0),
        ("uc", 3.0),
        ("dort", 4.0),
        ("bes", 5.0),
        ("altmis", 60.0),
        ("alti", 6.0),
        ("yedi", 7.0),
        ("sekiz", 8.0),
        ("dokuz", 9.0),
        ("on", 10.0),
        ("yirmi", 20.0),
        ("otuz", 30.0),
        ("kirk", 40.0),
        ("elli", 50.0),
        ("yetmis", 70.0),
        ("seksen", 80.0),
        ("doksan", 90.0),
        ("yuz", 100.0),
        ("yarim", 0.5),
    ];
    s.parse::<f64>().ok().filter(|v| v.is_finite()).or_else(|| {
        S.iter()
            .find(|(k, _)| s == *k || (ekli && s.starts_with(k) && s.len() <= k.len() + 3))
            .map(|(_, v)| *v)
    })
}

/// Sözdeki süre (saniye) ve onu anlatan sözcüklerin yerleri: "1 saat 30 dakika", "yarım saat", "bir buçuk saat".
fn sure(w: &[Sozcuk]) -> Option<(f64, Vec<usize>)> {
    let (mut toplam, mut yerler) = (0.0, Vec::new());
    for (i, x) in w.iter().enumerate() {
        let kat = if x.s.starts_with("saniye") || x.s == "sn" {
            1.0
        } else if x.s.starts_with("dakika") || x.s == "dk" {
            60.0
        } else if x.s.starts_with("saat") {
            3600.0
        } else {
            continue;
        };
        let (mut n, mut k) = (0.0, i);
        while k > 0 {
            let v = match w[k - 1].s.as_str() {
                "bucuk" => 0.5,
                s => match sayi(s, false) {
                    Some(v) => v,
                    None => break,
                },
            };
            n += v;
            k -= 1;
        }
        if n > 0.0 {
            toplam += n * kat;
            yerler.extend(k..=i);
        }
    }
    (toplam > 0.0).then_some((toplam, yerler))
}

const AC: [&str; 24] = [
    "ac",
    "acar",
    "acsana",
    "acabilir",
    "acin",
    "baslat",
    "baslatir",
    "baslatsana",
    "calistir",
    "calistirir",
    "gir",
    "girer",
    "girelim",
    "oyna",
    "oynayalim",
    "oynat",
    "oynatir",
    "goster",
    "gosterir",
    "git",
    "gidelim",
    "getir",
    "getirir",
    "gec",
];
const DOLGU: [&str; 30] = [
    "misin",
    "misiniz",
    "musun",
    "bana",
    "benim",
    "bizim",
    "lutfen",
    "hemen",
    "hadi",
    "haydi",
    "bir",
    "su",
    "sunu",
    "bunu",
    "simdi",
    "beni",
    "bize",
    "sayfasini",
    "sayfasina",
    "ekranini",
    "ekranina",
    "programini",
    "uygulamasini",
    "oyununu",
    "sitesini",
    "sitesine",
    "diye",
    "icin",
    "sonra",
    "de",
];

fn emir(w: &[Sozcuk], ham: &[&str]) -> Emir {
    let var = |k: &[&str]| w.iter().any(|x| k.contains(&x.s.as_str()));
    let kok = |k: &[&str]| w.iter().any(|x| k.iter().any(|y| x.s.starts_with(y)));
    // Seçilen sözcüklerin yazıdaki hâli (büyük harfi, Türkçesi durur).
    let metin = |olur: &dyn Fn(usize, &Sozcuk) -> bool| {
        let mut y: Vec<usize> = w
            .iter()
            .enumerate()
            .filter(|(i, x)| olur(*i, x))
            .map(|(_, x)| x.yer)
            .collect();
        y.dedup();
        let s: Vec<&str> = y.into_iter().map(|i| ham[i]).collect();
        s.join(" ")
            .trim_matches(|c: char| !c.is_alphanumeric() && c != ')')
            .to_string()
    };
    let sure = sure(w);
    let kapat = kok(&["kapat", "kapan"]) || var(&["kapa"]);

    // Not ve hatırlatma serbest sözdür: içinde "kapat" ya da "aç" geçebilir, önce bakılır.
    let not = (0..w.len().saturating_sub(1)).find(|&i| {
        ["not", "nota", "notlara", "notlarima"].contains(&w[i].s.as_str())
            && ["al", "yaz", "ekle", "et", "dus", "tut"]
                .iter()
                .any(|k| w[i + 1].s.starts_with(k))
    });
    if let Some(i) = not {
        let atla =
            |x: &Sozcuk| ["misin", "sunu", "bunu", "bana", "diye", "olarak"].contains(&&*x.s);
        let sonra = metin(&|j, x| j > i + 1 && !(j < i + 4 && atla(x)));
        let once = metin(&|j, x| j < i && !atla(x));
        return Emir::Not(if sonra.is_empty() { once } else { sonra });
    }
    if let Some((sn, yer)) = &sure {
        let hatirlat = kok(&["hatirlat", "uyar", "haber"]);
        let say = kok(&["sayac", "zamanlayici", "alarm", "kronometre", "sayim"]) || var(&["say"]);
        if hatirlat {
            let ad = metin(&|j, x| {
                !yer.contains(&j)
                    && !DOLGU.contains(&&*x.s)
                    && !["hatirlat", "uyar", "haber", "ver"]
                        .iter()
                        .any(|k| x.s.starts_with(k))
            });
            return Emir::Sayac(*sn as i64, ad);
        }
        if say {
            return Emir::Sayac(*sn as i64, String::new());
        }
    }
    if w.iter().any(|x| vazgecme(&x.s)) {
        return Emir::Vazgec;
    }

    let ses = var(&["ses", "sesi", "sesini", "sesleri", "volum"]) || kok(&["hoparlor"]);
    let guc = if ses || kok(&["muzi", "sarki", "oyun", "video"]) {
        None
    } else if kok(&["yeniden", "tekrar"]) && kok(&["basla"]) {
        Some("restart")
    } else if kapat && (kok(&["bilgisayar", "makine"]) || var(&["pc", "pcyi", "sistemi"])) {
        Some("shutdown")
    } else if kok(&["uyku", "uyut"]) {
        Some("sleep")
    } else if kapat && sure.is_some() {
        Some("shutdown")
    } else {
        None
    };
    if let Some(g) = guc {
        return Emir::Guc(g, sure.map(|(sn, _)| sn / 60.0));
    }
    // "10 dakika sonra müziği kapat": sonraya bırakılan başka iş yok, şimdi yapmak yanlış olur.
    if sure.is_some() {
        return Emir::Anlasilmadi;
    }
    if kok(&["kilitle"]) {
        return Emir::Kilitle;
    }

    let azalt = kok(&["kis", "azalt", "dusur", "alcalt", "indir"]);
    let artir = kok(&["artir", "arttir", "yukselt", "cogalt", "kokle"]);
    let ac = w.iter().any(|x| AC.contains(&&*x.s));
    if kok(&["mikrofon"]) && (kapat || ac || kok(&["sessiz", "sustur"])) {
        return Emir::Mikrofon(ac && !kapat);
    }
    if ses || (kok(&["sessiz"]) && !ac) {
        let n = w
            .iter()
            .filter(|x| !x.s.starts_with("yuzde"))
            .filter_map(|x| sayi(&x.s, true))
            .fold(0.0, |a, b| a + b) as i32;
        let yuzde = kok(&["yuzde"]) || ham.iter().any(|h| h.contains('%'));
        if n > 0 && (yuzde || !(azalt || artir || ac)) {
            return Emir::SesSeviye(n.min(100));
        }
        if kok(&["sonuna", "full", "ful"]) {
            return Emir::SesSeviye(100);
        }
        let adim = if n > 0 { n.min(100) } else { 10 };
        return if kapat || kok(&["sustur", "sessiz"]) {
            Emir::SesKes(true)
        } else if azalt {
            Emir::Ses(-adim)
        } else if artir || ac {
            Emir::Ses(adim)
        } else {
            Emir::Anlasilmadi
        };
    }

    let sayfa = kok(&["sayfa", "ekranin", "bolum"]);
    let muzik = !sayfa && (kok(&["muzi", "sarki", "parca"]) || var(&["video", "videoyu"]));
    if muzik || var(&["sonraki", "siradaki", "onceki", "duraklat", "durdur"]) {
        if kok(&["sonraki", "siradaki", "degistir", "atla"]) || var(&["gec"]) {
            return Emir::Medya("next");
        }
        if kok(&["onceki"]) || var(&["geri"]) {
            return Emir::Medya("prev");
        }
        if kapat || kok(&["durdur", "duraklat", "sustur"]) || var(&["dur"]) {
            return Emir::Medya("dur");
        }
        if ac || kok(&["devam", "cal", "surdur"]) {
            return Emir::Medya("cal");
        }
    }

    let al = kok(&["kaydet", "yakala", "cek"]) || var(&["al", "alir", "alsana", "at"]);
    if kok(&["klip", "klib"]) && al {
        return Emir::Klip;
    }
    if (var(&["ekran"]) && kok(&["goruntu", "foto", "resmi"]) && al)
        || var(&["ss", "screenshot"]) && al
    {
        return Emir::Ekran;
    }
    if w.windows(2)
        .any(|p| p[0].s == "oyun" && p[1].s.starts_with("mod"))
    {
        return Emir::OyunModu(!kapat);
    }
    if kok(&["cizim"]) || (var(&["tahta", "tahtayi"]) && ac) {
        return Emir::Cizim;
    }
    if var(&["saat", "saati"]) && kok(&["kac"]) || kok(&["gunlerden"]) || var(&["tarih"]) {
        return Emir::Saat;
    }
    if kok(&["hesapla", "arti", "eksi", "carpi", "bolu", "kac"]) {
        let ifade = metin(&|_, x| !x.s.starts_with("hesapla") && !DOLGU[..3].contains(&&*x.s));
        return crate::dictation::calc::command(&format!("hesapla {ifade}"))
            .map_or(Emir::Anlasilmadi, |(i, s)| Emir::Hesap(i, s));
    }
    if kok(&["yardim", "komutlar", "neler"]) || (var(&["ne"]) && kok(&["yapabil", "yapar"])) {
        return Emir::Yardim;
    }

    // Arama: "YouTube'da lofi aç", "Google'da hava durumu ara", "Tarkan çal".
    const SITELER: [&str; 3] = ["youtube", "spotify", "google"];
    let site = SITELER.into_iter().find(|s| kok(&[s]));
    let ara = var(&["ara", "arat", "arar", "arasana", "bul", "bulur", "aratir"]);
    let cal = var(&["cal", "calar", "calsana", "dinlet"]);
    if ara || cal || (ac && site.is_some()) {
        const EK: [&str; 9] = ["da", "de", "ta", "te", "dan", "den", "u", "i", "yi"];
        let ne = metin(&|j, x| {
            let ek = j > 0 && EK.contains(&&*x.s) && SITELER.iter().any(|s| w[j - 1].s == *s);
            !(ek || SITELER.iter().any(|s| x.s.starts_with(s))
                || AC.contains(&&*x.s)
                || DOLGU.contains(&&*x.s)
                || [
                    "ara", "arat", "arar", "arasana", "bul", "bulur", "aratir", "cal", "calar",
                    "calsana", "dinlet",
                ]
                .contains(&&*x.s))
        });
        if !ne.is_empty() {
            let site = site.unwrap_or(if cal { "youtube" } else { "google" });
            return Emir::Ara(site, ne);
        }
    }
    let hedef = |atla: &dyn Fn(&str) -> bool| {
        w.iter()
            .map(|x| x.s.as_str())
            .filter(|s| !atla(s) && !DOLGU.contains(s))
            .collect::<Vec<_>>()
            .join(" ")
    };
    if kapat {
        let h = hedef(&|s| s.starts_with("kapa"));
        return if h.is_empty() {
            Emir::Anlasilmadi
        } else {
            Emir::Kapat(h)
        };
    }
    if ac {
        let h = hedef(&|s| AC.contains(&s));
        return if h.is_empty() {
            Emir::Anlasilmadi
        } else {
            Emir::Ac(h)
        };
    }
    if kok(&["tesekkur", "eyvallah", "aferin", "sagol"]) || (var(&["sag"]) && var(&["ol"])) {
        return Emir::Soz("Ne demek, her zaman.");
    }
    if kok(&["gunaydin"]) {
        return Emir::Soz("Günaydın. Şömine yandı, malikâne hazır.");
    }
    if var(&["geceler"]) {
        return Emir::Soz("İyi geceler. Işıkları ben kapatırım.");
    }
    if kok(&["merhaba", "selam"]) {
        return Emir::Soz("Hoş geldiniz. Buyurun, sizi dinliyorum.");
    }
    if kok(&["nasilsin", "naber"]) {
        return Emir::Soz("Gümüşler parlak, şömine sıcak; keyfim yerinde.");
    }
    if kok(&["kimsin", "adin"]) {
        return Emir::Soz("GMID Malikânesi'nin uşağıyım; emrinizdeyim.");
    }
    if kok(&["orada", "burada", "duyuyor"]) {
        return Emir::Soz("Buradayım, sizi duyuyorum.");
    }
    Emir::Anlasilmadi
}

/// "aç" denince açılabilen şey: adı ve nereye gittiği.
#[derive(Clone, Debug, PartialEq)]
enum Yer {
    Sayfa(&'static str),
    Oyun(String),
    /// Adres, komut ya da kısayol dosyası.
    Program(String),
}

/// GMID'in kendi sayfaları (söylenen ad, adres).
const SAYFALAR: [(&str, &str); 38] = [
    ("Giriş Salonu", "home"),
    ("Ana Sayfa", "home"),
    ("Kütüphane", "library"),
    ("Oyunlar", "library"),
    ("Sunucular", "servers"),
    ("Fırsatlar", "deals"),
    ("Haberler", "follow"),
    ("Puanlarım", "archive"),
    ("İstatistik", "sessions"),
    ("Klipler", "clips"),
    ("Müzikler", "media"),
    ("Videolarım", "mvideos"),
    ("Film ve Dizi", "films"),
    ("Filmler", "films"),
    ("Diziler", "films"),
    ("İndirici", "videos"),
    ("Futbol", "football"),
    ("Maçlar", "football"),
    ("Akış", "feed"),
    ("Arkadaşlar", "feed"),
    ("Üyeler", "social"),
    ("Profil", "profile"),
    ("Altın Salonu", "salon"),
    ("Çark ve Kura", "fun"),
    ("Notlar", "notes"),
    ("Ajanda", "notes"),
    ("Hatırlatıcılar", "reminders"),
    ("Sayaç", "timer"),
    ("Ders Kaydı", "lecture"),
    ("Dönüştürücü", "convert"),
    ("Ses Paneli", "soundpad"),
    ("Ses Değiştirici", "voice"),
    ("Bağlantı Testi", "ping"),
    ("Program Kaldırıcı", "uninstall"),
    ("Yenilikler", "yenilikler"),
    ("Ayarlar", "settings"),
    ("Fotoğraf Düzenleyici", "photo"),
    ("Belge Dönüştürücü", "belge"),
];

/// Windows'un kendi programları (Başlat menüsünde kısayolu olmayanlar) ve sık açılan siteler.
const HAZIR: [(&str, &str); 22] = [
    ("Hesap Makinesi", "calc.exe"),
    ("Not Defteri", "notepad.exe"),
    ("Paint", "mspaint.exe"),
    ("Görev Yöneticisi", "taskmgr.exe"),
    ("Dosya Gezgini", "explorer.exe"),
    ("Denetim Masası", "control.exe"),
    ("Windows Ayarları", "ms-settings:"),
    ("Kamera", "microsoft.windows.camera:"),
    ("YouTube", "https://www.youtube.com"),
    ("Spotify", "https://open.spotify.com"),
    ("Discord", "https://discord.com/app"),
    ("Twitch", "https://www.twitch.tv"),
    ("Netflix", "https://www.netflix.com"),
    ("WhatsApp", "https://web.whatsapp.com"),
    ("Google", "https://www.google.com"),
    ("Gmail", "https://mail.google.com"),
    ("Instagram", "https://www.instagram.com"),
    ("Twitter", "https://x.com"),
    ("TikTok", "https://www.tiktok.com"),
    ("Steam", "steam://open/main"),
    ("Reddit", "https://www.reddit.com"),
    ("Kick", "https://kick.com"),
];

/// Söylenene en uygun ad. "Chrome" deyince "Google Chrome" da bulunur; aynı uyumda önceki liste kazanır.
fn sec<'a, T>(hedef: &str, adaylar: &'a [(String, T)]) -> Option<&'a (String, T)> {
    let h: Vec<&str> = hedef.split(' ').filter(|s| s.len() > 1).collect();
    let puan = |ad: &str| -> f64 {
        let u = uyum(hedef, ad);
        if u >= 0.8 {
            // Birkaç ad da geçiyorsa uzun olan kastedilmiştir ("Visual Studio Code").
            return u + ad.chars().count() as f64 * 0.001;
        }
        let a = sade(ad);
        let a: Vec<&str> = a.split(' ').collect();
        let hepsi = !h.is_empty()
            && h.iter()
                .all(|x| a.iter().any(|y| y.len() > 1 && sozcuk(x, y)));
        if hepsi {
            0.79 - a.len() as f64 * 0.001
        } else {
            0.0
        }
    };
    let mut en: Option<(f64, &(String, T))> = None;
    for a in adaylar {
        let p = puan(&a.0);
        if p > 0.0 && !en.as_ref().is_some_and(|(e, _)| p <= *e + 1e-9) {
            en = Some((p, a));
        }
    }
    en.map(|(_, a)| a)
}

/// Başlat menüsündeki kısayollar: kurulu programların adları.
fn baslat_menusu() -> Vec<(String, Yer)> {
    fn gez(d: &std::path::Path, derin: u8, cikan: &mut Vec<(String, Yer)>) {
        let Ok(l) = std::fs::read_dir(d) else { return };
        for f in l.flatten() {
            let p = f.path();
            if p.is_dir() {
                if derin < 3 {
                    gez(&p, derin + 1, cikan);
                }
                continue;
            }
            let uzanti = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !["lnk", "url", "appref-ms"].contains(&uzanti.to_ascii_lowercase().as_str()) {
                continue;
            }
            let ad = p.file_stem().unwrap_or_default().to_string_lossy();
            let k = sade(&ad);
            // Kaldırıcı ve belge kısayolları "aç" denince açılmasın.
            if [
                "uninstall",
                "kaldir",
                "readme",
                "help",
                "manual",
                "website",
                "release notes",
            ]
            .iter()
            .any(|x| k.contains(x))
            {
                continue;
            }
            cikan.push((ad.into_owned(), Yer::Program(p.to_string_lossy().into())));
        }
    }
    let mut v = Vec::new();
    for d in ["APPDATA", "ProgramData"] {
        if let Some(k) = std::env::var_os(d) {
            let k = std::path::Path::new(&k).join("Microsoft/Windows/Start Menu/Programs");
            gez(&k, 0, &mut v);
        }
    }
    v
}

fn acilacak(app: &AppHandle, hedef: &str) -> Option<(String, Yer)> {
    let db = app.state::<crate::db::Db>();
    let mut a: Vec<(String, Yer)> = SAYFALAR
        .iter()
        .map(|(ad, s)| (ad.to_string(), Yer::Sayfa(s)))
        .collect();
    let oyunlar = app.state::<crate::games::Games>().list(&db);
    a.extend(
        oyunlar
            .unwrap_or_default()
            .into_iter()
            .filter(|g| g.launch.is_some())
            .map(|g| (g.name, Yer::Oyun(g.id))),
    );
    a.extend(baslat_menusu());
    a.extend(
        HAZIR
            .iter()
            .map(|(ad, h)| (ad.to_string(), Yer::Program(h.to_string()))),
    );
    sec(hedef, &a).cloned()
}

fn programi_ac(hedef: &str) -> Result<(), String> {
    if hedef.ends_with(".exe") && !hedef.contains(['/', '\\']) {
        let mut c = std::process::Command::new(hedef);
        return c.spawn().map(|_| ()).map_err(|e| e.to_string());
    }
    if hedef.contains(':') && !std::path::Path::new(hedef).exists() {
        tauri_plugin_opener::open_url(hedef, None::<&str>).map_err(|e| e.to_string())
    } else {
        tauri_plugin_opener::open_path(hedef, None::<&str>).map_err(|e| e.to_string())
    }
}

/// Penceresi açık programı kapatır: çarpıya basılmış gibi, kaydedilmemiş iş varsa program sorar.
fn programi_kapat(hedef: &str) -> Option<String> {
    let ben = std::process::id();
    let acik: Vec<(String, u32)> = crate::games::procs::windowed()
        .into_iter()
        .filter(|(pid, _)| *pid != ben)
        .filter_map(|(pid, baslik)| {
            let exe = crate::games::procs::exe_of(pid)?.replace('\\', "/");
            let exe = exe.rsplit('/').next()?.to_lowercase();
            (!["explorer.exe", "gmid-tool.exe"].contains(&&*exe))
                .then(|| [(crate::audio::app_label(&exe), pid), (baslik, pid)])
        })
        .flatten()
        .collect();
    let (ad, pid) = sec(hedef, &acik)?;
    let mut c = std::process::Command::new("taskkill");
    c.args(["/PID", &pid.to_string()]);
    crate::util::hide_console(&mut c);
    c.output().ok().filter(|o| o.status.success())?;
    Some(ad.chars().take(40).collect())
}

fn varsayilan_cikis(app: &AppHandle) -> Result<crate::audio::Device, String> {
    let s = app.state::<crate::audio::Audio>().state()?;
    s.outputs
        .into_iter()
        .find(|d| d.is_default)
        .ok_or_else(|| "Ses çıkışı bulunamadı".into())
}

fn seviye(app: &AppHandle, hesap: impl Fn(i32) -> i32) -> Result<String, String> {
    let d = varsayilan_cikis(app)?;
    let audio = app.state::<crate::audio::Audio>();
    let yeni = hesap((d.level * 100.0).round() as i32).clamp(0, 100);
    if d.muted {
        audio.set_mute(d.id.clone(), false)?;
    }
    audio.set_volume(d.id, yeni as f32 / 100.0)?;
    Ok(format!("Ses %{yeni}."))
}

/// İşi görür; uşağın sözü döner (bildirimde ve ayar ekranında yazar). Geri sayım kendi penceresini açar.
pub fn yap(app: &AppHandle, e: &Emir) -> String {
    let soz = is_gor(app, e).unwrap_or_else(|h| format!("Yapamadım: {h}"));
    if !matches!(e, Emir::Guc(..) | Emir::Klip | Emir::Ekran) || soz.starts_with("Yapamadım") {
        let ad = ad(&app.state::<crate::db::Db>());
        crate::overlay::show_toast(app, "usak", &ad, soz.clone());
    }
    super::usak_ses::soyle(app, e, &soz);
    soz
}

fn is_gor(app: &AppHandle, e: &Emir) -> Result<String, String> {
    let simdi = crate::util::now_ms();
    match e {
        Emir::Bekle => Ok("Buyurun, sizi dinliyorum.".into()),
        Emir::Vazgec => {
            let vardi = app.state::<crate::power::Power>().status().is_some();
            crate::power::cancel(app);
            let s = if vardi {
                "Vazgeçtim, bilgisayar açık kalıyor."
            } else {
                "Peki, dokunmuyorum."
            };
            Ok(s.into())
        }
        Emir::Guc(ne, dk) => {
            crate::power::schedule(app, ne, dk.unwrap_or(0.5).max(0.5)).map(|_| {
                format!(
                    "Bilgisayar {}; \u{201c}vazgeç\u{201d} dersen durur",
                    crate::power::label(ne)
                )
            })
        }
        Emir::Kilitle => kilitle().map(|_| "Kapıyı kilitledim.".into()),
        Emir::Ses(n) => seviye(app, |s| s + n),
        Emir::SesSeviye(n) => seviye(app, |_| *n),
        Emir::SesKes(kes) => {
            let r = varsayilan_cikis(app)
                .and_then(|d| app.state::<crate::audio::Audio>().set_mute(d.id, *kes));
            let s = "Sesi kapattım; \u{201c}sesi aç\u{201d} dersen döner.";
            r.map(|_| s.into())
        }
        Emir::Medya(ne) => medya(ne),
        Emir::Mikrofon(ac) => mikrofon(app, *ac),
        Emir::Klip => {
            super::save_clip(app);
            Ok("Klibi aldım.".into())
        }
        Emir::Ekran => {
            crate::screenshot::take(app);
            Ok("Ekran görüntüsünü aldım.".into())
        }
        Emir::OyunModu(ac) => {
            let m = app.state::<crate::gamemode::GameMode>();
            let s = if *ac {
                m.enable(app, "manual", None);
                "Oyun Modu açık. İyi oyunlar."
            } else {
                m.disable(app);
                "Oyun Modu kapalı."
            };
            Ok(s.into())
        }
        Emir::Cizim => {
            crate::window::open_draw(app);
            Ok("Tahta hazır.".into())
        }
        Emir::Not(yazi) if yazi.is_empty() => {
            crate::window::open_quick_note(app);
            Ok("Kâğıt hazır, yazabilirsiniz.".into())
        }
        Emir::Not(yazi) => {
            let mut c = yazi.chars();
            let ilk = c.next().map(|c| match c {
                'i' => 'İ'.to_string(),
                c => c.to_uppercase().to_string(),
            });
            let yazi = ilk.unwrap_or_default() + c.as_str();
            let r = crate::commands::tools::note_save(
                app.clone(),
                app.state(),
                app.state(),
                crate::notes::NoteInput {
                    id: None,
                    title: String::new(),
                    body: yazi.clone(),
                    color: "default".into(),
                    font: "inter".into(),
                    pinned: false,
                },
            );
            r.map(|_| format!("Not aldım: {yazi}"))
        }
        Emir::Sayac(sn, ad) => {
            let (ms, ad_) = ((*sn).clamp(5, 24 * 3600) * 1000, ad.as_str());
            app.state::<crate::timers::Timers>().add(ad_, ms, simdi);
            crate::commands::tools::timers_changed(app);
            let sure = sure_yaz(ms / 1000);
            let s = if ad.is_empty() {
                format!("{sure} saymaya başladım.")
            } else {
                format!("{sure} sonra hatırlatacağım: {ad}")
            };
            Ok(s)
        }
        Emir::Saat => Ok(saat(chrono::Local::now().naive_local())),
        Emir::Hesap(i, s) => Ok(format!("{i} = {s}")),
        Emir::Ara(site, ne) => {
            let q = adreste(ne);
            let u = match *site {
                "youtube" => format!("https://www.youtube.com/results?search_query={q}"),
                "spotify" => format!("https://open.spotify.com/search/{}", q),
                _ => format!("https://www.google.com/search?q={q}"),
            };
            programi_ac(&u).map(|_| format!("Arıyorum: {ne}"))
        }
        Emir::Ac(h) => match acilacak(app, h) {
            None => Ok(format!("\u{201c}{h}\u{201d} diye bir şey bulamadım.")),
            Some((ad, Yer::Sayfa(s))) => {
                crate::window::show_main_at(app, s.into());
                Ok(format!("Buyurun: {ad}."))
            }
            Some((ad, Yer::Oyun(id))) => {
                let r =
                    crate::commands::games::games_launch(app.clone(), app.state(), app.state(), id);
                r.map(|_| format!("{ad} açılıyor. İyi oyunlar."))
            }
            Some((ad, Yer::Program(p))) => programi_ac(&p).map(|_| format!("{ad} açılıyor.")),
        },
        Emir::Kapat(h) => {
            let s = programi_kapat(h).map_or_else(
                || format!("\u{201c}{h}\u{201d} açık görünmüyor."),
                |ad| format!("{ad} kapanıyor."),
            );
            Ok(s)
        }
        Emir::Yardim => {
            crate::window::show_main_at(app, "settings/usak".into());
            Ok("Yapabildiklerimin listesi önünüzde.".into())
        }
        Emir::Soz(s) => Ok(s.to_string()),
        Emir::Anlasilmadi => Ok(
            "Bunu anlayamadım. \u{201c}Neler yapabilirsin\u{201d} derseniz listeyi açarım.".into(),
        ),
    }
}

/// Adres içinde kullanılacak hâli ("hava durumu" → "hava%20durumu").
fn adreste(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn medya(ne: &str) -> Result<String, String> {
    use crate::mediactl::{control, now};
    match ne {
        "next" => control("next").map(|_| "Sıradaki geliyor.".into()),
        "prev" => control("prev").map(|_| "Öncekine döndüm.".into()),
        _ => {
            let caliyor = now().ok_or("Çalan bir şey yok")?.playing;
            // Zaten istenen durumdaysa tersine çevrilmesin.
            if caliyor == (ne == "dur") {
                control("toggle")?;
            }
            Ok(if ne == "dur" {
                "Durdurdum."
            } else {
                "Çalıyor."
            }
            .into())
        }
    }
}

fn mikrofon(app: &AppHandle, ac: bool) -> Result<String, String> {
    use crate::audio::MicOp;
    let audio = app.state::<crate::audio::Audio>();
    // Adım sıfır: durumu değiştirmeden okur.
    if audio.mic(MicOp::Step(0.0))?.muted == ac {
        audio.mic(MicOp::ToggleMute)?;
    }
    let _ = app.emit("audio-changed", ());
    Ok(if ac {
        "Mikrofon açık.".into()
    } else {
        // Kapalı mikrofondan "aç" duyulmaz.
        "Mikrofonu kapattım. Artık sizi duyamam; açmak için Ctrl+Alt+M.".into()
    })
}

#[cfg(windows)]
fn kilitle() -> Result<(), String> {
    unsafe { windows::Win32::System::Shutdown::LockWorkStation() }
        .map_err(|e| e.message().to_string())
}

#[cfg(not(windows))]
fn kilitle() -> Result<(), String> {
    Err("Yalnızca Windows'ta".into())
}

fn sure_yaz(sn: i64) -> String {
    let mut p = Vec::new();
    for (n, ad) in [
        (sn / 3600, "saat"),
        (sn / 60 % 60, "dakika"),
        (sn % 60, "saniye"),
    ] {
        if n > 0 {
            p.push(format!("{n} {ad}"));
        }
    }
    p.join(" ")
}

fn saat(t: chrono::NaiveDateTime) -> String {
    use chrono::{Datelike, Timelike};
    const GUN: [&str; 7] = [
        "Pazartesi",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
    ];
    const AY: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    format!(
        "Saat {:02}:{:02}, {} {} {}.",
        t.hour(),
        t.minute(),
        t.day(),
        AY[t.month0() as usize],
        GUN[t.weekday().num_days_from_monday() as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Option<Emir> {
        coz(s, "Edgar", false, false)
    }

    #[test]
    fn tusla_yalniz_seslenince() {
        let t = |s: &str| tusla(s, "Edgar", false, false);
        assert_eq!(t("Edgar, çizim tahtası."), Some(Emir::Cizim));
        assert_eq!(t("Hey Edgar sesi kıs"), Some(Emir::Ses(-10)));
        assert_eq!(
            t("Ed Gar, bilgisayarı kapat."),
            Some(Emir::Guc("shutdown", None))
        );
        assert_eq!(t("Edgar."), Some(Emir::Bekle));
        assert!(matches!(
            t("Edgar, not al, yarın sabah dokuzda okulda toplantı var, giderken de fotokopileri ve kalemleri yanıma alacağım"),
            Some(Emir::Not(_))
        ));
        // Bunlar yazılır: ad ortada, bilinmeyen iş, sohbet, uzun mesaj, adsız söz.
        for s in [
            "Bilgisayarı kapat Edgar",
            "Dün Edgar bilgisayarı kapattı",
            "Edgar, bugün hava nasıl olacak?",
            "Edgar, nasılsın?",
            "Edgar dün akşam bana uğradı, oturduk konuştuk, giderken de bilgisayarı kapatmayı unutmuş yine her zamanki gibi",
            "Çizim tahtası",
            "Hesapla yirmi artı yirmi",
            "",
        ] {
            assert_eq!(t(s), None, "{s}");
        }
        assert_eq!(
            tusla("Sesi kıs.", "Edgar", true, false),
            Some(Emir::Ses(-10))
        );
        assert_eq!(tusla("Yarın gelirim.", "Edgar", true, false), None);
        assert_eq!(tusla("Vazgeç.", "Edgar", false, true), Some(Emir::Vazgec));
        assert_eq!(
            tusla(
                "Randevuyu iptal ettim, haftaya gidiyorum.",
                "Edgar",
                false,
                true
            ),
            None
        );
    }

    #[test]
    fn adi_soylenmeden_is_yapilmaz() {
        for s in [
            "bilgisayarı kapat",
            "vazgeç",
            "eğer kapatırsan sesi kıs",
            "sesi kapat ya",
            "",
        ] {
            assert_eq!(c(s), None, "{s}");
        }
        assert_eq!(c("Dün Edgar diye bir film izledim"), None);
        assert_eq!(c("Edgar."), Some(Emir::Bekle));
        // Whisper'a verilen ipucu gürültüde aynen yazılırsa hiçbir iş yapılmaz.
        let ipucu = "Edgar. Bilgisayar, müzik, ses, mikrofon, klip, sayaç, YouTube.";
        assert_eq!(c(ipucu), Some(Emir::Anlasilmadi));
        assert_eq!(coz("Sesi kıs.", "Edgar", true, false), Some(Emir::Ses(-10)));
        assert_eq!(coz("Vazgeç!", "Edgar", false, true), Some(Emir::Vazgec));
        assert_eq!(
            coz("Uşak, saat kaç?", "Uşak", false, false),
            Some(Emir::Saat)
        );
        assert_eq!(coz("Ufak, saat kaç?", "Uşak", false, false), None);
    }

    #[test]
    fn guc() {
        for s in [
            "Edgar, bilgisayarı kapat.",
            "Etgar bilgisayarı kapatır mısın?",
            "Ed gar, bilgisayarımı kapat",
            "Bilgisayarı kapat Edgar!",
        ] {
            assert_eq!(c(s), Some(Emir::Guc("shutdown", None)), "{s}");
        }
        assert_eq!(
            c("Edgar, yarım saat sonra bilgisayarı kapat"),
            Some(Emir::Guc("shutdown", Some(30.0)))
        );
        assert_eq!(
            c("Edgar bir buçuk saat sonra kapat"),
            Some(Emir::Guc("shutdown", Some(90.0)))
        );
        assert_eq!(
            c("Edgar, bilgisayarı yeniden başlat."),
            Some(Emir::Guc("restart", None))
        );
        assert_eq!(c("Edgar, bilgisayarı uyut"), Some(Emir::Guc("sleep", None)));
        assert_eq!(c("Edgar, bilgisayarı kilitle"), Some(Emir::Kilitle));
        assert_eq!(c("Edgar, bilgisayarı kapatma"), Some(Emir::Vazgec));
        // Bilgisayar sözü geçse de ses ses, müzik müziktir.
        assert_eq!(
            c("Edgar, bilgisayarın sesini kapat"),
            Some(Emir::SesKes(true))
        );
        assert_eq!(c("Edgar, şarkıyı yeniden başlat"), Some(Emir::Medya("cal")));
        assert_eq!(
            c("Edgar, 10 dakika sonra müziği kapat"),
            Some(Emir::Anlasilmadi)
        );
    }

    #[test]
    fn ses_ve_muzik() {
        assert_eq!(c("Edgar, sesi aç"), Some(Emir::Ses(10)));
        assert_eq!(c("Edgar, sesi 20 kıs"), Some(Emir::Ses(-20)));
        assert_eq!(c("Edgar, sesi %30'a düşür"), Some(Emir::SesSeviye(30)));
        assert_eq!(
            c("Edgar sesi yüzde elliye getir"),
            Some(Emir::SesSeviye(50))
        );
        assert_eq!(c("Edgar, sesi sonuna kadar aç"), Some(Emir::SesSeviye(100)));
        assert_eq!(c("Edgar, müziği durdur"), Some(Emir::Medya("dur")));
        assert_eq!(c("Edgar, sonraki şarkı"), Some(Emir::Medya("next")));
        assert_eq!(c("Edgar, müziği aç"), Some(Emir::Medya("cal")));
        assert_eq!(c("Edgar, mikrofonu kapat"), Some(Emir::Mikrofon(false)));
    }

    #[test]
    fn ajanda_ve_arama() {
        assert_eq!(
            c("Edgar, not al: Yarın süt alınacak."),
            Some(Emir::Not("Yarın süt alınacak".into()))
        );
        assert_eq!(
            c("Edgar, şunu not al, ışığı kapat"),
            Some(Emir::Not("ışığı kapat".into()))
        );
        assert_eq!(c("Edgar not al"), Some(Emir::Not(String::new())));
        assert_eq!(
            c("Edgar, on dakika sonra çayı hatırlat"),
            Some(Emir::Sayac(600, "çayı".into()))
        );
        assert_eq!(
            c("Edgar, 5 dakikalık sayaç kur"),
            Some(Emir::Sayac(300, String::new()))
        );
        assert_eq!(
            c("Edgar, YouTube'da lofi müzik ara"),
            Some(Emir::Ara("youtube", "lofi müzik".into()))
        );
        assert_eq!(
            c("Edgar, Google'da hava durumu ara"),
            Some(Emir::Ara("google", "hava durumu".into()))
        );
        assert_eq!(c("Edgar, YouTube'u aç"), Some(Emir::Ac("youtube u".into())));
        assert_eq!(c("Edgar, klip al"), Some(Emir::Klip));
        assert_eq!(
            c("Edgar, kliplerimi aç"),
            Some(Emir::Ac("kliplerimi".into()))
        );
        assert_eq!(c("Edgar, ekran görüntüsü al"), Some(Emir::Ekran));
        assert_eq!(c("Edgar, oyun modunu kapat"), Some(Emir::OyunModu(false)));
        assert_eq!(
            c("Edgar, 12 çarpı 4 kaç eder?"),
            Some(Emir::Hesap("12 × 4".into(), "48".into()))
        );
        assert_eq!(c("Edgar, neler yapabilirsin?"), Some(Emir::Yardim));
        assert!(matches!(c("Edgar, teşekkür ederim"), Some(Emir::Soz(_))));
        assert_eq!(c("Edgar, mavi balık"), Some(Emir::Anlasilmadi));
    }

    #[test]
    fn dogru_program_secilir() {
        let a: Vec<(String, u8)> = [
            "Klipler",
            "Notlar",
            "Oyunlar",
            "Counter-Strike 2",
            "VALORANT",
            "Google Chrome",
            "Visual Studio",
            "Visual Studio Code",
            "Not Defteri",
            "Discord",
            "Steam",
        ]
        .iter()
        .map(|s| (s.to_string(), 0))
        .collect();
        for (soz, ad) in [
            ("kliplerimi", Some("Klipler")),
            ("valorant i", Some("VALORANT")),
            ("valoranti", Some("VALORANT")),
            ("counter strike i", Some("Counter-Strike 2")),
            ("chrome u", Some("Google Chrome")),
            ("visual studio code u", Some("Visual Studio Code")),
            ("visual studio yu", Some("Visual Studio")),
            ("not defterini", Some("Not Defteri")),
            ("discordu", Some("Discord")),
            ("perdeyi", None),
        ] {
            assert_eq!(sec(soz, &a).map(|x| x.0.as_str()), ad, "{soz}");
        }
    }

    #[test]
    fn soyler() {
        assert_eq!(sure_yaz(5400), "1 saat 30 dakika");
        let t = chrono::NaiveDate::from_ymd_opt(2026, 12, 26)
            .and_then(|d| d.and_hms_opt(9, 5, 0))
            .unwrap();
        assert_eq!(saat(t), "Saat 09:05, 26 Aralık Cumartesi.");
    }
}
