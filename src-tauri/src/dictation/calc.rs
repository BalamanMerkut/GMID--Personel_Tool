// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sesli hesap makinesi (tuşsuz dinleyici, bkz. replay::voice): "hesapla …" diye başlayan söz hesaplanır ve
//! sonuç sağ altta bildirim olarak gösterilir. "hesapla yirmi artı yirmi", "hesapla 120'yi 4'e böl",
//! "hesapla 250'nin yüzde 18'i", "hesapla 3 virgül 5 çarpı 2" gibi.
//! Geri kalan söz tam bir işlem değilse hiçbir şey yapılmaz.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Num(f64),
    Op(char), // + - * / ^ %
    Open,
    Close,
    Sqrt,
}

/// Tetikleyiciyle başlayıp tamamı hesaplanabiliyorsa (ifade, sonuç) döner.
pub fn command(text: &str) -> Option<(String, String)> {
    let low = lower(text);
    let rest = ["hesaplar mısın", "hesap makinesi", "hesapla", "hesap"]
        .iter()
        .find_map(|t| low.trim_start().strip_prefix(t))?;
    // "hesaplasana" gibi başka bir sözcüğün devamı olmasın.
    if rest.chars().next().is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    let rest = rest.trim_start_matches([',', ':', ';', '.', ' ']);
    let toks = tokens(rest)?;
    let value = Parser { t: &toks, i: 0 }.run()?;
    if !value.is_finite() {
        return None;
    }
    Some((show_expr(&toks), fmt(value)))
}

fn lower(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'I' => 'ı',
            'İ' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        })
        .collect()
}

fn word_value(w: &str) -> Option<(f64, u8)> {
    // (değer, tür): 0 birler/onlar, 1 yüz, 2 bin ve üstü
    Some(match w {
        "sıfır" => (0.0, 0),
        "bir" => (1.0, 0),
        "iki" => (2.0, 0),
        "üç" => (3.0, 0),
        "dört" => (4.0, 0),
        "beş" => (5.0, 0),
        "altı" => (6.0, 0),
        "yedi" => (7.0, 0),
        "sekiz" => (8.0, 0),
        "dokuz" => (9.0, 0),
        "on" => (10.0, 0),
        "yirmi" => (20.0, 0),
        "otuz" => (30.0, 0),
        "kırk" => (40.0, 0),
        "elli" => (50.0, 0),
        "altmış" => (60.0, 0),
        "yetmiş" => (70.0, 0),
        "seksen" => (80.0, 0),
        "doksan" => (90.0, 0),
        "yüz" => (100.0, 1),
        "bin" => (1e3, 2),
        "milyon" => (1e6, 2),
        "milyar" => (1e9, 2),
        _ => return None,
    })
}

/// Sözcüğün sonundaki hâl ekini atar: "20'yi", "yirmiyi", "beşe", "yüzün" → kök.
fn number_word(w: &str) -> Option<(f64, u8)> {
    if let Some(v) = word_value(w) {
        return Some(v);
    }
    let chars: Vec<char> = w.chars().collect();
    (1..chars.len().min(5))
        .map(|k| chars[..chars.len() - k].iter().collect::<String>())
        .find_map(|root| {
            // "dörde", "dördü": ek alınca t → d yumuşar.
            word_value(&root)
                .or_else(|| word_value(&root.strip_suffix('d').map(|r| format!("{r}t"))?))
        })
}

/// Rakamla yazılmış sayı: "1.250", "3,5", "20'yi".
fn digits(w: &str) -> Option<f64> {
    let core: String = w.split('\'').next()?.to_string();
    let core = core.trim_end_matches(|c: char| c.is_alphabetic());
    if core.is_empty() || !core.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // Türkçede nokta binlik, virgül ondalık ayırıcı. "1.250" → 1250; "2.5" (tek nokta, 3 hane değil) → 2,5.
    let parts: Vec<&str> = core.split('.').collect();
    let s = if parts.len() > 1 && parts[1..].iter().all(|p| p.len() == 3 || p.contains(',')) {
        core.replace('.', "").replace(',', ".")
    } else {
        core.replace(',', ".")
    };
    s.parse().ok()
}

fn tokens(s: &str) -> Option<Vec<Tok>> {
    // İşaretleri sözcüklerden ayır; "20+20", "(3+2)x4" gibi bitişik yazımlar da olur.
    let mut spaced = String::new();
    for c in s.chars() {
        match c {
            '+' | '-' | '*' | '/' | '×' | '÷' | '(' | ')' | '=' | '^' | '%' | '?' | '!' | ':' => {
                spaced.push(' ');
                spaced.push(c);
                spaced.push(' ');
            }
            ',' | '.' => spaced.push(c),
            c if c.is_alphanumeric() || c == '\'' || c == '’' => {
                spaced.push(if c == '’' { '\'' } else { c })
            }
            _ => spaced.push(' '),
        }
    }
    let words: Vec<String> = spaced
        .split_whitespace()
        .map(|w| w.trim_matches(|c| c == ',' || c == '.').to_string())
        .filter(|w| !w.is_empty())
        .collect();

    let mut out: Vec<Tok> = Vec::new();
    let mut verb: Option<char> = None;
    // Sözle söylenen sayının birikimi: "iki bin beş yüz yirmi" → 2520.
    let (mut total, mut cur, mut open_num) = (0.0f64, 0.0f64, false);
    let mut decimal_next = false;
    let flush = |out: &mut Vec<Tok>, total: &mut f64, cur: &mut f64, open: &mut bool| {
        if *open {
            out.push(Tok::Num(*total + *cur));
            *total = 0.0;
            *cur = 0.0;
            *open = false;
        }
    };
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        let next = words.get(i + 1).map(String::as_str);
        if let Some((v, kind)) = number_word(w).filter(|_| w != "yüzde" && digits(w).is_none()) {
            match kind {
                0 => cur += v,
                1 => cur = if cur == 0.0 { 1.0 } else { cur } * v,
                _ => {
                    total += if cur == 0.0 { 1.0 } else { cur } * v;
                    cur = 0.0;
                }
            }
            open_num = true;
            // Ek almış sayı ("kırkı", "dörde") sayının bittiğini gösterir: "kırkı dörde" 44 değil, 40 ve 4.
            if word_value(w).is_none() {
                flush(&mut out, &mut total, &mut cur, &mut open_num);
            }
            i += 1;
            continue;
        }
        flush(&mut out, &mut total, &mut cur, &mut open_num);
        if let Some(v) = digits(w) {
            out.push(Tok::Num(v));
        } else {
            match w {
                "+" | "artı" | "arti" | "topla" | "toplam" | "ekle" | "toplarsak" | "eklersek" => {
                    op(&mut out, &mut verb, w, '+')?
                }
                "-" | "eksi" | "çıkar" | "çıkarırsak" | "çıkarılırsa" => {
                    op(&mut out, &mut verb, w, '-')?
                }
                "*" | "×" | "x" | "çarpı" | "kere" | "defa" | "çarp" | "çarparsak"
                | "çarpılırsa" => op(&mut out, &mut verb, w, '*')?,
                "/" | "÷" | ":" | "bölü" | "bölüm" | "böl" | "bölersek" | "bölünürse"
                | "bölününce" => op(&mut out, &mut verb, w, '/')?,
                "^" | "üssü" | "üzeri" | "kuvveti" => out.push(Tok::Op('^')),
                "kare" | "karesi" if !matches!(next, Some("kök" | "kökü")) => {
                    out.push(Tok::Op('^'));
                    out.push(Tok::Num(2.0));
                }
                "küpü" => {
                    out.push(Tok::Op('^'));
                    out.push(Tok::Num(3.0));
                }
                "karekök" | "karekökü" | "kök" | "kökü" => {
                    // "karekök 16" ya da "16'nın karekökü"
                    if matches!(out.last(), Some(Tok::Num(_) | Tok::Close)) {
                        let at = last_operand_start(&out)?;
                        out.insert(at, Tok::Sqrt);
                    } else {
                        out.push(Tok::Sqrt);
                    }
                }
                "yüzde" | "%" => out.push(Tok::Op('%')),
                // "100'ün yüzde 20 fazlası" → 120, "yüzde 20 indirimli" → 80
                "fazlası" | "fazla" | "zamlı" | "fazlasını" => out.push(Tok::Op('u')),
                "eksiği" | "eksik" | "indirimli" | "indirimlisi" | "eksiğini" => {
                    out.push(Tok::Op('d'))
                }
                "(" | ")" => out.push(if w == "(" { Tok::Open } else { Tok::Close }),
                "parantez" => {
                    match next {
                        Some("aç") => out.push(Tok::Open),
                        Some("kapat" | "kapa") => out.push(Tok::Close),
                        _ => return None,
                    }
                    i += 1;
                }
                "virgül" => decimal_next = true,
                // Dolgu sözcükleri
                "kaç" | "eder" | "yapar" | "eşittir" | "=" | "?" | "!" | "ne" | "bana"
                | "lütfen" | "ile" | "ve" | "sonuç" | "sonucu" | "mısın" | "misin" | "bunu"
                | "şunu" | "kare" | "karesi" | "kaçtır" | "kaçtı" | "kaçı" | "nedir" | "olur"
                | "eşit" | "eşittir?" | "sayısının" | "sayının" | "sayısı" | "sayı"
                | "sayısını" | "değeri" | "nedir?" | "bulur" | "musun" | "acaba" | "peki"
                | "şimdi" => {}
                _ => return None,
            }
        }
        i += 1;
        // "üç virgül beş" → 3,5: virgülden sonraki sayıyı ondalık yap.
        if decimal_next && w == "virgül" {
            let Some(Tok::Num(int)) = out.pop() else {
                return None;
            };
            let mut j = i;
            let (mut t2, mut c2, mut any) = (0.0, 0.0, false);
            let mut frac_digits = String::new();
            while let Some(nw) = words.get(j) {
                if digits(nw).is_some() {
                    frac_digits = nw.split('\'').next().unwrap_or("").to_string();
                    any = true;
                    j += 1;
                    break;
                }
                match number_word(nw) {
                    Some((v, 0)) => {
                        c2 += v;
                        any = true;
                    }
                    Some((v, 1)) => {
                        c2 = if c2 == 0.0 { 1.0 } else { c2 } * v;
                        any = true;
                    }
                    Some((v, _)) => {
                        t2 += if c2 == 0.0 { 1.0 } else { c2 } * v;
                        c2 = 0.0;
                        any = true;
                    }
                    None => break,
                }
                j += 1;
            }
            if !any {
                return None;
            }
            let frac = if frac_digits.is_empty() {
                format!("{}", (t2 + c2) as u64)
            } else {
                frac_digits
            };
            out.push(Tok::Num(
                format!("{}.{frac}", int.trunc() as i64).parse().ok()?,
            ));
            decimal_next = false;
            i = j;
        }
    }
    flush(&mut out, &mut total, &mut cur, &mut open_num);

    // "X'in yüzde Y'si" → X * Y / 100; "yüzde Y" tek başına → Y / 100.
    let mut fixed: Vec<Tok> = Vec::new();
    let mut k = 0;
    while k < out.len() {
        if out[k] == Tok::Op('%') {
            let Some(Tok::Num(y)) = out.get(k + 1).copied() else {
                return None;
            };
            // "yüzde 20 fazlası / indirimli" → × 1,2 / × 0,8
            if let Some(Tok::Op(m @ ('u' | 'd'))) = out.get(k + 2).copied() {
                if !matches!(fixed.last(), Some(Tok::Num(_) | Tok::Close)) {
                    return None;
                }
                fixed.push(Tok::Op('*'));
                fixed.push(Tok::Num(if m == 'u' {
                    1.0 + y / 100.0
                } else {
                    1.0 - y / 100.0
                }));
                k += 3;
                continue;
            }
            // "100 artı yüzde 20" → 100 + 100 × 0,2 (hesap makinesindeki gibi)
            if let [.., Tok::Num(x), Tok::Op('+' | '-')] = fixed[..] {
                fixed.push(Tok::Num(x * y / 100.0));
                k += 2;
                continue;
            }
            if matches!(fixed.last(), Some(Tok::Num(_) | Tok::Close)) {
                fixed.push(Tok::Op('*'));
            }
            fixed.push(Tok::Num(y / 100.0));
            k += 2;
            continue;
        }
        fixed.push(out[k]);
        k += 1;
    }
    let mut out = fixed;

    // Fiil sonda ("120'yi 4'e böl", "5 ile 3'ü çarp"): işaret yoksa sayıların arasına koy.
    if let Some(v) = verb {
        let nums = out.iter().filter(|t| matches!(t, Tok::Num(_))).count();
        let ops = out.iter().filter(|t| matches!(t, Tok::Op(_))).count();
        if ops == 0 && nums >= 2 {
            let mut joined = Vec::new();
            for t in out {
                if matches!(t, Tok::Num(_)) && !joined.is_empty() {
                    joined.push(Tok::Op(v));
                }
                joined.push(t);
            }
            out = joined;
        }
    }
    if !out.iter().any(|t| matches!(t, Tok::Op(_) | Tok::Sqrt)) {
        return None;
    }
    Some(out)
}

/// Bir işaret ya da sondaki fiil. "çarp", "böl", "topla" sonda geldiğinde fiildir; ortada işarettir.
fn op(out: &mut Vec<Tok>, verb: &mut Option<char>, w: &str, c: char) -> Option<()> {
    let is_verb = matches!(w, "topla" | "toplam" | "ekle" | "çıkar" | "çarp" | "böl");
    if is_verb && out.iter().filter(|t| matches!(t, Tok::Num(_))).count() >= 2 {
        *verb = Some(c);
    } else {
        out.push(Tok::Op(c));
    }
    Some(())
}

fn last_operand_start(out: &[Tok]) -> Option<usize> {
    match out.last()? {
        Tok::Num(_) => Some(out.len() - 1),
        Tok::Close => {
            let mut depth = 0;
            for (i, t) in out.iter().enumerate().rev() {
                match t {
                    Tok::Close => depth += 1,
                    Tok::Open => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        _ => None,
    }
}

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
}

impl Parser<'_> {
    fn run(mut self) -> Option<f64> {
        let v = self.sum()?;
        // Kapatılmamış parantez kalabilir; fazladan kapanış ya da artık sözcük olmamalı.
        (self.i == self.t.len()).then_some(v)
    }
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        while let Some(Tok::Op(c @ ('+' | '-'))) = self.peek() {
            self.i += 1;
            let r = self.product()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            match self.peek() {
                Some(Tok::Op(c @ ('*' | '/'))) => {
                    self.i += 1;
                    let r = self.power()?;
                    v = if c == '*' { v * r } else { v / r };
                }
                // "2 (3+4)" → çarpım
                Some(Tok::Open | Tok::Sqrt) => v *= self.power()?,
                _ => return Some(v),
            }
        }
    }
    fn power(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.i += 1;
            return Some(b.powf(self.power()?));
        }
        Some(b)
    }
    fn unary(&mut self) -> Option<f64> {
        match self.peek()? {
            Tok::Op('-') => {
                self.i += 1;
                Some(-self.unary()?)
            }
            Tok::Op('+') => {
                self.i += 1;
                self.unary()
            }
            Tok::Sqrt => {
                self.i += 1;
                let v = self.unary()?;
                (v >= 0.0).then(|| v.sqrt())
            }
            _ => self.atom(),
        }
    }
    fn atom(&mut self) -> Option<f64> {
        match self.peek()? {
            Tok::Num(v) => {
                self.i += 1;
                Some(v)
            }
            Tok::Open => {
                self.i += 1;
                let v = self.sum()?;
                if self.peek() == Some(Tok::Close) {
                    self.i += 1;
                }
                Some(v)
            }
            _ => None,
        }
    }
}

fn show_expr(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match t {
            Tok::Num(v) => s.push_str(&fmt(*v)),
            Tok::Op('*') => s.push_str(" × "),
            Tok::Op('/') => s.push_str(" ÷ "),
            Tok::Op('^') => s.push('^'),
            Tok::Op(c) => {
                s.push(' ');
                s.push(*c);
                s.push(' ');
            }
            Tok::Open => s.push('('),
            Tok::Close => s.push(')'),
            Tok::Sqrt => s.push('√'),
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Türkçe biçim: binlik nokta, ondalık virgül, en çok 6 ondalık.
fn fmt(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    let r = (v * 1e6).round() / 1e6;
    let neg = r < 0.0;
    let s = format!("{:.6}", r.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = frac.trim_end_matches('0');
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(c);
    }
    format!(
        "{}{}{}",
        if neg { "-" } else { "" },
        grouped,
        if frac.is_empty() {
            String::new()
        } else {
            format!(",{frac}")
        }
    )
}

#[cfg(test)]
mod tests {
    use super::command;

    fn res(s: &str) -> Option<String> {
        command(s).map(|(_, r)| r)
    }

    #[test]
    fn spoken_and_written_math() {
        assert_eq!(res("Hesapla 20 + 20").as_deref(), Some("40"));
        assert_eq!(res("hesapla, yirmi artı yirmi.").as_deref(), Some("40"));
        assert_eq!(res("Hesapla 20+20=").as_deref(), Some("40"));
        assert_eq!(
            res("hesapla iki bin beş yüz eksi yüz yirmi").as_deref(),
            Some("2.380")
        );
        assert_eq!(res("Hesapla 120'yi 4'e böl").as_deref(), Some("30"));
        assert_eq!(res("hesapla beş ile üçü çarp").as_deref(), Some("15"));
        assert_eq!(res("Hesapla 250'nin yüzde 18'i").as_deref(), Some("45"));
        assert_eq!(res("hesapla üç virgül beş çarpı iki").as_deref(), Some("7"));
        assert_eq!(res("Hesapla 3,5 x 2").as_deref(), Some("7"));
        assert_eq!(res("Hesapla 1.250 + 750").as_deref(), Some("2.000"));
        assert_eq!(res("hesapla 2 artı 3 çarpı 4").as_deref(), Some("14"));
        assert_eq!(
            res("hesapla parantez aç 2 artı 3 parantez kapat çarpı 4").as_deref(),
            Some("20")
        );
        assert_eq!(res("hesapla 10 bölü 3").as_deref(), Some("3,333333"));
        assert_eq!(res("hesapla karekök 144").as_deref(), Some("12"));
        assert_eq!(res("hesapla 7'nin karesi").as_deref(), Some("49"));
        assert_eq!(res("Hesapla 100 eksi 250").as_deref(), Some("-150"));
        assert_eq!(res("hesapla kırkı dörde böl").as_deref(), Some("10"));
        assert_eq!(res("hesapla 100 bölü 100").as_deref(), Some("1"));
        assert_eq!(res("hesapla 100 / 100").as_deref(), Some("1"));
        assert_eq!(
            res("Hesapla 100 sayısının %20'si kaçtır?").as_deref(),
            Some("20")
        );
        assert_eq!(
            res("hesapla yüz sayısının yüzde yirmisi kaçtır").as_deref(),
            Some("20")
        );
        assert_eq!(
            res("Hesapla 100'ün yüzde 20'si nedir").as_deref(),
            Some("20")
        );
        assert_eq!(
            res("hesapla 100'ün yüzde 20 fazlası").as_deref(),
            Some("120")
        );
        assert_eq!(
            res("hesapla 100'ün yüzde 20 indirimlisi").as_deref(),
            Some("80")
        );
        assert_eq!(res("hesapla 100 artı yüzde 20").as_deref(), Some("120"));
        assert_eq!(res("hesapla 50 eksi %10").as_deref(), Some("45"));
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        assert_eq!(command("Hesapla bakalım ne kadar tutuyor"), None);
        assert_eq!(command("hesap ödendi mi"), None);
        assert_eq!(command("Bugün 20 + 20 yaptım"), None);
        assert_eq!(command("hesaplasana şunu"), None);
        assert_eq!(command("hesapla 20"), None);
    }
}
