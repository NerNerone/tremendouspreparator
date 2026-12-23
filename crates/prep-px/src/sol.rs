//! Skin «solide»: forme semplici (ellissoidi, scatole, cilindri, capsule, prismi) disegnate pixel
//! per pixel da qualsiasi lato, con tre toni piatti e il contorno. Porta fedele di `core.js` dei
//! mockup approvati.

use crate::js::round;
use std::rc::Rc;

pub type V3 = [f64; 3];
pub type M3 = [V3; 3];

/// Colore 0xRRGGBB; con questo bit acceso è una luce propria («!» nei mockup): niente tinta del cielo.
pub const EM: u32 = 1 << 24;
/// Con questo bit acceso è vetro: si vede quello che c'è dietro, velato da questo colore.
pub const VT: u32 = 1 << 25;

/// Mescola due colori 0xRRGGBB: `k` è la parte di `b`. Se `a` è una luce lo resta.
pub fn mix(a: u32, b: u32, k: f64) -> u32 {
    let f = |s: u32| {
        let (x, y) = ((a >> s & 255) as f64, (b >> s & 255) as f64);
        (round(x + (y - x) * k).clamp(0.0, 255.0) as u32) << s
    };
    (a & EM) | f(16) | f(8) | f(0)
}

pub const TAU: f64 = std::f64::consts::TAU;
pub const PI: f64 = std::f64::consts::PI;
pub const AX: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Tavolozza: tre toni (chiaro, medio, scuro) o uno solo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pal {
    pub c: [u32; 3],
    pub n: u8,
}

impl Pal {
    pub const fn new(a: u32, b: u32, c: u32) -> Pal {
        Pal { c: [a, b, c], n: 3 }
    }
    pub const fn one(a: u32) -> Pal {
        Pal { c: [a, a, a], n: 1 }
    }
    pub fn last(&self) -> u32 {
        self.c[self.n as usize - 1]
    }
    pub fn map(&self, f: impl Fn(u32) -> u32) -> Pal {
        Pal { c: [f(self.c[0]), f(self.c[1]), f(self.c[2])], n: self.n }
    }
}

/// Tre toni come costante: `p3(0xffffff, 0xe9ecf0, 0xa9b0bb)`.
pub const fn p3(a: u32, b: u32, c: u32) -> Pal {
    Pal::new(a, b, c)
}

/// Schiarisce (k > 1, verso il bianco) o scurisce (k < 1). Le luci restano come sono.
pub fn shade(c: u32, k: f64) -> u32 {
    if c & EM != 0 {
        return c;
    }
    let f = |v: u32| {
        let v = v as f64;
        let r = if k > 1.0 { v + (255.0 - v) * (k - 1.0) } else { v * k };
        round(r).clamp(0.0, 255.0) as u32
    };
    (f(c >> 16 & 255) << 16) | (f(c >> 8 & 255) << 8) | f(c & 255)
}

/// I tre toni di un colore: chiaro (×1,32 verso il bianco), il colore, scuro (×0,6).
pub fn pal(c: u32) -> Pal {
    pal_k(c, 1.32, 0.6)
}

pub fn pal_k(c: u32, a: f64, b: f64) -> Pal {
    Pal::new(shade(c, a), c, shade(c, b))
}

/// Luce della scena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sky {
    Day,
    Sunset,
    Night,
}

/// Tinta della luce sulla skin al tramonto e di notte; le luci proprie no.
pub fn tint(c: u32, sky: Sky) -> u32 {
    if c & EM != 0 {
        return c & 0xff_ffff;
    }
    let (r, g, b) = ((c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64);
    let (r, g, b) = match sky {
        Sky::Day => return c,
        Sky::Night => (r * 0.4 + 10.0, g * 0.44 + 14.0, b * 0.58 + 28.0),
        Sky::Sunset => ((r * 0.95 + 26.0).min(255.0), g * 0.78 + 8.0, b * 0.7 + 18.0),
    };
    let q = |v: f64| round(v).clamp(0.0, 255.0) as u32;
    (q(r) << 16) | (q(g) << 8) | q(b)
}

// —— vettori ——
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub fn nrm(a: V3) -> V3 {
    mul(a, 1.0 / len(a))
}
pub fn rot_y(p: f64) -> M3 {
    let (s, c) = p.sin_cos();
    [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]]
}
pub fn rot_x(p: f64) -> M3 {
    let (s, c) = p.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}
pub fn rot_z(p: f64) -> M3 {
    let (s, c) = p.sin_cos();
    [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]
}
pub fn mat(a: M3, b: M3) -> M3 {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}
/// Assi locali con x lungo `v` (e un «su» scelto se non dato).
pub fn axis(v: V3, upv: Option<V3>) -> M3 {
    let x = nrm(v);
    let up = upv.unwrap_or(if x[2].abs() < 0.95 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] });
    let y = nrm(cross(up, x));
    let z = cross(x, y);
    [x, y, z]
}

/// Rotazione da imbardata (attorno a z), beccheggio (attorno a y, positivo = muso giù) e rollio
/// (attorno a x), come matrice che si applica ai vettori con [`ruota`].
pub fn rot_ypr(yaw: f64, pitch: f64, roll: f64) -> M3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    [
        [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
        [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
        [-sp, cp * sr, cp * cr],
    ]
}
/// Vettore girato da una matrice di [`rot_ypr`].
pub fn ruota(r: M3, v: V3) -> V3 {
    [dot(r[0], v), dot(r[1], v), dot(r[2], v)]
}
/// Muove una forma già fatta come un corpo rigido: la gira di `r` attorno a `pv`, poi la sposta
/// di `t`. Serve a far rollare, beccheggiare e torcere un corpo intero (non solo le zampe).
pub fn muovi(p: &mut Prim, r: M3, pv: V3, t: V3) {
    let to = add(pv, t);
    p.c = add(to, ruota(r, sub(p.c, pv)));
    if let Shape::H { planes, .. } = &mut p.shape {
        for (n, d) in planes.iter_mut() {
            let n2 = ruota(r, *n);
            *d = *d - dot(*n, pv) + dot(n2, to);
            *n = n2;
        }
    } else {
        p.ax = p.ax.map(|e| ruota(r, e));
    }
}
/// Punto del corpo mosso come in [`muovi`].
pub fn muovi_pt(x: V3, r: M3, pv: V3, t: V3) -> V3 {
    add(add(pv, t), ruota(r, sub(x, pv)))
}

/// Dove un raggio tocca una forma: distanza, normale (nel mondo) e punto (locale; nel mondo per i prismi).
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f64,
    pub n: V3,
    pub l: V3,
}

pub type Dec = Rc<dyn Fn(V3, &Hit) -> Option<Pal>>;
pub type Cut = Rc<dyn Fn(V3, &Hit) -> bool>;

#[derive(Clone)]
pub enum Shape {
    /// ellissoide di semiassi r
    E,
    /// scatola di mezze misure r
    B,
    /// cilindro lungo y locale: r = [raggio, mezza larghezza, raggio]
    C,
    /// prisma convesso: piani (normale, distanza) nel mondo, raggio del contorno
    H { planes: Vec<(V3, f64)>, rad: f64 },
}

#[derive(Clone)]
pub struct Prim {
    pub shape: Shape,
    pub c: V3,
    pub r: V3,
    pub ax: M3,
    pub p: Pal,
    pub g: Option<i32>,
    pub dec: Option<Dec>,
    pub cut: Option<Cut>,
}

impl Prim {
    /// Gruppo: le forme dello stesso gruppo non si fanno il contorno fra loro.
    pub fn g(mut self, g: i32) -> Self {
        self.g = Some(g);
        self
    }
    pub fn ax(mut self, ax: M3) -> Self {
        self.ax = ax;
        self
    }
    /// Disegno sulla superficie: un'altra tavolozza dove serve.
    pub fn dec(mut self, f: impl Fn(V3, &Hit) -> Option<Pal> + 'static) -> Self {
        self.dec = Some(Rc::new(f));
        self
    }
    /// Ritaglio: dove vale `true` la forma non c'è.
    pub fn cut(mut self, f: impl Fn(V3, &Hit) -> bool + 'static) -> Self {
        self.cut = Some(Rc::new(f));
        self
    }
    pub(crate) fn bound(&self) -> (V3, f64) {
        let r = self.r;
        match &self.shape {
            Shape::H { rad, .. } => (self.c, *rad),
            Shape::B => (self.c, len(r)),
            Shape::C => (self.c, (r[0] * r[0] + r[1] * r[1]).sqrt()),
            Shape::E => (self.c, r[0].max(r[1]).max(r[2])),
        }
    }
}

fn prim(shape: Shape, c: V3, r: V3, p: Pal) -> Prim {
    Prim { shape, c, r, ax: AX, p, g: None, dec: None, cut: None }
}
/// Ellissoide.
pub fn e(c: V3, r: V3, p: Pal) -> Prim {
    prim(Shape::E, c, r, p)
}
/// Scatola.
pub fn b(c: V3, r: V3, p: Pal) -> Prim {
    prim(Shape::B, c, r, p)
}
/// Cilindro di raggio `rr` e mezza larghezza `hw`, asse lungo y.
pub fn cy(c: V3, rr: f64, hw: f64, p: Pal) -> Prim {
    prim(Shape::C, c, [rr, hw, rr], p)
}
/// Capsula da p0 a p1 (un ellissoide allungato), spessore `rad` e `rz` in altezza.
pub fn cap_full(p0: V3, p1: V3, rad: f64, rz: Option<f64>, up: Option<V3>, p: Pal) -> Prim {
    let v = sub(p1, p0);
    let l = {
        let l = len(v);
        if l == 0.0 {
            0.01
        } else {
            l
        }
    };
    e(mul(add(p0, p1), 0.5), [l / 2.0 + rad * 0.55, rad, rz.unwrap_or(rad)], p)
        .ax(axis(if l > 0.01 { v } else { [1.0, 0.0, 0.0] }, up))
}
pub fn cap(p0: V3, p1: V3, rad: f64, p: Pal) -> Prim {
    cap_full(p0, p1, rad, None, None, p)
}
pub fn cap_rz(p0: V3, p1: V3, rad: f64, rz: f64, p: Pal) -> Prim {
    cap_full(p0, p1, rad, Some(rz), None, p)
}

/// Opzioni del prisma.
#[derive(Clone, Copy)]
pub struct PrOpt {
    /// centro in larghezza
    pub y: f64,
    /// mezza larghezza in cima (i fianchi si stringono)
    pub top: Option<f64>,
    pub ax: Option<M3>,
    pub pc: V3,
}
/// Prisma senza opzioni.
pub const PO: PrOpt = PrOpt { y: 0.0, top: None, ax: None, pc: [0.0; 3] };
impl Default for PrOpt {
    fn default() -> Self {
        PO
    }
}
/// Prisma con i fianchi che in cima arrivano a `top`.
pub fn top(t: f64) -> PrOpt {
    PrOpt { top: Some(t), ..PO }
}

/// Prisma: profilo convesso (x, z) estruso in larghezza ±hw, con fianchi che si stringono in alto.
pub fn pr(prof: &[[f64; 2]], hw: f64, p: Pal, o: PrOpt) -> Prim {
    let mut prof: Vec<[f64; 2]> = prof.to_vec();
    let mut area = 0.0;
    for i in 0..prof.len() {
        let (a, q) = (prof[i], prof[(i + 1) % prof.len()]);
        area += a[0] * q[1] - q[0] * a[1];
    }
    if area < 0.0 {
        prof.reverse();
    }
    let y0 = o.y;
    let top = o.top.unwrap_or(hw);
    let z0 = prof.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let z1 = prof.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let tau = ((hw - top) / (z1 - z0).max(0.01)).atan();
    let (st, ct) = tau.sin_cos();
    let mut planes: Vec<(V3, f64)> = vec![];
    for i in 0..prof.len() {
        let (a, q) = (prof[i], prof[(i + 1) % prof.len()]);
        let (dx, dz) = (q[0] - a[0], q[1] - a[1]);
        let l = (dx * dx + dz * dz).sqrt();
        if l < 1e-6 {
            continue;
        }
        let n = [dz / l, 0.0, -dx / l];
        planes.push((n, n[0] * a[0] + n[2] * a[1]));
    }
    planes.push(([0.0, ct, st], hw * ct + y0 * ct + z0 * st));
    planes.push(([0.0, -ct, st], hw * ct - y0 * ct + z0 * st));
    let x0 = prof.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let x1 = prof.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let mut c = [(x0 + x1) / 2.0, y0, (z0 + z1) / 2.0];
    let rad = (((x1 - x0) / 2.0).powi(2) + hw * hw + ((z1 - z0) / 2.0).powi(2)).sqrt();
    if let Some(m) = o.ax {
        let pc = o.pc;
        let tr = |n: V3| -> V3 { [0, 1, 2].map(|j| n[0] * m[0][j] + n[1] * m[1][j] + n[2] * m[2][j]) };
        planes = planes
            .into_iter()
            .map(|(n, d)| {
                let nw = tr(n);
                (nw, d + dot(nw, pc))
            })
            .collect();
        c = add(tr(c), pc);
    }
    prim(Shape::H { planes, rad }, c, [0.0; 3], p)
}

pub(crate) fn hit(p: &Prim, o: V3, d: V3) -> Option<Hit> {
    if let Shape::H { planes, .. } = &p.shape {
        let (mut t0, mut t1, mut bn) = (f64::NEG_INFINITY, f64::INFINITY, None);
        for &(n, dd) in planes {
            let den = dot(n, d);
            let num = dd - dot(n, o);
            if den.abs() < 1e-9 {
                if num < 0.0 {
                    return None;
                }
                continue;
            }
            let t = num / den;
            if den < 0.0 {
                if t > t0 {
                    t0 = t;
                    bn = Some(n);
                }
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return None;
            }
        }
        let n = bn?;
        return Some(Hit { t: t0, n, l: add(o, mul(d, t0)) });
    }
    let lo = sub(o, p.c);
    let [ex, ey, ez] = p.ax;
    let oo = [dot(lo, ex), dot(lo, ey), dot(lo, ez)];
    let dd = [dot(d, ex), dot(d, ey), dot(d, ez)];
    let at = |t: f64| [oo[0] + dd[0] * t, oo[1] + dd[1] * t, oo[2] + dd[2] * t];
    let fin = |t: f64, nl: V3, l: V3| -> Option<Hit> {
        Some(Hit { t, n: nrm(add(add(mul(ex, nl[0]), mul(ey, nl[1])), mul(ez, nl[2]))), l })
    };
    let r = p.r;
    match p.shape {
        Shape::E => {
            let os = [oo[0] / r[0], oo[1] / r[1], oo[2] / r[2]];
            let ds = [dd[0] / r[0], dd[1] / r[1], dd[2] / r[2]];
            let a = dot(ds, ds);
            let b = 2.0 * dot(os, ds);
            let c = dot(os, os) - 1.0;
            let q = b * b - 4.0 * a * c;
            if q < 0.0 {
                return None;
            }
            let t = (-b - q.sqrt()) / (2.0 * a);
            let l = at(t);
            fin(t, [l[0] / (r[0] * r[0]), l[1] / (r[1] * r[1]), l[2] / (r[2] * r[2])], l)
        }
        Shape::B => {
            let (mut t0, mut t1, mut axi) = (f64::NEG_INFINITY, f64::INFINITY, 0);
            for i in 0..3 {
                if dd[i].abs() < 1e-9 {
                    if oo[i].abs() > r[i] {
                        return None;
                    }
                    continue;
                }
                let mut a = (-r[i] - oo[i]) / dd[i];
                let mut b = (r[i] - oo[i]) / dd[i];
                if a > b {
                    std::mem::swap(&mut a, &mut b);
                }
                if a > t0 {
                    t0 = a;
                    axi = i;
                }
                t1 = t1.min(b);
                if t0 > t1 {
                    return None;
                }
            }
            let mut n = [0.0; 3];
            n[axi] = if dd[axi] > 0.0 { -1.0 } else { 1.0 };
            fin(t0, n, at(t0))
        }
        Shape::C => {
            let (rr, hw) = (r[0], r[1]);
            let (mut best, mut bn) = (f64::INFINITY, None);
            let a = dd[0] * dd[0] + dd[2] * dd[2];
            if a > 1e-9 {
                let b = 2.0 * (oo[0] * dd[0] + oo[2] * dd[2]);
                let c = oo[0] * oo[0] + oo[2] * oo[2] - rr * rr;
                let q = b * b - 4.0 * a * c;
                if q >= 0.0 {
                    let ts = (-b - q.sqrt()) / (2.0 * a);
                    let y = oo[1] + dd[1] * ts;
                    if y.abs() <= hw {
                        best = ts;
                        bn = Some([oo[0] + dd[0] * ts, 0.0, oo[2] + dd[2] * ts]);
                    }
                }
            }
            if dd[1].abs() > 1e-9 {
                for sg in [-1.0, 1.0] {
                    let tc = (sg * hw - oo[1]) / dd[1];
                    let (x, z) = (oo[0] + dd[0] * tc, oo[2] + dd[2] * tc);
                    if x * x + z * z <= rr * rr && tc < best {
                        best = tc;
                        bn = Some([0.0, sg, 0.0]);
                    }
                }
            }
            let n = bn?;
            fin(best, n, at(best))
        }
        Shape::H { .. } => unreachable!(),
    }
}

/// Uno sprite già disegnato: pixel RGBA (0 = trasparente) e il punto d'origine del modello.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub ox: i32,
    pub oy: i32,
    /// 0x00RRGGBB con il bit 24 acceso dove c'è colore (vedi [`Sprite::rgba`])
    pub px: Vec<u32>,
    /// forma (indice + 1) la cui faccia guarda in alto in quel pixel, 0 altrove: ci cadono le ombre di chi ci sta sopra
    pub up: Vec<u16>,
}

impl Sprite {
    /// Colore del pixel (x, y), se c'è.
    pub fn at(&self, x: usize, y: usize) -> Option<u32> {
        let v = self.px[y * self.w + x];
        (v != 0).then_some(v & 0xff_ffff)
    }
}

/// Disegna le forme viste dall'azimut `a` e dall'elevazione `e` (radianti), `s` pixel per unità.
pub fn render(prims: &[Prim], a: f64, el: f64, s: f64, sky: Sky) -> Sprite {
    let (se, ce) = el.sin_cos();
    let (sa, ca) = a.sin_cos();
    let c = [ce * ca, ce * sa, se];
    let d = mul(c, -1.0);
    let r = [-sa, ca, 0.0];
    let u = cross(r, d);
    let lt = nrm(add(add(mul(r, -0.5), mul(u, 0.85)), mul(c, 0.55)));
    struct Q {
        sx: f64,
        sy: f64,
        rr: f64,
        gi: i32,
        x0: f64,
        x1: f64,
        y0: f64,
        y1: f64,
    }
    let (mut x0, mut x1, mut y0, mut y1) = (1e9f64, -1e9f64, 1e9f64, -1e9f64);
    let mut ps: Vec<Q> = prims
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (cc, rad) = p.bound();
            let (sx, sy, rr) = (dot(cc, r) * s, -dot(cc, u) * s, rad * s + 1.0);
            x0 = x0.min(sx - rr);
            x1 = x1.max(sx + rr);
            y0 = y0.min(sy - rr);
            y1 = y1.max(sy + rr);
            Q { sx, sy, rr, gi: p.g.map(|g| 1000 + g).unwrap_or(i as i32), x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0 }
        })
        .collect();
    if prims.is_empty() {
        return Sprite { w: 1, h: 1, ox: 0, oy: 0, px: vec![0], up: vec![0] };
    }
    let ox = (-x0).ceil() + 2.0;
    let oy = (-y0).ceil() + 2.0;
    let w = ((x1 - x0).ceil() + 5.0) as usize;
    let h = ((y1 - y0).ceil() + 5.0) as usize;
    for q in &mut ps {
        q.x0 = ox + q.sx - q.rr;
        q.x1 = ox + q.sx + q.rr;
        q.y0 = oy + q.sy - q.rr;
        q.y1 = oy + q.sy + q.rr;
    }
    const NONE: u32 = u32::MAX;
    let n = w * h;
    let mut col = vec![NONE; n];
    // come nei mockup: profondità in f32
    let mut dep = vec![0.0f32; n];
    let mut gid = vec![-1i32; n];
    let mut up = vec![0u16; n];
    let mut dk = vec![0u32; n];
    for py in 0..h {
        for px in 0..w {
            let (fx, fy) = (px as f64, py as f64);
            let xx = (fx + 0.5 - ox) / s;
            let yy = (oy - fy - 0.5) / s;
            let org = add(add(mul(r, xx), mul(u, yy)), mul(c, 600.0));
            // il vetro si attraversa: si cerca cosa c'è dietro e lo si vela col colore del vetro
            let mut skip = [usize::MAX; 2];
            let mut vetro: Option<u32> = None;
            let mut found = None;
            for pass in 0..3 {
                let mut best: Option<(Hit, usize)> = None;
                let mut bg = 0;
                for (k, q) in ps.iter().enumerate() {
                    if fx < q.x0 || fx > q.x1 || fy < q.y0 || fy > q.y1 || skip.contains(&k) {
                        continue;
                    }
                    let p = &prims[k];
                    let Some(hh) = hit(p, org, d) else { continue };
                    if let Some((b, _)) = &best {
                        if hh.t >= b.t {
                            continue;
                        }
                    }
                    if let Some(cut) = &p.cut {
                        if cut(hh.l, &hh) {
                            continue;
                        }
                    }
                    best = Some((hh, k));
                    bg = q.gi;
                }
                let Some((hh, k)) = best else { break };
                let p = &prims[k];
                let mut pal_ = p.p;
                if let Some(dec) = &p.dec {
                    if let Some(rp) = dec(hh.l, &hh) {
                        pal_ = rp;
                    }
                }
                if pal_.c[0] & VT != 0 && pass < 2 {
                    let kk = dot(hh.n, lt);
                    vetro.get_or_insert(pal_.c[if kk > 0.5 { 0 } else { 1 }] & !VT);
                    skip[pass] = k;
                    continue;
                }
                found = Some((hh, k, pal_, bg));
                break;
            }
            let Some((hh, k, pal_, bg)) = found else {
                if let Some(v) = vetro {
                    let i = py * w + px;
                    col[i] = v;
                    dk[i] = v;
                    dep[i] = 0.0;
                    gid[i] = -2;
                }
                continue;
            };
            let kk = dot(hh.n, lt);
            let i = py * w + px;
            if hh.n[2] > 0.9 {
                up[i] = k as u16 + 1;
            }
            let mut tone = if kk > 0.5 {
                0
            } else if kk > 0.02 {
                1
            } else {
                2
            };
            if (kk - 0.5).abs() < 0.035 && ((px + py) & 1) == 1 {
                tone = if tone == 0 { 1 } else { 0 };
            }
            if pal_.n == 1 {
                tone = 0;
            }
            col[i] = match vetro {
                Some(v) => mix(pal_.c[tone] & !VT, v, 0.4),
                None => pal_.c[tone],
            };
            dep[i] = hh.t as f32;
            gid[i] = bg;
            dk[i] = pal_.last() & !VT;
        }
    }
    let mut out = col.clone();
    const N4: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = (y as usize) * w + x as usize;
            if col[i] == NONE {
                for (dx, dy) in N4 {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                        continue;
                    }
                    let j = yy as usize * w + xx as usize;
                    if col[j] != NONE {
                        out[i] = if dk[j] & EM != 0 { dk[j] & 0xff_ffff } else { shade(dk[j], 0.42) };
                        break;
                    }
                }
                continue;
            }
            if col[i] & EM != 0 {
                continue;
            }
            for (dx, dy) in N4 {
                let (xx, yy) = (x + dx, y + dy);
                if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                    continue;
                }
                let j = yy as usize * w + xx as usize;
                if col[j] != NONE && gid[j] != gid[i] && dep[i] as f64 > dep[j] as f64 + 2.2 {
                    out[i] = shade(dk[i], 0.5);
                    break;
                }
            }
        }
    }
    let px = out.into_iter().map(|c| if c == NONE { 0 } else { tint(c, sky) | EM }).collect();
    Sprite { w, h, ox: ox as i32, oy: oy as i32, px, up }
}

/// Le forme viste in prospettiva da `eye`, guardando lungo `fwd` (orizzontale) con l'alto in +z:
/// `f` pixel di focale, centro ottico (`cx`, `cy`), quadro `w`×`h`. Come [`render`] (stesse luci,
/// vetri e contorni), ma da dentro: è la prima persona. Lo sprite copre tutto il quadro, con
/// l'origine in alto a sinistra; si scartano i punti a meno di `near` dall'occhio.
#[allow(clippy::too_many_arguments)]
pub fn render_view(
    prims: &[Prim],
    eye: V3,
    fwd: V3,
    f: f64,
    cx: f64,
    cy: f64,
    w: usize,
    h: usize,
    near: f64,
    sky: Sky,
) -> Sprite {
    let fw = nrm(fwd);
    let r = nrm(cross(fw, [0.0, 0.0, 1.0]));
    let u = cross(r, fw);
    // la stessa luce della vista dall'alto (da sinistra, in alto, verso chi guarda)
    let lt = nrm(add(add(mul(r, -0.5), mul(u, 0.85)), mul(fw, -0.55)));
    // riquadro sullo schermo di ogni forma (tutto il quadro se è intorno all'occhio o dietro)
    let boxes: Vec<(f64, f64, f64, f64)> = prims
        .iter()
        .map(|p| {
            let (c, rad) = p.bound();
            let v = sub(c, eye);
            let z = dot(v, fw);
            if z - rad <= near.max(0.5) {
                return (f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
            }
            let (sx, sy) = (cx + f * dot(v, r) / z, cy - f * dot(v, u) / z);
            let rr = f * rad / (z - rad) + 1.0;
            (sx - rr, sx + rr, sy - rr, sy + rr)
        })
        .collect();
    let gi: Vec<i32> = prims.iter().enumerate().map(|(i, p)| p.g.map(|g| 1000 + g).unwrap_or(i as i32)).collect();
    // le forme che racchiudono l'occhio (l'abitacolo): se ne vede la parete interna, in ombra
    const LONTANO: f64 = 1000.0;
    let esce = |p: &Prim, d: V3| -> Option<Hit> {
        let mut h = hit(p, add(eye, mul(d, LONTANO)), mul(d, -1.0))?;
        h.t = LONTANO - h.t - 0.05;
        Some(h)
    };
    let su = [0.0, 0.0, 1.0];
    let dentro: Vec<bool> = prims
        .iter()
        .map(|p| hit(p, eye, su).is_some_and(|h| h.t < 0.0) && esce(p, su).is_some_and(|h| h.t > 0.0))
        .collect();
    const NONE: u32 = u32::MAX;
    let n = w * h;
    let mut col = vec![NONE; n];
    let mut dep = vec![0.0f32; n];
    let mut gid = vec![-1i32; n];
    let mut dk = vec![0u32; n];
    for py in 0..h {
        for px in 0..w {
            let (fx, fy) = (px as f64 + 0.5, py as f64 + 0.5);
            let d = nrm(add(add(fw, mul(r, (fx - cx) / f)), mul(u, (cy - fy) / f)));
            let mut skip = [usize::MAX; 2];
            let mut vetro: Option<u32> = None;
            let mut found = None;
            for pass in 0..3 {
                let mut best: Option<(Hit, usize)> = None;
                for (k, b) in boxes.iter().enumerate() {
                    if fx < b.0 || fx > b.1 || fy < b.2 || fy > b.3 || skip.contains(&k) {
                        continue;
                    }
                    let p = &prims[k];
                    let Some(mut hh) = hit(p, eye, d) else { continue };
                    if hh.t < near && dentro[k] {
                        let Some(ex) = esce(p, d) else { continue };
                        hh = ex;
                    }
                    if hh.t < near || best.as_ref().is_some_and(|(b, _)| hh.t >= b.t) {
                        continue;
                    }
                    if let Some(cut) = &p.cut {
                        if cut(hh.l, &hh) {
                            continue;
                        }
                    }
                    best = Some((hh, k));
                }
                let Some((hh, k)) = best else { break };
                let p = &prims[k];
                let mut pal_ = p.p;
                if let Some(dec) = &p.dec {
                    if let Some(rp) = dec(hh.l, &hh) {
                        pal_ = rp;
                    }
                }
                if pal_.c[0] & VT != 0 && pass < 2 {
                    let kk = dot(hh.n, lt);
                    vetro.get_or_insert(pal_.c[if kk > 0.5 { 0 } else { 1 }] & !VT);
                    skip[pass] = k;
                    continue;
                }
                found = Some((hh, k, pal_));
                break;
            }
            let i = py * w + px;
            let Some((hh, k, pal_)) = found else {
                // dal vetro, senza niente dietro, si vede la pista: appena velata
                continue;
            };
            let kk = dot(hh.n, lt);
            let mut tone = if kk > 0.5 {
                0
            } else if kk > 0.02 {
                1
            } else {
                2
            };
            if (kk - 0.5).abs() < 0.035 && ((px + py) & 1) == 1 {
                tone = if tone == 0 { 1 } else { 0 };
            }
            if pal_.n == 1 {
                tone = 0;
            }
            // dentro: il cielo dell'abitacolo chiaro, le pareti col colore del mezzo in ombra
            let c = match dentro[k] {
                true if hh.n[2] > 0.5 => [0x8c877e, 0x7a756c][(px + py) & 1 & (py / 2)],
                true => shade(pal_.c[2] & !VT, 0.8),
                false => pal_.c[tone],
            };
            col[i] = match vetro {
                Some(v) => mix(c & !VT, v, 0.4),
                None => c,
            };
            dep[i] = hh.t as f32;
            gid[i] = gi[k];
            dk[i] = pal_.last() & !VT;
        }
    }
    // contorni: verso il vuoto e tra forme a profondità diverse (in proporzione: da vicino
    // conta di più)
    let mut out = col.clone();
    const N4: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = (y as usize) * w + x as usize;
            if col[i] == NONE || col[i] & EM != 0 {
                continue;
            }
            for (dx, dy) in N4 {
                let (xx, yy) = (x + dx, y + dy);
                if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                    continue;
                }
                let j = yy as usize * w + xx as usize;
                let edge = col[j] == NONE || (gid[j] != gid[i] && dep[i] as f64 > dep[j] as f64 * 1.08 + 0.6);
                if edge {
                    out[i] = shade(dk[i], 0.5);
                    break;
                }
            }
        }
    }
    let px = out.into_iter().map(|c| if c == NONE { 0 } else { tint(c, sky) | EM }).collect();
    Sprite { w, h, ox: 0, oy: 0, px, up: vec![0; n] }
}
