//! Il piano in metri della strada e la strada intera dalla risposta di Valhalla.

use serde_json::Value;
use std::collections::HashMap;
use std::f64::consts::PI;

pub const Z: u32 = 14;
const N: f64 = 16384.0;
const RAG: f64 = PI / 180.0;

pub fn tx(lo: f64) -> f64 {
    (lo + 180.0) / 360.0 * N
}
pub fn ty(la: f64) -> f64 {
    (1.0 - (la * RAG).tan().asinh() / PI) / 2.0 * N
}
pub fn lon(x: f64) -> f64 {
    x / N * 360.0 - 180.0
}
pub fn lat(y: f64) -> f64 {
    (PI * (1.0 - 2.0 * y / N)).sinh().atan() / RAG
}

/// Linea di Valhalla: differenze in milionesimi di grado, cinque bit per lettera.
pub fn polilinea(s: &str) -> Vec<[f64; 2]> {
    let mut o = vec![];
    let (mut la, mut lo) = (0i64, 0i64);
    let mut b = s.bytes();
    let mut v = || -> Option<i64> {
        let (mut r, mut h) = (0i64, 0);
        loop {
            let c = i64::from(b.next()?) - 63;
            r |= (c & 31).checked_shl(h)?;
            h += 5;
            if c < 32 {
                return Some(if r & 1 == 1 { !(r >> 1) } else { r >> 1 });
            }
        }
    };
    while let (Some(a), Some(c)) = (v(), v()) {
        la += a;
        lo += c;
        o.push([la as f64 / 1e6, lo as f64 / 1e6]);
    }
    o
}

/// Conica conforme di Lambert con i paralleli della strada: giusta entro lo 0,3% anche da Torino a
/// Reggio.
pub struct Piano {
    n: f64,
    k: f64,
    l0: f64,
    x0: f64,
    y0: f64,
}

impl Piano {
    pub fn new(p: &[[f64; 2]]) -> Piano {
        let (mut a, mut b, mut c, mut d) = (90f64, -90f64, 180f64, -180f64);
        for [la, lo] in p {
            a = a.min(*la);
            b = b.max(*la);
            c = c.min(*lo);
            d = d.max(*lo);
        }
        let (f1, f2) = ((a + (b - a) / 6.0) * RAG, (b - (b - a) / 6.0) * RAG);
        let t = |f: f64| (PI / 4.0 + f / 2.0).tan();
        let mut n = if f2 - f1 < 1e-4 { f1.sin() } else { (f1.cos() / f2.cos()).ln() / (t(f2) / t(f1)).ln() };
        if n.abs() < 1e-3 {
            n = 1e-3;
        }
        let k = 6_372_000.0 * f1.cos() * t(f1).powf(n) / n;
        let mut o = Piano { n, k, l0: (c + d) / 2.0 * RAG, x0: 0.0, y0: 0.0 };
        let [x, y] = p.first().map_or([0.0; 2], |p| o.xy(*p));
        (o.x0, o.y0) = (x, y);
        o
    }

    pub fn xy(&self, [la, lo]: [f64; 2]) -> [f64; 2] {
        let r = self.k / (PI / 4.0 + la * RAG / 2.0).tan().powf(self.n);
        let h = self.n * (lo * RAG - self.l0);
        [r * h.sin() - self.x0, -r * h.cos() - self.y0]
    }

    pub fn geo(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (x, y, s) = (x + self.x0, y + self.y0, self.n.signum());
        let (r, h) = (s * x.hypot(y), (s * x).atan2(-s * y));
        [(2.0 * (self.k / r).powf(1.0 / self.n).atan() - PI / 2.0) / RAG, (self.l0 + h / self.n) / RAG]
    }
}

/// Una manovra: da che metro a che metro, e la risposta com'è.
pub struct Manovra {
    pub s: f64,
    pub e: f64,
    pub j: Value,
}

/// La strada intera: punti, metri, manovre e quote.
pub struct Percorso {
    pub pt: Vec<[f64; 2]>,
    pub l: Vec<[f64; 2]>,
    pub q: Vec<f64>,
    pub m: f64,
    pub p: Piano,
    pub man: Vec<Manovra>,
    /// una quota ogni 50 dei metri di Valhalla
    pub el: Vec<f64>,
}

pub fn lunghezze(l: &[[f64; 2]]) -> Vec<f64> {
    let mut q = vec![0.0];
    for w in l.windows(2) {
        q.push(q[q.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
    }
    q
}

/// Il primo punto (da 1) a `s` metri o più in là.
fn dove(q: &[f64], s: f64) -> usize {
    let (mut l, mut h) = (1, q.len() - 1);
    while l < h {
        let m = (l + h) >> 1;
        if q[m] < s {
            l = m + 1
        } else {
            h = m
        }
    }
    l
}

impl Percorso {
    pub fn new(trip: &Value) -> Option<Percorso> {
        let leg = trip["legs"].get(0)?;
        let pt = polilinea(leg["shape"].as_str()?);
        if pt.len() < 2 {
            return None;
        }
        let p = Piano::new(&pt);
        let l: Vec<[f64; 2]> = pt.iter().map(|g| p.xy(*g)).collect();
        let q = lunghezze(&l);
        let ind = |j: &Value, k: &str| q[(j[k].as_u64().unwrap_or(0) as usize).min(q.len() - 1)];
        let man = leg["maneuvers"].as_array().into_iter().flatten();
        let man = man
            .map(|j| Manovra { s: ind(j, "begin_shape_index"), e: ind(j, "end_shape_index"), j: j.clone() })
            .collect();
        let el = leg["elevation"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let m = q[q.len() - 1];
        (m.is_finite() && m > 0.0).then_some(Percorso { pt, l, q, m, p, man, el })
    }

    /// Il pezzo di linea fra due metri: punti, e metri da `e0`.
    pub fn fetta(&self, e0: f64, e1: f64) -> (Vec<[f64; 2]>, Vec<f64>) {
        let (a, b) = (dove(&self.q, e0), dove(&self.q, e1));
        let a_meta = |l: usize, s: f64| {
            let d = self.q[l] - self.q[l - 1];
            let t = (s - self.q[l - 1]) / if d == 0.0 { 1.0 } else { d };
            [0, 1].map(|j| self.l[l - 1][j] + (self.l[l][j] - self.l[l - 1][j]) * t)
        };
        let (mut l, mut q) = (vec![a_meta(a, e0)], vec![0.0]);
        for i in a..b {
            if self.q[i] > e0 + 0.01 && self.q[i] < e1 - 0.01 {
                l.push(self.l[i]);
                q.push(self.q[i] - e0);
            }
        }
        l.push(a_meta(b, e1));
        q.push(e1 - e0);
        (l, q)
    }

    /// Le caselle z14 entro `largo` metri dalla strada, coi metri dove la strada le tocca.
    pub fn caselle(&self, e0: f64, e1: f64, largo: f64) -> Vec<((u32, u32), Vec<f64>)> {
        let mut o: Vec<((u32, u32), Vec<f64>)> = vec![];
        let mut pos: HashMap<(u32, u32), usize> = HashMap::new();
        let mut s = e0;
        while s < e1 + 50.0 {
            let m = s.min(e1);
            let l = dove(&self.q, m);
            let d = self.q[l] - self.q[l - 1];
            let t = (m - self.q[l - 1]) / if d == 0.0 { 1.0 } else { d };
            let [la, lo] = [0, 1].map(|j| self.pt[l - 1][j] + (self.pt[l][j] - self.pt[l - 1][j]) * t);
            let b = largo / (40_075_016.0 * (la * RAG).cos() / N);
            let (x, y) = (tx(lo), ty(la));
            for dx in [-b, b] {
                for dy in [-b, b] {
                    let k = ((x + dx).floor() as u32, (y + dy).floor() as u32);
                    let i = *pos.entry(k).or_insert_with(|| {
                        o.push((k, vec![]));
                        o.len() - 1
                    });
                    o[i].1.push(m);
                }
            }
            s += 50.0;
        }
        o
    }
}

/// Tagli ogni 30 km (multipli di 6000 m: i passi di 20, 50, 60 e 2000 m combaciano fra una tratta e
/// l'altra); un avanzo corto resta con l'ultima.
pub fn tratte(m: f64) -> Vec<(f64, f64)> {
    let n = super::tondo(m / 30_000.0).max(1);
    (0..n).map(|i| (i as f64 * 30_000.0, if i == n - 1 { m } else { (i + 1) as f64 * 30_000.0 })).collect()
}

/// Toglie i punti che spostano la linea meno di `tol` metri.
pub fn sfoltisci(l: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    if l.len() < 3 {
        return l.to_vec();
    }
    let mut t = vec![false; l.len()];
    (t[0], t[l.len() - 1]) = (true, true);
    let mut p = vec![(0, l.len() - 1)];
    while let Some((a, b)) = p.pop() {
        let (mut m, mut k) = (tol, 0);
        let [x, y] = l[a];
        let (u, v) = (l[b][0] - x, l[b][1] - y);
        let d2 = if u * u + v * v == 0.0 { 1.0 } else { u * u + v * v };
        for (i, c) in l.iter().enumerate().take(b).skip(a + 1) {
            let q = (((c[0] - x) * u + (c[1] - y) * v) / d2).clamp(0.0, 1.0);
            let d = (c[0] - x - u * q).hypot(c[1] - y - v * q);
            if d > m {
                (m, k) = (d, i);
            }
        }
        if k > 0 {
            t[k] = true;
            p.extend([(a, k), (k, b)]);
        }
    }
    l.iter().zip(t).filter(|(_, t)| *t).map(|(p, _)| *p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn andata_e_ritorno_sul_piano() {
        let p = Piano::new(&[[45.46, 9.19], [40.85, 14.27]]);
        for g in [[45.46, 9.19], [43.77, 11.25], [40.85, 14.27]] {
            let [a, b] = p.geo(p.xy(g));
            assert!((a - g[0]).abs() < 1e-9 && (b - g[1]).abs() < 1e-9);
        }
        // Milano–Napoli in linea d'aria: 658 km
        let [x, y] = p.xy([40.85, 14.27]);
        assert!((x.hypot(y) - 658_000.0).abs() < 3_000.0, "{}", x.hypot(y));
    }

    #[test]
    fn linea_e_tagli() {
        assert_eq!(polilinea("_p~iF~ps|U_ulLnnqC").len(), 2);
        assert_eq!(polilinea("_p~iF~ps|U_ul"), vec![[3.85, -12.02]]);
        assert_eq!(tratte(69_000.0), vec![(0.0, 30_000.0), (30_000.0, 69_000.0)]);
        assert_eq!(tratte(9_000.0), vec![(0.0, 9_000.0)]);
        let l = [[0.0, 0.0], [5.0, 0.1], [10.0, 0.0], [10.0, 9.0]];
        assert_eq!(sfoltisci(&l, 0.3), vec![[0.0, 0.0], [10.0, 0.0], [10.0, 9.0]]);
    }
}
