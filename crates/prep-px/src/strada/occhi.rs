//! I propri effetti visti dagli occhi: il mezzo non si vede, quindi si vedono ai bordi del quadro
//! (fiamme e scintille in basso, vento e archi di lato, scritte in alto). Il paracadute sta dietro
//! le spalle: dagli occhi non c'è niente da vedere.

use crate::canvas::{rgb, Frame};
use crate::fx::{DOWN, DRAFT, FOCUS, GOLD, PB, RITMO, SMOKE, TYRES, UP, YELLOW};
use crate::js::hash;

pub(super) fn disegna(fr: &mut Frame, fx: u32, zap: bool, level: f64, orizzonte: i64, t: f64) {
    let (w, h) = (fr.w as f64, fr.h as f64);
    let base = h * 0.90;
    let giu = |fr: &mut Frame, x: f64, y: f64, r: i64, c: u32, a: f64| {
        fr.rect_a(x.round() as i64 - r / 2, y.round() as i64 - r / 2, r, r, rgb(c), a);
    };
    if fx & DRAFT != 0 || fx & FOCUS != 0 {
        // il vento: tratti che dal fondo della strada corrono verso i bordi
        let c = if fx & FOCUS != 0 { 0x8fe4ff } else { 0xf2f8ff };
        for i in 0..14 {
            let i = i as f64;
            let giro = t * 1.5 + hash(i);
            let (u, q) = (giro.fract(), giro.floor() + i * 17.0);
            let a = hash(q) * std::f64::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin() * 0.7);
            for k in 0..9 {
                let r = (0.42 + 0.62 * u + k as f64 * 0.013 * (1.0 + u)) * w * 0.62;
                let (x, y) = (w / 2.0 + ca * r, orizzonte as f64 + sa * r);
                if y < base {
                    giu(fr, x, y, if u > 0.45 { 2 } else { 1 }, c, 0.85 * u);
                }
            }
        }
    }
    if fx & FOCUS != 0 {
        // lo scudo: un arco ai due lati che respira
        for y in 0..(h * 0.8) as i64 {
            let v = y as f64 / (h * 0.8) * 2.0 - 1.0;
            let b = 3.0 + 7.0 * v * v + 1.2 * (t * 5.0 + v * 6.0).sin();
            for (r, c, a) in [(b, 0x2aa8f0, 0.8), (b - 2.0, 0xc8f6ff, 0.9)] {
                if r > 0.0 {
                    giu(fr, r, y as f64, 2, c, a);
                    giu(fr, w - 1.0 - r, y as f64, 2, c, a);
                }
            }
        }
    }
    if fx & RITMO != 0 {
        // lingue di fuoco dai due angoli
        for i in 0..8 {
            let (lato, j) = (i % 2, (i / 2) as f64);
            let alto = (0.10 + 0.20 * level.clamp(0.2, 1.0))
                * h
                * (0.65 + 0.35 * (t * (9.0 + j) + j * 2.1 + lato as f64).sin())
                * (1.0 - j * 0.17);
            let x0 = 3.0 + j * w * 0.042;
            for k in 0..alto as i64 {
                let u = k as f64 / alto;
                let largo = (w * 0.032 * (1.0 - u)).max(1.0);
                let onda = (t * 13.0 + u * 5.0 + j).sin() * 3.0 * u;
                let x = if lato == 0 { x0 + onda } else { w - x0 + onda };
                for (g, c) in [(1.0, 0xe03a16), (0.66, 0xff8a1e), (0.3, 0xffe07a)] {
                    let l = (largo * g * 2.0).round() as i64;
                    if u < 0.4 + 0.6 * g && l > 0 {
                        fr.rect(x.round() as i64 - l / 2, (h - k as f64) as i64, l, 1, rgb(c));
                    }
                }
            }
        }
    }
    if fx & TYRES != 0 || zap {
        // scintille dalle ruote, ai lati del cofano
        let c = if zap { [0xf4f0ff, 0xa88aff] } else { [0xffe07a, 0xff7a1e] };
        for i in 0..14 {
            let i = i as f64;
            let giro = t * 2.4 + hash(i * 3.0);
            let (u, q) = (giro.fract(), giro.floor() + i * 13.0);
            let lato = if i as i64 & 1 == 0 { -1.0 } else { 1.0 };
            let x = w / 2.0 + lato * w * (0.40 + 0.12 * u * hash(q));
            let y = base - h * (0.20 * u * (0.5 + hash(q + 1.0)) - 0.22 * u * u);
            giu(fr, x, y, if u < 0.5 { 2 } else { 1 }, c[(hash(q + 2.0) > 0.5) as usize], 1.0);
        }
    }
    if zap {
        // la scossa corre sul bordo e il quadro sfarfalla
        let q = (t * 9.0).floor();
        for lato in [0.0, 1.0] {
            let mut x = 5.0 + 4.0 * hash(q + lato);
            for y in (0..(h * 0.82) as i64).step_by(2) {
                x = (x + (hash(q * 3.0 + y as f64 + lato * 99.0) - 0.5) * 7.0).clamp(1.0, w * 0.10);
                let px = if lato == 0.0 { x } else { w - 1.0 - x };
                giu(fr, px, y as f64, 3, 0x7a5af0, 0.55);
                giu(fr, px, y as f64, 1, 0xffffff, 1.0);
            }
        }
    }
    if fx & SMOKE != 0 {
        // fumo dal cofano, che sale e si allarga senza coprire la strada
        for i in 0..9 {
            let i = i as f64;
            let giro = t * 0.6 + i / 9.0;
            let (u, q) = (giro.fract(), giro.floor() + i * 7.0);
            let lato = if hash(q) > 0.5 { 1.0 } else { -1.0 };
            let x = w / 2.0 + lato * w * (0.18 + 0.30 * u + 0.06 * hash(q + 1.0));
            let (r, cy) = (2.5 + 7.0 * u, base - h * 0.36 * u);
            // nuvolette tonde, che si diradano a trama
            for (g, dy, c) in [(r + 1.4, 0.0, 0x4a4e58), (r, 0.0, 0x9ca2ac), (r * 0.62, -r * 0.3, 0xd8dce2)] {
                let n = g as i64;
                for j in -n..=n {
                    for k in -n..=n {
                        let (px, py) = ((x + k as f64) as i64, (cy + dy + j as f64) as i64);
                        if (k * k + j * j) as f64 <= g * g
                            && (u < 0.55 || (px + py) & 1 == 0)
                            && (u < 0.8 || px & 1 == 0)
                        {
                            fr.put(px, py, rgb(c));
                        }
                    }
                }
            }
        }
    }
    let brilla = |fr: &mut Frame, c: [u32; 2], seme: f64| {
        for i in 0..12 {
            let i = i as f64 + seme;
            let giro = t * 1.3 + hash(i * 5.0);
            let (u, q) = (giro.fract(), giro.floor() + i * 11.0);
            let lato = hash(q) > 0.5;
            let x = w * 0.15 * hash(q + 1.0);
            let x = if lato { x } else { w - 1.0 - x };
            let y = h * 0.8 * hash(q + 2.0);
            let r = ((1.0 - (2.0 * u - 1.0).abs()) * 3.4) as i64;
            for k in -r..=r {
                giu(fr, x + k as f64, y, 1, c[(k != 0) as usize], 1.0);
                giu(fr, x, y + k as f64, 1, c[(k != 0) as usize], 1.0);
            }
        }
    };
    if fx & GOLD != 0 {
        brilla(fr, [0xffffff, 0xffce3a], 0.0);
    }
    if fx & PB != 0 {
        brilla(fr, [0xffffff, 0xd05af0], 50.0);
    }
    let mut y = h * 0.10;
    let mut scritta = |fr: &mut Frame, s: &str, c: u32| {
        let x = (w as i64 - 2 * super::testo::largo(s)) / 2;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (2, 2), (-1, 2)] {
            super::testo::scrivi(fr, s, x + dx, y + dy as f64, rgb(0x14182a), 2, 0.0);
        }
        super::testo::scrivi(fr, s, x, y, rgb(c), 2, 0.0);
        y += 20.0;
    };
    if fx & PB != 0 {
        scritta(fr, "RECORD!", 0xe88aff);
    }
    if fx & UP != 0 {
        scritta(fr, "+1", 0x4fe07a);
    }
    if fx & DOWN != 0 {
        scritta(fr, "-1", 0xff6a5a);
    }
    if fx & YELLOW != 0 {
        // la bandiera gialla del commissario, dal bordo destro
        let (x0, y0) = (w - 5.0, h * 0.30);
        for y in 0..(h * 0.16) as i64 {
            giu(fr, x0, y0 + y as f64, 2, 0xdcdfe6, 1.0);
        }
        for x in 0..(w * 0.13) as i64 {
            let on = (t * 9.0 - x as f64 * 0.32).sin() * 2.0;
            fr.rect(
                x0 as i64 - 1 - x,
                (y0 + on) as i64,
                1,
                (h * 0.07) as i64,
                rgb(if on > 0.6 { 0xffe45a } else { 0xf2c21a }),
            );
        }
    }
}
