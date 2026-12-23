//! Oggetti degli effetti e dei box, nello stile dei mezzi: calotte dei paracadute, attrezzi del
//! pit stop. C = colore del mezzo.

use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "calotta" => calotta,
        "meccanico" => meccanico,
        "cric" => cric,
        "gomme" => gomme,
        "gomma" => gomma,
        "cassetta" => cassetta,
        "semaforo" => semaforo,
        "secchio" => secchio,
        "fieno" => fieno,
        "cibo" => cibo,
        "incudine" => incudine,
        "panca" => panca,
        "torre" => torre,
        _ => return None,
    })
}

const BIANCO: Pal = p3(0xffffff, 0xe2e6ec, 0x8e96a4);
const FERRO: Pal = p3(0x8a93a2, 0x5a6270, 0x31363f);
const ROSSO: Pal = p3(0xff7a66, 0xe03a34, 0x8a1a1c);
const GIALLO: Pal = p3(0xffe680, 0xffc52a, 0xa87410);
const VERDE: Pal = p3(0xb4ec7a, 0x6cc044, 0x357a26);
const LEGNO: Pal = p3(0xd8a068, 0xa8713e, 0x62401f);
const BUIO: Pal = p3(0x5a6070, 0x3c4150, 0x252936);

/// Calotta con la bocca verso il mezzo (+x). v: 0 tonda grande a spicchi, 1 da dragster a croce,
/// 2 ancora galleggiante a cono, 3 tonda piccola; f = sventolio.
fn calotta(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let k = 1.0 + 0.09 * sin(f as f64 / 8.0 * TAU);
    let Cp = pal(C);
    match v {
        2 => {
            // cono di tela a galla, con l'anello gonfio davanti
            let r = 10.5 * k;
            let mut P = vec![];
            for i in 0..5 {
                let u = i as f64 / 4.0;
                let q = r * (1.0 - u * 0.68);
                P.push(
                    e([-u * 18.0, 0.0, -u * 3.0], [4.4, q, q], if i % 2 == 0 { Cp } else { BIANCO })
                        .g(3)
                        .cut(|L, _| L[0] > 1.5),
                );
            }
            P.push(e([1.0, 0.0, 0.0], [1.6, r + 1.2, r + 1.2], p3(0xffb84a, 0xf08a1c, 0x9a4e08)));
            P.push(e([2.2, 0.0, 0.0], [0.9, r - 0.8, r - 0.8], p3(Cp.c[1], Cp.c[2], BUIO.c[1])));
            P
        }
        _ => {
            let r = [15.0, 11.5, 0.0, 9.5][v as usize % 4];
            let (RY, RZ) = (r * k, r / k);
            let n = if v == 3 { 6.0 } else { 8.0 };
            let croce = v == 1;
            let spicchio = move |L: V3| {
                if croce {
                    // due bande incrociate
                    return min(abs(L[1] / RY), abs(L[2] / RZ)) > 0.3;
                }
                odd((atan2(L[2] / RZ, L[1] / RY) + PI) / (TAU / n))
            };
            vec![
                e([0.0, 0.0, 0.0], [r * 0.86, RY, RZ], Cp).cut(|L, _| L[0] > 2.0).dec(move |L, _| {
                    let h = hypot(L[1] / RY, L[2] / RZ);
                    if h < 0.18 {
                        return Some(BIANCO);
                    }
                    if h > 0.9 {
                        return Some(p3(0xffe07a, 0xf0b428, 0x9a6a10));
                    }
                    spicchio(L).then_some(BIANCO)
                }),
                // l'interno prende luce: gli stessi spicchi, un tono più giù, e il foro in cima
                e([1.8, 0.0, 0.0], [0.6, RY * 0.95, RZ * 0.95], p3(Cp.c[1], shade(Cp.c[1], 0.86), Cp.c[2])).dec(
                    move |L, _| {
                        let h = hypot(L[1] / RY, L[2] / RZ);
                        if h < 0.2 {
                            return Some(BUIO);
                        }
                        if h > 0.84 {
                            return Some(p3(0xffd05a, 0xe8a420, 0x9a6a10));
                        }
                        spicchio(L).then_some(p3(0xdfe4ec, 0xb4bcca, 0x8e96a4))
                    },
                ),
            ]
        }
    }
}

/// Meccanico dei box: tuta chiara, casco e fascia del colore del mezzo. v bit 0..2 = posa: 0 in
/// ginocchio con la pistola, 1 in piedi che spazzola, 2 in piedi che pompa, 3 in piedi che saluta
/// (via libera), 4 in ginocchio che martella, 5 in piedi che sventola l'asciugamano, 6 in ginocchio
/// che spazzola. Bit 3: è un omino verde.
fn meccanico(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let q = f as f64 / 8.0;
    let on = sin(q * TAU);
    let posa = v & 7;
    let alieno = v & 8 != 0;
    let (tuta, testa) = if alieno { (VERDE, VERDE) } else { (BIANCO, pal(C)) };
    let giu = matches!(posa, 0 | 4 | 6);
    let hz = if giu { 7.0 } else { 13.0 };
    let hip = [if giu { -2.0 } else { 0.0 }, 0.0, hz + if posa == 2 { on * 1.4 } else { 0.0 }];
    let lean = match posa {
        0 | 4 | 6 => 0.45,
        2 => 0.4 - on * 0.18,
        _ => 0.12,
    };
    let sh = add(hip, [sin(lean) * 10.0, 0.0, cos(lean) * 10.0]);
    let mut P = vec![];
    // gambe: un ginocchio a terra, o dritte e larghe
    for s in [-1.0, 1.0] {
        let (kn, an) = if giu {
            if s > 0.0 {
                ([5.0, 3.0, 7.5], [5.0, 3.2, 0.8])
            } else {
                ([2.5, -3.0, 1.6], [-5.5, -3.0, 1.4])
            }
        } else {
            ([0.8, 3.0 * s, hz * 0.5], [0.0, 3.4 * s, 0.8])
        };
        P.push(asta(add(hip, [0.0, 2.2 * s, 0.0]), kn, 2.3, 2.0, tuta).g(1));
        P.push(asta(kn, an, 2.0, 1.8, tuta).g(1));
        P.push(b(add(an, [1.2, 0.0, 0.2]), [2.9, 1.7, 1.2], KB));
    }
    P.push(trave(hip, sh, [3.0, 3.8], [3.2, 4.4], tuta).g(2));
    P.push(
        trave(add(hip, mul(sub(sh, hip), 0.5)), add(hip, mul(sub(sh, hip), 0.68)), [3.4, 4.5], [3.4, 4.6], pal(C)).g(3),
    );
    // mani e attrezzo
    let mani: [V3; 2] = match posa {
        0 => [[11.0 + on * 0.5, -2.0, 6.5], [10.0 + on * 0.5, 2.0, 7.5]],
        4 => [[9.0, -2.0, 9.0 + max(0.0, on) * 11.0], [9.0, 3.0, 7.0]],
        1 => [[9.0, -2.0 + on * 5.0, 19.0 + cos(q * TAU) * 2.0], [2.0, 5.5, 11.0]],
        5 => [[8.0, -5.0, 28.0 + on * 3.0], [8.0, 5.0, 28.0 + on * 3.0]],
        6 => [[10.0, -2.0 + on * 4.0, 7.0], [9.0, 4.5, 8.0]],
        2 => [[9.0, -1.5, 13.0 + on * 3.5], [9.0, 1.5, 13.0 + on * 3.5]],
        _ => [[2.0, -9.0 - on * 2.4, 32.0], [2.0, 5.5, 11.0]],
    };
    for (s, m) in [(-1.0, mani[0]), (1.0, mani[1])] {
        let a = add(sh, [0.0, 4.6 * s, -1.0]);
        let k = ik(a, m, 6.5, 6.5, [-0.4, 0.8 * s, -1.0]);
        P.push(asta(a, k, 1.8, 1.6, tuta).g(4 + s as i32));
        P.push(asta(k, m, 1.6, 1.4, tuta).g(4 + s as i32));
        P.push(e(m, [1.7; 3], if alieno { VERDE } else { KB }));
    }
    match posa {
        0 => {
            // pistola: corpo, bussola lucida
            P.push(b([12.5 + on * 0.5, 0.0, 8.0], [3.0, 1.4, 1.8], ROSSO));
            P.push(asta([15.0 + on * 0.5, 0.0, 8.0], [18.5 + on * 0.5, 0.0, 8.0], 1.2, 1.2, CH));
        }
        5 => {
            // asciugamano teso tra le mani, che si gonfia
            for i in 0..3 {
                let z = 26.0 + on * 3.0 - i as f64 * 3.6;
                let x = 8.6 + (q * TAU - i as f64 * 0.9).cos() * i as f64 * 0.9;
                P.push(b([x, 0.0, z], [0.7, 5.6, 2.0], if i == 1 { pal(C) } else { BIANCO }));
            }
        }
        1 | 6 => {
            P.push(b(add(mani[0], [1.6, 0.0, 0.6]), [1.4, 3.6, 1.6], LEGNO));
            P.push(b(add(mani[0], [3.6, 0.0, 0.4]), [0.9, 3.4, 1.4], GIALLO));
        }
        2 => {
            // pompa a stantuffo
            P.push(b([9.0, 0.0, 1.0], [3.4, 2.4, 1.0], FERRO));
            P.push(asta([9.0, 0.0, 1.0], [9.0, 0.0, 9.0], 1.7, 1.7, ROSSO));
            P.push(asta([9.0, 0.0, 9.0], [9.0, 0.0, 13.0 + on * 3.5], 0.7, 0.7, CH));
            P.push(asta([9.0, -4.0, 13.0 + on * 3.5], [9.0, 4.0, 13.0 + on * 3.5], 1.0, 1.0, KB));
        }
        4 => {
            let m = mani[0];
            P.push(asta(m, add(m, [5.5, 0.0, 1.0]), 0.8, 0.8, LEGNO));
            P.push(b(add(m, [6.0, 0.0, 0.6]), [1.6, 1.8, 2.6], FERRO));
        }
        _ => {
            // bandierina a scacchi del via libera
            let m = mani[0];
            P.push(asta(m, add(m, [0.0, -1.0, 10.0]), 0.6, 0.6, LEGNO));
            P.push(
                b(add(m, [0.0, -6.0, 7.0]), [0.5, 5.0, 3.4], BIANCO)
                    .dec(|L, _| odd((L[1] / 2.5).floor() + (L[2] / 2.3).floor()).then_some(KB)),
            );
        }
    }
    let t = add(sh, [1.4, 0.0, 5.4]);
    let fm = Fm::su(t, [sin(lean * 0.5), 0.0, cos(lean * 0.5)]);
    if alieno {
        P.push(fm.gemma([4.6, 5.4, 5.0], testa).g(9));
        for s in [-1.0, 1.0] {
            P.push(e(add(t, [3.8, 2.4 * s, 0.6]), [1.2, 1.9, 2.2], KB));
        }
        P.push(asta(add(t, [0.0, 0.0, 4.0]), add(t, [0.0, on * 1.4, 9.0]), 0.6, 0.6, VERDE));
        P.push(e(add(t, [0.0, on * 1.4, 9.6]), [1.5; 3], GIALLO));
    } else {
        P.push(fm.gemma([4.9, 4.7, 5.0], testa).g(9));
        P.push(b(add(t, [3.6, 0.0, 0.2]), [1.6, 3.8, 1.7], KB));
    }
    P
}

/// Cric a leva, col piatto verso +x; f 0..7 = quanto è su.
fn cric(_C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let u = f as f64 / 7.0;
    let z = 3.0 + u * 5.0;
    let mut P = vec![b([-3.0, 0.0, 2.4], [8.0, 2.6, 1.0], ROSSO)];
    for x in [-9.5, 3.5] {
        for y in [-3.4, 3.4] {
            P.push(cy([x, y, 1.6], 1.6, 0.9, KB));
        }
    }
    P.push(asta([-8.0, 0.0, 2.6], [5.0, 0.0, z], 1.5, 1.3, ROSSO));
    P.push(b([6.0, 0.0, z + 0.8], [2.4, 2.6, 0.9], CH));
    P.push(asta([-9.0, 0.0, 3.0], [-19.0, 0.0, 22.0 - u * 9.0], 0.9, 0.9, GIALLO));
    P.push(asta([-19.0, -3.6, 22.0 - u * 9.0], [-19.0, 3.6, 22.0 - u * 9.0], 1.1, 1.1, KB));
    P
}

/// Pila di tre gomme con la riga del colore del mezzo.
fn gomme(C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let ax = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
    let c = pal(C);
    (0..3)
        .map(|i| {
            let o = [[0.0, 0.0], [0.7, 0.5], [-0.5, 0.3]][i];
            cy([o[0], o[1], 2.9 + i as f64 * 5.7], 7.6, 2.75, TY).ax(ax).dec(move |L, h| {
                if abs(h.n[2]) > 0.8 {
                    let r = hypot(L[0], L[2]) / 7.6;
                    return if r < 0.34 {
                        Some(RD)
                    } else if r < 0.62 {
                        Some(RIM)
                    } else if r > 0.76 && r < 0.88 {
                        Some(c)
                    } else {
                        None
                    };
                }
                (abs(L[1]) < 0.5).then_some(RD)
            })
        })
        .collect()
}

/// Una gomma sola in piedi, che rotola lungo x.
fn gomma(_C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![];
    wh(&mut P, [0.0, 0.0, 6.6], 6.6, 2.6, sp8(f), WO);
    P
}

/// Carrello degli attrezzi rosso, a cassetti, con la chiave sopra.
fn cassetta(_C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![b([0.0, 0.0, 9.0], [5.5, 8.0, 7.0], ROSSO).dec(|L, h| {
        if abs(h.n[0]) < 0.5 {
            return None;
        }
        let z = modp(L[2] + 7.0, 3.6);
        if z < 0.7 {
            return Some(p3(0x8a1a1c, 0x6a1012, 0x4a0a0c));
        }
        (z > 1.6 && z < 2.6 && abs(L[1]) < 2.6).then_some(CH)
    })];
    P.push(b([0.0, 0.0, 16.6], [5.8, 8.3, 0.7], KB));
    P.push(asta([-2.0, -5.0, 18.0], [2.0, 5.0, 18.0], 0.9, 0.9, CH));
    P.push(b([2.4, 6.0, 18.0], [1.8, 1.0, 0.9], CH));
    for (x, y) in [(-4.0, -6.0), (-4.0, 6.0), (4.0, -6.0), (4.0, 6.0)] {
        P.push(cy([x, y, 1.4], 1.4, 0.8, KB));
    }
    P
}

/// Semaforo del box, verso +x: v 0 rosso acceso, 1 verde.
fn semaforo(C: u32, _f: u32, v: u64) -> Vec<Prim> {
    const SP: Pal = p3(0x3a3f4a, 0x2a2e37, 0x1a1c22);
    let (r, g) = if v == 0 {
        (Pal::one(EM | 0xff4a38), p3(0x1f4a2c, 0x173a22, 0x0e2414))
    } else {
        (p3(0x5a1a18, 0x451312, 0x2a0a0a), Pal::one(EM | 0x4aff7a))
    };
    vec![
        e([0.0, 0.0, 1.4], [4.6, 4.6, 1.8], FERRO),
        asta([0.0, 0.0, 0.0], [0.0, 0.0, 32.0], 1.1, 1.1, FERRO),
        b([0.6, 0.0, 26.0], [2.0, 3.6, 6.4], KB).g(5),
        b([0.0, 0.0, 33.0], [2.6, 4.2, 0.8], pal(C)),
        e([2.4, 0.0, 29.0], [1.0, 2.4, 2.4], r),
        e([2.4, 0.0, 23.0], [1.0, 2.4, 2.4], g),
        b([-0.6, 0.0, 26.0], [1.6, 4.0, 6.8], SP),
    ]
}

/// Secchio del colore del mezzo con la schiuma (v 0), i pesci (1) o il miele (2).
fn secchio(C: u32, _f: u32, v: u64) -> Vec<Prim> {
    let f = Fm::su([0.0; 3], [0.0, 0.0, 1.0]);
    let mut P = vec![f.fr(0.0, [4.4, 4.4, 0.0], 9.5, [6.0, 6.0, 0.0], 2.2, pal(C)).g(1)];
    P.push(f.fr(8.4, [6.3, 6.3, 0.0], 9.8, [6.4, 6.4, 0.0], 2.4, CH).g(2));
    match v {
        1 => {
            const PE: Pal = p3(0xb8e4ff, 0x5aa8e0, 0x2a5a96);
            for (y, a) in [(-2.6, 0.5), (2.2, -0.3), (0.0, 0.1)] {
                P.push(asta([a * 3.0, y, 8.0], [a * 6.0, y * 1.5, 15.0], 1.9, 1.3, PE));
                P.push(b([a * 7.0, y * 1.6, 16.6], [0.7, 2.6, 1.4], PE));
            }
        }
        2 => {
            P.push(e([0.0, 0.0, 9.6], [5.4, 5.4, 2.0], GIALLO));
            P.push(asta([1.0, 1.0, 9.0], [3.6, 3.6, 19.0], 0.9, 0.9, LEGNO));
        }
        _ => {
            for (x, y, r) in [(-2.4, -2.0, 3.0), (2.4, -1.6, 2.7), (0.0, 2.4, 3.2), (0.4, 0.0, 3.6)] {
                P.push(e([x, y, 10.6], [r, r, r * 0.8], p3(0xffffff, 0xe4f4ff, 0xa8cce8)).g(3));
            }
        }
    }
    P
}

/// Balla di fieno con due spaghi e i ciuffi.
fn fieno(_C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    const FI: Pal = p3(0xffe894, 0xe8c04e, 0x9a7420);
    let mut P = vec![b([0.0, 0.0, 6.0], [10.0, 6.5, 6.0], FI).dec(|L, _| {
        if abs(abs(L[0]) - 5.0) < 0.7 {
            return Some(LEGNO);
        }
        odd(L[0] * 0.9 + (L[2] * 1.7).floor() * 1.3).then_some(p3(0xf6d870, 0xd4a83c, 0x8a6618))
    })];
    for (x, y) in [(-6.0, 1.0), (1.0, -3.0), (6.0, 2.0)] {
        P.push(asta([x, y, 11.0], [x + 1.6, y + 0.6, 16.0], 0.7, 0.4, FI));
        P.push(asta([x, y, 11.0], [x - 1.8, y - 0.8, 15.0], 0.7, 0.4, FI));
    }
    P
}

/// Da mangiare su una cassetta di legno: v 0 carote, 1 lattuga, 2 cosciotto, 3 pane, 4 lucido da
/// scarpe e fiocco.
fn cibo(_C: u32, _f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![b([0.0, 0.0, 3.5], [7.5, 6.0, 3.5], LEGNO)
        .dec(|L, _| (modp(L[2], 2.6) < 0.5).then_some(p3(0x8a5a2e, 0x6a4422, 0x4a2e14)))];
    match v {
        0 => {
            for (i, y) in [-3.6, 0.0, 3.6].iter().enumerate() {
                let z = 8.2 + (i == 1) as i32 as f64 * 1.8;
                P.push(asta([-3.0, *y, z], [6.5, y * 0.8, z - 0.4], 2.2, 0.5, OR));
                for d in [-1.4, 0.0, 1.4] {
                    P.push(asta([-3.0, *y, z], [-8.5, y + d * 1.6, z + 3.0 - abs(d)], 0.8, 0.5, VERDE));
                }
            }
        }
        1 => {
            P.push(e([0.0, 0.0, 10.4], [5.4, 5.4, 4.6], p3(0xe2ffb0, 0xa6e26a, 0x5a9a34)));
            for i in 0..6 {
                let (s, c) = (i as f64 * TAU / 6.0).sin_cos();
                P.push(e([c * 4.6, s * 4.6, 9.4], [3.4, 3.4, 4.0], VERDE));
            }
        }
        2 => {
            P.push(e([-0.5, 0.0, 11.0], [6.2, 4.6, 4.8], p3(0xe89058, 0xb85a2c, 0x6a2c12)));
            P.push(asta([4.0, 0.0, 11.4], [11.0, 0.0, 14.0], 1.2, 1.0, BIANCO));
            P.push(e([11.6, -1.2, 14.6], [1.6; 3], BIANCO));
            P.push(e([11.6, 1.2, 14.0], [1.6; 3], BIANCO));
        }
        3 => {
            for y in [-2.8, 2.8] {
                P.push(
                    e([0.0, y, 9.4], [6.6, 2.8, 2.8], p3(0xffd896, 0xd89a4c, 0x8a5520))
                        .dec(|L, _| (modp(L[0], 3.4) < 0.7).then_some(p3(0xfff0cc, 0xf0c888, 0xb07a3c))),
                );
            }
        }
        _ => {
            P.push(cy([-2.5, -1.5, 8.6], 3.2, 1.5, KB).ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]));
            P.push(b([3.0, 2.0, 8.6], [3.4, 1.6, 1.4], LEGNO));
            P.push(b([3.0, 2.0, 10.6], [3.2, 1.4, 0.8], KB));
        }
    }
    P
}

/// Incudine sul ceppo, col ferro di cavallo rovente.
fn incudine(_C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let c = if f % 8 < 4 { 0xffb03a } else { 0xff7a26 };
    let mut P = vec![cy([0.0, 0.0, 4.0], 5.4, 4.0, LEGNO).ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]])];
    P.push(b([0.0, 0.0, 9.0], [2.6, 2.2, 1.4], FERRO));
    P.push(b([0.0, 0.0, 11.6], [4.0, 6.4, 1.5], FERRO));
    P.push(asta([0.0, 6.0, 11.8], [0.0, 11.0, 12.4], 1.4, 0.5, FERRO));
    for i in 0..5 {
        let (s, k) = (i as f64 * PI / 4.0).sin_cos();
        P.push(e([k * 2.8, s * 2.8 - 1.5, 13.8], [1.1, 1.1, 0.9], Pal::one(EM | c)));
    }
    P
}

/// Panca con l'asciugamano del colore del mezzo, la borraccia e la borsa.
fn panca(C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![];
    for y in [-3.4, 0.0, 3.4] {
        P.push(b([0.0, y, 11.0], [17.0, 1.4, 0.9], LEGNO));
    }
    for x in [-13.0, 13.0] {
        P.push(b([x, 0.0, 5.2], [1.2, 4.4, 5.2], FERRO));
    }
    P.push(b([-9.0, -0.6, 12.6], [4.0, 5.4, 0.7], pal(C)).dec(|L, _| (abs(L[1] + 3.6) < 0.8).then_some(BIANCO)));
    P.push(b([-9.0, -5.4, 9.0], [4.0, 0.7, 4.0], pal(C)));
    P.push(asta([4.0, 0.0, 11.8], [4.0, 0.0, 18.0], 2.0, 2.0, p3(0xd8f4ff, 0x7accf4, 0x3a84b8)));
    P.push(asta([4.0, 0.0, 18.0], [4.0, 0.0, 20.4], 1.2, 1.0, ROSSO));
    P.push(e([12.0, 0.0, 14.6], [3.8, 3.4, 3.4], p3(0x5a6a8a, 0x3c4866, 0x222a40)));
    P
}

/// La colonna di servizio, verso +x: v 0 rifornimento, 1 ricarica elettrica, 2 macchina del
/// caffè, 3 doccia, 4 ossigenatore, 5 torre di lancio. f = spie.
fn torre(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let lampo = f % 8 < 4;
    let spia = |c: u32, b: u32| if lampo { Pal::one(EM | c) } else { p3(b, b, shade(b, 0.7)) };
    let mut P = vec![];
    match v {
        1 => {
            P.push(b([0.0, 0.0, 14.0], [3.4, 5.4, 14.0], BIANCO).g(1).dec(move |L, h| {
                if h.n[0] < 0.8 {
                    return None;
                }
                // il fulmine
                let (y, z) = (L[1], L[2] - 4.0);
                let k = (z > 0.0 && z < 5.0 && abs(y - z * 0.45 + 0.6) < 1.1)
                    || (z <= 0.6 && z > -4.5 && abs(y - z * 0.45 - 0.8) < 1.1);
                k.then_some(Pal::one(EM | 0x35d46a))
            }));
            P.push(b([0.0, 0.0, 29.0], [3.8, 5.8, 1.2], pal(C)));
            P.push(e([0.0, 0.0, 31.4], [1.8, 1.8, 1.6], spia(0x4aff8a, 0x1f6a3a)));
        }
        2 => {
            P.push(b([0.0, 0.0, 8.0], [5.0, 7.0, 8.0], LEGNO));
            P.push(b([-1.6, 0.0, 22.0], [3.4, 6.0, 6.0], ROSSO).g(1));
            P.push(b([1.6, 0.0, 26.4], [4.6, 6.0, 1.8], CH).g(2));
            P.push(asta([3.6, 0.0, 24.6], [3.6, 0.0, 22.0], 0.9, 0.9, KB));
            P.push(asta([3.6, 0.0, 16.4], [3.6, 0.0, 19.6], 1.6, 2.0, BIANCO));
            P.push(e([1.8, 4.2, 24.0], [0.8, 0.9, 0.9], spia(0xff5a3a, 0x7a2018)));
        }
        3 => {
            P.push(e([0.0, 0.0, 1.4], [5.0, 5.0, 1.6], CH));
            P.push(asta([0.0, 0.0, 0.0], [0.0, 0.0, 44.0], 1.3, 1.3, CH));
            P.push(asta([0.0, 0.0, 44.0], [15.0, 0.0, 46.0], 1.2, 1.2, CH));
            P.push(e([15.5, 0.0, 44.0], [4.6, 4.6, 2.0], pal(C)));
            P.push(b([1.0, 0.0, 20.0], [1.6, 3.4, 1.2], ROSSO));
        }
        4 => {
            const VT_: Pal = p3(VT | 0xd4f4ff, VT | 0x7cc8ee, VT | 0x4a86b4);
            P.push(cy([0.0, 0.0, 3.0], 7.0, 3.0, pal(C)).ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]));
            P.push(cy([0.0, 0.0, 16.0], 5.6, 10.0, VT_).ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]));
            P.push(
                cy([0.0, 0.0, 14.0], 4.8, 8.0, p3(0x9ae0ff, 0x4ab0ec, 0x2a78b8))
                    .ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]])
                    .dec(move |L, _| {
                        let z = modp(L[1] + f as f64 * 0.7 + L[0], 5.6);
                        (z < 1.2 && odd(L[0] * 0.5)).then_some(BIANCO)
                    }),
            );
            P.push(cy([0.0, 0.0, 27.4], 6.2, 1.6, FERRO).ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]));
        }
        5 => {
            for (x, y) in [(-4.5, -4.5), (-4.5, 4.5), (4.5, -4.5), (4.5, 4.5)] {
                P.push(asta([x, y, 0.0], [x * 0.7, y * 0.7, 46.0], 1.0, 0.8, ROSSO));
            }
            for i in 0..4 {
                let z = 5.0 + i as f64 * 12.0;
                let k = 4.4 - i as f64 * 0.35;
                P.push(b([0.0, 0.0, z], [k, k, 0.7], if i % 2 == 0 { BIANCO } else { ROSSO }));
                if i < 3 {
                    P.push(asta([k, -k, z], [k * 0.92, k * 0.92, z + 12.0], 0.6, 0.6, BIANCO));
                }
            }
            P.push(b([8.0, 0.0, 22.0], [6.0, 1.6, 1.2], GIALLO));
            P.push(e([0.0, 0.0, 48.0], [2.0, 2.0, 1.8], spia(0xff4a3a, 0x7a1a18)));
        }
        _ => {
            P.push(b([0.0, 0.0, 1.0], [6.5, 8.5, 1.0], FERRO));
            P.push(b([0.0, 0.0, 14.0], [4.4, 6.4, 12.0], pal(C)).g(1).dec(|L, h| {
                if h.n[0] < 0.8 {
                    return None;
                }
                if L[2] > 3.0 && L[2] < 9.0 && abs(L[1]) < 4.4 {
                    return Some(if L[2] > 5.0 && L[2] < 7.0 && modp(L[1], 2.2) < 1.4 {
                        Pal::one(EM | 0xffd84a)
                    } else {
                        KB
                    });
                }
                (L[2] < -2.0 && abs(L[1]) < 1.4).then_some(BIANCO)
            }));
            P.push(b([0.0, 0.0, 27.2], [5.0, 7.0, 1.4], BIANCO));
            P.push(e([0.0, 0.0, 30.2], [2.2, 2.2, 1.9], spia(0xffa21e, 0x7a4a10)));
        }
    }
    P
}
