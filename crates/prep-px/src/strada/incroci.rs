//! Le strade che si staccano dalla nostra o la attraversano, e le rotonde: dove sono, verso dove
//! vanno e quanto sono larghe lo dice il file; asfalto, strisce e linee d'arresto seguono il Codice.

use super::colori::Tavolozza;
use super::dati::{Scena, Tratto};
use super::geo::{Geo, PS, U};
use super::sezione::Sez;
use crate::js::{hash, modp};
use crate::scene::h2;

/// Quanto se ne disegna oltre il bordo della nostra strada (unità).
const LUNGA: f64 = 46.0 * U;
/// Il raggio degli spigoli.
const RAGGIO: f64 = 58.0;

/// L'imbocco di una strada laterale.
#[derive(Clone, Copy, Debug)]
pub struct Bocca {
    pub s: f64,
    pub sinistra: bool,
    o: [f64; 2],
    u: [f64; 2],
    /// mezza larghezza
    pub w: f64,
    /// quanto è storta rispetto alla nostra (1 = perpendicolare)
    seno: f64,
}

/// Una rotonda: centro, raggio della linea percorsa, dove comincia e dove finisce.
#[derive(Clone, Copy, Debug)]
pub struct Giro {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub s0: f64,
    pub s1: f64,
}

#[derive(Default)]
pub struct Incroci {
    pub bocche: Vec<Bocca>,
    pub giri: Vec<Giro>,
    /// per ogni campione: la prima bocca vicina e quante, e la rotonda (più uno)
    vicine: Vec<(u32, u8, u8)>,
}

impl Bocca {
    /// (quanto si è oltre il bordo della nostra strada, di lato dal centro della via); `bordo` = metà
    /// asfalto nostro da quella parte.
    #[inline]
    fn dentro(&self, x: f64, y: f64, bordo: f64) -> (f64, f64) {
        let (px, py) = (x - self.o[0], y - self.o[1]);
        (px * self.u[0] + py * self.u[1] - bordo / self.seno, px * self.u[1] - py * self.u[0])
    }
    /// Mezza larghezza a `a` oltre il bordo: gli spigoli sono tondi.
    #[inline]
    fn mezza(&self, a: f64) -> f64 {
        let k = (RAGGIO - a).clamp(0.0, RAGGIO);
        self.w + RAGGIO - (RAGGIO * RAGGIO - k * k).max(0.0).sqrt()
    }
}

impl Incroci {
    pub fn nuovi(t: &Tratto, g: &Geo, um: f64) -> Incroci {
        let mut o = Incroci::default();
        for &[m, gradi, largo] in &t.incroci {
            let s = m * um;
            let a = g.at(s);
            let (sn, cs) = gradi.to_radians().sin_cos();
            // da nord in senso orario a (est, nord)
            let u = [sn, cs];
            let seno = a.h.cos() * u[1] - a.h.sin() * u[0];
            if seno.abs() < 0.34 || t.pezzo(m).galleria || t.pezzo(m).ponte || t.pezzo(m).scena.veloce() {
                continue;
            }
            let w = (largo * U / 2.0).clamp(22.0, 60.0);
            o.bocche.push(Bocca { s, sinistra: seno > 0.0, o: [a.x, a.y], u, w, seno: seno.abs() });
        }
        o.bocche.sort_by(|a, b| a.s.total_cmp(&b.s));
        for &[x, y, r, a, b] in &t.rotonde {
            o.giri.push(Giro { x: x * U, y: y * U, r: r * U, s0: a * um, s1: b * um });
        }
        if o.bocche.is_empty() && o.giri.is_empty() {
            return o;
        }
        o.vicine = (0..g.n())
            .map(|i| {
                let s = i as f64 * PS;
                let a = o.bocche.partition_point(|b| b.s < s - 420.0);
                let n = o.bocche[a..].iter().take_while(|b| b.s < s + 420.0).count().min(250);
                let k = o.giri.iter().position(|q| s > q.s0 - 30.0 * U && s < q.s1 + 30.0 * U).map_or(0, |k| k + 1);
                (a as u32, n as u8, k.min(255) as u8)
            })
            .collect();
        o
    }

    fn vicine(&self, i: usize) -> &[Bocca] {
        self.vicine.get(i).map_or(&[], |v| &self.bocche[v.0 as usize..v.0 as usize + v.1 as usize])
    }

    pub fn giro(&self, i: usize) -> Option<&Giro> {
        self.vicine.get(i).and_then(|v| (v.2 > 0).then(|| &self.giri[v.2 as usize - 1]))
    }

    /// Quanto prima dell'incrocio in `s` ci si ferma: prima della strada che attraversa.
    pub fn arretra(&self, s: f64) -> f64 {
        let i = self.bocche.partition_point(|b| b.s < s - 10.0 * U);
        let w = self.bocche[i..].iter().take_while(|b| b.s < s + 10.0 * U).map(|b| b.w + 40.0).fold(0.0, f64::max);
        w.max(24.0)
    }

    /// Lì (campione `i`, punto del mondo) si passa con una strada laterale? `m` = margine.
    pub fn libero(&self, i: usize, x: f64, y: f64, sinistra: bool, m: f64) -> bool {
        let giro = self.giro(i).is_some_and(|q| (x - q.x).hypot(y - q.y) < q.r + 40.0 + m);
        !giro
            && !self.vicine(i).iter().filter(|b| b.sinistra == sinistra).any(|b| {
                let (a, l) = b.dentro(x, y, 0.0);
                a > 0.0 && a < LUNGA + 60.0 && l.abs() < b.w + 14.0 + m
            })
    }

    /// Le strisce dei bordi si interrompono davanti a un imbocco.
    #[inline]
    pub fn aperto(&self, i: usize, x: f64, y: f64, sinistra: bool) -> bool {
        self.vicine(i).iter().any(|b| b.sinistra == sinistra && b.dentro(x, y, 0.0).1.abs() < b.w + 20.0)
    }

    /// Il colore del suolo fuori dal nostro asfalto, se lì c'è una strada laterale o una rotonda.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn suolo(
        &self,
        i: usize,
        d: f64,
        x: f64,
        y: f64,
        k: f64,
        nz: f64,
        z: &Sez,
        scena: Scena,
        tav: &Tavolozza,
    ) -> Option<u32> {
        let v = self.vicine.get(i)?;
        let asfalto = |fine: bool| -> u32 {
            if scena == Scena::Centro {
                return if nz > 0.5 { 0x83817c } else { 0x7b7974 };
            }
            if nz > 0.92 {
                0x6c6f75
            } else if nz < 0.06 || fine {
                0x52555b
            } else {
                0x5e6168
            }
        };
        if let Some(g) = self.giro(i) {
            let r = (x - g.x).hypot(y - g.y);
            let largo = (z.sx + z.dx) / 2.0;
            let isola = (g.r - largo).max(20.0);
            if r < isola {
                return Some(if r > isola - 5.0 {
                    0xd8d4ca
                } else if r < isola * 0.42 {
                    // un'aiuola fiorita in mezzo
                    let q = h2((x / 7.0).floor(), (y / 7.0).floor());
                    if k < 6.0 && q > 0.7 {
                        [0xe2574a, 0xf2c23c, 0xf6eee2][(q * 1000.0) as usize % 3]
                    } else {
                        tav.chioma[1]
                    }
                } else {
                    tav.erba[if nz > 0.9 {
                        0
                    } else if nz < 0.12 {
                        2
                    } else {
                        1
                    }]
                });
            }
            if r < g.r + largo {
                return Some(asfalto(false));
            }
        }
        if v.1 == 0 {
            return None;
        }
        let sin = d > 0.0;
        let bordo = if sin { z.sx } else { z.dx };
        let urbana = scena.urbana();
        let mut lato = None;
        for b in self.vicine(i).iter().filter(|b| b.sinistra == sin) {
            let (a, l) = b.dentro(x, y, bordo);
            if a < -30.0 || a > LUNGA {
                continue;
            }
            let h = b.mezza(a);
            let q = l.abs();
            if q < h {
                const B: u32 = 0xf4f2ea;
                if k < 9.0 && b.w > 26.0 && scena != Scena::Centro {
                    if urbana && a > 14.0 && a < 46.0 && q < b.w && modp(l + b.w, 14.0) < 7.0 {
                        return Some(B);
                    }
                    // chi arriva dalla laterale si ferma: linea sulla sua metà
                    let f = if urbana { 54.0 } else { 10.0 };
                    if a > f && a < f + 6.0 && l < -1.0 && q < b.w {
                        return Some(B);
                    }
                    if b.w >= 40.0 && a > f + 20.0 && q < 1.4f64.max(k * 0.42) && modp(a, 90.0) < 40.0 {
                        return Some(B);
                    }
                }
                return Some(asfalto(false));
            }
            if urbana && a > 0.0 {
                if q < h + 4.0 {
                    lato = Some(0xc4c0b6);
                } else if q < h + 28.0 && a > 40.0 {
                    lato = lato.or(Some(if nz > 0.5 { 0xbab4a8 } else { 0xb2aca0 }));
                }
            }
        }
        lato
    }

    /// Le strisce pedonali davanti a un incrocio importante, dove non lo dice il file.
    pub fn strisce(&self, t: &Tratto, um: f64) -> Vec<f64> {
        let mut v: Vec<f64> = vec![];
        for b in &self.bocche {
            let s = b.s - b.w - 34.0;
            if b.w >= 40.0
                && t.pezzo(b.s / um).scena.urbana()
                && s > 0.0
                && v.last().is_none_or(|u| s - u > 70.0 * U)
                && hash(b.s) > 0.25
            {
                v.push(s);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tratto() -> Tratto {
        Tratto::da_json(
            r#"{"da":"A","a":"B","m":1000,"x":[0,1000],"y":[0,0],
            "pezzi":[{"da":0,"a":1000,"t":"locale","c":1,"lim":50,"urb":1}],
            "incroci":[[300,0,8],[600,180,6],[700,85,6]],"rotonde":[[500,20,20,480,520]]}"#,
        )
        .unwrap()
    }

    #[test]
    fn la_laterale_sta_dalla_sua_parte() {
        let t = tratto();
        let g = Geo::new(&t.linea, |_| 6.0);
        let um = g.l / t.m;
        let q = Incroci::nuovi(&t, &g, um);
        // quella quasi parallela non è un incrocio
        assert_eq!(q.bocche.len(), 2);
        assert!(q.bocche[0].sinistra && !q.bocche[1].sinistra);
        let i = (300.0 * um / PS) as usize;
        let a = g.pt(300.0 * um, 90.0);
        assert!(!q.libero(i, a.x, a.y, true, 0.0));
        let a = g.pt(300.0 * um, -90.0);
        assert!(q.libero(i, a.x, a.y, false, 0.0));
        assert!(q.arretra(300.0 * um) > q.bocche[0].w);
        assert!(q.giro((500.0 * um / PS) as usize).is_some());
        let r = t.ritorno();
        assert_eq!(r.incroci[0][0], 300.0);
        assert_eq!((r.rotonde[0][3], r.rotonde[0][4]), (480.0, 520.0));
    }
}
