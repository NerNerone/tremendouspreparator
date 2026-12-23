//! Dal mezzo allo schermo: gli effetti si attaccano allo sprite così come è disegnato (stessa
//! scala, stesso lato a passi, stesso fotogramma) e, dietro la coda, seguono la prospettiva.

use super::tela::{Tela, P2};
use super::FxCar;
use crate::draw::{fotogramma, lod, lod2, vista, SkinOpt};
use crate::models::agganci::{agganci, Agganci, Posa8};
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
    pub car: &'a FxCar,
    pub a: &'static Agganci,
    pub q: &'static Posa8,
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
    pub fn new(c: &'a Camera, car: &'a FxCar, t: f64) -> Option<Vista<'a>> {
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
        let f = car.fr.unwrap_or_else(|| fotogramma(car.skin, t, car.i));
        Some(Vista {
            c,
            car,
            a,
            q: &a.pose[f as usize % 8],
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
    /// Vero se la parte del mezzo in quel verso (x, y) guarda la cinepresa.
    pub fn davanti(&self, x: f64, y: f64) -> bool {
        x * self.v[0] + y * self.v[1] > 0.0
    }
    /// Da che parte resta indietro l'aria sullo schermo: -1 a sinistra, 1 a destra, 0 di fronte.
    pub fn indietro(&self) -> f64 {
        -self.r[0]
    }
    /// Verso di marcia (com'è disegnato).
    pub fn verso(&self) -> (f64, f64) {
        (self.ch, self.sh)
    }
    /// Come è disegnato il mezzo, `i` pose fa.
    pub fn opzioni(&self, t: f64, i: u32) -> SkinOpt {
        let c = self.car;
        SkinOpt {
            skin: crate::draw::skin_id(c.skin),
            c: c.c,
            v: c.v,
            i: c.i,
            yaw: c.yaw,
            s: Some(self.s),
            fr: Some((c.fr.unwrap_or_else(|| fotogramma(c.skin, t, c.i)) + 16 - i * 2) % 8),
            ..Default::default()
        }
    }
    /// Il riquadro del mezzo sullo schermo, senza i balzi del passo.
    pub fn riquadro(&self) -> (f64, f64, f64, f64) {
        let (az, el) = (self.v[1].atan2(self.v[0]), self.v[2].clamp(-1.0, 1.0).asin());
        let (x0, y0, x1, y1, _) = self.a.riquadro(az, el);
        let (s, o) = (self.s, self.o);
        (o.x + x0 * s, o.y + y0 * s, o.x + x1 * s, o.y + y1 * s)
    }
    /// La riga dello schermo dove il mezzo tocca terra (o ci fa ombra).
    pub fn suolo(&self) -> f64 {
        self.o.y
    }
    /// Una tela attorno ai punti del modello, con un margine in unità.
    pub fn tela(&self, pt: &[V3], m: f64) -> Tela {
        let v: Vec<P2> = pt.iter().map(|p| self.v(*p)).collect();
        Tela::attorno(self.c, &v, m * self.s + 3.0)
    }
    /// Il mezzo è (almeno per metà) nel quadro.
    pub fn nel_quadro(&self) -> bool {
        self.o.x > 0.0 && self.o.x < self.c.w as f64 && self.o.y > 0.0 && self.o.y < self.c.h as f64 + 20.0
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
