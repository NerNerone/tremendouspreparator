//! Skin con ruote e mezzi (`models1.js`).

use super::*;
use crate::js::to_u32;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "mono" => mono,
        "kart" => kart,
        "gabbiano" => gabbiano,
        "atos" => atos,
        "taxi" => taxi,
        "furgone" => furgone,
        "moto" => moto,
        "bici" => bici,
        "monopattino" => monopattino,
        "trattore" => trattore,
        "motocarro" => motocarro,
        "spazzaneve" => spazzaneve,
        "carrello" => carrello,
        "sedia" => sedia,
        "vasca" => vasca,
        "razzo" => razzo,
        "aereo" => aereo,
        "ufo" => ufo,
        _ => return None,
    })
}

fn mono(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let nose = |L: V3, _: &Hit| (abs(L[1]) < 0.9 && L[2] > 1.6).then_some(WT);
    let mut P = vec![
        b([0.0, 0.0, 2.2], [24.0, 9.0, 1.0], KB),
        e([-4.0, 0.0, 6.0], [15.0, 9.4, 4.6], Cp).g(1).dec(|L, _| (L[2] > 2.4 && abs(L[1]) < 1.0).then_some(WT)),
        e([11.0, 0.0, 6.2], [21.0, 4.2, 3.4], Cp).g(1).ax(rot_y(0.06)).dec(nose),
        e([-13.0, 0.0, 9.5], [13.0, 4.6, 5.2], Cp).g(1),
        e([-6.0, 0.0, 13.4], [4.0, 2.6, 4.2], KB).g(2),
        helm([-0.5, 0.0, 12.6], WT, 3.6),
        // il montante dell'halo, davanti al casco (prima lo trafiggeva)
        cap([9.0, 0.0, 10.6], [4.6, 0.0, 15.4], 0.6, KB),
        b([-28.0, 0.0, 15.0], [3.2, 12.0, 1.0], Cp),
        b([-26.8, 0.0, 17.2], [1.6, 12.0, 0.7], KB),
        b([-27.0, 12.4, 12.5], [4.0, 0.5, 5.0], Cp),
        b([-27.0, -12.4, 12.5], [4.0, 0.5, 5.0], Cp),
        b([-25.0, 0.0, 10.0], [1.0, 0.8, 4.0], KB),
        b([28.5, 0.0, 2.4], [3.2, 15.0, 0.7], KB),
        b([27.5, 0.0, 3.6], [2.0, 14.0, 0.5], Cp),
        b([28.5, 15.0, 3.4], [3.4, 0.5, 1.8], Cp),
        b([28.5, -15.0, 3.4], [3.4, 0.5, 1.8], Cp),
        e([4.0, 5.6, 11.4], [1.0, 1.4, 0.7], Cp),
        e([4.0, -5.6, 11.4], [1.0, 1.4, 0.7], Cp),
    ];
    for sg in [-1.0, 1.0] {
        wh(&mut P, [-18.0, 13.0 * sg, 7.0], 7.0, 4.2, sp, WO);
        wh(&mut P, [17.0, 12.6 * sg, 6.0], 6.0, 3.2, sp, WO);
        P.push(e([17.0, 7.6 * sg, 6.4], [0.9, 5.0, 0.5], KB));
        P.push(e([-18.0, 8.4 * sg, 7.5], [0.9, 5.0, 0.5], KB));
    }
    P
}

fn kart(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let v = (f & 1) as f64 * 0.35;
    let mut P = vec![
        b([0.0, 0.0, 3.0], [17.0, 9.0, 0.8], KB),
        pr(&[[10.0, 2.5], [24.0, 3.0], [24.0, 6.5], [12.0, 8.5]], 9.5, Cp, top(7.0))
            .g(1)
            .dec(|L, h| (h.n[0] > 0.6 && abs(L[1]) < 4.0 && L[2] > 4.0).then_some(WT)),
        b([25.0, 0.0, 3.5], [1.2, 10.0, 1.6], KB),
        b([-21.0, 0.0, 5.0], [1.4, 13.0, 1.8], KB),
    ];
    for sg in [-1.0, 1.0] {
        P.push(pr(
            &[[-12.0, 2.5], [10.0, 2.5], [10.0, 6.0], [-10.0, 6.8]],
            2.0,
            Cp,
            PrOpt { y: 11.5 * sg, top: Some(1.5), ..PO },
        ));
    }
    // sedile a guscio: seduta bassa sotto il bacino, schienale dietro (prima il pilota ci stava
    // dentro)
    P.push(pr(
        &[[-15.0, 3.0], [-3.0, 3.0], [-3.0, 4.6], [-11.0, 4.6], [-12.5, 13.0], [-16.0, 12.5]],
        5.5,
        KB,
        top(5.0),
    ));
    P.push(b([-14.0, -7.6, 8.0 + v], [4.0, 3.5, 3.5], p3(0xd9dde3, 0x9aa1ad, 0x5a5f68)));
    P.push(cap([-16.0, -7.6, 10.0 + v], [-22.0, -9.0, 11.0 + v], 1.1, CH));
    P.push(cap([14.0, 0.0, 4.0], [7.0, 0.0, 12.0 + v], 0.7, KB));
    P.push(e([6.5, 0.0, 12.8 + v], [0.7, 3.6, 3.6], KB).ax(rot_y(-1.1)));
    for sg in [-1.0, 1.0] {
        wh(&mut P, [-14.0, 13.0 * sg, 5.0], 5.0, 3.6, sp, WN);
        wh(&mut P, [13.0, 12.0 * sg, 4.2], 4.2, 2.6, sp, WN);
    }
    rider(
        &mut P,
        Rider {
            hip: [-8.0, 0.0, 8.0 + v],
            lean: 0.35,
            c: C,
            hands: Some(sym([7.0, 3.0, 13.0 + v])),
            knees: Some(sym([7.0, 4.5, 10.0])),
            feet: sym([15.0, 4.0, 6.0]),
            ..Default::default()
        },
    );
    P
}

fn gabbiano(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal_k(C, 1.25, 0.62);
    let sp = sp8(f);
    let mut P = vec![];
    let body = move |L: V3, h: &Hit| -> Option<Pal> {
        let n = h.n;
        if L[2] < 6.2 {
            return Some(KB);
        }
        if n[0] > 0.7 && L[2] > 7.0 && L[2] < 10.0 && abs(L[1]) > 7.5 && abs(L[1]) < 12.5 {
            return Some(HL);
        }
        if n[0] > 0.7 && L[2] < 9.0 {
            return Some(KB);
        }
        if n[0] < -0.7 && L[2] > 9.0 && L[2] < 12.0 && abs(L[1]) > 4.0 {
            return Some(TL);
        }
        if n[0] < -0.7 && L[2] < 9.0 {
            return Some(KB);
        }
        if abs(n[1]) > 0.6 && abs(L[2] - 9.4) < 0.45 && L[0] > -27.0 {
            return Some(sh3(C, 0.95, 0.72, 0.5));
        }
        if n[2] > 0.9 && L[0] > 17.0 && abs(L[1]) < 9.0 && abs(L[0] - 25.0) < 0.5 {
            return Some(KB);
        }
        None
    };
    P.push(
        pr(
            &[
                [34.0, 6.0],
                [34.6, 10.6],
                [22.0, 14.0],
                [-32.0, 14.4],
                [-33.0, 13.9],
                [-33.0, 4.0],
                [-30.0, 3.0],
                [30.0, 3.0],
            ],
            14.5,
            Cp,
            top(13.5),
        )
        .dec(body)
        .g(1),
    );
    P.push(pr(&[[17.0, 13.6], [3.0, 21.0], [-10.0, 21.0], [-30.0, 13.8]], 13.0, Cp, top(10.0)).g(1).dec(|L, h| {
        let n = h.n;
        if n[0] > 0.35 {
            return Some(GV);
        }
        if n[0] < -0.25 {
            return odd(L[2] * 1.2).then_some(KB);
        }
        if abs(n[1]) > 0.6 && L[2] > 14.8 && L[0] > -15.0 && L[0] < 11.0 && abs(L[0] + 2.0) > 0.7 {
            return Some(GV);
        }
        if n[2] > 0.9 && abs(L[1]) < 0.5 {
            return Some(KB);
        }
        None
    }));
    for sg in [-1.0, 1.0] {
        wh(&mut P, [-20.0, 13.6 * sg, 6.8], 6.8, 3.4, sp, Wo { rim: CH, ..WN });
        wh(&mut P, [20.0, 13.6 * sg, 6.4], 6.4, 3.2, sp, Wo { rim: CH, ..WN });
        P.push(e([10.0, 14.6 * sg, 15.6], [1.4, 1.2, 0.9], Cp));
    }
    pilota::interno(&mut P, -24.0, 12.0, 14.0, 12.0, [-6.0, 4.4, 7.5], false);
    pilota::al_volante(&mut P, [-6.0, 4.4, 7.5], [4.0, 4.4, 14.4], &pilota::Pilota::default());
    P
}

/// La citycar alta del '98: muso corto, paraurti grigi non verniciati, fari ovali, fendinebbia gialli, tetto alto.
fn atos(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    const GB: Pal = p3(0xb4b9c0, 0x8e949c, 0x5a5f68);
    const FOG: Pal = p3(EM | 0xfff3a0, EM | 0xffd84a, EM | 0xc9a01a);
    let lower = move |L: V3, h: &Hit| -> Option<Pal> {
        let n = h.n;
        let z = L[2];
        let y = abs(L[1]);
        if n[0] > 0.45 {
            if z > 4.8 && z < 7.6 && y > 6.2 && y < 9.6 {
                return Some(FOG);
            }
            if z < 9.2 {
                return Some(if z > 2.8 && z < 4.0 && y < 6.0 { KB } else { GB });
            }
            if z > 9.6
                && z < 15.6
                && y > 4.4
                && y < 10.6
                && ((y - 7.6) / 3.1).powi(2) + ((z - 12.6) / 2.9).powi(2) < 1.0
            {
                return Some(HL);
            }
            if z > 10.4 && z < 12.6 && y < 4.2 {
                return Some(if abs(z - 11.5) < 0.45 { CH } else { KB });
            }
            return None;
        }
        if n[0] < -0.45 {
            if z < 9.6 {
                return Some(GB);
            }
            if z > 10.0 && z < 16.5 && y > 8.4 {
                return Some(TL);
            }
            return None;
        }
        if abs(n[1]) > 0.6 {
            if z < 9.4 && z > 6.6 {
                return Some(GB);
            }
            if z <= 6.6 {
                return Some(KB);
            }
            if abs(L[0] - 1.0) < 0.4 && z > 9.4 {
                return Some(sh3(C, 0.8, 0.68, 0.5));
            }
            if z > 13.5 && z < 14.6 && abs(L[0] - 4.0) < 1.6 {
                return Some(KB);
            }
        }
        None
    };
    P.push(
        pr(
            &[
                [26.6, 3.0],
                [27.3, 10.0],
                [27.0, 13.4],
                [25.6, 15.8],
                [22.5, 17.8],
                [18.0, 19.2],
                [13.5, 20.2],
                [-23.5, 20.4],
                [-26.0, 18.5],
                [-26.6, 3.6],
                [-24.5, 2.4],
                [24.5, 2.4],
            ],
            11.6,
            Cp,
            top(10.6),
        )
        .g(1)
        .dec(lower),
    );
    P.push(pr(&[[13.8, 20.2], [6.0, 31.4], [-22.5, 31.8], [-25.8, 20.2]], 11.1, Cp, top(9.6)).g(1).dec(|L, h| {
        let n = h.n;
        let z = L[2];
        if n[0] > 0.3 {
            return (z > 21.0 && abs(L[1]) < 8.4 && z < 30.0).then_some(GV);
        }
        if n[0] < -0.5 {
            return (z > 21.5 && z < 29.8 && abs(L[1]) < 7.6).then_some(GV);
        }
        if abs(n[1]) > 0.6 && z > 21.6 && z < 29.8 {
            let x = L[0];
            if x > -21.0 && x < 10.4 - (z - 21.6) * 0.62 && abs(x + 3.0) > 0.9 && abs(x + 15.0) > 0.7 {
                return Some(GV);
            }
        }
        None
    }));
    let rim = Wo { rim: p3(0xd8dce2, 0xa8afb8, 0x6a7079), n: 5.0, ..WN };
    for sg in [-1.0, 1.0] {
        P.push(e([12.6, 12.4 * sg, 22.0], [1.6, 1.3, 1.6], KB));
        P.push(cap([13.4, 11.2 * sg, 21.2], [12.6, 12.0 * sg, 21.8], 0.5, KB));
        wh(&mut P, [17.0, 11.4 * sg, 5.0], 5.0, 2.6, sp, rim);
        wh(&mut P, [-17.5, 11.4 * sg, 5.0], 5.0, 2.6, sp, rim);
    }
    P.push(cap([-20.0, -9.0, 32.4], [-21.0, -9.4, 35.0], 0.3, KB));
    pilota::interno(&mut P, -24.0, 11.0, 20.6, 10.6, [-6.0, 4.4, 14.5], false);
    pilota::al_volante(&mut P, [-6.0, 4.4, 14.5], [3.0, 4.4, 21.0], &pilota::Pilota::default());
    P
}

fn taxi(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    P.push(
        pr(
            &[
                [34.0, 4.0],
                [35.0, 8.0],
                [33.0, 12.0],
                [20.0, 14.0],
                [-30.0, 14.5],
                [-34.0, 12.0],
                [-34.0, 4.0],
                [-31.0, 2.5],
                [31.0, 2.5],
            ],
            13.0,
            Cp,
            top(12.5),
        )
        .g(1)
        .dec(|L, h| {
            let n = h.n;
            if L[2] < 5.5 {
                return Some(KB);
            }
            if n[0] > 0.6 && L[2] > 7.5 && L[2] < 10.5 && abs(L[1]) > 6.0 {
                return Some(HL);
            }
            if n[0] > 0.6 && L[2] < 8.0 {
                return Some(KB);
            }
            if n[0] < -0.6 && L[2] > 8.0 && L[2] < 11.0 && abs(L[1]) > 6.0 {
                return Some(TL);
            }
            if abs(n[1]) > 0.6 && L[2] > 8.6 && L[2] < 10.6 {
                return Some(if crate::js::to_i32(floor(L[0] / 1.8) + floor(L[2] / 1.0)) & 1 != 0 { BK } else { WT });
            }
            None
        }),
    );
    P.push(pr(&[[17.0, 13.5], [7.0, 23.0], [-14.0, 23.0], [-25.0, 14.0]], 12.0, Cp, top(10.0)).g(1).dec(|L, h| {
        let n = h.n;
        if abs(n[0]) > 0.35 {
            return Some(GV);
        }
        (abs(n[1]) > 0.6 && L[2] > 15.5 && abs(L[0] + 3.0) > 0.8).then_some(GV)
    }));
    P.push(
        b([-3.0, 0.0, 24.6], [3.0, 6.5, 1.6], p3(EM | 0xfffbe0, EM | 0xffe9a0, EM | 0xd9b040))
            .dec(|L, h| (abs(L[2]) < 0.5 && abs(h.n[1]) > 0.5).then_some(BK)),
    );
    for sg in [-1.0, 1.0] {
        wh(&mut P, [21.0, 12.8 * sg, 6.0], 6.0, 3.0, sp, WN);
        wh(&mut P, [-21.0, 12.8 * sg, 6.0], 6.0, 3.0, sp, WN);
    }
    pilota::interno(&mut P, -23.0, 12.0, 14.2, 11.0, [-5.0, 4.4, 8.0], false);
    pilota::al_volante(&mut P, [-5.0, 4.4, 8.0], [4.0, 4.4, 14.6], &pilota::Pilota::default());
    P
}

/// Furgone dei panini: food truck con lo sportello aperto e la tenda a righe sul fianco, insegna
/// BURGER e un panino gigante sul tetto.
fn furgone(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    const AW: Pal = p3(0xffffff, 0xf0f0f0, 0xb8b8b8);
    P.push(
        pr(
            &[[35.0, 4.0], [35.0, 16.0], [25.0, 34.0], [-34.0, 36.0], [-34.0, 4.0], [-31.0, 2.5], [32.0, 2.5]],
            14.0,
            Cp,
            top(13.0),
        )
        .g(1)
        .dec(|L, h| {
            let n = h.n;
            if L[2] < 6.0 {
                return Some(KB);
            }
            if n[0] > 0.3 && n[0] < 0.95 && L[2] > 18.0 {
                return Some(GV);
            }
            if n[0] > 0.9 && L[2] > 9.0 && L[2] < 12.0 && abs(L[1]) > 7.0 {
                return Some(HL);
            }
            if n[0] > 0.9 && L[2] < 9.5 {
                return Some(KB);
            }
            if abs(n[1]) > 0.6 && L[0] > 13.0 && L[0] < 26.0 && L[2] > 19.0 && L[2] < 30.0 {
                return Some(GV);
            }
            // sportello di servizio aperto: banco, dentro scuro con la griglia
            if abs(n[1]) > 0.6 && L[0] > -26.0 && L[0] < 6.0 && L[2] > 17.0 && L[2] < 29.0 {
                return Some(if L[2] < 18.6 {
                    p3(0xd8dcdf, 0xb8bec4, 0x6a7079)
                } else if L[2] < 21.0 && abs(modp(L[0], 6.0) - 3.0) < 1.2 {
                    p3(0xffb03a, 0xe07a1a, 0x7a3a0c)
                } else {
                    p3(0x3a3230, 0x2a2220, 0x141010)
                });
            }
            // striscia bianca bassa
            if abs(n[1]) > 0.6 && L[2] > 10.0 && L[2] < 13.0 {
                return Some(AW);
            }
            (n[0] < -0.6 && L[2] > 26.0 && L[2] < 30.0 && abs(L[1]) > 9.0).then_some(TL)
        }),
    );
    // tende a righe sopra lo sportello, sui due lati
    for sg in [-1.0, 1.0] {
        P.push(
            b([-10.0, sg * 16.4, 30.6], [17.5, 3.0, 0.5], AW)
                .ax(rot_x(sg * 0.5))
                .dec(|L, _| (modp(L[0] + 20.0, 6.0) < 3.0).then_some(p3(0xe53935, 0xc62828, 0x7a1010))),
        );
    }
    // insegna sul tetto e panino gigante: pane col sesamo, insalata, formaggio, carne, pane sotto
    P.push(b([-6.0, 0.0, 37.6], [18.0, 1.2, 3.4], p3(0xffd23a, 0xf2a81e, 0x8a5a10)).dec(|L, h| {
        if abs(h.n[1]) < 0.9 {
            return None;
        }
        const G: [&[u8; 23]; 5] = [
            b"11011011111010111001110",
            b"10110100110010100010010",
            b"11010100110011100101011",
            b"10110100110010101010010",
            b"11011011111010111001011",
        ];
        let u = floor((L[0] + 16.0) / 1.6);
        let v = floor((L[2] + 2.6) / 1.15);
        (v >= 0.0 && v < 5.0 && u >= 0.0 && u < 23.0 && G[4 - v as usize][u as usize] == b'1')
            .then_some(p3(0xc62828, 0xa01818, 0x5a0808))
    }));
    let bz = 46.0;
    P.push(e([-6.0, 0.0, bz - 5.5], [13.0, 13.0, 2.2], p3(0xe8b060, 0xc88a3e, 0x7a4a1c)));
    P.push(e([-6.0, 0.0, bz - 3.2], [13.6, 13.6, 2.0], p3(0x6a3a22, 0x4e2816, 0x2a140a)));
    P.push(e([-6.0, 0.0, bz - 1.6], [14.4, 14.4, 0.9], p3(0xffd84a, 0xf2b81e, 0x8a6a10)));
    P.push(e([-6.0, 0.0, bz - 0.6], [14.8, 14.8, 0.9], p3(0x7ed04a, 0x4ea02a, 0x2a6010)));
    P.push(e([-6.0, 0.0, bz + 0.4], [13.4, 13.4, 7.4], p3(0xf0b860, 0xd08c3a, 0x7a4a18)).cut(|L, _| L[2] < 0.0).dec(
        |L, _| {
            let k = floor(L[0] * 0.55 + 40.0) * 31.0 + floor(L[1] * 0.55 + 40.0) * 17.0;
            (L[2] > 2.0 && to_u32(k * 2654435761.0).is_multiple_of(9)).then_some(p3(0xfff6d8, 0xf0e0b0, 0xa08a60))
        },
    ));
    for sg in [-1.0, 1.0] {
        wh(&mut P, [24.0, 13.2 * sg, 6.5], 6.5, 3.2, sp, WN);
        wh(&mut P, [-22.0, 13.2 * sg, 6.5], 6.5, 3.2, sp, WN);
        P.push(e([24.0, 14.8 * sg, 24.0], [1.3, 1.2, 1.8], KB));
    }
    pilota::interno(&mut P, 12.0, 30.0, 18.4, 13.0, [16.0, 4.6, 17.5], true);
    pilota::al_volante(&mut P, [16.0, 4.6, 17.5], [25.0, 4.6, 24.0], &pilota::Pilota::default());
    P
}

fn moto(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    wh(&mut P, [-17.0, 0.0, 8.0], 8.0, 2.4, sp, Wo { n: 5.0, ..WN });
    wh(&mut P, [18.0, 0.0, 8.0], 8.0, 2.2, sp, Wo { n: 5.0, ..WN });
    P.push(pr(&[[8.0, 8.0], [22.0, 10.0], [25.0, 17.0], [15.0, 24.0], [4.0, 20.0]], 4.2, Cp, top(3.0)).g(1).dec(
        |L, h| {
            if h.n[0] > 0.5 && L[2] > 19.0 {
                return Some(GL);
            }
            // il cruscotto dietro il cupolino, come lo vede chi guida: scuro, con due
            // quadranti accesi
            if h.n[0] < -0.2 && h.n[2] > 0.3 && L[2] > 20.0 {
                let q = (L[0] - 10.0).powi(2) + (abs(L[1]) - 1.7).powi(2) < 0.8;
                return Some(if q { p3(EM | 0xfff6a0, EM | 0xffd54a, EM | 0xc99a1a) } else { KB });
            }
            None
        },
    ));
    P.push(
        pr(&[[-15.0, 15.0], [4.0, 16.0], [6.0, 21.5], [-4.0, 22.5], [-15.0, 19.0]], 3.8, Cp, PO)
            .g(1)
            .dec(|L, _| (L[2] > 20.8 && L[0] < -2.0).then_some(KB)),
    );
    P.push(b([-2.0, 0.0, 10.5], [6.0, 3.6, 3.6], RD));
    P.push(cap([-6.0, -3.6, 9.0], [-20.0, -4.5, 14.0], 1.5, CH));
    P.push(cap([18.0, 0.0, 8.0], [13.0, 0.0, 21.0], 1.0, CH));
    P.push(cap([-17.0, 0.0, 8.0], [-2.0, 0.0, 10.0], 1.1, KB));
    P.push(e([24.6, 0.0, 16.0], [0.7, 2.2, 1.5], HL));
    rider(
        &mut P,
        Rider {
            hip: [-6.0, 0.0, 23.0],
            lean: 1.05,
            c: C,
            hands: Some(sym([13.0, 4.0, 22.0])),
            knees: Some(sym([4.0, 5.5, 16.5])),
            feet: sym([-4.0, 5.0, 11.0]),
            ..Default::default()
        },
    );
    P
}

/// Bici da corsa: ruote alte e sottili, cerchi a profilo alto, manubrio a corna, pilota raccolto
/// sulle prese basse.
fn bici(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    let BB = [0.0, 0.0, 10.0];
    const WR: f64 = 10.5;
    let RW = [-19.0, 0.0, WR];
    let FW = [20.0, 0.0, WR];
    let bw = |c: V3| {
        cy(c, WR, 0.55, TY)
            .cut(move |L, _| {
                if abs(abs(L[1]) - 0.55) > 0.06 {
                    return false;
                }
                let rr = hypot(L[0], L[2]) / WR;
                let m = atan2(L[2], L[0]) + sp;
                rr > 0.1 && rr < 0.72 && modp(m, TAU / 6.0) > 0.12
            })
            .dec(move |L, _| {
                let rr = hypot(L[0], L[2]) / WR;
                if abs(abs(L[1]) - 0.55) > 0.06 {
                    return None;
                }
                if rr > 0.72 && rr < 0.9 {
                    return Some(if modp(atan2(L[2], L[0]) + sp, PI) < 0.5 { WT } else { KB });
                }
                (rr < 0.9).then_some(CH)
            })
    };
    P.push(bw(RW));
    P.push(bw(FW));
    let st = [-6.0, 0.0, 25.0];
    let ht = [15.0, 0.0, 25.5];
    let hb = [17.0, 0.0, 20.0];
    P.extend([
        cap(BB, st, 0.9, Cp),
        cap(st, ht, 0.9, Cp),
        cap(BB, hb, 1.1, Cp),
        cap(BB, RW, 0.75, Cp),
        cap(st, RW, 0.7, Cp),
        cap(hb, FW, 0.7, Cp),
        cap(ht, hb, 1.0, Cp),
        cap(st, [-7.5, 0.0, 28.5], 0.6, CH),
        e([-8.0, 0.0, 29.0], [3.4, 1.2, 0.6], KB),
    ]);
    for sg in [-1.0, 1.0] {
        P.extend([
            cap([15.5, 0.0, 27.0], [16.5, 3.8 * sg, 27.0], 0.55, KB),
            cap([16.5, 3.8 * sg, 27.0], [20.0, 3.8 * sg, 26.4], 0.55, KB),
            cap([20.0, 3.8 * sg, 26.4], [20.4, 3.8 * sg, 22.6], 0.55, KB),
            cap([20.4, 3.8 * sg, 22.6], [17.6, 3.8 * sg, 21.8], 0.55, KB),
        ]);
    }
    P.push(cap(ht, [15.5, 0.0, 27.0], 0.7, CH));
    let cr = f as f64 * PI / 4.0;
    let hip = [-6.5, 0.0, 28.5];
    let mut knees = [[0.0; 3]; 2];
    let mut feet = [[0.0; 3]; 2];
    for (i, sg) in [(0usize, -1.0), (1, 1.0)] {
        let a = cr + if i > 0 { PI } else { 0.0 };
        let pd = [cos(a) * 5.2, 4.0 * sg, 10.0 + sin(a) * 5.2];
        let hp = add(hip, [0.0, 3.4 * sg, 0.0]);
        let d = hypot(pd[0] - hp[0], pd[2] - hp[2]);
        let L1 = 11.5;
        let h_ = sqrt(max(0.0, L1 * L1 - d * d / 4.0));
        let dx = (pd[0] - hp[0]) / d;
        let dz = (pd[2] - hp[2]) / d;
        knees[i] = [(hp[0] + pd[0]) / 2.0 - dz * h_, 4.4 * sg, (hp[2] + pd[2]) / 2.0 + dx * h_];
        feet[i] = pd;
        P.push(cap(BB, [pd[0], 2.4 * sg, pd[2]], 0.55, CH));
    }
    P.push(cy([0.0, 0.0, 10.0], 3.6, 0.4, CH).g(7));
    let jer = sh3(C, 1.35, 1.08, 0.62);
    rider(
        &mut P,
        Rider {
            hip,
            lean: 1.12,
            c: C,
            suit: Some(jer),
            hands: Some(sym([19.6, 3.8, 23.4])),
            knees: Some(knees),
            feet,
            ..Default::default()
        },
    );
    P
}

fn monopattino(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let k = sin(f as f64 / 8.0 * TAU);
    let mut P = vec![
        b([0.0, 0.0, 3.4], [14.0, 4.0, 1.0], Cp),
        cap([14.0, 0.0, 4.0], [11.0, 0.0, 28.0], 1.0, CH),
        cap([11.0, -6.0, 28.0], [11.0, 6.0, 28.0], 0.8, KB),
    ];
    wh(&mut P, [-14.0, 0.0, 3.5], 3.5, 1.6, sp, Wo { n: 4.0, ..WN });
    wh(&mut P, [15.0, 0.0, 3.5], 3.5, 1.6, sp, Wo { n: 4.0, ..WN });
    rider(
        &mut P,
        Rider {
            hip: [-1.0, 0.0, 20.0],
            lean: 0.25,
            c: C,
            hands: Some(sym([10.0, 5.0, 28.0])),
            knees: Some([[-3.0 - k * 3.0, -3.0, 11.5 + max(0.0, k) * 2.0], [2.0, 3.0, 12.0]]),
            feet: [[-7.0 - k * 9.0, -3.5, 1.5 + max(0.0, k) * 4.0], [2.0, 3.0, 5.0]],
            ..Default::default()
        },
    );
    P
}

fn trattore(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    const YR: Pal = p3(0xfff08a, 0xe0b84a, 0x8a6a1a);
    let v = (f & 1) as f64 * 0.4;
    let tread = move |R: f64, hw: f64| {
        move |L: V3, _: &Hit| -> Option<Pal> {
            if abs(abs(L[1]) - hw) > 0.06 {
                let m = atan2(L[2], L[0]) + sp;
                return (modp(m * R, 4.2) < 1.4).then_some(p3(0x33363c, 0x15171a, 0x08090a));
            }
            let rr = hypot(L[0], L[2]) / R;
            if rr < 0.55 {
                Some(if rr < 0.15 { RD } else { YR })
            } else {
                None
            }
        }
    };
    P.push(pr(&[[-6.0, 9.0], [26.0, 9.0], [26.0, 19.0], [-6.0, 21.0]], 6.5, Cp, top(6.0)).g(1).dec(|L, h| {
        if h.n[0] > 0.7 {
            Some(if odd(L[2]) { KB } else { RD })
        } else {
            (abs(h.n[1]) > 0.6 && L[2] > 12.0 && L[2] < 16.0 && modp(L[0], 4.0) < 1.2).then_some(KB)
        }
    }));
    P.push(b([-14.0, 0.0, 12.0], [10.0, 9.0, 4.0], Cp));
    P.push(b([-15.0, 0.0, 16.0], [4.0, 5.0, 1.5], KB));
    for sg in [-1.0, 1.0] {
        P.push(cap([-23.0, 9.0 * sg, 14.0], [-23.0, 9.0 * sg, 37.0], 0.7, KB));
        P.push(cap([-6.0, 9.0 * sg, 20.0], [-6.0, 9.0 * sg, 37.0], 0.7, KB));
        P.push(cy([-14.0, 13.5 * sg, 12.0], 12.0, 4.0, TY).dec(tread(12.0, 4.0)));
        P.push(cy([18.0, 10.0 * sg, 6.0], 6.0, 2.6, TY).dec(tread(6.0, 2.6)));
    }
    P.push(b([-14.0, 0.0, 38.0], [11.0, 11.5, 1.0], Cp));
    P.push(cap([12.0, -3.0, 19.0], [12.0, -3.0, 31.0], 1.0, KB));
    for i in 0..3 {
        let k_ = modp(f as f64 / 8.0 + i as f64 / 3.0, 1.0);
        P.push(e(
            [12.0 - k_ * 10.0, -3.0, 33.0 + k_ * 9.0],
            [1.5 + k_ * 3.0, 1.5 + k_ * 3.0, 1.3 + k_ * 2.4],
            p3(0xe6e9ee, 0xb9c0c8, 0x7d8590),
        ));
    }
    P.push(e([-3.6, 0.0, 23.5], [0.6, 3.4, 3.4], KB).ax(rot_y(-0.9)));
    rider(
        &mut P,
        Rider {
            hip: [-15.0, 0.0, 18.0 + v],
            lean: 0.12,
            c: C,
            hands: Some(sym([-4.0, 3.0, 23.0])),
            knees: Some(sym([-7.0, 4.0, 20.0])),
            feet: sym([-4.0, 4.0, 13.5]),
            ..Default::default()
        },
    );
    P
}

fn motocarro(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    const WD: Pal = p3(0xe8d4a8, 0xc4a878, 0x7a6040);
    P.push(
        pr(&[[14.0, 5.0], [21.0, 9.0], [20.0, 23.0], [13.0, 30.0], [-4.0, 30.0], [-4.0, 5.0]], 8.0, Cp, top(7.0))
            .g(1)
            .dec(|L, h| {
                let n = h.n;
                if n[0] > 0.3 && L[2] > 16.0 {
                    return Some(GV);
                }
                if abs(n[1]) > 0.6 && L[2] > 17.0 && L[0] > -1.0 {
                    return Some(GV);
                }
                (n[0] > 0.7 && L[2] > 11.0 && L[2] < 13.0 && abs(L[1]) < 3.0).then_some(HL)
            }),
    );
    wh(&mut P, [16.0, 0.0, 5.0], 5.0, 2.0, sp, Wo { n: 4.0, ..WN });
    P.extend([
        b([-20.0, 0.0, 10.0], [15.0, 10.0, 1.4], WD),
        b([-20.0, 10.0, 13.5], [15.0, 0.6, 3.2], WD),
        b([-20.0, -10.0, 13.5], [15.0, 0.6, 3.2], WD),
        b([-34.6, 0.0, 13.5], [0.6, 10.0, 3.2], WD),
        b([-26.0, 4.0, 15.5], [4.0, 4.0, 4.0], p3(0xffb3a8, 0xe04b3a, 0x902a20)),
        b([-15.0, -4.5, 15.5], [4.0, 4.0, 4.0], OR),
        b([-25.0, -4.5, 14.5], [3.6, 3.6, 3.0], p3(0xc8f0a8, 0x5aa84a, 0x2a6a2a)),
    ]);
    for sg in [-1.0, 1.0] {
        wh(&mut P, [-24.0, 10.5 * sg, 5.0], 5.0, 2.0, sp, Wo { n: 4.0, ..WN });
    }
    pilota::interno(&mut P, -3.0, 17.0, 15.6, 7.4, [4.0, 0.0, 14.5], true);
    pilota::al_volante(&mut P, [4.0, 0.0, 14.5], [12.0, 0.0, 20.6], &pilota::Pilota::default());
    P
}

fn spazzaneve(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    P.push(pr(&[[18.0, 6.0], [18.0, 21.0], [12.0, 33.0], [-8.0, 33.0], [-8.0, 6.0]], 12.0, Cp, top(11.0)).g(1).dec(
        |L, h| {
            let n = h.n;
            if n[0] > 0.3 && n[0] < 0.95 && L[2] > 21.0 {
                return Some(GV);
            }
            if abs(n[1]) > 0.6 && L[2] > 21.0 && L[0] > -6.0 && L[0] < 13.0 {
                return Some(GV);
            }
            (n[0] > 0.9 && L[2] > 12.0 && L[2] < 15.0 && abs(L[1]) > 7.0).then_some(HL)
        },
    ));
    P.push(b([-24.0, 0.0, 11.0], [16.0, 11.0, 5.0], KB));
    P.push(b([-24.0, 0.0, 20.0], [13.0, 9.0, 5.0], OR));
    P.push(
        pr(&[[22.0, 1.0], [31.0, 3.0], [33.0, 17.0], [28.0, 19.0]], 18.0, p3(0xfff08a, 0xffd23a, 0xb8901a), PO)
            .dec(|L, _| (modp(L[0] * 0.4 + L[1] * 0.4 + L[2] * 0.4, 3.0) < 1.4).then_some(BK)),
    );
    P.push(b([20.0, 0.0, 10.0], [3.0, 2.0, 2.0], KB));
    P.push(e(
        [3.0, 0.0, 34.4],
        [1.6, 1.6, 1.4],
        if f & 2 != 0 { p3(EM | 0xffe680, EM | 0xffb13b, EM | 0xf28c28) } else { p3(0xc98a3a, 0xa86a20, 0x6a4010) },
    ));
    for i in 0..9 {
        let k_ = modp(f as f64 / 8.0 + i as f64 / 9.0, 1.0);
        P.push(e(
            [34.0 + k_ * 12.0, -18.0 + i as f64 * 4.5, 8.0 + sin(k_ * PI) * 16.0],
            [1.2, 1.2, 1.2],
            p3(0xffffff, 0xeef4fa, 0xc8d6e6),
        ));
    }
    for sg in [-1.0, 1.0] {
        wh(&mut P, [10.0, 12.4 * sg, 7.0], 7.0, 3.0, sp, WN);
        wh(&mut P, [-26.0, 12.4 * sg, 7.0], 7.0, 3.0, sp, WN);
    }
    pilota::interno(&mut P, -7.0, 15.0, 20.8, 11.0, [1.0, 4.4, 20.0], true);
    pilota::al_volante(&mut P, [1.0, 4.4, 20.0], [10.0, 4.4, 26.6], &pilota::Pilota::default());
    P
}

fn carrello(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    let grid = |L: V3, h: &Hit| {
        let n = h.n;
        if n[2] > 0.8 {
            return true;
        }
        if n[2] < -0.8 {
            return modp(L[0], 2.2) > 0.6 && modp(L[1], 2.2) > 0.6;
        }
        if abs(n[1]) > 0.6 {
            return modp(L[0], 2.2) > 0.6 && modp(L[2], 2.2) > 0.6;
        }
        modp(L[1], 2.2) > 0.6 && modp(L[2], 2.2) > 0.6
    };
    rider(
        &mut P,
        Rider {
            hip: [-2.0, 0.0, 13.0],
            lean: 0.05,
            c: C,
            hands: Some(sym([12.0, 7.2, 20.6])),
            knees: Some(sym([7.0, 3.8, 21.5])),
            feet: sym([14.5, 3.4, 20.0]),
            ..Default::default()
        },
    );
    P.push(pr(&[[-11.0, 9.0], [11.0, 9.0], [13.5, 20.0], [-12.0, 20.0]], 7.6, CH, top(8.0)).cut(grid));
    P.extend([
        b([13.5, 0.0, 20.0], [0.6, 8.2, 0.6], Cp),
        b([-12.0, 0.0, 20.0], [0.6, 8.2, 0.6], Cp),
        b([0.8, 8.2, 20.0], [12.8, 0.6, 0.6], Cp),
        b([0.8, -8.2, 20.0], [12.8, 0.6, 0.6], Cp),
        cap([-15.5, -7.6, 23.0], [-15.5, 7.6, 23.0], 1.0, Cp),
        cap([-12.0, -7.0, 19.5], [-15.5, -7.0, 23.0], 0.45, CH),
        cap([-12.0, 7.0, 19.5], [-15.5, 7.0, 23.0], 0.45, CH),
    ]);
    for sx in [-1.0, 1.0] {
        for sg in [-1.0, 1.0] {
            P.push(cap([10.0 * sx, 6.4 * sg, 9.0], [10.0 * sx, 6.4 * sg, 4.0], 0.45, CH));
            wh(&mut P, [10.0 * sx, 6.4 * sg, 2.0], 2.0, 0.8, sp, Wo { n: 3.0, ..WN });
        }
    }
    P.push(cap([-10.0, -6.4, 4.0], [10.0, -6.4, 4.0], 0.45, CH));
    P.push(cap([-10.0, 6.4, 4.0], [10.0, 6.4, 4.0], 0.45, CH));
    P
}

fn sedia(C: u32, f: u32, _: u32) -> Vec<Prim> {
    // sedia da gaming a misura del pilota: seduta all'altezza del ginocchio, coscia lunga quanto
    // il busto, piedi a terra davanti alle ruote; schienale da corsa con fianchi e cuscini
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    // base a stella ferma (una punta in avanti, tra i piedi): girano solo le ruotine
    for k in 0..5 {
        let a = k as f64 * TAU / 5.0;
        let e_ = [cos(a) * 9.0, sin(a) * 9.0, 2.6];
        P.push(cap([0.0, 0.0, 3.4], e_, 0.8, KB));
        wh(&mut P, [e_[0], e_[1], 1.5], 1.5, 0.8, sp, Wo { n: 3.0, ..WN });
    }
    P.push(e([0.0, 0.0, 3.4], [2.2, 2.2, 1.1], KB));
    P.push(cap([0.0, 0.0, 4.0], [0.0, 0.0, 6.4], 1.4, KB));
    P.push(cap([0.0, 0.0, 6.0], [0.0, 0.0, 8.2], 0.8, CH));
    P.push(b([-1.0, 0.0, 8.4], [4.0, 3.2, 0.5], KB));
    let panel = |L: V3, _: &Hit| -> Option<Pal> {
        if abs(L[1]) < 3.2 {
            Some(KB)
        } else {
            (abs(abs(L[1]) - 4.4) < 0.45).then_some(WT)
        }
    };
    // seduta: cuscino con il bordo davanti arrotondato e i fianchi rialzati
    P.push(pr(&[[-9.2, 8.8], [4.8, 8.8], [5.6, 10.0], [4.4, 11.0], [-8.8, 10.8], [-9.6, 9.8]], 6.2, Cp, PO).dec(panel));
    for sg in [-1.0, 1.0] {
        P.push(cap([-8.0, 6.0 * sg, 11.0], [3.8, 6.0 * sg, 11.4], 1.1, Cp));
    }
    // schienale inclinato in tre pezzi: lombare, spalle larghe, testa
    P.push(pr(&[[-12.0, 9.6], [-9.0, 9.6], [-10.5, 21.0], [-13.5, 21.0]], 6.2, Cp, PO).dec(panel));
    P.push(pr(&[[-13.5, 21.0], [-10.5, 21.0], [-12.1, 32.5], [-15.1, 32.5]], 7.2, Cp, top(6.4)).dec(move |L, h| {
        // le asole delle cinture in alto
        if L[2] > 2.6 && L[2] < 4.4 && abs(abs(L[1]) - 2.4) < 0.6 {
            Some(p3(0x1a1c20, 0x101114, 0x08090a))
        } else {
            panel(L, h)
        }
    }));
    P.push(pr(&[[-15.1, 32.5], [-12.1, 32.5], [-12.6, 37.0], [-13.8, 38.4], [-15.6, 37.0]], 5.0, Cp, top(4.0)).dec(
        |L, _| {
            if abs(L[1]) < 2.2 {
                Some(KB)
            } else {
                (abs(abs(L[1]) - 3.0) < 0.4).then_some(WT)
            }
        },
    ));
    for sg in [-1.0, 1.0] {
        P.push(cap([-9.8, 6.4 * sg, 12.6], [-12.2, 7.0 * sg, 29.0], 1.2, Cp));
    }
    // cuscini: lombare e poggiatesta dietro il casco
    P.push(e([-9.4, 0.0, 14.6], [0.8, 3.2, 1.8], KB));
    P.push(e([-11.1, 0.0, 27.4], [0.9, 3.2, 1.7], KB));
    // braccioli
    for sg in [-1.0, 1.0] {
        P.push(cap([-3.0, 7.4 * sg, 8.6], [-3.0, 8.0 * sg, 15.6], 0.7, KB));
        P.push(b([-1.6, 8.0 * sg, 16.2], [4.2, 1.2, 0.6], KB));
    }
    rider(
        &mut P,
        Rider {
            hip: [-5.2, 0.0, 12.4],
            lean: -0.15,
            c: C,
            hands: Some(sym([3.2, 2.2, 16.8])),
            knees: Some(sym([4.4, 3.9, 13.2])),
            feet: sym([6.0, 4.4, 1.4]),
            ..Default::default()
        },
    );
    P.push(
        b([3.4, 0.0, 16.9], [1.4, 3.6, 0.9], KB)
            .dec(|L, _| (L[2] > 0.5 && abs(abs(L[1]) - 2.4) < 0.9).then_some(p3(0x7fe0a0, 0xe53935, 0x2b8fd6))),
    );
    P
}

fn vasca(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let mut P = vec![];
    let b_ = if f & 2 != 0 { 0.3 } else { 0.0 };
    const CPW: Pal = p3(0xffffff, 0xf2f4f8, 0xb9c0cc);
    rider(
        &mut P,
        Rider {
            hip: [-7.0, 0.0, 13.0 + b_],
            lean: 0.1,
            c: C,
            hands: Some(sym([8.0, 8.0, 17.0])),
            knees: Some(sym([5.0, 4.0, 18.0 + b_])),
            feet: sym([12.0, 4.0, 14.0]),
            ..Default::default()
        },
    );
    P.push(e([0.0, 0.0, 11.0 + b_], [25.0, 12.0, 9.5], CPW).cut(|L, _| L[2] > 5.0));
    P.push(
        e([0.0, 0.0, 16.0 + b_], [25.0, 12.0, 1.3], CPW)
            .cut(|L, _| (L[0] / 23.5).powi(2) + (L[1] / 10.6).powi(2) < 1.0),
    );
    // l'acqua: un ovale dentro il bordo (un rettangolo usciva dagli angoli)
    P.push(e([0.0, 0.0, 15.0 + b_], [22.0, 10.2, 0.4], p3(0xd8f4ff, 0x7fc8f0, 0x3a8cc0)));
    for i in 0..6 {
        let a = i as f64 * 1.1 + f as f64 * 0.3;
        P.push(e([cos(a) * 14.0, sin(a) * 6.0, 15.6 + b_], [1.6, 1.6, 1.2], p3(0xffffff, 0xf4f8fc, 0xc8d6e6)));
    }
    P.extend([
        e([13.0, 5.0, 16.6 + b_], [2.4, 2.0, 2.0], YL),
        e([15.4, 5.0, 17.4 + b_], [1.0, 0.8, 0.5], OR),
        cap([-24.0, 0.0, 16.0], [-27.0, 0.0, 23.0], 0.8, CH),
        cap([-27.0, 0.0, 23.0], [-22.0, 0.0, 24.0], 0.8, CH),
    ]);
    for sx in [-1.0, 1.0] {
        for sg in [-1.0, 1.0] {
            P.push(e([17.0 * sx, 7.0 * sg, 2.6], [1.6, 1.6, 2.6], YL));
        }
    }
    P
}

fn razzo(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let mut P = vec![];
    const AXX: M3 = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let bob = sin(f as f64 / 8.0 * TAU) * 1.2;
    let z = 14.0 + bob;
    let fl = (f & 1) as f64 * 2.5;
    P.push(
        cy([-3.0, 0.0, z], 7.5, 17.0, WT)
            .ax(AXX)
            .dec(move |L, _| ((L[1] > -9.0 && L[1] < -5.0) || (L[1] > 9.0 && L[1] < 11.0)).then_some(Cp)),
    );
    P.push(e([14.0, 0.0, z], [12.0, 7.5, 7.5], Cp));
    P.push(cy([-21.0, 0.0, z], 5.0, 2.5, RD).ax(AXX));
    P.push(pr(&[[-20.0, z + 6.0], [-10.0, z + 6.0], [-18.0, z + 16.0], [-23.0, z + 16.0]], 0.9, Cp, PO));
    P.push(pr(&[[-20.0, z - 6.0], [-10.0, z - 6.0], [-18.0, z - 14.0], [-23.0, z - 14.0]], 0.9, Cp, PO));
    for sg in [-1.0, 1.0] {
        P.push(b([-16.0, 11.0 * sg, z], [5.0, 4.0, 0.7], Cp).ax(rot_x(0.25 * sg)));
    }
    P.push(helm([2.0, 0.0, z + 8.6], pal(C), 3.5));
    P.push(e([2.0, 0.0, z + 7.4], [7.0, 4.6, 4.0], p3(0xd8f0ff, 0x8fc6f3, 0x3a7ab0)).cut(|L, _| L[0] > -1.5));
    P.push(e([-27.0 - fl, 0.0, z], [6.0 + fl, 4.0, 4.0], FL));
    P.push(e([-26.0, 0.0, z], [3.5, 2.4, 2.4], p3(EM | 0xffffff, EM | 0xfff6b0, EM | 0xffd54a)));
    P
}

fn aereo(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = sp8(f);
    let mut P = vec![];
    let pa = f as f64 * 3.0 * PI / 8.0;
    P.push(e([0.0, 0.0, 12.0], [24.0, 5.0, 5.5], Cp).g(1).dec(|L, _| (abs(L[2]) < 0.7 && L[0] < 14.0).then_some(WT)));
    P.push(e([20.0, 0.0, 12.0], [5.0, 5.3, 5.3], RD).g(1));
    P.push(e([25.6, 0.0, 12.0], [2.2, 1.6, 1.6], CH));
    P.push(b([26.6, 0.0, 12.0], [0.4, 1.0, 10.0], KB).ax(rot_x(pa)));
    P.push(b([4.0, 0.0, 9.0], [6.0, 25.0, 0.9], Cp).dec(|L, _| (abs(L[1]) > 19.0).then_some(WT)));
    P.push(pr(&[[-25.0, 13.0], [-17.0, 13.0], [-22.0, 25.0], [-26.0, 25.0]], 0.7, Cp, PO));
    P.push(b([-21.0, 0.0, 13.0], [3.5, 9.0, 0.6], Cp));
    P.push(helm([-1.0, 0.0, 18.4], pal(C), 3.4));
    P.push(b([3.0, 0.0, 17.0], [0.4, 4.0, 2.0], p3(0xe8f6ff, 0xa8d4f2, 0x5a8ab0)));
    for sg in [-1.0, 1.0] {
        P.push(cap([10.0, 3.0 * sg, 8.0], [10.0, 7.0 * sg, 3.5], 0.6, KB));
        wh(&mut P, [10.0, 7.4 * sg, 3.5], 3.5, 1.2, sp, Wo { n: 3.0, ..WN });
    }
    P.push(e([-22.0, 0.0, 1.6], [1.4, 1.0, 1.4], KB));
    P
}

fn ufo(C: u32, f: u32, _: u32) -> Vec<Prim> {
    let mut P = vec![];
    let q = f as f64 / 8.0;
    let bob = sin(q * TAU) * 1.2;
    // il disco vola alto: sotto, nel raggio traente, c'è il pilota in caduta libera
    let z = 36.0 + bob;
    let wob = rot_x(sin(q * TAU) * 0.08);
    let Cp = pal(C);
    const LUCE: Pal = p3(EM | 0xd8ffe8, EM | 0x8cf5b8, EM | 0x48c888);
    P.push(e([0.0, 0.0, z], [17.0, 17.0, 3.8], p3(0xeef1f4, 0xaab1bd, 0x5f6672)).ax(wob).g(1).dec(move |L, _| {
        if L[2] > 1.6 {
            return Some(Cp);
        }
        if abs(L[2]) > 0.9 {
            return None;
        }
        let a = atan2(L[1], L[0]);
        let k_ = floor(modp(a / TAU * 14.0 + f as f64 * 0.5, 14.0));
        Some(if modp(k_, 2.0) < 1.0 {
            p3(EM | 0xfff6a0, EM | 0xffd54a, EM | 0xc99a1a)
        } else {
            p3(EM | 0xb8ffd0, EM | 0x4cd37b, EM | 0x1f8a4a)
        })
    }));
    // l'emettitore sotto il disco
    P.push(e([0.0, 0.0, z - 3.4], [6.4, 6.4, 1.4], LUCE).ax(wob));
    // la cupola di vetro con l'alieno ai comandi
    P.push(e([0.0, 0.0, z + 2.0], [9.0, 9.0, 14.0], GV).g(2).cut(|L, _| L[2] < -4.0));
    P.push(cy([0.0, 0.0, z + 2.8], 9.0, 0.5, p3(0x9aa3b0, 0x6a7380, 0x3a414c)).ax(rot_x(PI / 2.0)));
    const AL: Pal = p3(0xc8f7b0, 0x7fd65a, 0x3f8a2a);
    // sedile, busto verde (l'alieno non porta vestiti), testa grande con gli occhioni
    P.push(e([-4.2, 0.0, z + 6.0], [1.4, 4.6, 3.8], p3(0x5a5f68, 0x3a3e46, 0x22252b)));
    P.push(cap([-1.6, 0.0, z + 3.6], [-1.0, 0.0, z + 8.8], 3.0, AL).g(3));
    let hd = [0.2, 0.0, z + 12.0];
    P.push(e(hd, [3.3, 3.6, 3.1], AL).g(4));
    for sg in [-1.0, 1.0] {
        P.push(e(add(hd, [2.8, 1.4 * sg, 0.2]), [0.8, 1.0, 1.4], BK).ax(rot_z(0.35 * sg)));
        // antenne che oscillano
        let tip = add(hd, [-0.8, 2.2 * sg, 4.6 + sin(q * TAU + sg) * 0.4]);
        P.push(cap(add(hd, [-0.2, 1.2 * sg, 2.4]), tip, 0.35, AL));
        P.push(e(tip, [0.6, 0.6, 0.6], p3(EM | 0xfff6a0, EM | 0xffd54a, EM | 0xc99a1a)));
        // braccia fino alla cloche
        let s0 = [-0.8, 2.6 * sg, z + 8.2];
        let mano = [4.0, 0.9 * sg, z + 6.6 + sin(q * TAU * 2.0) * 0.3 * sg];
        P.push(cap(s0, mano, 0.9, AL));
        P.push(e(mano, [0.9, 0.9, 0.9], AL));
    }
    // cloche e cruscotto
    P.push(cap([4.6, 0.0, z + 4.0], [4.2, 0.0, z + 6.4], 0.5, KB));
    P.push(
        b([6.8, 0.0, z + 4.6], [1.0, 3.4, 1.0], p3(0x5a5f68, 0x3a3e46, 0x22252b))
            .dec(|L, h| (h.n[2] > 0.5 && abs(L[1]) < 2.4).then_some(p3(EM | 0x9df8ff, EM | 0x4ad0f0, EM | 0x2a90b8))),
    );
    // il raggio traente: anelli di luce che scendono verso terra
    for k in 0..4 {
        let t = (k as f64 + q) / 4.0;
        let rz = z - 5.0 - t * (z - 6.0);
        let rr = 6.5 + t * 8.0;
        let hw = 0.3;
        P.push(
            cy([0.0, 0.0, rz], rr, hw, LUCE)
                .ax(rot_x(PI / 2.0))
                .cut(move |L, _| L[0] * L[0] + L[2] * L[2] < (rr - 0.9) * (rr - 0.9)),
        );
    }
    // il pilota, preso nel raggio, cade senza mai arrivare a terra
    // galleggia su e giù nel raggio, sfasato rispetto al disco, senza mai fermarsi
    let gal = cos(q * TAU) * 4.5;
    pilota::in_caduta(&mut P, [0.0, 0.0, 16.0 + gal], q, &pilota::Pilota::default());
    P
}
