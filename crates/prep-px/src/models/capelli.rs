//! I capelli del pilota: capigliature, anche assurde, e tinte. Come i capi, gli elenchi si
//! allungano solo in fondo e gli id non si riusano. Le misure sono in raggi della testa, che
//! guarda verso +x.

use super::abiti::{Abiti, ACCESSORIO, BIANCO, CAPELLI, NERO, ROSSO, TINTA};
use super::pilota::CAPELLI_DI_SERIE;
use super::*;

/// Le ciocche che sporgono dalla testa: in prima persona spariscono con lei.
pub(crate) const G_CAPELLI: i32 = 64;

pub(crate) const STILI: &[(&str, &str)] = &[
    ("", "Di serie"),
    ("rasati", "Rasati"),
    ("pelato", "Pelato"),
    ("ricci", "Ricci"),
    ("lunghi", "Lunghi"),
    ("mullet", "Mullet"),
    ("afro", "Afro"),
    ("cresta", "Cresta"),
    ("punte", "A punte"),
    ("ciuffo", "Ciuffone"),
    ("dread", "Dread"),
    ("codini", "Codini"),
    ("treccia", "Treccione"),
    ("chignon", "Chignon"),
    ("torre", "Torre"),
    ("corna", "A corna"),
    ("palma", "Palma"),
    ("gelato", "Gelato"),
    ("medusa", "Medusa"),
    ("nido", "Nido"),
    ("chierica", "Chierica"),
];

pub(crate) const TINTE: &[(&str, &str)] = &[
    ("", "Di serie"),
    ("nero", "Neri"),
    ("castano", "Castani"),
    ("biondo", "Biondi"),
    ("rosso", "Rossi"),
    ("grigio", "Grigi"),
    ("bianco", "Bianchi"),
    ("rosa", "Rosa"),
    ("arancio", "Arancioni"),
    ("verde", "Verdi"),
    ("blu", "Blu"),
    ("viola", "Viola"),
    ("mezzo", "Come il mezzo"),
    ("meta", "Metà e metà"),
    ("arcobaleno", "Arcobaleno"),
];

pub(crate) fn colore(ab: Abiti, col: u32) -> u32 {
    let tinta = ab.id(TINTA);
    match tinta {
        "nero" | "meta" => 0x26262e,
        "castano" => 0x7a4a28,
        "biondo" => 0xe8c050,
        "rosso" => 0xb8441c,
        "grigio" => 0x8a909c,
        "bianco" => 0xe4e8ee,
        "rosa" => 0xf078b0,
        "arancio" => 0xf08020,
        "verde" => 0x48b848,
        "blu" => 0x3878e0,
        "viola" => 0x8848c8,
        "mezzo" => col,
        "arcobaleno" => 0xe04040,
        _ => CAPELLI_DI_SERIE,
    }
}

/// I capelli sulla testa di riferimento `f` (in raggi); `col` è il colore del mezzo. Sotto un
/// cappello resta quello che sta sotto la quota `taglio`; al `chiuso` (tetto o schienale dietro) niente vento.
pub(crate) fn capelli(P: &mut Vec<Prim>, f: Fm, ab: Abiti, col: u32, taglio: Option<f64>, chiuso: bool) {
    let (stile, tinta) = (ab.id(CAPELLI), ab.id(TINTA));
    if stile == "pelato" {
        return;
    }
    let R = f.k;
    let base = colore(ab, col);
    let HR = pal_k(base, 1.3, 0.62);
    let fase = ab.f as f64 / 8.0 * TAU;
    let w = fase.sin();
    let sulla_schiena = matches!(ab.id(ACCESSORIO), "zaino" | "jetpack" | "chitarra" | "leccalecca");
    // indietro (di corsa) o giù (fermo): dove cade quello che pende dietro
    let vento = |i: f64| {
        if ab.fermo || chiuso {
            // sopra quello che si porta sulla schiena, non dentro
            let x = if sulla_schiena && i < 2.0 { -0.5 } else { -0.06 };
            [x, 0.0, if chiuso { -0.4 } else { -0.62 }]
        } else {
            [-0.6, 0.0, -0.18 + (fase - i * 0.9).sin() * 0.24]
        }
    };
    // una ciocca a punta, in raggi
    let ciocca =
        |a: V3, z: V3, k: f64, kz: f64, p: Pal| asta(f.p(a[0], a[1], a[2]), f.p(z[0], z[1], z[2]), k * R, kz * R, p);
    // la nuca fino a `giu` e la cima, che lascia la fronte scoperta fino a `z`
    let nuca = |giu: f64, p: Pal| f.fr(giu, [0.5, 0.96, -0.54], 0.52, [0.54, 1.03, -0.47], 0.26, p);
    let cima = |z: f64, p: Pal| {
        [
            f.fr(z, [1.02, 1.05, 0.0], 0.84, [1.04, 1.02, 0.04], 0.28, p),
            f.fr(0.84, [1.04, 1.02, 0.04], 1.22, [0.78, 0.76, 0.02], 0.28, p),
        ]
    };
    // H prende la tinta, X resta del suo colore (nastri, uova, occhi)
    let (mut H, mut X): (Vec<Prim>, Vec<Prim>) = (vec![], vec![]);
    match stile {
        "rasati" | "cresta" => {
            // rasati: il cuoio capelluto si intravede
            let p = pal_k(misto(ab.pelle(), base, 0.55), 1.2, 0.7);
            X.push(f.fr(-0.2, [0.5, 0.95, -0.5], 0.52, [0.54, 1.0, -0.46], 0.26, p));
            X.push(f.fr(0.52, [0.97, 1.0, -0.01], 0.98, [0.6, 0.62, -0.05], 0.28, p));
        }
        "chierica" => {
            H.push(nuca(-0.3, HR));
            // la corona di capelli attorno alla cima pelata
            let p = pal_k(ab.pelle(), 1.12, 0.74);
            H.push(dl(f.fr(0.36, [1.06, 1.08, -0.02], 0.8, [1.0, 1.02, -0.02], 0.3, HR), f, move |L, n| {
                (n[2] > 0.9 && hypot(L[0], L[1]) < 0.86).then_some(p)
            }));
        }
        "afro" => {}
        "lunghi" => {
            H.push(nuca(-1.5, HR));
            H.extend(cima(0.42, HR));
        }
        _ => {
            H.push(nuca(-0.3, HR));
            H.extend(cima(0.5, HR));
        }
    }
    let gem = |x: f64, y: f64, z: f64, r: f64, p: Pal| f.a(x, y, z).gemma([r; 3], p);
    match stile {
        "ricci" => {
            for (i, (x, y, z, r)) in [
                (0.72, 0.0, 0.9, 0.42),
                (0.62, 0.62, 0.8, 0.42),
                (0.62, -0.62, 0.8, 0.42),
                (0.0, 0.92, 0.72, 0.44),
                (0.0, -0.92, 0.72, 0.44),
                (0.3, 0.3, 1.24, 0.42),
                (0.1, -0.42, 1.24, 0.44),
                (-0.7, 0.62, 0.8, 0.5),
                (-0.7, -0.62, 0.8, 0.5),
                (-0.5, 0.06, 1.16, 0.46),
                (-0.95, 0.0, 0.3, 0.46),
                (-0.5, 0.98, 0.16, 0.36),
                (-0.5, -0.98, 0.16, 0.36),
                (-0.9, 0.4, -0.24, 0.36),
                (-0.9, -0.4, -0.24, 0.36),
            ]
            .into_iter()
            .enumerate()
            {
                H.push(f.a(x, y, z).gira(rot_z(i as f64)).gemma([r; 3], HR));
            }
        }
        "lunghi" => {
            for sg in [-1.0, 1.0] {
                let q = f.a(0.0, 0.94 * sg, 0.0);
                H.push(q.fr(-1.6, [0.3, 0.14, -0.24 + w * 0.04], 0.5, [0.42, 0.18, -0.06], 0.1, HR));
            }
        }
        "mullet" => {
            H.push(f.fr(-1.5, [0.34, 0.74, -0.98 - w * 0.05], 0.46, [0.36, 0.92, -0.65], 0.22, HR));
            H.push(f.fr(0.86, [0.52, 0.78, 0.6], 1.5, [0.44, 0.58, 0.44], 0.2, HR));
        }
        "afro" => {
            // una palla sfaccettata: il viso resta scoperto
            let g = f.a(-0.3, 0.0, 0.6);
            let (fw, gw) = (f, g);
            let mut p = g.gemma([1.72, 1.8, 1.66], HR);
            p.cut = Some(std::rc::Rc::new(move |L: V3, _: &Hit| gw.l(L)[0] > 0.7 && fw.l(L)[2] < 0.62));
            H.push(p);
            H.push(nuca(-0.6, HR));
        }
        "cresta" => {
            // sei lame a ventaglio, dalla fronte alla nuca
            for i in 0..6 {
                let a = 0.58 - i as f64 * 0.43;
                let su = 1.86 - 0.06 * (i as f64 - 1.5).abs() + if i % 2 == 0 { w * 0.05 } else { 0.0 };
                let q = f.a(-0.08, 0.0, 0.1).gira(rot_y(a));
                H.push(q.fr(0.6, [0.36, 0.26, 0.0], su, [0.2, 0.1, -0.12], 0.05, HR));
            }
        }
        "punte" => {
            for (x, y, z) in [
                (1.0, 0.0, 1.75),
                (0.35, 0.85, 2.0),
                (0.35, -0.85, 2.0),
                (-0.5, 0.0, 2.35),
                (-0.3, 1.7, 1.4),
                (-0.3, -1.7, 1.4),
                (-1.4, 0.85, 1.75),
                (-1.4, -0.85, 1.75),
                (-1.1, 1.6, 0.4),
                (-1.1, -1.6, 0.4),
                (-2.0, 0.0, 0.9),
                (-1.8, 0.7, -0.1),
                (-1.8, -0.7, -0.1),
            ] {
                H.push(ciocca([x * 0.34 - 0.1, y * 0.42, 0.4 + z * 0.22], [x, y, z], 0.5, 0.04, HR));
            }
        }
        "ciuffo" => {
            // un cuneo che si alza e sporge sulla fronte
            H.push(f.fr(0.72, [0.84, 0.86, 0.3], 1.5, [0.86, 0.72, 0.56], 0.22, HR));
            H.push(f.fr(1.5, [0.86, 0.72, 0.56], 1.86, [0.5, 0.52, 0.72], 0.18, HR));
            for sg in [-1.0, 1.0] {
                H.push(f.a(0.14, 0.96 * sg, 0.0).fr(-0.36, [0.14, 0.09, 0.0], 0.52, [0.24, 0.1, 0.0], 0.03, HR));
            }
        }
        "dread" => {
            for i in 0..11 {
                let t = 1.15 + i as f64 * 0.4;
                let (x, y) = (cos(t), sin(t));
                let o = if i % 2 == 0 { w } else { -w } * 0.12;
                H.push(ciocca([x * 0.8 - 0.1, y * 0.9, 0.7], [x * 1.12 - 0.1, y * 1.18, -0.1], 0.2, 0.22, HR));
                H.push(ciocca([x * 1.12 - 0.1, y * 1.18, 0.0], [x * 1.2 + o - 0.22, y * 1.3, -1.5], 0.22, 0.15, HR));
            }
        }
        "codini" => {
            // col cappello partono da sotto il bordo
            let f = if taglio.is_some() { f.a(0.0, 0.0, -0.66) } else { f };
            let ciocca = |a: V3, z: V3, k: f64, kz: f64, p: Pal| asta(f.w(a), f.w(z), k * R, kz * R, p);
            let gem = |x: f64, y: f64, z: f64, r: f64, p: Pal| f.a(x, y, z).gemma([r; 3], p);
            for sg in [-1.0, 1.0] {
                X.push(gem(-0.25, 1.1 * sg, 0.72, 0.28, ROSSO));
                H.push(ciocca([-0.28, 1.2 * sg, 0.76], [-0.45, 1.95 * sg, 0.96 + w * 0.12], 0.24, 0.42, HR));
                H.push(ciocca([-0.42, 1.86 * sg, 1.1 + w * 0.12], [-0.7, 2.3 * sg, -0.7 + w * 0.25], 0.42, 0.08, HR));
            }
        }
        "treccia" => {
            let mut q = [-1.0, 0.0, 0.1];
            for i in 0..7 {
                let n = add(q, vento(i as f64));
                let y = if i % 2 == 0 { 0.1 } else { -0.1 };
                H.push(gem(n[0], y, n[2], 0.42 - 0.02 * i as f64, HR));
                q = n;
            }
            let z = add(q, mul(vento(7.0), 0.7));
            X.push(gem(z[0], 0.0, z[2], 0.28, ROSSO));
            H.push(ciocca(z, add(z, mul(vento(8.0), 1.5)), 0.16, 0.34, HR));
        }
        "chignon" => {
            X.push(f.fr(1.1, [0.42, 0.42, -0.4], 1.34, [0.42, 0.42, -0.4], 0.16, ROSSO));
            H.push(f.a(-0.42, 0.0, 1.72).gemma([0.62, 0.66, 0.54], HR));
        }
        "torre" => {
            for (i, k) in [1.1, 1.16, 1.08, 0.94].into_iter().enumerate() {
                // anelli sovrapposti, ognuno svasato: si leggono come piani
                let z = 0.95 + i as f64 * 0.56;
                H.push(f.fr(z, [k * 0.88, k * 0.88, -0.1], z + 0.56, [k, k, -0.1], 0.36, HR));
            }
            H.push(f.fr(3.19, [0.8, 0.8, -0.1], 3.5, [0.4, 0.4, -0.1], 0.3, HR));
        }
        "corna" => {
            for sg in [-1.0, 1.0] {
                H.push(ciocca([-0.1, 0.5 * sg, 0.8], [-0.1, 1.55 * sg, 1.4], 0.5, 0.42, HR));
                H.push(ciocca([-0.1, 1.46 * sg, 1.2], [0.15, 1.72 * sg, 2.6], 0.42, 0.04, HR));
            }
        }
        "palma" => {
            H.push(f.fr(1.0, [0.3, 0.3, -0.15], 2.1, [0.24, 0.24, -0.15], 0.1, HR));
            X.push(f.fr(1.2, [0.38, 0.38, -0.15], 1.46, [0.38, 0.38, -0.15], 0.14, ROSSO));
            for i in 0..8 {
                let t = i as f64 / 8.0 * TAU + 0.2;
                let m = [-0.15 + cos(t) * 0.85, sin(t) * 0.85, 2.5];
                H.push(ciocca([-0.15, 0.0, 1.95], m, 0.16, 0.3, HR));
                H.push(ciocca(m, [-0.15 + cos(t) * 1.7, sin(t) * 1.7, 1.75 + w * 0.12], 0.3, 0.04, HR));
            }
        }
        "gelato" => {
            // giri di panna sempre più stretti, ognuno girato rispetto a quello sotto
            for (i, k) in [1.16, 0.98, 0.78, 0.56, 0.34].into_iter().enumerate() {
                let q = f.a(-0.1, 0.0, 0.8 + i as f64 * 0.44).gira(rot_x(0.12)).gira(rot_z(i as f64 * 0.4));
                // ogni giro ha la pancia: sotto rientra e resta in ombra
                let g = G_CAPELLI - 1 + i as i32 % 2;
                H.push(q.fr(-0.06, [k * 0.7, k * 0.7, 0.0], 0.2, [k, k, 0.0], 0.3 * k, HR).g(g));
                H.push(q.fr(0.2, [k, k, 0.0], 0.52, [k * 0.6, k * 0.6, 0.0], 0.3 * k, HR).g(g));
            }
            X.push(gem(-0.1, 0.0, 3.12, 0.32, ROSSO));
        }
        "medusa" => {
            for i in 0..9 {
                let t = i as f64 / 9.0 * TAU + 0.35;
                let s = (fase + i as f64 * 1.7).sin();
                let (x, y) = (cos(t), sin(t));
                let su = 0.35 * (i as f64 * 2.1).sin();
                let m = [x * 1.25 - 0.15 - y * s * 0.25, y * 1.25 + x * s * 0.25, 1.5 + su];
                let z = [x * 1.75 - 0.15 + y * s * 0.3, y * 1.75 - x * s * 0.3, 2.1 + su];
                H.push(ciocca([x * 0.6 - 0.15, y * 0.65, 0.9], m, 0.24, 0.22, HR));
                H.push(ciocca(m, z, 0.22, 0.17, HR));
                // il muso, con gli occhi sui lati
                let q = Fm { o: f.p(z[0], z[1], z[2]), ..f }.gira(rot_z(t));
                H.push(q.fr(-0.14, [0.4, 0.28, 0.16], 0.24, [0.28, 0.24, 0.08], 0.12, HR));
                X.push(q.fr(0.02, [0.09, 0.3, 0.24], 0.2, [0.09, 0.3, 0.22], 0.01, YL).g(G_CAPELLI - 1));
            }
        }
        "nido" => {
            for (n, z, k) in [(10, 0.95, 1.05), (11, 1.3, 1.2)] {
                for j in 0..n {
                    let t = (j as f64 + z) / n as f64 * TAU;
                    let q = [-0.15 + cos(t) * k, sin(t) * k, z];
                    let d = [-sin(t) * 0.55, cos(t) * 0.55, if j % 2 == 0 { 0.16 } else { -0.12 }];
                    H.push(ciocca(sub(q, d), add(q, d), 0.17, 0.17, HR));
                }
            }
            // un pulcino e due uova
            let su = w.max(0.0) * 0.14;
            X.push(f.a(-0.05, 0.1, 1.65 + su).gemma([0.52, 0.48, 0.5], YL));
            let t = f.a(0.14, 0.1, 2.25 + su);
            X.push(dl(t.gemma([0.38; 3], YL), t, |L, n| {
                (n[0] > 0.4 && abs(abs(L[1]) - 0.19) < 0.07 && abs(L[2] - 0.06) < 0.12).then_some(NERO)
            }));
            X.push(t.fr(-0.14, [0.18, 0.14, 0.46], 0.04, [0.08, 0.1, 0.4], 0.04, OR));
            for y in [-0.62, 0.78] {
                X.push(f.a(-0.35, y, 1.5).gemma([0.3, 0.3, 0.4], p3(0xe0f4ff, 0xa8d4ec, 0x6090a8)));
            }
        }
        _ => {}
    }
    if tinta == "meta" || tinta == "arcobaleno" {
        let meta = tinta == "meta";
        for p in &mut H {
            let prima = p.dec.take();
            p.dec = Some(std::rc::Rc::new(move |w: V3, h: &Hit| {
                if let Some(q) = prima.as_ref().and_then(|d| d(w, h)) {
                    return Some(q);
                }
                let q = f.l(w);
                if meta {
                    return (q[1] > 0.0).then_some(BIANCO);
                }
                // strisce dall'alto in basso
                const A: [u32; 6] = [0xe04040, 0xf08a28, 0xf4d030, 0x48b848, 0x3878e0, 0x9048c8];
                Some(pal(A[(modp((1.3 - q[2] * 0.8 - q[0] * 0.35) / 2.4, 1.0) * 6.0) as usize % 6]))
            }));
        }
    }
    H.extend(X);
    for mut p in H {
        if p.g.is_none() {
            p.g = Some(G_CAPELLI);
        }
        if let Some(z) = taglio {
            sotto(&mut p, f.ax[2], dot(f.ax[2], f.p(0.0, 0.0, z)));
        }
        P.push(p);
    }
}

/// `b` sopra `a`, coprente `t` (0..1).
fn misto(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |o, s| {
        let (x, y) = ((a >> s & 255) as f64, (b >> s & 255) as f64);
        o | ((x + (y - x) * t) as u32) << s
    })
}
