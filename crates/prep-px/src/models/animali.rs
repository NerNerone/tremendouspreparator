//! Skin a zampe, pinne e ali (`models2.js`).

use super::*;
use crate::js::to_i32;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "mucca" => mucca,
        "cavallo" => cavallo,
        "unicorno" => unicorno,
        "patrick" => patrick,
        "carletto" => carletto,
        "signorina" => signorina,
        "drago" => drago,
        "tartaruga" => tartaruga,
        "lumaca" => lumaca,
        "papera" => papera,
        "pesce" => pesce,
        "pinguino" => pinguino,
        "orsogufo" => orsogufo,
        _ => return None,
    })
}

const LE: Pal = p3(0xa8764a, 0x7a5030, 0x3e2716);
const WHT: Pal = Pal::one(EM | 0xffffff);
/// pilota con la tuta chiara, per chi cavalca un animale con la sella colorata
const PIL: u32 = 0xf4f6f8;

fn gait(ph: f64) -> (f64, f64) {
    let ph = modp(ph, 1.0);
    if ph < 0.45 {
        let u = ph / 0.45;
        return (0.55 - 1.15 * u, 0.1);
    }
    let u = (ph - 0.45) / 0.55;
    (-0.6 + 1.15 * u, sin(u * PI) * 1.4)
}

/// Una zampa: `amp` è l'ampiezza del passo (1 = falcata piena del cavallo).
fn leg(P: &mut Vec<Prim>, hip: V3, ph: f64, fore: bool, L: [f64; 4], amp: f64, LP: Pal, HP: Pal) {
    let [L1, L2, r1, r2] = L;
    let (th, kb) = gait(ph);
    let (th, kb) = (th * amp, kb * amp);
    let k = add(hip, [sin(th) * L1, 0.0, -cos(th) * L1]);
    let t2 = th + if fore { -kb } else { kb };
    let ft = add(k, [sin(t2) * L2, 0.0, -cos(t2) * L2]);
    P.push(cap(hip, k, r1, LP));
    P.push(cap(k, ft, r2, LP));
    P.push(e(add(ft, [0.3, 0.0, 0.4]), [r2 * 1.1, r2 * 1.05, r2 * 0.75], HP));
}

/// Quattro zampe: `L` = lunghezze e raggi di coscia e stinco, `amp` = ampiezza del passo.
fn four(P: &mut Vec<Prim>, q: f64, rear: [f64; 2], front: [f64; 2], w: f64, L: [f64; 4], amp: f64, LP: Pal, HP: Pal) {
    leg(P, [rear[0], w, rear[1]], q + 0.08, false, L, amp, LP, HP);
    leg(P, [front[0], w, front[1]], q + 0.58, true, L, amp, LP, HP);
    leg(P, [rear[0], -w, rear[1]], q, false, L, amp, LP, HP);
    leg(P, [front[0], -w, front[1]], q + 0.5, true, L, amp, LP, HP);
}

// —— mucca ——
const WHC: Pal = p3(0xffffff, 0xf1eee6, 0xc4bdae);
const PK: Pal = p3(0xffd3db, 0xf2a7b3, 0xc47a88);
const HF: Pal = p3(0x6a5a50, 0x3a3330, 0x1d1816);
const HN: Pal = p3(0xfff6dc, 0xe9dcc0, 0xb8a888);
const SPOTS: [[f64; 4]; 7] = [
    [6.0, -8.0, 3.0, 5.5],
    [-8.0, -7.5, -1.0, 6.0],
    [-3.0, 8.0, 4.0, 6.0],
    [10.0, 6.0, -3.0, 4.5],
    [-14.0, 0.0, 5.0, 5.0],
    [1.0, -9.0, -5.0, 4.0],
    [-12.0, -6.0, 6.0, 3.5],
];

fn mucca(C: u32, f: u32, v: u32) -> Vec<Prim> {
    // galoppo da gara: dietro sinistra, dietro destra, davanti sinistra, davanti destra, poi un
    // tratto in volo con le zampe raccolte. La schiena si raccoglie e si allunga (metà davanti e
    // metà dietro beccheggiano in opposizione), il corpo sale in volo e affonda all'appoggio; la
    // testa va giù e su col collo; mammelle, coda e orecchie volano dietro. Il corpo si disegna
    // fermo e poi si muove tutto insieme (con il pilota); gli zoccoli restano piantati a terra
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let a = q * TAU;
    let bob = 0.0;
    let body_t = [0.0, 0.0, 2.0 * (a - 0.15 * TAU).sin() - 0.3];
    let pitch = 0.08 * (a + 0.2 * TAU).sin();
    let flex = 0.08 * (a - 0.1 * TAU).cos();
    let body_r = rot_ypr(0.02 * a.sin(), pitch, 0.03 * a.sin());
    let rear_r = rot_ypr(0.02 * a.sin(), pitch + flex, 0.03 * a.sin());
    let front_r = rot_ypr(0.02 * a.sin(), pitch - flex, 0.03 * a.sin());
    let body_pv = [0.0, 0.0, 20.0];
    let mut P = vec![];
    P.push(e([0.0, 0.0, 22.0 + bob], [17.0, 9.0, 8.6], WHC).g(1).dec(|L, _| {
        SPOTS
            .iter()
            .any(|&[x, y, z, r]| (L[0] - x).powi(2) + (L[1] - y).powi(2) + (L[2] - z).powi(2) < r * r)
            .then_some(BK)
    }));
    // mammelle: dondolano in ritardo, di lato e in avanti
    let ud = P.len();
    P.push(e([-5.0, 0.0, 13.6 + bob], [3.6, 3.2, 2.4], PK).g(1));
    P.push(e([14.0, 0.0, 25.5 + bob], [6.5, 5.0, 6.0], WHC).g(1).ax(rot_y(-0.6)));
    let Hc = [21.5, 0.0, 28.5 + bob];
    let h0 = P.len();
    P.push(e(Hc, [6.2, 4.8, 5.2], WHC).g(2).dec(|L, _| (L[1] < -1.5 && L[0] < 1.5 && L[2] > -0.5).then_some(BK)));
    P.push(e(add(Hc, [5.0, 0.0, -3.0]), [3.4, 4.1, 3.0], PK).g(2).dec(|L, _| {
        (L[0] > 2.2 && abs(abs(L[1]) - 1.6) < 0.7 && abs(L[2]) < 0.9).then_some(p3(0xc47a88, 0x9a5a66, 0x6a3a44))
    }));
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hc, [2.6, 4.4 * sg, 1.6]), [1.0, 0.7, 1.2], BK));
        P.push(cap(add(Hc, [-2.0, 3.0 * sg, 4.0]), add(Hc, [-1.6, 5.2 * sg, 7.4]), 0.9, HN));
        // orecchie che sbatacchiano dopo la testa
        let fl = 0.9 * (a - 1.6 + if sg > 0.0 { 0.0 } else { 0.7 }).sin();
        P.push(cap(add(Hc, [-3.0, 4.4 * sg, 2.4]), add(Hc, [-3.6, 8.6 * sg, 3.0 + fl]), 1.2, WHC));
    }
    let h1 = P.len();
    if v & 1 == 0 {
        P.push(b([0.0, 0.0, 30.6 + bob], [5.0, 6.2, 1.0], Cp).g(4));
        rider(
            &mut P,
            Rider {
                hip: [-1.0, 0.0, 33.0 + bob],
                lean: 0.55,
                c: C,
                hands: Some(sym([15.0, 3.6, 35.5 + bob])),
                knees: Some(sym([5.0, 9.4, 28.0 + bob])),
                feet: sym([3.0, 9.8, 21.0 + bob]),
                ..Default::default()
            },
        );
    }
    // la testa annuisce due volte a passo, in ritardo; le mammelle oscillano dopo il corpo
    let head_r = rot_ypr(0.03 * (a - 0.8).sin(), 0.16 * (a - 0.35 * TAU).sin(), 0.0);
    let head_pv = [15.0, 0.0, 26.0];
    for p in &mut P[h0..h1] {
        muovi(p, head_r, head_pv, [0.0; 3]);
    }
    let ud_t = [-0.8 + 0.6 * (a - 1.8).sin(), -0.4 * (a - 1.2).sin(), -0.8 * (a - 1.0).sin()];
    muovi(&mut P[ud], AX, [0.0; 3], ud_t);
    // dietro i fianchi, davanti spalle, collo e testa, in mezzo sella e pilota
    let parte = |x: f64| {
        if x < -5.0 {
            rear_r
        } else if x > 6.0 {
            front_r
        } else {
            body_r
        }
    };
    for p in &mut P {
        let r = parte(p.c[0]);
        muovi(p, r, body_pv, body_t);
    }
    let corpo = |x: V3| muovi_pt(x, parte(x[0]), body_pv, body_t);
    if v & 1 == 0 {
        for sg in [-1.0, 1.0] {
            let hd = corpo(muovi_pt(add(Hc, [3.6, 4.6 * sg, -1.6]), head_r, head_pv, [0.0; 3]));
            P.push(cap(corpo([15.0, 3.6 * sg, 35.5]), hd, 0.35, LE));
        }
    }
    // coda che vola indietro e sbatte su e giù in ritardo
    let w = (a - 1.4).sin();
    // attaccata dentro la groppa (il corpo è un pezzo solo e si muove con `body_r`)
    let t0 = muovi_pt([-15.2, 0.0, 24.6], body_r, body_pv, body_t);
    let t1 = add(t0, [-4.6, -w * 0.8, -1.4 + 1.2 * w]);
    let t2 = add(t1, [-5.0, -w * 1.4, -2.4 + 2.6 * (a - 2.0).sin()]);
    P.push(cap(t0, t1, 0.8, WHC));
    P.push(cap(t1, t2, 0.7, WHC));
    P.push(e(t2, [1.5, 1.5, 2.0], BK));
    // zampe: galoppo a falcate lunghe, zoccoli fermi a terra; davanti il ginocchio va avanti,
    // dietro il garretto va indietro (le ossa non si allungano)
    for (hx, y, ph, fore, LP) in [
        (-11.0, 4.6, 0.0, false, WHC),
        (-11.0, -4.6, 0.9, false, WHC),
        (11.0, 4.6, 0.62, true, WHC),
        (11.0, -4.6, 0.52, true, WHC),
    ] {
        let hip = corpo([hx, y, 18.0]);
        let (fw, up) = passo(q + ph, 0.34, 20.0, 6.0);
        let ft = [hx + if fore { 3.0 } else { -1.0 } + fw, y, 1.2 + up];
        let k = ik(hip, ft, 9.6, 9.4, if fore { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] });
        P.push(cap(hip, k, 2.7, LP));
        P.push(cap(k, ft, 1.9, LP));
        P.push(e(add(ft, [0.3, 0.0, 0.4]), [1.9 * 1.1, 1.9 * 1.05, 1.9 * 0.75], HF));
    }
    P
}

// —— cavallo e unicorno ——
const RB: [Pal; 6] = [
    p3(0xff8a8a, 0xff5a5a, 0xb02a2a),
    p3(0xffd08a, 0xffb13b, 0xb06a10),
    p3(0xfff38a, 0xffe14d, 0xb0981a),
    p3(0x9af0b8, 0x4cd37b, 0x1f8a4a),
    p3(0x9ad0ff, 0x4aa8ff, 0x1a5aa8),
    p3(0xd0a8ff, 0xa36bff, 0x5a2ab0),
];

fn horse(BR: Pal, MN: Pal, uni: bool, C: u32, f: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let bob = -sin(q * TAU) * 1.6;
    let nb = sin(q * TAU + 0.7) * 1.4;
    let mut P = vec![];
    P.push(e([0.0, 0.0, 27.0 + bob], [15.0, 7.4, 7.6], BR).g(1));
    P.push(e([10.0, 0.0, 27.4 + bob], [7.0, 7.0, 8.0], BR).g(1));
    P.push(e([-10.0, 0.0, 28.0 + bob], [8.0, 7.6, 8.0], BR).g(1));
    let nk0 = [13.0, 0.0, 30.0 + bob];
    let nk1 = [20.0, 0.0, 40.0 + bob + nb];
    P.push(cap(nk0, nk1, 4.2, BR).g(1));
    let Hc = [24.5, 0.0, 40.5 + bob + nb];
    P.push(e(Hc, [6.6, 3.5, 3.4], BR).g(2).ax(axis([0.75, 0.0, -0.66], None)));
    P.push(
        e(
            add(Hc, [4.6, 0.0, -4.0]),
            [3.0, 2.9, 2.7],
            if uni {
                p3(0xffe6ee, 0xf2c8d6, 0xb08898)
            } else {
                p3(shade(BR.c[1], 1.1), shade(BR.c[1], 0.8), shade(BR.c[1], 0.5))
            },
        )
        .g(2),
    );
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hc, [-0.6, 3.1 * sg, 1.2]), [1.0, 0.6, 1.0], BK));
        P.push(cap(add(Hc, [-3.6, 1.6 * sg, 3.0]), add(Hc, [-4.0, 2.0 * sg, 7.0]), 0.9, BR));
    }
    for i in 0..6 {
        let u = i as f64 / 5.0;
        let p = add(nk0, mul(sub(nk1, nk0), u));
        let sw = sin(q * TAU + i as f64) * 1.2;
        P.push(
            e(add(p, [-2.6 - u * 0.5, 0.0, 3.6]), [2.2, 1.6, 2.4], if uni { RB[i] } else { MN })
                .ax(rot_y(-0.5 + sw * 0.2)),
        );
    }
    if uni {
        P.push(
            cap(add(Hc, [-1.6, 0.0, 3.4]), add(Hc, [2.4, 0.0, 10.0]), 0.9, YL)
                .dec(|L, _| (modp(L[0] * 2.0, 2.0) < 0.7).then_some(p3(0xfff8c8, 0xe0b84a, 0x8a6a1a))),
        );
    }
    four(
        &mut P,
        q,
        [-11.0, 23.0 + bob],
        [11.0, 23.0 + bob],
        4.4,
        [11.5, 11.5, 2.6, 1.6],
        1.0,
        BR,
        p3(0x4a3a30, 0x2a2220, 0x141010),
    );
    let tw = sin(q * TAU) * 1.5;
    for i in 0..5 {
        let u = i as f64 / 4.0;
        let p = [-17.0 - u * 7.0, 0.0, 30.0 + bob - u * 6.0 + sin(u * 2.0 + q * TAU) * 1.5];
        P.push(e(p, [2.6, 1.6 + u * 0.5, 1.8], if uni { RB[i] } else { MN }).ax(rot_y(0.5 + tw * 0.1)));
    }
    P.push(b([0.0, 0.0, 35.0 + bob], [5.0, 7.6, 0.9], Cp));
    P.push(b([1.0, 0.0, 36.0 + bob], [4.0, 4.0, 1.0], KB));
    rider(
        &mut P,
        Rider {
            hip: [0.0, 0.0, 37.0 + bob],
            lean: 0.6,
            c: C,
            hands: Some(sym([11.0, 2.6, 38.0 + bob])),
            knees: Some(sym([6.0, 7.6, 33.0 + bob])),
            feet: sym([3.0, 8.0, 27.0 + bob]),
            ..Default::default()
        },
    );
    for sg in [-1.0, 1.0] {
        P.push(cap([11.0, 2.6 * sg, 38.0 + bob], add(Hc, [4.5, 3.0 * sg, -3.0]), 0.35, LE));
    }
    P
}

fn cavallo(C: u32, f: u32, _: u32) -> Vec<Prim> {
    horse(p3(0xc08a58, 0x8a5a36, 0x4e3220), p3(0x3a2a22, 0x22160f, 0x100a06), false, C, f)
}

fn unicorno(C: u32, f: u32, _: u32) -> Vec<Prim> {
    horse(p3(0xffffff, 0xf4f0fa, 0xc8bcd8), RB[0], true, C, f)
}

// —— Patrick, la lepre ——
// lepre comune: pelo brizzolato (bruno, fulvo, grigio), petto e pancia chiari, orecchie lunghissime
// con la punta nera, zampe lunghe e magre
const FU: Pal = p3(0xbc9870, 0x8e6c4a, 0x4a3424);
const DK: Pal = p3(0x7c5e42, 0x5e4430, 0x34241a);
const LT: Pal = p3(0xdcc29a, 0xb8986e, 0x6a5038);
const GR: Pal = p3(0xc8bca8, 0x9a8e7a, 0x5a5244);
const CR: Pal = p3(0xf6eee0, 0xe2d6c2, 0xa8987e);

fn gz(L: V3) -> Option<Pal> {
    let n = to_i32(floor(L[0] * 1.5) * 73856093.0)
        ^ to_i32(floor(L[1] * 1.5) * 19349663.0)
        ^ to_i32(floor(L[2] * 1.5) * 83492791.0);
    let r = ((n as u32) % 997) as f64 / 997.0;
    if r < 0.16 {
        Some(DK)
    } else if r > 0.88 {
        Some(LT)
    } else if r > 0.8 {
        Some(GR)
    } else {
        None
    }
}

fn patrick(C: u32, f: u32, _: u32) -> Vec<Prim> {
    // salto della lepre: le zampe dietro spingono, il corpo si allunga e vola, atterrano prima le
    // zampe davanti (una dopo l'altra), poi la schiena si arcua e le zampe dietro passano avanti
    // alle davanti per il salto dopo. La testa resta quasi ferma, le orecchie seguono in ritardo
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let a = q * TAU;
    let mut P = vec![];
    // 1 = tutto allungato (in volo), 0 = raccolto con la schiena ad arco
    let ex = 0.5 + 0.5 * (a - 0.3 * TAU).cos();
    let fly = max(0.0, (a - 0.08 * TAU).sin());
    let zc = 16.0 + 4.5 * fly;
    let pitch = 0.16 * (a - 0.05 * TAU).cos();
    let d = 12.0 + 5.0 * ex;
    let (sp, cp) = pitch.sin_cos();
    let pv = [-1.0 - d / 2.0 * cp, 0.0, zc - d / 2.0 * sp];
    let ch = [-1.0 + d / 2.0 * cp, 0.0, zc + d / 2.0 * sp];
    let mid = add(mul(add(pv, ch), 0.5), [0.0, 0.0, 1.0 + 3.0 * (1.0 - ex)]);
    let ang = |p0: V3, p1: V3| -(p1[2] - p0[2]).atan2(p1[0] - p0[0]);
    let belly = |L: V3, _: &Hit| if L[2] < -3.0 { Some(CR) } else { gz(L) };
    P.push(e(pv, [9.0, 6.0, 7.8], FU).g(1).dec(belly).ax(rot_y(ang(pv, mid))));
    P.push(e(mid, [7.6, 5.4, 6.8], FU).g(1).dec(belly).ax(rot_y(0.5 * (ang(pv, mid) + ang(mid, ch)))));
    P.push(e(ch, [7.8, 5.0, 6.2], FU).g(1).dec(belly).ax(rot_y(ang(mid, ch))));
    // testa: segue il petto ma assorbe metà del su e giù
    let Hc = [ch[0] + 9.0, 0.0, 0.5 * (ch[2] + 6.5) + 0.5 * 22.5];
    P.push(cap(add(ch, [3.0, 0.0, 2.0]), add(Hc, [-3.0, 0.0, -1.0]), 3.6, FU).g(2).dec(|L, _| gz(L)));
    P.push(e(Hc, [7.2, 4.5, 5.0], FU).g(2).dec(|L, _| if L[2] < -2.4 && L[0] > -1.0 { Some(CR) } else { gz(L) }));
    P.push(e(add(Hc, [5.6, 0.0, -1.7]), [3.4, 2.9, 2.6], LT).g(2).dec(|L, _| (L[2] < -1.0).then_some(CR)));
    P.push(e(add(Hc, [8.7, 0.0, -0.9]), [0.9, 1.2, 0.8], p3(0x8a6458, 0x6a4a40, 0x3a2820)));
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hc, [2.0, 3.7 * sg, 1.5]), [2.3, 0.9, 2.1], p3(0xf0b84a, 0xc88a24, 0x6a4010)));
        P.push(e(add(Hc, [2.4, 4.35 * sg, 1.5]), [1.0, 0.4, 1.3], BK));
        P.push(e(add(Hc, [2.8, 4.5 * sg, 2.3]), [0.35, 0.25, 0.35], WHT));
        // orecchie: all'indietro in volo, su all'atterraggio; quella lontana un po' dopo
        let ea = 0.22 + 0.2 * (a - 1.3 - if sg > 0.0 { 0.4 } else { 0.0 }).sin();
        let e0 = add(Hc, [-2.4, 2.0 * sg, 3.6]);
        let e1 = add(e0, [-21.0 * ea.sin(), 4.6 * sg, 21.0 * ea.cos()]);
        let le = len(sub(e1, e0));
        P.push(cap_rz(e0, e1, 1.0, 3.0, FU).dec(move |L, _| {
            if L[0] > le / 2.0 - 4.2 {
                Some(BK)
            } else if L[2] > 0.7 {
                Some(GR)
            } else {
                gz(L)
            }
        }));
    }
    // coda a batuffolo: nera sopra, bianca sotto, sobbalza
    P.push(
        e(add(pv, [-8.6, 0.0, 3.4 + 1.2 * (a - 2.0).sin()]), [2.6, 2.6, 2.6], p3(0xffffff, 0xf0f0f0, 0xc0c0c0))
            .dec(|L, _| (L[2] > 0.6).then_some(p3(0x3a3430, 0x26221e, 0x121010))),
    );
    // dove sta un piede: appoggiato da `q0` per `sd` del giro (trascinato indietro dal suolo che
    // scorre), poi in aria ad arco fino al prossimo appoggio. Ritorna (punta, quanto ha spinto 0..1, in aria)
    let v = 26.0;
    // `tardi`: in aria il piede resta indietro (dietro, allungate in volo) o va subito avanti
    // (davanti, che cercano terra)
    let piede = |q0: f64, sd: f64, xl: f64, h: f64, tardi: bool| -> (V3, f64, bool) {
        let dq = modp(q - q0, 1.0);
        if dq < sd {
            ([xl - v * dq, 0.0, 0.0], dq / sd, false)
        } else {
            let t = (dq - sd) / (1.0 - sd);
            let lv = xl - v * sd;
            let u = if tardi { ((t - 0.4) / 0.6).clamp(0.0, 1.0) } else { (t / 0.7).clamp(0.0, 1.0) };
            let s = u * u * (3.0 - 2.0 * u);
            let back = if tardi { 4.0 * (PI * (t / 0.5).min(1.0)).sin() } else { 0.0 };
            ([lv + (xl - lv) * s - back, 0.0, h * (PI * t).sin()], 1.0, true)
        }
    };
    let FD = p3(shade(FU.c[0], 0.9), shade(FU.c[1], 0.84), FU.c[2]);
    for (sg, LP, dl) in [(1.0, FD, 0.0), (-1.0, FU, 0.05)] {
        // dietro: anca → ginocchio avanti → garretto → piede lungo che si stacca dal tallone
        let hip = add(pv, [-1.5, 4.2 * sg, -2.5]);
        let (t0, pr_, air) = piede(0.8 + dl, 0.3, -5.0, 5.0, true);
        let toe = [t0[0] + 3.0, 4.6 * sg, t0[2] + 0.6];
        let fa = if air { 0.7 } else { 0.2 + 0.9 * pr_ };
        let ank = add(toe, [-8.2 * fa.cos(), 0.0, 8.2 * fa.sin()]);
        let kn = ik(hip, ank, 8.6, 8.8, [1.0, 0.0, 0.2]);
        P.push(cap(hip, kn, 2.8, LP).dec(|L, _| gz(L)));
        P.push(cap(kn, ank, 1.4, LP));
        P.push(cap_rz(ank, toe, 1.15, 0.9, LP).dec(|L, _| (L[2] < -0.3).then_some(LT)));
        // davanti: spalla → gomito indietro → zampina; atterrano una dopo l'altra
        let sh = add(ch, [3.0, 2.8 * sg, -3.0]);
        let (pw, _, _) = piede(0.45 + dl * 1.4, 0.24, 14.0, 4.0, false);
        let pw = [pw[0], 3.0 * sg, pw[2] + 0.9];
        let el = ik(sh, pw, 7.8, 8.0, [-1.0, 0.0, 0.1]);
        P.push(cap(sh, el, 1.3, LP));
        P.push(cap(el, pw, 1.0, LP));
        P.push(e(add(pw, [0.8, 0.0, 0.0]), [1.6, 1.2, 0.9], LT));
    }
    // fazzoletto al collo che sventola
    P.push(e(add(Hc, [-4.8, 0.0, -3.2]), [2.2, 5.0, 4.4], Cp).g(3));
    let fl = (a - 1.0).sin();
    P.push(cap_rz(add(Hc, [-5.0, -3.4, -3.2]), add(Hc, [-13.0, -6.0, -1.0 + fl * 2.0]), 1.3, 0.5, Cp));
    // sella e pilota: il pilota assorbe il salto con le ginocchia (si alza sulle staffe in volo)
    let zt = mid[2] + 6.6;
    P.push(e([mid[0], 0.0, zt], [6.4, 6.8, 1.8], Cp).g(4).ax(rot_y(0.5 * (ang(pv, mid) + ang(mid, ch)))));
    P.push(e([mid[0] - 5.6, 0.0, zt + 1.6], [1.4, 5.2, 2.2], Cp).g(4));
    let rz = zt + 2.6 + 1.2 * fly;
    rider(
        &mut P,
        Rider {
            hip: [mid[0] - 1.0, 0.0, rz],
            lean: 0.55 + 0.12 * (1.0 - ex),
            c: PIL,
            hands: Some(sym([ch[0] + 6.5, 3.0, Hc[2] - 3.0])),
            knees: Some(sym([mid[0] + 4.0, 8.2, rz - 4.0])),
            feet: sym([mid[0] + 2.0, 8.6, zt - 7.5]),
            ..Default::default()
        },
    );
    P
}

/// «Stile Carletto»: il proprio pilota sceso dal mezzo, con la tuta (e poi gli abiti
/// dell'armadietto), che corre a scatto pieno come Carletto. Il colore del mezzo è la riga sulla
/// tuta.
fn carletto(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let mut P = vec![];
    pilota::di_corsa(&mut P, f as f64 / 8.0, C, &pilota::Pilota::default());
    P
}

/// La Signorina: cammina a ponte, a quattro zampe, come nei film horror.
fn signorina(C: u32, f: u32, _: u32) -> Vec<Prim> {
    // cammina a ponte, pancia in su, come un ragno: va avanti a coppie in diagonale (mano destra
    // con piede sinistro), il corpo sale e scende a ogni appoggio, rolla verso le zampe a terra e
    // torce spalle contro fianchi; testa, capelli e gonna seguono in ritardo
    let Cp = pal(C);
    let a = f as f64 / 8.0 * TAU;
    let mut P = vec![];
    const SK: Pal = p3(0xf6f2ee, 0xd6cfca, 0x8c827c);
    const HR: Pal = p3(0x3a3a44, 0x16161c, 0x060608);
    const SKR: Pal = p3(0x4a5a7a, 0x26324a, 0x121a28);
    const PLI: Pal = p3(0x26324a, 0x121a28, 0x080c14);
    const ORL: Pal = p3(0x6a7a9a, 0x3a4866, 0x1a2234);
    const SO: Pal = p3(0xffffff, 0xe6e8ee, 0x9aa0aa);
    let z0 = 17.0;
    let bob = -0.7 * (2.0 * a).cos();
    let rl = 0.08 * a.sin();
    let tw = 0.14 * a.sin();
    // dal corpo fermo al corpo che si muove (torsione lungo x, rollio, su e giù)
    let tf = move |p: V3| -> V3 {
        let (x, y, z) = (p[0], p[1], p[2] - z0);
        let (sy, cy_) = (tw * x / 7.0).sin_cos();
        let (x1, y1) = (x * cy_ - y * sy, x * sy + y * cy_);
        let (sr, cr) = rl.sin_cos();
        [x1, y1 * cr - z * sr, z0 + bob + y1 * sr + z * cr]
    };
    let hip = tf([-7.0, 0.0, z0 + 1.0]);
    let waist = tf([-2.0, 0.0, z0 + 0.6]);
    let sh = tf([7.0, 0.0, z0]);
    // gonna tutt'uno coi fianchi: il bacino è vestito di gonna e da lì la stoffa ricade a terra
    // aprendosi a campana; l'orlo dondola in ritardo sul passo
    P.push(cap(hip, waist, 4.5, SKR).g(2).dec(|L, _| (modp(atan2(L[1], L[0]) * 14.0 / TAU, 1.0) < 0.3).then_some(PLI)));
    P.push(cap(waist, sh, 4.2, WT).g(1));
    let sw = 0.9 * (a - 1.2).sin();
    let top = add(hip, [0.6, 0.0, -0.4]);
    let skirt = [[-7.2 + sw, -8.6], [7.0 + sw, -8.6], [4.2, 0.0], [-4.2, 0.0]];
    for r in [0.0, PI / 4.0] {
        // nei prismi la decorazione riceve il punto nel mondo: pieghe e orlo misurati dalla vita
        P.push(pr(&skirt, 7.2, SKR, PrOpt { top: Some(4.2), ax: Some(rot_z(r)), pc: top, ..PO }).g(2).dec(
            move |L, _| {
                if L[2] < top[2] - 7.0 {
                    Some(ORL)
                } else {
                    (modp(atan2(L[1] - top[1], L[0] - top[0]) * 14.0 / TAU, 1.0) < 0.3).then_some(PLI)
                }
            },
        ));
    }
    // colletto alla marinara e fiocco
    P.push(
        e(tf([7.0, 0.0, z0 + 2.8]), [3.4, 6.4, 1.6], Cp).g(3).dec(|L, _| (abs(abs(L[1]) - 5.0) < 0.55).then_some(WT)),
    );
    P.push(e(tf([10.0, 0.0, z0 + 3.4]), [1.4, 2.0, 1.0], p3(0xff8a80, 0xe53935, 0x902020)));
    // testa capovolta che penzola: dondola di lato e annuisce dopo il corpo
    let lag = a - 0.9;
    let Hc = add(tf([13.5, 0.0, z0 - 5.0]), [0.0, 1.3 * lag.sin(), 0.5 * (2.0 * lag).cos()]);
    P.push(cap(tf([10.0, 0.0, z0 - 1.0]), Hc, 1.7, SK));
    P.push(e(Hc, [3.8, 3.5, 4.2], SK).g(4));
    P.push(e(add(Hc, [3.0, -1.9, -1.0]), [0.7, 0.9, 1.1], WHT));
    P.push(e(add(Hc, [3.6, -1.9, -1.0]), [0.35, 0.5, 0.55], Pal::one(EM | 0x0a0a0a)));
    for i in 0..10 {
        if i == 3 || i == 4 {
            continue;
        }
        let y = -4.2 + i as f64 * 0.9;
        let hs = (a - 1.6 + i as f64 * 0.3).sin() * 1.4;
        P.push(
            cap(
                add(Hc, [-0.6, y * 0.8, 2.0]),
                [Hc[0] + 1.5 + hs + (i % 3) as f64 * 0.8, y * 1.05 + Hc[1] * 0.6, 0.8],
                0.85,
                HR,
            )
            .g(5),
        );
    }
    // arti a due ossa che non si allungano: gomiti e ginocchia alti e in fuori, mani e piedi
    // fermi a terra mentre il corpo passa sopra
    for sg in [1.0, -1.0] {
        let ph = if sg > 0.0 { 0.0 } else { 0.5 };
        // braccio
        let (fw, up) = passo(a / TAU + ph, 0.6, 5.0, 3.0);
        let s0 = tf([7.0, 4.4 * sg, z0 - 1.0]);
        let hd = [16.0 + fw, 13.0 * sg, 0.9 + up];
        let el = ik(s0, hd, 13.0, 24.0, [0.2, 0.4 * sg, 1.0]);
        P.push(cap(s0, el, 1.4, SK));
        P.push(cap(el, hd, 1.2, SK));
        P.push(e(add(hd, [0.6, 0.0, 0.1]), [1.4, 1.4, 0.8], SK));
        // gamba (in diagonale col braccio dell'altro lato)
        let (fw, up) = passo(a / TAU + ph + 0.5, 0.6, 5.0, 3.0);
        let h0 = add(hip, rot3(tf, [0.0, 4.0 * sg, -1.0]));
        let ft = [-10.0 + fw, 12.5 * sg, 0.9 + up];
        let kn = ik(h0, ft, 13.5, 25.0, [-0.2, 0.4 * sg, 1.0]);
        let lo = add(kn, mul(sub(ft, kn), 0.45));
        P.push(cap(h0, kn, 1.9, SK));
        P.push(cap(kn, lo, 1.6, SK));
        P.push(cap(lo, ft, 1.6, SO));
        P.push(e(add(ft, [1.2, 0.0, 0.1]), [2.3, 1.5, 1.1], BK));
    }
    // sella con maniglia: ci si monta come su un cavallo
    const SA: Pal = p3(0xa06a40, 0x7a4a2a, 0x3e2414);
    P.push(b(tf([-1.5, 0.0, z0 + 5.6]), [5.0, 5.6, 1.0], SA));
    P.push(cap(tf([3.0, 0.0, z0 + 6.0]), tf([4.0, 0.0, z0 + 9.4]), 0.8, SA));
    P.push(e(tf([4.2, 0.0, z0 + 9.8]), [1.3, 1.3, 1.0], SA));
    for sg in [-1.0, 1.0] {
        P.push(cap(tf([-1.5, 5.4 * sg, z0 + 5.4]), tf([-1.0, 6.4 * sg, z0 - 1.5]), 0.35, KB));
        P.push(b(tf([-1.0, 6.6 * sg, z0 - 2.2]), [1.4, 0.4, 0.9], CH));
    }
    rider(
        &mut P,
        Rider {
            hip: tf([-2.0, 0.0, z0 + 8.0]),
            lean: 0.4,
            c: PIL,
            hands: Some([tf([4.2, -1.6, z0 + 10.0]), tf([4.2, 1.6, z0 + 10.0])]),
            knees: Some([tf([3.0, -7.6, z0 + 4.8]), tf([3.0, 7.6, z0 + 4.8])]),
            feet: [tf([-0.5, -7.4, z0 - 1.6]), tf([-0.5, 7.4, z0 - 1.6])],
            ..Default::default()
        },
    );
    P
}

/// Spostamento `d` dato nel corpo fermo, girato come il corpo che si muove (`tf` senza traslazione).
fn rot3(tf: impl Fn(V3) -> V3, d: V3) -> V3 {
    sub(tf(add([0.0, 0.0, 17.0], d)), tf([0.0, 0.0, 17.0]))
}

/// Drago-lucertola: corpo basso e lungo che serpeggia, zampe divaricate a passo incrociato, muso
/// piatto, coda lunghissima.
fn drago(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal_k(C, 1.3, 0.55);
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const BEL: Pal = p3(0xfff3c8, 0xe8d29a, 0xb09a60);
    const HN2: Pal = p3(0xfff6dc, 0xe9dcc0, 0x9a8a68);
    const CL: Pal = p3(0x4a4a52, 0x2a2a30, 0x101014);
    let WG = pal_k(shade(C, 1.3), 1.15, 0.82);
    // sguscia: il corpo fa un'onda larga, le zampe fanno passi brevi
    let wig = move |x: f64| sin(x * 0.09 - q * TAU) * 4.2;
    let scl = move |L: V3, _: &Hit| -> Option<Pal> {
        if L[2] < -2.2 {
            Some(if modp(L[0], 3.0) < 0.6 { p3(0xe8d29a, 0xc9b070, 0x8a7040) } else { BEL })
        } else {
            (modp(L[0] * 0.7 + L[1] * 0.7, 3.4) < 0.55).then_some(sh3(C, 1.05, 0.78, 0.5))
        }
    };
    for i in 0..6 {
        let x = -14.0 + i as f64 * 5.6;
        P.push(e([x, wig(x), 11.0], [5.4, 7.0 - abs(i as f64 - 2.5) * 0.4, 5.4], Cp).g(1).dec(scl));
    }
    for i in 0..8 {
        let x = -12.0 + i as f64 * 3.6;
        if abs(x - 8.0) < 5.0 {
            continue; // sotto la sella
        }
        P.push(
            e([x, wig(x), 16.4 - abs(i as f64 - 3.5) * 0.2], [1.0, 0.6, 1.8 + (i & 1) as f64 * 0.6], HN2)
                .ax(rot_y(-0.5)),
        );
    }
    let nx = 18.0;
    let nk = [nx + 4.0, wig(nx + 4.0), 13.4];
    let Hc = [nx + 11.0, wig(nx + 11.0) * 1.3, 14.4];
    P.push(cap([nx - 2.0, wig(nx), 11.4], nk, 4.2, Cp).g(1).dec(scl));
    P.push(cap(nk, Hc, 3.6, Cp).g(1));
    P.push(e(Hc, [5.6, 4.4, 3.2], Cp).g(2));
    P.push(e(add(Hc, [6.0, 0.0, -0.6]), [5.0, 3.0, 2.0], Cp).g(2));
    P.push(e(add(Hc, [5.4, 0.0, -2.4]), [5.0, 2.8, 1.0], BEL).g(2).ax(rot_y(if f % 4 >= 2 { -0.25 } else { 0.0 })));
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hc, [1.6, 3.4 * sg, 1.6]), [1.5, 0.7, 1.0], p3(EM | 0xfff6a0, EM | 0xffd54a, EM | 0xc98a1a)));
        P.push(e(add(Hc, [1.9, 3.8 * sg, 1.6]), [0.4, 0.3, 0.9], BK));
        P.push(cap(add(Hc, [-2.6, 2.4 * sg, 2.4]), add(Hc, [-8.0, 3.4 * sg, 4.6]), 0.8, HN2));
        P.push(e(add(Hc, [10.4, sg, -0.2]), [0.5, 0.4, 0.4], BK));
    }
    if f % 4 >= 2 {
        for i in 0..5 {
            let i_ = i as f64;
            P.push(e(
                add(Hc, [12.0 + i_ * 4.2, 0.0, -1.4 + i_ * 0.2]),
                [1.8 + i_ * 0.9, 1.4 + i_ * 0.8, 1.4 + i_ * 0.7],
                if i < 1 { p3(EM | 0xffffff, EM | 0xfff6b0, EM | 0xffd54a) } else { FL },
            ));
        }
    }
    // zampe da lucertola: la coscia esce di lato, il ginocchio sta in alto e in fuori, il piede a terra
    let legL = |P: &mut Vec<Prim>, x0: f64, sg: f64, ph: f64, fore: bool| {
        let a = modp(ph, 1.0) * TAU;
        let sw = cos(a) * 2.8;
        let up = max(0.0, sin(a)) * 2.0;
        let hip = [x0, wig(x0) + 5.4 * sg, 10.0];
        let kn = [x0 + sw * 0.5 + if fore { 2.0 } else { -2.0 }, 12.5 * sg, 13.0 + up * 0.4];
        let ft = [x0 + sw + if fore { 4.0 } else { -1.0 }, 13.6 * sg, 1.2 + up];
        P.push(cap(hip, kn, 2.4, Cp).dec(scl));
        P.push(cap(kn, ft, 1.9, Cp));
        for d in [-1.4, 0.0, 1.4] {
            P.push(cap(ft, add(ft, [3.0, d * sg + d, -0.6]), 0.5, CL));
        }
        P.push(e(ft, [2.2, 1.8, 1.1], Cp));
    };
    legL(&mut P, 13.0, 1.0, q, true);
    legL(&mut P, -12.0, 1.0, q + 0.5, false);
    legL(&mut P, 13.0, -1.0, q + 0.5, true);
    legL(&mut P, -12.0, -1.0, q, false);
    let mut tp = [-17.0, wig(-17.0), 11.0];
    for i in 1..=7 {
        let u = i as f64 / 7.0;
        let x = -17.0 - 30.0 * u;
        let np = [x, wig(x) * (1.0 + 2.2 * u), 10.0 - 6.0 * u + sin(u * 3.0) * 1.2];
        P.push(cap(tp, np, 4.4 - u * 3.6, Cp).g(1).dec(scl));
        tp = np;
    }
    P.push(pr(
        &[[tp[0] + 1.0, tp[2] - 2.4], [tp[0] - 5.0, tp[2]], [tp[0] + 1.0, tp[2] + 2.4], [tp[0] + 3.0, tp[2]]],
        0.5,
        HN2,
        PrOpt { y: tp[1], ..PO },
    ));
    // ali da drago a metà schiena, dietro il pilota (che siede alla base del collo): braccio,
    // polso e tre dita che reggono la membrana attaccata al fianco; non entrano mai nelle gambe
    let flap = 0.7 + sin(q * TAU) * 0.5;
    let (sa, ca) = flap.sin_cos();
    for sg in [-1.0, 1.0] {
        let sh0 = [1.0, wig(1.0) + 4.4 * sg, 15.4];
        // nel piano dell'ala: x lungo il corpo, r verso la punta
        let wp = |x: f64, r: f64| add(sh0, [x, sg * r * ca, r * sa]);
        let m: M3 = [[1.0, 0.0, 0.0], [0.0, -sg * sa, ca], [0.0, sg * ca, sa]];
        let o = PrOpt { ax: Some(m), pc: sh0, ..PO };
        let (el, wr) = ([2.0, 7.5], [-0.5, 15.0]);
        let tips = [[-5.0, 20.5], [-11.0, 17.0], [-13.0, 9.5]];
        P.push(pr(&[wr, tips[0], tips[1]], 0.25, WG, o));
        P.push(pr(&[wr, tips[1], tips[2]], 0.25, WG, o));
        P.push(pr(&[[0.0, 0.0], el, wr, tips[2], [-9.0, 1.5]], 0.25, WG, o));
        P.push(cap(wp(0.0, 0.0), wp(el[0], el[1]), 1.4, Cp));
        P.push(cap(wp(el[0], el[1]), wp(wr[0], wr[1]), 1.1, Cp));
        for t in tips {
            P.push(cap(wp(wr[0], wr[1]), wp(t[0], t[1]), 0.55, Cp));
        }
        P.push(cap(wp(wr[0], wr[1]), wp(wr[0] + 1.8, wr[1] + 1.4), 0.5, CL));
    }
    let rx = 8.0;
    let ry = wig(rx);
    P.push(b([rx, ry, 17.2], [4.6, 6.0, 0.9], p3(0x7a5030, 0x5a3820, 0x2a1a10)));
    rider(
        &mut P,
        Rider {
            hip: [rx, ry, 19.4],
            lean: 0.5,
            c: PIL,
            hands: Some([[rx + 8.6, ry - 3.0, 20.6], [rx + 8.6, ry + 3.0, 20.6]]),
            knees: Some([[rx + 5.4, ry - 8.4, 15.8], [rx + 5.4, ry + 8.4, 15.8]]),
            feet: [[rx + 3.6, ry - 9.0, 11.0], [rx + 3.6, ry + 9.0, 11.0]],
            ..Default::default()
        },
    );
    P
}

const POLV: Pal = p3(0xe8dcc8, 0xc9b79a, 0x8a7a60);

fn tartaruga(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const SKG: Pal = p3(0xb8e08a, 0x7fb069, 0x3f6a2a);
    P.push(e([0.0, 0.0, 12.0], [16.0, 13.0, 9.5], Cp).g(1).cut(|L, _| L[2] < -4.5).dec(move |L, _| {
        let a = atan2(L[1], L[0]);
        let r = hypot(L[0], L[1]);
        ((abs(modp(a * 6.0 / PI, 2.0) - 1.0) < 0.12 && r > 5.0) || abs(r - 6.0) < 0.7).then_some(sh3(C, 0.7, 0.55, 0.4))
    }));
    // il piastrone: ovale come il guscio (il rettangolo usciva dai fianchi)
    P.push(e([0.0, 0.0, 7.2], [15.0, 12.0, 1.3], p3(0xf0e2a8, 0xd8c27a, 0x9a8a4a)));
    P.push(e([19.0, 0.0, 11.0], [5.0, 4.0, 3.6], SKG).g(2));
    P.push(e([22.0, -3.0, 12.5], [1.0, 0.6, 1.0], BK));
    P.push(
        e([18.0, 0.0, 13.6], [3.0, 4.3, 1.0], p3(0x6a7080, 0x3a404b, 0x1a1e26))
            .dec(|L, _| (abs(abs(L[1]) - 2.2) < 1.0 && L[0] > 0.0).then_some(p3(0xd8f4ff, 0x8fc6f3, 0x3a7ab0))),
    );
    for i in 0..4 {
        let sx = if i < 2 { 1.0 } else { -1.0 };
        let sg = if i % 2 == 1 { 1.0 } else { -1.0 };
        let a = q * TAU * 2.0 + if sx * sg > 0.0 { 0.0 } else { PI };
        P.push(
            e([11.0 * sx + sin(a) * 3.5, 11.5 * sg, 4.5 + max(0.0, cos(a)) * 2.0], [4.4, 3.0, 2.4], SKG)
                .ax(rot_y(sin(a) * 0.5)),
        );
    }
    P.push(e([-16.0, 0.0, 9.0], [3.0, 2.0, 1.6], SKG));
    for i in 0..3 {
        let k_ = modp(q * 2.0 + i as f64 / 3.0, 1.0);
        P.push(e(
            [-18.0 - k_ * 12.0, -4.0 + i as f64 * 4.0, 1.0 + k_ * 3.0],
            [1.4 + k_ * 1.6, 1.4 + k_ * 1.6, 1.0 + k_],
            POLV,
        ));
    }
    rider(
        &mut P,
        Rider {
            hip: [-3.0, 0.0, 22.0],
            lean: 0.45,
            c: PIL,
            hands: Some(sym([10.0, 3.0, 23.0])),
            knees: Some(sym([3.0, 8.6, 19.0])),
            feet: sym([1.0, 9.4, 13.0]),
            ..Default::default()
        },
    );
    P
}

/// Lumaca: piede che ondeggia, collo alzato, occhi sulle antenne, guscio a spirale logaritmica col
/// colore del profilo.
fn lumaca(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const SL: Pal = p3(0xf4f0c8, 0xd6cf96, 0x8f8a52);
    const SLD: Pal = p3(0xe6dca8, 0xbfb47a, 0x7a7040);
    let SH = pal_k(C, 1.3, 0.55);
    let RID = sh3(C, 1.5, 1.2, 0.75);
    // il piede: un corpo solo, liscio, che si assottiglia verso la coda; l'onda che lo fa
    // avanzare è una fascia più chiara che scorre (prima erano nove palline in fila)
    let onda = q;
    P.push(
        e([-2.0, 0.0, 3.4], [20.0, 6.0, 3.3], SL)
            .g(1)
            .cut(|L, _| L[0] < -8.0 && abs(L[1]) > 6.0 * (1.0 + (L[0] + 8.0) / 24.0))
            .dec(move |L, _| {
                if L[2] > 1.6 && L[1] < -1.0 && L[1] > -3.0 {
                    return Some(p3(0xffffff, 0xf8f6e4, 0xd6cf96));
                }
                (modp(L[0] / 9.0 - onda * 2.0, 1.0) < 0.22).then_some(SLD)
            }),
    );
    let nod = sin(q * TAU) * 0.8;
    P.push(cap([15.0, 0.0, 4.5], [21.0, 0.0, 12.0 + nod], 3.8, SL).g(1));
    let Hc = [22.5, 0.0, 14.0 + nod];
    P.push(e(Hc, [4.4, 4.4, 4.0], SL).g(2).dec(|L, _| {
        (L[0] > 3.0 && L[2] < -0.6 && L[2] > -1.6 && abs(L[1]) < 2.0).then_some(p3(0x8f8a52, 0x6a6638, 0x4a4626))
    }));
    for sg in [-1.0, 1.0] {
        let sw = sin(q * TAU + sg) * 1.2;
        let tip = add(Hc, [3.0 + sw * 0.4, 3.0 * sg, 10.0 + sw]);
        P.push(cap(add(Hc, [1.0, 1.6 * sg, 2.6]), tip, 0.7, SL));
        P.push(e(tip, [1.8, 1.8, 1.8], p3(0xffffff, 0xeef0f2, 0x9aa0aa)));
        P.push(e(add(tip, [1.4, 0.0, 0.2]), [0.6, 0.8, 0.9], BK));
        P.push(cap(add(Hc, [3.6, 2.0 * sg, -1.4]), add(Hc, [6.4, 3.0 * sg, -1.8]), 0.5, SL));
    }
    P.push(e([-3.0, 0.0, 16.5], [12.5, 7.2, 12.5], SH).g(3).dec(move |L, h| {
        let r = hypot(L[0], L[2]);
        let th = atan2(L[2], L[0]);
        if abs(h.n[1]) > 0.45 {
            if r < 1.6 {
                return Some(KB);
            }
            let k = modp(((r / 12.5).ln() / 0.22 - th) / TAU, 1.0);
            return if k < 0.14 { Some(RID) } else { (k > 0.9).then_some(sh3(C, 1.1, 0.8, 0.45)) };
        }
        (modp(th * 4.0 + 1.0, 1.0) < 0.08).then_some(RID)
    }));
    P.push(e([7.5, 0.0, 8.6], [3.0, 6.2, 3.0], p3(0xfff6dc, 0xe9dcc0, 0xb8a888)));
    for i in 0..4 {
        let k_ = modp(q + i as f64 / 4.0, 1.0);
        P.push(e([-26.0 - k_ * 14.0, 0.0, 0.3], [2.6, 4.0 - k_ * 2.0, 0.3], p3(0xf4fbff, 0xd0e8f4, 0x8aa8b8)));
    }
    rider(
        &mut P,
        Rider {
            hip: [-3.0, 0.0, 31.0],
            lean: 0.4,
            c: PIL,
            hands: Some(sym([7.0, 3.0, 31.0])),
            knees: Some(sym([3.0, 7.4, 27.5])),
            feet: sym([1.0, 8.2, 22.0]),
            ..Default::default()
        },
    );
    P
}

fn papera(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let q = f as f64 / 8.0;
    let bob = sin(q * TAU) * 1.2;
    let rk = sin(q * TAU) * 0.08;
    let mut P = vec![];
    const Y: Pal = p3(0xfff3a0, 0xffd54a, 0xc99a1a);
    const AL: Pal = p3(0xfff0a0, 0xf2c230, 0xb08a10);
    P.push(e([0.0, 0.0, 2.0], [21.0, 15.0, 1.4], p3(0xe0f6ff, 0x8fd0f2, 0x3a8cc0)));
    for i in 0..6 {
        let k_ = modp(q * 2.0 + i as f64 / 6.0, 1.0);
        let a = i as f64 * 1.05;
        P.push(e(
            [-14.0 - k_ * 6.0 + cos(a) * 4.0, sin(a) * 12.0, 3.0 + sin(k_ * PI) * 6.0],
            [1.0, 1.0, 1.0],
            p3(0xffffff, 0xd8f4ff, 0x8fd0f2),
        ));
    }
    P.push(e([0.0, 0.0, 11.0 + bob], [15.0, 11.0, 9.0], Y).g(1).cut(|L, _| L[2] < -6.5).ax(rot_y(rk)));
    P.push(e([-13.0, 0.0, 17.0 + bob], [4.0, 5.0, 4.0], Y).g(1).ax(rot_y(-0.8)));
    P.push(e([-1.0, -10.6, 13.0 + bob], [8.0, 1.4, 4.6], AL).g(1));
    P.push(e([-1.0, 10.6, 13.0 + bob], [8.0, 1.4, 4.6], AL).g(1));
    P.push(e([12.0, 0.0, 24.0 + bob], [7.0, 6.6, 7.0], Y).g(2));
    P.push(e([19.4, 0.0, 22.0 + bob], [4.0, 3.0, 1.5], OR));
    P.push(e([15.5, -5.4, 26.0 + bob], [1.5, 0.8, 1.7], BK));
    P.push(e([16.0, -6.0, 26.8 + bob], [0.5, 0.3, 0.5], WHT));
    P.push(e([15.5, 5.4, 26.0 + bob], [1.5, 0.8, 1.7], BK));
    rider(
        &mut P,
        Rider {
            hip: [-5.0, 0.0, 20.0 + bob],
            lean: 0.3,
            c: C,
            hands: Some(sym([5.0, 4.0, 22.0 + bob])),
            knees: Some(sym([0.0, 9.0, 17.0 + bob])),
            feet: sym([-2.0, 10.0, 12.0 + bob]),
            ..Default::default()
        },
    );
    P
}

fn pesce(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let bob = sin(q * TAU) * 1.6;
    let z = 17.0 + bob;
    let mut P = vec![];
    const SV: Pal = p3(0xeef6ff, 0xa8c4e0, 0x4f6a8a);
    const FN: Pal = p3(0xe8faff, 0x9fd8f2, 0x4a8ab8);
    const OC: Pal = p3(0xffffff, 0xe9ecf0, 0x9aa0aa);
    P.push(e([0.0, 0.0, z], [20.0, 5.0, 6.0], SV).g(1).dec(move |L, _| {
        if L[2] > 2.4 {
            Some(Cp)
        } else if L[2] < -2.6 {
            Some(WT)
        } else {
            (modp(L[0] * 0.8 + abs(L[2]) * 0.6, 2.4) < 0.35).then_some(p3(0xc8dcf0, 0x8aa8c8, 0x4a6a8a))
        }
    }));
    P.push(e([16.0, 0.0, z], [6.4, 4.4, 5.0], SV).g(1).dec(move |L, _| (L[2] > 2.0).then_some(Cp)));
    P.push(e([18.4, -3.8, z + 1.2], [1.8, 0.8, 1.8], OC));
    P.push(e([19.2, -4.3, z + 1.2], [0.9, 0.4, 1.0], BK));
    P.push(e([18.4, 3.8, z + 1.2], [1.8, 0.8, 1.8], OC));
    let flap = 0.25 + sin(q * TAU) * 0.45;
    for sg in [-1.0, 1.0] {
        P.push(
            e([4.0, 13.0 * sg, z + 3.0 + sin(flap) * 5.0], [9.0, 11.0, 0.6], FN).ax(rot_x(flap * sg)).dec(|L, _| {
                (modp(atan2(L[1], L[0] + 9.0) * 9.0, 1.0) < 0.2).then_some(p3(0xb8e4f8, 0x6ab0d8, 0x2a6a98))
            }),
        );
    }
    let beat = sin(q * TAU * 2.0) * 0.5;
    P.push(e([-22.0, 0.0, z + 4.0], [6.4, 0.6, 2.6], FN).ax(mat(rot_y(0.6), rot_z(beat))));
    P.push(e([-22.0, 0.0, z - 4.0], [6.4, 0.6, 2.6], FN).ax(mat(rot_y(-0.6), rot_z(beat))));
    P.push(pr(&[[-6.0, z + 5.0], [4.0, z + 5.0], [-4.0, z + 10.0], [-8.0, z + 9.0]], 0.5, FN, PO));
    for i in 0..5 {
        let k_ = modp(q + i as f64 / 5.0, 1.0);
        P.push(e(
            [-26.0 - k_ * 16.0, sin(i as f64 * 2.0) * 4.0, z - 6.0 - k_ * 8.0],
            [1.1, 1.1, 1.3],
            p3(0xffffff, 0xc8ecff, 0x6ab0d8),
        ));
    }
    rider(
        &mut P,
        Rider {
            hip: [-1.0, 0.0, z + 6.5],
            lean: 0.45,
            c: C,
            hands: Some(sym([9.0, 3.0, z + 7.0])),
            knees: Some(sym([3.0, 6.6, z + 3.0])),
            feet: sym([0.0, 6.8, z - 2.5]),
            ..Default::default()
        },
    );
    P
}

/// Tux, la mascotte di Linux (di Larry Ewing), che scivola sulla pancia come uno slittino col
/// pilota in sella. La faccia è la sua: testa grossa e tonda, occhi bianchi grandi e ravvicinati sul
/// davanti, becco largo e piatto giallo-arancio, mento e pancia bianchi, piedoni gialli dietro.
/// C = colore della sella.
fn pinguino(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let mut P = vec![];
    let flap = sin(q * TAU * 2.0) * 0.6;
    let rk = sin(q * TAU) * 0.4;
    const YB: Pal = p3(0xffd23a, 0xf2a81e, 0x8a5a10);
    const YF: Pal = p3(0xffc42a, 0xe8961a, 0x7a4a0c);
    const WH: Pal = p3(0xffffff, 0xeef0f2, 0xb8bcc4);
    const BKS: Pal = p3(0x3a3c44, 0x1c1d22, 0x08080a);
    P.push(
        e([0.0, 0.0, 9.4], [20.0, 13.4, 9.2], BKS)
            .g(1)
            .dec(|L, _| (L[2] < -1.4 || (L[0] > 11.0 && L[2] < 3.5 && abs(L[1]) < 9.0)).then_some(WH)),
    );
    let Hh = [19.5, 0.0, 16.0 + rk];
    P.push(e(Hh, [8.8, 9.6, 8.6], BKS).g(2).dec(|L, _| (L[0] > 2.5 && L[2] < -2.8 && abs(L[1]) < 7.5).then_some(WH)));
    // occhi: due ovali bianchi alti e vicini sul davanti, pupille nere un po' verso il centro, riflesso
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hh, [7.4, 2.35 * sg, 2.6]), [1.8, 2.0, 3.0], WH).g(5));
        P.push(e(add(Hh, [8.9, 1.9 * sg, 2.5]), [0.6, 0.9, 1.4], p3(0x15161a, 0x0c0c10, 0x000000)).g(5));
        P.push(e(add(Hh, [9.3, 1.6 * sg, 3.4]), [0.3, 0.3, 0.35], WHT));
    }
    // becco largo e piatto, a due valve, che sporge in avanti
    P.push(e(add(Hh, [9.2, 0.0, -1.6]), [4.4, 5.6, 1.7], YB).g(6));
    P.push(e(add(Hh, [8.4, 0.0, -3.1]), [3.6, 4.8, 1.2], YF).g(6));
    for sg in [-1.0, 1.0] {
        P.push(e([4.0, 13.6 * sg, 10.0 + flap * 2.4], [8.6, 1.4, 2.6], BKS).ax(rot_x(flap * sg)));
        P.push(e([-21.5, 5.0 * sg, 5.5 + sin(q * TAU * 2.0 + sg) * 1.4], [5.4, 3.8, 1.3], YF).g(7));
    }
    P.push(e([3.0, 0.0, 19.2], [7.0, 7.8, 1.8], Cp).g(3));
    P.push(e([-2.6, 0.0, 20.6], [1.4, 6.4, 2.2], Cp).g(3));
    for i in 0..6 {
        let k_ = modp(q * 2.0 + i as f64 / 6.0, 1.0);
        P.push(e(
            [-26.0 - k_ * 12.0, -8.0 + i as f64 * 3.2, 1.0 + sin(k_ * PI) * 5.0],
            [1.1, 1.1, 1.1],
            p3(0xffffff, 0xe8f6ff, 0xa8d4f2),
        ));
    }
    rider(
        &mut P,
        Rider {
            hip: [1.0, 0.0, 21.2],
            lean: 0.55,
            c: PIL,
            hands: Some(sym([11.0, 3.4, 22.0])),
            knees: Some(sym([6.0, 10.8, 18.0])),
            feet: sym([4.0, 11.8, 12.4]),
            ..Default::default()
        },
    );
    P
}

// —— orsogufo ——
// creatura del fantasy classico, disegnata da capo: massiccio e ingobbito, spalle più alte dei
// fianchi, niente collo; testa grossa da gufo reale (disco facciale chiaro, sopracciglia scure,
// occhi ambra, becco a uncino, ciuffi alti), gorgiera di piume grigio-chiare che pende sul petto,
// dorso di piume fulve a scaglie, zampe d'orso corte e scure con artigli lunghi e chiari
fn orsogufo(C: u32, f: u32, _: u32) -> Vec<Prim> {
    const FUR: Pal = p3(0x5a4232, 0x3a2a20, 0x1c140f);
    const FEA: Pal = p3(0xd8a46a, 0xa8784a, 0x5e4228);
    const FED: Pal = p3(0xa87a4e, 0x7a5434, 0x40281a);
    const BRE: Pal = p3(0xe8e4dc, 0xbab4aa, 0x6e6a64);
    const BRD: Pal = p3(0xb4aea4, 0x8a847a, 0x4a4640);
    const FACE: Pal = p3(0xeadcc0, 0xc8b694, 0x7e6e54);
    const BROW: Pal = p3(0x6a5038, 0x4a3424, 0x221810);
    const BEAK: Pal = p3(0x8e9096, 0x5a5c62, 0x2a2c30);
    const EYE: Pal = p3(0xffc23a, 0xf29a1e, 0x8a5010);
    const CLAW: Pal = p3(0xf4eee4, 0xccc4b4, 0x6e6658);
    let Cp = pal(C);
    // galoppo d'orso a falcate ampie: dietro sinistra, dietro destra, davanti destra, davanti
    // sinistra, poi un tratto in volo. La schiena si raccoglie e si allunga (metà davanti e metà
    // dietro beccheggiano in opposizione), il corpo sale in volo e affonda all'appoggio; la testa
    // bassa ciondola in ritardo. Il corpo si disegna fermo e poi si muove (con piume e pilota);
    // le zampe restano piantate a terra mentre ci passa sopra
    let q = f as f64 / 8.0;
    let a = q * TAU;
    let bob = 0.0;
    let body_t = [0.0, 0.0, 2.2 * (a - 0.15 * TAU).sin() - 0.4];
    let pitch = 0.07 * (a + 0.2 * TAU).sin();
    let flex = 0.09 * (a - 0.1 * TAU).cos();
    let body_r = rot_ypr(0.03 * a.sin(), pitch, 0.04 * a.sin());
    let rear_r = rot_ypr(0.03 * a.sin(), pitch + flex, 0.04 * a.sin());
    let front_r = rot_ypr(0.03 * a.sin(), pitch - flex, 0.04 * a.sin());
    let body_pv = [-2.0, 0.0, 20.0];
    let mut P = vec![];
    // piume a scaglie sfalsate, punta più scura in basso a ogni piuma
    fn scale(L: V3, a: Pal, b: Pal) -> Pal {
        let row = (L[2] / 2.4).floor();
        let off = if modp(row, 2.0) < 1.0 { 0.0 } else { 1.5 };
        if modp(L[2], 2.4) < 0.7 && modp(L[1] + off, 3.0) < 1.7 {
            b
        } else {
            a
        }
    }
    // fianchi d'orso, più bassi
    P.push(e([-9.0, 0.0, 17.0 + bob], [11.0, 10.0, 9.6], FUR).g(1));
    // spalle alte e dorso di piume
    P.push(e([4.0, 0.0, 21.0 + bob], [12.0, 11.6, 11.6], FEA).g(1).dec(|L, _| Some(scale(L, FEA, FED))));
    P.push(e([-3.0, 0.0, 25.5 + bob], [9.0, 9.0, 5.0], FEA).g(1).dec(|L, _| Some(scale(L, FEA, FED))));
    // gorgiera sul petto: piume lunghe che pendono
    P.push(
        e([12.0, 0.0, 17.0 + bob], [6.4, 10.4, 11.0], BRE)
            .g(1)
            .dec(|L, _| (modp(L[1] + 0.6, 2.6) < 0.55 || modp(L[2] + 0.3 * L[1], 4.0) < 0.5).then_some(BRD)),
    );
    for row in 0..2 {
        for i in 0..8 {
            let r_ = row as f64;
            let y = (i as f64 - 3.5) * 2.6 + r_ * 1.3 - 0.65;
            let sw = sin(q * TAU + i as f64) * 0.4;
            let base = [16.0 - abs(y) * 0.3 - r_ * 0.4, y, 18.0 + bob - r_ * 5.0 + abs(y) * 0.2];
            let tip = [base[0] + 1.0 + sw, y * 1.1, 2.5 + bob + abs(y) * 0.3 + r_ * 0.8];
            quill(&mut P, base, tip, 1.8, if (i + row) % 2 == 0 { BRE } else { BRD }, BRE);
        }
    }
    // testa senza collo, grossa, raccordata al manto da un collare di piume
    let Hc = [15.0, 0.0, 31.0 + bob * 1.2];
    let h0 = P.len();
    P.push(cap([7.0, 0.0, 25.0 + bob], add(Hc, [-3.0, 0.0, -1.0]), 8.6, FEA).g(1).dec(|L, _| Some(scale(L, FEA, FED))));
    P.push(e(Hc, [8.0, 9.0, 8.2], FEA).g(2).dec(|L, _| Some(scale(L, FEA, FED))));
    // disco facciale fatto di piume: raggi più scuri dal becco verso il bordo, il bordo che sfuma nel
    // colore del manto
    const FACD: Pal = p3(0xcdb890, 0xa8946e, 0x5e5038);
    P.push(e(add(Hc, [5.0, 0.0, -0.6]), [3.6, 7.8, 6.6], FACE).g(2).dec(|L, _| {
        let r = hypot(L[1] / 7.8, L[2] / 6.6);
        let a = atan2(L[2], L[1]);
        // chiaro attorno agli occhi, poi sfuma: raggi più fitti e scuri verso il bordo, che è già manto
        let raggio = modp(a * 14.0 / TAU, 1.0) < 0.1 + r * 0.15;
        if r > 0.9 {
            Some(scale(L, FEA, FED))
        } else if r > 0.74 {
            Some(if raggio { FED } else { FACD })
        } else if r > 0.5 && raggio {
            Some(FACD)
        } else {
            None
        }
    }));
    // sotto il becco il volto non finisce: piume lunghe partono dal mento e scendono sul petto,
    // sopra la gorgiera, come in un gufo reale; ai lati le guance si sfrangiano nel manto
    for i in 0..9 {
        let y = (i as f64 - 4.0) * 1.7;
        let base = add(Hc, [5.6 - abs(y) * 0.25, y, -4.2 + abs(y) * 0.35]);
        let len = 7.5 - abs(y) * 0.45;
        let tip = add(base, [1.2, y * 0.15, -len]);
        quill(&mut P, base, tip, 1.5, if i % 2 == 0 { FACE } else { BRE }, BRD);
    }
    for sg in [-1.0, 1.0] {
        for j in 0..4 {
            let z = 2.0 - j as f64 * 2.2;
            let base = add(Hc, [2.6, 8.0 * sg, z]);
            quill(&mut P, base, add(base, [-3.6, 2.2 * sg, -2.6]), 1.3, FEA, FED);
        }
    }
    // piume della fronte: una V fra gli occhi che sale sulla testa
    for sg in [-1.0, 1.0] {
        for j in 0..2 {
            let j_ = j as f64;
            let base = add(Hc, [7.6 - j_ * 2.0, (0.8 + j_ * 0.6) * sg, 2.4 + j_ * 1.8]);
            quill(&mut P, base, add(base, [-3.4, 1.4 * sg, 2.6]), 1.0, FACE, FEA);
        }
    }
    for sg in [-1.0, 1.0] {
        P.push(e(add(Hc, [7.5, 3.2 * sg, 1.0]), [1.2, 2.0, 2.0], EYE).g(5));
        P.push(e(add(Hc, [8.4, 3.0 * sg, 1.0]), [0.6, 0.9, 1.0], p3(0x15161a, 0x0c0c10, 0x000000)).g(5));
        P.push(e(add(Hc, [8.7, 2.6 * sg, 1.7]), [0.3, 0.3, 0.3], WHT));
        // sopracciglia scure e severe
        P.push(cap(add(Hc, [7.6, 1.0 * sg, 2.6]), add(Hc, [6.6, 5.4 * sg, 3.8]), 0.9, BROW));
        // ciuffi alti sulle orecchie
        P.push(cap(add(Hc, [1.0, 5.0 * sg, 6.0]), add(Hc, [-2.4, 7.4 * sg, 12.0]), 1.7, FEA));
        P.push(cap(add(Hc, [-2.4, 7.4 * sg, 12.0]), add(Hc, [-3.4, 8.0 * sg, 14.0]), 0.8, FED));
    }
    P.push(cap(add(Hc, [8.2, 0.0, 0.2]), add(Hc, [10.4, 0.0, -2.2]), 1.4, BEAK).g(6));
    P.push(cap(add(Hc, [10.4, 0.0, -2.2]), add(Hc, [10.0, 0.0, -3.8]), 0.8, BEAK).g(6));
    let h1 = P.len();
    // penne appuntite: una base spessa e una punta sottile, chiara
    fn quill(P: &mut Vec<Prim>, a: V3, b: V3, r: f64, base: Pal, tip: Pal) {
        let m = add(a, mul(sub(b, a), 0.6));
        P.push(cap(a, m, r, base));
        P.push(cap(m, b, r * 0.55, tip));
    }
    const TIP: Pal = p3(0xf4d29a, 0xd0a066, 0x7a5430);
    let sw = sin(q * TAU) * 0.6;
    // manto di penne lunghe sul dorso: file sovrapposte che si alzano all'indietro, più lunghe
    // in mezzo, come le copritrici di un gufo arruffato
    for row in 0..3 {
        let r_ = row as f64;
        for i in 0..7 {
            let u = i as f64 / 6.0;
            let a = (u - 0.5) * (2.4 - r_ * 0.4);
            let base = [-4.0 - r_ * 4.0, sin(a) * (8.0 - r_), 25.0 + bob - r_ * 0.6 + cos(a) * 1.5];
            let len = (12.0 + (1.0 - (u - 0.5).abs() * 2.0) * 10.0) * (1.0 - r_ * 0.15);
            let tip = add(base, [-len * 0.45 + sw, sin(a) * len * 0.5, len * (0.85 - r_ * 0.12)]);
            quill(&mut P, base, tip, 1.9 - r_ * 0.2, if (i + row) % 2 == 0 { FEA } else { FED }, TIP);
        }
    }
    // ali di piume dalle spalle, a strati, verso dietro e in fuori
    for sg in [-1.0, 1.0] {
        for row in 0..2 {
            for i in 0..6 {
                let (i_, r_) = (i as f64, row as f64);
                let base = [10.0 - i_ * 2.8, (10.0 + r_ * 0.8) * sg, 26.0 + bob - i_ * 0.7 - r_ * 4.0];
                let tip = add(base, [-7.0 - i_ * 0.5, (2.6 + i_ * 0.3) * sg, -3.0 - r_ * 2.0 - i_ * 0.6 + sw * 0.5]);
                quill(&mut P, base, tip, 1.5, if (i + row) % 2 == 0 { FEA } else { FED }, TIP);
            }
        }
        // frange sui gomiti e sui fianchi
        for (x, z) in [(9.0, 14.0), (-10.0, 14.0)] {
            for j in 0..3 {
                let base = [x + 1.0, (7.6 + 1.6) * sg, z + bob - j as f64 * 1.6];
                quill(
                    &mut P,
                    base,
                    add(base, [-4.6, 1.6 * sg, -2.6]),
                    1.0,
                    if x > 0.0 { BRD } else { FUR },
                    if x > 0.0 { BRE } else { FED },
                );
            }
        }
    }
    // dalla nuca le penne scendono a cascata sulle spalle e coprono la giuntura
    for i in 0..9 {
        let a = PI * (0.08 + 0.84 * i as f64 / 8.0);
        let (cy, cz) = (cos(a), sin(a));
        let base = add([15.0, 0.0, 31.0 + bob * 1.2], [-4.0, cy * 6.4, cz * 5.4]);
        let tip = add(base, [-8.0, cy * 2.6, cz * 1.2 - 3.4]);
        quill(&mut P, base, tip, 1.8, if i % 2 == 0 { FEA } else { FED }, TIP);
    }
    // coda corta
    P.push(e([-19.0, 0.0, 19.0 + bob], [3.0, 3.0, 2.4], FUR));
    P.push(b([-3.0, 0.0, 31.0 + bob], [5.0, 8.4, 0.9], Cp));
    P.push(b([-2.0, 0.0, 32.0 + bob], [4.0, 4.4, 1.0], KB));
    rider(
        &mut P,
        Rider {
            hip: [-3.0, 0.0, 33.0 + bob],
            lean: 0.55,
            c: PIL,
            hands: Some(sym([6.5, 3.2, 34.0 + bob])),
            knees: Some(sym([2.0, 10.0, 29.0 + bob])),
            feet: sym([-1.0, 11.0, 23.0 + bob]),
            ..Default::default()
        },
    );
    // la testa ciondola e annuisce dopo il corpo, poi tutto il corpo si muove
    let head_r = rot_ypr(0.16 * (a - 0.9).sin(), 0.06 * (2.0 * a - 1.0).sin(), 0.05 * (a - 0.9).sin());
    let head_pv = [8.0, 0.0, 26.0];
    for p in &mut P[h0..h1] {
        muovi(p, head_r, head_pv, [0.0; 3]);
    }
    // dietro i fianchi, davanti spalle e testa, in mezzo sella e pilota
    let parte = |x: f64| {
        if x < -6.0 {
            rear_r
        } else if x > 2.0 {
            front_r
        } else {
            body_r
        }
    };
    for p in &mut P {
        let r = parte(p.c[0]);
        muovi(p, r, body_pv, body_t);
    }
    let corpo = |x: V3| muovi_pt(x, parte(x[0]), body_pv, body_t);
    for sg in [-1.0, 1.0] {
        let hd = corpo(muovi_pt(add(Hc, [8.6, 3.8 * sg, -1.6]), head_r, head_pv, [0.0; 3]));
        P.push(cap(corpo([6.5, 3.2 * sg, 34.0]), hd, 0.35, LE));
    }
    // zampe d'orso tozze, artigli lunghi: piantate a terra mentre il corpo ci passa sopra,
    // ginocchio e gomito che si piegano davvero (le ossa non si allungano)
    for (hx, y, ph, fore) in
        [(-10.0, 7.2, 0.0, false), (-10.0, -7.2, 0.9, false), (9.0, -7.6, 0.62, true), (9.0, 7.6, 0.52, true)]
    {
        let hip = corpo([hx, y, 13.0]);
        let (fw, up) = passo(q + ph, 0.36, 20.0, 6.5);
        let ft = [hx + if fore { 3.0 } else { -1.0 } + fw, y * 1.05, 1.6 + up];
        let k = ik(hip, ft, 8.2, 7.8, if fore { [-1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0] });
        P.push(cap(hip, k, 4.8, FUR));
        P.push(cap(k, ft, 3.8, FUR));
        P.push(e(add(ft, [0.8, 0.0, 0.4]), [4.4, 4.0, 1.8], FUR));
        // ciuffo di pelo lungo sopra la zampa
        P.push(
            e(add(ft, [0.0, 0.0, 2.8]), [4.6, 4.4, 2.0], FUR)
                .dec(|L, _| (modp(L[1] * 1.3, 1.0) < 0.3).then_some(p3(0x6e5440, 0x4a3828, 0x241a12))),
        );
        // in aria gli artigli puntano un po' giù
        let dz = if up > 0.2 { -0.6 } else { 0.0 };
        for dy in [-2.4, -0.8, 0.8, 2.4] {
            let a = add(ft, [3.6, dy, 1.0]);
            let m = add(a, [3.2, dy * 0.12, 0.4 + dz]);
            P.push(cap(a, m, 1.0, CLAW));
            P.push(cap(m, add(m, [2.0, 0.0, -2.2]), 0.7, CLAW));
        }
    }
    P
}
