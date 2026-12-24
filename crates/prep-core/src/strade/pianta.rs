//! La pianta di tutta la zona: 256 × 256 celle orientate a nord, dalle tessere a zoom basso, e le
//! altezze per l'ombra dei rilievi.

use super::mvt::{Cosa, Tessera};
use super::piano::{lat, lon, Percorso, Z};
use super::{corse, tagli, tondo};
use serde_json::{json, Value};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4};

const NP: usize = 256;
const MP: usize = 48;

pub struct Pianta {
    z: u32,
    tess: Vec<((u32, u32), Tessera)>,
}

/// Il quadrato che la mappa può mostrare (la mappa gira a passi di 45 gradi): centro e mezzo lato.
pub fn zona(l: &[[f64; 2]]) -> (f64, f64, f64) {
    let (a, b) = (l[0], l[l.len() - 1]);
    let g = tondo((FRAC_PI_2 - (b[1] - a[1]).atan2(b[0] - a[0])) / FRAC_PI_4);
    let (s, c) = (g as f64 * FRAC_PI_4).sin_cos();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for [x, y] in l {
        let (u, v) = (x * c - y * s, x * s + y * c);
        (x0, x1, y0, y1) = (x0.min(u), x1.max(u), y0.min(v), y1.max(v));
    }
    // 200 × 190..220 pixel con 26 di margine: quanto mondo entra
    let k = ((x1 - x0) / 148.0).max((y1 - y0) / 124.0).max(1.0);
    let (w, h, u, v) = (100.0 * k, 112.0 * k, (x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let m = if g % 2 == 0 { w.max(h) } else { (w + h) * FRAC_1_SQRT_2 };
    (u * c + v * s, -u * s + v * c, m * 1.03)
}

fn celle(c: &Cosa, strato: &str) -> Option<u8> {
    // 0 campi, 1 prato, 2 macchia, 3 bosco, 4 roccia, 5 paese, 6 mare, 7 lago e fiume, 8 frutteti e vigne
    match strato {
        "landcover" => Some(match (c.class.as_str(), c.subclass.as_str()) {
            ("wood", _) => 3,
            ("rock" | "ice", _) => 4,
            ("wetland" | "sand", _) => 1,
            (_, "scrub" | "heath") => 2,
            (_, "orchard" | "vineyard") => 8,
            (_, "farmland") => 0,
            _ => 1,
        }),
        "landuse" => ["residential", "suburb", "neighbourhood", "industrial", "commercial", "retail"]
            .iter()
            .any(|k| c.class.contains(k))
            .then_some(5),
        "waterway" => Some(7),
        _ => Some(if c.class == "ocean" { 6 } else { 7 }),
    }
}

impl Pianta {
    pub fn new(z: u32, tess: Vec<((u32, u32), Tessera)>) -> Pianta {
        Pianta { z, tess }
    }

    fn metri(&self, p: &Percorso, (x0, y0): (u32, u32), g: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
        let f = 2f64.powi(Z as i32 - self.z as i32);
        let punto = |[x, y]: &[f64; 2]| p.p.xy([lat((y0 as f64 + y) * f), lon((x0 as f64 + x) * f)]);
        g.iter().map(|r| r.iter().map(punto).collect()).collect()
    }

    /// Mare (`true`) e laghi in metri: la forma dell'acqua lontano dalla strada.
    pub fn acque(&self, p: &Percorso) -> Vec<(Cosa, bool)> {
        let mut o = vec![];
        for (k, t) in &self.tess {
            for f in t.get("water").into_iter().flatten().filter(|f| f.t == 3) {
                let g = self.metri(p, *k, &f.g);
                o.push((
                    Cosa { g, class: f.class.clone(), intermittente: f.intermittente, ..Default::default() },
                    f.class == "ocean",
                ));
            }
        }
        o
    }

    pub fn fai(&self, p: &Percorso, quota: Option<&dyn Fn([f64; 2]) -> f64>) -> Value {
        let (cx, cy, r) = zona(&p.l);
        let (x0, y1, q) = (cx - r, cy + r, 2.0 * r / NP as f64);
        let mut g = vec![0u8; NP * NP];
        let mut t = vec![];
        for strato in ["landcover", "landuse", "waterway", "water"] {
            for (k, tess) in &self.tess {
                for f in tess.get(strato).into_iter().flatten() {
                    let Some(c) = celle(f, strato) else { continue };
                    let fiume = f.t == 2 && strato == "waterway" && f.class == "river";
                    if f.t != 3 && !fiume {
                        continue;
                    }
                    let mut a = self.metri(p, *k, &f.g);
                    a.iter_mut().flatten().for_each(|v| *v = [(v[0] - x0) / q, (y1 - v[1]) / q]);
                    if fiume {
                        a.iter().for_each(|l| linea(&mut g, l, c));
                    } else {
                        riga(&mut g, &a, c, &mut t);
                    }
                }
            }
        }
        let mut o = json!({"x": tondo(x0), "y": tondo(y1), "l": tondo(2.0 * r), "n": NP, "k": corse(&g)});
        // le altezze: una griglia rada basta per l'ombra dei rilievi
        if let Some(quota) = quota {
            let passo = 2.0 * r / MP as f64;
            let alt: Vec<i64> = (0..MP * MP)
                .map(|i| {
                    let (x, y) = (x0 + ((i % MP) as f64 + 0.5) * passo, y1 - ((i / MP) as f64 + 0.5) * passo);
                    tondo(quota(p.p.geo([x, y])) / 10.0).max(0)
                })
                .collect();
            o["na"] = json!(MP);
            o["alt"] = json!(alt);
        }
        o
    }
}

fn riga(g: &mut [u8], a: &[Vec<[f64; 2]>], c: u8, t: &mut Vec<f64>) {
    let (mut su, mut giu) = (f64::MAX, f64::MIN);
    for [_, y] in a.iter().flatten() {
        su = su.min(*y);
        giu = giu.max(*y);
    }
    let da = (su - 0.5).ceil().max(0.0) as usize;
    let fine = (giu - 0.5).floor().min(NP as f64 - 1.0);
    let mut j = da;
    while j as f64 <= fine {
        tagli(a, j as f64 + 0.5, t);
        for w in t.as_chunks::<2>().0 {
            let (i, e) = ((w[0] - 0.5).ceil().max(0.0), (w[1] - 0.5).floor().min(NP as f64 - 1.0));
            if e >= i {
                g[j * NP + i as usize..=j * NP + e as usize].fill(c);
            }
        }
        j += 1;
    }
}

fn linea(g: &mut [u8], p: &[[f64; 2]], c: u8) {
    for w in p.windows(2) {
        let ([a, b], [e, f]) = (w[0], w[1]);
        let n = ((e - a).abs().max((f - b).abs()).ceil() + 1.0).min(4096.0);
        for k in 0..=n as usize {
            let (x, y) = (a + (e - a) * k as f64 / n, b + (f - b) * k as f64 / n);
            if x >= 0.0 && y >= 0.0 && x < NP as f64 && y < NP as f64 {
                let i = y as usize * NP + x as usize;
                if g[i] != 6 {
                    g[i] = c;
                }
            }
        }
    }
}
