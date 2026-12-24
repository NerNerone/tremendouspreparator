//! L'elenco dei posti d'Italia (GeoNames) per scegliere partenza e arrivo, e quello degli
//! autovelox (OpenStreetMap): stanno nell'app, così per cercare non si interroga nessun servizio.

use super::raccolta::Posto;

/// Apre un elenco compresso.
pub fn apri(z: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    flate2::read::DeflateDecoder::new(z).take(20_000_000).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Una parola come la si scrive in fretta: minuscole, senza accenti né segni.
fn piano(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        o.push(match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        });
    }
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// I primi `n` posti che somigliano a `q`: prima il nome intero, poi quelli che cominciano così,
/// poi quelli dove comincia così una parola. A pari merito, dal più grande (è l'ordine
/// dell'elenco). Ogni voce è (come mostrarla, il posto).
pub fn cerca(elenco: &str, q: &str, n: usize) -> Vec<(String, Posto)> {
    let q = piano(q);
    if q.chars().count() < 2 {
        return vec![];
    }
    let dentro = format!(" {q}");
    let mut v: [Vec<&str>; 3] = Default::default();
    for r in elenco.lines() {
        let nome = piano(r.split('\t').next().unwrap_or(""));
        let k = if nome == q {
            0
        } else if nome.starts_with(&q) {
            1
        } else if nome.contains(&dentro) {
            2
        } else {
            continue;
        };
        if v[k].len() < n {
            v[k].push(r);
        }
    }
    let posto = |r: &str| {
        let mut c = r.split('\t');
        let (nome, prov) = (c.next()?, c.next()?);
        let mut g = || Some(c.next()?.parse::<f64>().ok()? / 1e4);
        let p = Posto { nome: nome.into(), lat: g()?, lon: g()? };
        Some((if prov.is_empty() { nome.to_string() } else { format!("{nome} ({prov})") }, p))
    };
    v.concat().into_iter().filter_map(posto).take(n).collect()
}

/// Gli autovelox: lat, lon.
pub fn velox(elenco: &str) -> Vec<[f64; 2]> {
    let riga = |r: &str| {
        let (a, b) = r.split_once(' ')?;
        Some([a.parse::<f64>().ok()? / 1e5, b.parse::<f64>().ok()? / 1e5])
    };
    elenco.lines().filter_map(riga).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_cerca_come_viene() {
        let e = "Roma\tRM\t418919\t125113\nRomagnano\t\t1\t2\nForlì\tFC\t442227\t120407\nRocca di Roma\tXX\t1\t2";
        let n = |q: &str| cerca(e, q, 5).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(n("roma"), ["Roma (RM)", "Romagnano", "Rocca di Roma (XX)"]);
        assert_eq!(n("forli"), ["Forlì (FC)"]);
        assert!(n("r").is_empty() && n("milano").is_empty());
        assert!((cerca(e, "Roma", 1)[0].1.lat - 41.8919).abs() < 1e-9);
        assert_eq!(velox("3672244 1474043\n?"), [[36.72244, 14.74043]]);
    }
}
