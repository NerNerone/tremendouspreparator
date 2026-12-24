//! La città: i palazzi della prima fila dove sono davvero, tagliati in case larghe una decina di
//! metri, coi negozi veri al pian terreno (insegna col nome, tenda e vetrina secondo il genere).

use super::colori::{Tavolozza, Terreno};
use super::dati::{Scena, Tratto};
use super::geo::{Geo, U};
use super::muri::{filo, fondo, luce, riempi, scritta, vedi, Piano, DRITTO};
use super::testo::insegna;
use crate::canvas::Frame;
use crate::draw::{Cache, Pezzo};
use crate::js::{hash, modp};
use crate::scene::{Camera, LT};
use crate::sol::{add, dot, mul, shade, sub, Sky, EM, V3};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stile {
    /// centro storico: intonaci, persiane, pietra in basso
    Storico,
    /// palazzina del dopoguerra: balconi e tapparelle, tetto piano
    Moderno,
    /// casa di paese o villetta, due piani
    Villetta,
    /// capannone
    Capannone,
    /// chiesa
    Chiesa,
    /// edificio pubblico (stazione, museo, scuola, ospedale, municipio…)
    Pubblico,
}

/// Il genere di un negozio: colori dell'insegna e della tenda, che cosa c'è in vetrina.
#[derive(Clone, Copy, Debug)]
pub struct Genere {
    pub fascia: u32,
    pub lettere: u32,
    pub tenda: [u32; 2],
    pub merce: [u32; 3],
    /// la parola da scrivere se manca il nome
    pub parola: &'static str,
}

/// I colori sono del genere, mai della catena: niente marchi.
pub fn genere(k: &str) -> Option<Genere> {
    let g = |fascia, lettere, tenda, merce, parola| Some(Genere { fascia, lettere, tenda, merce, parola });
    const W: u32 = 0xfbf6e8;
    match k {
        "bar" => g(0x6a3a22, 0xffe2a8, [0x8a3b2c, W], [0xd8a860, 0x8a5a34, 0xf4e6c8], "BAR"),
        "pub" => g(0x23402f, 0xf0d48a, [0x23402f, 0x3a5c46], [0xe0a030, 0x7a4a20, 0xd8c090], "PUB"),
        "ristorante" => g(0x7a2430, 0xffeccb, [0x9a2f3a, W], [0xf4f0e4, 0xd84a3a, 0x5a8a4a], "RISTORANTE"),
        "pizzeria" => g(0xb03024, 0xfff2cf, [0xc23a2c, W], [0xe8b050, 0xd84a3a, 0xf4e6c0], "PIZZERIA"),
        "gelateria" => g(0xf29ab4, 0x5a2a40, [0xf4b6c8, W], [0xf6d0dc, 0xb8e0c0, 0xf4e6a0], "GELATERIA"),
        "panetteria" => g(0xc98a3c, 0x40220e, [0xd8a050, W], [0xe0b060, 0xc08840, 0xf0d8a0], "FORNO"),
        "pasticceria" => g(0xe8c0b0, 0x6a2a34, [0xd88a8a, W], [0xf8e0d0, 0xe08aa0, 0x8a5a3a], "PASTICCERIA"),
        "farmacia" => g(0xf2f6f2, 0x14854a, [0x1f9d55, W], [0xd8f0e0, 0x1f9d55, 0xf4f6f8], "FARMACIA"),
        "supermercato" => g(0xf2f2ec, 0x22406a, [0x3a6ea8, W], [0xe05040, 0x60a040, 0xf0c040], "SUPERMERCATO"),
        "alimentari" => g(0x3f7a3a, W, [0x4f8f4a, W], [0xe08030, 0xd84a3a, 0x70a840], "ALIMENTARI"),
        "enoteca" => g(0x4e1c30, 0xf0d8a8, [0x6a2a40, 0x4e1c30], [0x6a1c30, 0x2f5a3a, 0xd8b060], "VINI"),
        "libreria" | "biblioteca" => g(0x1f4a5e, 0xffeccb, [0x2a5e74, W], [0xd84a3a, 0xe8c050, 0x4a8ab0], "LIBRI"),
        "cartoleria" => g(0xe0b030, 0x2a2a34, [0xe0b030, W], [0xd84a3a, 0x4a8ab0, 0x60a040], "CARTOLERIA"),
        "edicola" => g(0x2f6a4a, W, [0x3a7a58, W], [0xf0e8d0, 0xd84a3a, 0x4a8ab0], "EDICOLA"),
        "tabacchi" => g(0x1c2a52, W, [0x1c2a52, 0x2c3c6a], [0xd8c8a0, 0x8a5a34, 0xf4f6f8], "TABACCHI"),
        "abbigliamento" | "calzature" => {
            g(0x26262c, 0xf4efe4, [0x3a3a44, 0x55555f], [0xd87a8a, 0x5a7ab0, 0xe8d8b8], "MODA")
        }
        "parrucchiere" => g(0x5a4a78, 0xf8ecff, [0x6a5a8a, W], [0xe8e0f0, 0xd8a0c0, 0x8a7ab0], "CAPELLI"),
        "gioielleria" => g(0x1c2430, 0xe8c878, [0x1c2430, 0x2c3848], [0xf0d890, 0xe8ecf4, 0xd8b050], "ORO"),
        "ottica" => g(0x2a7a9a, W, [0x2a7a9a, W], [0xd8ecf4, 0x404a58, 0xf4f6f8], "OTTICA"),
        "fiori" => g(0x4a8a4a, 0xfff0f4, [0x6aa85a, W], [0xe86a8a, 0xf4d050, 0xb06ac0], "FIORI"),
        "ferramenta" | "officina" | "bici" | "auto" => {
            g(0x3a4250, 0xffc24a, [0x4a5464, 0x3a4250], [0x9aa4b0, 0xe08030, 0x5a6470], "OFFICINA")
        }
        "elettronica" => g(0x22344a, 0xaee4ff, [0x2c4460, 0x22344a], [0x7ac0e8, 0x2a3a50, 0xd8ecf4], "ELETTRONICA"),
        "banca" | "posta" => g(0x2a4a7a, W, [0x2a4a7a, 0x3a5a8a], [0xd8e0ea, 0x8a9ab0, 0xf4f6f8], "BANCA"),
        "hotel" => g(0x7a5a2a, 0xffeebc, [0x8a2f3a, 0x7a2430], [0xf4e0b0, 0xd8b070, 0xfff0d0], "HOTEL"),
        "lavanderia" => g(0x4aa0b8, W, [0x4aa0b8, W], [0xe8f4f8, 0xa8d0e0, 0xf4f6f8], "LAVANDERIA"),
        "giocattoli" | "regali" => g(0xd05a4a, 0xfff6d8, [0xe0a030, W], [0xe86a8a, 0x4a9ad0, 0xf4d050], "REGALI"),
        "sport" => g(0x2a5a9a, W, [0x2a5a9a, W], [0xe05040, 0xf4f6f8, 0x40a060], "SPORT"),
        "arredamento" => g(0x6a5a48, 0xf8ecd8, [0x7a6a54, W], [0xd8b888, 0x8a6a4a, 0xe8e0d0], "ARREDO"),
        "negozio" | "cinema" | "teatro" => {
            g(0x3a5a5a, 0xfaf0d8, [0x4a6a68, W], [0xd8a860, 0x7a9ab0, 0xe8e0d0], "NEGOZIO")
        }
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Palazzo {
    /// inizio e fine lungo la strada (unità) e distanza della facciata (sempre positiva)
    pub s0: f64,
    pub s1: f64,
    pub d: f64,
    pub sinistra: bool,
    pub h: f64,
    pub stile: Stile,
    pub muro: u32,
    pub seme: f64,
    /// genere e nome del negozio
    pub negozio: Option<(String, String)>,
    pub scritta: String,
    /// che cos'è, se non è un negozio (chiesa, stazione…)
    pub genere: String,
}

const INTONACI: [u32; 9] = [0xe6bb70, 0xe8c896, 0xefe0b8, 0xd89a6a, 0xf0cf80, 0xe9c4ac, 0xd9c5a2, 0xe2ac7c, 0xf2e6c8];
const DOPOGUERRA: [u32; 7] = [0xd8cbb0, 0xe4dcc8, 0xcdb79a, 0xd9b48e, 0xc9c6bc, 0xe0c8a0, 0xb98a68];

/// Dal bordo della via al muro, almeno (unità): una via del centro resta larga 9 metri.
const STRETTA: f64 = 34.0;

/// Quanto è alto il pian terreno e quanto ogni piano.
const PT: f64 = 40.0;
const PIANO: f64 = 34.0;

/// Le cose che non sono negozi ma si riconoscono da lontano.
fn pubblico(k: &str) -> bool {
    matches!(
        k,
        "stazione"
            | "museo"
            | "municipio"
            | "scuola"
            | "universita"
            | "ospedale"
            | "autostazione"
            | "mercato"
            | "centro_commerciale"
            | "stadio"
            | "aeroporto"
            | "castello"
            | "porta"
    )
}

/// Dove i palazzi sono alti e fitti (campione per campione): lì fra una casa e l'altra è lastricato.
pub(super) fn fitti(t: &Tratto, n: usize, um: f64) -> Vec<bool> {
    const VIA: f64 = 150.0;
    let mut o = vec![false; n];
    let (mut a, mut b) = (0, 0);
    let (mut fronte, mut alti, mut quanti) = (0.0, 0.0, 0.0);
    let mut m = 0.0;
    // ogni venti metri: il fronte di case nei dintorni, dalle due parti, per i piani
    while m < t.m {
        let conta = |c: &super::dati::Casa, f: f64| (c.w * f, c.piani as f64 * f, if c.piani > 0 { f } else { 0.0 });
        for (i, f, fine) in [(&mut b, 1.0, m + VIA), (&mut a, -1.0, m - VIA)] {
            while *i < t.case.len() && t.case[*i].s < fine {
                let q = conta(&t.case[*i], f);
                (fronte, alti, quanti) = (fronte + q.0, alti + q.1, quanti + q.2);
                *i += 1;
            }
        }
        let piani = if quanti > 0.5 { alti / quanti } else { 2.6 };
        if fronte / (VIA * 4.0) * piani > 1.25 && piani > 2.3 {
            let i = |m: f64| ((m * um / super::geo::PS) as usize).min(n);
            o[i(m)..i(m + 20.0)].fill(true);
        }
        m += 20.0;
    }
    // un buco corto in mezzo alla città è ancora città
    let buco = (320.0 * um / super::geo::PS) as usize;
    let mut ultimo = None;
    for i in 0..n {
        if o[i] {
            if let Some(u) = ultimo.filter(|u| i - u > 1 && i - u < buco) {
                o[u..i].fill(true);
            }
            ultimo = Some(i);
        }
    }
    o
}

/// Costruisce la prima fila da tutte e due le parti, coi negozi veri al loro posto.
pub fn costruisci(t: &Tratto, um: f64, bordo: impl Fn(f64, bool) -> f64) -> Vec<Palazzo> {
    let mut v: Vec<Palazzo> = vec![];
    for c in &t.case {
        let p = t.pezzo(c.s);
        if p.scena == Scena::Autostrada && c.d.abs() < 22.0 || p.scena.veloce() && c.d.abs() < 8.0 || p.galleria {
            continue;
        }
        let sinistra = c.d > 0.0;
        let w = c.w.clamp(6.0, 130.0);
        let ind =
            t.fondi.iter().any(|f| f.sinistra == sinistra && f.da <= c.s && f.a > c.s && f.ter == Terreno::Industria);
        let cap = ind && w > 24.0;
        // una casa vera lunga 60 metri è un isolato: si divide in portoni
        let passo = match p.scena {
            Scena::Centro => 9.5,
            _ if cap => 45.0,
            Scena::Periferia | Scena::Viale | Scena::Lungomare => 15.0,
            _ => 14.0,
        };
        let n = (w / passo).round().max(1.0);
        for k in 0..n as u32 {
            let s0 = (c.s - w / 2.0 + w * k as f64 / n) * um;
            let s1 = (c.s - w / 2.0 + w * (k + 1) as f64 / n) * um;
            let sm = (s0 + s1) / 2.0;
            // un isolato lungo può arrivare dentro una galleria
            if t.pezzo(s0 / um).galleria || t.pezzo(s1 / um).galleria {
                continue;
            }
            let seme = (s0 / 7.0).floor() + if sinistra { 0.0 } else { 5000.0 };
            let r = hash(seme * 3.0 + 1.0);
            let stile = match p.scena {
                _ if cap => Stile::Capannone,
                Scena::Centro => Stile::Storico,
                Scena::Viale | Scena::Lungomare => {
                    if r > 0.45 {
                        Stile::Moderno
                    } else {
                        Stile::Storico
                    }
                }
                Scena::Periferia if r > 0.4 || c.piani > 3 => Stile::Moderno,
                _ => Stile::Villetta,
            };
            let base = match (stile, c.piani) {
                (Stile::Capannone, _) => 0,
                (_, 1..) => c.piani.min(7),
                (Stile::Storico, _) => 3 + (r * 2.6) as u32,
                (Stile::Moderno, _) => 3 + (r * 4.0) as u32,
                _ => 2,
            };
            let h = if stile == Stile::Capannone { 78.0 } else { PT + (base.max(1) - 1) as f64 * PIANO + 8.0 };
            let muro = match stile {
                Stile::Moderno => DOPOGUERRA[(hash(seme) * 7.0) as usize % 7],
                Stile::Capannone => [0xc8ccd0, 0xb8c4cc, 0xd4d0c4][(hash(seme) * 3.0) as usize % 3],
                _ => INTONACI[(hash(seme) * 9.0) as usize % 9],
            };
            // in centro restano larghe quanto basta per due mezzi affiancati e chi cammina
            let d = (c.d.abs() * um).max(bordo(sm, sinistra) + if p.scena == Scena::Centro { STRETTA } else { 9.0 });
            v.push(Palazzo {
                s0,
                s1,
                d,
                sinistra,
                h,
                stile,
                muro,
                seme,
                negozio: None,
                scritta: String::new(),
                genere: String::new(),
            });
        }
    }
    v.sort_by(|a, b| a.s0.total_cmp(&b.s0));
    // negozi: alla casa libera più vicina dalla stessa parte; se non c'è, una casa nuova
    let mut cose: Vec<&super::dati::Cosa> = t.cose.iter().filter(|c| genere(&c.k).is_some()).collect();
    // chi ha un genere riconoscibile sceglie per primo
    cose.sort_by_key(|c| (c.k == "negozio", c.d.abs() as i64));
    for c in cose {
        let p = t.pezzo(c.s);
        if p.galleria || p.scena.veloce() || c.k == "edicola" && c.n.is_empty() {
            continue;
        }
        let (s, sin) = (c.s * um, c.d > 0.0);
        let j = v
            .iter()
            .enumerate()
            .filter(|(_, q)| q.sinistra == sin && q.negozio.is_none() && q.stile != Stile::Capannone)
            .map(|(i, q)| (i, ((q.s0 + q.s1) / 2.0 - s).abs()))
            .filter(|(_, e)| *e < 26.0 * U)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let nome = insegna(&c.n);
        match j {
            Some((i, _)) => v[i].negozio = Some((c.k.clone(), nome)),
            None => {
                let (s0, s1) = (s - 60.0, s + 60.0);
                if v.iter().any(|q| q.sinistra == sin && q.s0 < s1 && q.s1 > s0) || c.d.abs() > 26.0 {
                    continue;
                }
                let seme = (s / 7.0).floor();
                let k = Palazzo {
                    s0,
                    s1,
                    d: (c.d.abs() * um).max(bordo(s, sin) + if p.scena == Scena::Centro { STRETTA } else { 9.0 }),
                    sinistra: sin,
                    h: PT + PIANO + 8.0,
                    stile: if p.scena == Scena::Centro { Stile::Storico } else { Stile::Villetta },
                    muro: INTONACI[(hash(seme) * 9.0) as usize % 9],
                    seme,
                    negozio: Some((c.k.clone(), nome)),
                    scritta: String::new(),
                    genere: String::new(),
                };
                let i = v.partition_point(|q| q.s0 < s0);
                v.insert(i, k);
            }
        }
    }
    // oltre i 45 metri il file non dice più niente: in città, dove il fondo è costruito, una
    // seconda fila di case chiude la vista (senza nomi: è inventata)
    for sin in [true, false] {
        let mut s = 40.0;
        while s < t.m - 40.0 {
            let p = t.pezzo(s);
            let l = 13.0 + 7.0 * hash(s * 0.7);
            let f = t.fondi.iter().find(|f| f.sinistra == sin && f.da <= s && f.a > s);
            let pieno = t.riva(s, sin).is_none_or(|r| r.1 > 90.0)
                && f.is_none_or(|f| matches!(f.ter, Terreno::Paese | Terreno::Citta));
            if p.scena.urbana() && pieno && !p.galleria && !p.ponte && (p.scena == Scena::Centro || hash(s) > 0.2) {
                let seme = (s * 3.0).floor() + if sin { 0.0 } else { 7000.0 };
                let st = if p.scena == Scena::Centro { Stile::Storico } else { Stile::Moderno };
                let piani = 3.0 + (hash(seme) * 3.0).floor();
                let muro = if st == Stile::Storico {
                    INTONACI[(hash(seme) * 9.0) as usize % 9]
                } else {
                    DOPOGUERRA[(hash(seme) * 7.0) as usize % 7]
                };
                v.push(Palazzo {
                    s0: s * um,
                    s1: (s + l) * um,
                    d: (47.0 + 5.0 * hash(seme + 1.0)) * um,
                    sinistra: sin,
                    h: PT + piani * PIANO + 8.0,
                    stile: st,
                    muro,
                    seme,
                    negozio: None,
                    scritta: String::new(),
                    genere: String::new(),
                });
            }
            s += l;
        }
    }
    v.sort_by(|a, b| a.s0.total_cmp(&b.s0));
    // chiese, stazioni, musei: un edificio loro, al posto delle case che stavano lì
    for c in t.cose.iter().filter(|c| c.k == "chiesa" || pubblico(&c.k)) {
        let p = t.pezzo(c.s);
        if p.galleria || c.d.abs() < 3.0 || p.scena.veloce() && c.d.abs() < 25.0 {
            continue;
        }
        let (s, sin) = (c.s * um, c.d > 0.0);
        let chiesa = c.k == "chiesa";
        let w = if chiesa { 120.0 } else { 220.0 };
        let d = (c.d.abs() * um).max(bordo(s, sin) + 12.0);
        // dietro una fila di case non si vedrebbe: si mette in fila solo se è vicina
        if c.d.abs() > 45.0 {
            continue;
        }
        let (s0, s1) = (s - w / 2.0, s + w / 2.0);
        if v.iter().any(|q| q.stile == Stile::Chiesa && q.sinistra == sin && q.s0 < s1 + 200.0 && q.s1 > s0 - 200.0) {
            continue;
        }
        v.retain(|q| q.sinistra != sin || q.s1 <= s0 + 24.0 || q.s0 >= s1 - 24.0 || q.negozio.is_some());
        let seme = (s / 7.0).floor();
        let i = v.partition_point(|q| q.s0 < s0);
        v.insert(
            i,
            Palazzo {
                s0,
                s1,
                d,
                sinistra: sin,
                h: if chiesa { 122.0 } else { 100.0 },
                stile: if chiesa { Stile::Chiesa } else { Stile::Pubblico },
                muro: if chiesa { 0xe8dcc0 } else { [0xe0c08a, 0xd8cfc0, 0xd8a880][(hash(seme) * 3.0) as usize % 3] },
                seme,
                negozio: None,
                scritta: insegna(&c.n),
                genere: c.k.clone(),
            },
        );
    }
    v
}

/// Un palazzo pronto da disegnare in un punto della strada: un volume chiuso, col fronte sulla via.
#[derive(Debug)]
pub struct Facciata {
    p: Palazzo,
    /// il muro sulla strada e quello dietro (che guarda dall'altra parte)
    fronte: Piano,
    retro: Piano,
    /// si vede il fronte, o la casa ci dà le spalle?
    davanti: bool,
    /// il fianco che si vede (se si vede)
    fianco: Option<Piano>,
    prof: f64,
    tetto: [u32; 2],
    dentro: V3,
    /// quanto copre (1 = tutto): davanti ai mezzi si vede attraverso
    pieno: f64,
}

/// Quanto sale un tetto a falde, e quanto sporge.
const PENDE: f64 = 0.42;
const GRONDA: f64 = 5.0;

impl Facciata {
    /// `p` visto da `c`: profondità e disegno. Una casa che dà le spalle e sta più in qua di `libero`
    /// coprirebbe chi passa in strada: non si mostra o, con `velo`, si vede attraverso.
    pub fn new(
        p: &Palazzo,
        g: &Geo,
        c: &Camera,
        tav: &Tavolozza,
        vicini: [bool; 2],
        libero: f64,
        velo: bool,
    ) -> Option<(f64, Rc<Facciata>)> {
        let sg = if p.sinistra { 1.0 } else { -1.0 };
        let sm = (p.s0 + p.s1) / 2.0;
        let a = g.at(sm);
        // la facciata è dritta anche in curva; in curva stretta le case si scostano
        let (ca, sa) = (a.h.cos(), a.h.sin());
        let w = p.s1 - p.s0;
        let k = 1.0 - g.curva(sm) * p.d * sg;
        if k < 0.25 {
            return None;
        }
        let w = w * k.min(1.35) + 0.5;
        // si legge da sinistra a destra per chi sta sulla strada
        let u = [ca * sg, sa * sg, 0.0];
        let ind = [-sa * sg, ca * sg, 0.0]; // via dalla strada
        let m = [a.x - sa * p.d * sg, a.y + ca * p.d * sg];
        let m = [m[0], m[1], c.terra(m[0], m[1])];
        let o = [m[0] - u[0] * w / 2.0, m[1] - u[1] * w / 2.0, m[2]];
        let dritto = Piano { o, u, lu: w, lv: p.h, ..DRITTO };
        let fronte = dritto.piantato(c);
        let davanti = fronte.davanti(c);
        let prof = match p.stile {
            Stile::Capannone => 260.0,
            Stile::Chiesa | Stile::Pubblico => 200.0,
            _ => 110.0,
        };
        let retro = Piano { o: add(dritto.p(w, 0.0), mul(ind, prof)), u: mul(u, -1.0), ..dritto }.piantato(c);
        // il fianco scoperto dalla parte della cinepresa
        let lungo = dot(sub(c.cam, m), u);
        let fianco = if lungo > w / 2.0 && !vicini[1] {
            Some(Piano { o: fronte.p(w, 0.0), u: ind, lu: prof, ..dritto }.piantato(c))
        } else if lungo < -w / 2.0 && !vicini[0] {
            Some(Piano { o: retro.p(w, 0.0), u: mul(ind, -1.0), lu: prof, ..dritto }.piantato(c))
        } else {
            None
        };
        let [f0, f1] = [fronte.p(0.0, 0.0), fronte.p(w, 0.0)].map(|q| fondo(c, q));
        let near = f0.min(f1);
        if f0.max(f1) < 10.0 {
            return None;
        }
        let mut pieno = 1.0;
        if !davanti {
            let [r0, r1] = [retro.p(0.0, 0.0), retro.p(w, 0.0)].map(|q| fondo(c, q));
            let qui = r0.min(r1).min(near);
            if velo {
                pieno = (1.0 - (libero - qui) / 160.0).clamp(0.25, 1.0);
            }
            if qui < 10.0 || !velo && qui < libero {
                return None;
            }
        }
        // fuori dal quadro di lato
        let lx = [fronte.p(0.0, 0.0), fronte.p(w, 0.0)].map(|q| vedi(c, q).map(|v| v[0]));
        if let [Some(x0), Some(x1)] = lx {
            let m = prof * c.f / near.max(20.0);
            if x0.max(x1) < -m || x0.min(x1) > c.w as f64 + m {
                return None;
            }
        }
        // il punto più lontano: così le case stanno sempre dietro a chi passa in strada; se danno le
        // spalle la strada sta di là
        let far = if davanti { f0.max(f1) } else { near };
        let f = Facciata { p: p.clone(), fronte, retro, davanti, fianco, prof, tetto: tav.tetti, dentro: ind, pieno };
        Some((far, Rc::new(f)))
    }
}

/// Quanto scendono ai lati i tetti delle chiese.
const SPALLA: f64 = 42.0;

const VETRO: u32 = 0x4a5e78;
const VETRO2: u32 = 0x6c86a4;
const SCURO: u32 = 0x2c2622;

impl Pezzo for Facciata {
    fn disegna(&self, fr: &mut Frame, c: &Camera, _: &mut Cache, sky: Sky) {
        let p = &self.p;
        let notte = sky == Sky::Night;
        let nero = luce(SCURO, sky);
        let chiesa = p.stile == Stile::Chiesa;
        let sotto = if self.pieno < 1.0 { fr.px.clone() } else { vec![] };
        // il volume è convesso: basta disegnare le facce rivolte verso chi guarda, il tetto per ultimo
        // perché sporge
        if let Some(q) = &self.fianco {
            self.fianco(fr, c, sky, q, nero);
        }
        if self.retro.davanti(c) {
            self.retro(fr, c, sky, notte, nero);
        }
        if chiesa {
            self.navata(fr, c, sky, nero);
        }
        if self.davanti {
            self.fronte.fondamenta(fr, c, sky, shade(p.muro, 0.82));
            if chiesa {
                self.chiesa(fr, c, sky, notte, nero);
            } else {
                self.fronte(fr, c, sky, notte, nero);
            }
        }
        if self.falde() {
            self.tegole(fr, c, sky, nero);
        } else if !chiesa {
            self.terrazza(fr, c, sky, nero);
        }
        // a quadretti, come tutto quello che si vede attraverso
        const TRAMA: [f64; 4] = [0.125, 0.625, 0.875, 0.375];
        for (i, q) in sotto.iter().enumerate() {
            if TRAMA[(i / fr.w % 2) * 2 + i % fr.w % 2] > self.pieno {
                fr.px[i] = *q;
            }
        }
    }
}

/// Un cubo appoggiato in alto (vano scale, campanile): le facce che si vedono, coi bordi.
#[allow(clippy::too_many_arguments)]
fn cubo(
    fr: &mut Frame,
    c: &Camera,
    sky: Sky,
    o: V3,
    u: V3,
    ind: V3,
    [w, l, h]: [f64; 3],
    cima: u32,
    nero: u32,
    muro: impl Fn(f64, f64) -> u32,
) {
    let q = Piano { o, u, lu: w, lv: h, ..DRITTO };
    let dietro = add(q.p(w, 0.0), mul(ind, l));
    let facce = [
        (q, 1.0),
        (Piano { o: dietro, u: mul(u, -1.0), ..q }, 0.9),
        (Piano { o: q.p(w, 0.0), u: ind, lu: l, ..q }, 0.8),
        (Piano { o: add(o, mul(ind, l)), u: mul(ind, -1.0), lu: l, ..q }, 0.8),
        (Piano { o: q.p(0.0, h), v: ind, lv: l, ..q }, 0.0),
    ];
    for (q, l) in facce.iter().filter(|q| q.0.davanti(c)) {
        riempi(fr, c, sky, q, |a, b, _| if *l == 0.0 { cima } else { shade(muro(a, b), *l) });
        contorno(fr, c, q, nero);
    }
}

fn contorno(fr: &mut Frame, c: &Camera, q: &Piano, nero: u32) {
    let v = [q.p(0.0, 0.0), q.p(q.lu, 0.0), q.p(q.lu, q.lv), q.p(0.0, q.lv)];
    for i in 0..4 {
        filo(fr, c, v[i], v[(i + 1) % 4], nero);
    }
}

impl Facciata {
    /// Due falde di tegole col colmo parallelo alla strada; gli altri tetti sono piani.
    fn falde(&self) -> bool {
        matches!(self.p.stile, Stile::Storico | Stile::Villetta | Stile::Pubblico)
    }

    fn fianco(&self, fr: &mut Frame, c: &Camera, sky: Sky, q: &Piano, nero: u32) {
        let p = &self.p;
        let m = shade(p.muro, 0.80);
        let cap = p.stile == Stile::Capannone;
        // il timpano sotto le falde: sale fino al colmo e ridiscende dietro
        let su = if self.falde() { self.prof / 2.0 * PENDE } else { 0.0 };
        let h = if p.stile == Stile::Chiesa { p.h - SPALLA } else { p.h };
        q.fondamenta(fr, c, sky, shade(m, 0.8));
        let q = &Piano { lv: h + su, ..*q };
        riempi(fr, c, sky, q, |u, v, k| {
            if su > 0.0 && v > h + PENDE * u.min(self.prof - u) {
                return 0;
            }
            if v < 7.0 {
                return shade(m, 0.8);
            }
            if cap {
                return if k < 4.0 && modp(u, 10.0) < 1.6 { shade(m, 0.9) } else { m };
            }
            let (fu, fv) = (modp(u, 40.0), modp(v - PT, PIANO));
            if v > PT
                && v < h
                && fu > 15.0
                && fu < 25.0
                && fv > 9.0
                && fv < 25.0
                && hash(p.seme + (u / 40.0).floor()) > 0.4
            {
                VETRO
            } else {
                m
            }
        });
        let v = [q.p(0.0, 0.0), q.p(0.0, h), q.p(q.lu / 2.0, h + su), q.p(q.lu, h), q.p(q.lu, 0.0)];
        for e in v.windows(2) {
            filo(fr, c, e[0], e[1], nero);
        }
    }

    /// Il muro dietro: finestre piccole, niente negozi.
    fn retro(&self, fr: &mut Frame, c: &Camera, sky: Sky, notte: bool, nero: u32) {
        let p = &self.p;
        let q = &self.retro;
        let m = shade(p.muro, 0.88);
        let (nf, chiesa) = ((q.lu / 34.0).floor().max(1.0), p.stile == Stile::Chiesa);
        let pf = q.lu / nf;
        q.fondamenta(fr, c, sky, shade(m, 0.8));
        riempi(fr, c, sky, q, |u, v, k| {
            if chiesa {
                let x = (u - q.lu / 2.0).abs();
                return if v > p.h - x * SPALLA / (q.lu / 2.0) { 0 } else { m };
            }
            if v < 7.0 {
                return shade(m, 0.8);
            }
            if p.stile == Stile::Capannone {
                return if k < 4.0 && modp(u, 9.0) < 1.6 { shade(m, 0.9) } else { m };
            }
            if v > p.h - 5.0 {
                return shade(m, 1.2);
            }
            let (i, x) = ((u / pf).floor(), modp(u, pf) - pf / 2.0);
            let (fl, z) = (((v - PT) / PIANO).floor(), modp(v - PT, PIANO));
            let r = hash(p.seme * 7.0 + i * 5.0 + fl);
            if x.abs() < 5.0 && z > 9.0 && z < 25.0 && r > 0.25 {
                return if notte && r > 0.62 { EM | 0xffe7a6 } else { VETRO };
            }
            m
        });
        if chiesa {
            let h = p.h - SPALLA;
            let v = [q.p(0.0, 0.0), q.p(0.0, h), q.p(q.lu / 2.0, p.h), q.p(q.lu, h), q.p(q.lu, 0.0)];
            for e in v.windows(2) {
                filo(fr, c, e[0], e[1], nero);
            }
        } else {
            contorno(fr, c, q, nero);
        }
    }

    /// Una falda di tegole, se la si vede.
    fn falda(&self, fr: &mut Frame, c: &Camera, sky: Sky, q: &Piano, nero: u32) {
        if !q.davanti(c) {
            return;
        }
        let [t1, t2] = self.tetto;
        riempi(fr, c, sky, q, |u, v, k| {
            if v < 2.0 {
                shade(t1, 0.62)
            } else if k < 3.0 && modp(u, 7.0) < 1.6 || modp(v, 13.0) < 1.8 {
                shade(t1, 0.84)
            } else if hash((u / 7.0).floor() * 31.0 + (v / 13.0).floor()) > 0.8 {
                t2
            } else {
                t1
            }
        });
        contorno(fr, c, q, nero);
    }

    fn tegole(&self, fr: &mut Frame, c: &Camera, sky: Sky, nero: u32) {
        let (p, mezza) = (&self.p, self.prof / 2.0);
        let l = 1f64.hypot(PENDE);
        for (q, ind) in [(&self.retro, mul(self.dentro, -1.0)), (&self.fronte, self.dentro)] {
            let v = mul([ind[0], ind[1], PENDE], 1.0 / l);
            let o = add(q.p(-3.0, p.h), mul(v, -GRONDA * l));
            self.falda(fr, c, sky, &Piano { o, u: q.u, v, lu: q.lu + 6.0, lv: (mezza + GRONDA) * l, ..DRITTO }, nero);
        }
        // comignolo sul colmo
        if p.stile != Stile::Pubblico && hash(p.seme + 9.0) > 0.45 {
            let a = self.fronte.lu * (0.2 + 0.6 * hash(p.seme + 4.0));
            let o = add(self.fronte.p(a, p.h + mezza * PENDE - 7.0), mul(self.dentro, mezza - 5.0));
            // da sotto lo nascondono le falde
            if fondo(c, o) > 6.0 && (c.cam[2] > o[2] || !self.davanti) || self.sopra_gronda(c, o) {
                let muro = p.muro;
                cubo(fr, c, sky, o, self.fronte.u, self.dentro, [9.0, 9.0, 21.0], self.tetto[0], nero, |_, _| muro);
            }
        }
    }

    /// Quel punto spunta sopra il bordo del tetto, visto dalla strada?
    fn sopra_gronda(&self, c: &Camera, o: V3) -> bool {
        let g = self.fronte.p(self.fronte.lu / 2.0, self.p.h);
        let lon = |q: V3| (q[0] - c.cam[0]).hypot(q[1] - c.cam[1]).max(1.0);
        fondo(c, o) > 6.0 && (o[2] - c.cam[2]) / lon(o) > (g[2] - c.cam[2]) / lon(g)
    }

    /// Il tetto piano: la terrazza di un condominio col vano scale, o le lamiere di un capannone.
    fn terrazza(&self, fr: &mut Frame, c: &Camera, sky: Sky, nero: u32) {
        let (p, w, l) = (&self.p, self.fronte.lu, self.prof);
        let q = Piano { o: self.fronte.p(0.0, p.h), v: self.dentro, lv: l, terra: None, ..self.fronte };
        if q.davanti(c) {
            let cap = p.stile == Stile::Capannone;
            let bordo = shade(p.muro, if cap { 0.92 } else { 1.2 });
            let piano = [0xb9b2a4, 0xa9a69e, 0xb08a72][(hash(p.seme + 3.0) * 3.0) as usize % 3];
            riempi(fr, c, sky, &q, |u, v, k| {
                let e = u.min(w - u).min(v).min(l - v);
                if e < 5.0 {
                    return bordo;
                }
                if cap {
                    // lucernari a nastro fra le lamiere
                    return if modp(u, 90.0) > 66.0 && e > 22.0 {
                        VETRO2
                    } else if k < 6.0 && modp(u, 12.0) < 2.0 {
                        0x9aa2a8
                    } else {
                        0xacb4ba
                    };
                }
                if e < 9.0 {
                    return shade(piano, 0.78);
                }
                if hash((u / 6.0).floor() * 31.0 + (v / 6.0).floor()) > 0.86 {
                    shade(piano, 0.93)
                } else {
                    piano
                }
            });
            contorno(fr, c, &q, nero);
            if !cap && w > 60.0 {
                let o = q.p(w * (0.2 + 0.4 * hash(p.seme + 5.0)), l * 0.42);
                let muro = p.muro;
                cubo(fr, c, sky, o, q.u, self.dentro, [30.0, 26.0, 24.0], shade(piano, 1.12), nero, |_, _| muro);
            }
        }
    }

    /// Il tetto della chiesa, col colmo dalla facciata al fondo, e il campanile che ne esce.
    fn navata(&self, fr: &mut Frame, c: &Camera, sky: Sky, nero: u32) {
        let (p, w, h) = (&self.p, self.fronte.lu, self.p.h - SPALLA);
        let pende = SPALLA / (w / 2.0);
        let l = 1f64.hypot(pende);
        let u = self.fronte.u;
        for (o, a, b) in
            [(self.retro.p(w, h), mul(self.dentro, -1.0), u), (self.fronte.p(w, h), self.dentro, mul(u, -1.0))]
        {
            let v = mul([b[0], b[1], pende], 1.0 / l);
            self.falda(fr, c, sky, &Piano { o, u: a, v, lu: self.prof, lv: w / 2.0 * l, ..DRITTO }, nero);
        }
        let o = add(self.fronte.p(w - 40.0, h + 10.0), mul(self.dentro, self.prof * 0.5));
        let (base, su) = (shade(p.muro, 0.86), 200.0 - h);
        cubo(fr, c, sky, o, u, self.dentro, [40.0, 40.0, su], self.tetto[0], nero, |u, v| {
            if v > su - 50.0 && v < su - 20.0 && (u - 20.0).abs() < 10.0 {
                0x3a322c
            } else if modp(v, 40.0) < 3.0 {
                0xf0e8d4
            } else {
                base
            }
        });
    }

    fn fronte(&self, fr: &mut Frame, c: &Camera, sky: Sky, notte: bool, nero: u32) {
        let p = &self.p;
        let q = &self.fronte;
        let w = q.lu;
        let muro = p.muro;
        let zocc = shade(muro, 0.82);
        let chiaro = shade(muro, 1.35);
        let imp = [0x4f7f4a, 0x5a7f98, 0x8a5a3c, 0x3f6a58][(hash(p.seme + 2.0) * 4.0) as usize % 4];
        let gen = p.negozio.as_ref().and_then(|n| genere(&n.0));
        // finestre: una ogni 26-30 unità, centrate
        let nf = (w / 29.0).floor().max(1.0);
        let pf = w / nf;
        let seme = p.seme;
        let balconi = p.stile == Stile::Moderno;
        let capannone = p.stile == Stile::Capannone;
        let pubblico = p.stile == Stile::Pubblico;
        let acceso = move |a: f64, b: f64| notte && hash(seme * 13.0 + a * 7.0 + b) > 0.5;
        let porta = (hash(seme + 6.0) * nf).floor();
        riempi(fr, c, sky, q, |u, v, k| {
            if capannone {
                // lamiera, portone e finestre a nastro in alto
                if v < 8.0 {
                    return 0x8a8c8c;
                }
                let m = modp(u, 150.0);
                if v < 50.0 && m > 50.0 && m < 100.0 {
                    return if modp(v, 6.0) < 1.2 { 0x5a6470 } else { 0x74808c };
                }
                if v > 56.0 && v < 66.0 {
                    return if acceso((u / 20.0).floor(), 0.0) { EM | 0xffe7a6 } else { VETRO2 };
                }
                return if k < 4.0 && modp(u, 9.0) < 1.6 { shade(muro, 0.9) } else { muro };
            }
            let col = (u / pf).floor();
            let x = u - col * pf - pf / 2.0;
            if v > p.h - 5.0 {
                return chiaro;
            }
            if v < PT {
                if let Some(g) = &gen {
                    // vetrina: fascia dell'insegna, tenda, vetro con la merce, porta
                    let bx = 4.0;
                    if u < bx || u > w - bx {
                        return if v < 34.0 { zocc } else { muro };
                    }
                    if v > 29.0 && v < 39.0 {
                        return if notte { EM | g.fascia } else { g.fascia };
                    }
                    if v >= 39.0 {
                        return shade(g.fascia, 0.7);
                    }
                    if v > 21.0 {
                        // la tenda: righe del suo colore, orlo smerlato
                        let r = modp(u, 13.0) < 6.5;
                        if v > 23.0 || modp(u, 6.5) > 1.6 {
                            return if r { g.tenda[0] } else { g.tenda[1] };
                        }
                    }
                    if v < 5.0 {
                        return shade(g.fascia, 0.6);
                    }
                    let pd = w * 0.72;
                    if u > pd && u < pd + 15.0 {
                        if u < pd + 1.8 || u > pd + 13.2 {
                            return shade(g.fascia, 0.75);
                        }
                        return if notte { EM | 0xffd890 } else { 0x7a94ac };
                    }
                    if modp(u - bx, 34.0) < 2.0 {
                        return shade(g.fascia, 0.75);
                    }
                    if v < 14.0 && k < 6.0 {
                        let i = (u / 4.6).floor();
                        let h = 7.0 + hash(i * 3.0 + seme) * 6.0;
                        if v < h && modp(u, 4.6) > 0.7 {
                            let m = g.merce[(hash(i + seme * 5.0) * 3.0) as usize % 3];
                            return if notte { LT | m } else { m };
                        }
                    }
                    return if notte { EM | 0xffe2a0 } else { 0xa8c4d8 };
                }
                if v < 6.0 {
                    return shade(zocc, 0.86);
                }
                let _ = k;
                if col == porta && x.abs() < 8.0 && v < 28.0 {
                    return if x.abs() > 6.6 || v > 26.4 {
                        chiaro
                    } else if x.abs() < 0.7 {
                        0x3a2416
                    } else {
                        0x6a452c
                    };
                }
                if pubblico && x.abs() < 9.0 && v < 30.0 {
                    return if acceso(col, 9.0) { EM | 0xffe2a0 } else { VETRO2 };
                }
                if balconi && col != porta && x.abs() < 9.0 && v < 25.0 && hash(seme + col) > 0.45 {
                    // box e garage
                    return if modp(v, 5.0) < 1.0 { 0x7c8288 } else { 0x9ca2a8 };
                }
                if x.abs() < 6.0 && v > 11.0 && v < 27.0 && col != porta {
                    return if acceso(col, 1.0) { EM | 0xffc86a } else { VETRO };
                }
                return if p.stile == Stile::Storico && v < 36.0 && k < 4.0 && modp(v, 9.0) < 1.0 {
                    shade(zocc, 0.93)
                } else {
                    zocc
                };
            }
            if v < PT + 2.4 {
                return chiaro;
            }
            let fl = ((v - PT) / PIANO).floor();
            let z = v - PT - fl * PIANO;
            if balconi {
                // balconi larghi, ringhiera chiara, porta finestra e tapparella
                let conb = hash(seme * 3.0 + col) > 0.35;
                if conb {
                    if z < 2.6 {
                        return 0xe8e4da;
                    }
                    if z < 12.0 && x.abs() < pf * 0.46 {
                        let ferro = hash(seme + 8.0) > 0.5;
                        return if !ferro {
                            shade(muro, 1.18)
                        } else if modp(u, 3.0) < 1.1 || z > 10.6 {
                            0x6a7078
                        } else {
                            shade(muro, 0.7)
                        };
                    }
                }
                if x.abs() < 7.5 && z > if conb { 2.0 } else { 9.0 } && z < 27.0 {
                    let giu = hash(seme * 5.0 + col * 11.0 + fl * 3.0);
                    if z > 27.0 - giu * 13.0 {
                        return if modp(z, 2.4) < 0.8 { 0xb8b0a0 } else { 0xcfc8b8 };
                    }
                    return if acceso(col, fl) { EM | 0xffe7a6 } else { VETRO };
                }
                return muro;
            }
            // finestra con persiane e davanzale
            let (mz, ma) = (8.0, 27.0);
            if x.abs() < 5.4 && z > mz && z < ma {
                if x.abs() < 0.5 {
                    return 0xe8e2d4;
                }
                return if acceso(col, fl) { EM | 0xffe7a6 } else { VETRO };
            }
            let ap = hash(seme * 9.0 + col * 5.0 + fl);
            if ap > 0.18 && x.abs() >= 5.4 && x.abs() < 10.4 && z > mz && z < ma {
                return if modp(z, 3.0) < 1.0 { shade(imp, 0.8) } else { imp };
            }
            if x.abs() < 7.0 && z > mz - 2.4 && z <= mz {
                return chiaro;
            }
            muro
        });
        filo(fr, c, q.p(0.0, 0.0), q.p(0.0, q.lv), nero);
        filo(fr, c, q.p(w, 0.0), q.p(w, q.lv), nero);
        filo(fr, c, q.p(0.0, 0.0), q.p(w, 0.0), nero);
        filo(fr, c, q.p(0.0, q.lv), q.p(w, q.lv), nero);
        if let (Some(g), Some((k, n))) = (gen, &p.negozio) {
            let nome = if n.is_empty() { g.parola } else { n.as_str() };
            let let_ = luce(if notte { EM | g.lettere } else { g.lettere }, sky);
            scritta(fr, c, q, 29.0, 39.0, nome, let_);
            match k.as_str() {
                "farmacia" => croce(fr, c, q, sky, 0x18a050),
                "tabacchi" => bandiera(fr, c, q, sky, "T", 0x1c2a52, 0xf4f6f8),
                "hotel" => bandiera(fr, c, q, sky, "H", 0x8a2f3a, 0xffeebc),
                _ => {}
            }
        } else if !p.scritta.is_empty() {
            scritta(fr, c, q, 34.0, 44.0, &p.scritta, luce(0x3a2c20, sky));
        }
    }

    fn chiesa(&self, fr: &mut Frame, c: &Camera, sky: Sky, notte: bool, nero: u32) {
        let p = &self.p;
        let q = &self.fronte;
        let w = q.lu;
        // facciata a capanna: marmo chiaro con fasce, rosone e portale
        let spalla = p.h - SPALLA;
        riempi(fr, c, sky, q, |u, v, _| {
            let x = (u - w / 2.0).abs();
            if v > spalla && v > p.h - x * SPALLA / (w / 2.0) {
                return 0;
            }
            if v > spalla && v > p.h - 5.0 - x * SPALLA / (w / 2.0) {
                return 0xc8b898;
            }
            let r = x.hypot(v - 76.0);
            if r < 13.0 {
                return if r > 10.5 {
                    0xc8b898
                } else if notte {
                    EM | 0xffc86a
                } else {
                    0x4a5a78
                };
            }
            if x < 13.0 && v < 36.0 || x.hypot(v - 36.0) < 13.0 {
                return if x > 10.0 { 0xc8b898 } else { 0x5a3a24 };
            }
            if v < 6.0 {
                return 0xb8ac94;
            }
            if modp(v, 18.0) < 3.4 {
                0x9ab0a0
            } else {
                0xf2ead6
            }
        });
        let pt = [q.p(0.0, 0.0), q.p(0.0, spalla), q.p(w / 2.0, p.h), q.p(w, spalla), q.p(w, 0.0)];
        for e in pt.windows(2) {
            filo(fr, c, e[0], e[1], nero);
        }
        if let Some(v) = vedi(c, q.p(w / 2.0, p.h)) {
            let k = (c.f / v[2] * 14.0).round().max(3.0) as i64;
            let (x, y) = (v[0] as i64, v[1] as i64 - k);
            fr.rect(x, y, 1, k, nero);
            fr.rect(x - k / 3, y + k / 3, k / 3 * 2 + 1, 1, nero);
        }
    }
}

/// La croce verde della farmacia, sporgente e accesa.
fn croce(fr: &mut Frame, c: &Camera, q: &Piano, sky: Sky, col: u32) {
    let Some(v) = vedi(c, q.p(q.lu * 0.92, 56.0)) else { return };
    let k = (c.f / v[2] * 5.0).round().clamp(1.0, 6.0) as i64;
    let (x, y) = (v[0].round() as i64, v[1].round() as i64);
    let (bi, ve) = (luce(EM | 0xf4fff8, sky), luce(EM | col, sky));
    for (e, c) in [(1, bi), (0, ve)] {
        fr.rect(x - k / 2 - e, y - k - k / 2 - e, k + 2 * e, 3 * k + 2 * e, c);
        fr.rect(x - k - k / 2 - e, y - k / 2 - e, 3 * k + 2 * e, k + 2 * e, c);
    }
}

/// Un'insegna a bandiera con una lettera.
fn bandiera(fr: &mut Frame, c: &Camera, q: &Piano, sky: Sky, l: &str, bg: u32, fg: u32) {
    let Some(v) = vedi(c, q.p(q.lu * 0.92, 56.0)) else { return };
    let grande = c.f / v[2] > 0.62;
    let (x, y) = (v[0].round() as i64, v[1].round() as i64);
    let (w, h) = if grande { (9, 11) } else { (5, 7) };
    fr.rect(x - w / 2 - 1, y - h / 2 - 1, w + 2, h + 2, luce(EM | fg, sky));
    fr.rect(x - w / 2, y - h / 2, w, h, luce(EM | bg, sky));
    if grande {
        super::testo::scrivi(fr, l, x - 2, (y - 3) as f64, luce(EM | fg, sky), 1, 0.0);
    } else {
        fr.text(l, x - 1, y - 2, luce(EM | fg, sky), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sol::Sky;
    use crate::strada::colori::Stagione;
    use crate::strada::{Modo, Strada};

    fn paese(piani: u32) -> Strada {
        // case dalle due parti di un rettilineo che poi gira
        let v: Vec<String> =
            (0..60).map(|k| format!("[{},{},15,{piani}]", 20 + k * 16, if k % 2 == 0 { 14 } else { -14 })).collect();
        let j = format!(
            r#"{{"da":"A","a":"B","m":1000,"x":[0,500,1000],"y":[0,0,300],
            "pezzi":[{{"da":0,"a":1000,"t":"locale","c":1,"lim":50,"urb":1}}],"palazzi":[{}]}}"#,
            v.join(",")
        );
        Strada::new(Tratto::da_json(&j).unwrap(), Sky::Day, Stagione::Estate)
    }

    #[test]
    fn fra_i_palazzi_alti_non_c_e_il_prato() {
        for (piani, citta) in [(5, true), (1, false)] {
            let st = paese(piani);
            assert_eq!(fitti(&st.t, 500, 12.0)[250], citta);
        }
    }

    #[test]
    fn le_case_sono_chiuse_da_tutte_le_parti() {
        let mut st = paese(4);
        let m = 300.0;
        st.passo(m, 0.1);
        let mut c = st.cinepresa(Modo::Alto, "mono", 1, 180, 216, 0.0);
        let k = st.palazzi.iter().position(|p| p.sinistra && p.s0 > st.u(m + 40.0)).unwrap();
        let p = &st.palazzi[k];
        let tav = st.tavolozza(0).clone();
        // dalla strada si vede il fronte, da dietro il retro; davanti ai mezzi solo attraverso il velo
        let (_, f) = Facciata::new(p, &st.geo, &c, &tav, [false; 2], 1e9, false).unwrap();
        assert!(f.davanti && !f.retro.davanti(&c));
        let dietro = st.geo.pt(p.s0 - 900.0, p.d + 300.0);
        c.cam = [dietro.x, dietro.y, c.cam[2]];
        assert!(Facciata::new(p, &st.geo, &c, &tav, [false; 2], 1e9, false).is_none());
        let (_, f) = Facciata::new(p, &st.geo, &c, &tav, [false; 2], 1e9, true).unwrap();
        assert!(!f.davanti && f.retro.davanti(&c) && f.pieno < 0.3);
    }
}
