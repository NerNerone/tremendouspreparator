//! Il pilota, uguale su tutti i mezzi: poche masse a facce piane ([`super::solidi`]), vestite
//! dall'armadietto ([`super::abiti`]). Una posa dà le ossa ([`Posa`]) e [`corpo`] ci costruisce
//! sopra: seduto al volante, in sella (`rider`), solo la testa che spunta, in caduta libera sotto
//! l'UFO, di corsa a piedi («Stile Carletto») e fermo in piedi (armadietto).

use super::abiti::{accessorio, braccio, busto, falde, gamba, scarpa, schienale, testa_con, Dove};
use super::*;

/// La pelle e i capelli di chi non li ha scelti.
pub(crate) const PELLE_DI_SERIE: u32 = 0xe0ac85;
pub(crate) const CAPELLI_DI_SERIE: u32 = 0x3a2a1e;

/// Gruppi delle forme del pilota: la prima persona li riconosce e toglie testa e busto.
pub const G_TESTA: i32 = 61;
pub const G_BUSTO: i32 = 60;

/// Le ossa del pilota; `R` è la mezza larghezza della testa, l'unità di tutte le misure del corpo.
pub(crate) struct Posa {
    pub R: f64,
    pub hip: V3,
    pub sh: V3,
    pub testa: V3,
    /// quanto il viso guarda in giù (radianti)
    pub mento: f64,
    /// anca, ginocchio, caviglia e direzione della punta
    pub gambe: Vec<[V3; 4]>,
    /// spalla, gomito, polso
    pub braccia: Vec<[V3; 3]>,
    pub casco: Option<Pal>,
    /// la quota sopra cui niente deve spuntare
    pub tetto: Option<f64>,
    pub dove: Dove,
    /// sulle proprie gambe: il kilt cade
    pub in_piedi: bool,
}

const LATI: [f64; 2] = [-1.0, 1.0];

/// Il corpo vestito sulla posa `o`; `c` è il colore del mezzo.
pub(crate) fn corpo(P: &mut Vec<Prim>, o: Posa, ab: Abiti, c: u32) {
    if ab.via {
        return;
    }
    for (i, [hp, kn, an, punta]) in o.gambe.iter().copied().enumerate() {
        gamba(P, o.R, [hp, kn, an], ab, c, 70 + i as i32);
        scarpa(P, o.R, [an, punta, kn], ab, c, 74 + i as i32);
    }
    busto(P, &o, ab, c);
    for (i, b) in o.braccia.iter().enumerate() {
        braccio(P, o.R, *b, ab, c, 72 + i as i32);
    }
    let f = Fm::su(o.testa, [sin(o.mento), 0.0, cos(o.mento)]).per(o.R);
    testa_con(P, f, ab, c, o.casco, o.tetto, schienale(&o).1);
    accessorio(P, &o, f, ab, c);
    falde(P, &o, ab, c);
}

/// In sella (o su qualunque cosa si guidi all'aperto): bacino, inclinazione, mani, ginocchia e
/// piedi li dà il mezzo.
pub(crate) fn rider(P: &mut Vec<Prim>, o: Rider) {
    const R: f64 = 3.9;
    let u = [sin(o.lean), 0.0, cos(o.lean)];
    let sh = add(o.hip, mul(u, 10.0));
    let gambe = o.knees.map_or(vec![], |k| {
        [0, 1]
            .map(|i| {
                let hp = add(o.hip, [0.0, 0.62 * R * LATI[i], 0.0]);
                [hp, k[i], add(o.feet[i], [0.0, 0.0, 0.35 * R]), [1.0, 0.0, 0.0]]
            })
            .to_vec()
    });
    let braccia = o.hands.map_or(vec![], |h| {
        [0, 1]
            .map(|i| {
                let s0 = add(sh, [0.0, 1.49 * R * LATI[i], -0.35 * R]);
                // il gomito piega in fuori e in basso quanto avanza dal braccio disteso
                let d = len(sub(h[i], s0)).min(9.5);
                let g = (9.6 * 9.6 - d * d).sqrt() * 0.45;
                [s0, add(mul(add(s0, h[i]), 0.5), [0.0, g * 0.45 * LATI[i], -g * 0.8]), h[i]]
            })
            .to_vec()
    });
    let posa = Posa {
        R,
        hip: o.hip,
        sh,
        testa: add(sh, [(u[0] * 0.8 + 0.1) * R, 0.0, (0.5 + u[2] * 0.65) * R]),
        mento: -0.12 * o.lean,
        gambe,
        braccia,
        casco: Some(o.helm.unwrap_or_else(|| pal(o.c))),
        tetto: o.tetto,
        dove: if o.tetto.is_some() { Dove::Tettoia } else { Dove::Aperto },
        in_piedi: false,
    };
    corpo(P, posa, o.ab, o.c);
}

/// Il pilota che spunta dall'abitacolo solo con testa e spalle (monoposto, razzo, aereo).
pub(crate) fn testa_sola(P: &mut Vec<Prim>, hc: V3, casco: Pal, R: f64, ab: Abiti, c: u32) {
    let sh = add(hc, [-0.15 * R, 0.0, -1.08 * R]);
    let posa = Posa {
        R,
        hip: add(sh, [0.0, 0.0, -0.9 * R]),
        sh,
        testa: hc,
        mento: 0.0,
        gambe: vec![],
        braccia: vec![],
        casco: Some(casco),
        tetto: None,
        dove: Dove::SoloTesta,
        in_piedi: false,
    };
    corpo(P, posa, ab, c);
}

/// Chi spunta da un abitacolo aperto (aereo): testa in `c`, spalle fuori dal bordo e braccia
/// verso i comandi.
pub(crate) fn dal_posto(P: &mut Vec<Prim>, c: V3, R: f64, mani: [V3; 2], casco: Pal, ab: Abiti, col: u32) {
    let sh = add(c, [-0.12 * R, 0.0, -1.03 * R]);
    let braccia = [0, 1].map(|i| {
        let s0 = add(sh, [0.0, 1.4 * R * LATI[i], -0.4 * R]);
        [s0, add(mul(add(s0, mani[i]), 0.5), [0.0, 0.6 * LATI[i], -1.2]), mani[i]]
    });
    let posa = Posa {
        R,
        hip: add(sh, [-0.6, 0.0, -7.5]),
        sh,
        testa: c,
        mento: 0.0,
        gambe: vec![],
        braccia: braccia.to_vec(),
        casco: Some(casco),
        tetto: None,
        dove: Dove::SoloTesta,
        in_piedi: false,
    };
    corpo(P, posa, ab, col);
}

/// Seduto al volante: bacino `hip`, centro del volante `ruota` (davanti, più in alto), a viso
/// scoperto. `tetto` è la quota del tetto.
pub(crate) fn al_volante(P: &mut Vec<Prim>, hip: V3, ruota: V3, tetto: f64, c: u32, ab: Abiti) {
    const R: f64 = 2.9;
    let sh = add(hip, [-1.0, 0.0, 7.0]);
    // volante: corona scura con il piantone verso il cruscotto
    P.push(cy(ruota, 2.3, 0.35, KB).ax(rot_z(PI / 2.0)));
    P.push(tubo(ruota, add(ruota, [3.5, 0.0, -1.6]), 0.45, KB));
    let braccia = LATI.map(|s| {
        let (s0, m) = (add(sh, [0.2, 1.46 * R * s, -0.4 * R]), add(ruota, [-1.6, 1.9 * s, 0.5]));
        [s0, add(mul(add(s0, m), 0.5), [-0.4, 0.7 * s, -1.6]), m]
    });
    let posa = Posa {
        R,
        hip,
        sh,
        testa: add(sh, [0.5, 0.0, 1.02 * R]),
        mento: 0.0,
        gambe: vec![],
        braccia: braccia.to_vec(),
        casco: None,
        tetto: Some(tetto),
        dove: Dove::Chiuso,
        in_piedi: false,
    };
    corpo(P, posa, ab, c);
}

/// L'interno scuro di un abitacolo coi vetri trasparenti: pavimento da `x0` a `x1` alla quota `z`,
/// largo `hw` per lato, cruscotto davanti, schienale dietro il pilota e, se `muro`, la parete di
/// fondo (nei furgoni, dove dietro c'è il cassone).
pub(crate) fn interno(P: &mut Vec<Prim>, x0: f64, x1: f64, z: f64, hw: f64, hip: V3, muro: bool) {
    const INT: Pal = p3(0x5e5a54, 0x3c3832, 0x221f1b);
    P.push(b([(x0 + x1) / 2.0, 0.0, z], [(x1 - x0) / 2.0, hw, 0.4], INT));
    // il cruscotto: basso, più stretto e un po' indietro, sotto il parabrezza (prima sporgeva
    // dal vetro inclinato)
    P.push(b([x1 - 3.2, 0.0, z + 1.2], [1.4, hw * 0.78, 1.0], INT));
    for y in [hip[1], -hip[1]] {
        let f = Fm::su([hip[0] - 3.0, y, hip[2] - 0.6], [-0.1, 0.0, 1.0]);
        P.push(f.fr(0.0, [1.0, 2.7, 0.0], 9.0, [0.7, 2.2, 0.0], 0.6, INT));
    }
    if muro {
        P.push(b([x0 + 0.4, 0.0, z + 6.0], [0.4, hw, 6.0], INT));
    }
}

/// In caduta libera a pancia in giù, braccia e gambe aperte che si agitano; `c` è il centro del
/// busto, `q` la fase dell'animazione (0..1), `col` il colore del mezzo.
pub(crate) fn in_caduta(P: &mut Vec<Prim>, c: V3, q: f64, col: u32, ab: Abiti) {
    const R: f64 = 2.9;
    let (w, w2) = (sin(q * TAU), sin(q * TAU + 1.7));
    let (hip, sh) = (add(c, [-3.7, 0.0, -0.4]), add(c, [3.3, 0.0, 0.4]));
    let braccia = LATI.map(|s| {
        // aperte in avanti e in alto
        let s0 = add(sh, [-0.6, 1.5 * R * s, 0.0]);
        let el = add(s0, [1.2, 3.2 * s, 1.2 + w * 0.8 * s]);
        [s0, el, add(el, [2.6, 1.4 * s, 1.8 - w * 1.2 * s])]
    });
    let gambe = LATI.map(|s| {
        // divaricate indietro, ginocchia piegate
        let hp = add(hip, [0.0, 0.62 * R * s, 0.0]);
        let kn = add(hp, [-3.9, 1.5 * s, 0.2 + w2 * 0.6 * s]);
        let an = add(kn, [-2.6, 0.7 * s, 3.2 - w2 * s]);
        [hp, kn, an, [-0.5, 0.1 * s, 0.9]]
    });
    let posa = Posa {
        R,
        hip,
        sh,
        testa: add(sh, [0.9 * R, 0.0, 0.42 * R]),
        mento: 0.25,
        gambe: gambe.to_vec(),
        braccia: braccia.to_vec(),
        casco: None,
        tetto: None,
        // sopra c'è il disco dell'UFO: il palloncino ci finirebbe dentro
        dove: Dove::Tettoia,
        in_piedi: false,
    };
    corpo(P, posa, ab, col);
}

// Chi sta sulle proprie gambe è grande quanto i mezzi, non quanto i piloti seduti.
const RP: f64 = 5.6;
const OSSO_GAMBA: f64 = 9.4;
const OSSO_BRACCIO: f64 = 6.6;
const BUSTO: f64 = 14.2;

/// Il piede destro negli 8 momenti del passo: caviglia (avanti rispetto al bacino, quota) e punta in su.
/// 0 contatto di tacco, 1 compressione a piede piatto, 2 spinta di punta, 3 volo, 4 tallone verso il
/// sedere, 5 passaggio, 6 ginocchio alto, 7 stende la gamba e la ritira prima di posarla. Da 0 a 2 il punto
/// d'appoggio torna indietro di 11 a fotogramma e la suola resta a terra.
const PASSO: [[f64; 3]; 8] = [
    [10.4, 5.2, 0.2],
    [0.6, 4.6, 0.0],
    [-8.4, 7.0, -0.35],
    [-15.4, 12.6, -1.05],
    [-13.6, 17.0, -1.3],
    [-4.0, 15.4, -0.9],
    [7.4, 15.8, -0.25],
    [14.6, 11.0, 0.25],
];

/// Di corsa a piedi, a scatto pieno (busto in avanti, ginocchia alte, braccia che pompano): `q`
/// 0..1 è il punto del passo. Due passi a giro, ognuno contatto, compressione, spinta e volo.
pub(crate) fn di_corsa(P: &mut Vec<Prim>, q: f64, c: u32, ab: Abiti) {
    // il corpo cede quando il piede è sotto (1/8) e sta più in alto in volo (3/8); il busto si chiude appena
    // dopo la compressione, la testa resta la più ferma
    let onda = |x: f64| cos((q - x) * 2.0 * TAU);
    let su = -1.3 * onda(0.125);
    let lean = 0.36 + 0.05 * onda(0.17);
    let hip = [0.0, 0.0, OSSO_GAMBA * 1.72 + RP * 0.7 + 1.2 + su];
    let sh = add(hip, [sin(lean) * BUSTO, 0.0, cos(lean) * BUSTO]);
    // spalle e bacino girano in versi opposti: avanza la spalla del braccio che va avanti
    let gira = cos(q * TAU + 0.25);
    let gamba = |ph: f64, s: f64| {
        let k = modp(ph, 1.0) * 8.0;
        let (i, t) = (k as usize % 8, k - floor(k));
        let [x, z, g] = [0, 1, 2].map(|j| PASSO[i][j] + (PASSO[(i + 1) % 8][j] - PASSO[i][j]) * t);
        let hp = add(hip, [-0.7 * gira * s, 0.6 * RP * s, 0.0]);
        let an = [x, hp[1], z];
        let kn = ik(hp, an, OSSO_GAMBA, OSSO_GAMBA, [1.0, 0.0, 0.25]);
        [hp, kn, an, [cos(g), 0.0, sin(g)]]
    };
    let osso = |a: V3, t: f64, l: f64| add(a, [sin(t) * l, 0.0, -cos(t) * l]);
    // il braccio va con la gamba dell'altro lato; il gomito si chiude davanti e si apre dietro, in ritardo
    let braccio = |ph: f64, s: f64| {
        let k = 0.95 * cos(ph * TAU + 0.15) - 0.08;
        let s0 = add(sh, [1.0 * gira * s, 1.62 * RP * s, -0.5 * RP]);
        let el = add(osso(s0, k, OSSO_BRACCIO), [0.0, 0.8 * s, 0.0]);
        let piega = 1.35 + 0.3 * cos(ph * TAU - 0.35);
        [s0, el, add(osso(el, k + piega, OSSO_BRACCIO * 0.85), [0.0, -0.8 * s, 0.0])]
    };
    let posa = Posa {
        R: RP,
        hip,
        sh,
        testa: add(sh, [0.45 * RP - 0.3 * onda(0.17), 0.0, 1.05 * RP - 0.45 * su]),
        mento: 0.08 - 0.5 * (lean - 0.36),
        gambe: vec![gamba(q, -1.0), gamba(q + 0.5, 1.0)],
        braccia: vec![braccio(q + 0.5, -1.0), braccio(q, 1.0)],
        casco: None,
        tetto: None,
        dove: Dove::Aperto,
        in_piedi: true,
    };
    corpo(P, posa, ab, c);
    // la polvere sollevata dai piedi
    for i in 0..3 {
        let k = modp(q * 2.0 + i as f64 / 3.0, 1.0);
        P.push(e(
            [-6.0 - k * 14.0, -2.0 + i as f64 * 2.0, 1.0 + sin(k * PI) * 3.0],
            [1.4 + k * 1.5, 1.4 + k * 1.5, 1.0 + k],
            p3(0xe8dcc8, 0xc9b79a, 0x8a7a60),
        ));
    }
}

/// Fermo in piedi, le braccia un po' staccate dal corpo perché si vedano gli abiti; respira
/// (`q` 0..1). Stesse misure di chi corre: l'armadietto passa dall'uno all'altro.
pub(crate) fn in_piedi(P: &mut Vec<Prim>, q: f64, c: u32, ab: Abiti, festa: u64) {
    let piede = 0.82 * RP;
    let hz = 2.0 * OSSO_GAMBA + piede;
    let sh = [0.0, 0.0, hz + BUSTO + sin(q * TAU) * 0.3];
    let gambe = LATI.map(|s| {
        let y = |k: f64| k * RP * s;
        [[0.0, y(0.6), hz], [0.5, y(0.66), hz - OSSO_GAMBA], [0.0, y(0.7), piede], [1.0, 0.16 * s, 0.0]]
    });
    let braccia = LATI.map(|s| {
        let s0 = add(sh, [0.0, 1.62 * RP * s, -0.55 * RP]);
        let l = OSSO_BRACCIO;
        // vittoria: due braccia in alto (1) o una sola che saluta (2)
        if festa == 1 || (festa == 2 && s > 0.0) {
            let w = sin(q * TAU) * 0.22 * s;
            let el = add(s0, [0.6, (0.72 + w * 0.3) * l * s, 0.62 * l]);
            return [s0, el, add(el, [0.4, (0.22 + w) * l * s, 0.98 * l])];
        }
        [s0, add(s0, [-0.5, 0.24 * l * s, -0.97 * l]), add(s0, [1.6, 0.36 * l * s, -1.9 * l])]
    });
    let posa = Posa {
        R: RP,
        hip: [0.0, 0.0, hz],
        sh,
        testa: add(sh, [0.12 * RP, 0.0, 1.12 * RP]),
        mento: 0.0,
        gambe: gambe.to_vec(),
        braccia: braccia.to_vec(),
        casco: None,
        tetto: None,
        dove: Dove::Aperto,
        in_piedi: true,
    };
    corpo(P, posa, ab, c);
}
