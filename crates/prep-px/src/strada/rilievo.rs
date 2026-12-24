//! Le salite: il profilo vero della strada, ripulito, e il terreno attorno a chi guarda. Il terreno
//! sta nella cinepresa: tutto quello che si proietta sale e scende da solo, senza saperlo.

use super::dati::{Scena, Tratto};
use super::geo::{Geo, U};
use crate::scene::Camera;
use std::sync::Arc;

/// Passo del profilo ripulito, in metri.
const PASSO: f64 = 10.0;
/// Nella realtà una salita del 6% quasi non si vede: qui si vede.
const CARICA: f64 = 1.6;
/// Lato della griglia (celle) e di una cella (unità).
const N: usize = 128;
const CELLA: f64 = 72.0;

/// Il profilo della strada: altezza in metri veri ogni [`PASSO`] metri.
#[derive(Clone, Debug, Default)]
pub struct Profilo {
    z: Vec<f32>,
}

fn liscia(z: &[f64], r: usize) -> Vec<f64> {
    let n = z.len();
    let mut acc = vec![0.0; n + 1];
    for i in 0..n {
        acc[i + 1] = acc[i] + z[i];
    }
    (0..n)
        .map(|i| {
            let k = r.min(i).min(n - 1 - i);
            (acc[i + k + 1] - acc[i - k]) / (2 * k + 1) as f64
        })
        .collect()
}

impl Profilo {
    /// Dalle quote del file (metri interi, prese dal terreno e non dalla strada): dritte dentro
    /// gallerie e ponti, lisciate, con pendenze da strada vera.
    pub fn nuovo(t: &Tratto) -> Profilo {
        let (p, q) = &t.quota;
        if q.len() < 2 || *p <= 0.0 {
            return Profilo::default();
        }
        let a = |m: f64| {
            let u = (m / p).clamp(0.0, (q.len() - 1) as f64);
            let i = (u as usize).min(q.len() - 2);
            q[i] + (q[i + 1] - q[i]) * (u - i as f64)
        };
        let n = (t.m / PASSO).ceil() as usize + 1;
        let mut z: Vec<f64> = (0..n).map(|i| a(i as f64 * PASSO)).collect();
        // la quota di una galleria è quella del monte sopra, quella di un ponte il fondovalle
        let mut i = 0;
        while i < t.pezzi.len() {
            let chiuso = |k: usize| t.pezzi.get(k).is_some_and(|p| p.galleria || p.ponte);
            if !chiuso(i) {
                i += 1;
                continue;
            }
            let da = i;
            // fra una galleria e l'altra cento metri all'aperto non fanno testo
            while i < t.pezzi.len() && (chiuso(i) || chiuso(i + 1) && t.pezzi[i].a - t.pezzi[i].da < 120.0) {
                i += 1;
            }
            let (m0, m1) = ((t.pezzi[da].da - 40.0).max(0.0), (t.pezzi[i - 1].a + 40.0).min(t.m));
            let (z0, z1) = (a(m0), a(m1));
            let k0 = (m0 / PASSO).ceil() as usize;
            for (k, z) in z.iter_mut().enumerate().take((m1 / PASSO) as usize + 1).skip(k0) {
                *z = z0 + (z1 - z0) * (k as f64 * PASSO - m0) / (m1 - m0).max(1.0);
            }
        }
        // le quote vedono anche tetti e alberi: pochi metri in su e in giù dentro mezzo chilometro
        // non sono salite, e una città di pianura resta piatta
        let larga = liscia(&liscia(&z, 30), 20);
        let z: Vec<f64> = liscia(&liscia(&z, 9), 6)
            .iter()
            .zip(larga)
            .map(|(a, b)| {
                let r = a - b;
                b + r * (1.0 - (4.0 / r.abs().max(4.0)).powi(2))
            })
            .collect();
        let lim: Vec<f64> = (0..n)
            .map(|i| {
                PASSO
                    * match t.pezzo(i as f64 * PASSO).scena {
                        Scena::Autostrada | Scena::Superstrada => 0.055,
                        Scena::Svincolo => 0.07,
                        Scena::Statale | Scena::Lungomare => 0.09,
                        _ => 0.13,
                    }
            })
            .collect();
        let (mut su, mut giu) = (z.clone(), z);
        for i in 1..n {
            su[i] = su[i].clamp(su[i - 1] - lim[i], su[i - 1] + lim[i]);
        }
        for i in (0..n - 1).rev() {
            giu[i] = giu[i].clamp(giu[i + 1] - lim[i], giu[i + 1] + lim[i]);
        }
        let z: Vec<f64> = su.iter().zip(giu).map(|(a, b)| (a + b) / 2.0).collect();
        Profilo { z: liscia(&z, 3).into_iter().map(|v| v as f32).collect() }
    }
    pub fn piatto(&self) -> bool {
        self.z.len() < 2
    }
    /// La quota vera al metro `m`.
    pub fn quota(&self, m: f64) -> f64 {
        if self.piatto() {
            return 0.0;
        }
        let u = (m / PASSO).clamp(0.0, (self.z.len() - 1) as f64);
        let i = (u as usize).min(self.z.len() - 2);
        let (a, b) = (self.z[i] as f64, self.z[i + 1] as f64);
        a + (b - a) * (u - i as f64)
    }
    /// La pendenza vera al metro `m` (0,08 = 8% in salita).
    pub fn pendenza(&self, m: f64) -> f64 {
        (self.quota(m + 25.0) - self.quota(m - 25.0)) / 50.0
    }
    /// L'altezza nel mondo del disegno (unità).
    pub fn z(&self, m: f64) -> f64 {
        self.quota(m) * U * CARICA
    }
}

/// Il terreno attorno a chi guarda: una griglia ferma nel mondo, liscia fra un nodo e l'altro.
#[derive(Debug)]
pub struct Rilievo {
    x0: f64,
    y0: f64,
    z: Vec<f32>,
    qui: [f64; 2],
}

impl Rilievo {
    /// Attorno a (x, y), con chi guarda al punto `s` della strada. `mare` = metri dentro l'acqua
    /// (negativi fuori) nel punto, se è vicina.
    pub fn nuovo(
        p: &Profilo,
        g: &Geo,
        um: f64,
        s: f64,
        x: f64,
        y: f64,
        mare: impl Fn(f64, f64) -> Option<f64>,
    ) -> Rilievo {
        let c0 = |v: f64| ((v / CELLA).round() - N as f64 / 2.0) * CELLA;
        let (x0, y0) = (c0(x), c0(y));
        const OGNI: f64 = 120.0;
        let raggio = N as f64 / 2.0 * CELLA * 1.6;
        let mut v: Vec<[f32; 3]> = vec![];
        let (a, b) = (((s - raggio) / OGNI).floor() as i64, ((s + raggio) / OGNI).ceil() as i64);
        for k in a..=b {
            let q = g.at(k as f64 * OGNI);
            v.push([(q.x - x0) as f32, (q.y - y0) as f32, p.z(k as f64 * OGNI / um) as f32]);
        }
        let mut z = vec![0f32; N * N];
        for j in 0..N {
            for i in 0..N {
                let (px, py) = ((i as f64 * CELLA) as f32, (j as f64 * CELLA) as f32);
                // ogni punto della strada pesa per quanto è vicino: sulla strada è la sua quota
                let (mut w, mut h, mut m) = (0f32, 0f32, f32::MAX);
                for q in &v {
                    let (dx, dy) = (q[0] - px, q[1] - py);
                    let r = dx * dx + dy * dy;
                    m = m.min(r);
                    let k = 1.0 / (r + 1800.0);
                    let k = k * k;
                    w += k;
                    h += k * q[2];
                }
                let mut h = h / w;
                if let Some(e) = mare(x0 + px as f64, y0 + py as f64) {
                    // dalla strada si scende fino alla riva
                    let (e, d) = ((-e * U).max(0.0), (m.sqrt() as f64 - 14.0 * U).max(0.0));
                    h *= if d <= 0.0 { 1.0 } else { (e / (e + d)) as f32 };
                }
                z[j * N + i] = h;
            }
        }
        Rilievo { x0, y0, z, qui: [x, y] }
    }
    /// Va ancora bene per chi sta in (x, y)?
    pub fn vale(&self, x: f64, y: f64) -> bool {
        (x - self.qui[0]).hypot(y - self.qui[1]) < 9.0 * CELLA
    }
    #[inline]
    fn dove(&self, x: f64, y: f64) -> (usize, f64, f64) {
        let m = (N - 1) as f64 - 1e-6;
        let (u, v) = (((x - self.x0) / CELLA).clamp(0.0, m), ((y - self.y0) / CELLA).clamp(0.0, m));
        (v as usize * N + u as usize, u.fract(), v.fract())
    }
    /// L'altezza del terreno; fuori dalla griglia, quella del bordo.
    #[inline]
    pub fn a(&self, x: f64, y: f64) -> f64 {
        let (k, u, v) = self.dove(x, y);
        let q = [self.z[k], self.z[k + 1], self.z[k + N], self.z[k + N + 1]].map(f64::from);
        (q[0] * (1.0 - u) + q[1] * u) * (1.0 - v) + (q[2] * (1.0 - u) + q[3] * u) * v
    }
    /// L'altezza e di quanto sale andando a est e a nord.
    #[inline]
    pub fn versante(&self, x: f64, y: f64) -> (f64, f64, f64) {
        let (k, u, v) = self.dove(x, y);
        let q = [self.z[k], self.z[k + 1], self.z[k + N], self.z[k + N + 1]].map(f64::from);
        let (a, b) = (q[0] * (1.0 - u) + q[1] * u, q[2] * (1.0 - u) + q[3] * u);
        let est = (q[1] - q[0]) * (1.0 - v) + (q[3] - q[2]) * v;
        (a * (1.0 - v) + b * v, est / CELLA, (b - a) / CELLA)
    }
    #[inline]
    pub fn dentro(&self, x: f64, y: f64) -> bool {
        let l = (N - 1) as f64 * CELLA;
        x > self.x0 && y > self.y0 && x < self.x0 + l && y < self.y0 + l
    }
}

/// Quello che il terreno copre: la distanza del suolo in ogni pixel, e dove comincia a esserci
/// qualcosa dietro un dosso.
#[derive(Debug)]
pub struct Velo {
    pub t: Vec<f32>,
    pub da: f64,
}

impl Camera {
    /// La stessa cinepresa sopra il terreno: `(x, y)` è il punto che guardava.
    pub fn sopra(mut self, r: &Option<Arc<Rilievo>>, x: f64, y: f64) -> Camera {
        let Some(r) = r else { return self };
        self.cam[2] += r.a(x, y);
        // mai sotto terra: si alza con tutta l'inquadratura
        let min = r.a(self.cam[0], self.cam[1]) + 13.0;
        self.cam[2] = self.cam[2].max(min);
        self.rilievo = Some(r.clone());
        self
    }
    /// Il suolo sotto una cosa a distanza `d` si vede davvero in quel pixel? Dietro un dosso no, e
    /// allora lì non cade nemmeno la sua ombra.
    pub fn appoggia(&self, x: f64, y: f64, d: f64) -> bool {
        let Some(v) = &self.velo else { return true };
        if d < v.da || x < 0.0 || y < 0.0 || x >= self.w as f64 || y >= self.h as f64 {
            return true;
        }
        v.t.get(y as usize * self.w + x as usize).is_none_or(|t| (*t as f64 - d).abs() < 24.0 + d * 0.05)
    }
    /// Inclina lo sguardo in su di `a` radianti, dal posto dov'è.
    pub fn guarda_su(mut self, a: f64) -> Camera {
        let (s, c) = a.sin_cos();
        let (f, u) = (self.f3, self.u3);
        self.f3 = [0, 1, 2].map(|k| f[k] * c + u[k] * s);
        self.u3 = [0, 1, 2].map(|k| u[k] * c - f[k] * s);
        self.yh = (self.cy + self.f3[2] * self.f / self.u3[2]).ceil() as i64;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tratto() -> Tratto {
        let q: Vec<String> =
            (0..81).map(|i| format!("{}", if (30..40).contains(&i) { 900 } else { 100 + i })).collect();
        Tratto::da_json(&format!(
            r#"{{"da":"A","a":"B","m":4000,"x":[0,4000],"y":[0,0],"quota":{{"p":50,"z":[{}]}},
            "pezzi":[{{"da":0,"a":1480,"t":"statale","c":1,"lim":90}},{{"da":1480,"a":2020,"t":"statale","c":1,"lim":90,"gal":1}},{{"da":2020,"a":4000,"t":"statale","c":1,"lim":90}}]}}"#,
            q.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn la_galleria_non_scala_il_monte_e_le_pendenze_sono_da_strada() {
        let p = Profilo::nuovo(&tratto());
        assert!((p.quota(1750.0) - 135.0).abs() < 4.0, "{}", p.quota(1750.0));
        for m in 0..400 {
            assert!(p.pendenza(m as f64 * 10.0).abs() < 0.095);
        }
        assert!(Profilo::nuovo(&Tratto { m: 1000.0, ..Default::default() }).piatto());
    }

    #[test]
    fn il_terreno_passa_per_la_strada_e_scende_al_mare() {
        let t = tratto();
        let p = Profilo::nuovo(&t);
        let g = Geo::new(&t.linea, |_| 6.0);
        let um = g.l / t.m;
        let s = 800.0 * um;
        let a = g.at(s);
        let r = Rilievo::nuovo(&p, &g, um, s, a.x, a.y, |_, y| Some(-(y / U + 100.0)));
        for k in -20..20 {
            let q = g.at(s + k as f64 * 100.0);
            let (v, z) = (p.z((s + k as f64 * 100.0) / um), r.a(q.x, q.y));
            assert!((v - z).abs() < 8.0, "{v} {z}");
        }
        // cento metri a sud c'è l'acqua
        assert!(r.a(a.x, a.y - 110.0 * U).abs() < 1.0);
        assert!(r.vale(a.x + 100.0, a.y) && !r.vale(a.x + 5000.0, a.y));
    }
}
