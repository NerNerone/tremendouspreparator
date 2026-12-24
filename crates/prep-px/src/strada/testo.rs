//! Le scritte dei cartelli e delle insegne: lettere 5×7 a larghezza variabile, più il 3×5 del
//! motore per le più piccole. Solo maiuscole, gli accenti diventano apostrofi come sulle insegne.

use crate::canvas::Frame;

/// Colonne delle lettere 5×7 (bit 0 = in alto), da «!» a «Z».
#[rustfmt::skip]
const G: [[u8; 5]; 58] = [
    [0,0,0x5F,0,0],[0,7,0,7,0],[0x14,0x7F,0x14,0x7F,0x14],[0x24,0x2A,0x7F,0x2A,0x12],[0x23,0x13,8,0x64,0x62],
    [0x36,0x49,0x56,0x20,0x50],[0,0,7,0,0],[0,0x1C,0x22,0x41,0],[0,0x41,0x22,0x1C,0],[0x2A,0x1C,0x7F,0x1C,0x2A],
    [8,8,0x3E,8,8],[0,0x50,0x30,0,0],[0,8,8,8,0],[0,0,0x40,0,0],[0x60,0x10,8,4,3],
    [0x3E,0x41,0x41,0x41,0x3E],[0,0x42,0x7F,0x40,0],[0x62,0x51,0x49,0x49,0x46],[0x22,0x41,0x49,0x49,0x36],
    [0x18,0x14,0x12,0x7F,0x10],[0x27,0x45,0x45,0x45,0x39],[0x3E,0x49,0x49,0x49,0x32],[1,0x71,9,5,3],
    [0x36,0x49,0x49,0x49,0x36],[0x26,0x49,0x49,0x49,0x3E],
    [0,0,0x14,0,0],[0,0x40,0x34,0,0],[0,8,0x14,0x22,0],[0x14,0x14,0x14,0x14,0x14],[0,0x22,0x14,8,0],
    [2,1,0x59,9,6],[0x3E,0x41,0x5D,0x59,0x4E],
    [0x7C,0x12,0x11,0x12,0x7C],[0x7F,0x49,0x49,0x49,0x36],[0x3E,0x41,0x41,0x41,0x22],[0x7F,0x41,0x41,0x41,0x3E],
    [0x7F,0x49,0x49,0x49,0x41],[0x7F,9,9,9,1],[0x3E,0x41,0x49,0x49,0x3A],[0x7F,8,8,8,0x7F],[0,0x41,0x7F,0x41,0],
    [0x20,0x40,0x41,0x3F,1],[0x7F,8,0x14,0x22,0x41],[0x7F,0x40,0x40,0x40,0x40],[0x7F,2,0xC,2,0x7F],
    [0x7F,4,8,0x10,0x7F],[0x3E,0x41,0x41,0x41,0x3E],[0x7F,9,9,9,6],[0x3E,0x41,0x51,0x21,0x5E],
    [0x7F,9,0x19,0x29,0x46],[0x26,0x49,0x49,0x49,0x32],[1,1,0x7F,1,1],[0x3F,0x40,0x40,0x40,0x3F],
    [0x1F,0x20,0x40,0x20,0x1F],[0x3F,0x40,0x38,0x40,0x3F],[0x63,0x14,8,0x14,0x63],[7,8,0x70,8,7],
    [0x61,0x51,0x49,0x45,0x43],
];

fn colonne(c: char) -> &'static [u8] {
    let i = (c as usize).wrapping_sub('!' as usize);
    let Some(g) = G.get(i) else { return &[0, 0] };
    let a = g.iter().position(|v| *v != 0).unwrap_or(0);
    let b = g.iter().rposition(|v| *v != 0).unwrap_or(1);
    &g[a..=b]
}

/// Un nome vero come si scrive su un'insegna: maiuscolo, accenti piegati, segni strani via.
pub fn insegna(s: &str) -> String {
    let mut o = String::new();
    let cs: Vec<char> = s.chars().collect();
    for (i, &c) in cs.iter().enumerate() {
        let fine = cs.get(i + 1).is_none_or(|d| !d.is_alphanumeric());
        let (b, acc) = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' => ('A', true),
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => ('E', true),
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' => ('I', true),
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Ö' => ('O', true),
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => ('U', true),
            'ç' | 'Ç' => ('C', false),
            'ñ' | 'Ñ' => ('N', false),
            'ß' => {
                o.push('S');
                ('S', false)
            }
            '’' | '‘' | '`' | '´' => ('\'', false),
            '“' | '”' | '«' | '»' => ('"', false),
            '–' | '—' | '_' | '·' | '•' => ('-', false),
            c if c.is_whitespace() => (' ', false),
            c => (c.to_ascii_uppercase(), false),
        };
        if b == ' ' && o.ends_with(' ') || !(b == ' ' || ('!'..='Z').contains(&b)) {
            continue;
        }
        o.push(b);
        if acc && fine {
            o.push('\'');
        }
    }
    o.trim().to_string()
}

/// Larghezza in pixel con le lettere 5×7.
pub fn largo(s: &str) -> i64 {
    (s.chars().map(|c| colonne(c).len() as i64 + 1).sum::<i64>() - 1).max(0)
}

/// Larghezza con le lettere 3×5.
pub fn largo3(s: &str) -> i64 {
    s.chars().map(|c| if c == ' ' { 3 } else { 4 }).sum::<i64>() - 1
}

/// La scritta 5×7 da (x, y), `sc` pixel per punto; ogni colonna scende di `pend` pixel per pixel.
#[allow(clippy::too_many_arguments)]
pub fn scrivi(fr: &mut Frame, s: &str, x: i64, y: f64, c: u32, sc: i64, pend: f64) {
    let mut cx = x;
    for ch in s.chars() {
        let g = colonne(ch);
        // la lettera scende tutta insieme: resta dritta e si legge
        let y = (y + pend * ((cx - x) as f64 + g.len() as f64 / 2.0)).round() as i64;
        for (i, b) in g.iter().enumerate() {
            for j in 0..7 {
                if b >> j & 1 != 0 {
                    fr.rect(cx + i as i64 * sc, y + j * sc, sc, sc, c);
                }
            }
        }
        cx += (g.len() as i64 + 1) * sc;
    }
}

/// Come [`scrivi`] con le lettere 3×5.
pub fn scrivi3(fr: &mut Frame, s: &str, x: i64, y: f64, c: u32, pend: f64) {
    let mut cx = x;
    for ch in s.chars() {
        let mut b = [0; 4];
        fr.text(ch.encode_utf8(&mut b), cx, (y + pend * ((cx - x) as f64 + 1.0)).round() as i64, c, 1);
        cx += if ch == ' ' { 3 } else { 4 };
    }
}

/// Accorcia un nome perché stia in `max` pixel (misura `m`): via le parole di contorno, poi le
/// ultime parole, infine taglia con un punto.
pub fn accorcia(s: &str, max: i64, m: fn(&str) -> i64) -> String {
    if m(s) <= max {
        return s.to_string();
    }
    const VIA: [&str; 22] = [
        "DI", "DEL", "DELLA", "DEI", "DELLE", "DELLO", "DA", "E", "&", "IL", "LA", "LO", "I", "LE", "SNC", "SRL",
        "S.R.L.", "SAS", "S.N.C.", "S.A.S.", "SPA", "-",
    ];
    let mut p: Vec<&str> = s.split(' ').collect();
    while p.len() > 1 && (VIA.contains(p.last().unwrap()) || m(&p.join(" ")) > max) {
        p.pop();
    }
    let mut t = p.join(" ");
    while m(&t) > max && t.chars().count() > 2 {
        let k = if t.ends_with('.') { 2 } else { 1 };
        t = t.chars().take(t.chars().count() - k).collect::<String>().trim_end().to_string();
        t.push('.');
    }
    if m(&t) > max {
        t.clear();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomi_da_insegna() {
        assert_eq!(insegna("Caffè dell’Orso"), "CAFFE' DELL'ORSO");
        assert_eq!(insegna("Pizzeria «Da Pìno» 🍕"), "PIZZERIA \"DA PINO\"");
        assert_eq!(accorcia("FARMACIA COMUNALE DI SIENA", 70, largo3), "FARMACIA COMUNALE");
        assert!(largo3(&accorcia("ABBIGLIAMENTO", 30, largo3)) <= 30);
    }
}
