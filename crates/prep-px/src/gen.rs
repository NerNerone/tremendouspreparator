//! Oggetti dello scenario disegnati a pixel alla loro grandezza vera (`gen.js`): albero, pino,
//! palma, ombrellone. Mai ingranditi: stessa densità delle skin.

use crate::js::{hash, round};
use crate::track::Gen;

/// I colori (già con la luce del cielo, abgr): contorno, chiaro, medio, scuro, tronco, tronco
/// scuro, telo e bianco dell'ombrellone.
#[derive(Clone, Copy)]
pub struct GenPal {
    pub k: u32,
    pub l: u32,
    pub m: u32,
    pub d: u32,
    pub b: u32,
    pub bd: u32,
    pub u: u32,
    pub uw: u32,
}

/// Immagine: pixel abgr, 0 = vuoto.
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

const B2: [[f64; 2]; 2] = [[0.0, 2.0], [3.0, 1.0]];
fn dith(x: usize, y: usize, f: f64) -> bool {
    f > (B2[y & 1][x & 1] + 0.5) / 4.0
}

fn shade3(f: f64, x: usize, y: usize, p: &GenPal) -> u32 {
    if f > 0.62 {
        p.l
    } else if f > 0.5 {
        if dith(x, y, (f - 0.5) / 0.12) {
            p.l
        } else {
            p.m
        }
    } else if f > 0.18 {
        p.m
    } else if f > 0.08 {
        if dith(x, y, (f - 0.08) / 0.1) {
            p.m
        } else {
            p.d
        }
    } else {
        p.d
    }
}

/// Contorno: ogni pixel vuoto accanto a uno pieno (non già contorno) prende il colore `k`,
/// guardando sempre la griglia originale.
fn outline(g: &mut Img, k: u32) {
    let o = &g.px;
    let (w, h) = (g.w as i64, g.h as i64);
    let mut out = o.clone();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if o[i] != 0 {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (X, Y) = (x + dx, y + dy);
                if X >= 0 && Y >= 0 && X < w && Y < h {
                    let v = o[(Y * w + X) as usize];
                    if v != 0 && v != k {
                        out[i] = k;
                        break;
                    }
                }
            }
        }
    }
    g.px = out;
}

fn tree(h: usize, p: &GenPal, seed: f64) -> Img {
    let hf = h as f64;
    let w = 3f64.max(round(hf * 0.78));
    let (gw, gh) = (w as usize + 2, h + 1);
    let mut g = Img { w: gw, h: gh, px: vec![0; gw * gh] };
    let ch = round(hf * 0.74);
    let tw = 1f64.max(round(w * 0.14));
    let n = if h < 10 { 1 } else { 4 };
    let mut blobs = vec![];
    for i in 0..n {
        let i = i as f64;
        let multi = n > 1;
        blobs.push([
            w / 2.0 + 1.0 + if multi { (hash(seed + i) - 0.5) * w * 0.45 } else { 0.0 },
            ch * if multi { 0.38 + hash(seed * 3.0 + i) * 0.3 } else { 0.5 },
            (if multi { 0.3 + hash(seed * 7.0 + i) * 0.14 } else { 0.5 }) * w.min(ch),
        ]);
    }
    for y in 0..gh {
        for x in 0..gw {
            let mut best = -1e9f64;
            for &[bx, by, r] in &blobs {
                let dx = x as f64 + 0.5 - bx;
                let dy = y as f64 + 0.5 - by;
                let d = dx.hypot(dy);
                if d < r {
                    best = best.max(
                        (-(dx * 0.55 + dy * 0.85) / r + 1.0) / 2.0 - (d / r) * 0.25
                            + (hash(x as f64 * 31.0 + y as f64 * 17.0 + seed) - 0.5) * 0.12,
                    );
                }
            }
            if best > -1e9 {
                g.px[y * gw + x] = shade3(best, x, y, p);
            }
        }
    }
    let x0 = round(w / 2.0 + 1.0 - tw / 2.0) as usize;
    let x1 = round(w / 2.0 + 1.0 + tw / 2.0) as usize;
    for y in round(ch * 0.85) as usize..h {
        for x in x0..x1 {
            if g.px[y * gw + x] == 0 {
                g.px[y * gw + x] = if (x as f64) < w / 2.0 + 1.0 { p.b } else { p.bd };
            }
        }
    }
    outline(&mut g, p.k);
    g
}

fn pine(h: usize, p: &GenPal, seed: f64) -> Img {
    let hf = h as f64;
    let w = 3f64.max(round(hf * 0.55));
    let (gw, gh) = (w as usize + 2, h + 1);
    let mut g = Img { w: gw, h: gh, px: vec![0; gw * gh] };
    let layers = 1f64.max(5f64.min(round(hf / 9.0)));
    let (top, bot) = (0.0, round(hf * 0.86));
    for y in 0..bot as usize {
        let f = (y as f64 - top) / (bot - top);
        let li = (layers - 1.0).min((f * layers).floor());
        let lf = f * layers - li;
        let half = (w / 2.0) * (0.35 + 0.65 * ((li + lf) / layers)) * (0.55 + 0.45 * lf);
        for x in 0..gw {
            let dx = x as f64 + 0.5 - (w / 2.0 + 1.0);
            if dx.abs() < half {
                let s = 0.5 - dx / (half * 2.0) * 0.9 - lf * 0.15
                    + (hash(x as f64 * 13.0 + y as f64 * 7.0 + seed) - 0.5) * 0.12;
                g.px[y * gw + x] = shade3(s, x, y, p);
            }
        }
    }
    let tw = 1f64.max(round(w * 0.14));
    let x0 = round(w / 2.0 + 1.0 - tw / 2.0) as usize;
    let x1 = round(w / 2.0 + 1.0 + tw / 2.0) as usize;
    for y in bot as usize..h {
        for x in x0..x1 {
            g.px[y * gw + x] = p.b;
        }
    }
    outline(&mut g, p.k);
    g
}

fn palm(h: usize, p: &GenPal, seed: f64) -> Img {
    let hf = h as f64;
    let w = 5f64.max(round(hf * 0.8));
    let (gw, gh) = (w as usize + 2, h + 1);
    let mut g = Img { w: gw, h: gh, px: vec![0; gw * gh] };
    let cx = w / 2.0 + 1.0;
    let top = round(hf * 0.22);
    for y in top as usize..h {
        let f = (y as f64 - top) / (hf - top);
        let x0 = round(cx + (f * 2.2).sin() * w * 0.08 - 0.5) as i64;
        let tw = 1f64.max(round(hf * 0.045 * (1.2 - f * 0.4))) as i64;
        for x in x0..x0 + tw {
            if x >= 0 && (x as usize) < gw {
                g.px[y * gw + x as usize] = if (y >> 1) & 1 == 1 { p.b } else { p.bd };
            }
        }
    }
    let fr = 6;
    for i in 0..fr {
        let i_ = i as f64;
        let ang = -std::f64::consts::PI + (i_ + 0.5) / fr as f64 * std::f64::consts::PI + (hash(seed + i_) - 0.5) * 0.3;
        let len = w * (0.42 + hash(seed * 5.0 + i_) * 0.12);
        let mut s = 0.0;
        while s < len {
            let u = s / len;
            let x = round(cx + ang.cos() * s) as i64;
            let y = round(top + ang.sin() * s * 0.55 + u * u * len * 0.55) as i64;
            let thick = 1f64.max(round(hf / 22.0)) as i64;
            for tck in 0..thick {
                let yy = y + tck;
                if x >= 0 && yy >= 0 && (x as usize) < gw && (yy as usize) < gh {
                    g.px[yy as usize * gw + x as usize] = if u < 0.4 {
                        p.m
                    } else if tck > 0 {
                        p.d
                    } else {
                        p.l
                    };
                }
            }
            s += 1.0;
        }
    }
    outline(&mut g, p.k);
    g
}

fn umbrella(h: usize, p: &GenPal) -> Img {
    let hf = h as f64;
    let w = 5f64.max(round(hf * 1.1));
    let (gw, gh) = (w as usize + 2, h + 1);
    let mut g = Img { w: gw, h: gh, px: vec![0; gw * gh] };
    let cx = w / 2.0 + 1.0;
    let dh = round(hf * 0.34);
    for y in 0..dh as usize {
        for x in 0..gw {
            let dx = (x as f64 + 0.5 - cx) / (w / 2.0);
            let dy = 1.0 - (y as f64 + 0.5) / dh;
            if dx * dx + dy * dy < 1.0 {
                let sec = ((dy.atan2(dx) / std::f64::consts::PI) * 6.0).floor() as i64;
                g.px[y * gw + x] = if sec & 1 == 1 { p.u } else { p.uw };
            }
        }
    }
    let xc = round(cx - 0.5) as usize;
    for y in dh as usize..h {
        g.px[y * gw + xc] = p.b;
    }
    outline(&mut g, p.k);
    g
}

/// Il cipresso: una fiamma stretta, più chiara dalla parte della luce.
fn cipresso(h: usize, p: &GenPal, seed: f64) -> Img {
    let hf = h as f64;
    let w = 2f64.max(round(hf * (0.2 + hash(seed) * 0.05)));
    let (gw, gh) = (w as usize + 2, h + 1);
    let mut g = Img { w: gw, h: gh, px: vec![0; gw * gh] };
    let bot = hf * 0.95;
    for y in 0..bot as usize {
        let f = (y as f64 + 0.5) / bot;
        let half = w / 2.0 * (f * 2.6).min(1.0).sqrt() * (1.0 - (f - 0.7).max(0.0) * 0.9);
        for x in 0..gw {
            let dx = x as f64 + 0.5 - (w / 2.0 + 1.0);
            if dx.abs() <= half.max(0.5) {
                let s = 0.42 - dx / w * 0.8 + (hash(x as f64 * 13.0 + (y / 2) as f64 * 7.0 + seed) - 0.5) * 0.3;
                g.px[y * gw + x] = shade3(s, x, y, p);
            }
        }
    }
    let xc = (w / 2.0 + 0.5) as usize;
    for y in bot as usize..h {
        g.px[y * gw + xc] = p.bd;
    }
    outline(&mut g, p.k);
    g
}

/// L'olivo: chioma larga e bassa, tronco storto.
fn olivo(h: usize, p: &GenPal, seed: f64) -> Img {
    let mut g = tree(h, p, seed);
    // la chioma si allarga: righe raddoppiate di lato
    let w2 = g.w + g.w / 4;
    let mut px = vec![0; w2 * g.h];
    for y in 0..g.h {
        for x in 0..w2 {
            px[y * w2 + x] = g.px[y * g.w + (x * g.w / w2).min(g.w - 1)];
        }
    }
    g.w = w2;
    g.px = px;
    g
}

/// Quante forme diverse per tipo di oggetto.
pub const VARIANTS: u32 = 5;

/// L'immagine di un oggetto alto `hpx` pixel, nella forma `var` (0..[`VARIANTS`]). La forma non
/// dipende dall'altezza: avvicinandosi lo stesso albero cresce, non cambia (nei mockup il seme
/// era l'altezza, e in movimento le chiome si ridisegnavano a ogni pixel).
pub fn gen(kind: Gen, hpx: f64, p: &GenPal, var: u32) -> Img {
    let h = 3f64.max(round(hpx)) as usize;
    let name_len = match kind {
        Gen::Umbrella => 8.0,
        _ => 4.0,
    };
    let seed = (var % VARIANTS) as f64 * 131.0 + 17.0 + name_len;
    match kind {
        Gen::Tree => tree(h, p, seed),
        Gen::Pine => pine(h, p, seed),
        Gen::Palm => palm(h, p, seed),
        Gen::Umbrella => umbrella(h, p),
        Gen::Cipresso => cipresso(h, p, seed),
        Gen::Olivo => olivo(h, p, seed),
    }
}
