//! Scenario solido (`models3.js`): case del centro storico, campanile, lampioni, tribuna, cascina,
//! podio, paracadute di frenata, masso e barile.
//! Per gli edifici C = colore del muro e v: bit 0..7 = seme, bit 8 = notte (finestre accese).

use super::*;
use crate::js::{hash as h, round};

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "casa" => casa,
        "campanile" => campanile,
        "lampione" => lampione,
        "tribuna" => tribuna,
        "cascina" => cascina,
        "podio" => podio,
        "paracadute" => paracadute,
        "masso" => masso,
        "barile" => barile,
        _ => return None,
    })
}

const KB3: Pal = p3(0x3a404b, 0x22262e, 0x121418);
const TEG: Pal = p3(0xe0866a, 0xc0604a, 0x7a3428);
const GR: Pal = p3(0xd8dadc, 0xb4b8bc, 0x74787e);
const VET: Pal = p3(0x5a6a80, 0x3a4658, 0x1e2632);
const LIT: Pal = Pal::one(EM | 0xffe7a6);
const LIT2: Pal = Pal::one(EM | 0xffc86a);
const SHUT: [Pal; 3] =
    [p3(0x6fb06a, 0x4f8f4a, 0x2f5f2e), p3(0x7aa6c8, 0x5a86a8, 0x34587a), p3(0xa06a48, 0x7a4a30, 0x4a2a18)];
const CORN: Pal = p3(0xefe6d6, 0xd0c6b2, 0x8a8070);

fn casa(C: u32, _f: u32, v: u32) -> Vec<Prim> {
    let sd = (v & 255) as f64;
    let night = v >> 8 != 0;
    let W = 64.0 + round(h(sd) * 4.0) * 10.0;
    let D = 46.0;
    let Fl = 3.0 + if h(sd + 9.0) > 0.55 { 1.0 } else { 0.0 };
    let Hh = Fl * 24.0 + 8.0;
    let sh = SHUT[(v & 255) as usize % 3];
    let wall = pal_k(C, 1.16, 0.74);
    let mut P = vec![];
    let win = move |u: f64, z: f64, floor0: bool| -> Option<Pal> {
        let cw = 18.0;
        let k = floor((u + W / 2.0) / cw);
        let x = u + W / 2.0 - k * cw - cw / 2.0;
        if k < 0.0 || k >= floor(W / cw) {
            return None;
        }
        let fl = floor((z - 8.0) / 24.0);
        let zz = z - 8.0 - fl * 24.0;
        if fl == 0.0 {
            if k == 1.0 && abs(x) < 4.0 && zz < 17.0 {
                return Some(p3(0x7a4a30, 0x5a3420, 0x3a2010));
            }
            if floor0 && abs(x) < 6.0 && zz > 2.0 && zz < 16.0 {
                return Some(if zz > 13.0 {
                    p3(0xefe2c4, 0xd8c8a4, 0x9a8a68)
                } else if night && h(sd * 31.0 + k) > 0.3 {
                    LIT2
                } else {
                    VET
                });
            }
            return None;
        }
        if fl >= Fl {
            return None;
        }
        if abs(x) < 3.2 && zz > 4.0 && zz < 17.0 {
            return Some(if night && h(sd * 13.0 + k * 7.0 + fl) > 0.45 { LIT } else { VET });
        }
        if abs(x) < 6.2 && abs(x) >= 3.2 && zz > 4.0 && zz < 17.0 {
            return Some(sh);
        }
        (abs(x) < 4.2 && (2.6..=4.0).contains(&zz)).then_some(p3(0xf4f0e8, 0xddd6c8, 0x9a9488))
    };
    P.push(b([0.0, 0.0, Hh / 2.0], [W / 2.0, D / 2.0, Hh / 2.0], wall).g(1).dec(move |L, hh| {
        let n = hh.n;
        let z = L[2] + Hh / 2.0;
        if z < 6.0 {
            return Some(pal_k(shade(C, 0.82), 1.1, 0.7));
        }
        if abs(n[1]) > 0.9 {
            return win(L[0], z, n[1] < 0.0);
        }
        if abs(n[0]) > 0.9 {
            return win(L[1] * 1.3, z, false);
        }
        (z > Hh - 2.4).then(|| pal(shade(C, 0.9)))
    }));
    P.push(b([0.0, 0.0, Hh + 1.0], [W / 2.0 + 2.0, D / 2.0 + 2.0, 1.2], CORN));
    let rh = 12.0 + h(sd + 3.0) * 6.0;
    P.push(
        pr(
            &[[-D / 2.0 - 3.0, Hh + 1.6], [D / 2.0 + 3.0, Hh + 1.6], [0.0, Hh + 1.6 + rh]],
            W / 2.0 + 2.0,
            TEG,
            PrOpt { ax: Some(rot_z(PI / 2.0)), ..PO },
        )
        .dec(|L, _| (modp(L[1], 4.0) < 0.8).then_some(p3(0xc0604a, 0xa04a38, 0x6a2a1e))),
    );
    if h(sd + 5.0) > 0.5 {
        P.push(b([W / 2.0 - 14.0, D / 2.0 - 8.0, Hh + rh * 0.6], [2.6, 2.6, 6.0], wall));
    }
    if h(sd + 7.0) > 0.45 {
        let bx = (h(sd + 8.0) - 0.5) * (W - 30.0);
        P.push(b([bx, -D / 2.0 - 4.0, 32.5], [11.0, 4.0, 0.9], GR));
        P.push(b([bx, -D / 2.0 - 7.6, 36.0], [11.0, 0.4, 3.2], KB3).cut(|L, _| modp(L[0], 2.4) > 1.0));
    }
    P
}

fn campanile(C: u32, _f: u32, v: u32) -> Vec<Prim> {
    let night = v >> 8 != 0;
    let wall = pal_k(C, 1.12, 0.72);
    let mut P = vec![];
    const H0: f64 = 150.0;
    P.push(b([0.0, 0.0, H0 / 2.0], [15.0, 15.0, H0 / 2.0], wall).g(1).dec(move |L, hh| {
        let z = L[2] + H0 / 2.0;
        let u = if abs(hh.n[1]) > 0.9 { L[0] } else { L[1] };
        if modp(z, 30.0) < 2.0 {
            return Some(pal(shade(C, 0.85)));
        }
        (z > 40.0 && z < 110.0 && modp(z, 30.0) > 10.0 && modp(z, 30.0) < 18.0 && abs(u) < 2.0).then_some(VET)
    }));
    P.push(b([0.0, 0.0, H0 + 14.0], [15.0, 15.0, 14.0], wall).g(2).cut(|L, hh| {
        let u = if abs(hh.n[1]) > 0.9 { L[0] } else { L[1] };
        abs(hh.n[2]) < 0.5
            && abs(u) < 9.0
            && L[2] > -9.0
            && L[2] < 9.0
            && (L[2] < 6.0 || abs(u) < 9.0 - (L[2] - 6.0) * 1.6)
    }));
    P.push(e([0.0, 0.0, H0 + 12.0], [5.0, 5.0, 6.0], p3(0xf2d27a, 0xc9a24a, 0x7a5a1a)));
    P.push(b([0.0, 0.0, H0 + 29.0], [17.0, 17.0, 1.6], CORN));
    P.push(pr(&[[-16.0, H0 + 30.0], [16.0, H0 + 30.0], [0.0, H0 + 58.0]], 16.0, TEG, PO));
    P.push(b([0.0, -15.6, 108.0], [9.0, 0.6, 9.0], p3(0xf8f4ea, 0xe0d8c8, 0x8a8070)).dec(move |L, _| {
        if hypot(L[0], L[2]) > 7.6
            || (abs(L[0]) < 0.5 && L[2] > 0.0 && L[2] < 6.0)
            || (abs(L[2]) < 0.5 && L[0] > 0.0 && L[0] < 4.4)
        {
            Some(KB3)
        } else {
            night.then_some(LIT)
        }
    }));
    P
}

fn lampione(_C: u32, _f: u32, v: u32) -> Vec<Prim> {
    let night = v >> 8 != 0;
    const ML: Pal = p3(0x4a5160, 0x2c313b, 0x16191e);
    vec![
        cap([0.0, 0.0, 0.0], [0.0, 0.0, 56.0], 1.3, ML),
        e([0.0, 0.0, 2.0], [3.0, 3.0, 2.4], ML),
        cap([0.0, 0.0, 56.0], [0.0, -9.0, 58.0], 0.9, ML),
        e(
            [0.0, -10.5, 55.0],
            [2.6, 2.6, 3.0],
            if night { p3(EM | 0xfff4c8, EM | 0xffe08a, EM | 0xe0a84a) } else { p3(0xfff6d8, 0xe8dcb0, 0x9a8a60) },
        ),
        pr(&[[-3.6, 57.5], [3.6, 57.5], [0.0, 61.0]], 3.6, ML, PrOpt { y: -10.5, ..PO }),
    ]
}

fn tribuna(C: u32, f: u32, v: u32) -> Vec<Prim> {
    let mut P = vec![];
    let night = v >> 8 != 0;
    const CON: Pal = p3(0xcfd3d8, 0xa8adb5, 0x6a7079);
    const COLS: [u32; 8] = [0xe53935, 0x2b8fd6, 0xffd54a, 0xf4f6f8, 0x1f9d55, 0x8a4fc4, 0xf59e0b, 0xe0a0c0];
    for i in 0..6 {
        let i_ = i as f64;
        P.push(b([0.0, 6.0 + i_ * 8.0, 5.0 + i_ * 6.0], [130.0, 4.0, 5.0 + i_ * 6.0], CON).g(1).dec(move |L, hh| {
            if hh.n[2] < 0.9 {
                return None;
            }
            let k = floor((L[0] + 200.0) / 3.2);
            let r = h(k * 7.0 + i_ * 131.0 + floor(f as f64 / 2.0) * if h(k) > 0.8 { 1.0 } else { 0.0 });
            if r > 0.18 {
                let c = COLS[floor(r * 97.0) as usize % 8];
                Some(p3(c, c, c))
            } else {
                None
            }
        }));
    }
    for x in [-126.0, -42.0, 42.0, 126.0] {
        P.push(cap([x, 52.0, 0.0], [x, 52.0, 64.0], 1.6, KB3));
    }
    P.push(b([0.0, 34.0, 66.0], [134.0, 26.0, 1.6], pal(C)));
    P.push(
        b([0.0, 8.5, 63.0], [134.0, 0.6, 3.0], pal(C))
            .dec(|L, _| (modp(L[0], 16.0) < 8.0).then_some(p3(0xf4f6f8, 0xd8dcdf, 0x8a9098))),
    );
    if night {
        for x in [-90.0, 0.0, 90.0] {
            P.push(e([x, 20.0, 64.0], [6.0, 2.0, 1.0], p3(EM | 0xffffff, EM | 0xf4f6ff, EM | 0xc8d0ff)));
        }
    }
    P
}

fn cascina(C: u32, _f: u32, v: u32) -> Vec<Prim> {
    let mut P = vec![];
    let sd = (v & 255) as f64;
    let night = v >> 8 != 0;
    let wall = pal_k(C, 1.16, 0.74);
    P.push(b([0.0, 0.0, 22.0], [44.0, 26.0, 22.0], wall).g(1).dec(move |L, hh| {
        let z = L[2] + 22.0;
        let u = if abs(hh.n[1]) > 0.9 { L[0] } else { L[1] };
        if abs(hh.n[2]) > 0.5 {
            return None;
        }
        if z > 8.0 && z < 20.0 && abs(modp(u + 9.0, 18.0) - 9.0) < 3.0 {
            return Some(if night && h(sd + floor(u)) > 0.3 { LIT } else { VET });
        }
        (z > 28.0 && z < 38.0 && abs(modp(u + 9.0, 18.0) - 9.0) < 3.0).then_some(VET)
    }));
    P.push(pr(&[[-30.0, 43.0], [30.0, 43.0], [0.0, 60.0]], 47.0, TEG, PrOpt { ax: Some(rot_z(PI / 2.0)), ..PO }));
    P.push(
        b([60.0, 0.0, 14.0], [14.0, 22.0, 14.0], p3(0xc08a58, 0x8a5a36, 0x4e3220))
            .dec(|L, _| (modp(L[0], 4.0) < 0.8).then_some(p3(0x8a5a36, 0x6a4428, 0x3e2716))),
    );
    P.push(pr(
        &[[-26.0, 27.0], [26.0, 27.0], [0.0, 36.0]],
        16.0,
        p3(0x9aa1ad, 0x6d7584, 0x3a404b),
        PrOpt { ax: Some(rot_z(PI / 2.0)), y: 0.0, pc: [60.0, 0.0, 0.0], ..PO },
    ));
    P
}

/// Il podio: 2° a sinistra, 1° al centro, 3° a destra (visto da davanti, +x verso chi guarda);
/// numeri a pixel sul fronte. Le forme 0, 1, 2 sono i gradini del 2°, del 1° e del 3°.
fn podio(_C: u32, _f: u32, _v: u32) -> Vec<Prim> {
    const DG: [[&[u8; 3]; 5]; 3] = [
        [b"010", b"110", b"010", b"010", b"111"],
        [b"111", b"001", b"111", b"100", b"111"],
        [b"111", b"001", b"111", b"001", b"111"],
    ];
    const BODY: Pal = p3(0xf4f6f8, 0xd5d9de, 0x8a9098);
    const MED: [Pal; 3] =
        [p3(0xffd84a, 0xe0b020, 0x8a6a10), p3(0xe6e9ee, 0xaeb4be, 0x646a74), p3(0xeaa874, 0xb8743e, 0x6a3e1c)];
    let mut P = vec![];
    for (n, y, H) in [(2usize, -35.0, 22.0), (1, 0.0, 32.0), (3, 35.0, 15.0)] {
        let hh = H / 2.0;
        let cell = min(2.6, (H - 7.0) / 5.0);
        let med = MED[n - 1];
        let dg = DG[n - 1];
        P.push(b([0.0, y, hh], [14.0, 17.4, hh], BODY).dec(move |L, q| {
            let z = L[2] + hh;
            if z > H - 3.2 && q.n[2] < 0.5 {
                return Some(med);
            }
            if q.n[0] > 0.9 {
                let c = floor((L[1] + cell * 1.5) / cell);
                let r = floor((H - 4.6 - z) / cell);
                if (0.0..3.0).contains(&c) && (0.0..5.0).contains(&r) && dg[r as usize][c as usize] == b'1' {
                    return Some(p3(med.c[1], med.c[2], med.c[2]));
                }
            }
            None
        }));
    }
    P
}

/// Paracadute di frenata: cupola cava a spicchi (colore e bianco) con la bocca verso l'auto (+x),
/// dentro in ombra; f = sventolio.
fn paracadute(C: u32, f: u32, _v: u32) -> Vec<Prim> {
    let k = 1.0 + 0.06 * sin(f as f64 / 8.0 * TAU);
    let Cp = pal(C);
    const WH: Pal = p3(0xf4f6f8, 0xd5d9de, 0x8a9098);
    let RX = 13.0 / k;
    let RY = 16.0 * k;
    let RZ = 14.0 * k;
    let gore = move |L: V3| -> Option<Pal> {
        if hypot(L[1] / RY, L[2] / RZ) < 0.16 && L[0] < 0.0 {
            return Some(WH);
        }
        let a = atan2(L[2], L[1]);
        odd((a + PI) / (PI / 5.0)).then_some(WH)
    };
    vec![
        e([0.0, 0.0, 0.0], [RX, RY, RZ], Cp).cut(|L, _| L[0] > 2.5).dec(move |L, _| gore(L)),
        // la bocca: disco in ombra con gli spicchi scuri e il centro più profondo
        e([2.4, 0.0, 0.0], [0.5, RY * 0.975, RZ * 0.975], p3(shade(Cp.c[1], 0.62), shade(Cp.c[1], 0.55), Cp.c[2])).dec(
            move |L, _| {
                let r = hypot(L[1] / RY, L[2] / RZ);
                let a = atan2(L[2], L[1]);
                if r < 0.45 {
                    return Some(p3(shade(Cp.c[2], 0.55), shade(Cp.c[2], 0.5), shade(Cp.c[2], 0.4)));
                }
                odd((a + PI) / (PI / 5.0)).then_some(p3(0x9aa0aa, 0x8a9098, 0x5a606a))
            },
        ),
    ]
}

fn masso(_C: u32, f: u32, _v: u32) -> Vec<Prim> {
    let a = f as f64 * PI / 4.0;
    vec![e([0.0, 0.0, 13.0], [14.0, 13.0, 12.5], p3(0xb8b2a6, 0x8a8478, 0x4e4a42)).ax(rot_z(0.0)).dec(move |L, _| {
        let u = cos(a) * L[0] - sin(a) * L[2];
        let w = sin(a) * L[0] + cos(a) * L[2];
        (h(floor(u / 4.0) * 31.0 + floor(w / 4.0) * 7.0 + floor(L[1] / 4.0)) > 0.78)
            .then_some(p3(0x9a9488, 0x6e685e, 0x3e3a34))
    })]
}

fn barile(_C: u32, _f: u32, _v: u32) -> Vec<Prim> {
    vec![cy([0.0, 0.0, 12.0], 8.0, 12.0, p3(0xe85a4a, 0xc0392b, 0x6a1a12))
        .ax([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]])
        .dec(|L, _| {
            if abs(abs(L[1]) - 6.0) < 1.0 {
                Some(KB3)
            } else {
                (abs(L[1]) < 2.5 && L[0] > 3.0).then_some(p3(0xffe14d, 0xe0b020, 0x8a6a10))
            }
        })]
}
