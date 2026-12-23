//! Skin piccole a zampe, pinne e ali, più Patrick e la Signorina.

use super::solidi::{dl, guscio, Fm};
use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "patrick" => patrick,
        "signorina" => signorina,
        "tartaruga" => tartaruga,
        "lumaca" => lumaca,
        "papera" => papera,
        "pesce" => pesce,
        "pinguino" => pinguino,
        _ => return None,
    })
}

/// pilota con la tuta chiara, per chi cavalca un animale con la sella colorata
const PIL: u32 = 0xf4f6f8;

// —— scolpire: solidi convessi a facce piane, nella lingua del pilota ——
/// [`guscio`] coi punti dati nel riferimento `f`.
fn gus(f: Fm, pts: &[V3], p: Pal) -> Prim {
    guscio(&pts.iter().map(|v| f.w(*v)).collect::<Vec<_>>(), p)
}
/// Riferimento con origine `o` e assi `ax`: gli stessi assi che si darebbero a [`Prim::ax`].
fn rif(o: V3, ax: M3) -> Fm {
    Fm { o, ax, k: 1.0 }
}
/// Come [`gus`], ma ogni punto con y diversa da zero vale anche dall'altro lato.
fn doppio(f: Fm, pts: &[V3], p: Pal) -> Prim {
    let v: Vec<V3> = pts.iter().flat_map(|q| [*q, [q[0], -q[1], q[2]]]).collect();
    let v: Vec<V3> = v.iter().enumerate().filter(|(i, q)| i % 2 == 0 || q[1] != 0.0).map(|(_, q)| *q).collect();
    gus(f, &v, p)
}
/// Una sezione di corpo alla quota `x` lungo la schiena: mezza larghezza, schiena, pancia. Lo
/// spigolo sta sopra la metà del fianco: sopra prende luce, sotto resta nel tono medio.
fn sez(x: f64, w: f64, su: f64, giu: f64) -> [V3; 4] {
    [[x, w * 0.5, su], [x, w, su * 0.3], [x, w * 0.84, -giu * 0.55], [x, w * 0.42, -giu]]
}
/// Il pezzo di corpo tra due sezioni, ognuna nel suo riferimento. Due pezzi vicini usano la stessa
/// sezione: comunque si pieghi la schiena non si apre mai una fessura.
fn tronco(a: (Fm, [V3; 4]), z: (Fm, [V3; 4]), p: Pal) -> Prim {
    let v: Vec<V3> = [a, z]
        .iter()
        .flat_map(|(f, s)| s.iter().flat_map(|q| [f.w(*q), f.w([q[0], -q[1], q[2]])]).collect::<Vec<_>>())
        .collect();
    gus(rif([0.0; 3], AX), &v, p)
}
/// Osso da `a` a `z` come tronco smussato: mezze misure (avanti, fianco) ai due capi, che spuntano
/// di `oa` e `oz` oltre l'articolazione per non lasciare fessure quando si piega.
fn osso(a: V3, z: V3, ra: [f64; 2], rz: [f64; 2], oltre: [f64; 2], p: Pal) -> Prim {
    ossog(0.16, a, z, ra, rz, oltre, p)
}
/// Come [`osso`], girato di `giro` attorno a sé: un fianco dritto cadrebbe sulla soglia tra due
/// toni e verrebbe tutto a quadretti, quindi ogni arto gira quanto basta a starne lontano.
fn ossog(giro: f64, a: V3, z: V3, ra: [f64; 2], rz: [f64; 2], oltre: [f64; 2], p: Pal) -> Prim {
    let f = Fm::su(z, sub(a, z));
    let f = rif(f.o, mat(rot_z(giro), f.ax));
    let sm = 0.45 * ra[0].min(ra[1]).min(rz[0]).min(rz[1]);
    f.fr(-oltre[1], [rz[0], rz[1], 0.0], len(sub(a, z)) + oltre[0], [ra[0], ra[1], 0.0], sm, p)
}
/// Occhio a barretta come quelli del pilota, dipinto sulle facce laterali della testa.
const OCC: Pal = Pal::one(0x1c1822);
/// Giunte scure lungo gli spigoli veri di un solido: larghe `w`, seguono la forma comunque si muova.
fn giunte(o: Prim, w: f64, p: Pal) -> Prim {
    let Shape::H { planes, .. } = &o.shape else { return o };
    let planes = planes.clone();
    o.dec(move |L, h| {
        let vicino = planes.iter().any(|(n, d)| {
            let k = dot(*n, h.n);
            k < 0.999 && (d - dot(*n, L)) < w * (1.0 - k * k).max(0.0).sqrt()
        });
        vicino.then_some(p)
    })
}

// —— Patrick, la lepre ——
// lepre comune: pelo brizzolato (bruno, fulvo, grigio), petto e pancia chiari, orecchie lunghissime
// con la punta nera, zampe lunghe e magre
const FU: Pal = p3(0xbc9870, 0x8e6c4a, 0x4a3424);
const LT: Pal = p3(0xdcc29a, 0xb8986e, 0x6a5038);
const CR: Pal = p3(0xf6eee0, 0xe2d6c2, 0xa8987e);

fn patrick(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let ab = Abiti::da(v, f);
    // salto della lepre: le zampe dietro spingono (fino a 0,05), il corpo si allunga e vola (0,05-0,42),
    // atterrano prima le zampe davanti, una dopo l'altra (0,42-0,7), poi un volo breve con la schiena ad
    // arco e le zampe dietro si posano (0,8) davanti a dove erano le orme di quelle davanti. La testa resta
    // quasi ferma, le orecchie seguono in ritardo
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let a = q * TAU;
    let mut P = vec![];
    // 1 = tutto allungato (in volo), 0 = raccolto con la schiena ad arco
    let fermo = v & abiti::IN_PIEDI != 0;
    let ex = if fermo { 0.3 + 0.05 * a.cos() } else { 0.5 + 0.5 * (a - 0.25 * TAU).cos() };
    // i due voli: quello lungo, disteso, e quello corto, raccolto; ognuno un arco
    let arco = |da: f64, dura: f64| {
        let t = modp(q - da, 1.0) / dura;
        if t < 1.0 && !fermo {
            (PI * t).sin()
        } else {
            0.0
        }
    };
    let fly = arco(0.0, 0.48);
    let zc = 16.0 + 4.8 * fly + 1.2 * arco(0.62, 0.26);
    let pitch = if fermo { 0.05 } else { 0.17 * (a - 0.04 * TAU).cos() };
    let d = 12.0 + 5.0 * ex;
    let (sp, cp) = pitch.sin_cos();
    let pv = [-1.0 - d / 2.0 * cp, 0.0, zc - d / 2.0 * sp];
    let ch = [-1.0 + d / 2.0 * cp, 0.0, zc + d / 2.0 * sp];
    let mid = add(mul(add(pv, ch), 0.5), [0.0, 0.0, 1.0 + 3.0 * (1.0 - ex)]);
    let ang = |p0: V3, p1: V3| -(p1[2] - p0[2]).atan2(p1[0] - p0[0]);
    // schiena in tre masse: ogni pezzo finisce sulla stessa sezione da cui parte il vicino
    let colore = |n: V3| (n[2] < -0.42).then_some(CR);
    let (a0, a1) = (ang(pv, mid), ang(mid, ch));
    let (S, M, T) = (rif(pv, rot_y(a0)), rif(mid, rot_y(0.5 * (a0 + a1))), rif(ch, rot_y(a1)));
    let anelli = [
        (S, sez(-8.6, 3.6, 4.6, 3.0)),
        (S, sez(-2.0, 6.4, 8.2, 6.4)),
        (M, sez(0.0, 5.6, 7.0, 6.4)),
        (T, sez(1.0, 5.4, 6.4, 6.4)),
        (T, sez(7.4, 3.0, 3.6, 4.4)),
    ];
    for i in 0..4 {
        P.push(dl(tronco(anelli[i], anelli[i + 1], FU), M, move |_, n| colore(n)).g(1));
    }
    // testa: segue il petto ma assorbe metà del su e giù; cuneo lungo, muso squadrato
    let Hc = [ch[0] + 9.0, 0.0, 0.5 * (ch[2] + 6.5) + 0.5 * 22.5];
    P.push(osso(add(Hc, [-2.0, 0.0, -1.0]), add(ch, [3.0, 0.0, 1.0]), [3.4, 3.2], [4.6, 4.0], [0.0, 0.0], FU).g(2));
    let H = rif(Hc, rot_y(0.12));
    let muso = move |L: V3, n: V3| {
        if abs(n[1]) > 0.5 && abs(L[0] - 1.6) < 1.7 && abs(L[2] - 1.2) < 1.8 {
            return Some(if abs(L[0] - 1.9) < 0.8 { OCC } else { p3(0xf4bc4c, 0xe0a030, 0x7a5010) });
        }
        (n[2] < -0.42).then_some(CR)
    };
    P.push(
        dl(
            doppio(
                H,
                &[
                    [-6.0, 2.2, 3.6],
                    [-6.0, 3.2, 0.6],
                    [-5.4, 2.2, -3.0],
                    [0.0, 2.8, 5.2],
                    [0.0, 4.9, 1.6],
                    [0.0, 4.4, -2.4],
                    [0.0, 2.2, -4.2],
                ],
                FU,
            ),
            H,
            muso,
        )
        .g(2),
    );
    P.push(
        dl(
            doppio(
                H,
                &[
                    [0.0, 2.8, 5.2],
                    [0.0, 4.9, 1.6],
                    [0.0, 4.4, -2.4],
                    [0.0, 2.2, -4.2],
                    [8.6, 1.5, 0.8],
                    [8.8, 2.4, -0.8],
                    [8.6, 1.8, -3.6],
                ],
                FU,
            ),
            H,
            muso,
        )
        .g(2),
    );
    P.push(H.fr(-1.0, [0.9, 1.3, 8.6], 0.9, [0.8, 1.5, 8.2], 0.4, p3(0x6a4a40, 0x4a322c, 0x2a1c18)).g(2));
    for sg in [-1.0, 1.0] {
        // orecchie: lame larghe a due terzi, punta nera; all'indietro in volo, su all'atterraggio,
        // quella lontana un po' dopo
        let ea = 0.24 + 0.22 * (a - 0.9 - if sg > 0.0 { 0.45 } else { 0.0 }).sin();
        let e0 = add(Hc, [-2.4, 2.0 * sg, 3.0]);
        let e1 = add(e0, [-21.0 * ea.sin(), 4.6 * sg, 21.0 * ea.cos()]);
        let O = Fm::su(e0, sub(e1, e0));
        let punta = |L: V3, n: V3| {
            if L[2] > 17.0 {
                Some(BK)
            } else {
                (n[0] > 0.5).then_some(LT)
            }
        };
        P.push(dl(O.fr(0.0, [1.9, 1.3, 0.0], 13.0, [3.1, 1.5, 0.0], 0.8, FU), O, punta).g(8 + sg as i32));
        P.push(dl(O.fr(13.0, [3.1, 1.5, 0.0], 22.6, [1.0, 0.7, -0.6], 0.8, FU), O, punta).g(8 + sg as i32));
    }
    // coda a batuffolo: nera sopra, bianca sotto, sobbalza
    let Q = rif(add(pv, [-9.4, 0.0, 3.4 + 1.2 * (a - 2.0).sin()]), rot_y(0.5));
    P.push(Q.fr(-2.8, [1.8, 1.8, 0.0], 0.6, [2.9, 2.8, 0.0], 1.0, WT).g(10));
    P.push(Q.fr(0.6, [2.9, 2.8, 0.0], 3.0, [1.6, 1.6, 0.0], 1.0, BK).g(10));
    // dove sta un piede: appoggiato da `q0` per `sd` del giro (trascinato indietro dal suolo che
    // scorre), poi in aria ad arco fino al prossimo appoggio. Ritorna (punta, quanto ha spinto 0..1, in aria)
    let suolo = 50.0;
    // `tardi`: in aria il piede resta indietro (dietro, allungate in volo) o va subito avanti
    // (davanti, che cercano terra)
    let piede = |q0: f64, sd: f64, xl: f64, h: f64, tardi: bool| -> (V3, f64, bool) {
        let dq = modp(q - q0, 1.0);
        if fermo {
            ([xl - suolo * sd * 0.4, 0.0, 0.0], 0.0, false)
        } else if dq < sd {
            ([xl - suolo * dq, 0.0, 0.0], dq / sd, false)
        } else {
            let t = (dq - sd) / (1.0 - sd);
            let lv = xl - suolo * sd;
            let u = if tardi { ((t - 0.4) / 0.6).clamp(0.0, 1.0) } else { (t / 0.7).clamp(0.0, 1.0) };
            let s = u * u * (3.0 - 2.0 * u);
            let back = if tardi { 4.0 * (PI * (t / 0.5).min(1.0)).sin() } else { 0.0 };
            ([lv + (xl - lv) * s - back, 0.0, h * (PI * t).sin()], 1.0, true)
        }
    };
    let FD = p3(shade(FU.c[0], 0.9), shade(FU.c[1], 0.84), FU.c[2]);
    for (i, (sg, LP, rit)) in [(1.0, FD, 0.0), (-1.0, FU, 0.05)].into_iter().enumerate() {
        // dietro: anca → ginocchio avanti → garretto → piede lungo che si stacca dal tallone
        let hip = add(pv, [-1.5, 4.2 * sg, -2.5]);
        let (t0, pr_, air) = piede(0.8 + rit, 0.22, 0.0, 6.0, true);
        let toe = [t0[0] + 1.0, 4.6 * sg, t0[2] + 1.5];
        let fa = if air { 0.75 } else { 0.25 + 0.75 * pr_ };
        let ank = add(toe, [-8.2 * fa.cos(), 0.0, 8.2 * fa.sin()]);
        let kn = ik(hip, ank, 8.6, 8.8, [1.0, 0.0, 0.2]);
        let g = 12 + 2 * i as i32;
        P.push(ossog(0.65, hip, kn, [5.2, 3.0], [2.7, 2.0], [2.6, 1.2], LP).g(g));
        P.push(osso(kn, ank, [2.2, 1.8], [1.3, 1.3], [0.6, 0.9], LP).g(g));
        P.push(osso(ank, toe, [1.4, 1.5], [1.2, 1.8], [0.9, 1.0], LP).g(g));
        // davanti: spalla → gomito indietro → zampina; atterrano una dopo l'altra
        let sh = add(ch, [3.0, 2.8 * sg, -3.0]);
        let (pw, _, _) = piede(0.42 + rit * 1.6, 0.2, 13.5, 5.0, false);
        let pw = [pw[0], 3.0 * sg, pw[2] + 1.1];
        let el = ik(sh, pw, 7.8, 8.0, [-1.0, 0.0, 0.1]);
        P.push(osso(sh, el, [2.8, 1.9], [1.7, 1.5], [1.4, 0.8], LP).g(g + 1));
        P.push(osso(el, pw, [1.6, 1.4], [1.2, 1.2], [0.6, 0.4], LP).g(g + 1));
        P.push(rif(pw, AX).fr(-0.9, [2.2, 1.6, 0.8], 1.1, [1.3, 1.2, 0.2], 0.5, LT).g(g + 1));
    }
    // fazzoletto al collo che sventola
    let K = Fm::su(add(Hc, [-4.4, 0.0, -3.0]), [0.8, 0.0, 0.6]);
    P.push(K.fr(-1.6, [5.2, 5.0, 0.0], 1.4, [4.6, 4.4, 0.0], 1.9, Cp).g(3));
    let fl = (a - 1.0).sin();
    P.push(
        osso(
            add(Hc, [-5.0, -4.0, -3.2]),
            add(Hc, [-14.0, -6.4, -1.0 + fl * 2.0]),
            [1.3, 0.7],
            [2.4, 0.5],
            [0.0, 0.0],
            Cp,
        )
        .g(3),
    );
    // sella e pilota: il pilota assorbe il salto con le ginocchia, il casco fa metà del su e giù della sella
    let zt = mid[2] + 6.6;
    let G = rif([mid[0], 0.0, zt], rot_y(0.5 * (a0 + a1)));
    P.push(G.fr(-2.6, [6.6, 6.6, 0.0], 1.4, [5.6, 4.6, 0.0], 1.6, Cp).g(4));
    P.push(G.fr(0.6, [1.3, 4.6, -5.4], 3.8, [0.9, 3.4, -6.2], 1.0, Cp).g(4));
    let rz = 28.4 + 0.5 * (zt - 25.8);
    rider(
        &mut P,
        Rider {
            hip: [mid[0] - 1.0, 0.0, rz],
            lean: 0.58 - 0.09 * (a - 0.1 * TAU).cos(),
            c: PIL,
            hands: Some(sym([ch[0] + 6.5, 3.0, Hc[2] - 3.0])),
            knees: Some(sym([mid[0] + 4.0, 8.2, rz - 4.0])),
            feet: sym([mid[0] + 2.0, 8.6, zt - 7.5]),
            ab,
            ..Default::default()
        },
    );
    P
}

/// La Signorina: cammina a ponte, a quattro zampe, come nei film horror.
fn signorina(C: u32, f: u32, v: u64) -> Vec<Prim> {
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
    // camicia a maniche lunghe e calze coprenti
    const CAM: Pal = p3(0xe8eefa, 0xc2cce2, 0x8590ac);
    const CAL: Pal = p3(0x6c6c84, 0x484858, 0x2a2a36);
    let z0 = 17.0;
    // ferma ai box: mani e piedi a terra, respira appena
    let fermo = v & abiti::IN_PIEDI != 0;
    let m = if fermo { 0.3 } else { 1.0 };
    let cammina = |ph: f64| if fermo { (0.0, 0.0) } else { passo(ph, 0.6, 5.0, 3.0) };
    let bob = -0.7 * m * (2.0 * a).cos();
    let rl = 0.08 * m * a.sin();
    let tw = 0.14 * m * a.sin();
    // dal corpo fermo al corpo che si muove (torsione lungo x, rollio, su e giù)
    let tf = move |p: V3| -> V3 {
        let (x, y, z) = (p[0], p[1], p[2] - z0);
        let (sy, cy_) = (tw * x / 7.0).sin_cos();
        let (x1, y1) = (x * cy_ - y * sy, x * sy + y * cy_);
        let (sr, cr) = rl.sin_cos();
        [x1, y1 * cr - z * sr, z0 + bob + y1 * sr + z * cr]
    };
    let hip = tf([-7.0, 0.0, z0 + 1.0]);
    // gonna tutt'uno coi fianchi: il bacino è vestito di gonna e da lì la stoffa ricade a terra
    // aprendosi a campana; l'orlo dondola in ritardo sul passo
    // riferimento del corpo mosso alla quota `x`: disegni e facce seguono torsione e rollio
    let tl = |x: f64| {
        let d = |a: V3, b: V3| nrm(sub(tf(b), tf(a)));
        rif(
            tf([x, 0.0, z0]),
            [
                d([x - 0.5, 0.0, z0], [x + 0.5, 0.0, z0]),
                d([x, -0.5, z0], [x, 0.5, z0]),
                d([x, 0.0, z0 - 0.5], [x, 0.0, z0 + 0.5]),
            ],
        )
    };
    // bacino di gonna e camicia, che si passano la sezione della vita
    let anelli = [
        (tl(-11.0), sez(0.0, 3.4, 3.2, 3.2)),
        (tl(-7.0), sez(0.0, 5.0, 5.2, 4.4)),
        (tl(-1.5), sez(0.0, 4.0, 4.6, 3.6)),
        (tl(6.0), sez(0.0, 5.4, 4.6, 4.4)),
        (tl(10.6), sez(0.0, 3.0, 2.8, 2.8)),
    ];
    for i in 0..4 {
        P.push(tronco(anelli[i], anelli[i + 1], if i < 2 { SKR } else { CAM }).g(if i < 2 { 2 } else { 1 }));
    }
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
    // mantellina del colore del giocatore con l'orlo bianco, e fiocco
    let K = tl(7.0);
    P.push(dl(K.fr(1.4, [3.8, 6.8, 0.0], 5.6, [2.6, 4.6, 0.0], 1.6, Cp), K, |L, _| (L[2] < 2.5).then_some(WT)).g(3));
    let N = tl(10.6);
    const RO: Pal = p3(0xff8a80, 0xe53935, 0x902020);
    for sg in [-1.0, 1.0] {
        P.push(
            gus(
                N,
                &[
                    [-0.8, 0.0, 3.0],
                    [0.8, 0.0, 3.0],
                    [-0.8, 0.0, 4.2],
                    [0.8, 0.0, 4.2],
                    [-0.9, 3.0 * sg, 2.2],
                    [0.9, 3.0 * sg, 2.2],
                    [-0.9, 2.8 * sg, 5.2],
                    [0.9, 2.8 * sg, 5.2],
                ],
                RO,
            )
            .g(6),
        );
    }
    // testa capovolta che penzola: dondola di lato e annuisce dopo il corpo
    let lag = a - 0.9;
    let Hc = add(tf([13.5, 0.0, z0 - 5.0]), [0.0, 1.3 * lag.sin(), 0.5 * (2.0 * lag).cos()]);
    P.push(osso(tf([9.0, 0.0, z0 - 0.6]), Hc, [1.9, 1.9], [1.8, 1.8], [0.6, 0.0], SK).g(4));
    // capovolta: cranio largo in basso, mento stretto in alto
    let H = rif(Hc, AX);
    let occhi = |L: V3, n: V3| (n[0] > 0.5 && abs(abs(L[1]) - 1.8) < 0.65 && abs(L[2] + 1.0) < 1.5).then_some(OCC);
    P.push(dl(H.fr(-4.8, [3.2, 3.1, -0.3], 0.6, [4.2, 4.0, 0.0], 1.5, SK), H, occhi).g(4));
    P.push(dl(H.fr(0.6, [4.2, 4.0, 0.0], 4.4, [2.6, 2.4, 0.4], 1.5, SK), H, occhi).g(4));
    // capelli: poche ciocche grosse a cuneo, divise davanti a un occhio; ognuna segue in ritardo
    for i in [0.0f64, 1.6, 5.4, 7.2, 9.0] {
        let y = -4.2 + i * 0.9;
        let hs = (a - 1.6 + i * 0.3).sin() * 1.4;
        let k = modp(i, 3.0) * 0.5;
        P.push(
            osso(
                add(Hc, [-1.2, y * 0.9, 2.6]),
                [Hc[0] + 1.5 + hs + k, y * 1.05 + Hc[1] * 0.6, 1.0],
                [1.5, 0.98],
                [1.1, 0.7],
                [0.4, 0.3],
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
        let (fw, up) = cammina(a / TAU + ph);
        let s0 = tf([7.0, 4.4 * sg, z0 - 1.0]);
        let hd = [16.0 + fw, 13.0 * sg, 0.9 + up];
        let el = ik(s0, hd, 13.0, 24.0, [0.2, 0.4 * sg, 1.0]);
        let g = if sg > 0.0 { 12 } else { 10 };
        P.push(osso(s0, el, [2.3, 2.2], [1.5, 1.5], [0.8, 0.8], CAM).g(g));
        P.push(ossog(-0.4, el, hd, [1.5, 1.5], [1.15, 1.15], [0.8, -1.8], CAM).g(g));
        P.push(osso(el, hd, [0.95, 0.95], [0.9, 0.9], [0.0, 0.3], SK).g(g));
        P.push(rif(hd, AX).fr(-0.9, [2.5, 1.6, 0.9], 1.3, [1.5, 1.2, 0.2], 0.6, SK).g(g));
        // gamba (in diagonale col braccio dell'altro lato)
        let (fw, up) = cammina(a / TAU + ph + 0.5);
        let h0 = add(hip, rot3(tf, [0.0, 4.0 * sg, -1.0]));
        let ft = [-10.0 + fw, 12.5 * sg, 0.9 + up];
        let kn = ik(h0, ft, 13.5, 25.0, [-0.2, 0.4 * sg, 1.0]);
        P.push(osso(h0, kn, [2.5, 2.4], [1.7, 1.7], [0.8, 0.9], CAL).g(g + 1));
        P.push(osso(kn, ft, [1.7, 1.7], [1.1, 1.1], [0.9, 0.2], CAL).g(g + 1));
        let Z = rif(ft, AX);
        P.push(Z.fr(-0.3, [2.9, 1.6, 1.1], 2.6, [1.6, 1.5, 0.0], 0.7, BK).g(g + 21));
        P.push(Z.fr(-0.9, [3.0, 1.7, 1.1], 0.0, [3.0, 1.7, 1.1], 0.7, Cp).g(g + 21));
    }
    // sella con maniglia: ci si monta come su un cavallo
    const SA: Pal = p3(0xa06a40, 0x7a4a2a, 0x3e2414);
    let G = tl(-1.5);
    P.push(G.fr(4.4, [5.4, 5.8, 0.0], 6.8, [4.8, 4.8, 0.0], 1.4, SA).g(7));
    P.push(osso(tf([4.4, 0.0, z0 + 10.4]), tf([2.8, 0.0, z0 + 5.8]), [1.4, 2.0], [0.9, 1.0], [0.4, 0.4], SA).g(7));
    for sg in [-1.0, 1.0] {
        P.push(osso(
            tf([-1.5, 5.2 * sg, z0 + 5.6]),
            tf([-1.0, 6.4 * sg, z0 - 1.5]),
            [0.5, 0.4],
            [0.5, 0.4],
            [0.0, 0.0],
            KB,
        ));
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
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

/// Spostamento `d` dato nel corpo fermo, girato come il corpo che si muove (`tf` senza traslazione).
fn rot3(tf: impl Fn(V3) -> V3, d: V3) -> V3 {
    sub(tf(add([0.0, 0.0, 17.0], d)), tf([0.0, 0.0, 17.0]))
}

const POLV: Pal = p3(0xe8dcc8, 0xc9b79a, 0x8a7a60);

/// La tartaruga: il guscio è un elmo tagliato (bordo svasato, un giro di scudi, piastra in cima) su
/// quattro colonne con le unghie chiare; testa a cuneo con gli occhialoni alzati sulla fronte.
fn tartaruga(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const SKG: Pal = p3(0xb4dc84, 0x7fb069, 0x456f34);
    const CRE: Pal = p3(0xfaf0c4, 0xe6d592, 0xa8964e);
    // trotto da tartaruga lanciata: zampe in diagonale, un passo intero a giro, più di metà del tempo a
    // terra. Il guscio, pesante, cede due volte a giro, rolla verso le zampe che spingono e gira di poco; la
    // testa si sporge a ogni spinta e tiene l'orizzonte, coda e pilota arrivano dopo
    let a = q * TAU;
    let fermo = v & abiti::IN_PIEDI != 0;
    let m = if fermo { 0.4 } else { 1.0 };
    let onda = |n: f64, x: f64| m * (n * (a - x * TAU)).cos();
    let su = -0.6 * onda(2.0, 0.2);
    let W = rif(
        [0.3 * onda(2.0, 0.4), 0.0, su],
        mat(rot_x(0.035 * onda(1.0, 0.2)), mat(rot_y(0.02 * onda(2.0, 0.1)), rot_z(0.03 * onda(1.0, 0.0)))),
    );
    let scura = sh3(C, 0.7, 0.55, 0.4);
    // piastrone chiaro, bordo svasato, scudi, piastra
    P.push(W.fr(5.4, [12.6, 9.6, 0.0], 7.4, [14.6, 11.6, 0.0], 6.0, CRE).g(1));
    P.push(W.fr(7.2, [14.8, 11.8, 0.0], 10.8, [16.8, 13.8, 0.0], 7.0, sh3(C, 1.12, 0.8, 0.5)).g(1));
    P.push(giunte(W.fr(10.8, [15.4, 12.4, 0.0], 17.2, [11.4, 8.8, 0.0], 6.4, Cp), 0.5, scura).g(1));
    P.push(giunte(W.fr(17.2, [11.4, 8.8, 0.0], 21.6, [7.6, 5.2, 0.0], 4.8, Cp), 0.5, scura).g(1));
    // testa: collo, cranio, becco smussato
    let sporge = [19.9 + 0.9 * onda(2.0, 0.42), 0.8 * onda(1.0, 0.1), 12.4 + 0.5 * onda(2.0, 0.3)];
    let H = rif(sporge, rot_y(0.1 + 0.05 * onda(2.0, 0.12)));
    let viso = |L: V3, n: V3| {
        if abs(n[1]) > 0.4 && abs(L[0] - 2.4) < 0.9 && abs(L[2] - 0.3) < 1.6 {
            return Some(OCC);
        }
        (n[2] < -0.5).then_some(CRE)
    };
    P.push(osso(add(sporge, [0.0, 0.0, -1.0]), W.w([11.0, 0.0, 9.6]), [3.2, 3.2], [3.4, 3.6], [0.0, 0.0], SKG).g(2));
    P.push(
        dl(
            doppio(
                H,
                &[
                    [-4.6, 2.6, 3.6],
                    [-4.6, 3.8, 0.8],
                    [-4.4, 2.6, -3.2],
                    [0.8, 3.0, 4.4],
                    [0.8, 5.0, 1.0],
                    [0.8, 3.6, -3.6],
                ],
                SKG,
            ),
            H,
            viso,
        )
        .g(2),
    );
    P.push(
        dl(
            doppio(
                H,
                &[
                    [0.8, 3.0, 4.4],
                    [0.8, 5.0, 1.0],
                    [0.8, 3.6, -3.6],
                    [6.0, 1.8, 1.6],
                    [6.4, 3.0, -0.8],
                    [5.8, 2.2, -3.2],
                ],
                SKG,
            ),
            H,
            viso,
        )
        .g(2),
    );
    // occhialoni: fascia scura e due lenti a blocco
    P.push(
        rif(H.w([-1.2, 0.0, 0.0]), H.ax)
            .fr(1.6, [1.5, 5.2, 0.0], 4.9, [1.2, 3.5, 0.0], 1.0, p3(0x5a6070, 0x343a46, 0x1a1e26))
            .g(9),
    );
    for sg in [-1.0, 1.0] {
        let O = rif(H.w([1.0, 2.0 * sg, 4.4]), mat(rot_y(-0.5), H.ax));
        P.push(O.fr(-1.4, [1.5, 1.7, 0.0], 1.4, [1.2, 1.4, 0.0], 0.6, p3(0xe8faff, 0x9fd4f8, 0x4a90c4)).g(9));
    }
    for i in 0..4 {
        let sx = if i < 2 { 1.0 } else { -1.0 };
        let sg = if i % 2 == 1 { 1.0 } else { -1.0 };
        // davanti sinistra con dietro destra; il piede dietro si posa un attimo dopo
        let ph = q + if sx * sg > 0.0 { 0.0 } else { 0.5 } + if sx < 0.0 { 0.96 } else { 0.0 };
        let (fw, up) = if fermo { (0.0, 0.0) } else { passo(ph, 0.54, 9.0, 3.0) };
        let pie = [11.2 * sx + fw + 0.4, 11.2 * sg, 3.0 + up];
        // in aria la pianta si gira indietro, poi si raddrizza per posarsi
        let Z = rif(pie, rot_y(0.12 * up));
        let g = 12 + i;
        let anca = W.w([10.4 * sx, 9.0 * sg, 9.4]);
        // la zampa rientra nel guscio quando si piega: ne resta dentro un pezzo, mai troppo corto
        let l = len(sub(anca, pie)).max(6.4);
        let su_ = add(pie, mul(nrm(sub(anca, pie)), l));
        P.push(osso(su_, pie, [3.4, 3.0], [3.2, 2.7], [0.0, 1.0], SKG).g(g));
        // piedone con le unghie chiare davanti
        let unghie = |L: V3, n: V3| (n[0] > 0.4 && L[2] < -0.9 && modp(L[1] + 0.6, 2.0) < 1.3).then_some(CRE);
        P.push(dl(Z.fr(-3.0, [4.3, 3.6, 0.5], 0.8, [3.2, 2.7, 0.0], 1.4, SKG), Z, unghie).g(g));
    }
    P.push(osso(
        W.w([-13.0, 0.0, 8.4]),
        add(W.w([-20.0, 0.0, 6.6]), [0.0, 1.6 * onda(1.0, 0.25), 0.7 * onda(2.0, 0.45)]),
        [2.4, 2.6],
        [0.6, 0.6],
        [0.0, 0.0],
        SKG,
    ));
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
            // il bacino segue metà del colpo
            hip: [-3.0, 0.35 * onda(1.0, 0.7), 22.0 + 0.4 * su],
            lean: 0.45 + 0.04 * onda(2.0, 0.3),
            c: PIL,
            hands: Some(sym([10.0, 3.0, 23.0]).map(|p| W.w(p))),
            // i piedi poggiano sul bordo del guscio (prima ci affondavano dentro)
            knees: Some(sym([3.6, 10.2, 19.4]).map(|p| W.w(p))),
            feet: sym([1.0, 12.8, 12.6]).map(|p| W.w(p)),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

/// Lumaca: piede a cuneo con la fascia chiara che scorre, collo alzato, occhi a blocco su due steli
/// robusti; il guscio è una torretta ottagonale a gradini fuori centro, che fanno la spirale.
fn lumaca(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let q = f as f64 / 8.0;
    let mut P = vec![];
    const SL: Pal = p3(0xf4f0c8, 0xd6cf96, 0x8f8a52);
    const SLD: Pal = p3(0xd8cc90, 0xb0a464, 0x746a38);
    let SH = pal_k(C, 1.3, 0.55);
    let CHI = sh3(C, 1.6, 1.34, 0.85);
    // il piede: le fasce scure sono le onde dei muscoli e vanno dalla coda alla testa, più svelte di lei. Con
    // loro il dorso fa una gobba che scorre in avanti: la punta si allunga e cerca, poi la coda la raggiunge
    let a = q * TAU;
    let onda = |x: f64| (a - x * TAU).cos();
    // quanto si sposta in avanti e quanto si gonfia il corpo a `x` (la gobba arriva prima in coda)
    let va = |x: f64| 1.3 * onda(0.25 + 0.022 * x);
    let gobba = |x: f64| 1.0 + 0.13 * onda(0.022 * x);
    // sagoma: a ogni x mezza larghezza a terra e in cima, quota della schiena
    let orme = [
        (-22.0, 1.0, 0.8, 1.6),
        (-14.0, 4.1, 2.4, 3.7),
        (-6.5, 6.8, 3.8, 5.6),
        (3.0, 6.7, 3.8, 5.7),
        (12.0, 6.6, 3.8, 5.8),
        (18.0, 3.8, 2.4, 5.0),
    ]
    .map(|(x, l, c, z): (f64, f64, f64, f64)| {
        let (y, g) = (x + va(x), gobba(x));
        // la cima rientra un poco ai due capi, come la punta di una suola
        let t = y - if x > 15.0 {
            1.0
        } else if x < -20.0 {
            -1.0
        } else {
            0.0
        };
        [[y, l, 0.0], [t, c, z * g]]
    });
    for i in 0..5 {
        P.push(
            doppio(rif([0.0; 3], AX), &[orme[i], orme[i + 1]].concat(), SL)
                .g(1)
                .dec(move |L, _| (modp(L[0] / 9.0 - q * 2.0, 1.0) < 0.24 && L[2] < 4.4).then_some(SLD)),
        );
    }
    // la testa si sporge con la punta del piede e annuisce appena dopo
    let nod = 0.8 * onda(0.55);
    let Hc = [22.5 + va(18.0) * 0.9, 0.0, 14.0 + nod];
    P.push(osso(add(Hc, [-1.7, 0.0, -2.0]), [13.6 + va(13.0), 0.0, 3.6], [3.6, 3.7], [4.2, 4.0], [1.0, 0.0], SL).g(1));
    let H = rif(Hc, AX);
    let bocca = |L: V3, n: V3| {
        (n[0] > 0.6 && abs(L[2] + 1.9) < 0.5 && abs(L[1]) < 2.0).then_some(p3(0x8f8a52, 0x6a6638, 0x4a4626))
    };
    P.push(dl(H.fr(-4.4, [3.6, 3.4, 0.0], -0.6, [4.8, 4.7, 0.4], 1.9, SL), H, bocca).g(1));
    P.push(H.fr(-0.6, [4.8, 4.7, 0.4], 4.0, [3.4, 3.4, -0.4], 1.9, SL).g(1));
    for sg in [-1.0, 1.0] {
        // gli steli restano indietro quando la testa si sporge; quello lontano ancora di più
        let l = if sg > 0.0 { 0.08 } else { 0.0 };
        let tip = add(Hc, [3.0 - 1.1 * onda(0.5 + l), 3.0 * sg, 10.0 + 1.0 * onda(0.75 + l)]);
        P.push(osso(add(Hc, [0.8, 1.9 * sg, 2.6]), tip, [1.5, 1.4], [1.1, 1.1], [0.4, 0.0], SL).g(1));
        let O = rif(tip, AX);
        // barretta sullo spigolo esterno: si vede da davanti e di lato
        let pup = move |L: V3, n: V3| {
            let k = atan2(L[1] * sg, L[0]);
            (n[2] < 0.8 && k > -0.05 && k < 1.0 && abs(L[2]) < 1.5).then_some(OCC)
        };
        P.push(dl(O.fr(-2.4, [2.2, 2.1, 0.0], 0.6, [2.7, 2.6, 0.0], 1.1, WT), O, pup).g(16 + sg as i32));
        P.push(dl(O.fr(0.6, [2.7, 2.6, 0.0], 2.6, [1.8, 1.7, 0.0], 1.1, WT), O, pup).g(16 + sg as i32));
    }
    // il guscio: il tamburo grande e per lato due gradini, ognuno spostato rispetto al precedente
    // pesa: il corpo gli scorre sotto, lui dondola in ritardo e sobbalza quando passa la gobba
    let (gx, gz) = (0.5 * va(-3.0), 0.5 * onda(0.05));
    let dondola = rot_ypr(0.0, 0.045 * onda(0.45), 0.0);
    let sul_guscio = |p: V3| muovi_pt(p, dondola, [-3.0, 0.0, 5.0], [gx, 0.0, gz]);
    let Gc = sul_guscio([-3.0, 0.0, 16.5]);
    for sg in [-1.0, 1.0] {
        let G = |dx: f64, dz: f64| {
            let f = Fm::su(add(Gc, ruota(dondola, [dx, 0.0, dz])), [0.0, sg, 0.2]);
            Fm { ax: f.ax.map(|e| ruota(dondola, e)), ..f }
        };
        let ott = |r: f64| [r, r, 0.0];
        P.push(G(0.0, 0.0).fr(-2.4, ott(12.8), 4.4, ott(11.4), 7.0, SH).g(3));
        P.push(G(-1.0, 0.9).fr(4.2, ott(8.6), 7.2, ott(7.8), 4.7, CHI).g(4));
        P.push(G(0.6, 1.5).fr(7.0, ott(4.8), 9.6, ott(3.8), 2.6, SH).g(5));
    }
    // il labbro del guscio, chiaro, da cui esce il collo
    P.push(
        Fm::su(add([10.6, 0.0, 6.4], [0.8 * va(8.0), 0.0, gz]), [1.0, 0.0, 1.0])
            .fr(-2.4, [6.4, 6.4, 0.0], 0.8, [5.4, 5.2, 0.0], 2.6, CHI)
            .g(6),
    );
    for i in 0..4 {
        let k_ = modp(q + i as f64 / 4.0, 1.0);
        P.push(e(
            [-26.0 + va(-22.0) * (1.0 - k_) - k_ * 14.0, 0.0, 0.3],
            [2.6, 4.0 - k_ * 2.0, 0.3],
            p3(0xf4fbff, 0xd0e8f4, 0x8aa8b8),
        ));
    }
    rider(
        &mut P,
        Rider {
            // siede sul guscio, ma il busto resta più dritto di lui
            hip: sul_guscio([-3.0, 0.0, 31.0]),
            lean: 0.4 - 0.05 * onda(0.55),
            c: PIL,
            hands: Some(sym([7.0, 3.0, 31.0]).map(sul_guscio)),
            knees: Some(sym([3.0, 7.4, 27.5]).map(sul_guscio)),
            feet: sym([1.0, 8.2, 22.0]).map(sul_guscio),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

/// La papera di gomma: un richiamo di legno a pochi piani. Testa grande, coda a punta in su, un'ala
/// sola per lato che fa da pedana, sciarpa del colore del giocatore.
fn papera(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let q = f as f64 / 8.0;
    // galleggia su un'onda: sale (q 0), è in cima (0,25), scende. La prua sta su mentre sale e giù mentre
    // scende, un quarto di giro prima della quota; sotto rema a zampate alterne, due a giro: a ognuna rolla,
    // gira di poco la prua e la testa scatta avanti. Testa, coda e pilota arrivano dopo
    let a = q * TAU;
    let bob = 1.4 * a.sin();
    let rk = -0.085 * a.cos();
    let rema = (a - 0.3).cos();
    let scatto = (2.0 * a - 0.9).cos();
    let mut P = vec![];
    const Y: Pal = p3(0xffec8a, 0xffcf3a, 0xd09a1c);
    const AL: Pal = p3(0xfff3ae, 0xf6c22c, 0xb8860f);
    const AC: Pal = p3(0xc4ecff, 0x8fd0f2, 0x3a8cc0);
    // l'acqua: una lastra smussata con la schiuma attorno allo scafo
    P.push(dl(
        rif([0.0; 3], AX).fr(0.6, [21.0, 15.0, 0.0], 2.6, [20.0, 14.0, 0.0], 8.0, AC),
        rif([0.0; 3], AX),
        move |L, n| {
            // la schiuma si allarga quando lo scafo ricade
            let s = 1.0 - 0.06 * a.cos();
            let (x, y) = (abs(L[0]) / (15.3 * s), abs(L[1]) / (11.0 * s));
            (n[2] > 0.9 && x.max(y).max((x + y) / 1.4) < 1.0).then_some(WT)
        },
    ));
    for i in 0..6 {
        let k_ = modp(q * 2.0 + i as f64 / 6.0, 1.0);
        let a = i as f64 * 1.05;
        P.push(e(
            [-14.0 - k_ * 6.0 + cos(a) * 4.0, sin(a) * 12.0, 3.0 + sin(k_ * PI) * 6.0],
            [1.0, 1.0, 1.0],
            p3(0xffffff, 0xd8f4ff, 0x8fd0f2),
        ));
    }
    // scafo in due tronchi, sempre immerso anche quando sale sull'onda: lo spigolo a metà fianco divide il chiaro dal medio
    let B = rif([0.4 * scatto, 0.0, 11.0 + bob], mat(rot_x(0.05 * rema), mat(rot_y(rk), rot_z(-0.04 * rema))));
    // il fondo resta sempre a mezz'acqua, che lo scafo salga o scenda (prima bucava la lastra)
    P.push(B.fr(1.45 - 11.0 - bob, [9.0, 5.6, -0.5], 0.4, [15.0, 11.2, 0.0], 5.5, Y).g(1));
    P.push(B.fr(0.4, [15.0, 11.2, 0.0], 7.0, [10.6, 6.4, 0.0], 5.5, Y).g(1));
    // coda: un cuneo che sale a punta
    P.push(
        doppio(B, &[[-6.0, 5.4, 0.4], [-6.0, 3.4, 6.8], [-14.0, 5.2, 0.4], [-18.8, 1.0, 9.8], [-17.4, 0.4, 11.4]], Y)
            .g(1),
    );
    // ali: una lastra per lato, larga davanti e a punta dietro
    for sg in [-1.0, 1.0] {
        let ala = [[6.0, 1.8], [2.6, -4.0], [-5.0, -4.0], [-14.0, 4.6]];
        let pt: Vec<V3> =
            ala.iter().flat_map(|w| [[w[0], 8.0 * sg, w[1]], [w[0], (12.6 + 0.16 * w[1]) * sg, w[1]]]).collect();
        P.push(gus(B, &pt, AL).g(4));
    }
    // sciarpa
    // la testa resta diritta: segue il collo in ritardo e fa meno su e giù dello scafo
    let collo = B.w([12.0, 0.0, 9.5]);
    let Hc = [collo[0] + 0.9 * scatto, collo[1] * 0.6, 20.5 + 3.5 + 0.9 * (a - 0.7).sin()];
    let N = rif(add(mul(add(B.w([9.8, 0.0, 6.2]), add(Hc, [-2.2, 0.0, -6.8])), 0.5), [0.0; 3]), mat(rot_y(0.2), B.ax));
    P.push(N.fr(-1.6, [6.8, 6.2, 0.0], 1.8, [6.0, 5.6, 0.0], 2.6, pal(C)).g(3));
    // testa: guance, fascia degli occhi, calotta, come il casco del pilota
    let H = rif(Hc, mat(rot_y(0.04 * (a - 0.7).cos()), rot_z(-0.02 * rema)));
    let occhi = |L: V3, n: V3| (abs(n[1]) > 0.4 && abs(L[0] - 4.0) < 1.15 && abs(L[2] - 1.3) < 2.1).then_some(OCC);
    P.push(dl(H.fr(-7.4, [5.2, 4.8, -0.4], -1.6, [7.8, 7.3, 0.0], 3.2, Y), H, occhi).g(2));
    P.push(dl(H.fr(-1.6, [7.8, 7.3, 0.0], 3.8, [7.0, 6.3, -0.2], 3.2, Y), H, occhi).g(2));
    P.push(H.fr(3.8, [7.0, 6.3, -0.2], 7.0, [4.9, 4.2, -0.6], 2.6, Y).g(2));
    // becco: cuneo largo all'insù e sotto la valva più scura
    P.push(doppio(H, &[[6.0, 3.6, -3.2], [6.0, 2.6, 0.6], [12.6, 2.7, -1.8], [12.4, 2.2, -0.6]], OR).g(5));
    P.push(
        doppio(
            H,
            &[[6.0, 3.0, -3.2], [6.0, 2.2, -4.8], [11.0, 2.0, -2.9], [10.6, 1.6, -3.4]],
            p3(0xe07a20, 0xc8641a, 0x8a4410),
        )
        .g(5),
    );
    rider(
        &mut P,
        Rider {
            // il bacino prende metà dell'onda, il busto si raddrizza contro il beccheggio
            hip: add(mul(B.w([-5.0, 0.0, 9.0]), 0.55), mul([-5.0, 0.0, 20.0], 0.45)),
            lean: 0.3 - 0.6 * rk,
            c: C,
            hands: Some(sym([5.0, 4.0, 11.0]).map(|p| B.w(p))),
            knees: Some(sym([0.0, 9.0, 6.0]).map(|p| B.w(p))),
            // il piede poggia sull'ala: un po' più in fuori e più in alto di prima, che ci affondava
            feet: sym([-0.5, 11.2, 2.6]).map(|p| B.w(p)),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

/// Il pesce volante: un aliante. Corpo a sezione squadrata, pettorali a ventaglio piegato in tre
/// piani, coda col lobo basso più lungo, occhio a barretta su una placca bianca.
fn pesce(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let q = f as f64 / 8.0;
    // plana appena sopra l'acqua e si spinge con la coda, che batte due volte a giro; il colpo nasce a metà
    // corpo e cresce verso la coda, il muso resta quasi fermo. Le pettorali stanno aperte come ali: flettono
    // col peso invece di sbattere, la punta dopo la radice. Il muso sale mentre prende quota
    let a = q * TAU;
    let bob = 1.6 * a.sin();
    let z = 17.0 + bob;
    // di quanto è spostato di lato il corpo a `x` (il massimo è in coda, un attimo dopo)
    let serpe = move |x: f64| {
        let k = ((11.0 - x) / 30.0).clamp(-0.2, 1.0);
        2.4 * k * k * k.signum() * (2.0 * a - 1.3 * k).sin()
    };
    let mut P = vec![];
    const SV: Pal = p3(0xe4f0fc, 0xb4cce4, 0x5c7898);
    const FN: Pal = p3(0xe8faff, 0xa4daf4, 0x74b6da);
    let B = rif([0.0, 0.0, z], mat(rot_x(0.05 * (a - 0.6).cos()), rot_y(-0.07 * a.cos())));
    // dorso del colore del giocatore, fianco argento, pancia bianca: un colore per faccia
    let livrea = move |L: V3, n: V3| {
        if L[0] > 12.0 && abs(n[1]) > 0.3 && abs(L[2] - 0.6) < 2.3 {
            let x = abs(L[0] - 17.2);
            if x < 0.95 {
                return Some(OCC);
            }
            if x < 2.4 {
                return Some(WT);
            }
        }
        if n[0] > 0.9 && abs(L[2] + 1.0) < 0.5 {
            return Some(OCC);
        }
        if n[2] > 0.25 {
            Some(Cp)
        } else {
            (n[2] < -0.45).then_some(WT)
        }
    };
    let anelli =
        [sez(-19.5, 1.5, 2.4, 2.0), sez(-5.0, 5.4, 6.2, 6.0), sez(10.5, 6.2, 6.6, 6.6), sez(22.6, 3.2, 1.8, 4.0)];
    for i in 0..3 {
        let lato = |s: [V3; 4]| (B.a(0.0, serpe(s[0][0]), 0.0), s);
        P.push(dl(tronco(lato(anelli[i]), lato(anelli[i + 1]), SV), B, livrea).g(1));
    }
    // scende e le ali si caricano: flettono in su; in cima si distendono
    let flap = 0.3 - 0.2 * (a - 0.4).cos();
    let punta = 0.16 * (a - 1.1).cos();
    for sg in [-1.0, 1.0] {
        // la radice sta nel fianco e l'ala gira lì attorno
        let A = rif(B.w([4.0, 3.2 * sg + 9.8 * flap.cos() * sg, 1.75 + 9.8 * flap.sin()]), mat(rot_x(flap * sg), B.ax));
        // stecche alla radice e in punta; le pieghe alternano le quote
        let st = [
            ([5.0, -10.5, 0.0], [8.6, 6.0, 0.0]),
            ([2.0, -10.5, 0.8], [2.0, 12.0, 2.0]),
            ([-1.0, -10.5, 0.0], [-7.0, 10.0, 0.0]),
            ([-4.0, -10.5, 0.8], [-11.0, 1.0, 1.6]),
        ];
        for i in 0..3 {
            let pt: Vec<V3> = [st[i].0, st[i].1, st[i + 1].0, st[i + 1].1]
                .iter()
                .flat_map(|w: &V3| {
                    let su = -punta * max(0.0, w[1] + 2.0);
                    [[w[0], w[1] * sg, w[2] + su - 0.45], [w[0], w[1] * sg, w[2] + su + 0.45]]
                })
                .collect();
            P.push(gus(A, &pt, if i == 0 { Cp } else { FN }).g(8 + sg as i32));
        }
    }
    // coda: gira attorno all'attacco (la punta fa la stessa corsa di prima), lobo basso più lungo
    let beat = -0.4 * (2.0 * a - 1.9).cos();
    for (a, l) in [(0.62, 11.0), (-0.62, 14.0)] {
        let T = rif(B.w([-17.6, serpe(-17.6), 0.0]), mat(mat(rot_y(a), rot_z(beat)), B.ax));
        P.push(
            doppio(
                T,
                &[
                    [0.0, 0.5, 1.9],
                    [0.0, 1.5, 0.0],
                    [0.0, 0.5, -1.9],
                    [-l * 0.7, 0.0, 3.2],
                    [-l * 0.7, 1.3, 0.2],
                    [-l * 0.7, 0.0, -2.8],
                    [-l, 0.0, 1.8],
                    [-l, 0.0, -0.4],
                ],
                Cp,
            )
            .g(6),
        );
    }
    P.push(
        doppio(
            B.a(0.0, serpe(-11.0), 0.0),
            &[[-15.0, 1.7, 2.0], [-5.0, 1.7, 4.4], [-15.6, 0.3, 10.0], [-12.8, 0.3, 10.4]],
            Cp,
        )
        .g(7),
    );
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
            // il bacino prende metà della quota, mani e piedi restano sul pesce
            hip: add(mul(B.w([-1.0, 0.0, 6.5]), 0.55), mul([-1.0, 0.0, 23.5], 0.45)),
            lean: 0.45 + 0.06 * (a - 0.7).cos(),
            c: C,
            hands: Some(sym([9.0, 3.0, 7.0]).map(|p| B.w(p))),
            knees: Some(sym([3.0, 6.6, 3.0]).map(|p| B.w(p))),
            feet: sym([0.0, 6.8, -2.5]).map(|p| B.w(p)),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}

/// Tux, la mascotte di Linux (disegno originale di Larry Ewing), scolpito a facce piane: testa a uovo
/// alta sul corpo a pera, occhi vicini appoggiati sul becco, bianco dal becco ai fianchi bassi, piedoni
/// a tre punte. Scivola sul ghiaccio steso sulla pancia e spinge con le ali. C = sella e pilota.
fn pinguino(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let a = f as f64 / 8.0 * TAU;
    let mut P = vec![];
    const GI: Pal = p3(0xffe04a, 0xffc61a, 0xe0980c);
    const GS: Pal = p3(0xf8b81c, 0xe89e10, 0xb87408);
    const RIGA: Pal = Pal::one(0x6a4206);
    const BI: Pal = p3(0xfcfdff, 0xfcfdff, 0xdfe5ef);
    const GH: Pal = p3(0xe6f6ff, 0xbfe4fb, 0x8cc4ea);
    const NE: Pal = p3(0x333337, 0x1a1a1e, 0x0b0b0d);
    // una remata a giro: le ali vanno avanti piano (0,55-1) e tirano indietro di colpo (0-0,4); lì il corpo
    // scatta avanti e alza il petto, poi si siede e scivola. La pancia non lascia mai il ghiaccio; testa e
    // piedi arrivano dopo
    let spinta = (a - 0.3 * TAU).cos();
    let becca = -0.04 * (a - 0.27 * TAU).cos();
    let B = rif([0.8 * spinta, 0.0, 0.25 + 9.0 * becca.abs()], mat(rot_y(becca), rot_x(0.05 * a.sin())));
    let R = mat(rot_y(0.02 + 0.06 * (a - 0.45 * TAU).cos()), rot_z(-0.2 + 0.05 * (a - 0.9).sin()));
    let H = rif(B.w([15.4, 0.0, 19.4]), R).a(0.0, 0.0, -22.5);
    // corpo: anelli [x, z] di sotto, fianco, spalla e dorso con le mezze larghezze; nero sopra il fianco, bianco sotto
    let anelli: [[V3; 4]; 5] = [
        [[-27.0, 2.0, 6.0], [-28.0, 4.0, 8.4], [-27.0, 3.0, 11.0], [-26.0, 1.4, 12.0]],
        [[-17.0, 9.4, 0.8], [-18.0, 11.8, 7.6], [-17.0, 9.0, 13.8], [-16.0, 4.4, 17.0]],
        [[-4.0, 11.2, 0.2], [-4.0, 13.6, 8.4], [-4.0, 10.6, 15.4], [-4.0, 5.0, 18.8]],
        [[9.0, 9.0, 0.6], [9.6, 11.6, 9.4], [8.0, 9.4, 16.6], [5.0, 4.6, 19.8]],
        [[19.4, 4.4, 5.6], [21.0, 6.4, 12.6], [18.6, 7.4, 18.0], [9.0, 4.6, 23.0]],
    ];
    let mezzo = |i: usize, da: usize| -> Vec<V3> {
        anelli[i][da..da + if da == 0 { 2 } else { 3 }].iter().map(|q| [q[0], q[1], q[2]]).collect()
    };
    // il bavaglio bianco: stretto sotto il becco, si allarga scendendo e si fonde con la pancia
    let petto = |L: V3, _: V3| (L[0] > 9.0 && L[2] < 20.6 - (abs(L[1]) - 3.2).max(0.0) * 2.1).then_some(BI);
    for i in 0..4 {
        P.push(dl(doppio(B, &[mezzo(i, 1), mezzo(i + 1, 1)].concat(), NE), B, petto).g(1));
        P.push(doppio(B, &[mezzo(i, 0), mezzo(i + 1, 0)].concat(), BI).g(1));
    }
    // testa a uovo
    let anello = |[z, xb, xf, hy, sm]: [f64; 5]| -> Vec<V3> {
        [[xf, hy - sm], [xf - sm, hy], [xb + sm, hy], [xb, hy - sm]]
            .iter()
            .flat_map(|q| [H.p(q[0], q[1], z), H.p(q[0], -q[1], z)])
            .collect()
    };
    let capo = [
        [20.0, -7.0, 6.8, 7.8, 3.8],
        [28.0, -6.2, 7.4, 6.6, 3.4],
        [31.6, -4.8, 6.0, 5.4, 2.9],
        [33.0, -2.6, 3.4, 3.0, 1.7],
    ]
    .map(anello);
    for i in 0..3 {
        P.push(guscio(&[capo[i].clone(), capo[i + 1].clone()].concat(), NE).g(1));
    }
    // occhi grandi e vicini, pupille verso il centro
    for sg in [-1.0, 1.0] {
        let O = H.a(7.2, 2.75 * sg, 27.0);
        let pt: Vec<V3> = [
            [-1.4, 2.7, 1.5],
            [-0.6, 1.5, 3.4],
            [-1.4, 2.7, -1.8],
            [-0.6, 1.5, -3.2],
            [0.9, 1.7, 1.2],
            [0.9, 0.9, 2.6],
            [0.9, 1.7, -1.6],
            [0.9, 0.9, -2.6],
        ]
        .iter()
        .flat_map(|w| [[w[0], w[1] * sg, w[2]], [w[0] + 0.3, -w[1] * 0.85 * sg, w[2]]])
        .collect();
        P.push(
            dl(gus(O, &pt, BI), O, move |L, _| {
                (hypot((L[1] + 0.35 * sg) / 1.45, (L[2] + 0.5) / 1.9) < 1.0).then_some(OCC)
            })
            .g(3 + (sg > 0.0) as i32),
        );
    }
    // becco bombato a due valve, con la riga del sorriso
    let riso = |L: V3, _: V3| (abs(L[2] - 21.9 - 0.06 * L[1] * L[1]) < 0.4).then_some(RIGA);
    P.push(
        dl(
            doppio(
                H,
                &[
                    [6.0, 5.2, 22.6],
                    [6.0, 3.4, 25.0],
                    [9.4, 1.8, 25.6],
                    [12.8, 2.6, 23.4],
                    [13.0, 2.6, 21.7],
                    [6.0, 4.8, 21.5],
                ],
                GI,
            ),
            H,
            riso,
        )
        .g(6),
    );
    P.push(doppio(H, &[[6.0, 4.6, 21.6], [12.2, 2.4, 21.6], [6.0, 3.2, 19.0], [10.6, 1.8, 19.4]], GS).g(6));
    for sg in [-1.0, 1.0] {
        // ali a goccia che remano: avanti e larghe, poi indietro lungo il fianco
        // (fase storta: indietro in due quinti del giro, avanti in tre)
        let b = a + 0.45 * (a - 0.2 * TAU).cos() + if sg > 0.0 { 0.35 } else { 0.0 };
        let rema = -(b - 0.5 * TAU).cos();
        let A = rif(
            B.w([11.4, 10.0 * sg, 14.4]),
            mat(rot_y(0.6 - 0.18 * (b - 0.72 * TAU).cos()), rot_z(PI - (0.52 + 0.22 * rema) * sg)),
        );
        let pt: Vec<V3> = [[0.0, 2.6], [0.0, -2.6], [7.0, 4.4], [7.0, -4.0], [14.6, 1.2], [14.6, -1.6]]
            .iter()
            .flat_map(|w| [[w[0], 1.1, w[1]], [w[0], -1.1, w[1]]])
            .collect();
        P.push(gus(A, &pt, NE).g(8 + (sg > 0.0) as i32));
        // piedoni alzati dietro: paletta e tre punte larghe, che scalciano a turno
        let cal = 0.2 * (2.0 * a + if sg > 0.0 { PI } else { 0.0 }).sin();
        let F = rif(B.w([-23.0, 6.0 * sg, 8.0]), mat(rot_y(-0.8 + cal), rot_z(PI - 0.4 * sg)));
        let g = 12 + (sg > 0.0) as i32;
        P.push(doppio(F, &[[-2.0, 2.6, -1.5], [-2.0, 2.2, 1.5], [7.4, 6.6, -1.4], [7.4, 5.8, 1.1]], GI).g(g));
        for (y, l) in [(-4.6, 11.4), (0.0, 13.4), (4.6, 11.4)] {
            P.push(
                gus(
                    F,
                    &[
                        [6.4, y - 2.3, -1.4],
                        [6.4, y + 2.3, -1.4],
                        [6.4, y - 1.9, 1.2],
                        [6.4, y + 1.9, 1.2],
                        [l, y * 1.2 - 1.4, -1.1],
                        [l, y * 1.2 + 1.4, -1.1],
                        [l - 0.6, y * 1.2 - 1.1, 0.7],
                        [l - 0.6, y * 1.2 + 1.1, 0.7],
                    ],
                    GI,
                )
                .g(g),
            );
        }
    }
    // sella
    P.push(doppio(B, &[[-14.0, 6.6, 15.0], [3.0, 7.4, 16.6], [-13.0, 5.0, 19.6], [2.0, 5.0, 20.6]], Cp).g(7));
    P.push(doppio(B, &[[-15.6, 5.0, 16.0], [-12.4, 5.0, 17.0], [-17.0, 3.6, 23.4], [-15.2, 3.6, 23.4]], Cp).g(7));
    // ghiaccio sollevato dalla pancia: due schegge per lato che pulsano a turno
    for i in 0..4 {
        let (sg, k) = (if i < 2 { -1.0 } else { 1.0 }, (i % 2) as f64);
        let h = 4.0 - k + 1.6 * (2.0 * a - k * 1.7 + sg).sin();
        P.push(
            gus(
                rif([-9.0 - 6.0 * k, (11.0 - 2.0 * k) * sg, 0.0], AX),
                &[
                    [3.0, 0.0, 0.0],
                    [-3.6, 0.0, 0.0],
                    [-2.0, 3.6 * sg, 0.0],
                    [-1.6, -0.6 * sg, 2.2],
                    [-6.0 - k, 3.4 * sg, h],
                ],
                GH,
            )
            .g(20 + (sg > 0.0) as i32),
        );
    }
    // schizzi di ghiaccio
    for i in 0..6 {
        let k_ = modp(f as f64 / 4.0 + i as f64 / 6.0, 1.0);
        let sg = if i % 2 == 0 { 1.0 } else { -1.0 };
        P.push(e(
            [-20.0 - k_ * 17.0, sg * (9.0 + k_ * 4.0), 0.8 + sin(k_ * PI) * (4.0 + (i % 3) as f64 * 1.5)],
            [1.9 - k_ * 0.9; 3],
            GH,
        ));
    }
    // in groppa: si muove col corpo
    let s = |p: V3| [B.w([p[0], -p[1], p[2]]), B.w(p)];
    rider(
        &mut P,
        Rider {
            hip: B.w([-7.0, 0.0, 22.2]),
            lean: 0.5,
            c: C,
            hands: Some(s([4.0, 4.4, 24.0])),
            knees: Some(s([-1.0, 11.0, 19.0])),
            feet: s([-4.6, 12.6, 12.6]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P
}
