//! Cielo, orizzonte e terreno della strada vera, pixel per pixel come nelle piste: ma la sezione
//! della strada, il fondo e i colori vengono dal file del tratto.

use super::colori::{Tavolozza, Terreno};
use super::dati::Scena;
use super::geo::{PS, U as UM};
use super::rilievo::Velo;
use super::sezione::{Mat, Sez};
use super::Strada;
use crate::js::{hash, modp, round};
use crate::scene::{h2, tint, volta, Camera, Layer, LT};
use crate::sol::{mix, Sky, EM};

/// Quanto è più in basso il terreno sotto un ponte (unità).
pub const SOTTO: f64 = 170.0;

fn odd(x: f64) -> bool {
    (x.floor() as i64) & 1 != 0
}

/// Segni sull'asfalto, per campione (bit).
pub const ZEBRA: u8 = 1;
pub const ARRESTO: u8 = 2;

/// Dove il raggio dalla cinepresa tocca il terreno: quanto è lontano, a che altezza e come pende lì.
/// Si parte da `da`; `None` se finisce in cielo.
#[inline]
fn suolo_in(r: &super::rilievo::Rilievo, cam: [f64; 3], v: [f64; 3], da: f64) -> Option<(f64, f64, f64, f64)> {
    let piano = v[0].hypot(v[1]);
    let qui = |t: f64| {
        let (x, y) = (cam[0] + v[0] * t, cam[1] + v[1] * t);
        let g = r.versante(x, y);
        (cam[2] + v[2] * t - g.0, g, r.dentro(x, y))
    };
    let mut t = da;
    let (mut su, mut g, mut dentro) = qui(t);
    if su < 0.0 && da > 0.0 {
        // partiti già sotto: si torna indietro
        t = da * 0.7;
        (su, g, dentro) = qui(t);
    }
    for _ in 0..80 {
        // un pelo d'altezza, più largo da lontano
        let basta = 0.04 + t * piano * 0.00006;
        if su <= basta {
            return Some((t, g.0, g.1, g.2));
        }
        if !dentro {
            // più in là è piatto come il bordo
            return (v[2] < -1e-6).then(|| ((g.0 - cam[2]) / v[2], g.0, 0.0, 0.0));
        }
        // quanto manca se il terreno continua così; mai più di un paio di celle alla volta
        let scende = g.1 * v[0] + g.2 * v[1] - v[2];
        let largo = (150.0 + t * piano * 0.12) / piano.max(1e-6);
        let passo = if scende > 1e-6 { (su / scende).min(largo) } else { largo };
        let (t1, s1) = (t + passo, qui(t + passo));
        if s1.0 >= 0.0 {
            t = t1;
            (su, g, dentro) = s1;
            continue;
        }
        // scavalcato: il punto sta fra i due
        let (mut a, mut b) = ((t, su), (t1, s1.0));
        for _ in 0..4 {
            let m = a.0 + (b.0 - a.0) * (a.1 / (a.1 - b.1)).clamp(0.05, 0.95);
            let q = qui(m);
            (t, g) = (m, q.1);
            if q.0.abs() <= basta {
                break;
            }
            if q.0 > 0.0 {
                a = (m, q.0);
            } else {
                b = (m, q.0);
            }
        }
        return Some((t, g.0, g.1, g.2));
    }
    Some((t, g.0, g.1, g.2))
}

impl Strada {
    /// Che cosa si vede all'orizzonte da `s`.
    fn orizzonte(&self, s: f64) -> impl Fn(f64, &mut [Option<Layer>; 2]) + '_ {
        let p = self.pezzo_u(s);
        let (f, _) = self.fondo(s, true);
        let tav = self.tavolozza(f);
        let verde = tav.chioma[1];
        let lontano = mix(verde, 0x9ab4c8, 0.55);
        let urbana = p.scena.urbana();
        // da che parte c'è il mare: lì l'orizzonte è acqua, o la terra di là della baia
        let i = self.camp(s);
        let coste = [self.riva_i(i, false).1 < 1e8, self.riva_i(i, true).1 < 1e8];
        let verso = self.geo.at(s).h;
        let vecchio = self.t.costa.is_empty() && p.scena == Scena::Lungomare;
        let monti = p.scena == Scena::Montagna;
        // le colline cambiano piano lungo la strada, non sono sempre le stesse
        let ph = s * 0.00004;
        // il profilo vero delle colline, se il tratto ce l'ha: 260 unità per radiante, zero a est
        let vero = self.t.orizzonte.as_ref().map(|(passo, n, h)| {
            let u = (s / self.um / passo).max(0.0);
            let righe = h.len() / n;
            let i = (u as usize).min(righe - 1);
            let (a, b) = (&h[i * n..][..*n], &h[(i + 1).min(righe - 1) * n..][..*n]);
            let u = (u - i as f64).clamp(0.0, 1.0);
            a.iter().zip(b).map(|(a, b)| *a as f64 * (1.0 - u) + *b as f64 * u).collect::<Vec<f64>>()
        });
        move |x, out| {
            let ly = |h: f64, top, c, snow| Some(Layer { h, top, c, snow });
            let coll = 9.0 + 6.0 * (x * 0.011 + ph).sin() + 4.0 * (x * 0.027 + 1.0 + ph * 2.0).sin();
            // i decimi di grado sono pochi pixel: un po' più alte del vero, che si riconoscano
            let coll = vero.as_ref().map_or(coll, |v| {
                let g = modp((90.0 - (x / 260.0).to_degrees()) / 360.0, 1.0) * v.len() as f64;
                let (i, u) = (g as usize % v.len(), g.fract());
                let u = u * u * (3.0 - 2.0 * u);
                let gradi = (v[i] * (1.0 - u) + v[(i + 1) % v.len()] * u) / 10.0;
                1.5 + gradi * 5.2 + 0.8 * (x * 0.07).sin()
            });
            let mare = vecchio || coste[((x / 260.0 - verso).sin() > 0.0) as usize];
            if mare {
                // il profilo vero parte da 1,5: sotto un terzo di grado è solo acqua
                let terra = vero.is_some() && coll > 3.6;
                out[0] = if terra {
                    ly(coll, Some(mix(lontano, 0xffffff, 0.2)), mix(lontano, 0x9ab4c8, 0.35), None)
                } else {
                    ly(1.0, None, 0x2f86b8, None)
                };
                out[1] = None;
            } else if urbana {
                let b = (x / 7.0).floor();
                let hh = 5.0 + (hash(b) * 8.0).floor();
                let tw = if hash(b * 3.0 + 1.0) > 0.95 { 15.0 + hash(b) * 6.0 } else { 0.0 };
                out[0] = ly(coll, Some(mix(lontano, 0xffffff, 0.15)), lontano, None);
                out[1] = ly(hh.max(tw), None, mix(tav.tetti[0], 0xc8b8a0, 0.62), None);
            } else if monti {
                let m = 20.0 + 10.0 * (x * 0.013).sin() + 7.0 * (x * 0.031 + 2.0).sin() + 3.0 * (x * 0.09).sin();
                out[0] = ly(m, Some(0xf4f6f8), 0x8a96b0, Some(m - 5.0));
                out[1] = ly(6.0 + 3.0 * (x * 0.05 + 1.0).sin(), None, mix(verde, 0x9ab4c8, 0.2), None);
            } else {
                out[0] = ly(coll, Some(mix(lontano, 0xffffff, 0.2)), lontano, None);
                // la seconda fila: colline vicine con qualche cipresso sulla cresta
                let cip = if modp(x.floor(), 11.0) < 2.0 && hash((x / 11.0).floor() * 5.0) > 0.66 { 3.0 } else { 0.0 };
                let v = 4.0 + 2.5 * (x * 0.039 + 2.0 + ph).sin() + cip;
                out[1] = ly(v, None, mix(verde, 0x9ab4c8, 0.22), None);
            }
        }
    }

    /// Lo sfondo intero nel buffer.
    pub fn sfondo(&self, buf: &mut [u32], c: &Camera, s_cam: f64, t: f64) -> Option<Velo> {
        let (w, h, f, cx, cy, yh) = (c.w, c.h, c.f, c.cx, c.cy, c.yh);
        if buf.len() < w * h || w == 0 || h == 0 {
            return None;
        }
        let sky = self.sky;
        let urbana = self.pezzo_u(s_cam).scena.urbana();
        volta(sky, urbana, buf, c, &self.orizzonte(s_cam));
        let (F, R, U, cam) = (c.f3, c.r3, c.u3, c.cam);
        let night = sky == Sky::Night;
        let foschia: u32 = match sky {
            Sky::Day => 0xb4d0dc,
            Sky::Sunset => 0xd8a890,
            Sky::Night => 0x60708c,
        };
        let mut da_cam = (s_cam / PS) as usize;
        let (d_cam, s_c) = self.geo.vicino(cam[0], cam[1], &mut da_cam);
        let mut riga0 = da_cam;
        let ombre = sky != Sky::Night;
        let mut last = (u32::MAX, 0u32);
        // dal basso (vicino alla cinepresa) verso l'orizzonte: il ramo giusto della strada si segue
        // da quello sotto gli occhi, non da un punto lontano chilometri
        let ril = c.rilievo.as_deref();
        let mut velo = ril.map(|_| Velo { t: vec![f32::MAX; w * h], da: f64::MAX });
        // dov'era il suolo nel pixel sotto; oltre una cresta si vede il cielo
        let mut sotto = vec![(0.0f64, true); if ril.is_some() { w } else { 0 }];
        // il sole viene da sud-ovest: i versanti che gli danno le spalle sono più scuri
        let luce = 5.0;
        let cima = if ril.is_some() { 0 } else { yh.max(0) as usize };
        for y in (cima..h).rev() {
            let yv = cy - y as f64 - 0.5;
            let mut hint = riga0;
            for x in 0..w {
                let xv = x as f64 + 0.5 - cx;
                let dx = F[0] * f + R[0] * xv + U[0] * yv;
                let dy = F[1] * f + R[1] * xv + U[1] * yv;
                let dz = F[2] * f + R[2] * xv + U[2] * yv;
                let (tt, quota, est, nord) = if let Some(r) = ril {
                    let (prima, vivo) = &mut sotto[x];
                    if !*vivo {
                        continue;
                    }
                    let Some(q) = suolo_in(r, cam, [dx, dy, dz], *prima * 0.94) else {
                        // oltre il ciglio c'è il cielo: quel che sta più in basso è nascosto
                        if y as i64 >= yh - 40 && *prima > 0.0 && *prima * f < 3200.0 {
                            if let Some(v) = &mut velo {
                                v.da = v.da.min(*prima * f);
                            }
                        }
                        *vivo = y as i64 >= yh;
                        continue;
                    };
                    // fra qui e il pixel sotto c'è un avvallamento nascosto?
                    if *prima > 0.0 && *prima * f < 3200.0 && (q.0 - *prima) * f > 60.0 {
                        let m = (*prima + q.0) / 2.0;
                        if cam[2] + dz * m - r.a(cam[0] + dx * m, cam[1] + dy * m) > 7.0 {
                            if let Some(v) = &mut velo {
                                v.da = v.da.min(*prima * f);
                            }
                        }
                    }
                    *prima = q.0;
                    q
                } else {
                    if dz >= -1e-6 {
                        continue;
                    }
                    (-cam[2] / dz, 0.0, 0.0, 0.0)
                };
                if let Some(v) = &mut velo {
                    v.t[y * w + x] = (tt * f) as f32;
                }
                let k = tt * (f / (-dz).max(1.0)).min(4.0) * 0.6;
                let (X, Y) = (cam[0] + dx * tt, cam[1] + dy * tt);
                let cam = [cam[0], cam[1], cam[2] - quota];
                let (d, s) = self.geo.vicino(X, Y, &mut hint);
                if x == 0 {
                    riga0 = hint;
                }
                let i = hint.min(self.di.len() - 1);
                let z = &self.sez[self.zi[i] as usize];
                let p = &self.t.pezzi[self.di[i] as usize];
                let mut col;
                let bordo = if d > 0.0 { z.sx + 8.0 } else { z.dx + 8.0 };
                let accanto = if self.code.is_empty() { None } else { self.accanto(i) };
                if let Some(c) = accanto.and_then(|a| self.svincolo(&a, z, i, d, s, X, Y, k, night, t)) {
                    col = c;
                } else if p.ponte && d.abs() > bordo && !(d > 0.0 && p.scena.veloce() && d < z.fuori(true)) {
                    // oltre il parapetto si vede giù: prima il fianco del ponte (dalla parte di chi
                    // guarda), poi i piloni, poi l'acqua o la terra in basso
                    col = self.sotto_ponte(d, s, d_cam, s_c, cam, X, Y, tt, bordo, k, night, t, i);
                } else {
                    let q = 2f64.powi(round(k.log2()).max(0.0) as i32);
                    let nz = h2((X / q).floor(), (Y / q).floor());
                    col = self.terra(z, p.scena, i, d, s, X, Y, k, nz, night, t);
                    if ombre && col & EM == 0 {
                        let o = self.ombre[i];
                        if d > o[0] as f64 && d < o[1] as f64 {
                            col = mix(col & 0xff_ffff, 0x202c50, 0.36);
                        }
                    }
                    if p.galleria && d.abs() > bordo - 8.0 {
                        col = if nz > 0.8 { 0x3a3835 } else { 0x322f2c };
                    }
                }
                if (est != 0.0 || nord != 0.0) && col & EM == 0 && !p.galleria {
                    let l = ((est * 0.6 + nord * 0.8) * luce).clamp(-1.0, 1.0);
                    // a gradini, come tutto il resto
                    let l = (l * 4.0).round() / 4.0;
                    if l != 0.0 {
                        let (c, a) = if l > 0.0 { (0xfff0c8, l * 0.16) } else { (0x203050, -l * 0.26) };
                        col = mix(col & 0xff_ffff, c, a) | (col & LT);
                    }
                }
                // la lontananza sbiadisce
                if k > 20.0 && col & EM == 0 {
                    let a = if k > 70.0 {
                        0.5
                    } else if k > 38.0 {
                        0.34
                    } else {
                        0.17
                    };
                    col = mix(col & 0xff_ffff, foschia, a);
                }
                if col != last.0 {
                    last = (col, tint(col, sky));
                }
                buf[y * w + x] = last.1;
            }
        }
        velo
    }

    /// Accanto a una rampa: l'autostrada che prosegue e, dove le due strade si aprono, le zebrature.
    /// `None` = lì decide la rampa.
    #[allow(clippy::too_many_arguments)]
    fn svincolo(
        &self,
        a: &super::raccordi::Accanto,
        z: &Sez,
        i: usize,
        d: f64,
        s: f64,
        X: f64,
        Y: f64,
        k: f64,
        night: bool,
        t: f64,
    ) -> Option<u32> {
        let (mia, e) = (d > -z.dx && d < z.sx, a.sua(d));
        let q = 2f64.powi(round(k.log2()).max(0.0) as i32);
        let nz = h2((X / q).floor(), (Y / q).floor());
        // la riga del bordo destro: dove passa la rampa è tratteggiata, e di là comanda la rampa
        let riga = a.z.righe.get(1).map_or(-a.z.dx, |r| r.d);
        if mia {
            if e < riga - 2.0 || e > a.z.sx {
                return None;
            }
            if e < riga + 2.0 {
                let bianca = k < 9.0 && modp(s, 72.0) < 36.0;
                return Some(if bianca { 0xf4f2ea } else { 0x565a61 });
            }
        }
        if a.sopra(d, 0.0) {
            return Some(self.terra(a.z, self.t.pezzi[a.pezzo].scena, i, e, s, X, Y, k, nz, night, t));
        }
        let largo = a.nostra(-a.z.dx) - z.sx;
        if d > 0.0 && !mia && e < 0.0 && largo > 0.0 && largo < 84.0 {
            return Some(if k < 9.0 && modp(s + d, 34.0) < 11.0 {
                0xf4f2ea
            } else if nz > 0.92 {
                0x64676d
            } else {
                0x565a61
            });
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn sotto_ponte(
        &self,
        d: f64,
        s: f64,
        d_cam: f64,
        s_c: f64,
        cam: [f64; 3],
        X: f64,
        Y: f64,
        tt: f64,
        bordo: f64,
        k: f64,
        night: bool,
        t: f64,
        i: usize,
    ) -> u32 {
        // dallo stesso lato della cinepresa il raggio passa sotto l'impalcato
        if d * d_cam > 0.0 && d_cam.abs() > d.abs() {
            let b = bordo * d.signum();
            let r = (b - d_cam) / (d - d_cam);
            let z = cam[2] * (1.0 - r);
            if z > -13.0 {
                return if z > -3.0 { 0xc8c6be } else { 0x9a978e };
            }
            let ss = s_c + (s - s_c) * r;
            if z > -SOTTO && modp(ss, 420.0) < 40.0 {
                return if modp(ss, 420.0) < 8.0 { 0xa8a59c } else { 0x86837a };
            }
        }
        let r = (cam[2] + SOTTO) / cam[2];
        let (x, y) = (cam[0] + (X - cam[0]) * r, cam[1] + (Y - cam[1]) * r);
        let _ = tt;
        if let Some(c) = self.costa(d, x, y, k * r, 0.5, t) {
            return c;
        }
        // laggiù il punto è un altro: la strada più vicina si cerca di nuovo
        let mut j = i;
        let (dd, ss) = self.geo.vicino(x, y, &mut j);
        let (d, s) = if dd.abs() < 9e5 { (dd, ss) } else { (d, s) };
        let j = j.min(self.di.len() - 1);
        let (f, mut ter) = self.fondo_i(j, d > 0.0);
        let q = 2f64.powi(round((k * r).log2()).max(0.0) as i32);
        let nz = h2((x / q).floor(), (y / q).floor());
        if let Some(&[c, w]) = self.fiumi.iter().find(|q| (q[0] - s).abs() < q[1] + 30.0 * UM) {
            // dove si conosce la forma vera dell'acqua questo è solo un torrente
            let nota = self.t.acque.first().and_then(|a| a.a(x / UM, y / UM)).is_some();
            let w = if nota { w.min(9.0 * UM) } else { w };
            // di traverso alla strada, un po' a serpentina, con le rive di ghiaia
            let c = c + (d / 520.0 + c).sin() * w * 0.4;
            let largo = w * (1.0 + 0.16 * (d / 210.0).sin()) + 7.0 * (d / 57.0).sin();
            let e = (s - c).abs() - largo;
            if e < 0.0 {
                ter = Terreno::Acqua;
            } else if e < 30.0 {
                let c = self.tavolozza(f).terra;
                return if e < 7.0 {
                    mix(c, 0xffffff, 0.45)
                } else {
                    mix(c, 0xd8cfb8, if nz > 0.6 { 0.55 } else { 0.4 })
                };
            }
        }
        terreno(ter, self.tavolozza(f), x, y, s, k * r, nz, night, t)
    }

    /// Il colore del suolo a distanza `d` dalla linea; `k` = unità per pixel, `nz` = rumore.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn terra(
        &self,
        z: &Sez,
        scena: Scena,
        i: usize,
        d: f64,
        s: f64,
        X: f64,
        Y: f64,
        k: f64,
        nz: f64,
        night: bool,
        t: f64,
    ) -> u32 {
        let resto = || self.fondale(z, scena, i, d, s, X, Y, k, nz, night, t);
        if d > -z.dx && d < z.sx || self.piazzole.iter().any(|q| d < 0.0 && (s - q.0).abs() < 118.0) {
            return resto();
        }
        let tav = self.tavolozza(self.fondo_i(i, d > 0.0).0);
        // una laterale finisce dove comincia l'acqua, o sfuma nel terreno
        match self.incroci.suolo(i, d, X, Y, k, nz, z, scena, tav).filter(|_| !self.bagnato(X, Y, 0.0)) {
            Some((c, 1.0)) => c,
            Some((c, a)) => mix(resto() & 0xff_ffff, c, a),
            None => resto(),
        }
    }

    /// Il suolo senza le strade laterali.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn fondale(
        &self,
        z: &Sez,
        scena: Scena,
        i: usize,
        d: f64,
        s: f64,
        X: f64,
        Y: f64,
        k: f64,
        nz: f64,
        night: bool,
        t: f64,
    ) -> u32 {
        let lum = |c: u32| {
            let Some((off, ogni)) = z.lampioni else { return c };
            if !night {
                return c;
            }
            let off = if scena == Scena::Centro {
                off.max(self.limiti[i][(d > 0.0) as usize].abs() as f64 + 4.0)
            } else {
                off
            };
            let ds = (modp(s + ogni / 2.0, ogni) - ogni / 2.0).abs();
            let lat = (d.abs() - off).abs() * if d < 0.0 { 0.8 } else { 1.0 };
            if ds * ds + lat * lat < 56.0 * 56.0 {
                c | LT
            } else {
                c
            }
        };
        // la piazzola di sosta: asfalto oltre il ciglio, con gli invasi obliqui e la riga
        if d < 0.0 && !self.piazzole.is_empty() && scena != Scena::Centro {
            for q in &self.piazzole {
                let l = 118.0 - (s - q.0).abs();
                let a = -d - z.dx;
                let fondo = (-q.1 - z.dx + 19.0).min(l * 1.1);
                if l > 0.0 && a > -4.0 && a < fondo {
                    if k < 7.0 && (a > fondo - 3.0f64.max(k) || a.abs() < 1.6 && modp(s, 36.0) < 18.0) {
                        return lum(0xf4f2ea);
                    }
                    return lum(if nz > 0.9 { 0x74777d } else { 0x666970 });
                }
            }
        }
        let mat = if d > -z.dx && d < z.sx {
            z.strada
        } else {
            let (b, a) = if d > 0.0 { (&z.bsx, d) } else { (&z.bdx, -d) };
            b.iter().find(|(f, _)| a < *f).map_or(Mat::Fuori, |x| x.1)
        };
        if matches!(mat, Mat::Asfalto | Mat::Pietra) {
            let segni = self.segni[i.min(self.segni.len() - 1)];
            if segni != 0 && d > -z.dx && d < z.sx {
                if segni & ZEBRA != 0 && k < 10.0 && modp(d + z.dx, 14.0) < 7.0 {
                    return lum(0xf4f2ea);
                }
                if segni & ARRESTO != 0 && d < 0.0 && modp(s, PS) < 7.0 {
                    return lum(0xf4f2ea);
                }
            }
            let q = self.dove[i.min(self.dove.len() - 1)];
            if q != u16::MAX && k < 7.0 {
                // quelle allo stesso posto (una per corsia) stanno una dopo l'altra
                let mut j = q as usize;
                let s0 = self.scritte[j].s;
                loop {
                    if self.scritte[j].segno(s, d) {
                        return lum(0xf4f2ea);
                    }
                    if j == 0 || self.scritte[j - 1].s != s0 {
                        break;
                    }
                    j -= 1;
                }
            }
            // tombini
            if k < 2.6 && scena != Scena::Svincolo && !scena.veloce() {
                let c = (s / 370.0).floor();
                let (a, b) = (modp(s, 370.0) - 120.0 - 120.0 * hash(c * 3.0), d + z.dx * 0.5 - 12.0 * hash(c));
                let r = a * a + b * b;
                if r < 30.0 {
                    return lum(if r > 20.0 || modp(a, 3.0) < 1.0 { 0x3a3c40 } else { 0x55585e });
                }
            }
            if k < 9.0 {
                // davanti a una laterale la riga del bordo si interrompe
                let bordo = if d > 0.0 { z.sx } else { z.dx };
                let aperto = d.abs() > bordo * 0.66 && self.incroci.aperto(i, X, Y, d > 0.0);
                for r in z.righe.iter().filter(|_| !aperto) {
                    // strette da lontano sparirebbero: mai meno di mezzo pixel
                    if (d - r.d).abs() < (r.w * 0.5).max(k * 0.42) && (r.per == 0.0 || modp(s, r.per) < r.on) {
                        return lum(r.c);
                    }
                }
            }
        }
        lum(match mat {
            Mat::Asfalto => {
                let b: [u32; 3] = match scena {
                    Scena::Autostrada => [0x5a5e66, 0x4c5058, 0x43464d],
                    Scena::Superstrada | Scena::Svincolo => [0x64676d, 0x565a61, 0x4b4e54],
                    Scena::Campagna => [0x7c7a74, 0x6e6d69, 0x605f5b],
                    _ => [0x6c6f75, 0x5e6168, 0x52555b],
                };
                // rappezzi sulle strade minori
                if scena == Scena::Campagna && k < 6.0 && h2((s / 90.0).floor(), (d / 26.0).floor()) > 0.92 {
                    return lum(0x57565a);
                }
                if nz > 0.92 {
                    b[0]
                } else if nz < 0.06 {
                    b[2]
                } else {
                    b[1]
                }
            }
            Mat::Pietra => {
                // lastre di pietra grigia, a file sfalsate
                if k < 3.2 {
                    let row = (s / 13.0).floor();
                    let off = if odd(row) { 9.0 } else { 0.0 };
                    if modp(s, 13.0) < 1.0 || modp(d + off, 18.0) < 1.0 {
                        return lum(0x5c5c5a);
                    }
                    let r = h2(row, ((d + off) / 18.0).floor());
                    if r > 0.66 {
                        0x8c8b86
                    } else if r > 0.33 {
                        0x827f7a
                    } else {
                        0x787672
                    }
                } else if nz > 0.5 {
                    0x83817c
                } else {
                    0x7b7974
                }
            }
            Mat::Marciapiede => {
                if k < 4.0 && (modp(s, 16.0) < 0.9 || modp(d, 12.0) < 0.9) {
                    0x9c978d
                } else if nz > 0.5 {
                    0xbab4a8
                } else {
                    0xb2aca0
                }
            }
            Mat::Lastre => {
                if k < 6.0 {
                    let (a, b) = ((s / 24.0).floor(), (d / 24.0).floor());
                    if modp(s, 24.0) < 1.1 || modp(d, 24.0) < 1.1 {
                        return lum(0x928b7e);
                    }
                    if odd(a + b) {
                        0xb8b1a2
                    } else {
                        0xaea797
                    }
                } else {
                    0xb0a999
                }
            }
            Mat::Cemento => 0xc4c0b6,
            Mat::Siepe => {
                let c = self.tavolozza(self.fondo_i(i, d > 0.0).0).chioma;
                if nz > 0.7 {
                    c[0]
                } else if nz < 0.3 {
                    c[2]
                } else {
                    c[1]
                }
            }
            Mat::Erba => {
                let c = self.tavolozza(self.fondo_i(i, d > 0.0).0).erba;
                c[if nz > 0.9 {
                    0
                } else if nz < 0.12 {
                    2
                } else {
                    1
                }]
            }
            Mat::Ghiaia => {
                let c = self.tavolozza(self.fondo_i(i, d > 0.0).0).terra;
                if nz > 0.55 {
                    c
                } else {
                    mix(c, 0x000000, 0.12)
                }
            }
            Mat::Sosta => {
                if k < 6.0 && modp(s, 66.0) < 2.4 {
                    0xe8e6de
                } else if nz > 0.9 {
                    0x74777d
                } else {
                    0x666970
                }
            }
            Mat::Sabbia => 0xecd9a6,
            Mat::Fuori => {
                if let Some(c) = self.costa(d, X, Y, k, nz, t) {
                    return c;
                }
                let (f, mut ter) = self.fondo_i(i, d > 0.0);
                // fra i palazzi si cammina sul lastricato, non nei giardini
                if ter == Terreno::Paese && (self.citta[i] || matches!(scena, Scena::Centro | Scena::Viale)) {
                    ter = Terreno::Citta;
                }
                let sab = self.riva_i(i, d > 0.0).0;
                if sab < 90.0 * super::geo::U && scena == Scena::Lungomare {
                    return self.giardino(X, Y, k, nz, self.tavolozza(f));
                }
                return terreno(ter, self.tavolozza(f), X, Y, s, k, nz, night, t);
            }
        })
    }
}

/// Il terreno lontano dalla strada, coi colori del posto.
#[allow(clippy::too_many_arguments)]
pub fn terreno(ter: Terreno, c: &Tavolozza, x: f64, y: f64, s: f64, k: f64, nz: f64, night: bool, t: f64) -> u32 {
    let tre = |v: &[u32; 3]| {
        if k > 14.0 {
            v[1]
        } else if nz > 0.9 {
            v[0]
        } else if nz < 0.08 {
            v[2]
        } else {
            v[1]
        }
    };
    match ter {
        Terreno::Campi | Terreno::Vigna | Terreno::Ulivi | Terreno::Prato | Terreno::Macchia => {
            // appezzamenti: rettangoli girati, ognuno del suo colore, coi bordi più scuri
            let (u, v) = (x * 0.914 + y * 0.407, y * 0.914 - x * 0.407);
            let r = (v / 760.0).floor();
            let u2 = u + h2(r, 3.0) * 900.0;
            let q = (u2 / 1300.0).floor();
            let (fu, fv) = (modp(u2, 1300.0), modp(v, 760.0));
            let id = h2(q, r);
            if ter == Terreno::Prato && id < 0.55 || ter == Terreno::Macchia {
                if k < 9.0 && nz > 0.988 {
                    return [0xf4f0e0, 0xffd54a, 0xe89aa8][(nz * 1e4) as usize % 3];
                }
                if ter == Terreno::Macchia {
                    // cespugli tondi, non puntini
                    let g = 34f64.max(k * 5.0);
                    let (a, b) = ((x / g).floor(), (y / g).floor());
                    let r = h2(a, b);
                    if r > 0.42 {
                        let (dx, dy) = (modp(x, g) - g * (0.3 + 0.4 * h2(b, a)), modp(y, g) - g * (0.3 + 0.4 * r));
                        let q = dx.hypot(dy) / (g * (0.16 + 0.22 * r));
                        if q < 1.0 {
                            return c.chioma[if dy < 0.0 && q > 0.35 {
                                2
                            } else if nz > 0.7 {
                                0
                            } else {
                                1
                            }];
                        }
                    }
                }
                return tre(&c.erba);
            }
            let bordo = 12f64.max(k * 0.6);
            if fu < bordo || fv < bordo {
                return c.chioma[1];
            }
            let base = c.campi[(id * 997.0) as usize % c.campi.len()];
            // solchi e filari, solo da vicino
            let filari = match ter {
                Terreno::Vigna => 34.0,
                Terreno::Ulivi => 70.0,
                _ => 15.0,
            };
            if k < filari * 0.35 {
                let m = modp(if id > 0.5 { fu } else { fv }, filari);
                if ter == Terreno::Vigna {
                    return if m < 10.0 {
                        c.chioma[if nz > 0.6 { 0 } else { 1 }]
                    } else if m < 14.0 {
                        c.chioma[2]
                    } else if nz > 0.8 {
                        c.terra
                    } else {
                        mix(c.terra, c.erba[1], 0.35)
                    };
                }
                if m < filari * 0.3 {
                    return mix(base, 0x2a2010, 0.12);
                }
            } else if ter == Terreno::Vigna {
                return mix(c.chioma[1], c.terra, 0.45);
            }
            if nz > 0.93 && k < 10.0 {
                mix(base, 0xffffff, 0.12)
            } else {
                base
            }
        }
        Terreno::Bosco => {
            let b = h2((x / 40.0).floor(), (y / 40.0).floor());
            if k > 14.0 {
                if b > 0.5 {
                    c.chioma[1]
                } else {
                    c.chioma[2]
                }
            } else if nz > 0.86 {
                c.chioma[1]
            } else if b > 0.6 {
                mix(c.erba[2], c.terra, 0.3)
            } else {
                c.erba[2]
            }
        }
        Terreno::Roccia => {
            let b = h2((x / 26.0).floor(), (y / 18.0).floor());
            if b > 0.7 {
                0xb0a898
            } else if b > 0.3 {
                0x9c9484
            } else {
                0x8a8274
            }
        }
        Terreno::Sabbia => {
            if nz > 0.9 {
                0xf6e6b8
            } else if nz < 0.08 {
                0xdcc690
            } else {
                0xecd9a6
            }
        }
        Terreno::Mare | Terreno::Acqua => {
            let onda = (s * 0.02 + y * 0.01 + t * 1.6).sin();
            if k < 8.0 && h2((x / 6.0).floor(), (y / 3.0 + t * 2.0).floor()) > 0.985 {
                return if night { EM | 0xc8d8f0 } else { 0xe8fbff };
            }
            if nz > 0.6 || onda > 0.9 {
                c.acqua[0]
            } else {
                c.acqua[1]
            }
        }
        Terreno::Paese | Terreno::Citta | Terreno::Industria => {
            // orti, giardini e cortili dietro la prima fila: lotti a file sfalsate, con le siepi
            let (u, v) = (x * 0.914 + y * 0.407, y * 0.914 - x * 0.407);
            let b = (v / 190.0).floor();
            let u = u + 260.0 * hash(b);
            let a = (u / 260.0).floor();
            let id = h2(a, b);
            let verde = match ter {
                Terreno::Paese => 0.72,
                Terreno::Citta => 0.12,
                _ => 0.18,
            };
            let siepe = h2(a + 40.0, b) > 0.45;
            if siepe && k < 16.0 && (modp(u, 260.0) < 7.0 || modp(v, 190.0) < 7.0) {
                c.chioma[if nz > 0.7 { 0 } else { 1 }]
            } else if id < verde {
                tre(&c.erba)
            } else if ter == Terreno::Industria {
                if nz > 0.9 {
                    0x8e9096
                } else {
                    0x82848a
                }
            } else if id > 0.8 {
                mix(c.terra, 0xc8c0b0, 0.5)
            } else if nz > 0.9 {
                0xb0aa9e
            } else {
                0xa6a094
            }
        }
    }
}
