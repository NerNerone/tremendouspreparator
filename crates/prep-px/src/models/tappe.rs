//! Oggetti della mappa a tappe: l'arco d'arrivo e la coppa. x = a destra sullo schermo, −y = verso
//! chi guarda, z = in alto.

use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "arco" => arco,
        "coppa" => coppa,
        _ => return None,
    })
}

/// Cilindro in piedi.
const RITTO: M3 = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
const BIANCO: Pal = p3(0xffffff, 0xe6eaef, 0x9aa2ae);
const NERO3: Pal = p3(0x3a404b, 0x22262e, 0x121418);
const ORO: Pal = p3(0xfff0a0, 0xf2c230, 0xa87410);

/// L'arco d'arrivo, gonfio, con la fascia a scacchi; i piedi stanno ai lati della strada.
fn arco(C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![];
    for x in [-44.0, 44.0] {
        P.push(
            cy([x, 0.0, 34.0], 7.5, 34.0, pal(C)).ax(RITTO).g(1).dec(|L, _| (modp(L[1], 17.0) < 1.6).then_some(NERO3)),
        );
    }
    P.push(b([0.0, 0.0, 80.0], [52.0, 6.0, 17.0], pal(C)).g(2).dec(|L, hh| {
        if hh.n[1] > -0.5 {
            return None;
        }
        (abs(L[2]) < 13.0).then_some(if odd((L[0] + 52.0) / 8.0) ^ odd((L[2] + 13.0) / 8.7) { BIANCO } else { NERO3 })
    }));
    P
}

/// La coppa (tutte le tappe a tre stelle).
fn coppa(_C: u32, _f: u32, _v: u64) -> Vec<Prim> {
    let mut P = vec![
        b([0.0, 0.0, 5.0], [17.0, 13.0, 5.0], p3(0x6a5040, 0x4a3428, 0x2a1c14)),
        cy([0.0, 0.0, 13.0], 9.0, 3.0, ORO).ax(RITTO).g(1),
        cy([0.0, 0.0, 21.0], 3.6, 7.0, ORO).ax(RITTO).g(1),
        e([0.0, 0.0, 47.0], [18.0, 18.0, 22.0], ORO).g(1).cut(|L, _| L[2] > 10.0),
        e([0.0, 0.0, 56.5], [16.0, 16.0, 1.2], p3(0xc89a20, 0x9a7010, 0x6a4a08)).g(1),
    ];
    for s in [-1.0, 1.0] {
        P.push(cap([s * 16.0, 0.0, 53.0], [s * 27.0, 0.0, 50.0], 2.4, ORO).g(3));
        P.push(cap([s * 27.0, 0.0, 51.0], [s * 23.0, 0.0, 37.0], 2.4, ORO).g(3));
        P.push(cap([s * 23.0, 0.0, 37.0], [s * 12.0, 0.0, 33.0], 2.4, ORO).g(3));
    }
    P
}
