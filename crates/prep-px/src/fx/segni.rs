//! Gli effetti che dicono qualcosa a chi guarda: errore, bandiera gialla, obiettivi del giorno,
//! record, sorpassi, cortocircuito, paracadute.

use super::corsa::{cerchio, orme, scatti};
use super::tela::{caso, fra, Tela, P2};
use super::veste::{Posto, Veste};
use super::vista::{Famiglia, Vista};
use crate::canvas::{rgb, text_w, Frame};
use crate::draw::{skin_item, Item, SkinOpt};
use crate::sol::V3;
use std::f64::consts::{PI, TAU};

/// Gomma bruciata: scuro, ombra, medio, luce; poi il nero dei segni a terra.
const FUMO: [u32; 5] = [0x5a6072, 0x8f97a8, 0xc6ccd8, 0xf4f6fa, 0x14161c];
const FUMO_B: u32 = 0x262a36;
const TERRA: [u32; 5] = [0x6a3c1c, 0xb07c48, 0xe2b880, 0xfff0d0, 0x3c2412];
const TERRA_B: u32 = 0x2c180a;
const MELMA: [u32; 5] = [0x2c6a5c, 0x4c9c84, 0x8ed4b4, 0xe4fff0, 0x173c36];
const MELMA_B: u32 = 0x0c2622;
const PECE: [u32; 5] = [0x1e1a2a, 0x443c5a, 0x7c7298, 0xc4bcd8, 0xff8a1e];
const PECE_B: u32 = 0x100c1a;
const NASTRO: [u32; 5] = [0x17171c, 0xffcf1a, 0xfff08a, 0xff8a14, 0xffffff];
const NASTRO_B: u32 = 0x2a2000;
/// Festa: rosso, giallo, azzurro, verde, viola, rosa, bianco, verde foglia.
const FESTA: [u32; 8] = [0xf0383c, 0xffd23a, 0x35a7f5, 0x2fc26a, 0xa668ff, 0xff7ac0, 0xffffff, 0x1f8a4a];
const FESTA_B: u32 = 0x1c1c34;
const REC: [u32; 6] = [0x8a1fc4, 0xe03cc0, 0xff8ad8, 0xffffff, 0xffe04a, 0x6a4a38];
const REC_B: u32 = 0x2c0644;
const VOLT: [u32; 4] = [0x5a34e0, 0xa88aff, 0xf0e8ff, 0xffffff];
const VOLT_B: u32 = 0x150a40;

/// Un disegno a caratteri centrato in `p`: '1'..'9' toni, il resto vuoto; `n` ingrandimento.
pub(super) fn timbro(te: &mut Tela, p: P2, d: &[&str], n: f64) {
    let (w, h) = (d[0].len() as f64, d.len() as f64);
    let (kw, kh) = ((w * n).round() as i32, (h * n).round() as i32);
    for j in 0..kh {
        let r = d[((j as f64 + 0.5) / n) as usize % d.len()].as_bytes();
        for i in 0..kw {
            let c = r[(((i as f64 + 0.5) / n) as usize).min(r.len() - 1)];
            if c.is_ascii_digit() && c != b'0' {
                te.punto((p.0 - kw as f64 / 2.0 + i as f64, p.1 - kh as f64 / 2.0 + j as f64), c - b'0');
            }
        }
    }
}

/// Uno sbuffo a cavolfiore: cinque palle che girano, luce in alto a sinistra; `eta` 0..1, da metà
/// in poi si buca da dentro e si sfilaccia.
pub(super) fn sbuffo(te: &mut Tela, p: P2, r: f64, eta: f64, sd: i64) {
    let g = sd as f64 * 1.3 + eta * 1.6;
    let palle: Vec<(P2, f64)> = (0..5)
        .map(|i| {
            let an = g + i as f64 * TAU / 5.0;
            let q = r * (0.5 + 0.12 * caso(sd, i, 2));
            ((p.0 + an.cos() * q, p.1 + an.sin() * q * 0.75), r * (0.5 + 0.16 * caso(sd, i, 7)))
        })
        .collect();
    if eta > 0.72 {
        te.pieno = 1.0 - (eta - 0.72) * 2.6;
    }
    for (k, d, m) in [(1u8, 0.0, 1.0), (2, 0.08, 0.8), (3, 0.22, 0.56), (4, 0.38, 0.3)] {
        if k == 4 && eta > 0.6 {
            continue;
        }
        for (q, w) in &palle {
            te.disco((q.0 - d * w, q.1 - d * w * 1.1), w * m, k);
        }
        te.disco((p.0 - d * r * 0.8, p.1 - d * r), r * 0.6 * m, k);
    }
    te.pieno = 1.0;
    if eta > 0.5 {
        let u = (eta - 0.5) * 2.0;
        te.buca((p.0 + r * 0.3, p.1 + r * 0.15), r * 0.6 * u);
        te.buca((p.0 - r * 0.45, p.1 + r * 0.4), r * 0.42 * u);
    }
}

// —————————————————————————————— errore ——————————————————————————————

/// Bloccaggio. Ruote: sbandata nera e muraglia di fumo. Zampe: scivolata, polverone e zolle. Chi
/// striscia: ondata di melma. Chi vola: motore in avaria, fumo nero a tirabaci.
pub(super) fn fumo(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let sd = v.car.seed as i64;
    let pos = v.car.pos;
    let lungo = 34.0 + 16.0 * forza;
    let fine = a.retro - lungo;
    let l = a.largo + 10.0;
    let mut te = v.tela(&[[fine, -l, 0.0], [fine, l, 30.0], [6.0, -l, 0.0], [6.0, l, 30.0]], 8.0);
    te.fondi = false;
    let n = v.quanti(if v.fam == Famiglia::Vola { 11 } else { 7 });
    let ritmo = 0.95;
    // gli sbuffi, dai più vecchi (lontani) ai nuovi
    let mut pf: Vec<(f64, i64, usize)> = (0..n)
        .map(|i| {
            let q = t * ritmo + i as f64 / n as f64;
            (fra(q), q.floor() as i64, i)
        })
        .collect();
    pf.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (pal, bordo) = match v.fam {
        Famiglia::Ruote => (&FUMO, FUMO_B),
        Famiglia::Zampe => (&TERRA, TERRA_B),
        Famiglia::Striscia => (&MELMA, MELMA_B),
        Famiglia::Vola => (&PECE, PECE_B),
    };
    // i segni a terra: la frenata che scoda
    if v.fam != Famiglia::Vola {
        for f in &a.frena {
            let mut prima: Option<P2> = None;
            for i in 0..=14 {
                let d = i as f64 * 3.4;
                let x = f[0] - d;
                let y = f[1] + ((x + pos) * 0.17).sin() * 2.6 * (d / 14.0).min(1.0);
                let q = v.p(x, y, 0.0);
                if let Some(p) = prima {
                    te.pieno = if i > 11 { 0.5 } else { 1.0 };
                    let w = if v.fam == Famiglia::Ruote { 1.5 } else { 1.9 };
                    te.tratto(p, q, w * s, w * s, 5);
                }
                prima = Some(q);
            }
        }
        te.pieno = 1.0;
    }
    for (ph, c, i) in pf {
        let f = a.frena[i % a.frena.len()];
        let vola = v.fam == Famiglia::Vola;
        let r = 2.6
            + ph.sqrt()
                * (if vola { 4.5 } else { 6.8 } + if vola { 3.5 } else { 3.0 } * caso(sd, i as i64, c))
                * (0.7 + 0.3 * forza);
        let p = match v.fam {
            Famiglia::Vola => {
                // il fumo esce, fa un giro della morte e resta indietro
                let g = ph * 9.0;
                let q = v.q.getti[0].p;
                [q[0] - 4.0 - ph * lungo * 1.15 - g.sin() * 9.0 * ph, 0.0, q[2] + (1.0 - g.cos()) * 10.0 * ph]
            }
            _ => [f[0] - 3.0 - ph * lungo, f[1] * (1.0 + ph * 0.7), r * 0.7 + ph * 9.0],
        };
        if v.fam == Famiglia::Striscia {
            // bolle di schiuma: un bordo, il lucido, e scoppiano
            let q = v.v(p);
            let m = 3 + (i % 3) as i64;
            for j in 0..m {
                let an = j as f64 * 2.3 + i as f64;
                let rr = r * s * (0.34 + 0.3 * caso(j, i as i64, c)) * (1.0 - ph * 0.3);
                let o = (q.0 + an.cos() * r * 0.6 * s, q.1 + an.sin() * r * 0.45 * s);
                if ph < 0.8 {
                    te.disco(o, rr, 2);
                    te.disco((o.0 - rr * 0.15, o.1 - rr * 0.15), rr * 0.75, 3);
                    te.disco((o.0 - rr * 0.35, o.1 - rr * 0.4), rr * 0.3, 4);
                } else {
                    te.stella(o, rr * 1.1, 4, 3);
                }
            }
        } else {
            sbuffo(&mut te, v.v(p), r * s, ph, sd * 13 + i as i64 + c * 5);
        }
    }
    te.fondi = true;
    let vola = v.fam == Famiglia::Vola;
    // quello che schizza: scintille sbagliate, zolle, gocce, braci
    for i in 0..v.quanti(9) {
        let q = t * 1.35 + i as f64 / 9.0;
        let (ph, c) = (fra(q), q.floor() as i64);
        let f = if v.fam == Famiglia::Vola { v.q.getti[0].p } else { a.frena[i % a.frena.len()] };
        let (u, w) = (caso(sd, i as i64, c), caso(sd, i as i64, c + 50));
        let z = f[2] + ph * (16.0 + 26.0 * u) - ph * ph * (26.0 + 16.0 * u);
        let p = v.p(f[0] - 2.0 - ph * (14.0 + 26.0 * w), f[1] + (w - 0.5) * 18.0 * ph, z.max(0.0));
        let d = if v.s > 0.7 && !(vola && w > 0.4) { 2 + (u > 0.6 && !vola) as i32 } else { 1 };
        te.dado(
            p,
            d,
            if v.fam == Famiglia::Ruote {
                4
            } else if v.fam == Famiglia::Striscia {
                3
            } else {
                5
            },
        );
    }
    te.chiudi(v.dietro(fine), pal, Some(bordo), if v.fam == Famiglia::Vola { 1 << 5 } else { 0 }, out);
}

// —————————————————————————————— bandiera gialla ——————————————————————————————

const CONO: [&str; 9] =
    ["...4...", "...4...", "..444..", "..555..", "..444..", ".44444.", ".55555.", ".44444.", "4444444"];
const TRIANGOLO: [&str; 11] = [
    ".....2.....",
    "....222....",
    "....212....",
    "...22122...",
    "...22122...",
    "..2221222..",
    "..2221222..",
    ".222222222.",
    ".222212222.",
    "22222222222",
    "22222222222",
];

/// Uscito dalla concentrazione: il nastro di pericolo a strisce gli gira attorno. Ruote: coi coni.
/// Zampe: nastro strappato con le code al vento. Chi striscia: salvagente. Chi vola: fascia in
/// quota coi lampeggianti (lenti).
pub(super) fn gialla(v: &Vista, t: f64, _forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let (rx, ry) = ((a.muso - a.retro) / 2.0 + 8.0, a.largo + 9.0);
    let mx = (a.muso + a.retro) / 2.0;
    let (z0, alto) = match v.fam {
        Famiglia::Vola => (a.quota - 6.0, 4.6),
        Famiglia::Striscia => (0.6, 5.0),
        _ => (2.6, 5.4),
    };
    // da lontano una fascia sottile e bassa: spessa coprirebbe mezzo mezzo
    let (z0, alto) = if v.lontano() { ((z0 - 2.0).max(0.0), alto * 0.5) } else { (z0, alto) };
    let e = 5.0;
    let pt = [
        [mx - rx - e, -ry - e, 0.0],
        [mx - rx - e, ry + e, 14.0],
        [mx + rx + e, -ry - e, 0.0],
        [mx + rx + e, ry + e, 14.0],
    ];
    let mut pt = pt.to_vec();
    if v.fam == Famiglia::Vola {
        pt.iter_mut().for_each(|p| p[2] += a.quota - 6.0);
    }
    let (mut dietro, mut sopra) = (v.tela(&pt, 4.0), v.tela(&pt, 4.0));
    dietro.fondi = false;
    sopra.fondi = false;
    let giro = t * 0.55;
    let n = if v.fine() { 48 } else { 24 };
    let onda = |an: f64| match v.fam {
        Famiglia::Zampe => (an * 2.0 - t * 3.0).sin() * 1.3 + 4.0,
        Famiglia::Vola => an.cos() * 3.5,
        Famiglia::Striscia => (an * 2.0 + t * 2.4).sin() * 0.7,
        _ => 0.0,
    };
    let bordo = |an: f64, su: f64| {
        let (sn, cs) = an.sin_cos();
        let gon = if v.fam == Famiglia::Striscia { 1.0 + 0.1 * (su * PI).sin() } else { 1.0 };
        v.p(mx + cs * rx * gon, sn * ry * gon, (z0 + onda(an) + su * alto).max(0.0))
    };
    for i in 0..n {
        let an = i as f64 / n as f64 * TAU;
        let bn = (i + 1) as f64 / n as f64 * TAU;
        let d = v.davanti(an.cos() * ry, an.sin() * rx);
        // il nastro strappato delle zampe è aperto dietro
        if v.fam == Famiglia::Zampe && (an - PI).abs() < 0.5 {
            continue;
        }
        let te = if d { &mut sopra } else { &mut dietro };
        // strisce oblique che scorrono: dieci coppie a giro
        let passi = if s * alto > 3.0 { 3 } else { 1 };
        for j in 0..passi {
            let (u, w) = (j as f64 / passi as f64, (j + 1) as f64 / passi as f64);
            let k = if fra((an + giro) * 9.0 / TAU + u * 0.42) < 0.5 {
                1
            } else if j == passi - 1 && passi > 1 {
                3
            } else {
                2
            };
            te.poli(&[bordo(an, u), bordo(bn, u), bordo(bn, w), bordo(an, w)], k);
        }
    }
    match v.fam {
        Famiglia::Ruote => {
            for i in 0..v.quanti(4) {
                let an = i as f64 * TAU / 4.0 - giro + 0.6;
                let d = v.davanti(an.cos() * ry, an.sin() * rx);
                let hop = (t * 5.0 + i as f64 * 1.6).sin().max(0.0) * 3.0;
                let q = v.p(mx + an.cos() * (rx + 2.0), an.sin() * (ry + 2.0), 0.0);
                let m = (s * 1.15).max(0.45);
                timbro(if d { &mut sopra } else { &mut dietro }, (q.0, q.1 - (4.0 + hop) * m), &CONO, m);
            }
        }
        Famiglia::Zampe => {
            // le due code che sventolano dietro
            for sg in [1.0, -1.0] {
                let an = PI + 0.5 * sg;
                let (x, y) = (mx + an.cos() * rx, an.sin() * ry);
                let p = |u: f64, z: f64| {
                    let w = (u * 7.0 - t * 9.0 + sg).sin() * 3.0 * u;
                    v.p(x - u * 17.0, y + w * 0.6, (z0 + 2.0 + z + w + u * 4.0).max(0.0))
                };
                for i in 0..12 {
                    let (u, w) = (i as f64 / 12.0, (i + 1) as f64 / 12.0);
                    let k = if fra(u * 2.6 - giro * 1.4) < 0.5 { 1 } else { 2 };
                    let h = alto * (1.0 - u * 0.3);
                    dietro.poli(&[p(u, 0.0), p(w, 0.0), p(w, h), p(u, h)], k);
                }
            }
        }
        Famiglia::Striscia => {
            // cerchi sull'acqua
            for i in 0..2 {
                let ph = fra(t * 0.5 + i as f64 * 0.5);
                let (px, py) = (rx + ph * 9.0, ry + ph * 9.0);
                cerchio(
                    &mut dietro,
                    v,
                    [mx, 0.0, 0.0],
                    [px, 0.0, 0.0],
                    [0.0, py, 0.0],
                    0.5,
                    0.0,
                    TAU,
                    if ph < 0.5 { 5 } else { 3 },
                );
            }
        }
        Famiglia::Vola => {
            for i in 0..4 {
                let an = i as f64 * TAU / 4.0 - giro;
                let d = v.davanti(an.cos() * ry, an.sin() * rx);
                let q = v.p(mx + an.cos() * (rx + 1.0), an.sin() * (ry + 1.0), z0 + onda(an) + alto + 1.5);
                let acceso = fra(t * 0.8 + i as f64 * 0.25) < 0.5;
                let te = if d { &mut sopra } else { &mut dietro };
                te.disco(q, if acceso { 2.6 } else { 1.8 } * s, 4);
                if acceso {
                    te.disco(q, 1.5 * s, 3);
                    te.stella(q, 3.6 * s, 5, 3);
                }
            }
        }
    }
    dietro.chiudi(v.sotto() + 0.1, &NASTRO, Some(NASTRO_B), 0, out);
    sopra.chiudi(v.sopra() - 0.1, &NASTRO, Some(NASTRO_B), 0, out);
    // il triangolo, appoggiato alla spalla davanti: la zona del nome resta libera
    if !v.lontano() {
        let n = if s > 0.85 { 1.0 } else { 0.7 };
        let su = (t * 3.0).sin() * 1.0;
        let x = Veste::Timbro { d: &TRIANGOLO, n, posto: Posto::Spalla, su, pal: NASTRO, bordo: NASTRO_B };
        v.addosso(x, t, v.sopra() - 0.2, out);
    }
}

// —————————————————————————————— obiettivi ——————————————————————————————

/// Obiettivi di oggi, tanti quanti ne sono fatti. Ruote: cannoni di stelle filanti. Zampe: fiori
/// che sbocciano nelle orme. Chi striscia: bolle di sapone. Chi vola: fumate da pattuglia
/// acrobatica, una per colore. Tutti fatti: fuochi d'artificio.
pub(super) fn piano(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let sd = v.car.seed as i64;
    let q = v.car.plan.clamp(0.0, 1.0);
    let fine = a.retro - 58.0;
    let l = a.largo + 16.0;
    let mut te = v.tela(&[[fine, -l, 0.0], [fine, l, 58.0], [a.muso, -l, 0.0], [a.muso, l, a.cima + 24.0]], 6.0);
    te.fondi = false;
    match v.fam {
        Famiglia::Ruote => {
            let n = v.quanti((6.0 + 20.0 * q * forza) as usize);
            for i in 0..n {
                let u = t * 0.62 + i as f64 / n as f64;
                let (ph, c) = (fra(u), u.floor() as i64);
                let sg = if i % 2 == 0 { 1.0 } else { -1.0 };
                let (r1, r2) = (caso(sd, i as i64, c), caso(sd, i as i64, c + 31));
                // colpo di cannone: su in fretta, poi la carta scende dondolando
                let at = |h: f64| {
                    let su = 1.0 - (1.0 - (h * 3.0).min(1.0)).powi(2);
                    let z = 6.0 + su * (26.0 + 20.0 * r1) - (h - 0.25).max(0.0) * 52.0 * (0.7 + 0.5 * r2);
                    let x = a.retro - su * (8.0 + 10.0 * r2) - h * 40.0;
                    let y = sg * (a.fianco * 0.6 + su * 14.0 * r2) + (h * 14.0 + i as f64).sin() * 2.5;
                    v.p(x, y, z.max(0.0))
                };
                let k = 1 + (i % 6) as u8;
                if i % 3 == 0 {
                    // stella filante arricciata
                    let via: Vec<(P2, f64)> = (0..7)
                        .map(|j| {
                            let h = (ph - j as f64 * 0.022).max(0.0);
                            let p = at(h);
                            let w = ((h * 60.0 + j as f64 * 1.6).sin() * 2.0) * s;
                            ((p.0 + w * 0.4, p.1 + w), 0.85 * s)
                        })
                        .collect();
                    te.nastro(&via, k);
                } else {
                    // coriandolo che si gira: largo, stretto, largo
                    let p = at(ph);
                    let g = fra(ph * 5.0 + r1);
                    let (w, h) = if g < 0.5 { (1.5, 0.8) } else { (0.7, 1.5) };
                    te.ovale(p, w * s, h * s, if g < 0.25 { 7 } else { k });
                }
            }
        }
        Famiglia::Zampe => {
            let max = 26.0 + 34.0 * q;
            for (x, y, d) in orme(v, 19.0, max) {
                let k = ((v.car.pos + x) / 19.0).round() as i64;
                let u = ((d + 1.0) / 9.0).min(1.0);
                // sboccia con un rimbalzo
                let r = (u * PI * 0.62).sin() / (PI * 0.62).sin() * (1.2 + 0.5 * caso(k, 2, sd));
                let z = (7.0 + 7.0 * caso(k, 3, sd)) * u.min(1.0);
                let y = y + (caso(k, 4, sd) - 0.5) * 9.0;
                let c = v.p(x, y, z);
                te.tratto(v.p(x, y, 0.0), c, 0.7 * s, 0.6 * s, 8);
                te.ovale(v.p(x + 1.8, y, z * 0.35), 1.7 * s, 0.9 * s, 4);
                let g = 1 + (caso(k, 5, sd) * 6.0) as u8 % 6;
                let g = if g == 4 { 6 } else { g };
                for j in 0..5 {
                    let an = j as f64 * TAU / 5.0 - PI / 2.0;
                    te.disco((c.0 + an.cos() * 2.0 * r * s, c.1 + an.sin() * 1.8 * r * s), 1.45 * r * s, g);
                }
                te.disco(c, 1.1 * r * s, if g == 2 { 7 } else { 2 });
            }
            // petali al vento
            for i in 0..v.quanti((4.0 + 8.0 * q * forza) as usize) {
                let u = t * 0.55 + i as f64 * 0.13;
                let (ph, c) = (fra(u), u.floor() as i64);
                let y = (caso(i as i64, c, sd) - 0.5) * 26.0;
                let p = v.p(
                    a.retro + 4.0 - ph * 50.0,
                    y,
                    8.0 + 16.0 * caso(i as i64, c, 5) + (ph * 10.0 + i as f64).sin() * 4.0,
                );
                te.ovale(p, 1.5 * s, 0.8 * s, if i % 2 == 0 { 6 } else { 7 });
            }
        }
        Famiglia::Striscia => {
            let n = v.quanti((3.0 + 8.0 * q * forza) as usize);
            for i in 0..n {
                let u = t * 0.42 + i as f64 / n as f64;
                let (ph, c) = (fra(u), u.floor() as i64);
                let (r1, r2) = (caso(sd, i as i64, c), caso(sd, i as i64, c + 13));
                let x = 24.0 - caso(sd, i as i64, c + 5) * 56.0 - ph * 14.0;
                let p = v.p(
                    x,
                    -v.vicino * (4.0 + r2 * (a.largo + 4.0)) + (ph * 8.0).sin() * 3.0,
                    2.0 + ph.sqrt() * (16.0 + 36.0 * r1),
                );
                let r = (2.2 + 3.8 * r2) * (0.4 + 0.6 * (ph * 4.0).min(1.0)) * s;
                let k = 1 + (i % 6) as u8;
                if ph > 0.93 {
                    te.stella(p, r * 1.2, 7, k);
                    continue;
                }
                // solo il bordo iridato e i riflessi: dentro si vede attraverso
                for j in 0..12 {
                    let (da, db) = (j as f64 / 12.0 * TAU, (j + 1) as f64 / 12.0 * TAU);
                    let kk = if j < 4 {
                        k
                    } else if j < 8 {
                        1 + k % 6
                    } else {
                        7
                    };
                    te.tratto(
                        (p.0 + da.cos() * r, p.1 + da.sin() * r),
                        (p.0 + db.cos() * r, p.1 + db.sin() * r),
                        0.5,
                        0.5,
                        kk,
                    );
                }
                te.dado((p.0 - r * 0.4, p.1 - r * 0.45), if s > 0.7 { 2 } else { 1 }, 7);
            }
        }
        Famiglia::Vola => {
            // ognuno la sua fumata: partono unite e si aprono a ventaglio, una curva a testa
            let n = 2 + (q * 4.0).round() as usize;
            let z = a.quota;
            let lungo = if v.lontano() { 34.0 } else { 46.0 };
            for i in 0..n {
                let o = i as f64 - (n - 1) as f64 / 2.0;
                let m = 26;
                for j in (0..m).rev() {
                    let u = j as f64 / m as f64;
                    let x = a.retro - 1.0 - u * lungo;
                    let on = (u * 4.0 - t * 2.4 + i as f64 * 0.5).sin() * 2.2 * u;
                    let r = (1.1 + 1.0 * u + 0.5 * (u * 34.0 + v.car.pos * 0.3 + i as f64 * 2.0).sin() * u) * s;
                    te.pieno = if u > 0.86 { 0.5 } else { 1.0 };
                    let q = v.p(x, o * 1.5 * u, z + o * (1.2 + u * 5.6) + on);
                    te.disco(q, r, [1, 2, 4, 3, 5, 6][i % 6]);
                    if u < 0.5 && s > 0.6 {
                        te.punto((q.0, q.1 - r * 0.5), 7);
                    }
                }
            }
            te.pieno = 1.0;
        }
    }
    // tutti fatti: fuochi d'artificio in alto, dietro, uno per volta
    if q >= 0.999 {
        let u = t * 0.62;
        let (ph, c) = (fra(u), u.floor() as i64);
        let (x, y) = (a.retro - 4.0 - 30.0 * caso(c, 0, sd), 10.0 * -v.vicino);
        let z = a.cima + 8.0 + 12.0 * caso(c, 0, 9);
        let k = 1 + (c.rem_euclid(6)) as u8;
        if ph < 0.28 {
            // il razzo sale
            let h = ph / 0.28;
            te.tratto(v.p(x, y, z * (h - 0.25).max(0.0)), v.p(x, y, z * h), 0.4, 1.1 * s, 2);
        } else {
            let h = (ph - 0.28) / 0.72;
            let r = (1.0 - (1.0 - h).powi(3)) * 17.0 * s;
            let o = v.p(x, y, z);
            for j in 0..12 {
                let an = j as f64 * TAU / 12.0 + c as f64;
                let p = |r: f64| (o.0 + an.cos() * r, o.1 + an.sin() * r + h * h * 7.0 * s);
                te.pieno = if h > 0.75 { 0.5 } else { 1.0 };
                te.tratto(
                    p(r * (0.35 + 0.55 * h)),
                    p(r),
                    0.4,
                    1.2 * (1.0 - h * 0.5) * s,
                    if j % 2 == 0 { k } else { 7 },
                );
            }
            if h < 0.2 {
                te.disco(o, 3.5 * s, 7);
            }
        }
    }
    te.pieno = 1.0;
    te.chiudi(v.dietro(fine), &FESTA, Some(FESTA_B), 0, out);
}

// —————————————————————————————— record ——————————————————————————————

/// Record personale: raggiera da vittoria che gira piano dietro al mezzo e un colpo ogni secondo
/// e mezzo. Ruote: quattro schiacciate di gomma. Zampe: il terreno si spacca. Chi striscia:
/// geyser. Chi vola: muro del suono.
pub(super) fn record(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let (x0, y0, x1, y1) = v.riquadro();
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let raggio = (((x1 - x0) / 2.0).max((y1 - y0) / 2.0) + 15.0 * s * forza) * 0.84 + 2.0;
    let ph = fra(t / 1.5 + v.car.seed as f64 * 0.21);
    // anticipo (si stringe), impatto, poi respira
    let botto = if ph < 0.12 { 0.86 - ph } else { 1.0 + 0.2 * (-(ph - 0.12) * 7.0).exp() };
    let mut te =
        Tela::attorno(v.c, &[(cx - raggio * 1.3, cy - raggio * 1.1), (cx + raggio * 1.3, cy + raggio * 1.1)], 4.0);
    let n = 9;
    for (k, f, w) in [(1u8, 1.0, 0.62), (2, 0.9, 0.44), (3, 0.72, 0.24)] {
        for i in 0..n {
            let an = i as f64 / n as f64 * TAU + t * 0.45;
            let l = raggio * botto * f * if i % 2 == 0 { 1.0 } else { 0.84 };
            let m = w * TAU / n as f64 / 2.0;
            let p = |an: f64, r: f64| (cx + an.cos() * r * 1.12, cy + an.sin() * r * 0.9);
            // raggi che si allargano verso la punta, tagliati a freccia
            te.poli(&[(cx, cy), p(an - m, l * 0.9), p(an, l), p(an + m, l * 0.9)], k);
        }
    }
    te.chiudi(v.sotto() + 0.3, &REC, Some(REC_B), 0, out);
    if v.lontano() {
        return;
    }
    let l = a.largo + 24.0;
    let g = a.muso + 14.0;
    let mut dietro = v.tela(&[[-g, -l, 0.0], [-g, l, 44.0], [g, -l, 0.0], [g, l, 44.0]], 4.0);
    let mut sopra = v.tela(&[[-g, -l, 0.0], [-g, l, 26.0], [g, -l, 0.0], [g, l, 26.0]], 4.0);
    let b = ((ph - 0.12) / 0.88).max(0.0);
    let vivo = ph > 0.12 && b < 0.72;
    let k = if b < 0.15 {
        4
    } else if b < 0.4 {
        3
    } else {
        2
    };
    match v.fam {
        Famiglia::Ruote if vivo => {
            // solo le ruote dalla parte di chi guarda: le altre rifarebbero lo stesso cerchio
            for g in v.q.terra.iter().filter(|g| g.p[1] * v.vicino > -0.5) {
                let r = 2.0 + b.sqrt() * 13.0;
                let d = g.p[1] * v.vicino > 0.0;
                let te = if d { &mut sopra } else { &mut dietro };
                let th = ((1.0 - b) * 2.0 * s).max(0.5);
                cerchio(te, v, [g.p[0], g.p[1], 0.0], [r, 0.0, 0.0], [0.0, r, 0.0], th, 0.0, TAU, k);
                for j in 0..5 {
                    let an = j as f64 * TAU / 5.0 + 0.3;
                    let q = v.p(g.p[0] + an.cos() * r, g.p[1] + an.sin() * r, b * (1.0 - b) * 26.0);
                    te.stella(q, (1.0 - b) * 3.4 * s, 4, 5);
                }
            }
        }
        Famiglia::Zampe if ph > 0.12 => {
            // crepe e lastroni che saltano in cerchio
            for j in 0..10 {
                let an = j as f64 * TAU / 10.0 + 0.2;
                let d = v.davanti(an.cos(), an.sin());
                let te = if d { &mut sopra } else { &mut dietro };
                let r = 13.0 + 5.0 * caso(j, 1, 1);
                let z = (b * PI * 1.25).sin().max(0.0) * (if d { 8.0 } else { 20.0 } + 8.0 * caso(j, 2, 2));
                let p = v.p(an.cos() * r * 1.5, an.sin() * r, z);
                if b < 0.8 {
                    let h = (3.0 + 2.4 * caso(j, 3, 3)) * s;
                    te.poli(
                        &[
                            (p.0 - h * 0.6, p.1 + h * 0.5),
                            (p.0 - h * 0.3, p.1 - h),
                            (p.0 + h * 0.5, p.1 - h * 0.7),
                            (p.0 + h * 0.7, p.1 + h * 0.4),
                        ],
                        6,
                    );
                    te.poli(
                        &[(p.0 - h * 0.3, p.1 - h), (p.0 + h * 0.5, p.1 - h * 0.7), (p.0 + h * 0.1, p.1 - h * 0.2)],
                        3,
                    );
                }
                let r1 = 6.0 + (b * 5.0).min(1.0) * 16.0;
                te.tratto(
                    v.p(an.cos() * 6.0, an.sin() * 5.0, 0.0),
                    v.p(an.cos() * r1 * 1.4, an.sin() * r1, 0.0),
                    1.2 * s,
                    0.4,
                    k,
                );
            }
        }
        Famiglia::Striscia if ph > 0.12 => {
            // colonne d'acqua (viola) che salgono a scalare e ricadono a gocce
            for j in 0..8 {
                let an = j as f64 * TAU / 8.0 + 0.3;
                let d = v.davanti(an.cos(), an.sin());
                let te = if d { &mut sopra } else { &mut dietro };
                let h = (b * 1.35 - (j % 4) as f64 * 0.06).clamp(0.0, 1.0);
                let z = (h * PI).sin() * if d { 9.0 } else { 34.0 };
                let (x, y) = (an.cos() * (a.muso + 5.0), an.sin() * (a.largo + 8.0));
                let (p, q) = (v.p(x, y, 0.0), v.p(x, y, z));
                te.tratto(p, q, 2.4 * s, 1.3 * s, 2);
                te.tratto(p, q, 1.3 * s, 0.7 * s, 3);
                te.disco(q, 2.6 * s * (1.0 - h * 0.5), 3);
                te.disco(q, 1.3 * s, 4);
                for e in 0..3 {
                    let r = h * 9.0;
                    let w = v.p(x + (e as f64 - 1.0) * r, y, (z - h * h * 12.0).max(0.0) + 4.0 * (1.0 - h));
                    te.disco(w, 1.0 * s, 3);
                }
            }
        }
        Famiglia::Vola if vivo => {
            // il cono di vapore: dischi che si aprono dietro il muso
            for j in 0..3 {
                let r = (6.0 + j as f64 * 7.0) * (0.5 + b.sqrt());
                let x = a.muso * 0.5 - j as f64 * 7.0 - b * 22.0;
                let th = ((2.4 - j as f64 * 0.4) * (1.0 - b) * s).max(0.5);
                let z = a.quota;
                cerchio(&mut dietro, v, [x, 0.0, z], [0.0, r, 0.0], [0.0, 0.0, r], th + 0.8, 0.0, TAU, 2);
                cerchio(&mut dietro, v, [x, 0.0, z], [0.0, r, 0.0], [0.0, 0.0, r], th * 0.6, 0.0, TAU, 4);
            }
        }
        _ => {}
    }
    dietro.chiudi(v.sotto(), &REC, Some(REC_B), 0, out);
    sopra.chiudi(v.sopra(), &REC, Some(REC_B), 0, out);
}

/// La scritta del record: sotto il mezzo (sopra c'è il nome), le lettere fanno l'onda e il colore
/// scorre da una all'altra.
pub(super) fn scritta(v: &Vista, fr: &mut Frame, t: f64) {
    const COL: [u32; 6] = [0xffe04a, 0xffffff, 0xff8ad8, 0xff8ad8, 0xe03cc0, 0xffe04a];
    let (x0, _, x1, y1) = v.riquadro();
    let sc = if v.s > 0.85 { 2 } else { 1 };
    let w = text_w("RECORD!", sc);
    let x = (((x0 + x1) / 2.0) as i64 - w / 2).clamp(3, (fr.w as i64 - w - 3).max(3));
    let y = (y1 as i64 + 4 * sc).min(fr.h as i64 - 7 * sc - 2);
    let buio = rgb(REC_B);
    let lettere: Vec<(String, i64, i64)> = "RECORD!"
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let su = ((t * 5.0 - i as f64 * 0.7).sin().max(0.0) * 2.0 * sc as f64) as i64;
            (c.to_string(), x + i as i64 * 4 * sc, y - su)
        })
        .collect();
    for (c, x, y) in &lettere {
        for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1), (-1, -1), (1, -1), (-1, 1), (0, 2), (1, 2)] {
            fr.text(c, x + a, y + b, buio, sc);
        }
    }
    for (i, (c, x, y)) in lettere.iter().enumerate() {
        let k = (scatti(t) * 3.0 - i as f64 * 0.8).rem_euclid(6.0) as usize;
        fr.text(c, *x, *y, rgb(COL[k % 6]), sc);
    }
}

// —————————————————————————————— sorpassi ——————————————————————————————

/// Sorpasso fatto (+1) o subito (-1): frecce che scorrono nel verso giusto e il numero. Ruote:
/// frecce sull'asfalto. Zampe: archi di balzo. Chi striscia: onde a punta. Chi vola: correnti.
pub(super) fn sorpasso(v: &Vista, t: f64, su: bool, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let pal: [u32; 3] = if su { [0x12823c, 0x35d46a, 0xd8ffe2] } else { [0x9a1420, 0xff4a4a, 0xffe0dc] };
    let bordo = if su { 0x05301a } else { 0x3a0410 };
    let verso = if su { 1.0 } else { -1.0 };
    let l = a.largo + 12.0;
    let (g0, g1) = (a.retro - 18.0, a.muso + 26.0);
    let mut te = v.tela(&[[g0, -l, 0.0], [g0, l, a.cima], [g1, -l, 0.0], [g1, l, a.cima]], 4.0);
    te.fondi = false;
    let n = v.quanti(5).max(2);
    for i in 0..n {
        let ph = fra(t * 1.1 * verso + i as f64 / n as f64);
        let k = if ph < 0.2 || ph > 0.85 {
            1
        } else if ph > 0.45 && ph < 0.65 {
            3
        } else {
            2
        };
        match v.fam {
            Famiglia::Ruote | Famiglia::Striscia => {
                // punte di freccia in piedi, alte quanto il mezzo, che gli corrono attraverso
                let x = g0 + ph * (g1 - g0);
                let h = (a.cima * 0.4).clamp(7.0, 12.0) * s;
                let onda = if v.fam == Famiglia::Striscia { ((x + t * 30.0) * 0.12).sin() * 2.0 } else { 0.0 };
                let z = a.cima * 0.36 + onda;
                let (c, d) = (v.p(x, 0.0, z), v.p(x + 10.0 * verso, 0.0, z));
                let l = (d.0 - c.0).hypot(d.1 - c.1).max(0.1);
                let (dx, dy) = ((d.0 - c.0) / l, (d.1 - c.1) / l);
                let p = |a: f64, b: f64| (c.0 + dx * a - dy * b, c.1 + dy * a + dx * b);
                for sg in [1.0, -1.0] {
                    te.poli(&[p(h * 0.75, 0.0), p(-h * 0.25, h * sg), p(-h * 0.85, h * sg), p(h * 0.1, 0.0)], k);
                }
            }
            Famiglia::Zampe | Famiglia::Vola => {
                // una colonna di frecce, dal basso in alto (o al contrario), dalla parte opposta al numero
                let z = ph * (a.cima + 4.0);
                let c = v.p(0.0, 0.0, z);
                let x = v.riquadro().0 - 5.0 * s;
                let w = 5.5 * s;
                let h = 4.5 * s * verso;
                for e in [1.0, -1.0] {
                    te.poli(&[(x, c.1 - h), (x + e * w, c.1), (x + e * w, c.1 + h * 0.8), (x, c.1 - h * 0.2)], k);
                }
            }
        }
    }
    te.chiudi(v.sotto() + 0.2, &pal, Some(bordo), 0, out);
}

/// Il numero del sorpasso, di fianco al muso: entra con un rimbalzo e sale.
pub(super) fn numero(v: &Vista, fr: &mut Frame, t: f64, su: bool) {
    let (_, y0, x1, y1) = v.riquadro();
    let sc = if v.s > 0.85 {
        3
    } else if v.s > 0.5 {
        2
    } else {
        1
    };
    let ph = fra(t * 0.7);
    let txt = if su { "+1" } else { "-1" };
    let w = text_w(txt, sc);
    let x = (x1 as i64 + 3).min(fr.w as i64 - w - 3).max(2);
    let balzo = (ph * 9.0).min(PI).sin() * 4.0;
    let sale = if su { -(ph * 8.0) } else { ph * 8.0 };
    let y = ((y0 + (y1 - y0) * 0.35 + sale - balzo) as i64).clamp(3, (fr.h as i64 - 5 * sc - 3).max(3));
    let (buio, c, l) = if su { (0x05301a, 0x35d46a, 0xd8ffe2) } else { (0x3a0410, 0xff4a4a, 0xffe0dc) };
    for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1), (1, 2), (2, 2), (0, 2)] {
        fr.text(txt, x + a, y + b, rgb(buio), sc);
    }
    fr.text(txt, x, y, rgb(if ph < 0.12 { l } else { c }), sc);
}

// —————————————————————————————— cortocircuito ——————————————————————————————

/// Fulmine a tratti da `a` a `b`: grosso alla base, con un ramo.
fn saetta(te: &mut Tela, a: P2, b: P2, r: f64, sd: i64, amp: f64) {
    let n = 6;
    let mut via = vec![(a, r)];
    for i in 1..n {
        let u = i as f64 / n as f64;
        let k = (caso(sd, i, 1) - 0.5) * 2.0 * amp;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1.0);
        via.push(((a.0 + dx * u - dy / l * k, a.1 + dy * u + dx / l * k), r * (1.0 - u * 0.5)));
    }
    via.push((b, r * 0.4));
    for (k, f) in [(1u8, 2.1), (2, 1.2), (4, 0.5)] {
        te.nastro(&via.iter().map(|p| (p.0, p.1 * f)).collect::<Vec<_>>(), k);
    }
    let m = via[3].0;
    let q = (m.0 + (caso(sd, 9, 2) - 0.5) * amp * 3.0, m.1 + (caso(sd, 9, 3) - 0.2) * amp * 2.4);
    te.tratto(m, q, r * 0.9, 0.4, 2);
    te.punto(q, 4);
}

/// Cortocircuito: archi viola che nascono, tengono la posa e muoiono (mai più di due e mezzo al
/// secondo). Ruote: da ruota a ruota. Zampe: da terra su per le zampe. Chi striscia: cerchi di
/// corrente nella pozza. Chi vola: nuvoletta con la saetta.
pub(super) fn corto(v: &Vista, t: f64, out: &mut Vec<Item>) {
    let s = v.s.max(0.3);
    let a = v.a;
    let (x0, y0, x1, y1) = v.riquadro();
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let area = [(x0 - 14.0 * s, y0 - 30.0 * s), (x1 + 14.0 * s, y1 + 10.0 * s)];
    let mut te = Tela::attorno(v.c, &area, 4.0);
    let mut giu = Tela::attorno(v.c, &area, 6.0);
    let sd = v.car.seed as i64;
    // da lontano un arco solo per volta, che non copra il mezzo
    for i in 0..if v.lontano() { 1 } else { 3i64 } {
        let q = t * 1.25 + i as f64 / 3.0;
        let (ph, c) = (fra(q), q.floor() as i64);
        if ph > 0.62 {
            continue;
        }
        // tre pose per arco: si apre, tiene, si assottiglia
        let posa = (ph / 0.21) as i64;
        let sm = c * 7 + i + sd * 31 + (posa == 2) as i64;
        let r = [1.5, 1.0, 0.6][posa.min(2) as usize] * s;
        let (p, z) = match v.fam {
            Famiglia::Ruote => {
                let n = v.q.terra.len() as i64;
                let (g, h) = ((sm.rem_euclid(n)) as usize, ((sm + 1 + sm.rem_euclid(2)).rem_euclid(n)) as usize);
                let f = |t: &crate::models::agganci::Terra| {
                    t.ruota.map_or(t.p, |r| [r.0[0], r.0[1] + v.vicino * t.r, r.0[2]])
                };
                let mut z = v.v(f(&v.q.terra[h]));
                if g == h || i > 0 {
                    // o fuori, nell'aria, sopra il cofano e dietro la coda
                    let an = -PI * (0.12 + 0.76 * caso(sm, 1, 1));
                    z = (cx + an.cos() * rx * 1.25, cy + an.sin() * ry * 1.35);
                }
                (v.v(f(&v.q.terra[g])), z)
            }
            Famiglia::Zampe => {
                let g = v.q.terra[(sm.rem_euclid(v.q.terra.len() as i64)) as usize].p;
                let an = -PI * caso(sm, 2, 1);
                (v.p(g[0], g[1], 0.0), (cx + an.cos() * rx * 1.5, cy + an.sin() * ry * 0.9))
            }
            Famiglia::Striscia => {
                let an = caso(sm, 3, 1) * TAU;
                let bn = -PI * caso(sm, 3, 2);
                let q = v.p(an.cos() * (a.muso + 6.0), an.sin() * (a.largo + 8.0), 0.0);
                (q, (cx + bn.cos() * rx * 1.2, cy + bn.sin() * ry * 0.8))
            }
            Famiglia::Vola => {
                ((x0 + (i as f64 * 5.0 - 10.0) * s, y0 - 6.0 * s), (cx + (caso(sm, 4, 1) - 0.5) * rx * 1.4, cy))
            }
        };
        let amp = (p.0 - z.0).hypot(p.1 - z.1) * (0.12 + 0.05 * posa as f64) + 1.0;
        saetta(&mut te, p, z, r, sm, amp);
        for (o, e) in [(p, 4.0), (z, 5.5)] {
            te.stella(o, e * s * (1.0 - ph), 4, 2);
        }
    }
    match v.fam {
        Famiglia::Striscia => {
            for i in 0..3 {
                let ph = fra(t * 0.9 + i as f64 / 3.0);
                let r = 0.5 + ph * 0.9;
                let m = 26;
                // cerchio seghettato
                let p = |j: i32| {
                    let an = j as f64 / m as f64 * TAU;
                    let z = if j % 2 == 0 { 1.0 } else { 1.12 };
                    v.p(an.cos() * (a.muso + 6.0) * r * z, an.sin() * (a.largo + 9.0) * r * z, 0.0)
                };
                for j in 0..m {
                    giu.tratto(p(j), p(j + 1), 0.8 * s, 0.8 * s, if ph < 0.4 { 3 } else { 2 });
                }
            }
        }
        Famiglia::Vola => {
            // il temporale personale
            let o = (x0 - 6.0 * s, y0 - 9.0 * s);
            for (k, m, d) in [(1u8, 1.0, 0.0), (2, 0.62, 0.3)] {
                for (dx, r) in [(-9.0, 5.0), (-2.0, 7.0), (6.0, 6.0), (12.0, 4.0)] {
                    giu.disco((o.0 + dx * s - d * r * s, o.1 - r * 0.3 * s - d * r * s), r * m * s, k);
                }
            }
        }
        _ => {
            for i in 0..2 {
                let ph = fra(t * 0.9 + i as f64 * 0.5);
                let r = 0.6 + ph * 0.8;
                let th = ((1.0 - ph) * 1.6 * s).max(0.5);
                cerchio(
                    &mut giu,
                    v,
                    [0.0; 3],
                    [a.muso * r, 0.0, 0.0],
                    [0.0, a.largo * 1.4 * r, 0.0],
                    th,
                    t,
                    4.6,
                    if ph < 0.5 { 2 } else { 1 },
                );
            }
        }
    }
    // scariche piccole che saltano via
    for i in 0..v.quanti(6) {
        let q = t * 1.6 + i as f64 / 6.0;
        let (ph, c) = (fra(q), q.floor() as i64);
        let an = caso(i as i64, c, sd) * TAU;
        let p = (cx + an.cos() * rx * (0.8 + ph * 0.5), cy + an.sin() * ry * (0.8 + ph * 0.5) + ph * ph * 8.0 * s);
        te.dado(p, if v.s > 0.6 { 2 } else { 1 }, if ph < 0.5 { 4 } else { 2 });
    }
    giu.chiudi(v.sotto(), &VOLT, Some(VOLT_B), 0, out);
    te.chiudi(v.sopra() - 0.3, &VOLT, Some(VOLT_B), 0, out);
}

// —————————————————————————————— paracadute ——————————————————————————————

const VENTO: [u32; 5] = [0x7a8498, 0xb8c2d2, 0xf2f6fb, 0x3a3f4c, 0xffa21e];
const VENTO_B: u32 = 0x2a303e;

/// Frena. Ruote: doppio paracadute a croce da dragster, bassi e gemelli. Zampe: calotta tonda e
/// due solchi scavati coi talloni. Chi striscia: ancora galleggiante che ara l'acqua. Chi vola:
/// tre calotte a grappolo, come le capsule.
pub(super) fn freno(v: &Vista, t: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let c = v.car;
    let (ch, sh) = v.verso();
    let sd = c.seed as f64;
    let g = v.q.gancio;
    let k = |x: f64, y: f64, z: f64, forma: u64, sf: f64| (x, y, z, forma, sf);
    let calotte = match v.fam {
        Famiglia::Ruote => vec![k(-50.0, 13.0, 17.0, 1, 0.0), k(-50.0, -13.0, 17.0, 1, 0.5)],
        Famiglia::Zampe => vec![k(-46.0, 0.0, g[2].max(20.0) + 8.0, 0, 0.0)],
        Famiglia::Striscia => vec![k(-46.0, 0.0, 9.5, 2, 0.0)],
        Famiglia::Vola => vec![
            k(-46.0, 12.0, g[2] + 5.0, 3, 0.0),
            k(-46.0, -12.0, g[2] + 5.0, 3, 0.4),
            k(-52.0, 0.0, g[2] + 21.0, 3, 0.7),
        ],
    };
    for (i, &(x, y, z, forma, sf)) in calotte.iter().enumerate() {
        let on = (t * 2.6 + sd + sf * 6.0).sin();
        let (y, z) = (y + on * 1.6, z + (t * 3.4 + sf * 5.0).cos() * 1.2);
        let (px, py) = (c.x + ch * x - sh * y, c.y + sh * x + ch * y);
        let fr = ((t * 11.0 + sd + sf * 8.0).floor() as i64).rem_euclid(8) as u32;
        let o = SkinOpt {
            skin: "calotta",
            c: c.c,
            fr: Some(fr),
            v: forma,
            s: Some(v.s),
            hide: false,
            gsc: 0.8,
            ..Default::default()
        };
        let d = v.dietro(x) + 2.0 + i as f64 * 0.1;
        if let Some(mut it) = skin_item(v.c, px, py, z, c.h + c.yaw, o) {
            it.d = d;
            out.push(it);
        }
        // le funi, dal gancio al bordo della bocca
        let r = [13.0, 9.0, 8.0, 9.0][forma as usize % 4];
        let h = v.v(g);
        let mut te = v.tela(&[g, [x, y - r, z - r], [x, y + r, z + r]], 3.0);
        for j in 0..6 {
            let an = j as f64 * TAU / 6.0 + 0.4;
            let q = v.p(x + 3.0, y + an.cos() * r, (z + an.sin() * r).max(0.0));
            te.tratto(h, q, 0.4, 0.4, if j % 2 == 0 { 4 } else { 1 });
        }
        te.chiudi(d - 0.5, &VENTO, None, 0, out);
    }
    // quello che fa la frenata a terra o in aria
    let fine = v.a.retro - 66.0;
    let l = v.a.largo + 12.0;
    let mut te = v.tela(&[[fine, -l, 0.0], [fine, l, 40.0], [v.a.muso, -l, 0.0], [v.a.muso, l, 40.0]], 6.0);
    te.fondi = false;
    let sbuffi = |te: &mut Tela, p: &dyn Fn(f64, i64) -> V3, n: usize, r0: f64| {
        for i in 0..n {
            let q = t * 1.5 + i as f64 / n as f64;
            let ph = fra(q);
            sbuffo(te, v.v(p(ph, i as i64)), (1.4 + ph * r0) * s, ph, i as i64 + q.floor() as i64 * 3);
        }
    };
    let mut pal = VENTO;
    match v.fam {
        Famiglia::Zampe => {
            // due solchi e la terra che si alza
            pal = [0x8a5c34, 0xc09060, 0xecd0a4, 0x4a2c16, 0xffa21e];
            for f in &v.a.frena {
                te.tratto(v.p(f[0], f[1], 0.0), v.p(f[0] - 34.0, f[1], 0.0), 1.8 * s, 0.8 * s, 4);
            }
            let f = v.a.frena.clone();
            sbuffi(
                &mut te,
                &|ph, i| {
                    let q = f[i as usize % f.len()];
                    [q[0] - 2.0 - ph * 22.0, q[1] * (1.0 + ph * 0.5), 1.0 + ph * 8.0]
                },
                v.quanti(7),
                5.0,
            );
        }
        Famiglia::Striscia => {
            pal = [0x2f8fd0, 0x8fd8f8, 0xffffff, 0x1c5c98, 0xffa21e];
            for i in 0..v.quanti(10) {
                let q = t * 1.4 + i as f64 / 10.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                let sg = if i % 2 == 0 { 1.0 } else { -1.0 };
                let z = ph * (1.0 - ph) * (40.0 + 26.0 * caso(i as i64, c, 1));
                let p = v.p(-36.0 - ph * 12.0, sg * (7.0 + ph * 12.0), z);
                te.disco(p, (2.4 - ph * 1.4) * s, 2);
                te.disco((p.0 - 0.5, p.1 - 0.5), (1.2 - ph * 0.6) * s, 3);
            }
            for sg in [1.0, -1.0] {
                te.tratto(v.p(-38.0, sg * 6.0, 0.0), v.p(-64.0, sg * 17.0, 0.0), 1.6 * s, 0.5, 2);
            }
        }
        Famiglia::Ruote => {
            // le scatole dei paracaduti fumano appena, le ruote stridono
            let f = v.a.frena.clone();
            sbuffi(
                &mut te,
                &|ph, i| {
                    let q = f[i as usize % f.len()];
                    [q[0] - 2.0 - ph * 14.0, q[1] * (1.0 + ph * 0.4), 1.0 + ph * 4.0]
                },
                v.quanti(4),
                3.0,
            );
        }
        Famiglia::Vola => {
            // aria che si apre davanti: due virgole per lato
            for i in 0..v.quanti(4) {
                let ph = fra(t * 1.2 + i as f64 * 0.25);
                let r = 6.0 + ph * 12.0;
                cerchio(
                    &mut te,
                    v,
                    [v.a.muso + 4.0 - ph * 18.0, 0.0, v.a.quota],
                    [0.0, r, 0.0],
                    [0.0, 0.0, r],
                    (1.5 * (1.0 - ph) * s).max(0.5),
                    i as f64 * 1.6,
                    1.2,
                    3,
                );
            }
        }
    }
    te.chiudi(v.dietro(fine).min(v.dietro(-36.0)), &pal, Some(VENTO_B), 0, out);
}
