//! Il pit stop: la sosta di chi è in pausa, costruita attorno al mezzo. Entrata breve (la piazzola
//! si accende, gli attrezzi piovono e rimbalzano, il mezzo va sui martinetti), poi un ciclo calmo
//! che può durare un'ora, poi la ripartenza (semaforo verde, attrezzi che volano via, partenza a
//! tutta). Le ruote trovano meccanici e gomme, gli animali la stalla col loro cibo preferito, chi
//! striscia o galleggia la vasca con la schiuma, chi vola la piazzola coi fari e la manichetta.
//!
//! Tutto dipende solo dai secondi di sosta, da quelli dalla ripartenza e dal seme.

mod tela;
mod vista;

use crate::draw::{sgombra, skin_item, Item, SkinOpt};
use crate::models::abiti::IN_PIEDI;
use crate::scene::{Camera, World};
use crate::sol::V3;
use std::f64::consts::TAU;
use tela::{caso, fra, Tela, P2};
use vista::{Famiglia, Vista};

/// Quanto dura la ripartenza, in secondi: dopo, la scena è vuota.
pub const RIPARTE: f64 = 1.8;

/// Il mezzo fermo, disegnato con gli stessi valori dati a [`SkinOpt`].
#[derive(Clone, Debug, Default)]
pub struct Fermo {
    pub skin: &'static str,
    pub i: u32,
    pub v: u64,
    pub s: Option<f64>,
    pub big: bool,
    pub fr: Option<u32>,
    pub yaw: f64,
    /// il posto ai box, anche mentre il mezzo riparte
    pub x: f64,
    pub y: f64,
    /// direzione di marcia
    pub h: f64,
    /// colore del mezzo
    pub c: u32,
    /// sfasa le animazioni
    pub seed: u32,
}

/// Una sosta ai box.
#[derive(Clone, Debug, Default)]
pub struct Sosta {
    pub car: Fermo,
    /// secondi dall'inizio della sosta
    pub da: f64,
    /// secondi dalla ripartenza (`da` continua a crescere), o niente se è ancora fermo
    pub via: Option<f64>,
}

/// Come disegnare il mezzo in sosta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mezzo {
    /// quanto è dentro il box: 0 sulla sua corsia, 1 al suo posto
    pub dentro: f64,
    /// alzata da terra (i martinetti, il saltello della ripartenza), in unità di pista
    pub z: f64,
    /// da mettere in [`SkinOpt::fr`]: niente andatura di corsa. `None` appena riparte
    pub fr: Option<u32>,
    /// `v` degli abiti con la posa da fermo
    pub v: u64,
}

fn morbido(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Dove e come sta il mezzo: `v` sono i suoi abiti.
pub fn sosta_mezzo(skin: &str, v: u64, da: f64, via: Option<f64>) -> Mezzo {
    let b = scheda(skin);
    let da = da.max(0.0);
    // i martinetti salgono in tre pompate; alla ripartenza il mezzo ricade e molleggia
    let su = [0.75, 1.0, 1.25].iter().map(|k| morbido((da - k) / 0.14)).sum::<f64>() / 3.0;
    let mut z = if b.cric { 4.5 * su } else { 0.0 };
    if let Some(w) = via {
        let w = w.max(0.0);
        z = if w < 0.12 { z * (1.0 - (w / 0.12).powi(2)) } else { 0.0 };
        if w > 0.12 && w < 0.3 {
            z = (((w - 0.12) / 0.18) * std::f64::consts::PI).sin() * 2.0;
        }
    }
    let dentro = match via {
        Some(w) => 1.0 - morbido((w - 0.35) / 1.1),
        None => 1.0 - (1.0 - (da / 0.55).min(1.0)).powi(3),
    };
    // appena il muso si muove tornano le zampe e le ruote di sempre
    if via.is_some_and(|w| w >= 0.35) || (via.is_none() && da < 0.4) {
        return Mezzo { dentro, z, fr: None, v };
    }
    let fr = if b.passo == 0.0 { 0 } else { ((da * b.passo).floor() as i64).rem_euclid(8) as u32 };
    Mezzo { dentro, z, fr: Some(fr), v: v | IN_PIEDI }
}

/// Il suolo della piazzola.
#[derive(Clone, Copy, PartialEq)]
enum Suolo {
    Asfalto,
    Paglia,
    Acqua,
    Tonda,
}
/// Il lavoro che si vede e si ripete.
#[derive(Clone, Copy, PartialEq)]
enum Cura {
    /// pistola ad aria e scintille alla ruota
    Pistola,
    /// si pompa: soffi d'aria
    Pompa,
    /// cavo e fulmini di ricarica
    Ricarica,
    /// tazzina che fuma
    Caffe,
    /// spugna e schiuma
    Schiuma,
    /// spazzola, briciole e cuori
    Coccole,
    /// ferro battuto e cuori
    Ferri,
    /// manichetta dalla torre
    Manica,
}

type Pezzo = (&'static str, u64);
/// Che cosa aspetta un mezzo ai box.
struct Scheda {
    suolo: Suolo,
    cura: Cura,
    /// la stazione alta, dietro a sinistra
    torre: Pezzo,
    /// davanti al muso
    muso: Pezzo,
    /// in più, accanto alla coda dalla parte di chi guarda
    lato: Option<Pezzo>,
    /// le pose dei due aiutanti: vicino e lontano
    aiuto: [u64; 2],
    cric: bool,
    /// fotogrammi al secondo del mezzo fermo (0 = immobile)
    passo: f64,
}

fn scheda(id: &str) -> Scheda {
    use Cura::*;
    use Suolo::*;
    let r = |cura, torre, muso, lato, aiuto, cric| Scheda {
        suolo: Asfalto,
        cura,
        torre,
        muso,
        lato,
        aiuto,
        cric,
        passo: 0.0,
    };
    let z = |cura, torre, muso, lato, aiuto| Scheda {
        suolo: Paglia,
        cura,
        torre,
        muso,
        lato,
        aiuto,
        cric: false,
        passo: 3.0,
    };
    let q = |torre, muso, lato, aiuto| Scheda {
        suolo: Acqua,
        cura: Schiuma,
        torre,
        muso,
        lato,
        aiuto,
        cric: false,
        passo: 3.5,
    };
    let l = |torre, muso, lato, aiuto, passo| Scheda {
        suolo: Tonda,
        cura: Manica,
        torre,
        muso,
        lato,
        aiuto,
        cric: false,
        passo,
    };
    const POMPA: Pezzo = ("torre", 0);
    const GOMME: Pezzo = ("gomme", 0);
    const FERRI: Pezzo = ("cassetta", 0);
    const SECCHIO: Pezzo = ("secchio", 0);
    const FIENO: Pezzo = ("fieno", 0);
    let cibo = |v| ("cibo", v);
    match id {
        "mono" | "kart" | "gabbiano" => r(Pistola, FERRI, GOMME, None, [0, 0], true),
        "bici" => r(Pompa, FERRI, ("gomma", 0), None, [2, 1], false),
        "monopattino" => r(Ricarica, ("torre", 1), FERRI, None, [0, 1], false),
        "carrello" => r(Pistola, FERRI, SECCHIO, None, [0, 1], false),
        "sedia" => r(Caffe, ("torre", 2), FERRI, None, [0, 5], false),
        "trattore" | "spazzaneve" => r(Pistola, POMPA, FERRI, None, [0, 2], true),
        "moto" => r(Pistola, POMPA, GOMME, None, [0, 1], false),
        "vasca" => Scheda { passo: 0.0, ..q(("torre", 3), SECCHIO, None, [1, 5]) },
        "lumaca" => q(("cassetta", 0), cibo(1), Some(SECCHIO), [1, 1]),
        "papera" => q(("torre", 3), cibo(3), Some(SECCHIO), [6, 1]),
        "pinguino" => q(("torre", 3), ("secchio", 1), Some(SECCHIO), [6, 5]),
        "razzo" => l(("torre", 5), FERRI, None, [0, 1], 6.0),
        "aereo" => l(POMPA, GOMME, None, [0, 1], 0.0),
        "ufo" => l(("torre", 1), FERRI, None, [8, 9], 9.0),
        "pesce" => l(("torre", 4), SECCHIO, None, [1, 5], 5.0),
        "mucca" => z(Coccole, FIENO, SECCHIO, None, [1, 5]),
        "cavallo" | "unicorno" => z(Ferri, ("incudine", 0), FIENO, None, [6, 4]),
        "patrick" => z(Coccole, FIENO, cibo(0), Some(SECCHIO), [1, 5]),
        "carletto" => z(Coccole, ("panca", 0), SECCHIO, None, [6, 5]),
        "signorina" => z(Coccole, ("panca", 0), cibo(4), None, [6, 5]),
        "drago" => z(Coccole, FIENO, cibo(2), Some(SECCHIO), [1, 5]),
        "tartaruga" => z(Coccole, FIENO, cibo(1), Some(SECCHIO), [1, 1]),
        "orsogufo" => z(Coccole, FIENO, ("secchio", 2), Some(SECCHIO), [1, 5]),
        _ => r(Pistola, POMPA, GOMME, None, [0, 0], true),
    }
}

/// Un attrezzo che piove dal cielo all'istante `k`, rimbalza e, alla ripartenza, schizza via:
/// (quota, quanto è andato in fuori, è appena caduto 0..1).
fn arriva(da: f64, via: Option<f64>, k: f64) -> Option<(f64, f64, f64)> {
    if let Some(w) = via {
        let w = w - 0.1 - k * 0.12;
        if w > 0.0 {
            let u = w / 0.62;
            return (u < 1.0).then_some(((u * (1.0 - u) * 4.0) * 26.0, u * 44.0, 1.0));
        }
    }
    let u = (da - k) / 0.26;
    match u {
        u if u < 0.0 => None,
        u if u < 1.0 => Some((74.0 * (1.0 - u * u), 0.0, 0.0)),
        u if u < 1.7 => {
            let b = (u - 1.0) / 0.7;
            Some((b * (1.0 - b) * 30.0, 0.0, b))
        }
        u if u < 2.1 => {
            let b = (u - 1.7) / 0.4;
            Some((b * (1.0 - b) * 9.0, 0.0, 1.0))
        }
        _ => Some((0.0, 0.0, 1.0)),
    }
}
/// Un aiutante arriva di corsa da fuori, saltellando, e se ne va allo stesso modo dopo il via:
/// (quota, distanza dal suo posto, sta lavorando).
fn accorre(da: f64, via: Option<f64>, k: f64) -> Option<(f64, f64, bool)> {
    let passo = |u: f64| (u * TAU * 1.5).sin().abs() * 4.0 * (1.0 - (2.0 * u - 1.0).abs().powi(4));
    if let Some(w) = via.filter(|w| *w > 0.0) {
        let u = (w - 1.15) / 0.5;
        return match u {
            // un balzo indietro, poi saluta
            u if u < 0.0 => {
                let b = (w / 0.3).min(1.0);
                Some((b * (1.0 - b) * 26.0, b * 9.0, false))
            }
            u if u < 1.0 => Some((passo(u), 9.0 + u * 60.0, false)),
            _ => None,
        };
    }
    let u = (da - k) / 0.5;
    match u {
        u if u < 0.0 => None,
        u if u < 1.0 => Some((passo(u), (1.0 - u) * 60.0, false)),
        _ => Some((0.0, 0.0, true)),
    }
}

/// Quanto ci si può allargare verso la pista dal centro del box (che sta a 20 dal bordo).
const CORDOLO: f64 = 15.0;
const ASFALTO: [u32; 6] = [0x343843, 0x3f4450, 0xf4f6fa, 0xffcf1a, 0x17171c, 0xe03a34];
const PAGLIA: [u32; 5] = [0xa8742a, 0xd2a040, 0xf0cc68, 0xfff0a8, 0x7a4e1c];
const ACQUA: [u32; 5] = [0x1e78c8, 0x38a8ec, 0x8cdcff, 0xffffff, 0x1558a0];
const TONDA: [u32; 6] = [0x2c313d, 0x3a404e, 0xf4f6fa, 0xffcf1a, 0x4affc0, 0x9affea];
const BORDO: u32 = 0x14161e;
const FUMO: [u32; 4] = [0x5a6072, 0x8f97a8, 0xc6ccd8, 0xf4f6fa];
const POLVERE: [u32; 5] = [0x6a3c1c, 0xb07c48, 0xe2b880, 0xfff0d0, 0x3c2412];
const SPRUZZO: [u32; 4] = [0x1e78c8, 0x4ab8f4, 0xa8e6ff, 0xffffff];
const SPINTA: [u32; 4] = [0x1a8f9c, 0x38d8c8, 0xa8fff0, 0xffffff];
const FERRO: [u32; 4] = [0xd8541c, 0xff9a26, 0xffdc5a, 0xffffff];
const CUORE: [u32; 3] = [0xe0304c, 0xff6a80, 0xffd0d8];

/// La scena attorno al mezzo in sosta, da aggiungere alle altre cose in profondità (prima di
/// [`crate::draw::draw_all`], dopo [`crate::draw::prop_items`]: dove c'è il box il guardrail si
/// apre). Il mezzo si disegna come dice [`sosta_mezzo`].
pub fn sosta(c: &Camera, w: &World, s: &Sosta, out: &mut Vec<Item>) {
    if s.da < 0.0 || s.via.is_some_and(|w| w >= RIPARTE) {
        return;
    }
    sgombra(w, out, s.car.x, s.car.y, s.car.h, 56.0, 24.0);
    let lato = w.t.query(s.car.x, s.car.y).map_or(0.0, |(d, qs)| -(d * (w.t.at(qs).h - s.car.h).cos()).signum());
    sosta_lato(c, lato, s, out);
}

/// Come [`sosta`], per chi sa già da che parte è la strada: `lato` 1 = a sinistra del mezzo, -1 = a
/// destra, 0 = da nessuna parte. Non toglie niente da `out`.
pub fn sosta_lato(c: &Camera, lato: f64, s: &Sosta, out: &mut Vec<Item>) {
    let via = s.via.map(|w| w.max(0.0));
    if s.da < 0.0 || via.is_some_and(|w| w >= RIPARTE) {
        return;
    }
    let car = Fermo { fr: Some(0), ..s.car.clone() };
    let Some(v) = Vista::new(c, &car) else { return };
    let b = scheda(car.skin);
    let da = s.da;
    let a = v.a;
    let vic = v.vicino;
    // il posto di ogni cosa: x avanti, y verso chi guarda (negativa = dietro il mezzo)
    let (coda, muso, largo) = (a.retro.max(-34.0), a.muso.min(34.0), a.largo.min(12.0));
    // dalla parte della pista (1 = quella vicina, -1 = quella dietro) non si va oltre il cordolo
    let strada = lato * vic;
    let q = |x: f64, y: f64| -> V3 {
        let y = if y * strada > CORDOLO { CORDOLO * strada } else { y };
        [x, y * vic, 0.0]
    };
    suolo(&v, &b, da, via, [coda, muso, largo], out);
    // (la panca è lunga: sta più indietro, che si veda)
    let torre_p = q(coda - if b.torre.0 == "panca" { 34.0 } else { 13.0 }, -8.0);
    let muso_p = q(muso + 12.0, if strada < 0.0 { -6.0 } else { 1.0 });
    let lato_p = q(coda - 9.0, largo + 2.0);
    let sem_p = q(muso + 13.0, -largo - 9.0);
    // l'aiutante vicino sta dietro la ruota di coda, quello lontano oltre il muso
    let uno_p = q(coda * 0.55 - 9.0, largo + 9.0);
    // (se dietro c'è la pista sta sul prato davanti: ripartendo il mezzo gli passerebbe addosso)
    let due_p = if strada < 0.0 { q(muso + 21.0, largo + 5.0) } else { q(muso * 0.5 + 6.0, -largo - 13.0) };

    let pezzo = |id: &'static str, vv: u64, p: V3, k: f64, yaw: f64, fr: u32, out: &mut Vec<Item>| {
        let Some((z, via_, caduto)) = arriva(da, via, k) else { return };
        // chi schizza via va in fuori dal centro
        let l = p[0].hypot(p[1]).max(1.0);
        let p = [p[0] + p[0] / l * via_, p[1] + p[1] / l * via_, 0.0];
        posa(&v, id, vv, p, z, yaw, fr, out);
        // la botta a terra: due riccioli di polvere
        if caduto > 0.0 && caduto < 1.0 && v.fine() {
            let mut te = v.tela(&[p], 16.0);
            for sg in [-1.0, 1.0] {
                let o = v.p(p[0] + sg * (4.0 + 7.0 * caduto), p[1], 1.0 + 2.0 * caduto);
                te.pieno = 1.0 - (caduto - 0.5).max(0.0) * 1.6;
                te.disco(o, (2.6 - caduto) * v.s, 3);
                te.disco((o.0, o.1 - 1.0), (1.6 - caduto) * v.s, 4);
            }
            te.chiudi(v.sopra() - 6.0, &FUMO, Some(BORDO), 0, out);
        }
    };
    let giro = |x: f64| (x.floor() as i64).rem_euclid(8) as u32;
    let guarda = |p: V3| (-p[1]).atan2(-p[0]);
    let verso_camera = v.verso_occhio();
    // la torre e il semaforo guardano chi guarda
    pezzo(
        b.torre.0,
        b.torre.1,
        torre_p,
        0.3,
        if b.torre.0 == "panca" { 0.35 * vic } else { verso_camera },
        giro(da * 3.0),
        out,
    );
    pezzo(b.muso.0, b.muso.1, muso_p, 0.5, 0.5 * vic, 0, out);
    if let Some(l) = b.lato {
        pezzo(l.0, l.1, lato_p, 0.62, 0.0, 0, out);
    }
    pezzo("semaforo", via.is_some() as u64, sem_p, 0.4, verso_camera, 0, out);
    if b.cric {
        // il cric resta sotto la coda e pompa col mezzo
        if let Some((z, f, _)) = arriva(da, via, 0.35) {
            let su = sosta_mezzo(car.skin, 0, da, via).z / 4.5;
            posa(&v, "cric", 0, [coda - 3.0 - f, 0.0, 0.0], z, 0.0, (su * 7.0).round().clamp(0.0, 7.0) as u32, out);
        }
    }
    if via.is_none() || via.is_some_and(|w| w < 0.1) {
        if let Some((z, _, _)) = arriva(da, None, 0.4) {
            insegna(&v, [sem_p[0], sem_p[1], z], out);
        }
    }
    // gli aiutanti: lavorano a turni, con una pausa per guardarsi intorno
    for (n, (p, posa_)) in [(uno_p, b.aiuto[0]), (due_p, b.aiuto[1])].into_iter().enumerate() {
        // da lontano ne basta uno
        if n == 1 && v.lontano() {
            continue;
        }
        let Some((z, f, lavora)) = accorre(da, via, 0.35 + n as f64 * 0.2) else { continue };
        let l = p[0].hypot(p[1]).max(1.0);
        // si arriva e si va via dal prato; chi sta dalla parte della pista corre lungo il cordolo
        let r = if p[1] * vic * strada > 0.0 {
            [p[0] + p[0].signum() * f, p[1], 0.0]
        } else {
            [p[0] + p[0] / l * f * 0.3, p[1] + p[1] / l * f, 0.0]
        };
        let (po, fr) = if lavora {
            (posa_, giro(turno(da, n).unwrap_or(0.0) * 7.0))
        } else {
            ((posa_ & 8) | 3, giro((da + n as f64 * 0.3) * 10.0))
        };
        // chi saluta è girato verso chi guarda, chi lavora verso il mezzo
        let y = if lavora { guarda([p[0] * if n == 0 { 0.35 } else { 0.2 }, p[1], 0.0]) } else { verso_camera };
        posa(&v, "meccanico", po, r, z, y, fr, out);
    }
    if via.is_none() && da > 1.1 && !v.lontano() {
        cura(&v, &b, da, [torre_p, muso_p, uno_p, due_p], [coda, muso, largo], out);
    }
    // la frenata d'arrivo: quattro sbuffi sotto la coda
    if (0.15..1.2).contains(&da) && via.is_none() {
        let (pal, bordo) = nuvola(v.fam);
        let mut te = v.tela(&[[coda - 20.0, -largo, 0.0], [coda - 20.0, largo, 20.0], [coda + 12.0, 0.0, 0.0]], 12.0);
        for i in 0..4i64 {
            let e = (da - 0.2 - i as f64 * 0.09) / 0.7;
            if (0.0..1.0).contains(&e) {
                let y = if i % 2 == 0 { largo } else { -largo } * 0.8;
                let p = v.p(coda + 6.0 - e.sqrt() * 16.0 - i as f64 * 2.0, y, 3.0 + e * 7.0);
                sbuffo(&mut te, p, (3.0 + e.sqrt() * 6.0) * v.s, e, i + 3);
            }
        }
        te.chiudi(v.dietro(coda), pal, Some(bordo), 0, out);
    }
    if let Some(w) = via {
        partenza(&v, w, [coda, muso, largo], out);
    }
}

/// Un modello posato attorno al mezzo, alla scala con cui il mezzo è disegnato.
#[allow(clippy::too_many_arguments)]
fn posa(v: &Vista, id: &'static str, vv: u64, p: V3, z: f64, yaw: f64, fr: u32, out: &mut Vec<Item>) {
    let (ch, sh) = v.verso();
    let (x, y) = (v.car.x + ch * p[0] - sh * p[1], v.car.y + sh * p[0] + ch * p[1]);
    let o = SkinOpt {
        skin: id,
        c: v.car.c,
        v: vv,
        s: Some(v.s),
        fr: Some(fr),
        at: Some(v.p(p[0], p[1], z)),
        gat: Some(v.p(p[0], p[1], 0.0)),
        ..Default::default()
    };
    out.extend(skin_item(v.c, x, y, z, sh.atan2(ch) + yaw, o));
}

/// Quanto dura il turno di lavoro in corso, o niente se l'aiutante riposa.
fn turno(da: f64, n: usize) -> Option<f64> {
    let q = da * 0.3 + n as f64 * 0.5;
    let u = fra(q);
    (u < 0.62).then_some(u / 0.3)
}

/// La piazzola: si disegna dalla coda al muso, poi resta. Alla ripartenza si richiude.
fn suolo(v: &Vista, b: &Scheda, da: f64, via: Option<f64>, [coda, muso, largo]: [f64; 3], out: &mut Vec<Item>) {
    let s = v.s;
    let u = morbido(da / 0.45);
    let via = via.map_or(1.0, |w| 1.0 - morbido((w - 0.9) / 0.7));
    if u * via <= 0.02 {
        return;
    }
    let (x0, x1, l) = (coda - 14.0, muso + 15.0, largo + 8.0);
    let mut te = v.tela(&[[x0, -l, 0.0], [x0, l, 0.0], [x1, -l, 0.0], [x1, l, 0.0]], 8.0);
    te.fondi = false;
    te.pieno = via;
    let cx = (x0 + x1) / 2.0;
    let (rx, ry) = ((x1 - x0) / 2.0 * u, l * u);
    let anello = |m: f64, irr: f64| -> Vec<(f64, f64)> {
        (0..40)
            .map(|i| {
                let an = i as f64 / 40.0 * TAU;
                let k = m * (1.0 + irr * (caso(i, 3, v.car.seed as i64) - 0.5));
                v.p(cx + an.cos() * rx * k, an.sin() * ry * k, 0.0)
            })
            .collect()
    };
    match b.suolo {
        Suolo::Asfalto => {
            let xf = x0 + (x1 - x0) * u;
            let quad = |a: f64, b: f64, m: f64| [v.p(a, -m, 0.0), v.p(b, -m, 0.0), v.p(b, m, 0.0), v.p(a, m, 0.0)];
            te.poli(&quad(x0, xf, l), 1);
            // riga di fermata gialla e nera al muso, strisce bianche ai lati
            for (y, k) in [(-l + 1.6, 3), (l - 1.6, 3)] {
                te.tratto(v.p(x0, y, 0.0), v.p(xf, y, 0.0), 1.0 * s, 1.0 * s, k);
            }
            te.tratto(v.p(x0 + 1.0, -l + 1.6, 0.0), v.p(x0 + 1.0, l - 1.6, 0.0), 0.9 * s, 0.9 * s, 3);
            if u >= 1.0 {
                let n = 8;
                for i in 0..n {
                    let y = |k: f64| -l + k / n as f64 * 2.0 * l;
                    let k = if i % 2 == 0 { 4 } else { 5 };
                    let (y0, y1) = (y(i as f64), y(i as f64 + 1.0));
                    te.poli(&[v.p(x1 - 5.0, y0, 0.0), v.p(x1, y0, 0.0), v.p(x1, y1, 0.0), v.p(x1 - 5.0, y1, 0.0)], k);
                }
            }
            te.chiudi(v.dietro(0.0) + 40.0, &ASFALTO, Some(BORDO), 0, out);
        }
        Suolo::Paglia => {
            te.poli(&anello(1.0, 0.12), 1);
            te.poli(&anello(0.93, 0.1), 2);
            // fili di paglia, anche fuori dal bordo
            for i in 0..70i64 {
                let (r, an) = (caso(i, 1, 5).sqrt() * 1.06 * u, caso(i, 2, 5) * TAU);
                let (x, y) = (cx + an.cos() * r * (x1 - x0) / 2.0, an.sin() * r * l);
                let g = caso(i, 3, 5) * TAU;
                let k = [3, 4, 1, 3, 5][i as usize % 5];
                te.tratto(v.p(x, y, 0.0), v.p(x + g.cos() * 6.0, y + g.sin() * 6.0, 0.3), 0.3, 0.3, k);
            }
            te.chiudi(v.dietro(0.0) + 40.0, &PAGLIA, Some(0x3e2408), 0, out);
        }
        Suolo::Acqua => {
            te.poli(&anello(1.0, 0.1), 4);
            te.poli(&anello(0.94, 0.1), 1);
            te.poli(&anello(0.8, 0.12), 2);
            // cerchi lenti che si allargano
            for i in 0..3 {
                let ph = fra(da * 0.3 + i as f64 / 3.0);
                let r = 0.35 + ph * 0.55;
                let k = if ph < 0.75 { 3 } else { 1 };
                cerchio(&mut te, v, [cx, 0.0, 0.0], [rx * r, 0.0, 0.0], [0.0, ry * r, 0.0], 0.5, 0.0, TAU, k);
            }
            // luccichii
            for i in 0..5i64 {
                let ph = fra(da * 0.45 + i as f64 * 0.21);
                if ph < 0.5 {
                    let an = caso(i, (da * 0.45 + i as f64 * 0.21).floor() as i64, 8) * TAU;
                    let p = v.p(cx + an.cos() * rx * 0.86, an.sin() * ry * 0.86, 0.0);
                    te.tratto((p.0 - 2.0 * s, p.1), (p.0 + 2.0 * s, p.1), 0.3, 0.3, 4);
                }
            }
            te.chiudi(v.dietro(0.0) + 40.0, &ACQUA, Some(0x0c2a50), 0, out);
        }
        Suolo::Tonda => {
            te.poli(&anello(1.0, 0.0), 1);
            te.poli(&anello(0.9, 0.0), 4);
            te.poli(&anello(0.8, 0.0), 2);
            // i fari a terra si rincorrono piano; dai quattro angoli salgono i fasci
            let n = 10;
            for i in 0..n {
                let an = i as f64 / n as f64 * TAU;
                let acc = (i as i64 - (da * 4.0).floor() as i64).rem_euclid(n as i64) < 3;
                let p = v.p(cx + an.cos() * rx * 0.95, an.sin() * ry * 0.95, 0.0);
                te.ovale(p, 1.9 * s, 1.2 * s, if acc { 6 } else { 5 });
            }
            te.chiudi(v.dietro(0.0) + 40.0, &TONDA, Some(BORDO), 0, out);
            if u >= 1.0 && !v.lontano() {
                fasci(v, da, via, [cx, rx, ry], out);
            }
        }
    }
}

/// Coni di luce a retino che oscillano piano dai bordi della piazzola.
fn fasci(v: &Vista, da: f64, via: f64, [cx, rx, ry]: [f64; 3], out: &mut Vec<Item>) {
    for (i, (sx, sy)) in [(-0.68, -0.68), (0.68, -0.68)].into_iter().enumerate() {
        let p = [cx + sx * rx * 0.96, sy * ry * 0.96 * v.vicino, 0.0];
        let al = 58.0;
        let sw = (da * 0.8 + i as f64 * 2.4).sin() * 9.0;
        let mut te = v.tela(&[p, [p[0] + sw, p[1], al]], 16.0);
        te.fondi = false;
        for (m, k, pieno) in [(8.0, 1u8, 0.34), (4.0, 2, 0.5)] {
            te.pieno = pieno * via;
            let (o, c) = (v.v(p), v.p(p[0] + sw, p[1], al));
            te.poli(&[(o.0 - 1.0, o.1), (o.0 + 1.0, o.1), (c.0 + m * v.s, c.1), (c.0 - m * v.s, c.1)], k);
        }
        te.chiudi(v.dietro(0.0) + 20.0, &[0x4affc0, 0xc8fff0], None, 0b11, out);
    }
}

/// La targa «BOX» in cima al semaforo.
fn insegna(v: &Vista, p: V3, out: &mut Vec<Item>) {
    if v.s < 0.6 {
        return;
    }
    const T: [&str; 9] = [
        "2222222222222",
        "2222222222222",
        "2112221221212",
        "2121212121212",
        "2112212122122",
        "2121212121212",
        "2112221221212",
        "2222222222222",
        "2222222222222",
    ];
    let mut te = v.tela(&[[p[0], p[1], p[2] + 40.0]], 14.0);
    te.fondi = false;
    timbro(&mut te, v.p(p[0], p[1], p[2] + 40.0), &T, 1.0);
    te.chiudi(v.sopra() + 12.0, &[0xffffff, 0xe03a34], Some(BORDO), 0, out);
}

/// Il lavoro che si ripete durante la sosta.
fn cura(
    v: &Vista,
    b: &Scheda,
    da: f64,
    [torre, muso_p, uno, _due]: [V3; 4],
    [coda, muso, largo]: [f64; 3],
    out: &mut Vec<Item>,
) {
    let s = v.s;
    let a = v.a;
    let vic = v.vicino;
    let sd = v.car.seed as i64;
    let d = v.sopra() - 5.0;
    let lavora = turno(da, 0);
    match b.cura {
        Cura::Pistola => {
            // scintille alla ruota, a raffiche dentro il turno
            if let Some(w) = lavora.filter(|w| fra(w * 1.1) < 0.55) {
                let p = [coda * 0.55, largo * vic, 6.0];
                let mut te = v.tela(&[p], 22.0);
                scintille(&mut te, v, p, w, sd, v.quanti(9));
                te.chiudi(d, &FERRO, None, 0b1111, out);
            }
        }
        Cura::Pompa => soffi(v, [uno[0] + 12.0, uno[1] * 0.7, 3.0], da, 2, d, out),
        Cura::Caffe => soffi(v, [torre[0] + 3.0, torre[1], 30.0], da, 3, d, out),
        Cura::Ricarica => {
            manica(v, da, [torre[0], torre[1], 16.0], [coda + 6.0, 0.0, 9.0], [0x2f3542, 0x35d46a, 0xc8ffd8], out);
            // un fulmine che sale ogni tanto
            segno(v, da * 0.4, [coda + 4.0, 0.0, a.cima * 0.55], &FULMINE, &[0x35d46a, 0xeaffd0], 0x0c3a1c, d, out);
        }
        Cura::Manica => {
            let z = a.volo.max(6.0) + 5.0;
            let q = if v.car.skin == "ufo" { [-4.0, -6.0 * vic, a.quota - 2.0] } else { [coda + 9.0, -3.0 * vic, z] };
            manica(v, da, [torre[0], torre[1], 20.0], q, [0x2f3542, 0xffa21e, 0xffe890], out);
            soffi(v, [coda + 6.0, largo * 0.8 * vic, 3.0], da, 3, d, out);
        }
        Cura::Schiuma => {
            // schiuma sul fianco e bolle che salgono
            let mut te = v.tela(&[[coda, -largo, 0.0], [muso, largo, a.cima * 0.6]], 14.0);
            for i in 0..v.quanti(7) as i64 {
                let u = (i as f64 + 0.5) / 7.0;
                let r = (2.2 + 1.4 * caso(i, 4, sd)) * (0.85 + 0.15 * (da * 1.6 + i as f64 * 1.9).sin());
                let p = v.p(coda * 0.9 + (muso - coda) * u * 0.92, (largo * 0.86) * vic, 1.0 + 2.6 * caso(i, 5, sd));
                te.disco((p.0 + 0.5, p.1 + 0.7), r * s, 2);
                te.disco(p, r * s, 3);
                te.disco((p.0 - 0.6, p.1 - 0.7), r * 0.55 * s, 4);
            }
            te.chiudi(d, &SPRUZZO, Some(0x0c2a50), 0, out);
            let mut te = v.tela(&[[coda, -largo, 0.0], [muso, largo, a.cima]], 16.0);
            for i in 0..v.quanti(6) as i64 {
                let q = da * 0.32 + i as f64 / 6.0;
                let (ph, c) = (fra(q), q.floor() as i64);
                // lontane dal pilota: sulla coda o oltre il muso
                let x = if caso(i, c, 6) < 0.5 {
                    coda - 2.0 - 8.0 * caso(i, c, 7)
                } else {
                    muso * 0.75 + 12.0 * caso(i, c, 8)
                };
                let p = v.p(x, (largo + 2.0) * vic, 4.0 + ph * a.cima * 0.85);
                let r = (1.4 + 1.8 * caso(i, c, 9)) * s;
                if ph > 0.93 {
                    te.stella(p, 2.4 * s, 4, 3);
                    continue;
                }
                let p = (p.0 + (ph * 9.0 + i as f64).sin() * 1.6 * s, p.1);
                for j in 0..12 {
                    let an = j as f64 / 12.0 * TAU;
                    te.punto((p.0 + an.cos() * r, p.1 + an.sin() * r), 3);
                }
                te.punto((p.0 - r * 0.4, p.1 - r * 0.5), 4);
            }
            te.chiudi(d - 1.0, &SPRUZZO, Some(0x0c2a50), 0, out);
        }
        Cura::Coccole | Cura::Ferri => {
            if b.cura == Cura::Ferri {
                // il martello batte sull'incudine: una scintilla a colpo
                let w = fra(da * 7.0 / 8.0);
                if turno(da, 1).is_some() && w < 0.4 {
                    let p = [torre[0], torre[1], 14.0];
                    let mut te = v.tela(&[p], 20.0);
                    scintille(&mut te, v, p, w * 0.8, sd + 9, v.quanti(7));
                    te.chiudi(d, &FERRO, None, 0b1111, out);
                }
            }
            if matches!(b.muso.0, "cibo" | "fieno") && b.muso.1 != 4 {
                // briciole
                let mut te = v.tela(&[muso_p], 16.0);
                let c = if b.muso.0 == "fieno" { 3 } else { 2 };
                for i in 0..v.quanti(4) as i64 {
                    let q = da * 0.9 + i as f64 * 0.25;
                    let (ph, n) = (fra(q), q.floor() as i64);
                    if caso(i, n, 1) < 0.5 {
                        continue;
                    }
                    let g = (caso(i, n, 2) - 0.5) * 14.0;
                    let z = 13.0 + ph * (1.0 - ph) * 34.0 - ph * 11.0;
                    te.dado(v.p(muso_p[0] - 5.0 + g * ph, muso_p[1] + g * ph, z), 1 + (s > 0.8) as i32, c);
                }
                te.chiudi(d, &PAGLIA, Some(0x3e2408), 0, out);
            }
            segno(v, da * 0.42, [muso + 4.0, 0.0, a.cima * 0.62], &CUORICINO, &CUORE, 0x4a0a18, d, out);
        }
    }
}

const CUORICINO: [&str; 7] = ["0110110", "1221221", "1321221", "1222221", "0122210", "0012100", "0001000"];
const FULMINE: [&str; 9] =
    ["0001110", "0012100", "0122100", "1221110", "1122221", "0012210", "0122100", "0121000", "0110000"];

/// Un piccolo segno che spunta, sale e svanisce, uno per giro di `q`.
#[allow(clippy::too_many_arguments)]
fn segno(v: &Vista, q: f64, p: V3, d: &[&str], pal: &[u32], bordo: u32, dd: f64, out: &mut Vec<Item>) {
    let ph = fra(q);
    if ph > 0.72 || v.s < 0.45 {
        return;
    }
    let u = ph / 0.72;
    let c = v.p(p[0] + (u * 7.0).sin() * 1.6, p[1], p[2] + (1.0 - (1.0 - u).powi(2)) * 13.0);
    let mut te = Tela::attorno(v.c, &[c], 9.0);
    te.fondi = false;
    te.pieno = 1.0 - ((u - 0.75) * 4.0).max(0.0);
    let n = if u < 0.08 { 0.6 } else { 1.0 };
    timbro(&mut te, c, d, n * if v.s < 0.8 { 0.7 } else { 1.0 });
    te.chiudi(dd - 1.0, pal, Some(bordo), 0, out);
}

/// Scintille a ventaglio da `p`, dopo `w` secondi di lavoro.
fn scintille(te: &mut Tela, v: &Vista, p: V3, w: f64, sd: i64, n: usize) {
    for i in 0..n as i64 {
        let q = w * 2.6 + i as f64 / n as f64;
        let (ph, c) = (fra(q), q.floor() as i64);
        let (a, b) = (caso(sd, i, c) * TAU, caso(sd, i, c + 7));
        let at = |h: f64| {
            let r = h * (9.0 + 9.0 * b);
            v.p(p[0] + a.cos() * r, p[1] + a.sin() * r * 0.6, (p[2] + h * (12.0 + 22.0 * b) - h * h * 34.0).max(0.0))
        };
        te.tratto(at((ph - 0.18).max(0.0)), at(ph), 0.4, 0.4, [4, 4, 3, 3, 2, 1][(ph * 6.0) as usize % 6]);
    }
    if fra(w * 2.6) < 0.5 {
        te.stella(v.v(p), 3.0 * v.s, 4, 3);
    }
}

/// Soffi di vapore che salgono piano.
fn soffi(v: &Vista, p: V3, da: f64, n: usize, d: f64, out: &mut Vec<Item>) {
    let mut te = v.tela(&[p, [p[0], p[1], p[2] + 20.0]], 8.0);
    for i in 0..n {
        let ph = fra(da * 0.5 + i as f64 / n as f64);
        let r = (1.2 + 2.0 * ph) * v.s;
        let q = v.p(p[0] + (ph * 6.0 + i as f64).sin() * 2.0, p[1], p[2] + ph * 17.0);
        te.pieno = 1.0 - ((ph - 0.6) * 2.4).max(0.0);
        te.disco(q, r, 3);
        te.disco((q.0 - 0.5, q.1 - 0.6), r * 0.6, 4);
    }
    te.chiudi(d, &FUMO, Some(0x3a4050), 0, out);
}

/// Manichetta o cavo da `a` a `b`, con le bolle di carburante (o di corrente) che ci corrono dentro.
fn manica(v: &Vista, da: f64, a: V3, b: V3, pal: [u32; 3], out: &mut Vec<Item>) {
    let s = v.s;
    let su = morbido((da - 1.1) / 0.4);
    let mut te = v.tela(&[a, b, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0]], 8.0);
    te.fondi = false;
    let p = |u: f64| {
        let m = |i: usize| a[i] + (b[i] - a[i]) * u;
        // pende in mezzo
        v.p(m(0), m(1), (m(2) - (u * (1.0 - u)) * 40.0).max(1.2))
    };
    let n = 18;
    let w = 1.3 * s;
    for i in 0..n {
        let (x, y) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        if x > su {
            break;
        }
        te.tratto(p(x), p(y), w, w, 1);
    }
    if su >= 1.0 {
        for i in 0..3 {
            let u = fra(da * 0.55 + i as f64 / 3.0);
            te.disco(p(u), 1.7 * s, 2);
            te.punto(p(u), 3);
        }
    }
    te.chiudi(v.sotto() + 1.0, &pal, Some(BORDO), 0, out);
}

/// Di che è fatta la nuvola che ogni famiglia alza.
fn nuvola(fam: Famiglia) -> (&'static [u32], u32) {
    match fam {
        Famiglia::Ruote => (&FUMO, 0x262a36),
        Famiglia::Zampe => (&POLVERE, 0x2c180a),
        Famiglia::Striscia => (&SPRUZZO, 0x0c2a50),
        Famiglia::Vola => (&SPINTA, 0x0a3a40),
    }
}

/// La ripartenza: un'onda a terra e, dietro, quello che ogni mezzo sa alzare.
fn partenza(v: &Vista, w: f64, [coda, muso, largo]: [f64; 3], out: &mut Vec<Item>) {
    let s = v.s;
    let sd = v.car.seed as i64;
    let vic = v.vicino;
    let (pal, bordo) = nuvola(v.fam);
    // l'onda: un cerchio a terra che scappa in fuori
    let u = (w - 0.12) / 0.5;
    if (0.0..1.0).contains(&u) {
        let e = 1.0 - (1.0 - u).powi(2);
        let (rx, ry) = (muso + 4.0 + e * 26.0, largo + 4.0 + e * 18.0);
        let mut te = v.tela(&[[-rx, -ry, 0.0], [-rx, ry, 0.0], [rx, -ry, 0.0], [rx, ry, 0.0]], 4.0);
        te.pieno = 1.0 - ((u - 0.6) * 2.2).max(0.0);
        let th = ((1.0 - u) * 2.6 * s).max(0.6);
        cerchio(&mut te, v, [0.0; 3], [rx, 0.0, 0.0], [0.0, ry, 0.0], th, 0.0, TAU, 3);
        cerchio(&mut te, v, [0.0; 3], [rx, 0.0, 0.0], [0.0, ry, 0.0], th * 0.4, 0.0, TAU, 4);
        te.chiudi(v.sotto() + 1.0, pal, Some(bordo), 0, out);
    }
    // la nuvola della partenza, che si gonfia dietro e resta lì
    let fine = coda - 40.0;
    let mut te = v.tela(
        &[
            [fine, -largo - 8.0, 0.0],
            [fine, largo + 8.0, 34.0],
            [coda + 10.0, 0.0, 34.0],
            [coda + 10.0, largo * vic, 0.0],
        ],
        12.0,
    );
    for i in (0..v.quanti(9) as i64).rev() {
        let e = (w - 0.14 - i as f64 * 0.045) / 1.2;
        if !(0.0..1.0).contains(&e) {
            continue;
        }
        let r = (4.0 + e.sqrt() * (8.0 + 5.0 * caso(i, 1, sd))) * s;
        let x = coda + 6.0 - e.sqrt() * (10.0 + 4.6 * i as f64);
        let y = (caso(i, 2, sd) - 0.5) * 2.0 * largo;
        sbuffo(&mut te, v.p(x, y, 3.0 + e * 10.0 + 4.0 * caso(i, 3, sd)), r, e, i + sd);
    }
    te.chiudi(v.dietro(coda), pal, Some(bordo), 0, out);
    // e quello che schizza: scintille, zolle, gocce, scaglie di luce
    let mut te = v.tela(&[[fine, -30.0, 0.0], [fine, 30.0, 50.0], [muso, -30.0, 0.0], [muso, 30.0, 50.0]], 8.0);
    for i in 0..v.quanti(18) as i64 {
        let e = (w - 0.12 - 0.02 * (i % 5) as f64) / (0.55 + 0.3 * caso(i, 5, sd));
        if !(0.0..1.0).contains(&e) {
            continue;
        }
        let an = caso(i, 6, sd) * TAU;
        let r = e * (18.0 + 22.0 * caso(i, 7, sd));
        let z = e * (1.0 - e) * (60.0 + 70.0 * caso(i, 8, sd));
        let p = v.p(coda * 0.8 - r * 0.5 + an.cos() * r, an.sin() * r * 0.8, z);
        match v.fam {
            Famiglia::Ruote => te.tratto(
                p,
                (p.0 - an.cos() * 3.0 * s, p.1 - (1.0 - 2.0 * e) * 3.0 * s),
                0.5,
                0.4,
                if e < 0.5 { 4 } else { 3 },
            ),
            _ => {
                let g = (2.2 - e) * s;
                te.disco(p, g, if v.fam == Famiglia::Zampe { 2 } else { 3 });
                te.punto((p.0 - 0.6, p.1 - 0.6), 4);
            }
        }
    }
    let (pal, bordo) = if v.fam == Famiglia::Ruote { (&FERRO[..], None) } else { (pal, Some(bordo)) };
    // dietro al mezzo: chi guida resta scoperto anche nel botto
    te.chiudi(v.sotto() + 0.6, pal, bordo, 0, out);
}

/// Cerchio nello spazio: centro `c`, semiassi `a` e `b` (vettori), tratto spesso `th` pixel,
/// dall'angolo `da` per `giro` radianti.
#[allow(clippy::too_many_arguments)]
fn cerchio(te: &mut Tela, v: &Vista, c: V3, a: V3, b: V3, th: f64, da: f64, giro: f64, k: u8) {
    let n = ((giro.abs() * 3.6).ceil() as i32).max(2);
    let p = |i: i32| {
        let (s, q) = (da + giro * i as f64 / n as f64).sin_cos();
        v.p(c[0] + a[0] * q + b[0] * s, c[1] + a[1] * q + b[1] * s, c[2] + a[2] * q + b[2] * s)
    };
    let mut prima = p(0);
    for i in 1..=n {
        let q = p(i);
        te.tratto(prima, q, th, th, k);
        prima = q;
    }
}

/// Un disegno a caratteri centrato in `p`: '1'..'9' toni, il resto vuoto; `n` ingrandimento.
fn timbro(te: &mut Tela, p: P2, d: &[&str], n: f64) {
    let (w, h) = (d[0].len() as f64, d.len() as f64);
    let (kw, kh) = ((w * n).round() as i32, (h * n).round() as i32);
    for j in 0..kh {
        let r = d[((j as f64 + 0.5) / n) as usize % d.len()].as_bytes();
        for i in 0..kw {
            let c = r[(((i as f64 + 0.5) / n) as usize).min(r.len() - 1)];
            if c.is_ascii_digit() && c != b'0' {
                te.punto((p.0 - kw as f64 / 2.0 + i as f64, p.1 - kh as f64 / 2.0 + j as f64), c - b'0');
            }
        }
    }
}

/// Uno sbuffo a cavolfiore: cinque palle che girano, luce in alto a sinistra; `eta` 0..1, da metà
/// in poi si buca da dentro e si sfilaccia.
fn sbuffo(te: &mut Tela, p: P2, r: f64, eta: f64, sd: i64) {
    let g = sd as f64 * 1.3 + eta * 1.6;
    let palle: Vec<(P2, f64)> = (0..5)
        .map(|i| {
            let an = g + i as f64 * TAU / 5.0;
            let q = r * (0.5 + 0.12 * caso(sd, i, 2));
            ((p.0 + an.cos() * q, p.1 + an.sin() * q * 0.75), r * (0.5 + 0.16 * caso(sd, i, 7)))
        })
        .collect();
    if eta > 0.72 {
        te.pieno = 1.0 - (eta - 0.72) * 2.6;
    }
    for (k, d, m) in [(1u8, 0.0, 1.0), (2, 0.08, 0.8), (3, 0.22, 0.56), (4, 0.38, 0.3)] {
        if k == 4 && eta > 0.6 {
            continue;
        }
        for (q, w) in &palle {
            te.disco((q.0 - d * w, q.1 - d * w * 1.1), w * m, k);
        }
        te.disco((p.0 - d * r * 0.8, p.1 - d * r), r * 0.6 * m, k);
    }
    te.pieno = 1.0;
    if eta > 0.5 {
        let u = (eta - 0.5) * 2.0;
        te.buca((p.0 + r * 0.3, p.1 + r * 0.15), r * 0.6 * u);
        te.buca((p.0 - r * 0.45, p.1 + r * 0.4), r * 0.42 * u);
    }
}
