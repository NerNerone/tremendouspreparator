//! La scena (`scene3.js`): cielo, orizzonte e pavimento a pixel in prospettiva per i cinque
//! ambienti, di giorno, al tramonto e di notte; la cinepresa.

use crate::js::{hash, modp, round, to_i32};
use crate::sol::{Sky, EM};
use crate::track::{props, track, Env, Prop, PropGrid, Track};
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

/// Colore del mondo illuminato da un lampione (di notte): «~» nei mockup.
pub const LT: u32 = 1 << 25;

/// `h2` dei mockup: un numero a caso per una cella (a, b).
pub fn h2(a: f64, b: f64) -> f64 {
    hash(to_i32(a * 7919.0 + b * 104729.0 + 13.0) as f64)
}

fn odd(x: f64) -> bool {
    to_i32(x.floor()) & 1 != 0
}

/// Pixel del buffer: byte r, g, b, a in memoria (come `ImageData`).
pub fn abgr(r: u32, g: u32, b: u32) -> u32 {
    (255 << 24) | (b << 16) | (g << 8) | r
}

/// La luce del cielo sul colore del mondo: un pixel pronto per il buffer.
pub fn tint(c: u32, sky: Sky) -> u32 {
    let (mut r, mut g, mut b) = ((c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64);
    if c & EM == 0 {
        match sky {
            Sky::Sunset => {
                r = (r * 0.95 + 26.0).min(255.0);
                g = g * 0.78 + 8.0;
                b = b * 0.7 + 18.0;
            }
            Sky::Night => {
                if c & LT != 0 {
                    r = r * 0.62 + 30.0;
                    g = g * 0.58 + 24.0;
                    b = b * 0.52 + 20.0;
                } else {
                    r = r * 0.4 + 10.0;
                    g = g * 0.44 + 14.0;
                    b = b * 0.58 + 28.0;
                }
            }
            Sky::Day => {}
        }
    }
    let q = |v: f64| round(v.min(255.0)) as u32;
    abgr(q(r), q(g), q(b))
}

fn sky_bands(sky: Sky) -> [u32; 6] {
    match sky {
        Sky::Day => [0x2f7fd0, 0x3f8fdc, 0x56a1e6, 0x70b3ee, 0x8fc6f3, 0xb4dcf7],
        Sky::Sunset => [0x22204a, 0x3a2c5e, 0x64396c, 0x9a4a6c, 0xd06a5e, 0xf2a066],
        Sky::Night => [0x05070f, 0x080c18, 0x0c1222, 0x111a2e, 0x16223a, 0x1d2c48],
    }
}

/// Una pozza di luce dei lampioni lungo la pista.
fn lamp_pool(qd: f64, qs: f64, every: f64, off: f64, r: f64) -> bool {
    let ds = (modp(qs + every / 2.0, every) - every / 2.0).abs();
    let lat = (qd.abs() - off).abs();
    ds * ds + lat * lat < r * r
}

/// Il colore del pavimento nel punto (x, y). `on` = (QD, QS) se è vicino alla pista; QD > 0 = lato
/// lontano (sinistra), QD < 0 = lato vicino; `fp` = misura del pixel sul terreno; `nz` = rumore.
#[allow(clippy::too_many_arguments)]
pub fn floor(
    env: Env,
    tr: &Track,
    on: Option<(f64, f64)>,
    x: f64,
    y: f64,
    fp: f64,
    nz: f64,
    night: bool,
    t: f64,
) -> u32 {
    let hw = tr.hw;
    match env {
        Env::Circuito => {
            if let Some((qd, qs)) = on {
                let ad = qd.abs();
                if ad < hw {
                    if modp(qs, tr.l) < 12.0 && fp < 6.0 {
                        return if to_i32((qs / 4.0).floor() + (qd / 4.0).floor()) & 1 != 0 {
                            0x15171c
                        } else {
                            0xf4f6f8
                        };
                    }
                    if ad > hw - 6.0 && ad < hw - 6.0 + fp.max(2.5) {
                        return 0xeef1f4;
                    }
                    let c = if nz > 0.92 {
                        0x6a7079
                    } else if nz < 0.06 {
                        0x4f545c
                    } else {
                        0x5d636c
                    };
                    return if night && lamp_pool(qd, qs, 260.0, hw + 20.0, 52.0) { c | LT } else { c };
                }
                if ad < hw + 9.0 {
                    return if fp > 7.0 {
                        0xd84a42
                    } else if odd(qs / 12.0) {
                        0xe53935
                    } else {
                        0xf4f6f8
                    };
                }
                if ad < hw + 11.0 {
                    return 0x3f7a34;
                }
                if ad < hw + 44.0 && fp < 14.0 {
                    return if nz > 0.93 {
                        0x6fb055
                    } else if odd(qs / 40.0) {
                        0x5a9c46
                    } else {
                        0x62a34c
                    };
                }
            }
            if fp < 20.0 {
                let st = odd((x - y) / 48.0);
                return if nz > 0.94 {
                    0x6fb055
                } else if nz < 0.04 {
                    0x3f7a34
                } else if st {
                    0x4f8f3e
                } else {
                    0x579844
                };
            }
            0x539441
        }
        Env::Natura => {
            if let Some((qd, qs)) = on {
                let ad = qd.abs();
                if ad < hw {
                    if fp < 5.0 && qd.abs() < 1.6 && modp(qs, 60.0) < 30.0 {
                        return 0xf2f0e6;
                    }
                    if ad > hw - 5.0 && ad < hw - 5.0 + fp.max(2.0) {
                        return 0xf2f0e6;
                    }
                    return if nz > 0.93 {
                        0x6e7178
                    } else if nz < 0.05 {
                        0x50535a
                    } else {
                        0x5e6168
                    };
                }
                if ad < hw + 7.0 {
                    return if nz > 0.5 { 0x8a7a5a } else { 0x7a6a4c };
                }
            }
            if fp < 16.0 {
                if nz > 0.985 {
                    return [0xffffff, 0xffd54a, 0xe56a8a, 0xa36bff][(nz * 1e4).floor() as usize % 4];
                }
                let st = (x * 0.004).sin() + (y * 0.005 + 1.0).sin() > 0.6;
                return if nz > 0.9 {
                    0x78b85a
                } else if nz < 0.06 {
                    0x4a8a3a
                } else if st {
                    0x8fb85a
                } else {
                    0x5fa04a
                };
            }
            0x62a04c
        }
        Env::Centro => {
            if let Some((qd, qs)) = on {
                let ad = qd.abs();
                let lp = night && lamp_pool(qd, qs, 150.0, hw + 10.0, 42.0);
                let l = |c: u32| if lp { c | LT } else { c };
                if ad < hw {
                    if fp < 3.0 {
                        let row = (qs / 6.0).floor();
                        let off = (to_i32(row) & 1) as f64 * 3.0;
                        let col = ((qd + off) / 6.0).floor();
                        let fx = modp(qs, 6.0);
                        let fy = modp(qd + off, 6.0);
                        if fx < 0.9 || fy < 0.9 {
                            return l(0x4a4640);
                        }
                        let r = h2(row, col);
                        return l(if r > 0.7 {
                            0x8a8478
                        } else if r > 0.35 {
                            0x7a7468
                        } else {
                            0x6e685c
                        });
                    }
                    return l(if nz > 0.5 { 0x76705f } else { 0x6e6859 });
                }
                if ad < hw + 4.0 {
                    return l(0xc8c2b4);
                }
                if ad < hw + 30.0 {
                    if fp < 4.0 && (modp(qs, 14.0) < 0.8 || modp(ad - hw - 4.0, 13.0) < 0.8) {
                        return l(0x9a9282);
                    }
                    return l(if nz > 0.5 { 0xbdb5a2 } else { 0xb5ad9a });
                }
            }
            // lato vicino: piazza a lastroni con aiuole
            if fp < 6.0 {
                let a = (x / 22.0).floor();
                let b = (y / 22.0).floor();
                if modp(x, 22.0) < 1.0 || modp(y, 22.0) < 1.0 {
                    return 0x8a8272;
                }
                return if to_i32(a + b) & 1 != 0 {
                    0xb8af9c
                } else if h2(a, b) > 0.5 {
                    0xaea590
                } else {
                    0xb2a994
                };
            }
            0xb0a792
        }
        Env::Autostrada => {
            if let Some((d, qs)) = on {
                let ad = d.abs();
                let lp = night && lamp_pool(d, qs, 300.0, hw + 4.0, 58.0);
                let l = |c: u32| if lp { c | LT } else { c };
                if ad < hw {
                    if ad > hw - 5.0 && ad < hw - 5.0 + fp.max(2.0) {
                        return l(0xf4f2ea);
                    }
                    if fp < 6.0
                        && d > -hw + 18.0
                        && (modp(d + hw - 18.0, 54.0) - 27.0).abs() > 25.5
                        && modp(qs, 80.0) < 36.0
                        && ad < hw - 20.0
                    {
                        return l(0xf4f2ea);
                    }
                    return l(if nz > 0.92 {
                        0x5a5e66
                    } else if nz < 0.06 {
                        0x40434a
                    } else {
                        0x4c5058
                    });
                }
                if d > 0.0 {
                    if d < hw + 16.0 {
                        return l(if d < hw + 6.0 { 0x5a5e66 } else { 0x8a8f98 });
                    }
                    if d < hw + 196.0 {
                        let e = d - hw - 16.0;
                        if e < 4.0 || e > 176.0 {
                            return 0xf4f2ea;
                        }
                        if fp < 6.0
                            && (modp(e - 4.0, 58.0) - 29.0).abs() > 27.5
                            && e > 20.0
                            && e < 160.0
                            && modp(qs, 80.0) < 36.0
                        {
                            return 0xf4f2ea;
                        }
                        return if nz > 0.92 { 0x5a5e66 } else { 0x4c5058 };
                    }
                    if d < hw + 206.0 {
                        return 0x7a6a4c;
                    }
                } else if d > -hw - 16.0 {
                    return l(0x5a5e66);
                }
            }
            if fp < 16.0 {
                let st = (x * 0.003 + y * 0.002).sin() > 0.3;
                return if nz > 0.93 {
                    0x88a85a
                } else if nz < 0.06 {
                    0x5a7a3a
                } else if st {
                    0x7a9a4e
                } else {
                    0x6e9046
                };
            }
            0x749448
        }
        Env::Mare => {
            let (d, qs) = match on {
                Some(q) => q,
                None => (if tr.side(x, y) > 0.0 { 9999.0 } else { -9999.0 }, 0.0),
            };
            let lp = || night && lamp_pool(d, qs, 170.0, hw + 8.0, 42.0);
            if on.is_some() && d.abs() < hw {
                if fp < 5.0 && d.abs() < 1.6 && modp(qs, 50.0) < 26.0 {
                    return 0xf2f0e6;
                }
                if d.abs() > hw - 5.0 && d.abs() < hw - 5.0 + fp.max(2.0) {
                    return 0xf2f0e6;
                }
                let c = if nz > 0.93 { 0x6e7178 } else { 0x5e6168 };
                return if lp() { c | LT } else { c };
            }
            if d > 0.0 {
                let e = d - hw;
                if e < 16.0 {
                    let c = if fp < 4.0 && modp(qs, 8.0) < 0.8 { 0xc8b8a0 } else { 0xe6d6bc };
                    return if lp() { c | LT } else { c };
                }
                if e < 17.0 {
                    return 0xb0a088;
                }
                let wv = (qs * 0.02 + t * 1.6).sin() * 6.0;
                if e < 150.0 {
                    return if nz > 0.9 {
                        0xf6e6b8
                    } else if nz < 0.08 {
                        0xdcc690
                    } else {
                        0xecd9a6
                    };
                }
                if e < 165.0 + wv {
                    return 0xd4bc88;
                }
                if e < 170.0 + wv {
                    return EM | 0xffffff;
                }
                let deep = e > 330.0;
                let gl = fp < 8.0 && h2((x / 6.0).floor(), (y / 3.0 + t * 2.0).floor()) > 0.985;
                return if gl {
                    if night {
                        EM | 0xe8f0ff
                    } else {
                        0xe8fbff
                    }
                } else if deep {
                    if nz > 0.6 {
                        0x1f6fb0
                    } else {
                        0x2475b8
                    }
                } else if nz > 0.6 {
                    0x2f8fc8
                } else {
                    0x3596cc
                };
            }
            if d > -hw - 14.0 {
                return 0xd8d0c0;
            }
            if fp < 16.0 {
                if nz > 0.9 {
                    0x8ab85a
                } else if nz < 0.05 {
                    0x5a8a3a
                } else {
                    0x76a44c
                }
            } else {
                0x78a44e
            }
        }
    }
}

/// Uno strato dell'orizzonte: altezza, colore della cresta, colore, quota della neve.
#[derive(Clone, Copy)]
pub struct Layer {
    pub h: f64,
    pub top: Option<u32>,
    pub c: u32,
    pub snow: Option<f64>,
}

fn horizon(env: Env, x: f64, out: &mut [Option<Layer>; 2]) {
    let ly = |h, top, c, snow| Some(Layer { h, top, c, snow });
    match env {
        Env::Circuito | Env::Natura => {
            out[0] = ly(7.0 + 4.0 * (x * 0.021).sin() + 3.0 * (x * 0.057 + 1.0).sin(), Some(0x8cbc6a), 0x6f9e5a, None);
            let bump = if modp(x.floor(), 9.0) < 5.0 && hash((x / 9.0).floor()) > 0.45 { 2.0 } else { 0.0 };
            out[1] = ly(3.0 + 2.5 * (x * 0.043 + 2.0).sin() + bump, None, 0x4f8040, None);
        }
        Env::Centro => {
            let b = (x / 7.0).floor();
            let hh = 6.0 + (hash(b) * 9.0).floor();
            let tw = if hash(b * 3.0 + 1.0) > 0.93 { 14.0 + hash(b) * 6.0 } else { 0.0 };
            let dome = if modp((x / 40.0).floor(), 7.0) == 3.0 {
                (15.0 - (modp(x, 40.0) - 20.0).powi(2) / 14.0).max(0.0)
            } else {
                0.0
            };
            out[0] = ly(hh.max(tw).max(dome), None, 0xb39a86, None);
            out[1] = ly(3.0 + hash(b * 7.0) * 3.0, None, 0x9a826e, None);
        }
        Env::Autostrada => {
            let m = 16.0 + 9.0 * (x * 0.011).sin() + 6.0 * (x * 0.031 + 2.0).sin() + 3.0 * (x * 0.09).sin();
            out[0] = ly(m, Some(0xf4f6f8), 0x8a96b0, Some(m - 4.0));
            out[1] = ly(4.0 + 2.0 * (x * 0.05 + 1.0).sin(), None, 0x5f8a4a, None);
        }
        Env::Mare => {
            out[0] =
                ly(2.0 + 4.0 * (x * 0.008 + 1.0).sin().max(0.0) * ((x * 0.03).sin() * 0.3 + 1.0), None, 0x7a9ab0, None);
            out[1] = None;
        }
    }
}

/// Un ambiente pronto da disegnare: pista, oggetti, luce.
pub struct World {
    pub env: Env,
    pub sky: Sky,
    pub night: bool,
    pub t: Track,
    pub props: Vec<Prop>,
    pub grid: PropGrid,
    pub traffic: Vec<Traffic>,
}

/// Il traffico dell'autostrada, nelle corsie dall'altra parte.
pub struct Traffic {
    pub s: f64,
    pub lane: f64,
    pub skin: &'static str,
    pub c: u32,
}

impl World {
    pub fn new(env: Env, sky: Sky) -> World {
        let t = track(env);
        let props = props(env, &t);
        let grid = PropGrid::new(&props);
        let traffic = if env == Env::Autostrada {
            (0..6)
                .map(|i| Traffic {
                    s: hash(i as f64 * 9.0) * t.l,
                    lane: t.hw + 16.0 + 30.0 + (i % 3) as f64 * 58.0,
                    skin: ["taxi", "furgone", "atos", "gabbiano", "moto", "taxi"][i],
                    c: [0xffb13b, 0xf4f6f8, 0x2b8fd6, 0x9aa1ad, 0xe53935, 0x1f9d55][i],
                })
                .collect()
        } else {
            vec![]
        };
        World { env, sky, night: sky == Sky::Night, t, props, grid, traffic }
    }
    /// Colore del mondo → pixel con la luce del cielo.
    pub fn ti(&self, c: u32) -> u32 {
        tint(c, self.sky)
    }
}

/// Un punto proiettato: posizione sullo schermo, scala (pixel per unità) e profondità.
#[derive(Clone, Copy, Debug)]
pub struct Proj {
    pub x: f64,
    pub y: f64,
    pub s: f64,
    pub d: f64,
}

/// La cinepresa: guarda il punto (tx, ty, tz) da destra-davanti rispetto a `heading`.
#[derive(Clone, Debug)]
pub struct Camera {
    pub cam: [f64; 3],
    pub f3: [f64; 3],
    pub r3: [f64; 3],
    pub u3: [f64; 3],
    pub f: f64,
    pub cx: f64,
    pub cy: f64,
    pub w: usize,
    pub h: usize,
    pub yh: i64,
    /// grandezza di chi si guarda (1 = piena): quello che è molto più vicino non gli si mette davanti
    pub misura: f64,
    /// il terreno, dove la strada sale e scende: le altezze di tutto partono da lì
    pub rilievo: Option<std::sync::Arc<crate::strada::rilievo::Rilievo>>,
    /// quello che i dossi coprono
    pub velo: Option<std::sync::Arc<crate::strada::rilievo::Velo>>,
}

pub const AZ0: f64 = -55.0 * std::f64::consts::PI / 180.0;
pub const EL0: f64 = 15.0 * std::f64::consts::PI / 180.0;

impl Camera {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tx: f64,
        ty: f64,
        tz: f64,
        heading: f64,
        dist: f64,
        f: f64,
        w: usize,
        h: usize,
        az: f64,
        el: f64,
        look: f64,
        sh: Option<(f64, f64)>,
    ) -> Camera {
        let cd = heading + az;
        let cam = [tx + cd.cos() * el.cos() * dist, ty + cd.sin() * el.cos() * dist, tz + el.sin() * dist];
        let tg = [tx + heading.cos() * look, ty + heading.sin() * look, tz];
        let mut F = [tg[0] - cam[0], tg[1] - cam[1], tg[2] - cam[2]];
        let l = (F[0] * F[0] + F[1] * F[1] + F[2] * F[2]).sqrt();
        F = F.map(|v| v / l);
        let mut R = [F[1], -F[0], 0.0];
        let l = F[1].hypot(F[0]);
        R = R.map(|v| v / l);
        let U = [R[1] * F[2] - R[2] * F[1], R[2] * F[0] - R[0] * F[2], R[0] * F[1] - R[1] * F[0]];
        let (sx, sy) = sh.unwrap_or((0.0, 0.0));
        let cx = w as f64 * 0.5 + sx;
        let cy = h as f64 * 0.5 + sy;
        let yh = (cy + F[2] * f / U[2]).ceil() as i64;
        Camera { cam, f3: F, r3: R, u3: U, f, cx, cy, w, h, yh, misura: 1.0, rilievo: None, velo: None }
    }

    /// L'altezza del suolo in un punto.
    #[inline]
    pub fn terra(&self, x: f64, y: f64) -> f64 {
        self.rilievo.as_ref().map_or(0.0, |r| r.a(x, y))
    }

    /// `z` parte dal suolo.
    pub fn proj(&self, x: f64, y: f64, z: f64) -> Option<Proj> {
        let z = z + self.terra(x, y);
        let (c, F, R, U) = (self.cam, self.f3, self.r3, self.u3);
        let (vx, vy, vz) = (x - c[0], y - c[1], z - c[2]);
        let yy = vx * F[0] + vy * F[1] + vz * F[2];
        if yy < 20.0 {
            return None;
        }
        Some(Proj {
            x: self.cx + self.f * (vx * R[0] + vy * R[1] + vz * R[2]) / yy,
            y: self.cy - self.f * (vx * U[0] + vy * U[1] + vz * U[2]) / yy,
            s: self.f / yy,
            d: yy,
        })
    }

    /// Elevazione da cui si vede il punto (per scegliere lo sprite).
    pub fn spr_e(&self, x: f64, y: f64, z: f64) -> f64 {
        (self.cam[2] - 8.0 - z - self.terra(x, y)).atan2((self.cam[0] - x).hypot(self.cam[1] - y))
    }

    /// Azimut della cinepresa vista dal punto.
    pub fn cam_az(&self, x: f64, y: f64) -> f64 {
        (self.cam[1] - y).atan2(self.cam[0] - x)
    }
}

/// Il cielo e l'orizzonte nel buffer: bande, stelle e luna o sole, i due strati di `oriz`
/// (posizione lungo il giro d'orizzonte → strati); `citta` = finestre accese di notte.
pub(crate) fn volta(luce: Sky, citta: bool, buf: &mut [u32], c: &Camera, oriz: &dyn Fn(f64, &mut [Option<Layer>; 2])) {
    let (w, h, f, cx, yh) = (c.w, c.h, c.f, c.cx, c.yh);
    let F = c.f3;
    if buf.len() < w * h || w == 0 || h == 0 {
        return;
    }
    let night = luce == Sky::Night;
    let sky = sky_bands(luce);
    let ti = |col: u32| tint(col, luce);
    let bh = ((yh.max(1) as f64 / sky.len() as f64).ceil() as i64).max(2);
    for y in 0..(h as i64).min(yh).max(0) {
        let b = ((y.max(0) / bh) as usize).min(sky.len() - 1);
        let edge = y % bh >= bh - 2 && b < sky.len() - 1;
        for x in 0..w {
            let k = if edge && (x as i64 + y) & 1 == 1 { sky[b + 1] } else { sky[b] };
            buf[y as usize * w + x] = ti(EM | k);
        }
    }
    let yaw = F[1].atan2(F[0]);
    let put = |buf: &mut [u32], x: i64, y: i64, col: u32| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            buf[y as usize * w + x as usize] = col;
        }
    };
    if night {
        for i in 0..90 {
            let i = i as f64;
            let x = modp((hash(i) * 2000.0 - yaw * 260.0).floor(), 2000.0) as i64;
            let y = (hash(i * 3.0 + 1.0) * yh as f64 * 0.8).floor() as i64;
            if (x as usize) < w && y >= 0 && y < yh - 8 {
                put(buf, x, y, ti(EM | if hash(i * 7.0) > 0.8 { 0xffffff } else { 0x9aa8c8 }));
            }
        }
        let mx = round(modp(-yaw * 260.0 + 300.0, 2000.0)) as i64;
        let my = round(yh as f64 * 0.22) as i64;
        if mx < w as i64 + 8 {
            for j in -5i64..=5 {
                for i in -5i64..=5 {
                    if i * i + j * j <= 25 && (i - 2).pow(2) + (j + 1).pow(2) > 16 {
                        put(buf, mx + i, my + j, ti(EM | 0xf4f0d8));
                    }
                }
            }
        }
    } else if luce == Sky::Sunset {
        let sx = round(modp(-yaw * 260.0 + 900.0, 2000.0)) as i64;
        let sy = yh - 6;
        for j in -9i64..=9 {
            for i in -9i64..=9 {
                if i * i + j * j <= 81 && sy + j < yh {
                    put(buf, sx + i, sy + j, ti(EM | if j & 1 == 1 && j > 2 { 0xf2a066 } else { 0xffe08a }));
                }
            }
        }
    }
    let mut ly = [None, None];
    for x in 0..w {
        let X = (yaw - ((x as f64 + 0.5 - cx) / f).atan()) * 260.0;
        oriz(X, &mut ly);
        for l in ly.iter().flatten() {
            let y0 = yh - round(l.h) as i64;
            for y in y0.max(0)..(h as i64).min(yh) {
                let col = match (l.top, l.snow) {
                    (Some(top), _) if y == y0 => top,
                    (_, Some(sn)) if y < yh - round(sn) as i64 => 0xe8ecf4,
                    _ => l.c,
                };
                buf[y as usize * w + x] = ti(col);
            }
        }
        if night && citta && hash((X / 3.0).floor() * 7.0) > 0.8 {
            let y = yh - 2 - (hash((X / 3.0).floor()) * 5.0).floor() as i64;
            if y >= 0 && y < yh && y < h as i64 {
                buf[y as usize * w + x] = ti(EM | 0xffd27a);
            }
        }
    }
}

/// Lo sfondo nel buffer (pixel `abgr`): cielo, stelle e luna o sole, orizzonte, pavimento.
pub fn background(w_: &World, buf: &mut [u32], c: &Camera, t: f64) {
    let (w, h, yh) = (c.w, c.h, c.yh);
    if buf.len() < w * h || w == 0 || h == 0 {
        return;
    }
    volta(w_.sky, w_.env == Env::Centro, buf, c, &|x, ly| horizon(w_.env, x, ly));
    let y0 = yh.clamp(0, h as i64) as usize;
    let giu = &mut buf[y0 * w..h * w];
    // un quadro grande (il palco del profilo) si divide fra i processori; il web ne ha uno solo
    let n = if cfg!(target_arch = "wasm32") || giu.len() < 40_000 {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get()).min(4)
    };
    if n == 1 {
        return suolo(w_, giu, c, y0, t);
    }
    let righe = (h - y0).div_ceil(n);
    std::thread::scope(|s| {
        for (i, fascia) in giu.chunks_mut(righe * w).enumerate() {
            s.spawn(move || suolo(w_, fascia, c, y0 + i * righe, t));
        }
    });
}

/// Le righe del pavimento da `y0` in giù, quante ne stanno in `buf`.
fn suolo(w_: &World, buf: &mut [u32], c: &Camera, y0: usize, t: f64) {
    let (w, f, cx, cy) = (c.w, c.f, c.cx, c.cy);
    let (F, R, U, cam) = (c.f3, c.r3, c.u3, c.cam);
    let tr = &w_.t;
    let mut last = (u32::MAX, 0u32);
    // la grana (e per quali `fp` vale) e la sua casella: quasi sempre quelle del pixel accanto
    let (mut q, mut vale) = (1.0, (1.0, 0.0));
    let mut casella = (f64::NAN, f64::NAN, 0.0, 0.0);
    for (r, riga) in buf.chunks_mut(w).enumerate() {
        let yv = cy - (y0 + r) as f64 - 0.5;
        for (x, px) in riga.iter_mut().enumerate() {
            let xv = x as f64 + 0.5 - cx;
            let dx = F[0] * f + R[0] * xv + U[0] * yv;
            let dy = F[1] * f + R[1] * xv + U[1] * yv;
            let dz = F[2] * f + R[2] * xv + U[2] * yv;
            if dz >= -1e-6 {
                continue;
            }
            let tt = -cam[2] / dz;
            let dl = (dx * dx + dy * dy + dz * dz).sqrt();
            let fp = tt * dl / f * (dl / -dz).min(4.0) * 0.6;
            let X = cam[0] + dx * tt;
            let Y = cam[1] + dy * tt;
            if !(fp > vale.0 && fp < vale.1) {
                q = 2f64.powf(round(fp.log2())).max(1.0);
                // da q/√2 a q·√2, un filo più stretto
                vale = (if q > 1.0 { q * (FRAC_1_SQRT_2 + 1e-6) } else { 0.0 }, q * (SQRT_2 - 1e-6));
            }
            let (gx, gy) = ((X / q).floor(), (Y / q).floor());
            if (gx, gy, q) != (casella.0, casella.1, casella.2) {
                casella = (gx, gy, q, h2(gx, gy));
            }
            let col = floor(w_.env, tr, tr.query(X, Y), X, Y, fp, casella.3, w_.night, t);
            if col != last.0 {
                last = (col, tint(col, w_.sky));
            }
            *px = last.1;
        }
    }
}
