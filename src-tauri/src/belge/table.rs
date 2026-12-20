// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sayfadaki yazı parçalarından (PDF'in harfleri ya da OCR'ın sözcükleri) tablo çıkarır: satırlar dikey
//! konuma göre, sütunlar çok parçalı satırlardaki ortak boşluklara göre bulunur. Sayılar Excel'de sayı olsun
//! diye belgenin ondalık işaretine (virgül/nokta) göre çevrilir.

/// Sol üst köşe, aşağı doğru artan y. Birim önemsiz (PDF noktası ya da piksel).
#[derive(Clone, Debug)]
pub struct Piece {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub t: String,
}

/// Bir satırdaki yakın parçaların birleşimi (bir hücre adayı).
#[derive(Clone, Debug)]
struct Phrase {
    x0: f32,
    x1: f32,
    t: String,
}

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 10.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// Parçaları satır satır, satır içinde hücre hücre gruplar.
pub fn grid(pieces: &[Piece]) -> Vec<Vec<String>> {
    let items: Vec<&Piece> = pieces
        .iter()
        .filter(|p| !p.t.trim().is_empty() && p.h > 0.0)
        .collect();
    if items.is_empty() {
        return vec![];
    }
    let hm = median(items.iter().map(|p| p.h).collect()).max(1.0);
    // 1) Satırlar: dikey ortaya göre.
    let mut sorted = items.clone();
    sorted.sort_by(|a, b| (a.y + a.h / 2.0).total_cmp(&(b.y + b.h / 2.0)));
    let mut rows: Vec<Vec<&Piece>> = vec![];
    let mut mid = f32::MIN;
    for p in sorted {
        let c = p.y + p.h / 2.0;
        match rows.last_mut() {
            Some(r) if (c - mid).abs() <= hm * 0.55 => {
                r.push(p);
                mid = (mid * (r.len() - 1) as f32 + c) / r.len() as f32;
            }
            _ => {
                rows.push(vec![p]);
                mid = c;
            }
        }
    }
    // 2) Satır içinde yakın parçalar tek ifade (hücre adayı) olur.
    let phrased: Vec<Vec<Phrase>> = rows
        .into_iter()
        .map(|mut r| {
            r.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut out: Vec<Phrase> = vec![];
            for p in r {
                match out.last_mut() {
                    Some(l) if p.x - l.x1 < hm * 0.8 => {
                        if p.x - l.x1 > hm * 0.12 && !l.t.ends_with(' ') && !p.t.starts_with(' ') {
                            l.t.push(' ');
                        }
                        l.t.push_str(&p.t);
                        l.x1 = l.x1.max(p.x + p.w);
                    }
                    _ => out.push(Phrase {
                        x0: p.x,
                        x1: p.x + p.w,
                        t: p.t.clone(),
                    }),
                }
            }
            for ph in &mut out {
                ph.t = ph.t.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            out
        })
        .collect();
    // 3) Sütun sınırları: birden çok hücreli satırlarda hiç yazı düşmeyen dikey boşluklar.
    let multi: Vec<&Vec<Phrase>> = phrased.iter().filter(|r| r.len() >= 2).collect();
    let mut cuts: Vec<f32> = vec![];
    if !multi.is_empty() {
        let lo = multi
            .iter()
            .flat_map(|r| r.iter().map(|p| p.x0))
            .fold(f32::MAX, f32::min);
        let hi = multi
            .iter()
            .flat_map(|r| r.iter().map(|p| p.x1))
            .fold(f32::MIN, f32::max);
        let bin = (hm / 4.0).max(0.5);
        let n = (((hi - lo) / bin).ceil() as usize).clamp(1, 20_000);
        let mut cover = vec![0u32; n + 1];
        for r in &multi {
            for p in r.iter() {
                let a = ((p.x0 - lo) / bin).floor().max(0.0) as usize;
                let b = (((p.x1 - lo) / bin).ceil() as usize).min(n);
                for c in cover.iter_mut().take(b).skip(a) {
                    *c += 1;
                }
            }
        }
        // Az sayıda satırın taştığı boşluk da sınır sayılır (başlık bir iki sütuna yayılabilir).
        let allow = (multi.len() as u32) / 12;
        let min_gap = ((hm * 0.6) / bin).ceil() as usize;
        let mut i = 0;
        while i <= n {
            if cover[i] <= allow {
                let s = i;
                while i <= n && cover[i] <= allow {
                    i += 1;
                }
                if s > 0 && i <= n && i - s >= min_gap {
                    cuts.push(lo + (s + i) as f32 / 2.0 * bin);
                }
            } else {
                i += 1;
            }
        }
    }
    let cols = cuts.len() + 1;
    let mut out: Vec<Vec<String>> = phrased
        .into_iter()
        .map(|r| {
            let mut cells = vec![String::new(); cols];
            for p in r {
                let c = (p.x0 + p.x1) / 2.0;
                let k = cuts.iter().filter(|x| **x < c).count();
                if !cells[k].is_empty() {
                    cells[k].push(' ');
                }
                cells[k].push_str(&p.t);
            }
            cells
        })
        .collect();
    // Hiç dolu olmayan sütunlar atılır.
    let used: Vec<bool> = (0..cols)
        .map(|k| out.iter().any(|r| !r[k].is_empty()))
        .collect();
    for r in &mut out {
        let mut k = 0;
        r.retain(|_| {
            k += 1;
            used[k - 1]
        });
    }
    out
}

/// Belgede ondalık işaret virgül mü ("1.234,56", Türkçe) yoksa nokta mı ("1,234.56").
pub fn decimal_comma(rows: &[Vec<String>]) -> bool {
    let (mut comma, mut dot) = (0, 0);
    for c in rows.iter().flatten() {
        let t = strip_money(c);
        let b = t.as_bytes();
        let n = b.len();
        for k in [2usize, 3] {
            if n > k
                && b[..n - k]
                    .iter()
                    .all(|x| x.is_ascii_digit() || *x == b'.' || *x == b',' || *x == b'-')
                && b[n - k + 1..].iter().all(u8::is_ascii_digit)
                && b[n - k - 1].is_ascii_digit()
            {
                match b[n - k] {
                    b',' => comma += 1,
                    b'.' => dot += 1,
                    _ => {}
                }
            }
        }
    }
    comma >= dot
}

fn strip_money(s: &str) -> &str {
    let mut t = s.trim();
    for sym in ["₺", "$", "€", "£", "TL", "TRY", "USD", "EUR"] {
        t = t.strip_prefix(sym).unwrap_or(t).trim();
        t = t.strip_suffix(sym).unwrap_or(t).trim();
    }
    t
}

/// Hücre sayıya benziyorsa sayı. Para birimi işareti atılır; tarih, yüzde, telefon gibi şeyler yazı kalır.
pub fn number(s: &str, comma: bool) -> Option<f64> {
    let t = strip_money(s);
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r.trim()),
        None => match t.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            Some(r) => (true, r.trim()),
            None => (false, t),
        },
    };
    if t.is_empty()
        || !t.as_bytes()[0].is_ascii_digit()
        || !t
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.' || b == b',')
    {
        return None;
    }
    let (thou, dec) = if comma { ('.', ',') } else { (',', '.') };
    let mut parts = t.split(dec);
    let int = parts.next()?;
    let frac = parts.next();
    if parts.next().is_some() {
        return None;
    }
    // Binlik ayraçlı kısım düzgün olmalı: 1.234.567 (ilk grup 1–3, sonrakiler 3 hane).
    let groups: Vec<&str> = int.split(thou).collect();
    if groups.len() > 1
        && (groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3))
    {
        return None;
    }
    if frac.is_some_and(|f| f.is_empty() || f.contains(thou)) {
        return None;
    }
    // Başında sıfır olan uzun tam sayılar (hesap no, TC kimlik, posta kodu) yazı kalır.
    let digits: String = groups.concat();
    if digits.len() > 1 && digits.starts_with('0') && frac.is_none() {
        return None;
    }
    if digits.len() > 15 {
        return None;
    }
    let v: f64 = format!("{digits}.{}", frac.unwrap_or("0")).parse().ok()?;
    Some(if neg { -v } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32, t: &str) -> Piece {
        Piece {
            x,
            y,
            w: t.chars().count() as f32 * 5.0,
            h: 10.0,
            t: t.into(),
        }
    }

    #[test]
    fn finds_columns_and_rows() {
        let pieces = vec![
            p(0.0, 0.0, "Tarih"),
            p(80.0, 0.0, "Açıklama"),
            p(200.0, 0.0, "Tutar"),
            p(0.0, 14.0, "01.02.2026"),
            p(80.0, 14.0, "Market"),
            p(115.0, 14.0, "alışverişi"),
            p(200.0, 14.0, "1.234,56"),
            p(0.0, 28.0, "02.02.2026"),
            p(80.0, 28.0, "Kira"),
            p(205.0, 28.0, "15.000,00"),
        ];
        let g = grid(&pieces);
        assert_eq!(g.len(), 3);
        assert_eq!(g[1], ["01.02.2026", "Market alışverişi", "1.234,56"]);
        assert_eq!(g[2][2], "15.000,00");
        assert!(decimal_comma(&g));
    }

    #[test]
    fn numbers_by_locale() {
        assert_eq!(number("1.234,56", true), Some(1234.56));
        assert_eq!(number("1,234.56", false), Some(1234.56));
        assert_eq!(number("-12,5 TL", true), Some(-12.5));
        assert_eq!(number("₺1.500", true), Some(1500.0));
        assert_eq!(number("(300,00)", true), Some(-300.0));
        assert_eq!(number("01.02.2026", true), None);
        assert_eq!(number("05321234567", true), None);
        assert_eq!(number("%12", true), None);
        assert_eq!(number("12.34.5", true), None);
    }
}
