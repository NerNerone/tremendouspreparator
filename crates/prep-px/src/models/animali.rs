//! Skin a zampe, pinne e ali (`models2.js`).

use super::solidi::{dl, guscio, tubo, Fm};
use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "mucca" => mucca,
        "cavallo" => cavallo,
        "unicorno" => unicorno,
        "carletto" => carletto,
        "drago" => drago,
        "orsogufo" => orsogufo,
        _ => return None,
    })
}

/// Quanto si muove il corpo: tutto in corsa, appena (respira) fermo ai box ([`abiti::IN_PIEDI`]).
fn moto(v: u64) -> f64 {
    if v & abiti::IN_PIEDI != 0 {
        0.22
    } else {
        1.0
    }
}
/// [`falcata`], o la zampa ferma a terra sotto l'anca se il mezzo è ai box.
fn passo_o_fermo(v: u64, ph: f64, st: f64, lungo: f64, alto: f64) -> (f64, f64) {
    if v & abiti::IN_PIEDI != 0 {
        (0.0, 0.0)
    } else {
        falcata(ph, st, lungo, alto)
    }
}

const LE: Pal = p3(0xa8764a, 0x7a5030, 0x3e2716);
/// pilota con la tuta chiara, per chi cavalca un animale con la sella colorata
const PIL: u32 = 0xf4f6f8;

// —— solidi scolpiti: i corpi dei quadrupedi ——

/// Sezione di un corpo lungo x: quote (alto, mezzo, basso) e mezze larghezze alle stesse quote.
/// Il fianco alto rientra verso il dorso (chiaro), quello basso verso la pancia (medio).
fn sez(x: f64, z: V3, w: V3) -> [V3; 6] {
    [[x, w[0], z[0]], [x, -w[0], z[0]], [x, w[1], z[1]], [x, -w[1], z[1]], [x, w[2], z[2]], [x, -w[2], z[2]]]
}
/// La stessa sezione in un riferimento (la testa): `z` lungo il muso, x dalla fronte alla gola.
fn sef(f: Fm, z: f64, x: V3, w: V3) -> [V3; 6] {
    sez(z, x, w).map(|p| f.w([p[2], p[1], p[0]]))
}
/// Pezzo di corpo fra due sezioni: quelle in comune combaciano sempre, anche se si muovono.
fn tronco(a: &[V3], b: &[V3], p: Pal) -> Prim {
    guscio(&[a, b].concat(), p)
}
/// Tronco di piramide da `a` a `b`, mezze misure (x, y) ai due capi.
fn cuneo(a: V3, b: V3, m: [f64; 2], n: [f64; 2], sm: f64, p: Pal) -> Prim {
    Fm::su(a, sub(b, a)).fr(0.0, [m[0], m[1], 0.0], len(sub(b, a)), [n[0], n[1], 0.0], sm, p)
}
/// Come [`muovi`], ma il disegno dei prismi (dato nel mondo) segue la forma invece di scivolarci sopra.
fn mv(p: &mut Prim, r: M3, pv: V3, t: V3) {
    muovi(p, r, pv, t);
    if !matches!(p.shape, Shape::H { .. }) {
        return;
    }
    if let Some(d) = p.dec.take() {
        let giu = move |v: V3| add(add(mul(r[0], v[0]), mul(r[1], v[1])), mul(r[2], v[2]));
        p.dec = Some(std::rc::Rc::new(move |l, h| {
            let l = add(pv, giu(sub(sub(l, pv), t)));
            d(l, &Hit { t: h.t, n: giu(h.n), l })
        }));
    }
}

/// Chi sta in sella non è avvitato alla sella: ginocchia e piedi (le staffe) e le mani sulle redini vanno
/// col corpo `f`, il bacino ne prende poco più di metà del su e giù, il busto si chiude di `piega`. `o` è la
/// posa a corpo fermo, `quota` quanto il corpo sta in media più in alto di lì.
fn in_sella(P: &mut Vec<Prim>, f: impl Fn(V3) -> V3, quota: f64, piega: f64, o: Rider) {
    let h = f(o.hip);
    let z = o.hip[2] + quota;
    rider(
        P,
        Rider {
            hip: [h[0], h[1], z + 0.55 * (h[2] - z)],
            lean: o.lean + piega,
            hands: o.hands.map(|m| m.map(&f)),
            knees: o.knees.map(|m| m.map(&f)),
            feet: o.feet.map(&f),
            ..o
        },
    );
}

/// Le misure di una zampa scolpita: coscia in alto (x, y), ginocchio, caviglia, orlo dello stivale, zoccolo.
struct Zampa {
    coscia: [f64; 2],
    gin: f64,
    cav: f64,
    orlo: f64,
    zoc: f64,
    /// quanto è girata la faccia esterna: + dietro, - davanti, così la zampa distesa resta di un tono solo
    gira: f64,
}
/// Coscia e stinco: la coscia è larga all'anca, poi rientra verso il dorso e sparisce nel fianco.
fn gamba(P: &mut Vec<Prim>, g: i32, hip: V3, k: V3, ft: V3, Z: &Zampa, LP: Pal) {
    let (u1, u2) = (nrm(sub(hip, k)), nrm(sub(k, ft)));
    let (f, l, sg) = (Fm::su(k, u1), len(sub(hip, k)), if hip[1] < 0.0 { -1.0 } else { 1.0 });
    let [cx, cy] = Z.coscia;
    let (m, n) = (Z.gin, Z.gin * 0.45);
    let mut v = vec![];
    for (z, a, y0, y1) in [(-m * 0.5, m, -m, m), (l, cx, -cy, cy), (l + 7.0, cx * 0.55, -cy, cy * 0.1)] {
        let s = n.min(a);
        for q in [[a, y0], [-a, y0], [a, y1 - s], [-a, y1 - s], [a - s, y1 - Z.gira * a], [s - a, y1 + Z.gira * a]] {
            v.push(f.w([q[0], q[1] * sg, z]));
        }
    }
    P.push(guscio(&v, LP).g(g));
    // lo stinco è girato di poco verso l'esterno, per lo stesso motivo
    let f = Fm::su(ft, u2);
    let (x, y) = (f.ax[0], f.ax[1]);
    let f = Fm { o: ft, ax: [nrm(sub(x, mul(y, 0.32 * sg))), nrm(add(y, mul(x, 0.32 * sg))), f.ax[2]], k: 1.0 };
    // inclinato, l'orlo basso dello stinco scenderebbe sotto il piede: parte più su di quanto pende
    let giu = 2.0 * Z.cav * hypot(u2[0], u2[1]);
    P.push(
        f.fr(
            if Z.orlo > 0.0 { 0.0 } else { giu.min(4.4) },
            [Z.cav, Z.cav, 0.0],
            len(sub(k, ft)) + m * 0.5,
            [m * 0.96, m * 0.96, 0.0],
            m * 0.3,
            LP,
        )
        .g(g),
    );
}
/// Zampa con lo zoccolo: stivale svasato e zoccolo a campana (che in aria segue lo stinco e a terra sta
/// piatto).
fn zampa(P: &mut Vec<Prim>, g: i32, hip: V3, k: V3, ft: V3, Z: Zampa, LP: Pal, SP: Pal, HP: Pal) {
    let u2 = nrm(sub(k, ft));
    gamba(P, g, hip, k, ft, &Z, LP);
    // `ft` sta 1,2 sopra il suolo quando è appoggiato: lo zoccolo si inclina solo quando ha lo spazio
    // sotto, se no la punta affonderebbe
    let l = ((ft[2] - 1.2) / 5.0).clamp(0.0, 1.0);
    let f = Fm::su(ft, add(mul(u2, l + 0.1), [0.0, 0.0, 1.0 - l]));
    if Z.orlo > 0.0 {
        P.push(f.fr(1.2, [Z.orlo, Z.orlo * 0.94, 0.0], 6.0, [Z.cav * 1.1, Z.cav * 1.1, 0.0], 0.7, SP).g(g));
    }
    P.push(
        f.fr(-0.9, [Z.zoc * 1.12, Z.zoc, Z.zoc * 0.28], 2.2, [Z.zoc * 0.74, Z.zoc * 0.74, 0.0], Z.zoc * 0.36, HP).g(g),
    );
}
/// Osso che esce di lato (o un'asta qualsiasi) da `a` a `b`: mezze misure lungo x e nell'altro verso.
fn osso(a: V3, b: V3, m: [f64; 2], n: [f64; 2], p: Pal) -> Prim {
    let z = nrm(sub(b, a));
    let x = nrm(sub([1.0, 0.0, 0.0], mul(z, z[0])));
    (Fm { o: a, ax: [x, cross(z, x), z], k: 1.0 }).fr(
        0.0,
        [m[0], m[1], 0.0],
        len(sub(b, a)),
        [n[0], n[1], 0.0],
        n[1].min(m[1]) * 0.45,
        p,
    )
}
/// Rotazione di `ang` attorno all'asse `u`, per [`muovi`] e [`muovi_pt`].
fn attorno(u: V3, ang: f64) -> M3 {
    let u = nrm(u);
    let (s, c) = ang.sin_cos();
    [0, 1, 2].map(|i| {
        let e = AX[i];
        // riga i: la trasposta porta il versore i indietro di `ang`
        add(add(mul(e, c), mul(u, u[i] * (1.0 - c))), mul(cross(e, u), s))
    })
}
/// L'occhio della famiglia: una barra scura.
const OCC: Pal = Pal::one(0x1c1822);

/// La falcata di un piede (fase 0..1): a terra per `st` del giro, tirato indietro a velocità costante, poi
/// in aria ad arco. Appena staccato va ancora un po' indietro e prima di posarsi si ritira già: così non
/// punta i piedi. Ritorna (avanti, su).
fn falcata(ph: f64, st: f64, lungo: f64, alto: f64) -> (f64, f64) {
    let p = modp(ph, 1.0);
    if p < st {
        return (lungo * (0.5 - p / st), 0.0);
    }
    let t = (p - st) / (1.0 - st);
    let scia = 0.4 * lungo * (1.0 - st) / st;
    (lungo * (t * t * (3.0 - 2.0 * t) - 0.5) - scia * t * (1.0 - t) * (1.0 - 2.0 * t), alto * (PI * t).sin())
}

// —— mucca ——
const WHC: Pal = p3(0xffffff, 0xe8e3d8, 0xb6ad9c);
const PK: Pal = p3(0xffc4d0, 0xee98a8, 0xb86a7c);
const HF: Pal = p3(0x6a5a50, 0x3a3330, 0x1d1816);
const HN: Pal = p3(0xfff6dc, 0xe9dcc0, 0xb8a888);
/// Macchie a poligoni sul fianco, in (x, z) del corpo fermo: destra (y < 0) e sinistra.
const MAC: [&[&[[f64; 2]]]; 2] = [
    &[
        &[[-18.0, 33.0], [-7.5, 33.0], [-5.6, 27.0], [-9.0, 19.5], [-15.0, 22.0], [-18.0, 26.0]],
        &[[2.5, 23.5], [8.0, 26.5], [13.5, 22.5], [10.5, 14.0], [4.5, 15.0]],
    ],
    &[
        &[[-14.0, 28.5], [-6.5, 27.0], [-4.0, 19.0], [-10.5, 14.5], [-15.5, 21.0]],
        &[[4.0, 33.0], [15.0, 33.0], [14.5, 25.0], [9.0, 20.5], [5.0, 25.5]],
    ],
];
/// Il punto sta nel poligono convesso (vertici in senso orario).
fn dentro(p: &[[f64; 2]], x: f64, z: f64) -> bool {
    (0..p.len()).all(|i| {
        let (a, q) = (p[i], p[(i + 1) % p.len()]);
        (q[0] - a[0]) * (z - a[1]) - (q[1] - a[1]) * (x - a[0]) <= 0.0
    })
}

fn mucca(C: u32, f: u32, v: u64) -> Vec<Prim> {
    // galoppo da gara: dietro sinistra (0), dietro destra (0,1), davanti sinistra (0,38), davanti destra
    // (0,48), poi in volo (0,82-1) con le zampe raccolte. Il corpo sta in alto a metà del volo e in basso
    // quando le zampe sono aperte; il muso scende sull'appoggio davanti e sale sulla spinta dietro; la
    // schiena è chiusa ad arco in volo e distesa a fine spinta (metà davanti e metà dietro beccheggiano
    // in opposizione). Testa, mammelle, coda e orecchie arrivano dopo. Il corpo si disegna fermo e poi si
    // muove; gli zoccoli restano piantati a terra
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let a = q * TAU;
    let m = moto(v);
    let onda = |x: f64| m * (a - x * TAU).cos();
    let body_t = [0.0, 0.0, 2.1 * onda(0.91) - 0.4];
    let pitch = 0.075 * onda(0.6);
    let flex = 0.08 * onda(0.42);
    let body_r = rot_ypr(0.02 * a.sin(), pitch, 0.03 * a.sin());
    let rear_r = rot_ypr(0.02 * a.sin(), pitch + flex, 0.03 * a.sin());
    let front_r = rot_ypr(0.02 * a.sin(), pitch - flex, 0.03 * a.sin());
    let body_pv = [0.0, 0.0, 20.0];
    // la testa pesa: annuisce dopo le spalle
    let head_r = rot_ypr(0.03 * (a - 0.8).sin(), 0.15 * onda(0.7), 0.0);
    let head_pv = [15.0, 0.0, 26.0];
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
    let corpo = |x: V3| muovi_pt(x, parte(x[0]), body_pv, body_t);
    let capo = |x: V3| muovi_pt(muovi_pt(x, head_r, head_pv, [0.0; 3]), front_r, body_pv, body_t);
    let mut P = vec![];
    // il tronco: una cassa con la schiena piatta e le ossa delle anche; le sezioni si muovono con la
    // loro metà, così la schiena si piega senza gradini
    let s = [
        (-17.5, [28.0, 24.5, 18.0], [2.6, 5.2, 4.0]),
        (-11.5, [31.0, 27.0, 14.0], [5.4, 9.4, 6.0]),
        (-3.0, [29.8, 23.5, 12.6], [5.0, 9.2, 6.4]),
        (7.0, [30.2, 23.0, 12.8], [4.6, 9.4, 5.6]),
        (16.5, [30.0, 24.5, 14.0], [3.0, 5.4, 2.6]),
    ]
    .map(|(x, z, w): (f64, V3, V3)| sez(x, z, w).map(corpo));
    let fermo = Fm { o: corpo([0.0; 3]), ax: AX.map(|e| ruota(body_r, e)), k: 1.0 };
    for i in 0..4 {
        P.push(
            dl(tronco(&s[i], &s[i + 1], WHC), fermo, |L, _| {
                MAC[(L[1] > 0.0) as usize].iter().any(|p| dentro(p, L[0], L[2])).then_some(BK)
            })
            .g(1),
        );
    }
    // il collo: dal petto alla nuca, con la giogaia
    let Hc = [21.5, 0.0, 28.5];
    let (mut nk, mut ca) = (vec![], vec![]);
    for sg in [-1.0, 1.0] {
        for (x, y, z) in [(8.0, 3.4, 30.4), (10.0, 6.4, 24.0), (17.0, 1.6, 14.6)] {
            nk.push(muovi_pt([x, y * sg, z], front_r, body_pv, body_t));
        }
        for (x, y, z) in [(19.0, 2.0, 32.4), (20.0, 4.0, 28.0), (22.0, 1.4, 23.0)] {
            nk.push(capo([x, y * sg, z]));
        }
    }
    P.push(guscio(&nk, WHC).g(1));
    // mammelle: dondolano in ritardo, di lato e in avanti
    let ud_t = [
        -0.8 - 0.8 * onda(0.55),
        -0.5 * (a - 1.2).sin(),
        // il corpo ricade e loro sono ancora su
        0.9 * onda(0.04),
    ];
    let ud = Fm::su(add([-5.6, 0.0, 10.8], ud_t), [0.0, 0.0, 1.0]);
    ca.push(ud.fr(0.0, [2.6, 2.8, 0.0], 4.0, [4.4, 4.6, 0.0], 1.2, PK).g(1));
    for (x, y) in [(-1.4, -1.6), (-1.4, 1.6), (1.4, -1.6), (1.4, 1.6)] {
        ca.push(
            Fm::su(ud.w([x, y, -1.4]), [0.0, 0.0, 1.0]).fr(0.0, [0.5, 0.5, 0.0], 1.8, [0.8, 0.8, 0.0], 0.3, PK).g(1),
        );
    }
    for mut p in ca {
        mv(&mut p, rear_r, body_pv, body_t);
        P.push(p);
    }
    // la testa: fronte piatta, guance e un gran muso rosa a mattone
    let h0 = P.len();
    let h = Fm::su(Hc, [0.0, 0.0, 1.0]);
    let viso =
        move |L: V3, n: V3| (abs(n[1]) > 0.5 && L[0] > 0.4 && L[0] < 2.2 && L[2] > -0.8 && L[2] < 2.4).then_some(OCC);
    let c = [sez(-4.6, [4.0, 0.4, -4.6], [2.2, 4.6, 2.6]), sez(4.6, [2.8, -1.0, -5.6], [2.0, 4.2, 2.4])]
        .map(|s| s.map(|p| h.w(p)));
    P.push(dl(tronco(&c[0], &c[1], WHC), h, viso).g(2));
    let c = [sez(3.6, [0.8, -3.4, -7.0], [2.4, 4.7, 3.2]), sez(9.2, [-1.2, -4.0, -6.8], [2.0, 4.2, 3.0])]
        .map(|s| s.map(|p| h.w(p)));
    P.push(
        dl(tronco(&c[0], &c[1], PK), h, |L, n| {
            (n[0] > 0.6 && abs(abs(L[1]) - 2.0) < 0.75 && L[2] > -4.0 && L[2] < -2.0).then_some(Pal::one(0x8a4452))
        })
        .g(2),
    );
    for sg in [-1.0, 1.0] {
        // corna corte e grosse, in due pezzi: in fuori, poi in su, con la punta scura
        let (c0, c1, c2) =
            (add(Hc, [-2.2, 1.6 * sg, 3.0]), add(Hc, [-2.2, 4.4 * sg, 5.4]), add(Hc, [-1.2, 5.6 * sg, 9.4]));
        P.push(cuneo(c0, c1, [1.5, 1.4], [1.2, 1.1], 0.4, HN).g(6));
        P.push(cuneo(add(c1, [0.0, -0.3 * sg, -0.8]), c2, [1.3, 1.2], [0.4, 0.4], 0.4, HN).g(6));
        // orecchie a pala che sbatacchiano dopo la testa
        let fl = 1.2 * onda(if sg > 0.0 { 0.1 } else { 0.17 });
        let (o0, o1) = (add(Hc, [-3.0, 3.4 * sg, 1.6]), add(Hc, [-4.0, 9.0 * sg, 1.4 + fl * 1.4]));
        let av = [1.0, 0.0, 0.0];
        let su = [0.0, 0.0, 1.0];
        let m = add(mul(add(o0, o1), 0.5), [0.0, 0.0, 0.3]);
        let mut o = vec![];
        for (p, x, z) in [(o0, 0.6, 0.8), (m, 0.7, 1.8), (o1, 0.3, 0.6)] {
            for (i, k) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                o.push(add(p, add(mul(av, x * i), mul(su, z * k))));
            }
        }
        P.push(guscio(&o, BK).g(7));
    }
    for p in &mut P[h0..] {
        mv(p, head_r, head_pv, [0.0; 3]);
        mv(p, front_r, body_pv, body_t);
    }
    if v & 1 == 0 {
        gualdrappa(&mut P, [-6.0, 6.5], [31.4, 22.0], [6.0, 10.0], Cp);
        if let Some(p) = P.last_mut() {
            mv(p, body_r, body_pv, body_t);
        }
        in_sella(
            &mut P,
            corpo,
            -0.4,
            0.07 * onda(0.7),
            Rider {
                hip: [-1.0, 0.0, 33.0],
                lean: 0.55,
                c: C,
                hands: Some(sym([15.0, 3.6, 35.5])),
                knees: Some(sym([5.0, 9.4, 28.0])),
                feet: sym([3.0, 9.8, 21.0]),
                ab: Abiti::da(v, f),
                ..Default::default()
            },
        );
        for sg in [-1.0, 1.0] {
            P.push(tubo(corpo([15.0, 3.6 * sg, 35.5]), capo(add(Hc, [3.8, 4.4 * sg, -2.4])), 0.4, LE));
        }
    }
    // coda che vola indietro e sbatte su e giù in ritardo; attaccata dentro la groppa
    let w = onda(0.03);
    let t0 = corpo([-15.8, 0.0, 26.0]);
    let t1 = add(t0, [-4.6, -w * 0.8, -1.4 + 1.3 * w]);
    let t2 = add(t1, [-5.0, -w * 1.4, -2.4 + 2.8 * onda(0.13)]);
    let d = nrm(sub(t2, t1));
    P.push(cuneo(t0, add(t1, mul(nrm(sub(t1, t0)), 0.5)), [1.4, 1.2], [1.0, 0.9], 0.4, WHC).g(8));
    P.push(cuneo(t1, t2, [1.0, 0.9], [0.8, 0.8], 0.3, WHC).g(8));
    P.push(cuneo(add(t2, mul(d, -2.4)), add(t2, mul(d, 0.8)), [0.9, 0.9], [2.1, 1.9], 0.6, BK).g(9));
    P.push(cuneo(add(t2, mul(d, 0.8)), add(t2, mul(d, 3.4)), [2.1, 1.9], [0.7, 0.6], 0.6, BK).g(9));
    // zampe: galoppo a falcate lunghe, zoccoli fermi a terra; davanti il ginocchio va avanti,
    // dietro il garretto va indietro (le ossa non si allungano)
    for (i, (hx, y, ph, fore)) in
        [(-11.0, 4.6, 0.0, false), (-11.0, -4.6, 0.9, false), (11.0, 4.6, 0.62, true), (11.0, -4.6, 0.52, true)]
            .into_iter()
            .enumerate()
    {
        let hip = corpo([hx, y, 18.0]);
        let (fw, up) = passo_o_fermo(v, q + ph, 0.34, 20.0, if fore { 6.5 } else { 6.0 });
        let ft = [hx + if fore { 1.6 } else { -0.6 } + fw, y, 1.2 + up];
        let k = ik(hip, ft, 9.6, 9.4, if fore { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] });
        let coscia = if fore { [3.7, 4.3] } else { [5.4, 4.6] };
        zampa(
            &mut P,
            30 + i as i32,
            hip,
            k,
            ft,
            Zampa { coscia, gin: 2.4, cav: 1.4, orlo: 0.0, zoc: 3.1, gira: if fore { 0.0 } else { 0.3 } },
            WHC,
            WHC,
            HF,
        );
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

fn horse(BR: Pal, MN: Pal, uni: bool, C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    // galoppo disteso: dietro sinistra (0), dietro destra (0,1), davanti sinistra (0,36), davanti destra
    // (0,46), poi in volo (0,76-1) con le zampe raccolte sotto la pancia. Come la mucca ma più lungo e con
    // la schiena quasi dritta: è il corpo intero che dondola (muso su quando spinge dietro, giù quando
    // appoggia davanti); collo e testa annuiscono in ritardo, criniera e coda fanno un'onda verso la punta
    let a = q * TAU;
    let m = moto(v);
    let onda = |x: f64| m * (a - x * TAU).cos();
    let body_t = [0.0, 0.0, 1.8 * onda(0.87)];
    let (pitch, flex) = (0.07 * onda(0.58), 0.035 * onda(0.42));
    let (yaw, roll) = (0.015 * a.sin(), 0.025 * a.sin());
    let body_r = rot_ypr(yaw, pitch, roll);
    let rear_r = rot_ypr(yaw, pitch + flex, roll);
    let front_r = rot_ypr(yaw, pitch - flex, roll);
    let body_pv = [0.0, 0.0, 28.0];
    let parte = |x: f64| {
        if x < -5.0 {
            rear_r
        } else if x > 6.0 {
            front_r
        } else {
            body_r
        }
    };
    let corpo = |x: V3| muovi_pt(x, parte(x[0]), body_pv, body_t);
    // il collo gira alla base; la testa ne recupera metà, così il muso resta puntato avanti
    let nod = 0.11 * onda(0.68);
    let (collo_r, collo_pv) = (rot_ypr(0.0, nod, 0.0), [12.0, 0.0, 30.0]);
    let (testa_r, nuca) = (rot_ypr(0.0, -0.5 * nod, 0.0), [19.5, 0.0, 41.0]);
    let collo = |x: V3| muovi_pt(muovi_pt(x, collo_r, collo_pv, [0.0; 3]), front_r, body_pv, body_t);
    let capo = |x: V3| collo(muovi_pt(x, testa_r, nuca, [0.0; 3]));
    let mut P = vec![];
    // tronco a facce: groppa a tetto, vita retratta, petto a prua
    let s = [
        (-18.0, [32.0, 29.0, 24.0], [2.0, 4.0, 3.0]),
        (-11.5, [36.0, 30.0, 20.0], [3.6, 8.2, 5.0]),
        (-2.0, [34.2, 27.0, 21.8], [4.4, 7.0, 4.4]),
        (9.0, [35.0, 28.5, 18.0], [3.0, 7.8, 4.6]),
        (17.0, [31.0, 27.5, 21.0], [1.8, 4.2, 2.4]),
    ]
    .map(|(x, z, w): (f64, V3, V3)| sez(x, z, w).map(corpo));
    for i in 0..4 {
        P.push(tronco(&s[i], &s[i + 1], BR).g(1));
    }
    // il collo: un cuneo profondo che nasce dal petto, con la cresta stretta
    let nk0 = [13.0, 0.0, 30.0];
    let nk1 = [20.0, 0.0, 40.0];
    let mut nk = vec![];
    for sg in [-1.0, 1.0] {
        for (x, y, z) in [(8.0, 1.4, 34.8), (16.6, 3.0, 24.4), (11.0, 6.6, 28.0)] {
            nk.push(muovi_pt([x, y * sg, z], front_r, body_pv, body_t));
        }
        for (x, y, z) in [(16.4, 1.0, 43.8), (22.4, 2.0, 37.0), (20.0, 3.2, 39.5)] {
            nk.push(collo([x, y * sg, z]));
        }
    }
    P.push(guscio(&nk, BR).g(1));
    // la testa: guancia larga, canna del naso piatta, muso
    let h0 = P.len();
    let Hc = [24.5, 0.0, 40.5];
    let h = Fm::su(Hc, [0.75, 0.0, -0.66]);
    let lista = move |L: V3, n: V3| {
        if n[0] < -0.75 && !uni && abs(L[1]) < 1.1 && L[2] > -3.0 {
            return Some(WT);
        }
        if L[2] > 4.8 && L[2] < 5.9 {
            return Some(LE);
        }
        (abs(n[1]) > 0.6 && abs(L[2] + 1.4) < 0.75 && L[0] > -2.6 && L[0] < 0.2).then_some(OCC)
    };
    let c = [
        sef(h, -6.6, [-2.4, 0.6, 3.2], [1.1, 2.9, 1.8]),
        sef(h, 0.4, [-3.3, 1.2, 4.4], [1.7, 3.7, 2.2]),
        sef(h, 7.0, [-2.2, 1.0, 2.6], [1.1, 2.7, 1.6]),
    ];
    P.push(dl(tronco(&c[0], &c[1], BR), h, lista).g(2));
    P.push(dl(tronco(&c[1], &c[2], BR), h, lista).g(2));
    let muso = if uni { p3(0xffdce6, 0xf2b8ca, 0xb87c90) } else { p3(0x7a5038, 0x583624, 0x2e1a10) };
    let c = [sef(h, 6.4, [-2.6, 1.2, 3.4], [1.5, 3.2, 2.0]), sef(h, 10.4, [-1.5, 1.0, 2.6], [1.0, 2.5, 1.6])];
    P.push(tronco(&c[0], &c[1], muso).g(2));
    for sg in [-1.0, 1.0] {
        P.push(
            cuneo(add(Hc, [-4.0, 1.5 * sg, 2.6]), add(Hc, [-4.2, 2.5 * sg, 8.0]), [1.5, 1.0], [0.4, 0.3], 0.3, BR).g(2),
        );
    }
    if uni {
        // il corno: grosso, a facce, con le fasce
        let c = Fm::su(add(Hc, [-1.8, 0.0, 2.4]), [4.0, 0.0, 6.6]);
        P.push(dl(c.fr(0.0, [1.7, 1.7, 0.0], 10.4, [0.3, 0.3, 0.0], 0.7, YL), c, |L, _| {
            (modp(L[2] + L[1] * 0.5, 2.8) < 0.9).then_some(p3(0xfff8c8, 0xe0a83a, 0x8a5a10))
        }));
    }
    for p in &mut P[h0..] {
        mv(p, testa_r, nuca, [0.0; 3]);
        mv(p, collo_r, collo_pv, [0.0; 3]);
        mv(p, front_r, body_pv, body_t);
    }
    // criniera a lame, come la cresta del pilota; ondeggia
    for i in 0..6 {
        let u = i as f64 / 5.0;
        let p = add(nk0, mul(sub(nk1, nk0), u));
        // la prima lama parte dal garrese, l'ultima sta sulla nuca; ognuna arriva dopo quella prima
        let a = 0.75 + 0.26 * onda(0.05 + 0.3 * u);
        let p = add(p, [-1.0 - u * 1.2, 0.0, 1.8 + u * 0.6]);
        let p0 = add(mul(corpo(p), 1.0 - u), mul(collo(p), u));
        let l = if uni { 7.4 } else { 6.2 } * (1.0 - u * 0.3);
        P.push(
            cuneo(
                p0,
                add(p0, [-sin(a) * l, 0.0, cos(a) * l]),
                if uni { [2.2, 2.3] } else { [2.0, 1.7] },
                [0.9, 0.5],
                0.4,
                if uni { RB[i] } else { MN },
            )
            .g(3),
        );
    }
    let ZO = if uni { p3(0xffe07a, 0xe8b030, 0x9a6a14) } else { p3(0x5a4a40, 0x352a26, 0x181210) };
    let CA = if uni { BR } else { p3(0xffffff, 0xe6e2da, 0xaea698) };
    for (i, (hx, y, ph, fore)) in
        [(-11.0, 4.4, 0.0, false), (-11.0, -4.4, 0.9, false), (11.0, 4.4, 0.64, true), (11.0, -4.4, 0.54, true)]
            .into_iter()
            .enumerate()
    {
        let hip = corpo([hx, y, 23.0]);
        let (fw, up) = passo_o_fermo(v, q + ph, 0.3, 20.0, if fore { 9.0 } else { 8.0 });
        let ft = [hx + if fore { 2.0 } else { -1.8 } + fw, y, 1.2 + up];
        let k = ik(hip, ft, 11.5, 11.5, if fore { [1.0, 0.0, 0.0] } else { [-1.0, 0.0, 0.0] });
        zampa(
            &mut P,
            30 + i as i32,
            hip,
            k,
            ft,
            Zampa {
                coscia: if fore { [4.0, 4.2] } else { [5.8, 4.6] },
                gin: 2.2,
                cav: 1.4,
                orlo: 2.8,
                zoc: 3.0,
                gira: if fore { 0.0 } else { 0.18 },
            },
            BR,
            CA,
            ZO,
        );
    }
    // coda: un mazzo di lame, ognuna infilata nella precedente
    let attacco = corpo([-16.4, 0.0, 30.6]);
    let nodo = |i: usize| {
        let u = i as f64 / 4.0;
        let su = 2.6 * u * onda(0.98 + 0.28 * u);
        add(attacco, [-u * 7.0, 1.2 * u * onda(0.3 + 0.28 * u), su - u * 6.0])
    };
    for i in 0..5 {
        let (a, z) = (nodo(i), nodo(i + 1));
        let d = nrm(sub(z, a));
        let (m, n, l) = [(1.4, 2.6, 3.4), (2.0, 3.3, 3.4), (2.5, 3.6, 3.4), (2.6, 3.3, 3.4), (2.6, 0.7, 5.4)][i];
        P.push(cuneo(sub(a, d), add(a, mul(d, l)), [m, m * 0.8], [n, n * 0.8], 0.6, if uni { RB[i] } else { MN }).g(5));
    }
    // gualdrappa col colore di chi corre e sella
    let s0 = P.len();
    gualdrappa(&mut P, [-7.5, 6.0], [36.0, 27.0], [4.4, 8.8], Cp);
    P.push(Fm::su([1.0, 0.0, 35.6], [0.0, 0.0, 1.0]).fr(0.0, [5.0, 4.6, 0.0], 1.5, [4.2, 3.8, 0.0], 1.0, KB));
    for p in &mut P[s0..] {
        mv(p, body_r, body_pv, body_t);
    }
    in_sella(
        &mut P,
        corpo,
        0.0,
        0.07 * onda(0.68),
        Rider {
            hip: [0.0, 0.0, 37.0],
            lean: 0.6,
            c: C,
            hands: Some(sym([11.0, 2.6, 38.0])),
            knees: Some(sym([6.0, 7.6, 33.0])),
            feet: sym([3.0, 8.0, 27.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    for sg in [-1.0, 1.0] {
        P.push(tubo(corpo([11.0, 2.6 * sg, 38.0]), capo(h.w([1.0, 3.0 * sg, 5.4])), 0.4, LE));
    }
    P
}
/// Coperta sotto la sella che scende sui fianchi, con l'orlo bianco: x da-a, quote e larghezze alto-basso.
fn gualdrappa(P: &mut Vec<Prim>, x: [f64; 2], z: [f64; 2], w: [f64; 2], C: Pal) {
    let v: Vec<V3> = [-1.0, 1.0]
        .iter()
        .flat_map(|s| x.iter().flat_map(move |x| [[*x, w[0] * s, z[0]], [*x, w[1] * s, z[1]]]))
        .collect();
    let orlo = z[1] + 1.8;
    P.push(guscio(&v, C).g(4).dec(move |L, _| (L[2] < orlo).then_some(WT)));
}

fn cavallo(C: u32, f: u32, v: u64) -> Vec<Prim> {
    horse(p3(0xc08a58, 0x8a5a36, 0x4e3220), p3(0x3a2a22, 0x22160f, 0x100a06), false, C, f, v)
}

fn unicorno(C: u32, f: u32, v: u64) -> Vec<Prim> {
    horse(p3(0xffffff, 0xe8e2f4, 0xb8abd0), RB[0], true, C, f, v)
}

/// «Stile Carletto»: il proprio pilota sceso dal mezzo, con la tuta o gli abiti dell'armadietto,
/// che corre a scatto pieno come Carletto (o sta in piedi, per provarsi gli abiti). Il colore del
/// mezzo è la riga sulla tuta.
fn carletto(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let (q, ab) = (f as f64 / 8.0, Abiti::da(v, f));
    if v & abiti::IN_PIEDI != 0 {
        pilota::in_piedi(&mut P, q, C, ab, v >> 61 & 3);
    } else {
        pilota::di_corsa(&mut P, q, C, ab);
    }
    P
}

/// Drago-lucertola: corpo basso e lungo che serpeggia, zampe divaricate a passo incrociato, testa a
/// cuneo larga con la mascella che si apre, piastre sul dorso, coda lunghissima con la punta a vanga.
fn drago(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal_k(C, 1.3, 0.55);
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const BEL: Pal = p3(0xfff3c8, 0xecd8a0, 0xb49c60);
    const HN2: Pal = p3(0xfff6dc, 0xf0e2c0, 0xac9870);
    const OCD: Pal = Pal::one(EM | 0xffd54a);
    let WG = pal_k(shade(C, 1.3), 1.15, 0.82);
    // sguscia: zampe in diagonale (davanti sinistra con dietro destra) e il corpo fa un'onda larga che scorre
    // verso la coda, a tempo con le zampe: quando un piede si posa davanti, da quel lato la spalla (o l'anca)
    // è tutta avanti, e il passo si allunga. Il corpo cede a metà di ogni appoggio, due volte a giro
    let a = q * TAU;
    let m = moto(v);
    let onda = |x: f64| m * (a - x * TAU).cos();
    let su = -0.7 * m * (2.0 * (a - 0.23 * TAU)).cos();
    let wig = move |x: f64| sin(x * 0.09 - a + 1.5) * 4.2 * (0.3 + 0.7 * m);
    // la bocca: socchiusa, spalancata, si richiude
    let bocca = [0.0f64, 0.12, 0.32, 0.24][f as usize % 4];
    // ai box mastica: niente fiamma
    let apre = f % 4 >= 2 && v & abiti::IN_PIEDI == 0;
    // pancia chiara a grandi placche
    let pancia = move |z: f64| {
        move |L: V3, _: &Hit| {
            (L[2] < z).then_some(if modp(L[0], 4.4) < 0.9 { p3(0xd8bc78, 0xc4a462, 0x8a7040) } else { BEL })
        }
    };
    let anello = |x: f64, y: f64, z: V3, w: V3| sez(x, z, w).map(|p| [p[0], p[1] + y, p[2] + su]);
    // la testa resta più ferma del corpo
    let Hc = [29.0, wig(29.0), 14.4 + 0.3 * su];
    // dalla groppa alla nuca: dorso stretto, fianchi a due facce
    let s = [
        anello(-17.0, wig(-17.0), [15.0, 11.2, 6.4], [1.6, 5.0, 3.8]),
        anello(-9.0, wig(-9.0), [17.0, 11.6, 5.4], [2.6, 7.4, 5.8]),
        anello(1.0, wig(1.0), [17.2, 11.4, 5.2], [3.0, 7.4, 5.8]),
        anello(12.0, wig(12.0), [17.2, 11.6, 5.4], [3.0, 7.8, 6.0]),
        anello(21.0, wig(21.0), [17.2, 12.6, 7.6], [1.8, 4.8, 3.6]),
        anello(26.0, Hc[1], [18.2, 14.0, 9.6], [1.8, 4.4, 3.2]).map(|p| [p[0], p[1], p[2] - 0.7 * su]),
    ];
    for i in 0..5 {
        P.push(tronco(&s[i], &s[i + 1], Cp).g(1).dec(pancia([7.6, 7.6, 7.6, 8.4, 10.8][i])));
    }
    // piastre sul dorso: poche e grandi, piegate all'indietro (non sotto la sella)
    let piastra = |P: &mut Vec<Prim>, x: f64, z: f64, h: f64| {
        let y = wig(x);
        let d = (wig(x + 1.0) - wig(x - 1.0)) / 2.0;
        let p = |a: f64, b: f64, c: f64| [x + a, y + a * d + b, z + c + su];
        P.push(
            guscio(
                &[
                    p(h * 0.55, 0.0, 0.0),
                    p(-h * 0.55, 0.0, 0.0),
                    p(0.0, 1.1, -0.4),
                    p(0.0, -1.1, -0.4),
                    p(-h * 0.6, 0.0, h),
                ],
                HN2,
            )
            .g(3),
        );
    };
    for (x, z, h) in [(-14.5, 15.0, 4.0), (-9.0, 16.4, 5.0), (-3.4, 16.6, 4.6), (18.6, 16.8, 3.6), (22.6, 17.2, 3.4)] {
        piastra(&mut P, x, z, h);
    }
    // la testa: cranio largo, muso a cuneo, sopracciglia che diventano corna
    let h = Fm::su(Hc, [0.0, 0.0, 1.0]);
    let t = |x: f64, z: V3, w: V3| sez(x, z, w).map(|p| h.w(p));
    let viso = move |L: V3, n: V3| {
        if n[2] > 0.1 && abs(L[1]) > 2.2 && L[0] > -1.8 && L[0] < 2.4 && L[2] > 1.0 && L[2] < 3.6 {
            return Some(if L[0] > 0.2 && L[0] < 1.7 { OCC } else { OCD });
        }
        (n[0] > 0.7 && abs(abs(L[1]) - 1.5) < 0.5 && L[2] > 0.0).then_some(OCC)
    };
    let c = [
        t(-6.6, [4.0, 0.6, -2.4], [2.0, 4.6, 3.4]),
        t(2.4, [4.6, 0.4, -2.0], [2.2, 6.2, 5.0]),
        t(12.6, [1.8, -0.2, -1.8], [1.6, 3.4, 2.8]),
    ];
    P.push(dl(tronco(&c[0], &c[1], Cp), h, viso).g(2));
    P.push(dl(tronco(&c[1], &c[2], Cp), h, viso).g(2));
    // mascella: cerniera sotto l'occhio
    let (sj, cj) = bocca.sin_cos();
    let m = |x: f64, z: V3, w: V3| {
        sez(x, z, w).map(|p| h.w([-3.0 + p[0] * cj + p[2] * sj, p[1], -1.8 - p[0] * sj + p[2] * cj]))
    };
    let c = [m(0.0, [0.6, -0.6, -2.4], [3.6, 4.4, 2.4]), m(14.2, [0.0, -0.8, -1.8], [2.4, 2.9, 1.6])];
    P.push(tronco(&c[0], &c[1], BEL).g(12).dec(|_, h| (h.n[2] > 0.5).then_some(p3(0xe0605a, 0xb03a40, 0x702028))));
    for sg in [-1.0, 1.0] {
        let k = |x: f64, y: f64, z: f64| add(Hc, [x, y * sg, z]);
        P.push(
            guscio(
                &[
                    k(4.6, 2.0, 3.6),
                    k(4.0, 4.4, 3.0),
                    k(-4.0, 2.4, 4.0),
                    k(-4.0, 6.2, 3.2),
                    k(-4.0, 3.6, 6.0),
                    k(3.0, 2.6, 5.0),
                ],
                Cp,
            )
            .g(2),
        );
        P.push(cuneo(k(-3.0, 3.8, 4.0), k(-7.6, 5.4, 6.2), [1.5, 1.5], [1.2, 1.2], 0.5, HN2).g(13));
        P.push(cuneo(k(-7.0, 5.2, 5.8), k(-11.6, 6.0, 9.6), [1.25, 1.2], [0.3, 0.3], 0.4, HN2).g(13));
        P.push(cuneo(k(10.4, 2.6, -1.4), k(10.6, 2.8, -3.6), [0.8, 0.7], [0.2, 0.2], 0.2, HN2).g(2));
    }
    if apre {
        // la fiammata: tronchi di piramide sempre più larghi, poi tre lingue
        const F1: Pal = p3(EM | 0xffffff, EM | 0xffffff, EM | 0xfff6b0);
        const F2: Pal = p3(EM | 0xfff6b0, EM | 0xffe678, EM | 0xffc845);
        const F3: Pal = p3(EM | 0xffc845, EM | 0xffa030, EM | 0xf4701e);
        const F4: Pal = p3(EM | 0xff9a3a, EM | 0xf4601e, EM | 0xd8400e);
        let k = |x: f64, y: f64, z: f64| add(Hc, [x, y, z - 2.6]);
        P.push(cuneo(k(9.0, 0.0, 0.0), k(16.0, 0.0, 0.4), [1.0, 1.0], [2.2, 2.4], 0.7, F1).g(14));
        P.push(cuneo(k(15.0, 0.0, 0.3), k(21.5, 0.0, 0.8), [2.4, 2.7], [4.0, 4.4], 1.4, F2).g(14));
        P.push(cuneo(k(20.5, 0.0, 0.7), k(26.0, 0.0, 1.0), [4.2, 4.7], [3.6, 4.0], 1.6, F3).g(14));
        // il primo sbuffo è più corto
        let c = if f % 4 == 2 { 3.0 } else { 0.0 };
        for (y, z, l) in [(0.0, 2.6, 34.0 - c), (3.0, -1.4, 31.0 - c), (-3.0, -1.0, 31.5 - c)] {
            P.push(cuneo(k(24.5, y * 0.55, 0.9 + z * 0.4), k(l, y, 1.0 + z), [2.4, 2.4], [0.3, 0.3], 0.8, F4).g(14));
        }
    }
    // zampe da lucertola: la coscia esce di lato, il ginocchio sta in alto e in fuori, il piede a terra
    for (i, (x0, sg, ph, fore)) in
        [(13.0, 1.0, q, true), (-12.0, 1.0, q + 0.5, false), (13.0, -1.0, q + 0.5, true), (-12.0, -1.0, q, false)]
            .into_iter()
            .enumerate()
    {
        let g = 30 + i as i32;
        let (fw, up) = passo_o_fermo(v, ph, 0.46, 11.0, 3.2);
        let hip = [x0, wig(x0) + 4.4 * sg, 9.6 + su];
        let ft = [x0 + fw + if fore { 3.6 } else { -0.6 }, 13.6 * sg, 1.2 + up];
        // il ginocchio resta in alto e in fuori; coscia e stinco non si allungano
        let kn = ik(hip, ft, 8.8, 11.2, [if fore { 0.15 } else { -0.15 }, 0.7 * sg, 1.0]);
        P.push(osso(hip, add(kn, [0.0, 0.6 * sg, 0.2]), [4.6, 3.6], [3.0, 2.4], Cp).g(g));
        P.push(osso(add(ft, [-0.4, 0.0, 0.4]), add(kn, [0.0, -0.3 * sg, 1.0]), [1.5, 1.2], [3.7, 3.4], Cp).g(g));
        // lo spuntone del ginocchio, in su e all'indietro
        P.push(
            cuneo(add(kn, [-1.0, 0.8 * sg, 0.6]), add(kn, [-3.8, 1.8 * sg, 5.2]), [1.7, 1.4], [0.3, 0.3], 0.4, HN2)
                .g(3),
        );
        // piede a cuneo, tre unghie chiare; in aria punta un po' in giù
        let (sp, cp) = (0.3 * ((up - 0.8) / 2.4).clamp(0.0, 1.0)).sin_cos();
        let piede = |p: V3| add(ft, [p[0] * cp + p[2] * sp, p[1], p[2] * cp - p[0] * sp]);
        let c = [sez(-3.0, [2.0, 0.0, -1.1], [1.2, 2.2, 2.4]), sez(3.8, [0.6, -0.4, -1.1], [2.0, 3.6, 3.8])]
            .map(|s| s.map(piede));
        P.push(tronco(&c[0], &c[1], Cp).g(g));
        for d in [-2.4, 0.0, 2.4] {
            P.push(
                cuneo(piede([3.0, d, -0.1]), piede([6.8, d * 1.25, -0.9]), [1.1, 1.1], [0.3, 0.3], 0.3, HN2).g(g + 10),
            );
        }
    }
    // coda: quattro tronchi che si assottigliano, poi la vanga
    let nodo =
        |u: f64| [-17.0 - 30.0 * u, wig(-17.0 - 30.0 * u) * (1.0 + 2.2 * u), 10.0 - 6.0 * u + sin(u * 3.0) * 1.2];
    let mut tp = s[0];
    let us = [0.24, 0.5, 0.76, 1.0];
    for (i, u) in us.into_iter().enumerate() {
        let (c, r) = (nodo(u), 4.4 - u * 3.5);
        let n = anello(c[0], c[1], [c[2] + r * 1.05, c[2] + r * 0.1, c[2] - r], [r * 0.35, r * 1.12, r * 0.75]);
        P.push(tronco(&tp, &n, Cp).g(1).dec(pancia([7.0, 5.4, 4.0, 0.0][i])));
        tp = n;
    }
    for (u, h) in [(0.2, 3.2), (0.46, 2.6)] {
        let c = nodo(u);
        let z = c[2] + (4.4 - u * 3.5) * 0.95 + su;
        let c = add(c, [0.0, 0.0, su]);
        P.push(
            guscio(
                &[
                    add(c, [h * 0.6, 0.0, z - c[2]]),
                    add(c, [-h * 0.6, 0.0, z - c[2]]),
                    [c[0], c[1] + 0.9, z - 0.4],
                    [c[0], c[1] - 0.9, z - 0.4],
                    [c[0] - h * 0.7, c[1], z + h],
                ],
                HN2,
            )
            .g(3),
        );
    }
    let c = add(nodo(1.0), [0.0, 0.0, su]);
    let k = |x: f64, y: f64, z: f64| add(c, [x, y, z]);
    P.push(
        guscio(
            &[
                k(2.4, 0.0, 0.0),
                k(-1.6, 0.0, 3.8),
                k(-1.6, 0.0, -3.4),
                k(-0.8, 1.6, 0.0),
                k(-0.8, -1.6, 0.0),
                k(-7.6, 0.0, 0.4),
            ],
            HN2,
        )
        .g(15),
    );
    // ali da drago a metà schiena, dietro il pilota (che siede alla base del collo): braccio, polso e tre
    // dita che reggono la membrana col bordo a punte; non entrano mai nelle gambe
    // il colpo in giù è più rapido della risalita; dal polso in là la membrana resta indietro e frusta
    let flap = 0.76 + 0.44 * (a + 0.35 * a.cos()).sin();
    let frusta = -0.3 * onda(0.02);
    let (sa, ca) = flap.sin_cos();
    for (w, sg) in [-1.0, 1.0].into_iter().enumerate() {
        let sh0 = [1.0, wig(1.0) + 4.4 * sg, 15.4 + su];
        // nel piano dell'ala: x lungo il corpo, r verso la punta
        let wp = |p: [f64; 2]| add(sh0, [p[0], sg * p[1] * ca, p[1] * sa]);
        let ala = Fm { o: sh0, ax: [[1.0, 0.0, 0.0], [0.0, -sg * sa, ca], [0.0, sg * ca, sa]], k: 1.0 };
        let o = PrOpt { ax: Some(ala.ax), pc: sh0, ..PO };
        let (el, wr) = ([2.0, 7.5], [-0.5, 15.0]);
        let tips = [[-5.0, 21.5], [-12.5, 18.5], [-14.5, 9.5]];
        // fra una punta e l'altra il bordo rientra
        let ri = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|i| (a[i] + b[i]) * 0.36 + wr[i] * 0.28);
        let (n0, n1) = (ri(tips[0], tips[1]), ri(tips[1], tips[2]));
        let g = 16 + w as i32;
        // la cerniera è la linea dal polso all'ultimo dito: la membrana resta attaccata
        let (cer, giro) = (wp(wr), attorno(sub(wp(tips[2]), wp(wr)), -sg * frusta));
        let fuori = |p: [f64; 2]| muovi_pt(wp(p), giro, cer, [0.0; 3]);
        for t in [[wr, tips[0], n0], [wr, n0, tips[1]], [wr, tips[1], n1], [wr, n1, tips[2]]] {
            let mut p = pr(&t, 0.3, WG, o).g(g);
            muovi(&mut p, giro, cer, [0.0; 3]);
            P.push(p);
        }
        P.push(pr(&[[0.0, 0.0], el, wr, tips[2], [-9.0, 1.5]], 0.3, WG, o).g(g));
        P.push(osso(wp([0.0, -1.0]), wp([el[0], el[1] + 0.6]), [1.9, 1.6], [1.4, 1.3], Cp).g(g));
        P.push(osso(wp(el), wp([wr[0], wr[1] + 0.8]), [1.4, 1.3], [1.1, 1.0], Cp).g(g));
        for t in tips {
            P.push(osso(wp(wr), fuori(t), [0.8, 0.7], [0.3, 0.35], Cp).g(g));
        }
        P.push(osso(wp(wr), fuori([wr[0] + 3.2, wr[1] + 2.4]), [0.9, 0.8], [0.2, 0.2], HN2).g(g));
    }
    let rx = 8.0;
    let ry = wig(rx);
    P.push(Fm::su([rx, ry, 16.0 + su], [0.0, 0.0, 1.0]).fr(
        0.0,
        [5.0, 5.8, 0.0],
        2.2,
        [4.2, 4.4, 0.0],
        1.2,
        p3(0x7a5030, 0x5a3820, 0x2a1a10),
    ));
    rider(
        &mut P,
        Rider {
            // il bacino prende metà del colpo, il busto si chiude dopo
            hip: [rx, ry, 19.4 + 0.45 * su],
            lean: 0.5 - 0.05 * (2.0 * (a - 0.3 * TAU)).cos(),
            c: PIL,
            hands: Some([[rx + 8.6, ry - 3.0, 20.6 + su], [rx + 8.6, ry + 3.0, 20.6 + su]]),
            knees: Some([[rx + 5.4, ry - 8.4, 15.8 + su], [rx + 5.4, ry + 8.4, 15.8 + su]]),
            feet: [[rx + 3.6, ry - 9.0, 11.0 + su], [rx + 3.6, ry + 9.0, 11.0 + su]],
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

// —— orsogufo ——
// creatura del fantasy classico: un orso scuro e massiccio con addosso un mantello di penne grandi, spalle
// più alte dei fianchi, niente collo; testa a blocco da gufo reale (maschera chiara in due facce, becco a
// piramide, sopracciglia e ciuffi in un solo gesto a V), gorgiera a denti sul petto, zampone con artigli chiari
fn orsogufo(C: u32, f: u32, v: u64) -> Vec<Prim> {
    const FUR: Pal = p3(0x74553f, 0x4e392a, 0x2a1d15);
    const FEA: Pal = p3(0xdca868, 0xb07c48, 0x664526);
    const FED: Pal = p3(0xa87a4e, 0x7e5636, 0x46301e);
    // le penne scuriscono verso il bacino: ambra, bruno rossiccio, bruno quasi come il pelo
    const RUS: Pal = p3(0xa4663c, 0x7c472b, 0x48291c);
    const RUD: Pal = p3(0x865438, 0x5e3a29, 0x362119);
    const TIR: Pal = p3(0xdc9c60, 0xb0723e, 0x6c4428);
    const TID: Pal = p3(0xb47a4c, 0x865434, 0x4e3020);
    const TIP: Pal = p3(0xf6d8a4, 0xdcae74, 0x8a6238);
    const BRE: Pal = p3(0xf4f0e6, 0xd2ccbe, 0x8a8476);
    const BRD: Pal = p3(0xcac4b6, 0xa49c8e, 0x5e584e);
    const FACE: Pal = p3(0xfaeed6, 0xe6d4b0, 0xa8946e);
    const BROW: Pal = p3(0x6a5038, 0x4a3424, 0x221810);
    const BEAK: Pal = p3(0x8a8c94, 0x565860, 0x26282e);
    const CLAW: Pal = p3(0xf8f2e6, 0xd8d0be, 0x7a7262);
    const EYE: Pal = Pal::one(0xffb52e);
    let Cp = pal(C);
    // galoppo d'orso a falcate ampie: dietro sinistra (0), dietro destra (0,1), davanti destra (0,38),
    // davanti sinistra (0,48), poi in volo (0,81-1). Il corpo sta in alto a metà del volo, raccolto, e in
    // basso quando è tutto disteso; il muso scende sull'appoggio davanti e sale sulla spinta dietro; la
    // testa bassa ciondola in ritardo e le penne arrivano ancora dopo, dalle spalle verso la groppa. Il
    // corpo si disegna fermo e poi si muove (con piume e pilota); le zampe restano piantate a terra mentre
    // ci passa sopra
    let q = f as f64 / 8.0;
    let a = q * TAU;
    // il corpo è lungo: il bacino sta `LU` più indietro delle spalle di un orso tozzo, e tutto è spostato
    // avanti di `AV` per restare al centro
    const LU: f64 = 17.0;
    const AV: f64 = LU * 0.45;
    let m = moto(v);
    let onda = |x: f64| m * (a - x * TAU).cos();
    const QUOTA: f64 = 1.8;
    let body_t = [AV, 0.0, 1.6 * onda(0.9) + QUOTA];
    let body_r = rot_ypr(0.03 * a.sin(), 0.055 * onda(0.6), 0.04 * a.sin());
    let body_pv = [-2.0 - LU * 0.45, 0.0, 20.0];
    // la schiena si piega in due punti, dietro le spalle e alle reni, e il bacino scorre avanti quando
    // le zampe si raccolgono e indietro quando il corpo si distende
    let flex = 0.09 * onda(0.42);
    let (spalle, bacino) = (rot_ypr(0.0, -flex, 0.0), rot_ypr(0.0, flex, 0.0));
    let (spalle_pv, reni) = ([-2.0, 0.0, 20.0], [-8.0 - LU * 0.55, 0.0, 22.0]);
    let scorre = [1.5 * onda(0.92), 0.0, 0.0];
    // la testa ciondola e annuisce dopo il corpo
    let head_r = rot_ypr(0.16 * (a - 0.9).sin(), 0.08 * onda(0.7) - 0.05, 0.05 * (a - 0.9).sin());
    let head_pv = [8.0, 0.0, 26.0];
    // dietro le reni il bacino, davanti spalle e testa, in mezzo la schiena con sella e pilota
    let piega = |x: f64| {
        if x < reni[0] {
            (bacino, reni, scorre)
        } else if x > 2.0 {
            (spalle, spalle_pv, [0.0; 3])
        } else {
            (AX, reni, [0.0; 3])
        }
    };
    let corpo = |x: V3| {
        let (r, pv, t) = piega(x[0]);
        muovi_pt(muovi_pt(x, r, pv, t), body_r, body_pv, body_t)
    };
    let muovi_forma = |p: &mut Prim, x: f64| {
        let (r, pv, t) = piega(x);
        mv(p, r, pv, t);
        mv(p, body_r, body_pv, body_t);
    };
    let davanti = |x: V3| muovi_pt(muovi_pt(x, spalle, spalle_pv, [0.0; 3]), body_r, body_pv, body_t);
    let capo = |x: V3| davanti(muovi_pt(x, head_r, head_pv, [0.0; 3]));
    // le penne: su quando il corpo ricade, giù quando risale; più sono indietro e più tardi arrivano
    let sw = |x: f64| onda(0.02 + (10.0 - x) * 0.006);
    let mut P = vec![];
    // l'orso: groppa bassa e larga, pancia, petto
    let s = [
        (-20.0 - LU, [23.4, 17.6, 10.4], [4.4, 8.0, 5.6]),
        (-11.0 - LU, [27.4, 20.0, 7.4], [6.0, 11.0, 7.4]),
        (-7.0 - LU * 0.5, [27.4, 20.6, 9.4], [5.6, 9.4, 6.2]),
        (0.0, [30.0, 20.0, 7.0], [6.0, 10.2, 6.8]),
        (12.0, [29.0, 19.0, 8.4], [5.0, 9.6, 5.6]),
    ]
    .map(|(x, z, w): (f64, V3, V3)| sez(x, z, w).map(corpo));
    for i in 0..4 {
        P.push(tronco(&s[i], &s[i + 1], FUR).g(1));
    }
    P.push(
        cuneo(corpo([-17.0 - LU, 0.0, 18.6]), corpo([-22.6 - LU, 0.0, 19.6]), [3.0, 3.2], [1.5, 1.7], 0.9, FUR).g(1),
    );
    // il mantello: un tetto di penne dalle spalle fino all'attacco delle cosce, a sezioni comuni che
    // seguono la schiena quando si piega
    let s = [
        (12.5, [33.6, 23.6, 17.5], [4.8, 9.8, 8.6]),
        (2.0, [32.6, 23.4, 17.0], [5.6, 11.8, 11.4]),
        (-10.0, [30.6, 23.0, 17.4], [5.8, 11.4, 11.2]),
        (-17.4, [29.4, 22.6, 17.6], [6.0, 11.2, 11.0]),
        (-24.6, [28.6, 21.8, 18.0], [6.0, 11.5, 11.2]),
        (-31.0, [27.0, 21.2, 19.0], [5.4, 10.6, 10.4]),
    ]
    .map(|(x, z, w): (f64, V3, V3)| sez(x, z, w).map(corpo));
    for (i, p) in [FEA, FEA, RUS, RUS, RUD].into_iter().enumerate() {
        P.push(tronco(&s[i], &s[i + 1], p).g(1));
    }
    // dal mantello alla nuca, senza collo
    let mut nk = vec![];
    for sg in [-1.0, 1.0] {
        for (x, y, z) in [(4.0, 5.0, 33.0), (7.0, 10.0, 24.0), (13.0, 7.0, 18.0)] {
            nk.push(davanti([x, y * sg, z]));
        }
        for (x, y, z) in [(10.0, 5.0, 37.0), (11.0, 8.4, 31.0), (15.0, 6.0, 25.0)] {
            nk.push(capo([x, y * sg, z]));
        }
    }
    P.push(guscio(&nk, FEA).g(1));
    // una penna: lama larga con la punta chiara
    let penna = |P: &mut Vec<Prim>, g: i32, a: V3, b: V3, largo: V3, m: f64, p: Pal, t: Pal| {
        let z = nrm(sub(b, a));
        let y = nrm(sub(largo, mul(z, dot(largo, z))));
        let f = Fm { o: a, ax: [cross(y, z), y, z], k: 1.0 };
        let l = len(sub(b, a));
        let mut v = vec![];
        for (k, w, s) in [(0.0, m * 0.7, 0.9), (l * 0.62, m, 0.9), (l, m * 0.25, 0.3)] {
            for (i, j) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                v.push(f.w([s * i, w * j, k]));
            }
        }
        let mut p = dl(guscio(&v, p), f, move |L, _| (L[2] > l * 0.7).then_some(t)).g(g);
        // ogni penna si muove col pezzo di tronco da cui nasce
        muovi_forma(&mut p, a[0]);
        P.push(p);
    };
    // file di penne sui fianchi, dalle spalle all'anca: grandi e ambra davanti, più corte, rade e
    // scure verso il bacino, dove l'orlo resta a punte
    let tinta = |i: usize| match i {
        0 | 2 => (FED, TIP),
        1 | 3 => (FEA, TIP),
        4 => (RUS, TIP),
        5 | 6 => (RUS, TIR),
        _ => (RUD, TID),
    };
    for sg in [-1.0, 1.0] {
        for (i, (x, y, z, l)) in [
            (10.6, 9.0, 21.6, 1.0),
            (5.0, 10.0, 21.3, 1.0),
            (-0.6, 10.0, 21.0, 1.0),
            (-6.2, 10.0, 20.8, 1.0),
            (-12.0, 10.0, 20.8, 0.96),
            (-18.0, 10.0, 20.8, 0.86),
            (-24.0, 10.2, 20.8, 0.8),
            (-29.6, 9.8, 21.0, 0.66),
        ]
        .into_iter()
        .enumerate()
        {
            let b0 = [x, y * sg, z];
            let b1 = add(b0, mul([-5.4 - i as f64 * 0.5, 3.0 * sg, -9.6 + i as f64 * 0.5 + sw(x) * 1.1], l));
            let (p, t) = tinta(i);
            penna(&mut P, 20, b0, b1, [1.0, 0.0, 0.0], 3.2, p, t);
        }
        for (i, (x, y, z, l)) in [
            (8.6, 8.6, 26.6, 1.0),
            (3.0, 9.0, 26.4, 1.0),
            (-2.6, 9.0, 26.0, 1.0),
            (-8.4, 9.0, 25.6, 1.0),
            (-14.4, 8.8, 25.4, 1.0),
            (-20.6, 8.8, 25.0, 0.9),
            (-27.0, 8.6, 24.2, 0.8),
        ]
        .into_iter()
        .enumerate()
        {
            let b0 = [x, y * sg, z];
            let b1 = add(b0, mul([-5.0 - i as f64 * 0.5, 4.4 * sg, -7.4 + i as f64 * 0.3 + sw(x) * 0.9], l));
            let (p, t) = tinta(i + 1);
            penna(&mut P, 21, b0, b1, [1.0, 0.0, 0.0], 3.1, p, t);
        }
    }
    // sulla schiena, dietro la sella, a tegole
    for (x, y, z, l, p, t) in [
        (-12.0, 3.4, 30.6, 11.0, FED, TIP),
        (-12.0, -3.4, 30.6, 11.0, FED, TIP),
        (-17.4, 0.0, 30.0, 11.0, RUS, TIR),
        (-17.4, 4.8, 28.6, 10.0, RUS, TIR),
        (-17.4, -4.8, 28.6, 10.0, RUS, TIR),
        (-23.0, 3.6, 29.2, 10.0, RUD, TID),
        (-23.0, -3.6, 29.2, 10.0, RUD, TID),
        (-28.6, 0.0, 28.2, 8.6, RUS, TIR),
        (-28.6, 6.2, 26.2, 7.6, RUD, TID),
        (-28.6, -6.2, 26.2, 7.6, RUD, TID),
    ] {
        let b0 = [x, y, z];
        penna(&mut P, 20, b0, add(b0, [-l, y * 0.1, (x + 14.0) * 0.16 + sw(x) * 1.0]), [0.0, 1.0, 0.0], 3.3, p, t);
    }
    // due ali alzate dietro il pilota, una per lato, lungo il manto: lame lunghe a ventaglio, via via
    // più corte e più inclinate all'indietro
    for sg in [-1.0, 1.0] {
        for (i, (x, y, z, l, k)) in [
            (-11.6, 5.8, 28.6, 26.0, 0.66),
            (-15.6, 7.0, 28.0, 24.5, 0.88),
            (-19.6, 7.8, 27.0, 20.5, 1.08),
            (-23.0, 8.2, 26.0, 16.0, 1.26),
        ]
        .into_iter()
        .enumerate()
        {
            // la punta frusta: le lame dietro seguono quelle davanti
            let k: f64 = k - 0.09 * onda(0.12 + 0.05 * i as f64);
            let b0 = [x, y * sg, z];
            penna(
                &mut P,
                if sg < 0.0 { 22 } else { 23 },
                b0,
                add(b0, [-l * k.sin(), l * 0.26 * sg, l * k.cos()]),
                [k.cos(), 0.0, k.sin()],
                2.7,
                [FEA, FED, RUS, RUS][i],
                [TIP, TIP, TIP, TIR][i],
            );
        }
    }
    let r0 = P.len();
    // il bavaglio: tre lunghi denti di penne grigie sotto il becco
    for (y, z, l, p) in [(-5.2, 21.0, 13.0, BRD), (5.2, 21.0, 13.0, BRD), (0.0, 22.5, 17.0, BRE)] {
        let b0 = [12.6 - abs(y) * 0.2, y, z];
        let on = 0.9 * onda(0.75 + abs(y) * 0.01);
        let m = cuneo(b0, add(b0, [3.0 + on, y * -0.12, -l * 0.6]), [3.4, 4.4], [2.6, 3.6], 1.0, p).g(24);
        let e0 = add(b0, [3.0 + on, y * -0.12, -l * 0.6]);
        P.push(m);
        P.push(cuneo(e0, add(b0, [1.6 + on * 1.6, y * -0.2, -l]), [2.6, 3.6], [0.5, 0.6], 1.0, p).g(24));
    }
    for p in &mut P[r0..] {
        muovi_forma(p, 12.0);
    }
    // la testa: un blocco, la maschera chiara in due facce piegate sul becco
    let Hc = [15.0, 0.0, 31.0];
    let h0 = P.len();
    let h = Fm::su(Hc, [0.0, 0.0, 1.0]);
    let c = [
        sez(-7.0, [6.6, 0.6, -5.6], [4.6, 7.8, 5.8]),
        sez(0.0, [8.0, 0.4, -7.0], [5.4, 9.6, 6.8]),
        sez(5.0, [6.6, 0.2, -6.4], [4.8, 8.8, 5.8]),
    ]
    .map(|s| s.map(|p| h.w(p)));
    P.push(tronco(&c[0], &c[1], FEA).g(2));
    P.push(tronco(&c[1], &c[2], FEA).g(2));
    let volto = move |L: V3, _: V3| {
        let y = abs(L[1]);
        // occhi ambra con la barra scura; attorno alla maschera l'orlo di penne scure
        if L[2] > -1.2 && L[2] < 2.8 && y > 2.2 && y < 6.0 {
            return Some(if y > 3.2 && y < 4.9 { OCC } else { EYE });
        }
        (y > 7.2 || L[2] < -5.8).then_some(FED)
    };
    for sg in [-1.0, 1.0] {
        let k = |x: f64, y: f64, z: f64| add(Hc, [x, y * sg, z]);
        let m = [
            k(6.6, 0.0, 5.4),
            k(9.8, 0.0, -3.0),
            k(7.4, 0.0, -8.4),
            k(3.0, 5.6, 6.4),
            k(4.4, 8.8, 2.6),
            k(5.4, 8.6, -3.2),
            k(6.0, 4.4, -8.0),
            k(2.0, 0.0, 5.4),
            k(2.0, 0.0, -8.4),
            k(2.0, 5.6, 5.0),
            k(2.0, 8.4, -2.0),
            k(2.0, 4.4, -8.0),
        ];
        P.push(dl(guscio(&m, FACE), h, volto).g(2));
        // la V: il sopracciglio parte dal becco e finisce nel ciuffo
        P.push(
            guscio(
                &[
                    k(10.0, 0.2, 1.8),
                    k(9.4, 0.2, 4.2),
                    k(6.4, 0.2, 5.4),
                    k(7.2, 7.0, 4.8),
                    k(4.4, 7.6, 8.4),
                    k(1.6, 4.4, 8.6),
                    k(1.6, 8.8, 5.0),
                    k(6.6, 6.0, 3.4),
                ],
                BROW,
            )
            .g(25),
        );
        P.push(
            guscio(
                &[
                    k(5.8, 6.6, 5.0),
                    k(3.6, 4.0, 7.4),
                    k(0.2, 5.0, 7.2),
                    k(1.4, 9.4, 5.0),
                    k(-1.0, 8.6, 15.0),
                    k(-1.8, 7.8, 14.6),
                ],
                BROW,
            )
            .g(25),
        );
    }
    let k = |x: f64, y: f64, z: f64| add(Hc, [x, y, z]);
    P.push(
        guscio(
            &[
                k(9.4, 0.0, 2.2),
                k(8.6, 2.0, 0.4),
                k(8.6, -2.0, 0.4),
                k(8.8, 1.7, -3.6),
                k(8.8, -1.7, -3.6),
                k(12.6, 0.0, -1.0),
                k(12.0, 0.0, -5.4),
            ],
            BEAK,
        )
        .g(26),
    );
    for p in &mut P[h0..] {
        mv(p, head_r, head_pv, [0.0; 3]);
        muovi_forma(p, head_pv[0]);
    }
    // gualdrappa, sella e pilota
    let r0 = P.len();
    gualdrappa(&mut P, [-10.5, 0.4], [32.8, 23.4], [6.4, 11.4], Cp);
    P.push(Fm::su([-4.0, 0.0, 31.6], [0.0, 0.0, 1.0]).fr(0.0, [5.0, 4.8, 0.0], 1.6, [4.2, 4.0, 0.0], 1.0, KB));
    for p in &mut P[r0..] {
        muovi_forma(p, 0.0);
    }
    in_sella(
        &mut P,
        // le mani stanno sulla schiena, non sul bacino che scorre
        |x| corpo([x[0].max(reni[0]), x[1], x[2]]),
        QUOTA,
        0.07 * onda(0.7),
        Rider {
            hip: [-5.0, 0.0, 33.0],
            lean: 0.55,
            c: PIL,
            hands: Some(sym([4.5, 3.2, 34.0])),
            knees: Some(sym([0.0, 10.0, 29.0])),
            feet: sym([-3.0, 11.0, 23.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    for sg in [-1.0, 1.0] {
        P.push(tubo(corpo([4.5, 3.2 * sg, 34.0]), capo(add(Hc, [8.6, 2.0 * sg, -2.0])), 0.4, LE));
    }
    // zampe d'orso tozze: piantate a terra mentre il corpo ci passa sopra, ginocchio e gomito che si
    // piegano davvero (le ossa non si allungano)
    for (i, (hx, y, ph, fore)) in
        [(-10.0 - LU, 7.2, 0.0, false), (-10.0 - LU, -7.2, 0.9, false), (9.0, -7.6, 0.62, true), (9.0, 7.6, 0.52, true)]
            .into_iter()
            .enumerate()
    {
        let g = 30 + i as i32;
        let hip = corpo([hx, y, 14.0]);
        let (fw, up) = passo_o_fermo(v, q + ph, 0.33, 25.0, if fore { 7.0 } else { 6.5 });
        let ft = [hx + AV + if fore { 0.4 } else { 0.0 } + fw, y * 1.05, 1.6 + up];
        let (l1, l2) = if fore { (10.9, 10.5) } else { (10.3, 9.9) };
        let k = ik(hip, ft, l1, l2, if fore { [-1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0] });
        let coscia = if fore { [5.4, 5.2] } else { [6.6, 5.4] };
        gamba(
            &mut P,
            g,
            hip,
            k,
            ft,
            &Zampa { coscia, gin: 3.0, cav: 2.9, orlo: 0.0, zoc: 0.0, gira: if fore { 0.12 } else { 0.0 } },
            FUR,
        );
        // zampona a cuneo; in aria punta un po' in giù
        let (sp, cp) = (0.4 * ((up - 1.0) / 5.5).clamp(0.0, 1.0)).sin_cos();
        let piede = |p: V3| add(ft, [p[0] * cp + p[2] * sp, p[1], p[2] * cp - p[0] * sp]);
        let c = [sez(-4.0, [3.6, 0.6, -1.6], [3.0, 4.0, 3.8]), sez(5.6, [0.9, -0.5, -1.6], [3.6, 5.0, 4.8])]
            .map(|s| s.map(piede));
        P.push(tronco(&c[0], &c[1], FUR).g(g));
        for d in [-3.2, 0.0, 3.2] {
            P.push(
                cuneo(piede([4.6, d, 0.0]), piede([10.2, d * 1.12, -1.3]), [1.7, 1.35], [0.4, 0.35], 0.4, CLAW)
                    .g(g + 10),
            );
        }
    }
    P
}
