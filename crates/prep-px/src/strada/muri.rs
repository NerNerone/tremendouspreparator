//! Superfici piane in vera prospettiva: facciate, tetti, barriere, volte. Ogni pixel chiede alla
//! trama il suo colore, come il pavimento: niente sprite a scatti e niente memoria occupata.

use super::testo::{accorcia, largo, largo3, scrivi, scrivi3};
use crate::canvas::{rgb, Frame};
use crate::scene::{tint, Camera};
use crate::sol::{add, cross, dot, mul, sub, Sky, V3};

/// Un rettangolo nello spazio: angolo, lati (versori ortogonali) e misure.
#[derive(Clone, Copy, Debug)]
pub struct Piano {
    pub o: V3,
    pub u: V3,
    pub v: V3,
    pub lu: f64,
    pub lv: f64,
    /// quanto sale a ogni unità di `u` (i muretti seguono la strada)
    pub pend: f64,
    /// la linea del suolo: a `u` = 0 e quanto sale; sotto non si disegna
    pub terra: Option<[f64; 2]>,
}

/// Quello che di solito non serve dire.
pub const DRITTO: Piano =
    Piano { o: [0.0; 3], u: [1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0], lu: 0.0, lv: 0.0, pend: 0.0, terra: None };

impl Piano {
    pub fn p(&self, a: f64, b: f64) -> V3 {
        add(self.o, add(mul(self.u, a), mul(self.v, b + self.pend * a)))
    }
    /// Il muretto appoggiato al terreno: segue la strada che sale.
    pub fn posa(mut self, c: &Camera) -> Piano {
        let b = add(self.o, mul(self.u, self.lu));
        let (za, zb) = (c.terra(self.o[0], self.o[1]), c.terra(b[0], b[1]));
        self.o[2] += za;
        self.pend = (zb - za) / self.lu.max(0.01);
        self
    }
    /// Il muro dritto di una casa in pendenza: il terreno ne copre un angolo, l'altro ha le fondamenta.
    pub fn piantato(mut self, c: &Camera) -> Piano {
        if c.rilievo.is_some() {
            let b = add(self.o, mul(self.u, self.lu));
            let (za, zb) = (c.terra(self.o[0], self.o[1]), c.terra(b[0], b[1]));
            self.terra = Some([za - self.o[2], (zb - za) / self.lu.max(0.01)]);
        }
        self
    }
    /// Quello che resta fra il muro dritto e il terreno che scende.
    pub fn fondamenta(&self, fr: &mut Frame, c: &Camera, sky: Sky, col: u32) {
        let Some([a, k]) = self.terra else { return };
        let giu = -a.min(a + k * self.lu);
        if giu > 0.8 {
            let mut q = Piano { lv: giu, terra: Some([a + giu, k]), ..*self };
            q.o[2] -= giu;
            riempi(fr, c, sky, &q, |_, _, _| col);
        }
    }
    /// Il lato da cui sta la cinepresa rispetto alla normale u×v.
    pub fn davanti(&self, c: &Camera) -> bool {
        dot(cross(self.u, self.v), sub(c.cam, self.o)) > 0.0
    }
}

/// Un punto sullo schermo, se sta davanti alla cinepresa.
pub fn vedi(c: &Camera, p: V3) -> Option<[f64; 3]> {
    let v = sub(p, c.cam);
    let z = dot(v, c.f3);
    (z > 6.0).then(|| [c.cx + c.f * dot(v, c.r3) / z, c.cy - c.f * dot(v, c.u3) / z, z])
}

/// La profondità di un punto (anche dietro la cinepresa).
pub fn fondo(c: &Camera, p: V3) -> f64 {
    dot(sub(p, c.cam), c.f3)
}

/// Riempie il piano: `trama(u, v, unità per pixel)` dà il colore del mondo, 0 = vuoto.
pub fn riempi(fr: &mut Frame, c: &Camera, sky: Sky, q: &Piano, mut trama: impl FnMut(f64, f64, f64) -> u32) {
    // gli angoli davanti alla cinepresa (tagliati al piano vicino)
    let an = [q.p(0.0, 0.0), q.p(q.lu, 0.0), q.p(q.lu, q.lv), q.p(0.0, q.lv)];
    const Z: f64 = 6.0;
    let mut pol: Vec<[f64; 2]> = Vec::with_capacity(6);
    let sch = |p: V3| {
        let v = sub(p, c.cam);
        let z = dot(v, c.f3).max(Z);
        [c.cx + c.f * dot(v, c.r3) / z, c.cy - c.f * dot(v, c.u3) / z]
    };
    for i in 0..4 {
        let (a, b) = (an[i], an[(i + 1) % 4]);
        let (za, zb) = (fondo(c, a), fondo(c, b));
        if za >= Z {
            pol.push(sch(a));
        }
        if (za >= Z) != (zb >= Z) {
            let k = (Z - za) / (zb - za);
            pol.push(sch(add(a, mul(sub(b, a), k))));
        }
    }
    if pol.len() < 3 {
        return;
    }
    let (w, h) = (fr.w as i64, fr.h as i64);
    let y0 = pol.iter().fold(1e9f64, |m, p| m.min(p[1])).max(0.0) as i64;
    let y1 = (pol.iter().fold(-1e9f64, |m, p| m.max(p[1])).ceil().min(h as f64)) as i64;
    let n = cross(q.u, q.v);
    let oc = sub(q.o, c.cam);
    let num = dot(n, oc);
    let (a0, b0) = (-dot(oc, q.u), -dot(oc, q.v));
    let mut last = (u32::MAX, 0u32);
    for y in y0..y1 {
        let yc = y as f64 + 0.5;
        let (mut lo, mut hi) = (1e9f64, -1e9f64);
        for i in 0..pol.len() {
            let (p, r) = (pol[i], pol[(i + 1) % pol.len()]);
            if (p[1] <= yc) != (r[1] <= yc) {
                let x = p[0] + (yc - p[1]) / (r[1] - p[1]) * (r[0] - p[0]);
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        // i centri dei pixel fra lo e hi
        let xa = ((lo - 0.5).ceil().max(0.0)) as i64;
        let xb = ((hi - 0.5).ceil().min(w as f64)) as i64;
        if xa >= xb {
            continue;
        }
        // la direzione del raggio cresce di `r3` a ogni pixel: conti fatti una volta per riga
        let dv = add(mul(c.f3, c.f), add(mul(c.u3, c.cy - yc), mul(c.r3, xa as f64 + 0.5 - c.cx)));
        let (mut nd, mut ud, mut vd) = (dot(n, dv), dot(q.u, dv), dot(q.v, dv));
        let (nr, ur, vr) = (dot(n, c.r3), dot(q.u, c.r3), dot(q.v, c.r3));
        let riga = &mut fr.px[(y * w + xa) as usize..(y * w + xb) as usize];
        for px in riga {
            let t = num / nd;
            let a = a0 + ud * t;
            let b = b0 + vd * t - q.pend * a;
            nd += nr;
            ud += ur;
            vd += vr;
            if t <= 0.0 || t.is_nan() || q.terra.is_some_and(|g| b < g[0] + g[1] * a) {
                continue;
            }
            let col = trama(a.clamp(0.0, q.lu), b.clamp(0.0, q.lv), t);
            if col == 0 {
                continue;
            }
            if col != last.0 {
                last = (col, tint(col, sky));
            }
            *px = last.1;
        }
    }
}

/// Un filo scuro fra due punti dello spazio: il contorno, come negli sprite.
pub fn filo(fr: &mut Frame, c: &Camera, a: V3, b: V3, col: u32) {
    if let (Some(p), Some(q)) = (vedi(c, a), vedi(c, b)) {
        // non serve disegnare fuori dal quadro
        let (w, h) = (fr.w as f64, fr.h as f64);
        let (x0, x1) = (p[0].min(q[0]), p[0].max(q[0]));
        let (y0, y1) = (p[1].min(q[1]), p[1].max(q[1]));
        if x1 < 0.0 || y1 < 0.0 || x0 > w || y0 > h || x1 - x0 > 4.0 * w || y1 - y0 > 4.0 * h {
            return;
        }
        let n = (x1 - x0).max(y1 - y0).ceil().max(1.0);
        for i in 0..=n as i64 {
            let k = i as f64 / n;
            let (x, y) = (p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k);
            fr.put(x.floor() as i64, y.floor() as i64, col);
        }
    }
}

/// Un nome scritto lungo una fascia orizzontale del piano, fra le quote `z0` e `z1`: lettere
/// dritte che seguono la pendenza, alla grandezza più adatta. Dà false se non ci sta.
pub fn scritta(fr: &mut Frame, c: &Camera, q: &Piano, z0: f64, z1: f64, nome: &str, col: u32) -> bool {
    let m = (z0 + z1) / 2.0;
    let (Some(mut a), Some(mut b)) = (vedi(c, q.p(q.lu * 0.04, m)), vedi(c, q.p(q.lu * 0.96, m))) else {
        return false;
    };
    if a[0] > b[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let w = (b[0] - a[0]) as i64;
    let zm = (a[2] + b[2]) / 2.0;
    let alto = (z1 - z0) * c.f / zm;
    if w < 9 || alto < 5.0 || a[0] > fr.w as f64 || b[0] < 0.0 {
        return false;
    }
    let pend = (b[1] - a[1]) / (b[0] - a[0]);
    let grande = alto >= 8.5 && largo(nome) <= w;
    if grande {
        let sc = if alto >= 17.0 && largo(nome) * 2 <= w { 2 } else { 1 };
        let x = a[0] + (w - largo(nome) * sc) as f64 / 2.0;
        let y = a[1] + pend * (x - a[0]) - 3.5 * sc as f64;
        scrivi(fr, nome, x.round() as i64, y, col, sc, pend);
        return true;
    }
    let s = accorcia(nome, w, largo3);
    if s.chars().count() < 2 {
        return false;
    }
    let x = a[0] + (w - largo3(&s)) as f64 / 2.0;
    scrivi3(fr, &s, x.round() as i64, a[1] + pend * (x - a[0]) - 2.5, col, pend);
    true
}

/// Il colore di una scritta o di un filo con la luce del cielo.
pub fn luce(col: u32, sky: Sky) -> u32 {
    let v = tint(col, sky);
    v | rgb(0)
}
