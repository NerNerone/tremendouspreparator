//! La linea della strada: aperta (non un anello come le piste), campionata ogni [`PS`] unità, in
//! scala vera ([`U`] unità per metro, quella dei mezzi). Il punto più vicino si cerca camminando
//! dal pixel accanto, senza griglie: 80 km di strada pesano un megabyte.

/// Unità del mondo per metro: con questa le corsie da 3,75 m sono larghe 45 (i mezzi 30).
pub const U: f64 = 12.0;
/// Passo dei campioni: 2 metri.
pub const PS: f64 = 24.0;

#[derive(Clone, Copy, Debug)]
pub struct Punto {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}

#[derive(Default)]
pub struct Geo {
    x: Vec<f32>,
    y: Vec<f32>,
    /// direzione, senza salti di giro
    h: Vec<f32>,
    /// lunghezza in unità
    pub l: f64,
}

/// La media mobile di un quarto di giro di pista: gli spigoli della linea diventano curve.
fn liscia(p: &[[f64; 2]], r: usize) -> Vec<[f64; 2]> {
    let n = p.len();
    let mut acc = vec![[0.0; 2]; n + 1];
    for i in 0..n {
        acc[i + 1] = [acc[i][0] + p[i][0], acc[i][1] + p[i][1]];
    }
    (0..n)
        .map(|i| {
            let k = r.min(i).min(n - 1 - i);
            let (a, b) = (acc[i - k], acc[i + k + 1]);
            let m = (2 * k + 1) as f64;
            [(b[0] - a[0]) / m, (b[1] - a[1]) / m]
        })
        .collect()
}

const MAX_CAMPIONI: usize = 3_000_000;

fn campiona(p: &[[f64; 2]], passo: f64) -> Vec<[f64; 2]> {
    let mut o = vec![p[0]];
    let mut resto = passo;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !l.is_finite() || l <= 0.0 {
            continue;
        }
        let mut u = resto;
        while u <= l && o.len() < MAX_CAMPIONI {
            o.push([a[0] + (b[0] - a[0]) * u / l, a[1] + (b[1] - a[1]) * u / l]);
            let next = u + passo;
            if !next.is_finite() || next <= u {
                break;
            }
            u = next;
        }
        resto = u - l;
    }
    o
}

impl Geo {
    /// Dalla linea in metri (x est, y nord). `morbida(metri)` = raggio della lisciatura in metri.
    pub fn new(linea: &[[f64; 2]], morbida: impl Fn(f64) -> f64) -> Geo {
        let mut p: Vec<[f64; 2]> = vec![];
        for q in linea {
            if !q[0].is_finite() || !q[1].is_finite() {
                continue;
            }
            if p.last().is_none_or(|a| (a[0] - q[0]).hypot(a[1] - q[1]) > 0.01) {
                p.push([q[0], q[1]]);
            }
        }
        let len: f64 = p.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if p.len() < 2 || !len.is_finite() || !(4.0..=5_500_000.0).contains(&len) {
            p = vec![[0.0, 0.0], [100.0, 0.0]];
        }
        let m = campiona(&p, 2.0);
        // due lisciature, la larga dove la strada è veloce e la stretta in città
        let (stretta, larga) = (liscia(&liscia(&m, 3), 3), liscia(&liscia(&m, 12), 12));
        let n = m.len();
        let q: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let k = ((morbida(i as f64 * 2.0) - 6.0) / 18.0).clamp(0.0, 1.0);
                [0, 1].map(|j| stretta[i][j] * (1.0 - k) + larga[i][j] * k)
            })
            .collect();
        let q = liscia(&q, 2);
        let mut g = Geo::default();
        let mut l = 0.0;
        let mut hp = 0.0;
        for i in 0..n {
            let (a, b) = (q[i.saturating_sub(1)], q[(i + 1).min(n - 1)]);
            let mut h = (b[1] - a[1]).atan2(b[0] - a[0]);
            if i > 0 {
                let d = h - hp;
                h = hp + d.sin().atan2(d.cos());
                l += PS;
            }
            hp = h;
            g.x.push((q[i][0] * U) as f32);
            g.y.push((q[i][1] * U) as f32);
            g.h.push(h as f32);
        }
        g.l = l;
        g
    }

    pub fn n(&self) -> usize {
        self.x.len()
    }

    pub fn at(&self, s: f64) -> Punto {
        let n = self.n();
        let k = s / PS;
        let i = (k.floor().max(0.0) as usize).min(n.saturating_sub(2));
        // fuori dalle punte si va dritti
        let u = k - i as f64;
        let (x0, x1, y0, y1) = (self.x[i] as f64, self.x[i + 1] as f64, self.y[i] as f64, self.y[i + 1] as f64);
        let c = u.clamp(0.0, 1.0);
        let h = self.h[i] as f64 * (1.0 - c) + self.h[i + 1] as f64 * c;
        Punto { x: x0 + (x1 - x0) * u, y: y0 + (y1 - y0) * u, h }
    }

    /// Il punto a distanza `d` dalla linea (d > 0 = a sinistra).
    pub fn pt(&self, s: f64, d: f64) -> Punto {
        let a = self.at(s);
        Punto { x: a.x - a.h.sin() * d, y: a.y + a.h.cos() * d, h: a.h }
    }

    /// Curvatura (1/unità) attorno a `s`; positiva = si gira a sinistra.
    pub fn curva(&self, s: f64) -> f64 {
        (self.at(s + 120.0).h - self.at(s - 120.0).h) / 240.0
    }

    /// Distanza dalla linea e progressiva di (x, y), camminando dal campione `da` (che si aggiorna).
    /// Se non si trova un punto davvero vicino la distanza è enorme.
    #[inline]
    pub fn vicino(&self, x: f64, y: f64, da: &mut usize) -> (f64, f64) {
        let n = self.n();
        let mut i = (*da).min(n - 1);
        let (mut al, mut la) = (0.0, 0.0);
        for giro in 0..10 {
            let (dx, dy) = (x - self.x[i] as f64, y - self.y[i] as f64);
            let (sn, cs) = self.sc(i);
            al = dx * cs + dy * sn;
            la = dy * cs - dx * sn;
            let k = (al / PS).round();
            if k == 0.0 || (giro > 6 && k.abs() < 3.0) {
                break;
            }
            // smorzato: vicino al centro di una curva i passi si accorciano
            let k = if giro > 3 { k * 0.5 } else { k };
            let j = (i as i64 + (if k.abs() < 1.0 { k.signum() } else { k }) as i64).clamp(0, n as i64 - 1) as usize;
            if j == i {
                break;
            }
            i = j;
        }
        *da = i;
        if al.abs() > 4.0 * PS && i > 0 && i < n - 1 {
            return (if la < 0.0 { -1e6 } else { 1e6 }, i as f64 * PS);
        }
        (la, i as f64 * PS + al)
    }

    #[inline]
    fn sc(&self, i: usize) -> (f64, f64) {
        // seno e coseno della direzione: dal campione dopo, senza trigonometria
        let j = (i + 1).min(self.n() - 1);
        let k = if j == i { i - 1 } else { i };
        let (dx, dy) = ((self.x[k + 1] - self.x[k]) as f64, (self.y[k + 1] - self.y[k]) as f64);
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        (dy / l, dx / l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn andata_e_ritorno() {
        // una strada con una curva ad angolo retto e una esse
        let g = Geo::new(&[[0.0, 0.0], [300.0, 0.0], [300.0, 400.0], [500.0, 600.0], [900.0, 600.0]], |_| 6.0);
        assert!((g.l / U - 1383.0).abs() < 20.0, "{}", g.l / U);
        let mut da = 0;
        for k in 0..200 {
            let s = k as f64 * g.l / 200.0;
            for d in [-60.0, 0.0, 80.0] {
                let p = g.pt(s, d);
                let (qd, qs) = g.vicino(p.x, p.y, &mut da);
                let c = g.curva(s).abs();
                if c * 80.0 < 0.5 {
                    assert!((qd - d).abs() < 6.0 && (qs - s).abs() < 40.0, "s {s} d {d}: {qd} {qs}");
                }
            }
        }
    }
}
