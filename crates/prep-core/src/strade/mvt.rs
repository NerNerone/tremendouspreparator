//! Lettore di tessere vettoriali (protobuf «Mapbox Vector Tile»): solo gli strati e i campi che
//! servono alla strada. I byte vengono dalla rete: niente si dà per buono.

use std::collections::HashMap;

/// Una cosa della mappa, con i punti in frazioni di tessera (0-1, da nord-ovest).
#[derive(Debug, Clone, Default)]
pub struct Cosa {
    /// 1 punti, 2 linee, 3 poligoni
    pub t: u8,
    pub class: String,
    pub subclass: String,
    pub brunnel: String,
    /// il nome in italiano, se no quello sul posto
    pub nome: String,
    pub intermittente: bool,
    pub alto: f64,
    pub g: Vec<Vec<[f64; 2]>>,
}

pub type Tessera = HashMap<String, Vec<Cosa>>;

const STRATI: [&str; 9] =
    ["poi", "building", "landcover", "landuse", "water", "waterway", "place", "transportation", "park"];
/// quanti punti al massimo si leggono da una tessera
const MAX_PUNTI: usize = 2_000_000;

enum Val {
    S(String),
    N(f64),
}

struct Let<'a> {
    b: &'a [u8],
    p: usize,
}

enum Campo<'a> {
    Num(u64),
    Byte(&'a [u8]),
    F32(f32),
    F64(f64),
}

impl<'a> Let<'a> {
    fn vi(&mut self) -> Option<u64> {
        let mut r = 0u64;
        for h in 0..10 {
            let c = *self.b.get(self.p)?;
            self.p += 1;
            r |= u64::from(c & 127).checked_shl(h * 7)?;
            if c < 128 {
                return Some(r);
            }
        }
        None
    }

    fn presi(&mut self, n: usize) -> Option<&'a [u8]> {
        let e = self.p.checked_add(n)?;
        let v = self.b.get(self.p..e)?;
        self.p = e;
        Some(v)
    }

    /// Il prossimo campo: `None` alla fine, `Some(None)` se è rotto.
    #[allow(clippy::option_option)]
    fn campo(&mut self) -> Option<Option<(u64, Campo<'a>)>> {
        (self.p < self.b.len()).then(|| {
            let k = self.vi()?;
            let c = match k & 7 {
                0 => Campo::Num(self.vi()?),
                1 => Campo::F64(f64::from_le_bytes(self.presi(8)?.try_into().ok()?)),
                2 => {
                    let n = usize::try_from(self.vi()?).ok()?;
                    Campo::Byte(self.presi(n)?)
                }
                5 => Campo::F32(f32::from_le_bytes(self.presi(4)?.try_into().ok()?)),
                _ => return None,
            };
            Some((k >> 3, c))
        })
    }
}

fn zz(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

fn testo(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

pub fn leggi(b: &[u8]) -> Option<Tessera> {
    let mut out = Tessera::new();
    let mut punti = 0usize;
    let mut l = Let { b, p: 0 };
    while let Some(c) = l.campo() {
        let (3, Campo::Byte(s)) = c? else { continue };
        let (mut nome, mut chiavi, mut valori, mut cose, mut ext) = (String::new(), vec![], vec![], vec![], 4096.0);
        let mut l = Let { b: s, p: 0 };
        while let Some(c) = l.campo() {
            match c? {
                (1, Campo::Byte(b)) => nome = testo(b),
                (2, Campo::Byte(b)) => cose.push(b),
                (3, Campo::Byte(b)) => chiavi.push(testo(b)),
                (4, Campo::Byte(b)) => {
                    let mut v = Val::N(0.0);
                    let mut l = Let { b, p: 0 };
                    while let Some(c) = l.campo() {
                        v = match c? {
                            (1, Campo::Byte(b)) => Val::S(testo(b)),
                            (_, Campo::F32(x)) => Val::N(x.into()),
                            (_, Campo::F64(x)) => Val::N(x),
                            (6, Campo::Num(x)) => Val::N(zz(x) as f64),
                            (_, Campo::Num(x)) => Val::N(x as f64),
                            _ => v,
                        };
                    }
                    valori.push(v);
                }
                (5, Campo::Num(v)) => ext = (v as f64).max(1.0),
                _ => {}
            }
        }
        if !STRATI.contains(&nome.as_str()) {
            continue;
        }
        let mut fatte = vec![];
        for b in cose {
            let mut o = Cosa::default();
            let mut italiano = String::new();
            let mut l = Let { b, p: 0 };
            while let Some(c) = l.campo() {
                match c? {
                    (3, Campo::Num(t)) => o.t = t.min(9) as u8,
                    (2, Campo::Byte(b)) => {
                        let mut l = Let { b, p: 0 };
                        while l.p < b.len() {
                            let (k, v) = (l.vi()? as usize, l.vi()? as usize);
                            let (Some(k), Some(v)) = (chiavi.get(k), valori.get(v)) else { continue };
                            match (k.as_str(), v) {
                                ("class", Val::S(s)) => o.class = s.clone(),
                                ("subclass", Val::S(s)) => o.subclass = s.clone(),
                                ("brunnel", Val::S(s)) => o.brunnel = s.clone(),
                                ("name", Val::S(s)) => o.nome = s.clone(),
                                ("name:it", Val::S(s)) => italiano = s.clone(),
                                ("intermittent", Val::N(n)) => o.intermittente = *n != 0.0,
                                ("render_height", Val::N(n)) => o.alto = *n,
                                _ => {}
                            }
                        }
                    }
                    (4, Campo::Byte(b)) => {
                        let (mut x, mut y) = (0i64, 0i64);
                        let mut l = Let { b, p: 0 };
                        while l.p < b.len() {
                            let c = l.vi()?;
                            if c & 7 == 7 {
                                if let Some(q) = o.g.last_mut().filter(|q| !q.is_empty()) {
                                    q.push(q[0]);
                                }
                                continue;
                            }
                            for _ in 0..c >> 3 {
                                x = x.checked_add(zz(l.vi()?))?;
                                y = y.checked_add(zz(l.vi()?))?;
                                punti += 1;
                                if punti > MAX_PUNTI {
                                    return None;
                                }
                                if c & 7 == 1 {
                                    o.g.push(vec![]);
                                }
                                o.g.last_mut()?.push([x as f64 / ext, y as f64 / ext]);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !italiano.is_empty() {
                o.nome = italiano;
            }
            fatte.push(o);
        }
        out.insert(nome, fatte);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pezzo(n: u8, b: &[u8]) -> Vec<u8> {
        [&[n << 3 | 2, b.len() as u8], b].concat()
    }

    #[test]
    fn una_tessera_a_mano() {
        // strato «water», estensione 16, un quadrato con class=ocean
        let val = pezzo(1, b"ocean");
        let f = [&[0x18, 3][..], &pezzo(2, &[0, 0]), &pezzo(4, &[9, 0, 0, 26, 32, 0, 0, 32, 31, 0, 15])].concat();
        let s = [pezzo(1, b"water"), pezzo(3, b"class"), pezzo(4, &val), pezzo(2, &f), vec![0x28, 16]].concat();
        let b = pezzo(3, &s);
        let t = leggi(&b).unwrap();
        let w = &t["water"][0];
        assert_eq!((w.t, w.class.as_str()), (3, "ocean"));
        assert_eq!(w.g, vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]]);
        // tagliata a metà o piena di niente: si rifiuta, senza finire fuori
        for n in 0..b.len() {
            let _ = leggi(&b[..n]);
        }
        assert!(leggi(&[0x1a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f]).is_none());
    }
}
