//! Le piste dei cinque ambienti e gli oggetti di scena lungo la pista (`scene3.js`).

use crate::js::{hash, modp, round};
use std::f64::consts::{PI, TAU};

/// Gli ambienti della vista a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Env {
    Circuito,
    Natura,
    Centro,
    Autostrada,
    Mare,
}

impl Env {
    pub const ALL: [Env; 5] = [Env::Circuito, Env::Natura, Env::Centro, Env::Autostrada, Env::Mare];
    pub fn name(self) -> &'static str {
        match self {
            Env::Circuito => "circuito",
            Env::Natura => "natura",
            Env::Centro => "centro",
            Env::Autostrada => "autostrada",
            Env::Mare => "mare",
        }
    }
    pub fn from_name(s: &str) -> Option<Env> {
        Env::ALL.into_iter().find(|e| e.name() == s)
    }
}

/// Punto sulla pista: posizione e direzione.
#[derive(Clone, Copy, Debug)]
pub struct At {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}

/// La pista ricampionata ogni `SP` unità, con una griglia per trovare il punto più vicino.
pub struct Track {
    pub sx: Vec<f64>,
    pub sy: Vec<f64>,
    pub ns: usize,
    pub l: f64,
    pub hw: f64,
    /// anello: raggio in funzione dell'angolo (fuori dalla griglia: dentro = lato lontano)
    ring: Option<(f64, f64)>,
    g0: (i64, i64),
    gn: (i64, i64),
    /// per cella: inizio e numero dei campioni in `cand`
    cells: Vec<(u32, u32)>,
    /// campioni candidati delle celle, contigui: (x, y, indice)
    cand: Vec<(f64, f64, u32)>,
}

pub const SP: f64 = 5.0;
const G: f64 = 64.0;

fn ring_r(r0: f64, ph: f64, th: f64) -> f64 {
    r0 * (1.0 + 0.18 * (3.0 * th + ph).sin() + 0.08 * (5.0 * th).sin())
}

impl Track {
    /// `exact`: ogni cella tiene tutti i campioni che possono essere i più vicini a un suo punto; se no
    /// la griglia sfoltita dei mockup, che basta a un anello largo ma perde i tratti di fine giro
    /// dove la pista passa più volte vicino a sé stessa.
    fn new(pts: &[[f64; 2]], hw: f64, ring: Option<(f64, f64)>, exact: bool) -> Track {
        let n = pts.len();
        let mut raw: Vec<[f64; 2]> = Vec::with_capacity(n * 20);
        for i in 0..n {
            let p0 = pts[(i + n - 1) % n];
            let p1 = pts[i];
            let p2 = pts[(i + 1) % n];
            let p3 = pts[(i + 2) % n];
            for j in 0..20 {
                let u = j as f64 / 20.0;
                let u2 = u * u;
                let u3 = u2 * u;
                let c = |d: usize| {
                    0.5 * (2.0 * p1[d]
                        + (-p0[d] + p2[d]) * u
                        + (2.0 * p0[d] - 5.0 * p1[d] + 4.0 * p2[d] - p3[d]) * u2
                        + (-p0[d] + 3.0 * p1[d] - 3.0 * p2[d] + p3[d]) * u3)
                };
                raw.push([c(0), c(1)]);
            }
        }
        let (mut sx, mut sy) = (vec![raw[0][0]], vec![raw[0][1]]);
        let mut acc = 0.0;
        for i in 1..=raw.len() {
            let a = raw[i - 1];
            let b = raw[i % raw.len()];
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            let mut u = 0.0;
            while acc + l - u >= SP {
                u += SP - acc;
                acc = 0.0;
                sx.push(a[0] + (b[0] - a[0]) * u / l);
                sy.push(a[1] + (b[1] - a[1]) * u / l);
            }
            acc += l - u;
        }
        let ns = sx.len();
        let mg = hw + 420.0;
        let cell = |v: f64| (v / G).floor() as i64;
        let mut lo = (i64::MAX, i64::MAX);
        let mut hi = (i64::MIN, i64::MIN);
        for i in 0..ns {
            lo = (lo.0.min(cell(sx[i] - mg)), lo.1.min(cell(sy[i] - mg)));
            hi = (hi.0.max(cell(sx[i] + mg)), hi.1.max(cell(sy[i] + mg)));
        }
        let gn = (hi.0 - lo.0 + 1, hi.1 - lo.1 + 1);
        let mut grid: Vec<Vec<u32>> = vec![vec![]; (gn.0 * gn.1) as usize];
        for i in 0..ns {
            for gx in cell(sx[i] - mg)..=cell(sx[i] + mg) {
                for gy in cell(sy[i] - mg)..=cell(sy[i] + mg) {
                    let a = &mut grid[((gx - lo.0) * gn.1 + gy - lo.1) as usize];
                    if exact || a.len() < 400 {
                        a.push(i as u32);
                    }
                }
            }
        }
        for (c, a) in grid.iter_mut().enumerate() {
            if exact {
                // il più vicino a un punto della cella dista dal centro al più una diagonale più del
                // più vicino al centro
                let (gx, gy) = (lo.0 + c as i64 / gn.1, lo.1 + c as i64 % gn.1);
                let (cx, cy) = ((gx as f64 + 0.5) * G, (gy as f64 + 0.5) * G);
                let d = |i: u32| (sx[i as usize] - cx).hypot(sy[i as usize] - cy);
                let lim = a.iter().map(|&i| d(i)).fold(f64::MAX, f64::min) + G * std::f64::consts::SQRT_2;
                a.retain(|&i| d(i) <= lim);
            } else if a.len() > 24 {
                // la griglia è sfoltita: al più 24 campioni per cella
                let step = a.len().div_ceil(24);
                *a = a.iter().step_by(step).copied().collect();
            }
        }
        let mut cells = Vec::with_capacity(grid.len());
        let mut cand = vec![];
        for a in &grid {
            cells.push((cand.len() as u32, a.len() as u32));
            cand.extend(a.iter().map(|&i| (sx[i as usize], sy[i as usize], i)));
        }
        Track { sx, sy, ns, l: ns as f64 * SP, hw, ring, g0: lo, gn, cells, cand }
    }

    pub fn at(&self, s: f64) -> At {
        let s = modp(s, self.l);
        let i = ((s / SP).floor() as usize).min(self.ns - 1);
        let j = (i + 1) % self.ns;
        let u = s / SP - i as f64;
        let dx = self.sx[j] - self.sx[i];
        let dy = self.sy[j] - self.sy[i];
        At { x: self.sx[i] + dx * u, y: self.sy[i] + dy * u, h: dy.atan2(dx) }
    }

    /// Il punto a distanza `d` dalla linea di mezzo (d > 0 = a sinistra).
    pub fn pt(&self, s: f64, d: f64) -> At {
        let a = self.at(s);
        At { x: a.x - a.h.sin() * d, y: a.y + a.h.cos() * d, h: a.h }
    }

    /// Verso medio della pista fra `dietro` e `avanti` da `s` (la corda): gira piano anche nelle curve
    /// strette e dipende solo dal punto, non dai quadri disegnati.
    pub fn verso(&self, s: f64, dietro: f64, avanti: f64) -> f64 {
        let (a, b) = (self.at(s - dietro), self.at(s + avanti));
        (b.y - a.y).atan2(b.x - a.x)
    }

    /// Come [`Track::pt`], ma il verso cambia piano invece che a ogni campione: chi corre di lato
    /// alla linea di mezzo non trema in curva.
    pub fn posa(&self, s: f64, d: f64) -> At {
        let a = self.at(s);
        let h = self.verso(s, 10.0, 10.0);
        At { x: a.x - h.sin() * d, y: a.y + h.cos() * d, h }
    }

    /// Distanza dalla linea di mezzo (QD, > 0 = lato lontano) e progressiva (QS) del punto, se è
    /// vicino alla pista.
    pub fn query(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let gx = (x / G).floor() as i64 - self.g0.0;
        let gy = (y / G).floor() as i64 - self.g0.1;
        if gx < 0 || gy < 0 || gx >= self.gn.0 || gy >= self.gn.1 {
            return None;
        }
        let (c0, cn) = self.cells[(gx * self.gn.1 + gy) as usize];
        if cn == 0 {
            return None;
        }
        let (sx, sy, ns) = (&self.sx, &self.sy, self.ns);
        let mut bi = 0u32;
        let mut bd = 1e18;
        for &(px, py, i) in &self.cand[c0 as usize..(c0 + cn) as usize] {
            let dx = x - px;
            let dy = y - py;
            let d = dx * dx + dy * dy;
            if d < bd {
                bd = d;
                bi = i;
            }
        }
        let mut bi = bi as usize;
        // rifinitura sui vicini: la griglia è sfoltita
        for _ in 0..6 {
            let mut moved = false;
            for nb in [(bi + 1) % ns, (bi + ns - 1) % ns] {
                let dx = x - sx[nb];
                let dy = y - sy[nb];
                let d = dx * dx + dy * dy;
                if d < bd {
                    bd = d;
                    bi = nb;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let j = (bi + 1) % ns;
        let tx = (sx[j] - sx[bi]) / SP;
        let ty = (sy[j] - sy[bi]) / SP;
        let dx = x - sx[bi];
        let dy = y - sy[bi];
        let mut qd = dx * -ty + dy * tx;
        let qs = bi as f64 * SP + dx * tx + dy * ty;
        // se il campione più vicino è lontano, niente strisce lungo la tangente
        let r = bd.sqrt() - SP;
        if qd.abs() < r {
            qd = if qd < 0.0 { -1.0 } else { 1.0 } * r;
        }
        Some((qd, qs))
    }

    /// Fuori dalla griglia: dentro l'anello = lato sinistro (lontano).
    pub fn side(&self, x: f64, y: f64) -> f64 {
        match self.ring {
            Some((r0, ph)) if x.hypot(y) < ring_r(r0, ph, y.atan2(x)) => 1.0,
            _ => -1.0,
        }
    }
}

const CTRL: [[f64; 2]; 15] = [
    [0.0, 0.0],
    [60.0, -4.0],
    [120.0, 0.0],
    [170.0, 16.0],
    [196.0, 52.0],
    [188.0, 92.0],
    [150.0, 110.0],
    [110.0, 100.0],
    [86.0, 78.0],
    [60.0, 86.0],
    [40.0, 110.0],
    [8.0, 112.0],
    [-22.0, 92.0],
    [-34.0, 56.0],
    [-24.0, 20.0],
];

/// Mezza carreggiata della pista di un ambiente.
pub fn half_width(env: Env) -> f64 {
    match env {
        Env::Circuito => 60.0,
        Env::Natura => 42.0,
        Env::Centro => 52.0,
        Env::Autostrada => 90.0,
        Env::Mare => 48.0,
    }
}

impl Track {
    /// Una pista chiusa che passa per i punti dati (per la mappa del circuito della squadra).
    pub fn from_loop(pts: &[[f64; 2]], hw: f64) -> Track {
        Track::new(pts, hw, None, true)
    }
}

/// La pista di un ambiente (costruita ogni volta: chi la usa la tiene).
pub fn track(env: Env) -> Track {
    let hw = half_width(env);
    if env == Env::Circuito {
        let pts: Vec<[f64; 2]> = CTRL.iter().map(|p| [p[0] * 12.5, p[1] * 12.5]).collect();
        return Track::new(&pts, hw, None, false);
    }
    let (r0, ph) = match env {
        Env::Natura => (1500.0, 0.4),
        Env::Centro => (1300.0, 1.9),
        Env::Autostrada => (2200.0, 3.1),
        _ => (1700.0, 5.0),
    };
    let pts: Vec<[f64; 2]> = (0..72)
        .map(|i| {
            let th = i as f64 / 72.0 * TAU;
            let r = ring_r(r0, ph, th);
            [th.cos() * r, th.sin() * r]
        })
        .collect();
    Track::new(&pts, hw, Some((r0, ph)), false)
}

// —— oggetti di scena ——

/// Cosa c'è a lato della pista.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// modello solido (casa, campanile, lampione, tribuna, cascina)
    Solid { id: &'static str, c: u32, v: u64, rot: f64 },
    /// albero, pino, palma, ombrellone disegnati a pixel
    Gen { g: Gen, hgt: f64, u: Option<u32> },
    /// guardrail e barriere: un segmento lungo 20
    Rail { z0: f64, z1: f64, z2: Option<f64>, col: u32, dk: u32, post: bool },
    /// portale sopra la pista con il cartello
    Gantry { txt: &'static [&'static str], col: u32 },
    /// cartello a lato
    Sign { txt: &'static [&'static str], brown: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gen {
    Tree,
    Pine,
    Palm,
    Umbrella,
    Cipresso,
    Olivo,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub s: f64,
    pub d: f64,
    pub k: Kind,
}

const WALLS: [u32; 7] = [0xe0b060, 0xe8a080, 0xefe0b8, 0xc8684a, 0xf0c860, 0xf0c0b0, 0xd8c0a0];

pub fn props(env: Env, t: &Track) -> Vec<Prop> {
    let (l, hw) = (t.l, t.hw);
    let mut p: Vec<Prop> = vec![];
    let mut add = |s: f64, d: f64, k: Kind| {
        let a = t.pt(s, d);
        p.push(Prop { x: a.x, y: a.y, h: a.h, s, d, k });
    };
    let solid = |id, c, v: u32| Kind::Solid { id, c, v: v as u64, rot: 0.0 };
    let lamp = |rot| Kind::Solid { id: "lampione", c: 0, v: 0, rot };
    let tree = |g, hgt| Kind::Gen { g, hgt, u: None };
    match env {
        Env::Centro => {
            let (mut s, mut i) = (0.0, 0u32);
            while s < l {
                let w = 64.0 + round(hash(i as f64 * 5.0) * 4.0) * 10.0;
                if hash(i as f64 * 17.0) > 0.93 {
                    add(s + 18.0, hw + 30.0 + 16.0, solid("campanile", 0xe8c890, i & 255));
                    s += 40.0;
                } else {
                    add(s + w / 2.0, hw + 30.0 + 24.0, solid("casa", WALLS[i as usize % 7], i & 255));
                    s += w + 2.0;
                }
                i += 1;
            }
            // dietro la prima fila: altri isolati, così dall'alto il centro è pieno
            for k in 1..=3u32 {
                let kf = k as f64;
                let (mut s, mut i) = (hash(kf * 41.0) * 60.0, 0u32);
                while s < l {
                    let j = i * 7 + k * 1009;
                    let jf = j as f64;
                    let w = 64.0 + round(hash(jf * 5.0) * 4.0) * 10.0;
                    if hash(jf * 13.0) > 0.9 {
                        add(s + 30.0, hw + 54.0 + kf * 56.0, tree(Gen::Tree, 44.0 + hash(jf) * 14.0));
                        s += 62.0;
                    } else if k == 2 && hash(jf * 17.0) > 0.95 {
                        add(s + 18.0, hw + 54.0 + kf * 56.0, solid("campanile", 0xe8c890, j & 255));
                        s += 44.0;
                    } else {
                        add(
                            s + w / 2.0,
                            hw + 54.0 + kf * 56.0,
                            solid("casa", WALLS[(i + k * 3) as usize % 7], j & 255),
                        );
                        s += w + 2.0;
                    }
                    i += 1;
                }
            }
            let mut s = 0.0;
            while s < l {
                add(s, hw + 10.0, lamp(PI));
                add(s + 75.0, -hw - 10.0, lamp(0.0));
                s += 150.0;
            }
        }
        Env::Circuito => {
            add(l - 260.0, hw + 70.0, solid("tribuna", 0xe53935, 0));
            let mut s = 0.0;
            while s < l {
                add(s, hw + 20.0, lamp(PI));
                s += 260.0;
            }
            add(30.0, 0.0, Kind::Gantry { txt: &["START"], col: 0x15171c });
        }
        Env::Autostrada => {
            let mut s = 0.0;
            while s < l {
                add(s, hw + 10.0, lamp(PI));
                s += 300.0;
            }
            const GT: [&[&str]; 3] =
                [&["MILANO  12", "TORINO 140"], &["USCITA 23", "CENTRO"], &["BOLOGNA 210", "ROMA 570"]];
            for k in 0..4 {
                add(800.0 + k as f64 * l / 4.0, 0.0, Kind::Gantry { txt: GT[k % 3], col: 0x1f7a45 });
            }
        }
        Env::Natura => {
            for k in 0..9u32 {
                add(
                    400.0 + k as f64 * l / 9.0,
                    hw + 60.0 + hash(k as f64) * 40.0,
                    solid("cascina", WALLS[k as usize % 3 + 1], k),
                );
            }
            const ST: [&[&str]; 4] = [&["BORGO  3", "LAGO  8"], &["MONTE  5"], &["FATTORIA"], &["PONTE  2"]];
            for k in 0..7 {
                add(900.0 + k as f64 * l / 7.0, hw + 16.0, Kind::Sign { txt: ST[k % 4], brown: false });
            }
        }
        Env::Mare => {
            let mut s = 0.0;
            while s < l {
                add(s, hw + 8.0, tree(Gen::Palm, 70.0 + hash(s) * 18.0));
                s += 85.0;
            }
            let mut s = 0.0;
            while s < l {
                add(s + 40.0, hw + 8.0, lamp(PI));
                s += 170.0;
            }
            const UC: [u32; 4] = [0xe53935, 0x2b8fd6, 0xffb13b, 0x1f9d55];
            for row in 0..3 {
                let rf = row as f64;
                let mut s = rf * 20.0;
                while s < l {
                    if hash(s * 3.0 + rf) > 0.25 {
                        add(
                            s,
                            hw + 52.0 + rf * 30.0,
                            Kind::Gen {
                                g: Gen::Umbrella,
                                hgt: 30.0,
                                u: Some(UC[(hash(s + rf) * 4.0).floor() as usize]),
                            },
                        );
                    }
                    s += 54.0;
                }
            }
            const SM: [&[&str]; 3] = [&["SPIAGGIA"], &["PORTO  2"], &["LIDO  1"]];
            for k in 0..6 {
                add(700.0 + k as f64 * l / 6.0, -hw - 16.0, Kind::Sign { txt: SM[k % 3], brown: true });
            }
        }
    }
    // alberi: dove non c'è altro
    if env == Env::Centro {
        for i in 0..160 {
            let i = i as f64;
            add(
                hash(i * 3.0 + 7.0) * l,
                -hw - 70.0 - hash(i * 5.0 + 1.0) * 260.0,
                tree(Gen::Tree, 50.0 + hash(i) * 16.0),
            );
        }
    } else {
        let n = match env {
            Env::Mare => 260,
            Env::Autostrada => 420,
            _ => 900,
        };
        for i in 0..n {
            let i = i as f64;
            let s = hash(i * 3.0 + 1.0) * l;
            let side = if hash(i * 5.0) > if env == Env::Natura { 0.35 } else { 0.5 } { 1.0 } else { -1.0 };
            let far = if env == Env::Autostrada && side > 0.0 { hw + 230.0 } else { hw + 40.0 };
            let d = side * (far + hash(i * 7.0 + 2.0) * 360.0);
            if env == Env::Mare && side > 0.0 {
                continue;
            }
            if env == Env::Natura && d.abs() < hw + 30.0 {
                continue;
            }
            add(s, d, tree(if hash(i * 11.0) > 0.45 { Gen::Tree } else { Gen::Pine }, 46.0 + hash(i * 13.0) * 30.0));
        }
    }
    // guardrail e barriere: segmenti lineari
    let rail = |z0, z1, col, dk, post| Kind::Rail { z0, z1, z2: None, col, dk, post };
    let mut s = 0.0;
    while s < l {
        match env {
            Env::Autostrada => {
                add(s, -hw - 8.0, rail(5.0, 10.0, 0xc8ccd2, 0x7d8590, true));
                add(s, hw + 9.0, rail(0.0, 13.0, 0xd8d4cc, 0x9a958a, false));
                add(s, hw + 200.0, rail(5.0, 10.0, 0xc8ccd2, 0x7d8590, true));
            }
            Env::Natura => {
                add(s, -hw - 9.0, rail(5.0, 10.0, 0xc8ccd2, 0x7d8590, true));
                if modp(s, 600.0) < 300.0 {
                    add(
                        s,
                        hw + 22.0,
                        Kind::Rail { z0: 6.0, z1: 9.0, z2: Some(13.0), col: 0xa07a4a, dk: 0x6a4a28, post: true },
                    );
                }
            }
            Env::Circuito => {
                add(
                    s,
                    -hw - 22.0,
                    rail(0.0, 9.0, if modp(s, 80.0) < 40.0 { 0xe53935 } else { 0xf4f6f8 }, 0x6a2020, false),
                );
            }
            Env::Mare => add(s, hw + 15.0, rail(7.0, 9.0, 0xf4f6f8, 0x9aa0aa, true)),
            Env::Centro => break,
        }
        s += 20.0;
    }
    p
}

/// Gli oggetti divisi in celle di 400 unità, per prendere subito quelli vicini alla cinepresa.
pub struct PropGrid {
    cells: std::collections::HashMap<i64, Vec<u32>>,
}

impl PropGrid {
    pub fn new(p: &[Prop]) -> PropGrid {
        let mut cells: std::collections::HashMap<i64, Vec<u32>> = Default::default();
        for (i, o) in p.iter().enumerate() {
            cells
                .entry(Self::key((o.x / 400.0).floor() as i64, (o.y / 400.0).floor() as i64))
                .or_default()
                .push(i as u32);
        }
        PropGrid { cells }
    }
    fn key(gx: i64, gy: i64) -> i64 {
        gx * 100003 + gy
    }
    pub fn get(&self, gx: i64, gy: i64) -> &[u32] {
        self.cells.get(&Self::key(gx, gy)).map(|v| v.as_slice()).unwrap_or(&[])
    }
}
