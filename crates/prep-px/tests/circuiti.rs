//! I circuiti della squadra visti dall'alto: strada intera e continua, rami separati, tutto dentro il
//! riquadro dell'app, per ogni circuito, misura della finestra e numero di membri.

use prep_core::group::{circuit, circuit_scale, circuits, track_samples};
use prep_px::canvas::{rgb, Frame};
use prep_px::draw::Cache;
use prep_px::mappa::{car_sprite, fit, Mappa, SW};
use prep_px::models::SKINS;
use prep_px::sol::Sky;
use prep_px::track::Env;
use std::collections::HashMap;

/// Riquadri della gara (px logici): telefono da 320, basso, 360, 412, finestre larghe.
const VISTE: [(f64, f64); 7] =
    [(304.0, 230.0), (344.0, 189.0), (344.0, 294.0), (396.0, 328.0), (622.0, 328.0), (684.0, 328.0), (1100.0, 330.0)];
const MEMBRI: [usize; 4] = [1, 3, 8, 20];
/// Pixel logici per pixel della mappa (`Q` in `prep-app/src/app/mappa.rs`).
const Q: f64 = 2.0;

/// Tutto quello che `ground` disegna sulla strada: asfalto, linee, cordoli, traguardo.
fn strada(env: Env) -> Vec<u32> {
    let mut v: Vec<u32> = match env {
        Env::Circuito => vec![0x6a7079, 0x4f545c, 0x5d636c, 0xeef1f4, 0xe53935, 0xd84a42],
        Env::Natura | Env::Mare => vec![0x6e7178, 0x50535a, 0x5e6168],
        Env::Centro => vec![0x76705f, 0x6e6859, 0x8a8478, 0x7a7468, 0x6e685c, 0x4a4640, 0xc8c2b4],
        Env::Autostrada => vec![0x5a5e66, 0x40434a, 0x4c5058, 0xf4f2ea],
    };
    v.extend([0xf2f0e6, 0xf4f6f8, 0x15171c]);
    v.into_iter().map(rgb).collect()
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Ogni mappa da provare: l'ambiente dell'app (`env_of`) e, sul telefono, anche gli altri quattro.
fn mappe(mut f: impl FnMut(&str, &Mappa, &[(f64, f64)], f64, usize, f64, (f64, f64))) {
    for ci in 0..circuits() {
        let c = circuit(ci);
        let (pts, len) = track_samples(ci);
        for (e, env) in Env::ALL.into_iter().enumerate() {
            for n in MEMBRI {
                let m = Mappa::new(env, Sky::Day, &pts, circuit_scale(n));
                for v in VISTE {
                    if e == ci % Env::ALL.len() || v == VISTE[2] {
                        let nome = format!("{} {env:?}, {n} membri, {}x{}", c.name, v.0, v.1);
                        f(&nome, &m, &pts, len, n, c.aspect, v);
                    }
                }
            }
        }
    }
}

#[test]
fn strada_continua_e_rami_separati() {
    let mut rotti = vec![];
    mappe(|nome, m, pts, len, n, aspect, (w, h)| {
        let env = m.world.env;
        let (th, u0, v0) = fit(w, h, aspect);
        let ppt = th / Q;
        let sw = SW / circuit_scale(n).sqrt();
        let mut fr = Frame::new((w / Q) as usize, (h / Q) as usize);
        m.ground(&mut fr, u0, v0, ppt, 0.0);
        let suolo = fr.px.clone();
        m.props(&mut fr, &mut Cache::exact(), u0, v0, ppt, 0.0);
        let col = strada(env);
        let k = pts.len();
        let pix = |p: (f64, f64)| {
            let (i, j) = (((p.0 - u0) * ppt).floor(), ((p.1 - v0) * ppt).floor());
            let dentro = i >= 0.0 && j >= 0.0 && (i as usize) < fr.w && (j as usize) < fr.h;
            dentro.then(|| j as usize * fr.w + i as usize)
        };
        let mut buchi = 0;
        let mut coperti = 0;
        for i in 0..k {
            let (p, q) = (pts[i], pts[(i + 1) % k]);
            let l = dist(p, q);
            let (nx, ny) = (-(q.1 - p.1) / l, (q.0 - p.0) / l);
            // in mezzo e a un terzo della carreggiata per parte
            for d in [-0.33, 0.0, 0.33] {
                let a = (p.0 + nx * d * sw, p.1 + ny * d * sw);
                match pix(a) {
                    Some(x) if col.contains(&suolo[x]) => coperti += (fr.px[x] != suolo[x]) as usize,
                    _ => buchi += 1,
                }
            }
        }
        // fra due rami lontani lungo il giro resta terreno: a metà strada fra i due, dove c'è posto per
        // almeno un pixel oltre ai bordi e al cordolo
        let mut fusi = 0;
        for i in (0..k).step_by(3) {
            for j in (i + 1..k).step_by(3) {
                let giro = (j - i).min(k - (j - i)) as f64 * len / k as f64;
                let d = dist(pts[i], pts[j]);
                if giro < 4.0 * sw || d < sw + 4.5 / ppt || d > 3.0 * sw {
                    continue;
                }
                let a = ((pts[i].0 + pts[j].0) / 2.0, (pts[i].1 + pts[j].1) / 2.0);
                // solo se in mezzo non passa un altro pezzo di strada
                if pts.iter().all(|&p| dist(p, a) > sw / 2.0 + 2.2 / ppt) {
                    fusi += pix(a).is_none_or(|x| {
                        // (il lastricato del Centro ha gli stessi grigi del cordolo)
                        env != Env::Centro && col.contains(&suolo[x])
                    }) as usize;
                }
            }
        }
        if buchi + coperti + fusi > 0 {
            rotti.push(format!("{nome}: {buchi} buchi, {coperti} coperti da alberi o case, {fusi} fusi"));
        }
    });
    assert!(rotti.is_empty(), "{} mappe rotte:\n{}", rotti.len(), rotti.join("\n"));
}

/// Quanto sporge al più un mezzo dal suo centro (px logici): di lato, in alto, in basso.
fn ingombro(s: f64) -> [f64; 3] {
    let mut r = [0usize; 3];
    for k in SKINS {
        for d in 0..16 {
            let a = d as f64 * std::f64::consts::TAU / 16.0;
            let Some(sp) = car_sprite(k, 0xe53935, 0, a, s, Sky::Day) else { continue };
            let c = sp.w / 2;
            for q in (0..sp.px.len()).filter(|&q| sp.px[q] != 0) {
                let (x, y) = (q % sp.w, q / sp.w);
                r = [r[0].max(x.abs_diff(c)), r[1].max(c.saturating_sub(y)), r[2].max(y.saturating_sub(c))];
            }
        }
    }
    r.map(|v| v as f64 * Q)
}

#[test]
fn tutto_nel_riquadro_utile() {
    let mut grandi: HashMap<u64, [f64; 3]> = HashMap::new();
    mappe(|nome, m, pts, _, n, aspect, (w, h)| {
        let (th, u0, v0) = fit(w, h, aspect);
        let cs = m.car_scale(th / Q);
        let [lato, su, giu] = *grandi.entry(cs.to_bits()).or_insert_with(|| ingombro(cs));
        let sw = th * SW / circuit_scale(n).sqrt();
        // `k` e `pit-off` di CircuitView; la piazzola arriva a 29 px oltre il centro del mezzo
        let k = (0.8 * sw).max(14.0) / 36.0;
        let pit = sw / 2.0 + (30.0 + 29.0) * k;
        for (i, &(x, y)) in pts.iter().enumerate() {
            let (x, y) = ((x - u0) * th, (y - v0) * th);
            let r = sw / 2.0;
            // la strada sotto le etichette (y 8–36), sopra «Segui/Circuito» (44 px dal fondo)
            assert!(x - r >= 4.0 && x + r <= w - 4.0, "{nome}: strada fuori di lato, x {x}");
            assert!(y - r >= 36.0 && y + r <= h - 44.0, "{nome}: strada sotto etichette o pulsanti, y {y}");
            // i mezzi fermi ai box interi, sopra la sfumatura (7 righe da 2 px)
            assert!(x - pit >= 0.0 && x + pit <= w, "{nome}: box fuori di lato, x {x} ± {pit}");
            assert!(y - pit >= 0.0 && y + pit <= h - 14.0, "{nome}: box fuori in alto o in basso, y {y} ± {pit}");
            // qualunque mezzo, in corsia o fermo ai box
            let m = sw / 2.0 + 30.0 * k;
            assert!(x - m - lato >= 0.0 && x + m + lato <= w, "{nome}: mezzo tagliato di lato, x {x} ± {m} ± {lato}");
            assert!(y - m - su >= 0.0 && y + m + giu <= h, "{nome}: mezzo tagliato, y {y} ± {m} -{su} +{giu}");
            // il cartellino sopra un mezzo in corsia (CarTags: testo da 11 px): «+1» e «PB» larghi al più
            // 44 px ovunque, «Giro 99» 72 px al traguardo; fino a 37 px sopra il mezzo
            let c = 0.33 * sw;
            let l = if i == 0 { 36.0 } else { 22.0 };
            assert!(y - c - 37.0 >= 0.0, "{nome}: cartellino tagliato in alto, y {y}");
            assert!(x - c - l >= 0.0 && x + c + l <= w, "{nome}: cartellino tagliato di lato, x {x}");
        }
    });
}

#[test]
fn stesse_misure_dell_app() {
    // `fit` è la copia in Rust delle formule di CircuitView: chi cambia una cambia anche l'altra
    let ui = include_str!("../../prep-app/ui/pages/group.slint");
    for riga in [
        "TH: min((root.width - 36px) / (root.aspect + 0.47), max((root.height - 94px) / 1.15, root.height * 0.35));",
        "m-v0: 0.5 - (root.height / 2 - 3px) / root.TH;",
        "y: root.height / 2 - 3px - root.P - root.TH / 2;",
    ] {
        assert!(ui.contains(riga), "group.slint non ha più «{riga}»: aggiorna anche `fit` in mappa.rs");
    }
}
