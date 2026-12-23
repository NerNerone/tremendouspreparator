//! Dal mezzo allo schermo: la piazzola e gli attrezzi si attaccano allo sprite così come è disegnato (stessa
//! scala, stesso lato a passi, stesso fotogramma) e, dietro la coda, seguono la prospettiva.

use super::tela::{Tela, P2};
use super::Fermo;
use crate::draw::{lod, lod2, vista};
use crate::models::agganci::{agganci, Agganci};
use crate::scene::{Camera, Proj};
use crate::sol::{cross, dot, V3};

/// Come sta al mondo un mezzo: ogni effetto ha un'idea per ciascuna famiglia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Famiglia {
    Ruote,
    Zampe,
    /// striscia, scivola o galleggia
    Striscia,
    Vola,
}

/// La famiglia di un mezzo (la vasca viaggia sulla sua acqua).
pub fn famiglia(id: &str) -> Famiglia {
    match id {
        "razzo" | "aereo" | "ufo" | "pesce" => Famiglia::Vola,
        "lumaca" | "papera" | "pinguino" | "vasca" => Famiglia::Striscia,
        "mucca" | "cavallo" | "unicorno" | "patrick" | "carletto" | "signorina" | "drago" | "tartaruga"
        | "orsogufo" => Famiglia::Zampe,
        _ => Famiglia::Ruote,
    }
}

pub(super) struct Vista<'a> {
    pub c: &'a Camera,
    pub car: &'a Fermo,
    pub a: &'static Agganci,
    pub fam: Famiglia,
    /// pixel per unità del modello
    pub s: f64,
    o: Proj,
    r: V3,
    u: V3,
    /// verso la cinepresa, nel riferimento del mezzo
    v: V3,
    ch: f64,
    sh: f64,
    coda: f64,
    /// il fianco dalla parte di chi guarda: -1 destra, 1 sinistra
    pub vicino: f64,
}

impl<'a> Vista<'a> {
    pub fn new(c: &'a Camera, car: &'a Fermo) -> Option<Vista<'a>> {
        let o = c.proj(car.x, car.y, 0.0)?;
        // fuori dal quadro di molto: niente da disegnare
        let m = 130.0 * o.s + 40.0;
        if o.x < -m || o.x > c.w as f64 + m || o.y < -m || o.y > c.h as f64 + m {
            return None;
        }
        let s = car.s.unwrap_or(if car.big { lod2(o.s) } else { lod(o.s) });
        let h = car.h + car.yaw;
        let ((_, az), (_, el)) = vista(c, car.x, car.y, 0.0, h);
        let ((sa, ca), (se, ce)) = (az.sin_cos(), el.sin_cos());
        let v = [ce * ca, ce * sa, se];
        let r = [-sa, ca, 0.0];
        let u = cross(r, [-v[0], -v[1], -v[2]]);
        let a = agganci(car.skin);
        Some(Vista {
            c,
            car,
            a,
            fam: famiglia(car.skin),
            s,
            o,
            r,
            u,
            v,
            ch: h.cos(),
            sh: h.sin(),
            coda: a.retro.min(-8.0),
            vicino: if sa < 0.0 { -1.0 } else { 1.0 },
        })
    }
    fn orto(&self, p: V3) -> P2 {
        (self.o.x + dot(p, self.r) * self.s, self.o.y - dot(p, self.u) * self.s)
    }
    /// Il punto del modello (x avanti, y a sinistra, z in alto) sullo schermo.
    pub fn p(&self, x: f64, y: f64, z: f64) -> P2 {
        if x >= self.coda {
            return self.orto([x, y, z]);
        }
        let a = self.orto([self.coda, y, z]);
        let m = |x: f64| {
            let car = self.car;
            self.c.proj(car.x + self.ch * x - self.sh * y, car.y + self.sh * x + self.ch * y, z)
        };
        match (m(self.coda), m(x)) {
            // la scala dello sprite, a passi, corregge quella della prospettiva
            (Some(b), Some(q)) => {
                let k = self.s / self.o.s;
                (a.0 + (q.x - b.x) * k, a.1 + (q.y - b.y) * k)
            }
            _ => self.orto([x, y, z]),
        }
    }
    pub fn v(&self, p: V3) -> P2 {
        self.p(p[0], p[1], p[2])
    }
    /// Profondità del punto.
    fn prof(&self, p: V3) -> f64 {
        self.o.d - dot(p, self.v)
    }
    /// Profondità di ciò che resta dietro fino a `x`: mai davanti a questo mezzo, né a chi segue.
    pub fn dietro(&self, x: f64) -> f64 {
        // un po' più in là: chi segue da vicino resta davanti alla scia
        self.prof([x - 12.0, 0.0, 0.0]).max(self.o.d + 0.5)
    }
    /// Subito sotto e subito sopra lo sprite.
    pub fn sotto(&self) -> f64 {
        self.o.d + 0.4
    }
    pub fn sopra(&self) -> f64 {
        self.o.d - 0.4
    }
    /// Di quanto girarsi, rispetto al mezzo, per guardare la cinepresa.
    pub fn verso_occhio(&self) -> f64 {
        self.v[1].atan2(self.v[0])
    }
    /// Verso di marcia (com'è disegnato).
    pub fn verso(&self) -> (f64, f64) {
        (self.ch, self.sh)
    }
    /// Una tela attorno ai punti del modello, con un margine in unità.
    pub fn tela(&self, pt: &[V3], m: f64) -> Tela {
        let v: Vec<P2> = pt.iter().map(|p| self.v(*p)).collect();
        Tela::attorno(self.c, &v, m * self.s + 3.0)
    }
    /// Da vicino (tutti i particolari).
    pub fn fine(&self) -> bool {
        self.s >= 0.5
    }
    /// Da lontano (solo il segno essenziale).
    pub fn lontano(&self) -> bool {
        self.s < 0.3
    }
    /// Quanti pezzi disegnare di `n`, secondo la distanza.
    pub fn quanti(&self, n: usize) -> usize {
        if self.fine() {
            n
        } else if self.lontano() {
            n.div_ceil(3)
        } else {
            (n * 2).div_ceil(3)
        }
    }
}
