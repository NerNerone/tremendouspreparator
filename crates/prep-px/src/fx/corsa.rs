//! Gli effetti di chi va forte: ritmo, gomme calde, concentrazione, scia, primo in classifica.

use super::tela::{caso, fra, Tela, P2};
use super::veste::{Posto, Veste};
use super::vista::{Famiglia, Vista};
use crate::draw::Item;
use crate::sol::V3;
use std::f64::consts::{PI, TAU};

/// Fuoco: rosso, arancio, giallo, bianco caldo, bianco; poi le braci (senza contorno).
const FUOCO: [u32; 7] = [0xd4260a, 0xff7410, 0xffc420, 0xfff2a8, 0xffffff, 0xff7410, 0xffd84a];
const FUOCO_B: u32 = 0x5c0f08;
const BRACI: u32 = 1 << 6 | 1 << 7;
/// Termocamera: viola freddo, magenta, corallo, giallo, bianco.
const TERMO: [u32; 5] = [0x6a28c8, 0xd0208a, 0xff5638, 0xffd040, 0xffffff];
const TERMO_B: u32 = 0x26083e;
const CIANO: [u32; 4] = [0x1450c0, 0x1f9cff, 0x86e6ff, 0xffffff];
const CIANO_B: u32 = 0x071a4c;
const ARIA: [u32; 3] = [0x8b95cc, 0xd3dbf8, 0xffffff];
const ARIA_B: u32 = 0x363c74;
const ORO: [u32; 5] = [0xa86208, 0xe8a014, 0xffcc30, 0xfff2a4, 0xffffff];
const ORO_B: u32 = 0x4e2a00;

/// Un punto «a scatti»: 15 pose al secondo, come i fotogrammi disegnati a mano.
pub(super) fn scatti(t: f64) -> f64 {
    (t * 15.0 + 1e-6).floor() / 15.0
}

/// Lingua di fuoco lungo `via` (0 radice, 1 punta), larga `r` alla radice: quattro toni uno
/// dentro l'altro che ondeggiano sempre di più verso la punta.
fn fiamma(te: &mut Tela, via: &dyn Fn(f64) -> P2, r: f64, t: f64, sd: i64, onda: f64) {
    let (a, b) = (via(0.0), via(1.0));
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(1.0);
    let n = ((l / (r * 0.55).max(1.0)).ceil() as i32).clamp(4, 30);
    let per = ((a.1 - b.1) / l, (b.0 - a.0) / l);
    // larghezza e ondeggio lungo la fiamma: gli stessi per i quattro toni
    let forma: Vec<(f64, f64, f64)> = (0..=n)
        .map(|i| {
            let u = i as f64 / n as f64;
            let g = (1.0 - u).powf(0.62) * (0.72 + 0.4 * (u * 3.4).min(1.0));
            (u, g, (u * 8.0 - t * 19.0 + sd as f64 * 1.7).sin() * onda * r * u)
        })
        .collect();
    for (k, lu, lr) in [(1u8, 1.0, 1.0), (2, 0.84, 0.74), (3, 0.62, 0.52), (4, 0.4, 0.3)] {
        for (u, g, w) in &forma {
            let p = via(u * lu);
            te.disco((p.0 + per.0 * w, p.1 + per.1 * w), r * lr * g, k);
        }
    }
}

/// Fiammella dritta: tre lingue che si rincorrono, alta `h`.
fn lingua(te: &mut Tela, p: P2, h: f64, t: f64, sd: i64) {
    if h < 1.6 {
        te.punto(p, 1);
        te.punto((p.0, p.1 - 1.0), 2);
        return;
    }
    let w = h * 0.3;
    let su = |x: f64, h: f64| move |u: f64| (p.0 + x + u * u * h * 0.12, p.1 - u * h);
    let f = |k: f64| 0.72 + 0.28 * (t * 11.0 + sd as f64 * 2.1 + k * 2.4).sin();
    if h > 5.0 {
        fiamma(te, &su(-w * 0.8, h * 0.62 * f(1.0)), w * 0.62, t, sd + 1, 0.5);
        fiamma(te, &su(w * 0.8, h * 0.55 * f(2.0)), w * 0.6, t, sd + 2, 0.5);
    }
    fiamma(te, &su(0.0, h * (0.8 + 0.2 * f(0.0))), w, t, sd, 0.5);
}

/// Cerchio nello spazio: centro `c`, semiassi `a` e `b` (vettori), tratto spesso `th` pixel,
/// dall'angolo `da` per `giro` radianti.
#[allow(clippy::too_many_arguments)]
pub(super) fn cerchio(te: &mut Tela, v: &Vista, c: V3, a: V3, b: V3, th: f64, da: f64, giro: f64, k: u8) {
    let n = ((giro.abs() * 3.6).ceil() as i32).max(2);
    let p = |i: i32| {
        let (s, q) = (da + giro * i as f64 / n as f64).sin_cos();
        v.p(c[0] + a[0] * q + b[0] * s, c[1] + a[1] * q + b[1] * s, c[2] + a[2] * q + b[2] * s)
    };
    let mut prima = p(0);
    for i in 1..=n {
        let q = p(i);
        te.tratto(prima, q, th, th, k);
        prima = q;
    }
}

/// Le corsie degli appoggi di dietro: x, y, mezza larghezza (una per ruota o zampa).
fn corsie(v: &Vista) -> Vec<(f64, f64, f64)> {
    let mut o: Vec<(f64, f64, f64)> = vec![];
    for t in &v.q.terra {
        match o.iter_mut().find(|c| (c.1 - t.p[1]).abs() < 3.0) {
            Some(c) => c.0 = c.0.min(t.p[0]),
            None => o.push((t.p[0], t.p[1], t.r)),
        }
    }
    o
}
/// Le orme: x, y e distanza dalla zampa (in unità), ferme sull'asfalto mentre il mezzo va.
pub(super) fn orme(v: &Vista, passo: f64, lungo: f64) -> Vec<(f64, f64, f64)> {
    let mut o = vec![];
    let y = v.q.terra.iter().map(|t| t.p[1].abs()).fold(0.0, f64::max).max(2.5);
    let x0 = v.a.frena.iter().map(|p| p[0]).fold(0.0, f64::min) + 4.0;
    for (j, y) in [(0.0, y), (0.5, -y)] {
        let mut d = fra(v.car.pos / passo + j) * passo;
        while d < lungo {
            o.push((x0 - d, y, d));
            d += passo;
        }
    }
    // le più lontane prima
    o.sort_by(|a, b| b.2.total_cmp(&a.2));
    o
}

// —————————————————————————————— ritmo ——————————————————————————————

/// Va fortissimo, a tempo: due battute al secondo. Ruote: postbruciatore con i rombi d'urto.
/// Zampe: passo infuocato e aura di fiamme sul corpo. Chi striscia: colata di lava e aura bassa.
/// Chi vola: fiamma e anelli di spinta infilati sopra.
pub(super) fn ritmo(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let lv = v.car.level.clamp(0.0, 1.0);
    let st = 1 + (lv >= 0.34) as i32 + (lv >= 0.67) as i32;
    let sf = st as f64;
    let sd = v.car.seed as i64;
    let tq = scatti(t);
    let b = fra(t * 2.0 + sd as f64 * 0.37);
    let colpo = (1.0 - b) * (1.0 - b);
    let s = v.s;
    let coda = v.a.retro;
    let quota = v.a.quota;
    let lungo = (22.0 + 13.0 * sf + 8.0 * lv) * (1.0 + 0.22 * colpo) * (0.55 + 0.45 * forza);
    let fine = coda - lungo - 14.0;
    let alto = v.q.getti.iter().map(|g| g.p[2]).fold(quota, f64::max) + 34.0;
    let largo = v.a.largo + 12.0;
    let avanti = if v.fam == Famiglia::Zampe { 32.0 } else { 6.0 };
    let mut te = v.tela(&[[fine, -largo, 0.0], [fine, largo, alto], [avanti, -largo, 0.0], [avanti, largo, alto]], 5.0);
    match v.fam {
        Famiglia::Ruote => {
            let r = (2.9 + 1.15 * sf) * (1.0 + 0.15 * colpo);
            for (j, g) in v.q.getti.iter().enumerate() {
                let m = (g.v[0] * g.v[0] + g.v[2] * g.v[2]).sqrt().max(1.0);
                let l = lungo * if g.v[2] > 10.0 { 0.8 } else { 1.0 };
                let (dx, dz) = (g.v[0] / m, g.v[2] / m);
                let via = |u: f64| v.p(g.p[0] + dx * l * u, g.p[1], g.p[2] + dz * l * u + u * u * 4.0);
                fiamma(&mut te, &via, r * s, tq, sd + j as i64, 0.55);
                // rombi d'urto: chiari e fermi dentro il getto, come nei motori veri
                if st >= 2 && v.fine() {
                    for i in 0..st + 1 {
                        let q = via(0.1 + 0.145 * i as f64);
                        let k = (r * s * (0.55 - 0.08 * i as f64)).max(1.0);
                        te.poli(&[(q.0 - k * 1.3, q.1), (q.0, q.1 - k), (q.0 + k * 1.3, q.1), (q.0, q.1 + k)], 5);
                    }
                }
                // la battuta: un anello che scappa indietro
                if st >= 2 && b < 0.75 && !v.lontano() {
                    let q = [g.p[0] + dx * (6.0 + b * lungo * 0.9), g.p[1], g.p[2] + dz * (6.0 + b * lungo * 0.9)];
                    let rr = 3.0 + b * (9.0 + 3.0 * sf);
                    let th = (1.8 * (1.0 - b) * s).max(0.5);
                    cerchio(&mut te, v, q, [0.0, rr, 0.0], [0.0, 0.0, rr], th, 0.0, TAU, if b < 0.3 { 4 } else { 3 });
                }
            }
        }
        Famiglia::Zampe => {
            // passo infuocato: brucia il piede, anche quando è in aria, e dove ha appena toccato
            // resta una fiammella che muore in fretta
            let max = (13.0 + 9.0 * sf) * (0.6 + 0.4 * forza);
            for (x, y, d) in orme(v, 17.0, max) {
                let u = d / max;
                let h = (6.5 + 2.6 * sf) * (1.0 - u * 0.7) * if d < 4.0 { 0.5 + d / 8.0 } else { 1.0 };
                let q = v.p(x, y, 0.0);
                te.ovale(q, 3.2 * s * (1.0 - u * 0.4), 1.4 * s, 1);
                lingua(&mut te, q, h * s, tq, sd + (y > 0.0) as i64 + (d / 17.0) as i64 * 2);
            }
            for (j, g) in v.q.terra.iter().enumerate() {
                let l = (7.0 + 3.0 * sf) * if g.tocca { 1.2 } else { 1.0 };
                let r = (g.r * 0.5 + 1.2 + 0.4 * sf).min(3.6);
                let via = |u: f64| v.p(g.p[0] + 0.5 - l * u, g.p[1], g.p[2] + 1.8 + u * u * (4.0 + 1.6 * sf));
                fiamma(&mut te, &via, r * s, tq, sd + j as i64 * 3, 0.6);
            }
        }
        Famiglia::Striscia => {
            let w = corsie(v).iter().map(|c| c.1.abs()).fold(3.0, f64::max);
            // la colata
            let n = v.quanti(18);
            for k in 1..=4u8 {
                for i in 0..=n {
                    let u = i as f64 / n as f64;
                    let x = -4.0 - u * (lungo + 10.0);
                    let y = ((x + v.car.pos) * 0.16).sin() * 1.6 * u;
                    let g = [1.0, 0.72, 0.46, 0.2][k as usize - 1] * (1.0 - u * 0.55);
                    te.ovale(v.p(x, y, 0.0), (w * 0.9 + 1.5) * g * s, (w * 0.42 + 0.8) * g * s, k);
                }
            }
            // bolle che scoppiano nella colata
            if v.fine() {
                for i in 0..2 + st {
                    let ph = fra(t * 1.4 + i as f64 * 0.29);
                    let q = v.p(-12.0 - i as f64 * 9.0, (i % 2) as f64 * 3.0 - 1.5, ph * 2.0);
                    if ph < 0.7 {
                        te.disco(q, (1.0 + ph * 2.6) * s, 3);
                        te.disco((q.0 - 0.6, q.1 - 0.6), (0.5 + ph) * s, 4);
                    }
                }
            }
        }
        Famiglia::Vola => {
            let g = &v.q.getti[0];
            let r = (2.4 + 0.9 * sf) * (1.0 + 0.15 * colpo);
            let via = |u: f64| v.p(g.p[0] - lungo * 0.72 * u, 0.0, g.p[2] + u * u * 2.0);
            fiamma(&mut te, &via, r * s, tq, sd, 0.45);
            // due anelli infilati sulla fiamma: nascono all'ugello e si sciolgono prima della punta
            let n = 2;
            for i in (0..n).rev() {
                let ph = fra(t * 1.0 + i as f64 / n as f64 + sd as f64 * 0.17);
                let x = g.p[0] - 4.0 - ph * lungo * 0.6;
                let rr = 3.0 + ph.sqrt() * (4.0 + 2.2 * sf);
                let th = ((1.0 - ph * 0.8) * (1.5 + 0.4 * sf) * s).max(0.5);
                let (a, z) = ([0.0, rr, 0.0], [0.0, 0.0, rr]);
                let c = [x, 0.0, g.p[2]];
                if ph > 0.86 {
                    continue;
                }
                cerchio(&mut te, v, c, a, z, th + 0.6, 0.0, TAU, 1);
                cerchio(&mut te, v, c, a, z, th * 0.7, 0.0, TAU, if ph < 0.35 { 3 } else { 2 });
                if ph < 0.5 {
                    cerchio(&mut te, v, c, a, z, th * 0.3, 0.6, PI, 4);
                }
            }
        }
    }
    // braci che salgono
    for i in 0..v.quanti(2 + 2 * st as usize) {
        let q = t * 0.9 + i as f64 * 0.37 + sd as f64 * 0.21;
        let (ph, c) = (fra(q), q.floor() as i64);
        let x = coda - 6.0 - ph * lungo * (0.6 + 0.8 * caso(sd, i as i64, c));
        let y = (caso(sd, i as i64, c + 9) - 0.5) * 14.0;
        let z = quota * 0.7 + ph * (8.0 + 16.0 * caso(sd, i as i64, c + 5));
        te.dado(v.p(x, y, z), if ph < 0.45 && s > 0.7 { 2 } else { 1 }, if ph < 0.5 { 7 } else { 6 });
    }
    te.chiudi(v.dietro(fine), &FUOCO, Some(FUOCO_B), BRACI, out);
    // l'aura: lingue di fuoco che nascono dal bordo del corpo e lo seguono in ogni fotogramma
    if matches!(v.fam, Famiglia::Zampe | Famiglia::Striscia) {
        let k = if v.fam == Famiglia::Zampe { 1.0 } else { 0.45 };
        let alto = (3.0 + 4.2 * sf + 1.8 * lv) * (1.0 + 0.16 * colpo) * k * s;
        let x = Veste::Fiamme {
            alto: alto.max(2.5),
            passo: (7.5 * s).max(3.0),
            piega: v.indietro() * 1.15,
            gambe: if v.fam == Famiglia::Zampe { v.a.quota * 0.45 * s } else { 0.0 },
            t: tq,
            sd,
            st,
            pal: [FUOCO[0], FUOCO[1], FUOCO[2], FUOCO[3], FUOCO[4]],
            bordo: FUOCO_B,
        };
        v.addosso(x, t, v.sotto() + 0.05, out);
    }
}

// —————————————————————————————— gomme ——————————————————————————————

/// In temperatura: i colori della termocamera. Ruote: dischi roventi, battistrada che brucia
/// sull'asfalto e schegge. Zampe: impronte termiche e scintille dallo zoccolo. Chi striscia: una
/// resistenza rovente a serpentina. Chi vola: cuscino di calore a terra e gocce di scoria.
pub(super) fn gomme(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let sd = v.car.seed as i64;
    let pos = v.car.pos;
    let max = 34.0 + 20.0 * forza;
    let tono = |d: f64| {
        let u = d / max;
        if u < 0.24 {
            4
        } else if u < 0.52 {
            3
        } else if u < 0.82 {
            2
        } else {
            1
        }
    };
    let l = v.a.largo + 6.0;
    let fine = v.a.retro - max - 4.0;
    let mut te = v.tela(&[[fine, -l, 0.0], [fine, l, 0.0], [v.a.muso, -l, 0.0], [v.a.muso, l, 22.0]], 4.0);
    te.fondi = false;
    match v.fam {
        Famiglia::Ruote => {
            for (x0, y, r) in corsie(v) {
                let w = (r + 0.8).max(1.8);
                let mut d = fra(pos / 5.0) * 5.0;
                while d < max {
                    let x = x0 - 1.0 - d;
                    let k = tono(d);
                    te.pieno = if d > max * 0.8 { 0.5 } else { 1.0 };
                    // spina di pesce del battistrada
                    for sg in [1.0, -1.0] {
                        let (a, b) = (v.p(x, y, 0.0), v.p(x - 3.1, y, 0.0));
                        let (e, f) = (v.p(x - 2.0, y + sg * w, 0.0), v.p(x - 5.1, y + sg * w, 0.0));
                        te.poli(&[a, e, f, b], k);
                    }
                    d += 5.0;
                }
                te.pieno = 1.0;
                schegge(&mut te, v, [x0 - 1.0, y, 1.0], t, sd + (y > 0.0) as i64 * 31, v.quanti(9));
            }
        }
        Famiglia::Zampe => {
            for (x, y, d) in orme(v, 21.0, max) {
                let q = v.p(x, y, 0.0);
                let k = tono(d);
                te.ovale(q, 4.6 * s, 2.5 * s, k.max(2) - 1);
                te.ovale(q, 3.2 * s, 1.5 * s, k);
                // il calore che sale dall'orma, a riccioli
                if k > 1 && v.fine() {
                    let su = |u: f64| (q.0 + (u * 6.0 - t * 6.0 + d).sin() * 1.6 * s, q.1 - (2.0 + u * 9.0) * s);
                    for j in 0..4 {
                        let u = j as f64 / 4.0;
                        te.tratto(su(u), su(u + 0.25), (1.1 - u) * s, (0.9 - u) * s, k - (j > 1) as u8);
                    }
                }
                if s > 0.6 {
                    for j in [-1.0, 0.0, 1.0] {
                        te.disco(v.p(x + 4.6 - f64::abs(j), y + j * 2.2, 0.0), 0.8 * s, k);
                    }
                }
            }
            for (j, g) in v.q.terra.iter().enumerate().filter(|g| g.1.tocca) {
                schegge(&mut te, v, g.p, t, sd + j as i64 * 17, v.quanti(9));
            }
        }
        Famiglia::Striscia => {
            let w = corsie(v).iter().map(|c| c.1.abs()).fold(3.5, f64::max) + 1.5;
            // la pista di calore a fasce, col bordo più freddo
            let n = 16;
            for (g, giu) in [(1.0, 1u8), (0.62, 0)] {
                for i in (0..n).rev() {
                    let d = i as f64 / n as f64 * max;
                    let k = tono(d);
                    let q = v.p(1.0 - d, ((pos - d) * 0.2).sin() * 1.5, 0.0);
                    te.ovale(q, 4.0 * s, (w * 0.42 + 0.6) * g * s, if giu == 1 { k.max(2) - 1 } else { k });
                }
            }
            // il vapore che fischia fuori dietro: esce giallo rovente e salendo si raffredda fino al viola
            let x1 = v.a.retro - 30.0;
            let mut va = v.tela(&[[0.0, -w, 0.0], [0.0, w, 0.0], [x1, -w - 8.0, 32.0], [x1, w + 8.0, 32.0]], 6.0);
            let n = v.quanti(7);
            for j in (0..n).rev() {
                let sg = v.vicino;
                let ph = fra(t * 1.2 + j as f64 / n as f64 + if sg > 0.0 { 0.1 } else { 0.0 });
                let su = 19.0;
                let g = (ph * 7.0 - t * 5.0 + sg).sin() * 2.6 * ph;
                let p = v.p(v.a.retro * 0.55 - ph * 27.0, sg * (w * 0.8 + ph * 6.0), 1.0 + ph.powf(0.75) * su + g);
                let r = (1.2 + 3.6 * ph.sqrt() * (1.0 - ph * 0.45)) * s;
                let k = [4, 4, 3, 2][(ph * 4.0) as usize % 4];
                va.pieno = if ph > 0.86 { 0.5 } else { 1.0 };
                va.disco(p, r, k - 1);
                va.disco((p.0 - r * 0.25, p.1 - r * 0.3), r * 0.62, k);
            }
            // le schegge da una parte sola, quella che si vede
            schegge(&mut te, v, [-6.0, w * v.vicino, 0.5], t, sd, v.quanti(8));
            va.chiudi(v.dietro(v.a.retro) - 0.2, &[0x6a28c8, 0xe0287c, 0xff8a2a, 0xffe45a], Some(0x240a3c), 0, out);
        }
        Famiglia::Vola => {
            let rr = v.a.largo.max(9.0) + 3.0;
            let n = 3;
            te.fondi = true;
            for i in 0..n {
                let ph = fra(t * 0.7 + i as f64 / n as f64);
                let r = rr * (0.35 + 0.85 * ph);
                let k = [4, 3, 2, 1][(ph * 4.0) as usize % 4];
                let th = (1.7 * (1.0 - ph * 0.6) * s).max(0.5);
                cerchio(&mut te, v, [-2.0, 0.0, 0.0], [r * 1.5, 0.0, 0.0], [0.0, r, 0.0], th, 0.0, TAU, k);
            }
            te.ovale(v.p(-2.0, 0.0, 0.0), 4.0 * s, 1.5 * s, 4);
            // gocce di scoria dalla pancia
            for (j, g) in v.q.terra.iter().enumerate() {
                let q = t * 1.5 + j as f64 * 0.27;
                let ph = fra(q);
                let p = v.p(g.p[0] - ph * 10.0, g.p[1], g.p[2] * (1.0 - ph * ph));
                te.tratto(p, (p.0, p.1 - 2.5 * s), 0.9 * s, 0.4, if ph < 0.5 { 4 } else { 3 });
            }
        }
    }
    te.pieno = 1.0;
    te.chiudi(v.dietro(fine), &TERMO, Some(TERMO_B), 1 << 5, out);
    // sopra: i dischi roventi delle ruote dalla parte di chi guarda, o la suola che brucia
    if v.lontano() {
        return;
    }
    let mut te = v.tela(&[[v.a.retro, -l, 0.0], [v.a.muso, l, 0.0], [v.a.muso, -l, 26.0], [v.a.retro, l, 26.0]], 2.0);
    for g in &v.q.terra {
        if let Some((c, r)) = g.ruota.filter(|_| g.p[1] * v.vicino > 0.5 || v.a.largo < 7.0) {
            let y = c[1] + v.vicino * g.r;
            let giro = t * 3.0;
            let th = (r * 0.085 * s).max(0.5);
            for (rr, k, da, a) in [(0.68, 3, giro, TAU), (0.68, 4, giro, 1.1), (0.68, 4, giro + PI, 1.1)] {
                let q = r * rr;
                cerchio(&mut te, v, [c[0], y, c[2]], [q, 0.0, 0.0], [0.0, 0.0, q], th, da, a, k);
            }
            // il fondo della gomma si scalda
            let q = r * 0.94;
            cerchio(&mut te, v, [c[0], y, c[2]], [q, 0.0, 0.0], [0.0, 0.0, q], th * 0.6, PI * 1.12, PI * 0.76, 2);
        } else if g.tocca && g.ruota.is_none() && v.fam == Famiglia::Zampe {
            te.ovale(v.p(g.p[0], g.p[1], 0.3), (g.r + 1.4) * s, 1.0 * s, 3);
            te.ovale(v.p(g.p[0], g.p[1], 0.3), g.r * 0.7 * s, 0.5 * s, 4);
        }
    }
    te.chiudi(v.sopra(), &TERMO, None, 0, out);
}

/// Schegge incandescenti, come da una mola: un ventaglio di trattini che partono da `p`
/// all'indietro, salgono e ricadono ad arco, dal bianco al magenta.
fn schegge(te: &mut Tela, v: &Vista, p: V3, t: f64, sd: i64, n: usize) {
    for i in 0..n {
        let q = t * 1.9 + i as f64 / n as f64 + sd as f64 * 0.137;
        let (ph, c) = (fra(q), q.floor() as i64);
        let (a, b) = (caso(sd, i as i64, c), caso(sd, i as i64, c + 77));
        let at = |h: f64| {
            let z = p[2] + h * (26.0 + 46.0 * a) - h * h * (34.0 + 34.0 * a);
            v.p(p[0] - h * (22.0 + 26.0 * b), p[1] + (b - 0.5) * 14.0 * h, z.max(0.0))
        };
        let k = [5, 5, 4, 4, 3, 3, 2, 2][(ph * 8.0) as usize % 8];
        let w = if ph < 0.45 && v.s > 0.6 { 1.0 } else { 0.4 };
        te.tratto(at((ph - 0.16).max(0.0)), at(ph), 0.4, w, k);
    }
}

// —————————————————————————————— concentrazione ——————————————————————————————

/// Tutto converge su chi guida, liscio e senza scosse. Ruote: ogiva d'energia attorno al muso.
/// Zampe: tre echi azzurri del mezzo (li disegna [`echi`]). Chi striscia: bolla. Chi vola:
/// giroscopio.
pub(super) fn focus(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let (x0, y0, x1, y1) = v.riquadro();
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (rx, ry) = ((x1 - x0) / 2.0 + 13.0 * s, (y1 - y0) / 2.0 + 13.0 * s);
    let bordi = [(cx - rx * 1.5, cy - ry * 1.4), (cx + rx * 1.5, cy + ry * 1.3)];
    let mut dietro = Tela::attorno(v.c, &bordi, 4.0);
    let mut sopra = Tela::attorno(v.c, &bordi, 4.0);
    // scaglie di luce risucchiate verso il centro, a spirale
    let n = v.quanti((9.0 * forza) as usize + 3);
    for i in 0..n {
        let q = t * 0.75 + i as f64 / n as f64;
        let ph = fra(q);
        let an = i as f64 * 2.399 + ph * 0.9 + q.floor() * 1.3;
        let at = |ph: f64| {
            let r = 1.25 - ph * 0.85;
            let (sn, cs) = (an + ph * 0.5).sin_cos();
            // in basso l'orbita si schiaccia: nessuna scaglia arriva da sotto terra
            let ry = if sn > 0.0 { ry.min((v.suolo() - cy) / 1.25) } else { ry };
            (cx + cs * rx * r, cy + sn * ry * r)
        };
        let w = (0.5 + ph * 1.3) * s;
        dietro.tratto(at(ph - 0.12), at(ph), 0.4, w, if ph > 0.55 { 3 } else { 2 });
        dietro.disco(at(ph), w * 0.6, 4);
    }
    match v.fam {
        Famiglia::Ruote => {
            let xf = a.muso + 10.0;
            let (l, wy, wz, zc) = (xf - a.retro + 14.0, a.largo + 4.0, a.cima * 0.52 + 3.0, a.cima * 0.44);
            let punto = |u: f64, th: f64| {
                let r = (u * 2.1).min(1.0).powf(0.62);
                v.p(xf - u * l, th.cos() * wy * r, (zc + th.sin() * wz * r).max(0.4))
            };
            let m = v.quanti(8).max(4);
            for i in 0..m {
                let th = (i as f64 + 0.5) / m as f64 * TAU;
                // le linee corrono dietro al mezzo; davanti solo quelle rasoterra, visto di fianco
                let davanti = v.davanti(0.35, th.cos()) && th.sin() < 0.75;
                if davanti && (th.sin() > -0.5 || v.indietro().abs() < 0.75) {
                    continue;
                }
                let te = if davanti { &mut sopra } else { &mut dietro };
                for j in 0..14 {
                    let (u, w) = (j as f64 / 14.0, (j + 1) as f64 / 14.0);
                    let on = fra(u * 1.6 + t * 0.9 + i as f64 * 0.37);
                    if on < 0.55 {
                        let k = if on > 0.42 { 4 } else { 3 };
                        te.tratto(punto(u, th), punto(w, th), 0.7 * s, 0.7 * s, k);
                    }
                }
            }
            // la punta: un cerchio stretto e la stella. Di spalle sta oltre il mezzo; di muso il
            // cerchio si allarga dietro la sagoma, che resta tutta visibile
            let fronte = v.davanti(1.0, 0.0);
            let u = 0.06;
            let r = (u * 2.1f64).powf(0.62);
            let c = [xf - u * l, 0.0, zc];
            let (p, q) = ([0.0, wy * r, 0.0], [0.0, 0.0, wz * r]);
            let fianco = v.indietro().abs();
            let te = if fronte && fianco > 0.75 { &mut sopra } else { &mut dietro };
            let k = 1.0 + 0.9 * ((0.78 - fianco) / 0.2).clamp(0.0, 1.0);
            let (p, q) = (p.map(|x| x * k), q.map(|x| x * k));
            cerchio(te, v, c, p, q, 1.6 * s, 0.0, TAU, 2);
            cerchio(te, v, c, p, q, 0.72 * s, 0.0, TAU, 3);
            if fronte {
                sopra.stella(v.p(xf, 0.0, zc), (4.0 + (t * 4.0).sin()) * s, 4, 3);
            }
        }
        Famiglia::Zampe => {
            // sotto gli zoccoli, un cerchio che si stringe
            let ph = 1.0 - fra(t * 0.8);
            let r = 13.0 + ph * 20.0;
            let c = [0.0, 0.0, 0.0];
            cerchio(&mut dietro, v, c, [r * 1.2, 0.0, 0.0], [0.0, r, 0.0], 0.6, 0.0, TAU, 3);
        }
        Famiglia::Striscia => {
            // la bolla: bordo doppio, riflesso a mezzaluna e una riga che scende
            let (rx, ry) = (rx * 0.86, ry * 0.88);
            let el = |te: &mut Tela, f: f64, da: f64, a: f64, th: f64, k: u8| {
                let n = (a.abs() * 8.0).ceil() as i32;
                let p = |i: i32| {
                    let an = da + a * i as f64 / n as f64;
                    (cx + an.cos() * rx * f, cy + an.sin() * ry * f)
                };
                for i in 0..n {
                    te.tratto(p(i), p(i + 1), th, th, k);
                }
            };
            let w = 1.0 + 0.02 * (t * 3.0).sin();
            el(&mut dietro, w, 0.0, TAU, 1.5 * s, 2);
            el(&mut dietro, w * 0.97, 0.0, TAU, 0.6 * s, 3);
            let g = t * 0.9;
            el(&mut sopra, w, g, 0.9, 1.1 * s, 4);
            el(&mut sopra, 0.84, PI * 1.12, 0.62, 1.3 * s, 4);
            el(&mut sopra, 0.84, PI * 0.12, 0.35, 0.7 * s, 3);
        }
        Famiglia::Vola => {
            // giroscopio: un anello che ruota e si ribalta
            let zc = (a.cima + a.quota) * 0.42 + 2.0;
            let r = (a.muso - a.retro) * 0.5 + 8.0;
            let mx = (a.muso + a.retro) * 0.5;
            let (sn, cs) = (1.0 - t * 0.7).sin_cos();
            let e = [r * 0.25, r * 0.85, 0.0];
            let f = [cs * r * 0.7, -cs * r * 0.2, sn * r * 0.75 + 0.01];
            let m = 14;
            for i in 0..m {
                let da = i as f64 / m as f64 * TAU;
                let (ss, cc) = (da + 0.2).sin_cos();
                let d = v.davanti(e[0] * cc + f[0] * ss, e[1] * cc + f[1] * ss);
                let te = if d { &mut sopra } else { &mut dietro };
                let on = fra(i as f64 / m as f64 - t * 0.6 + 0.5);
                if d && on > 0.6 {
                    continue;
                }
                let k = if on < 0.15 {
                    4
                } else if on < 0.45 {
                    3
                } else {
                    2
                };
                cerchio(te, v, [mx, 0.0, zc], e, f, if on < 0.3 { 1.1 } else { 0.7 } * s, da, TAU / m as f64, k);
            }
        }
    }
    dietro.chiudi(v.sotto(), &CIANO, Some(CIANO_B), 0, out);
    sopra.chiudi(v.sopra(), &CIANO, (s > 0.55).then_some(CIANO_B), 0, out);
}

/// Gli echi della concentrazione per chi corre sulle zampe: la sagoma di poco fa, azzurra e a
/// righe, due volte e vicina al corpo.
pub(super) fn echi(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let n = if v.lontano() || forza < 1.0 { 1 } else { 2 };
    for i in (1..=n).rev() {
        let x = -(i as f64) * 13.0;
        let c = v.car;
        let (px, py) = (c.x + v.verso().0 * x, c.y + v.verso().1 * x);
        let col = [[0x9beaff, 0x2a8cf0], [0x3fb4ff, 0x1a5fd0]][i - 1];
        let o = v.opzioni(t, i as u32);
        if let Some(it) = crate::draw::eco_item(v.c, px, py, c.h, o, col, v.dietro(x)) {
            out.push(it);
        }
    }
}

// —————————————————————————————— scia ——————————————————————————————

/// In scia: l'aria risucchiata. Ruote: cavatappi d'aria attorno al mezzo. Zampe: folate che si
/// arricciano e foglie. Chi striscia: due gorghi. Chi vola: scie di condensazione dalle ali.
pub(super) fn scia(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let sd = v.car.seed as f64;
    // con tanti effetti addosso si assottiglia e si accorcia, così non copre gli altri
    let g = 0.5 + 0.5 * forza;
    let fine = a.retro - 40.0;
    let l = a.largo + 14.0;
    let pt = [[fine, -l, 0.0], [fine, l, a.cima + 6.0], [a.muso + 10.0, -l, 0.0], [a.muso + 10.0, l, a.cima + 6.0]];
    let mut dietro = v.tela(&pt, 4.0);
    let mut sopra = v.tela(&pt, 4.0);
    match v.fam {
        Famiglia::Ruote => {
            let (x0, x1) = (a.muso + 9.0, fine);
            let (ry, rz, zc) = (a.largo + 5.0, a.cima * 0.52 + 3.0, a.cima * 0.5);
            for e in 0..2 {
                let n = 34;
                let p = |u: f64| {
                    let th = u * 9.5 - t * 5.0 + e as f64 * PI + sd;
                    let r = 0.55 + 0.55 * u;
                    let y = th.cos() * ry * r;
                    ([x0 + (x1 - x0) * u, y, (zc + th.sin() * rz * r).max(0.5)], th)
                };
                for i in 0..n {
                    let (u, w) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                    let ((q, th), (z, _)) = (p(u), p(w));
                    let d = v.davanti(0.0, th.cos()) && q[0] > a.retro;
                    // il nastro passa dietro al mezzo e riappare oltre la coda: davanti lo taglierebbe
                    if d {
                        continue;
                    }
                    let g = (u * 5.0).min(1.0) * ((1.0 - u) * 2.2).min(1.0) * 2.3 * forza;
                    dietro.tratto(v.v(q), v.v(z), g * s, g * s, 2);
                    dietro.tratto(v.v(q), v.v(z), g * 0.4 * s, g * 0.4 * s, 3);
                }
            }
        }
        Famiglia::Zampe => {
            // folate: una coda lunga che finisce in un ricciolo grande
            let n = 3;
            for i in 0..n {
                let ph = fra(t * 0.7 + i as f64 / n as f64 + sd * 0.3);
                let z = 3.0 + [0.42, 0.05, 0.72][i] * a.cima;
                let x = a.muso + 2.0 - ph * (a.muso - fine + 6.0);
                ricciolo(
                    &mut dietro,
                    v,
                    [x, -v.vicino * (a.fianco + 4.0), z],
                    30.0,
                    6.4 * (ph * (1.0 - ph) * 5.0).min(1.0),
                );
            }
            // davanti solo in basso, tra le zampe
            let ph = fra(t * 0.7 + 0.5 + sd * 0.3);
            let x = a.muso + 6.0 - ph * (a.muso - fine + 6.0);
            ricciolo(
                &mut sopra,
                v,
                [x, v.vicino * (a.fianco + 6.0), 0.5],
                24.0,
                4.0 * (ph * (1.0 - ph) * 5.0).min(1.0),
            );
        }
        Famiglia::Striscia => {
            // onde che si arricciano ai due lati, sempre più larghe
            for i in 0..3 {
                let ph = fra(v.car.pos / 66.0 + i as f64 / 3.0);
                let g = (ph * (1.0 - ph) * 5.0).min(1.0);
                for sg in [-v.vicino, v.vicino] {
                    let c = [a.muso * 0.5 - ph * (a.muso * 0.5 - fine), sg * (a.fianco + 2.0 + ph * 9.0), 0.0];
                    let r = if sg == v.vicino { 3.6 } else { 8.0 } * g;
                    let te = if sg == v.vicino { &mut sopra } else { &mut dietro };
                    ricciolo(te, v, c, 20.0, r);
                    // schiuma sulla cresta
                    for j in 0..3 {
                        let q = v.p(
                            c[0] - 3.0 + j as f64 * 3.4,
                            c[1],
                            r * 2.2 + 1.5 + ((t * 8.0 + j as f64 * 2.0).sin() + 1.0) * g,
                        );
                        te.disco(q, 0.9 * s * g, 3);
                    }
                }
            }
        }
        Famiglia::Vola => {
            // due scie dalle punte delle ali: compatte, poi a perline che si sfaldano
            for sg in [1.0, -1.0] {
                let y = sg * (a.largo - 1.0);
                let z = a.quota + 2.0;
                let n = 22;
                for i in (0..n).rev() {
                    let u = i as f64 / n as f64;
                    let x = -2.0 - u * 58.0 * g;
                    let r = (1.2 + u * 2.8 + 0.7 * (u * 26.0 + v.car.pos * 0.25).sin() * u.sqrt()) * g;
                    dietro.pieno = if u > 0.8 { 0.45 } else { 1.0 };
                    let q = v.p(x, y, z + (u * 6.0 + t * 2.0).sin() * u * 1.5);
                    dietro.disco(q, r * s, if u > 0.55 { 1 } else { 2 });
                    dietro.disco((q.0, q.1 - r * 0.3 * s), r * 0.55 * s, 3);
                }
                dietro.pieno = 1.0;
                // turbolenza: virgole che girano attorno alla scia
                for i in 0..v.quanti(3) {
                    let ph = fra(t * 0.9 + i as f64 / 3.0);
                    let c = [-8.0 - ph * 44.0 * g, y, z];
                    let r = (3.0 + ph * 4.0) * g;
                    let g = t * 7.0 * sg + i as f64 * 2.0;
                    cerchio(&mut dietro, v, c, [0.0, r, 0.0], [0.0, 0.0, r], 0.7 * s, g, 2.6, 3);
                }
            }
        }
    }
    // foglie e pulviscolo portati via
    if v.fine() && v.fam == Famiglia::Zampe {
        for i in 0..4 {
            let q = t * 0.9 + i as f64 * 0.27;
            let ph = fra(q);
            let y = (caso(i, q as i64, 3) - 0.5) * 24.0;
            let z = 3.0 + caso(i, q as i64, 5) * 12.0 + (ph * 9.0).sin() * 3.0;
            sopra.tratto(v.p(6.0 - ph * 60.0, y, z), v.p(3.5 - ph * 60.0, y, z + 1.0), 0.9 * s, 0.4, 1);
        }
    }
    dietro.chiudi(v.dietro(fine), &ARIA, Some(ARIA_B), 0, out);
    sopra.chiudi(v.sopra(), &ARIA, (s > 0.55).then_some(ARIA_B), 0, out);
}

// —————————————————————————————— oro ——————————————————————————————

const CORONA: [&str; 4] = ["4...4...4", "33.343.33", "333353333", "222222222"];

/// Primo in classifica. Ruote: tappeto d'oro a mattonelle. Zampe: orme d'oro e foglie d'alloro.
/// Chi striscia: fiume d'oro fuso. Chi vola: coda di cometa. E la corona, calzata in testa.
pub(super) fn oro(v: &Vista, t: f64, forza: f64, out: &mut Vec<Item>) {
    let s = v.s;
    let a = v.a;
    let sd = v.car.seed as i64;
    let pos = v.car.pos;
    let max = 40.0 + 26.0 * forza;
    let fine = a.retro - max - 6.0;
    let l = a.largo + 8.0;
    let mut te = v.tela(&[[fine, -l, 0.0], [fine, l, a.cima], [6.0, -l, 0.0], [6.0, l, a.cima]], 6.0);
    te.fondi = false;
    // il luccichio corre lungo la scia verso il mezzo
    let luce = |d: f64| fra(d / 46.0 + t * 0.9);
    match v.fam {
        Famiglia::Ruote => {
            let w = a.largo.clamp(5.0, 9.0);
            let p = 7.0;
            let i0 = (pos / p).floor() as i64;
            let mut d = max - fra((max + pos) / p) * p;
            // si srotola: le mattonelle in fondo si staccano una a una
            while d > -4.0 {
                let u = (d / max).max(0.0);
                let x = a.retro + 6.0 - d;
                let k = i0 - (d / p).round() as i64;
                let su = if u > 0.72 { (u - 0.72) * 26.0 * caso(k, 3, sd) } else { 0.0 };
                for (j, y) in [-w, -w / 3.0, w / 3.0].iter().enumerate() {
                    if u > 0.8 && caso(k, j as i64, sd) > 0.6 {
                        continue;
                    }
                    let b = 2.0 * w / 3.0;
                    let q = [(x, *y), (x, y + b), (x - p, y + b), (x - p, *y)].map(|(x, y)| v.p(x, y, su));
                    let f = luce(d + j as f64 * 3.0);
                    let c = if f < 0.12 {
                        5
                    } else if f < 0.24 {
                        4
                    } else {
                        2 + ((k + j as i64) & 1) as u8
                    };
                    te.poli(&q, c);
                }
                d -= p;
            }
            // monete che rimbalzano girando
            for i in 0..v.quanti(7) {
                let q = t * 0.85 + i as f64 / 7.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                let r = caso(i as i64, c, sd);
                let salto = fra(ph * 2.2);
                let z = 3.0 + salto * (1.0 - salto) * (76.0 + 34.0 * r) / (1.0 + (ph * 2.2).floor() * 1.6);
                let p = v.p(a.retro + 1.0 - ph * max * 0.95, (r - 0.5) * 2.0 * w, z);
                let g = (t * 7.0 + i as f64).cos();
                let (rx, ry) = ((3.4 * g.abs()).max(0.7) * s, 3.4 * s);
                te.ovale(p, rx, ry, 2);
                te.ovale((p.0 - 0.5 * g.signum(), p.1), rx - 0.7, ry - 0.6, if g.abs() > 0.92 { 5 } else { 3 });
                if g.abs() > 0.55 && s > 0.6 {
                    te.tratto((p.0, p.1 - 1.4 * s), (p.0, p.1 + 1.4 * s), 0.4, 0.4, if g.abs() > 0.92 { 3 } else { 5 });
                }
            }
            for y in [-w, w] {
                te.tratto(v.p(a.retro + 6.0, y, 0.0), v.p(a.retro + 6.0 - max * 0.75, y, 0.0), 0.6 * s, 0.6 * s, 4);
            }
        }
        Famiglia::Zampe => {
            for (x, y, d) in orme(v, 21.0, max) {
                let q = v.p(x, y, 0.0);
                let u = d / max;
                let f = luce(d);
                te.ovale(q, (5.2 - u) * s, (2.7 - u * 0.6) * s, 2);
                te.ovale(q, (3.6 - u) * s, (1.7 - u * 0.5) * s, if f < 0.2 { 5 } else { 3 });
            }
            // alloro: foglie a coppie che volano via
            for i in 0..v.quanti(9) {
                let q = t * 0.7 + i as f64 / 9.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                let x = a.retro + 6.0 - ph * max;
                let y = (caso(i as i64, c, sd) - 0.5) * 20.0;
                let z = a.quota * 0.5 + caso(i as i64, c, 4) * a.quota * 0.7 + (ph * 8.0 + i as f64).sin() * 2.5;
                let g = t * 3.0 + i as f64;
                let (dx, dz) = (g.cos() * 5.0, g.sin() * 3.6);
                for sg in [1.0, -1.0] {
                    te.tratto(v.p(x, y, z), v.p(x - dx * sg - 1.5, y, z + dz * sg + 1.0), 1.7 * s, 0.4, 3);
                }
                te.dado(v.p(x, y, z), 1 + (s > 0.8) as i32, 5);
            }
        }
        Famiglia::Striscia => {
            let w = corsie(v).iter().map(|c| c.1.abs()).fold(3.0, f64::max) + 1.0;
            te.fondi = true;
            for k in 1..=3u8 {
                let n = 20;
                for i in 0..=n {
                    let d = i as f64 / n as f64 * max;
                    let x = -3.0 - d;
                    let y = ((x + pos) * 0.13).sin() * 2.2 * (d / max);
                    let g = [1.0, 0.8, 0.45][k as usize - 1] * (1.0 - 0.5 * d / max);
                    let f = luce(d);
                    let k = if k == 3 && f < 0.2 {
                        5
                    } else if k == 3 {
                        4
                    } else {
                        k + 1
                    };
                    te.ovale(v.p(x, y, 0.0), (w + 0.5) * g * s, (w * 0.5 + 0.4) * g * s, k);
                }
            }
            // gocce che schizzano ai lati
            for i in 0..v.quanti(8) {
                let q = t * 1.1 + i as f64 / 8.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                let sg = if i % 2 == 0 { 1.0 } else { -1.0 };
                let z = ph * (1.0 - ph) * (54.0 + 44.0 * caso(i as i64, c, sd));
                let p = v.p(-2.0 - ph * 14.0 - i as f64 * 5.0, sg * (w + ph * 9.0), z);
                te.disco(p, (2.9 - ph * 1.5) * s, 2);
                te.disco(p, (2.1 - ph * 1.2) * s, 3);
                te.dado((p.0 - 0.7 * s, p.1 - 0.7 * s), 1 + (s > 0.8) as i32, 5);
            }
        }
        Famiglia::Vola => {
            // la cometa: un cono di stelle fitto alla testa
            let g = v.q.getti[0].p;
            for i in 0..v.quanti(26) {
                let q = t * 0.8 + i as f64 / 26.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                let r = 1.5 + ph * 10.0;
                let an = caso(i as i64, c, sd) * TAU;
                let rr = r * caso(i as i64, c, sd + 5).sqrt();
                let p = v.p(g[0] + 1.0 - ph * max, an.cos() * rr, g[2] + an.sin() * rr);
                match i % 4 {
                    0 => te.stella(p, (6.5 * (1.0 - ph)).max(1.0) * s, 5, 3),
                    1 => te.disco(p, (2.2 - ph * 1.4) * s, 3),
                    _ => te.dado(p, if ph < 0.5 && s > 0.6 { 2 } else { 1 }, 4 - (ph * 2.0) as u8),
                }
            }
        }
    }
    // scintille grandi che nascono e muoiono piano: solo dove non luccica già altro
    for i in 0..if v.fam == Famiglia::Zampe { v.quanti(5) } else { 0 } {
        let q = t * 0.8 + i as f64 * 0.2;
        let (ph, c) = (fra(q), q.floor() as i64);
        let x = a.retro - 2.0 - caso(i as i64, c, sd + 1) * max * 0.8;
        let p = v.p(x, (caso(i as i64, c, 8) - 0.5) * 16.0, 1.0 + caso(i as i64, c, 9) * 12.0);
        te.stella(p, (ph * PI).sin() * 5.4 * s, 5, 4);
    }
    te.chiudi(v.dietro(fine), &ORO, Some(ORO_B), 0, out);
    // la corona, calzata sul punto più alto: la testa di chi guida o il tetto
    let (d, n): (&'static [&'static str], f64) =
        if v.lontano() { (&["4.4", "333"], 1.0) } else { (&CORONA, if s > 0.85 { 1.0 } else { 0.7 }) };
    let x = Veste::Timbro { d, n, posto: Posto::Testa, su: 0.0, pal: ORO, bordo: ORO_B };
    v.addosso(x, t, v.sopra(), out);
}

/// Una folata: la coda dritta davanti, lunga `l`, che dietro si chiude a ricciolo di raggio `r`.
fn ricciolo(te: &mut Tela, v: &Vista, c: V3, l: f64, r: f64) {
    if r < 0.8 {
        return;
    }
    let s = v.s;
    let mut via = vec![(v.p(c[0] + l, c[1], c[2]), 0.4), (v.p(c[0] + l * 0.45, c[1], c[2] + 0.4), 0.16 * r * s)];
    for j in 0..=11 {
        let an = -PI / 2.0 - j as f64 / 11.0 * 6.6;
        let rr = r * (1.0 - j as f64 * 0.07);
        let w = 0.31 * r * (1.0 - j as f64 * 0.05);
        via.push((v.p(c[0] + an.cos() * rr, c[1], c[2] + r + an.sin() * rr), w * s));
    }
    te.nastro(&via, 2);
    te.nastro(&via.iter().map(|p| (p.0, p.1 * 0.45)).collect::<Vec<_>>(), 3);
}
