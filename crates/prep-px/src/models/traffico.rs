//! Il traffico della strada vera: vetture, furgone, autocarro, autobus, scooter. Più semplici e
//! più spenti delle skin, così i mezzi del gruppo si vedono per primi. C = colore, f = giro delle
//! ruote.

use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "t_berlina" => berlina,
        "t_piccola" => piccola,
        "t_suv" => suv,
        "t_furgone" => furgone,
        "t_camion" => camion,
        "t_autobus" => autobus,
        "t_scooter" => scooter,
        "t_bici" => bici,
        "t_persona" => persona,
        "t_dehors" => dehors,
        "t_fioriera" => fioriera,
        "t_panchina" => panchina,
        _ => return None,
    })
}

/// Vetro del traffico: opaco, non si vede chi guida.
const VE: Pal = p3(0x8fa9c4, 0x3c4d63, 0x1c2430);

fn auto(C: u32, f: u32, sag: &[[f64; 2]], cab: &[[f64; 2]], hw: f64, ruote: [f64; 2]) -> Vec<Prim> {
    let Cp = pal_k(C, 1.22, 0.66);
    let mut P = vec![];
    let (x0, x1) = sag.iter().fold((1e9f64, -1e9f64), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    P.push(pr(sag, hw, Cp, top(hw - 1.4)).g(1).dec(move |L, h| {
        let (y, z) = (abs(L[1]), L[2]);
        if h.n[0] > 0.5 && z > 7.0 && z < 11.5 {
            return if y > hw - 5.5 { Some(HL) } else { (y < 6.0).then_some(KB) };
        }
        if h.n[0] < -0.5 && z > 8.0 && z < 12.0 {
            return (y > hw - 5.5).then_some(TL);
        }
        (z < 5.0).then_some(KB)
    }));
    let (c0, c1) = cab.iter().fold((1e9f64, -1e9f64), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let z1 = cab.iter().fold(0.0f64, |a, p| a.max(p[1]));
    let mz = (c0 + c1) / 2.0 - 2.0;
    P.push(pr(cab, hw - 1.6, Cp, top(hw - 4.6)).g(1).dec(move |L, h| {
        if h.n[2] > 0.85 || L[2] > z1 - 1.4 {
            return None;
        }
        let montante = abs(h.n[1]) > 0.6 && abs(L[0] - mz) < 1.0;
        (!montante).then_some(VE)
    }));
    for x in ruote {
        for y in [-(hw - 1.6), hw - 1.6] {
            wh(&mut P, [x, y, 5.0], 5.0, 1.8, sp8(f), WN);
        }
    }
    let _ = (x0, x1);
    P
}

fn berlina(C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let sag = [[28.0, 3.4], [28.6, 10.0], [25.0, 12.0], [-26.0, 13.0], [-28.0, 11.0], [-27.6, 3.4]];
    let cab = [[13.0, 12.0], [5.0, 19.4], [-12.0, 19.6], [-22.0, 12.6]];
    auto(C, f, &sag, &cab, 11.0, [17.0, -17.0])
}

fn piccola(C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let sag = [[21.0, 3.4], [21.8, 9.6], [18.0, 12.2], [-20.0, 13.4], [-21.4, 10.0], [-20.6, 3.4]];
    let cab = [[12.0, 12.0], [5.0, 20.2], [-15.0, 20.2], [-20.0, 13.0]];
    auto(C, f, &sag, &cab, 10.2, [13.0, -13.0])
}

fn suv(C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let sag = [[27.0, 4.4], [27.6, 13.0], [24.0, 15.4], [-26.0, 15.8], [-27.4, 12.0], [-26.6, 4.4]];
    let cab = [[14.0, 15.0], [8.0, 23.6], [-21.0, 23.6], [-26.0, 15.4]];
    auto(C, f, &sag, &cab, 11.8, [16.6, -16.6])
}

fn furgone(C: u32, f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let sag = [[33.0, 4.0], [33.4, 14.0], [28.0, 17.0], [20.0, 30.0], [-33.0, 30.6], [-33.6, 4.0]];
    P.push(pr(&sag, 12.4, pal_k(C, 1.22, 0.7), top(11.4)).g(1).dec(|L, h| {
        let (x, y, z) = (L[0], abs(L[1]), L[2]);
        if h.n[0] > 0.4 {
            if z > 17.6 && z < 28.0 {
                return Some(VE);
            }
            return (y > 7.0 && z > 9.0 && z < 13.0).then_some(HL);
        }
        if h.n[0] < -0.5 {
            return if y > 9.4 && z > 8.0 && z < 14.0 { Some(TL) } else { (y < 0.5).then_some(KB) };
        }
        if abs(h.n[1]) > 0.6 {
            if z < 6.0 {
                return Some(KB);
            }
            if x > 11.0 && x < 24.0 - (z - 17.0) * 0.55 && z > 17.6 && z < 27.0 {
                return Some(VE);
            }
        }
        None
    }));
    for x in [21.0, -21.0] {
        for y in [-11.4, 11.4] {
            wh(&mut P, [x, y, 5.6], 5.6, 1.8, sp8(f), WN);
        }
    }
    P
}

/// Motrice e semirimorchio, il telone nel colore C con una fascia chiara (nessuna scritta).
fn camion(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let cab = pal([0xf0f2f4, 0xd84a3a, 0x3a6ea8, 0xe8b23a][(v & 3) as usize]);
    let sag = [[76.0, 6.0], [76.6, 20.0], [74.0, 38.0], [52.0, 40.0], [52.0, 6.0]];
    P.push(pr(&sag, 14.4, cab, top(13.6)).g(1).dec(|L, h| {
        let (y, z) = (abs(L[1]), L[2]);
        if h.n[0] > 0.5 {
            if z > 22.0 && z < 34.0 {
                return Some(VE);
            }
            if z < 11.0 {
                return Some(if y > 9.0 { HL } else { KB });
            }
            return (z > 13.0 && z < 19.0 && y < 9.0).then_some(if modp(z, 2.4) < 1.2 { KB } else { CH });
        }
        (abs(h.n[1]) > 0.6 && L[0] > 60.0 && L[0] < 72.0 && z > 22.0 && z < 33.0).then_some(VE)
    }));
    P.push(b([-16.0, 0.0, 31.0], [62.0, 14.8, 19.0], pal_k(C, 1.2, 0.72)).g(2).dec(move |L, h| {
        if abs(h.n[1]) > 0.6 {
            if L[2] < -16.6 {
                return Some(CH);
            }
            if abs(L[2] - 2.0) < 4.6 {
                return Some(WT);
            }
            return (modp(L[0], 24.8) < 0.9).then_some(sh3(C, 0.8, 0.72, 0.5));
        }
        if h.n[0] < -0.5 {
            return if abs(L[1]) < 0.6 || L[2] < -15.0 { Some(KB) } else { Some(WT) };
        }
        None
    }));
    P.push(b([-16.0, 0.0, 9.6], [58.0, 6.0, 2.4], KB));
    P.push(b([-77.6, 0.0, 9.0], [0.8, 13.0, 2.0], TL));
    for x in [66.0, 40.0, -46.0, -58.0, -70.0] {
        for y in [-13.0, 13.0] {
            wh(&mut P, [x, y, 6.6], 6.6, 2.0, sp8(f), WN);
        }
    }
    P
}

fn autobus(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let notte = v & 256 != 0;
    P.push(
        pr(
            &[[70.0, 5.0], [71.0, 16.0], [68.0, 38.0], [-70.0, 38.0], [-71.0, 5.0]],
            15.0,
            pal_k(C, 1.2, 0.7),
            top(14.2),
        )
        .g(1)
        .dec(move |L, h| {
            let (x, y, z) = (L[0], abs(L[1]), L[2]);
            let vetro = if notte { Pal::one(EM | 0xffe7a6) } else { VE };
            if h.n[0] > 0.5 {
                if z > 31.0 && z < 36.0 && y < 10.0 {
                    return Some(p3(EM | 0xffb13b, EM | 0xffb13b, EM | 0xe08a1a));
                }
                if z > 14.0 && z < 30.0 {
                    return Some(vetro);
                }
                return (z < 10.0 && y > 9.0).then_some(HL);
            }
            if h.n[0] < -0.5 {
                return if z > 20.0 && z < 32.0 { Some(VE) } else { (y > 11.0 && z < 16.0).then_some(TL) };
            }
            if abs(h.n[1]) > 0.6 {
                if z < 7.0 {
                    return Some(KB);
                }
                let porta = (abs(x - 52.0) < 7.0 || abs(x + 4.0) < 7.0) && L[1] < 0.0;
                if porta && z < 32.0 {
                    return Some(if modp(x, 7.0) < 0.8 { KB } else { vetro });
                }
                if z > 18.0 && z < 31.0 {
                    return Some(if modp(x, 17.5) < 1.2 { KB } else { vetro });
                }
                return (z > 12.0 && z < 14.4).then_some(WT);
            }
            None
        }),
    );
    for x in [44.0, -42.0] {
        for y in [-13.6, 13.6] {
            wh(&mut P, [x, y, 6.4], 6.4, 2.0, sp8(f), WN);
        }
    }
    P
}

fn scooter(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let Cp = pal(C);
    for x in [14.0, -13.0] {
        wh(&mut P, [x, 0.0, 4.6], 4.6, 1.6, sp8(f), WN);
    }
    P.push(pr(&[[10.0, 5.0], [13.0, 8.0], [10.0, 22.0], [7.6, 22.0], [7.0, 5.0]], 5.0, Cp, top(3.4)).g(1));
    P.push(pr(&[[8.0, 5.0], [8.0, 7.4], [-6.0, 7.4], [-6.0, 5.0]], 4.4, KB, PO).g(1));
    P.push(pr(&[[-3.0, 6.0], [-4.0, 15.0], [-19.0, 16.4], [-18.0, 8.0]], 4.6, Cp, top(3.6)).g(1));
    P.push(b([-10.0, 0.0, 17.0], [7.0, 3.6, 1.4], KB));
    P.push(b([11.6, 0.0, 20.0], [0.6, 2.0, 1.4], HL));
    P.push(b([-19.4, 0.0, 13.6], [0.5, 2.4, 1.0], TL));
    if v & 64 != 0 {
        return P;
    }
    // chi guida: casco integrale e giacca, nessun volto
    let g = [0x5a6474, 0x4a5a48, 0x6a5648][(v & 3) as usize % 3];
    P.push(cap([-9.0, 0.0, 19.0], [-6.0, 0.0, 30.0], 4.4, pal(g)));
    for y in [-1.0, 1.0] {
        P.push(cap([-5.6, 4.0 * y, 28.0], [7.0, 5.4 * y, 23.0], 1.5, pal(g)));
        P.push(cap([-8.0, 2.6 * y, 18.6], [3.0, 3.6 * y, 16.0], 2.0, p3(0x4a5268, 0x343a4c, 0x1e222e)));
        P.push(cap([3.0, 3.6 * y, 16.0], [4.0, 3.2 * y, 8.0], 1.7, p3(0x4a5268, 0x343a4c, 0x1e222e)));
    }
    P.push(e([-4.6, 0.0, 36.0], [4.8, 4.4, 4.8], WT).dec(|L, _| (L[0] > 1.6 && abs(L[2] - 0.2) < 1.7).then_some(BK)));
    P
}

/// La bicicletta di città, col cestino. Chi pedala muove le gambe al passo delle ruote.
fn bici(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let Cp = pal(C);
    for x in [11.6, -11.6] {
        P.push(cy([x, 0.0, 7.0], 7.0, 0.7, KB).dec(|L, _| (L[0].hypot(L[2]) < 5.6).then_some(CH)));
    }
    for (a, b) in [
        ([-11.6, 7.0], [-6.0, 17.0]),
        ([-1.0, 6.0], [-6.0, 17.0]),
        ([-1.0, 6.0], [8.6, 16.0]),
        ([8.4, 19.0], [11.6, 7.0]),
        ([-11.6, 7.0], [-1.0, 6.0]),
    ] {
        P.push(cap([a[0], 0.0, a[1]], [b[0], 0.0, b[1]], 0.9, Cp));
    }
    P.push(b([12.4, 0.0, 17.0], [3.0, 3.6, 2.4], p3(0xb88a50, 0x8a6236, 0x5a3e20)));
    P.push(cap([7.6, -4.4, 21.0], [7.6, 4.4, 21.0], 0.8, KB));
    if v & 64 != 0 {
        return P;
    }
    let giacca = [0xc86a4a, 0x4a78a8, 0xd0b060, 0x6a9a6a][(v & 3) as usize];
    let gonna = [0x3a4258, 0x5a4a3a, 0x2f4a4a, 0x6a3a4a][(v >> 2 & 3) as usize];
    P.push(cap([-6.0, 0.0, 20.0], [-2.4, 0.0, 30.0], 3.8, pal(giacca)));
    let ph = sp8(f);
    for y in [-1.0, 1.0] {
        let a = ph + if y > 0.0 { std::f64::consts::PI } else { 0.0 };
        let piede = [-1.0 + 3.4 * a.cos(), 2.4 * y, 6.0 + 3.4 * a.sin()];
        let gin = ik([-5.6, 2.2 * y, 19.0], piede, 8.4, 8.4, [1.0, 0.0, 0.4]);
        P.push(cap([-5.6, 2.2 * y, 19.0], gin, 1.8, pal(gonna)));
        P.push(cap(gin, piede, 1.4, pal(gonna)));
        P.push(cap([-2.6, 3.4 * y, 28.6], [7.4, 4.0 * y, 21.6], 1.2, pal(giacca)));
    }
    let capo = [0x3a2a20, 0xf0ece0, 0x8a5a2c, 0xd84a3a][(v >> 1 & 3) as usize];
    P.push(e([-0.8, 0.0, 36.0], [3.6, 3.2, 3.9], p3(0xe0aa82, 0xc08a64, 0x8a5c40)));
    P.push(e([-1.6, 0.0, 37.4], [3.9, 3.6, 3.6], pal(capo)));
    P
}

/// Una persona a passeggio (f = passo): forme semplici, abiti di tanti colori. `v`: giacca,
/// calzoni o gonna, capelli o cappello, borsa.
fn persona(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let sotto = [0x36405c, 0x6a5a48, 0x2e3238, 0x7a8290, 0x4a5a3a][(v % 5) as usize];
    let pelle = [p3(0xf0bc94, 0xd09a72, 0x9a6a4a), p3(0xb07a52, 0x8a5a3a, 0x5a3a24), p3(0xe0a880, 0xba845e, 0x86583c)]
        [(v / 5 % 3) as usize];
    let capo = [0x3a2a20, 0x8a5a2c, 0xd8c088, 0x4a4a52, 0xc8453a, 0xe8e4da][(v / 15 % 6) as usize];
    let gonna = (v / 90).is_multiple_of(3);
    let ph = f as f64 * std::f64::consts::PI / 4.0;
    let fermo = v & 1024 != 0;
    let k = if fermo { 0.0 } else { 1.0 };
    for y in [-1.0, 1.0] {
        let a = (ph + if y > 0.0 { std::f64::consts::PI } else { 0.0 }).sin() * k;
        P.push(cap([0.0, 1.7 * y, 10.0], [a * 4.4, 1.7 * y, 1.6 + (a * 1.2).max(0.0)], 1.5, pal(sotto)));
        P.push(cap([0.0, 3.6 * y, 16.4], [-a * 3.6, 4.2 * y, 10.4], 1.2, pal(C)));
    }
    P.push(cap([0.0, 0.0, 11.6], [0.2, 0.0, 16.0], 3.2, pal(C)));
    if gonna {
        P.push(cap([0.0, 0.0, 7.4], [0.0, 0.0, 11.0], 3.0, pal(C)));
    }
    P.push(e([0.4, 0.0, 21.2], [2.5, 2.3, 2.7], pelle));
    P.push(e([-0.4, 0.0, 22.2], [2.8, 2.6, 2.4], pal(capo)));
    if (v / 270).is_multiple_of(3) {
        P.push(b([0.4, 4.8, 8.4], [2.0, 0.9, 1.9], p3(0xd8a24a, 0xa87830, 0x70501e)));
    }
    P
}

/// Un tavolino all'aperto con due sedie; `v` pari: con l'ombrellone nel colore C.
fn dehors(C: u32, _f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let legno = p3(0xc89a60, 0x9a7040, 0x664826);
    P.push(cap([0.0, 0.0, 0.8], [0.0, 0.0, 8.4], 0.8, KB));
    P.push(e([0.0, 0.0, 9.0], [5.4, 5.4, 0.9], WT));
    for x in [-1.0, 1.0] {
        P.push(b([8.6 * x, 0.0, 4.8], [2.4, 2.6, 0.7], legno));
        P.push(b([11.0 * x, 0.0, 8.4], [0.5, 2.6, 3.4], legno));
        P.push(b([8.6 * x, 0.0, 2.2], [1.9, 2.0, 2.2], KB));
    }
    if v & 1 == 0 {
        P.push(cap([0.0, 0.0, 9.0], [0.0, 0.0, 27.0], 0.7, WT));
        P.push(e([0.0, 0.0, 26.0], [15.0, 15.0, 4.4], pal(C)).dec(|L, _| {
            let a = L[1].atan2(L[0]) * 4.0 / std::f64::consts::PI;
            ((a.floor() as i64) & 1 == 0).then_some(WT)
        }));
    }
    P
}

/// Una fioriera lunga con la siepe, per il bordo dei dehors e delle piazze.
fn fioriera(C: u32, _f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![b([0.0, 0.0, 3.6], [11.0, 4.0, 3.6], pal(C))];
    for k in 0..4 {
        let x = -8.0 + k as f64 * 5.4;
        P.push(e([x, 0.0, 9.4], [3.9, 3.8, 3.8], p3(0x6aa04a, 0x4a7a36, 0x2e5224)));
        let fi = [0xe85a6a, 0xffd050, 0xf4f0f0, 0xc070d0][((v + k) % 4) as usize];
        P.push(e([x + 1.0, 1.6, 12.4], [1.3, 1.3, 1.2], pal(fi)));
        P.push(e([x - 1.4, -1.8, 12.0], [1.3, 1.3, 1.2], pal(fi)));
    }
    P
}

/// Una panchina.
fn panchina(C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![b([0.0, 0.0, 5.6], [11.0, 2.8, 0.8], pal(C)), b([0.0, -2.8, 9.6], [11.0, 0.6, 2.2], pal(C))];
    for x in [-8.0, 8.0] {
        P.push(b([x, 0.0, 2.6], [0.8, 2.4, 2.6], KB));
    }
    P
}
