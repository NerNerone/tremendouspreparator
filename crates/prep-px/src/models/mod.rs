//! I modelli solidi: le 30 skin e gli oggetti della scena. Porta fedele dei mockup approvati
//! (`models1.js`, `models2.js`, `models3.js`): stesse forme, stessi numeri.
#![allow(
    non_snake_case,
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop,
    clippy::manual_range_contains
)]

use crate::js::modp;
use crate::sol::*;

mod animali;
pub mod pilota;
mod ruote;
mod scena;

/// Un modello: colore della skin, fotogramma (0..8) e variante (1 = senza pilota, dove serve).
pub type Model = fn(u32, u32, u32) -> Vec<Prim>;

/// Le skin che si possono scegliere, nell'ordine della galleria.
pub const SKINS: [&str; 31] = [
    "mono",
    "kart",
    "gabbiano",
    "atos",
    "taxi",
    "furgone",
    "moto",
    "bici",
    "monopattino",
    "trattore",
    "motocarro",
    "spazzaneve",
    "carrello",
    "sedia",
    "vasca",
    "razzo",
    "aereo",
    "ufo",
    "mucca",
    "cavallo",
    "unicorno",
    "patrick",
    "carletto",
    "signorina",
    "drago",
    "tartaruga",
    "lumaca",
    "papera",
    "pesce",
    "pinguino",
    "orsogufo",
];

/// Il nome da mostrare di ogni skin, nello stesso ordine di [`SKINS`].
pub const NAMES: [&str; 31] = [
    "Monoposto",
    "Kart",
    "Ala di gabbiano",
    "Utilitaria",
    "Taxi",
    "Furgone dei panini",
    "Moto",
    "Bici da corsa",
    "Monopattino",
    "Trattore",
    "Motocarro",
    "Spazzaneve",
    "Carrello della spesa",
    "Sedia da ufficio",
    "Vasca da bagno",
    "Razzo",
    "Aereo",
    "UFO",
    "Mucca",
    "Cavallo",
    "Unicorno",
    "Patrick la lepre",
    "Stile Carletto",
    "La Signorina",
    "Drago",
    "Tartaruga",
    "Lumaca",
    "Papera",
    "Pesce",
    "Tux",
    "Orsogufo",
];

/// Fotogrammi al secondo dell'animazione (8 per ciclo): ogni mezzo ha il suo passo, fitto per chi
/// fa passettini o sguscia, lento per chi fa falcate ampie.
pub fn cadence(id: &str) -> f64 {
    match id {
        "signorina" => 30.0,
        "drago" => 15.0,
        "mucca" => 22.0,
        "cavallo" | "unicorno" | "patrick" | "carletto" | "pinguino" => 16.0,
        "orsogufo" => 11.0,
        // l'UFO galleggia piano: un ciclo quasi al secondo
        "ufo" => 9.0,
        _ => 18.0,
    }
}

/// Lunghezza e larghezza di un modello in unità di pista (viste dall'alto), per distanziare i mezzi
/// in gara. Calcolate una volta sola per tutte le skin.
pub fn ingombro(id: &str) -> (f64, f64) {
    static TUTTE: std::sync::OnceLock<Vec<(f64, f64)>> = std::sync::OnceLock::new();
    let t = TUTTE.get_or_init(|| {
        SKINS
            .iter()
            .map(|k| {
                let P = model(k).map(|m| m(0x888888, 0, 0)).unwrap_or_default();
                let sp = crate::sol::render(&P, 0.0, PI / 2.0 - 1e-3, 1.0, crate::sol::Sky::Day);
                // riquadro dei pixel pieni (lo sprite ha un margine attorno; il contorno ne
                // aggiunge uno per lato)
                let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
                for y in 0..sp.h {
                    for x in 0..sp.w {
                        if sp.px[y * sp.w + x] & (1 << 24) != 0 {
                            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                        }
                    }
                }
                if x0 > x1 || y0 > y1 {
                    return (66.0, 30.0);
                }
                (((y1 - y0) as f64 - 1.0).max(8.0), ((x1 - x0) as f64 - 1.0).max(8.0))
            })
            .collect()
    });
    SKINS.iter().position(|k| *k == id).map_or((66.0, 30.0), |i| t[i])
}

/// Il mezzo visto di lato, col muso a destra, in `n` fotogrammi quadrati di `lato` pixel (ARGB,
/// 0 = trasparente): per la barra di avanzamento delle notifiche, dove corre verso destra.
/// Pixel interi ingranditi (niente sfocature), appoggiato in basso al centro.
pub fn di_lato(id: &str, c: u32, n: usize, lato: usize) -> Vec<Vec<u32>> {
    let Some(m) = model(id).or_else(|| model("mono")) else { return vec![] };
    let n = n.max(1);
    let tutti = |s: f64| -> Vec<crate::sol::Sprite> {
        (0..n)
            .map(|k| {
                let f = (k * 8 / n) as u32;
                crate::sol::render(&m(c, f, 0), -PI / 2.0, 8f64.to_radians(), s, crate::sol::Sky::Day)
            })
            .collect()
    };
    // un solo riquadro per tutti i fotogrammi (stessa misura e stesso posto mentre corre), con
    // i fotogrammi centrati come li disegna il motore
    let riquadro = |sps: &[crate::sol::Sprite]| {
        let (mut x0, mut x1, mut y0, mut y1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
        for sp in sps {
            let (cx, cy) = ((sp.w / 2) as i64, sp.h as i64);
            for y in 0..sp.h {
                for x in 0..sp.w {
                    if sp.at(x, y).is_some() {
                        let (u, v) = (x as i64 - cx, y as i64 - cy);
                        (x0, x1, y0, y1) = (x0.min(u), x1.max(u), y0.min(v), y1.max(v));
                    }
                }
            }
        }
        (x0, x1, y0, y1)
    };
    // prima una misura, poi il disegno alla scala che riempie il riquadro con pixel doppi (tutte
    // le skin con pixel della stessa grandezza)
    let (x0, x1, y0, y1) = riquadro(&tutti(0.42));
    if x0 > x1 || y0 > y1 {
        return vec![vec![0; lato * lato]; n];
    }
    let grande = (x1 - x0 + 1).max(y1 - y0 + 1) as f64;
    let sps = tutti((0.42 * (lato as f64 * 0.94 / 2.0) / grande).clamp(0.1, 2.0));
    let (x0, x1, y0, y1) = riquadro(&sps);
    if x0 > x1 || y0 > y1 {
        return vec![vec![0; lato * lato]; n];
    }
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let z = (lato / w.max(h)).max(1);
    let ox = lato.saturating_sub(w * z) / 2;
    let oy = lato.saturating_sub(h * z) - lato.saturating_sub(h * z) / 8;
    sps.iter()
        .map(|sp| {
            let mut out = vec![0u32; lato * lato];
            let (cx, cy) = ((sp.w / 2) as i64, sp.h as i64);
            for y in 0..sp.h {
                for x in 0..sp.w {
                    let Some(p) = sp.at(x, y) else { continue };
                    let (u, v) = ((x as i64 - cx - x0) as usize, (y as i64 - cy - y0) as usize);
                    for dy in 0..z {
                        for dx in 0..z {
                            let (px, py) = (ox + u * z + dx, oy + v * z + dy);
                            if px < lato && py < lato {
                                out[py * lato + px] = 0xff00_0000 | p;
                            }
                        }
                    }
                }
            }
            out
        })
        .collect()
}

/// I fotogrammi quadrati di [`di_lato`] ritagliati attorno al mezzo (un solo riquadro per tutti),
/// in proporzioni tra 1:2 e 2:1: la barra della notifica disegna il mezzo alto sempre uguale e
/// taglia ciò che è più largo del doppio dell'altezza, quindi il vuoto sopra e sotto lo
/// rimpicciolirebbe. Il mezzo resta appoggiato in basso e centrato. Dà larghezza, altezza e
/// fotogrammi; tutto vuoto se lo sono i fotogrammi.
pub fn ritaglia(frames: &[Vec<u32>], lato: usize) -> (usize, usize, Vec<Vec<u32>>) {
    let (mut x0, mut x1, mut y0, mut y1) = (lato, 0, lato, 0);
    for f in frames {
        for (i, p) in f.iter().enumerate().take(lato * lato) {
            if *p != 0 {
                let (x, y) = (i % lato, i / lato);
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    if x0 > x1 || y0 > y1 {
        return (0, 0, vec![]);
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    // lo spazio in più va ai lati (centrato) o sopra (il mezzo resta a terra)
    let (ww, hh) = (w.max(h.div_ceil(2)), h.max(w.div_ceil(2)));
    let (ox, oy) = ((ww - w) / 2, hh - h);
    let out = frames
        .iter()
        .map(|f| {
            let mut o = vec![0u32; ww * hh];
            for y in 0..h {
                for x in 0..w {
                    o[(oy + y) * ww + ox + x] = f[(y0 + y) * lato + x0 + x];
                }
            }
            o
        })
        .collect();
    (ww, hh, out)
}

/// Il nome di una skin (quella di base se sconosciuta).
pub fn name(id: &str) -> &'static str {
    SKINS.iter().position(|k| *k == id).map_or(NAMES[0], |i| NAMES[i])
}

/// Il modello con questo nome, se c'è.
pub fn model(id: &str) -> Option<Model> {
    ruote::get(id).or_else(|| animali::get(id)).or_else(|| scena::get(id))
}

pub(crate) const TY: Pal = p3(0x43464d, 0x22252a, 0x101114);
pub(crate) const RIM: Pal = p3(0xe9edf3, 0xb9c0c8, 0x6d7584);
pub(crate) const RD: Pal = p3(0x5a5f68, 0x3a3f47, 0x26292f);
pub(crate) const KB: Pal = p3(0x454a53, 0x26292f, 0x14161a);
pub(crate) const WT: Pal = p3(0xffffff, 0xe9ecf0, 0xa9b0bb);
pub(crate) const GL: Pal = p3(0xb8d6f2, 0x4a6a92, 0x1f2e46);
/// Vetro trasparente: si vede il pilota dentro.
pub(crate) const GV: Pal = p3(VT | 0xc8e2f8, VT | 0x7a9ac0, VT | 0x4a6a92);
pub(crate) const VIS: Pal = p3(0x7f93b8, 0x2c3756, 0x141a2a);
pub(crate) const SU: Pal = p3(0x5d6884, 0x3a4252, 0x22283a);
pub(crate) const BK: Pal = p3(0x55555e, 0x2a2b30, 0x141518);
pub(crate) const CH: Pal = p3(0xffffff, 0xc9ced6, 0x7d8590);
pub(crate) const HL: Pal = p3(EM | 0xfffbe8, EM | 0xfff3c4, EM | 0xffe08a);
pub(crate) const TL: Pal = p3(EM | 0xff8a80, EM | 0xe53935, EM | 0xa02a26);
pub(crate) const YL: Pal = p3(0xfff08a, 0xffd23a, 0xb8901a);
pub(crate) const OR: Pal = p3(0xffc47a, 0xf28c28, 0xa85a10);
pub(crate) const FL: Pal = p3(EM | 0xfff6b0, EM | 0xffb13b, EM | 0xf4511e);

pub(crate) fn sym(p: V3) -> [V3; 2] {
    [[p[0], -p[1], p[2]], [p[0], p[1], p[2]]]
}

pub(crate) fn hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

/// Angolo delle ruote al fotogramma f.
pub(crate) fn sp8(f: u32) -> f64 {
    f as f64 * PI / 8.0
}

/// Opzioni della ruota.
#[derive(Clone, Copy)]
pub(crate) struct Wo {
    pub rim: Pal,
    pub hub: Pal,
    pub marks: bool,
    pub n: f64,
    pub g: Option<i32>,
}
pub(crate) const WO: Wo = Wo { rim: RIM, hub: RD, marks: true, n: 6.0, g: None };
/// Ruota senza le scritte gialle sulla spalla.
pub(crate) const WN: Wo = Wo { marks: false, ..WO };

/// Il disegno del fianco della ruota: mozzo, razze, scritte.
pub(crate) fn wd(R: f64, hw: f64, spin: f64, o: Wo) -> impl Fn(V3, &Hit) -> Option<Pal> {
    move |L, _| {
        if (L[1].abs() - hw).abs() > 0.06 {
            return None;
        }
        let rr = hypot(L[0], L[2]) / R;
        let m = L[2].atan2(L[0]) + spin;
        if rr < 0.2 {
            return Some(o.hub);
        }
        if rr < 0.62 {
            return Some(if modp(m, TAU / o.n) < 0.36 * 6.0 / o.n { o.rim } else { RD });
        }
        if o.marks && rr > 0.7 && rr < 0.86 {
            return (modp(m, PI) < 0.55).then_some(YL);
        }
        None
    }
}

pub(crate) fn wh(P: &mut Vec<Prim>, c: V3, R: f64, hw: f64, spin: f64, o: Wo) {
    let mut w = cy(c, R, hw, TY).dec(wd(R, hw, spin, o));
    w.g = o.g;
    P.push(w);
}

/// Casco con visiera e striscia bianca.
/// È la testa del pilota (gruppo [`pilota::G_TESTA`]): la prima persona guarda da lì.
pub(crate) fn helm(c: V3, C: Pal, r: f64) -> Prim {
    e(c, [r, r * 0.92, r], C).g(pilota::G_TESTA).dec(move |L, _| {
        if L[0] > r * 0.42 && L[2] > -r * 0.22 && L[2] < r * 0.36 {
            Some(VIS)
        } else {
            (L[2] > r * 0.55 && L[1].abs() < r * 0.28).then_some(WT)
        }
    })
}

/// Il pilota: busto, casco, braccia e gambe (se date).
pub(crate) struct Rider {
    pub hip: V3,
    pub lean: f64,
    pub c: u32,
    pub helm: Option<Pal>,
    pub suit: Option<Pal>,
    pub hands: Option<[V3; 2]>,
    pub knees: Option<[V3; 2]>,
    pub feet: [V3; 2],
}
impl Default for Rider {
    fn default() -> Self {
        Rider { hip: [0.0; 3], lean: 0.3, c: 0, helm: None, suit: None, hands: None, knees: None, feet: [[0.0; 3]; 2] }
    }
}

pub(crate) fn rider(P: &mut Vec<Prim>, o: Rider) {
    let lean = o.lean;
    let hip = o.hip;
    let sh = add(hip, [lean.sin() * 10.0, 0.0, lean.cos() * 10.0]);
    let suit = o.suit.unwrap_or(SU);
    P.push(cap(hip, sh, 3.2, suit).g(pilota::G_BUSTO));
    P.push(helm(add(sh, [lean.sin() * 4.6 + 0.6, 0.0, lean.cos() * 4.6]), o.helm.unwrap_or_else(|| pal(o.c)), 3.6));
    if let Some(hands) = o.hands {
        for (i, hd) in hands.into_iter().enumerate() {
            let sg = if i > 0 { 1.0 } else { -1.0 };
            let s0 = add(sh, [0.0, 3.0 * sg, -0.5]);
            P.push(cap(s0, hd, 1.3, suit));
            P.push(e(hd, [1.3, 1.3, 1.3], BK));
        }
    }
    if let Some(knees) = o.knees {
        for (i, kn) in knees.into_iter().enumerate() {
            let sg = if i > 0 { 1.0 } else { -1.0 };
            let hp = add(hip, [0.0, 3.6 * sg, 0.0]);
            let ft = o.feet[i];
            P.push(cap(hp, kn, 2.0, suit));
            P.push(cap(kn, ft, 1.7, suit));
            P.push(e(add(ft, [0.6, 0.0, 0.0]), [2.1, 1.5, 1.2], BK));
        }
    }
}

/// Ginocchio (o gomito) di un arto a due ossa lunghe `l1` e `l2` che va da `b` a `e`, piegato
/// verso `pole`: le ossa non si allungano mai, se il piede è troppo lontano l'arto si stende.
pub(crate) fn ik(b: V3, e: V3, l1: f64, l2: f64, pole: V3) -> V3 {
    let v = sub(e, b);
    let d = len(v).clamp(0.01, l1 + l2 - 0.01);
    let dir = mul(v, 1.0 / len(v).max(0.01));
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let p = sub(pole, mul(dir, dot(pole, dir)));
    let pl = len(p);
    let p = if pl > 1e-6 { mul(p, 1.0 / pl) } else { [0.0, 0.0, 1.0] };
    add(add(b, mul(dir, a)), mul(p, h))
}

/// Passo di un piede (fase 0..1): appoggiato e trascinato indietro per `st` del giro, poi alzato
/// ad arco e riportato avanti. Ritorna (avanti, su).
pub(crate) fn passo(ph: f64, st: f64, lungo: f64, alto: f64) -> (f64, f64) {
    let p = modp(ph, 1.0);
    if p < st {
        (lungo * (0.5 - p / st), 0.0)
    } else {
        let t = (p - st) / (1.0 - st);
        let s = t * t * (3.0 - 2.0 * t);
        (lungo * (s - 0.5), alto * (PI * t).sin())
    }
}

/// Colore → tre toni scuriti (es. le linee sul fianco).
pub(crate) fn sh3(C: u32, a: f64, b: f64, c: f64) -> Pal {
    p3(shade(C, a), shade(C, b), shade(C, c))
}

// —— come Math.* dei mockup ——
pub(crate) fn abs(x: f64) -> f64 {
    x.abs()
}
pub(crate) fn floor(x: f64) -> f64 {
    x.floor()
}
pub(crate) fn sin(x: f64) -> f64 {
    x.sin()
}
pub(crate) fn cos(x: f64) -> f64 {
    x.cos()
}
pub(crate) fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
pub(crate) fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
pub(crate) fn max(a: f64, b: f64) -> f64 {
    a.max(b)
}
pub(crate) fn min(a: f64, b: f64) -> f64 {
    a.min(b)
}
/// `Math.floor(x) & 1` vero.
pub(crate) fn odd(x: f64) -> bool {
    crate::js::to_i32(x.floor()) & 1 != 0
}
