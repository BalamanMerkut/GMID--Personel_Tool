// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Özel adlara Türkçe hâl eki: "Rıfat'a", "İki'ye", "Ömer'de", "Mert'te".

/// Addaki son ünlü ve son harf (rakamla biten adda okunuşunun son hecesi).
fn son(ad: &str) -> (char, char) {
    let mut unlu = 'e';
    let mut harf = 'n';
    for c in ad.chars() {
        let c = match c {
            'I' => 'ı',
            'İ' => 'i',
            _ => c.to_lowercase().next().unwrap_or(c),
        };
        match c {
            'a' | 'e' | 'ı' | 'i' | 'o' | 'ö' | 'u' | 'ü' => (unlu, harf) = (c, c),
            '0' => (unlu, harf) = ('ı', 'r'),
            '1' => (unlu, harf) = ('i', 'r'),
            '2' | '7' => (unlu, harf) = ('i', 'i'),
            '3' => (unlu, harf) = ('ü', 'ç'),
            '4' => (unlu, harf) = ('ö', 't'),
            '5' => (unlu, harf) = ('e', 'ş'),
            '6' => (unlu, harf) = ('ı', 'ı'),
            '8' => (unlu, harf) = ('i', 'z'),
            '9' => (unlu, harf) = ('u', 'z'),
            _ if c.is_alphabetic() => harf = c,
            _ => {}
        }
    }
    (unlu, harf)
}

fn kalin(c: char) -> bool {
    matches!(c, 'a' | 'ı' | 'o' | 'u')
}

/// Yönelme: "Rıfat'a", "İki'ye".
pub fn yonelme(ad: &str) -> String {
    let (unlu, harf) = son(ad);
    let e = if kalin(unlu) { 'a' } else { 'e' };
    if unlu == harf {
        format!("{ad}'y{e}")
    } else {
        format!("{ad}'{e}")
    }
}

/// Bulunma: "Ömer'de", "Mert'te".
pub fn bulunma(ad: &str) -> String {
    let (unlu, harf) = son(ad);
    let d = if "fstkçşhp".contains(harf) {
        't'
    } else {
        'd'
    };
    format!("{ad}'{d}{}", if kalin(unlu) { 'a' } else { 'e' })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ekler() {
        for (ad, y, b) in [
            ("Kâhya Rıfat", "'a", "'ta"),
            ("Deneme İki", "'ye", "'de"),
            ("Paşa Ömer", "'e", "'de"),
            ("Göreme", "'ye", "'de"),
            ("Moda", "'ya", "'da"),
            ("ZORO", "'ya", "'da"),
            ("Mert", "'e", "'te"),
            ("Can01", "'e", "'de"),
            ("Ali6", "'ya", "'da"),
            ("Kaan4", "'e", "'te"),
            ("xK", "'e", "'te"),
            ("🎮", "'e", "'de"),
        ] {
            assert_eq!(yonelme(ad), format!("{ad}{y}"));
            assert_eq!(bulunma(ad), format!("{ad}{b}"));
        }
    }
}
