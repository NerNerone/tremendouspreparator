//! Il pilota dell'armadietto: cappelli, torso, accessori, pantaloni e scarpe, più capigliatura (vedi
//! [`super::capelli`]), tinta dei capelli e pelle. Gli stessi
//! pezzi si adattano a tutte le pose (in sella, al volante, in caduta, di corsa, in piedi) perché
//! sono disegnati attorno alle ossa che la posa dà: bacino, spalle, testa, ginocchia, piedi.
//!
//! Il capo 0 di ogni posto è «di serie»: nessun cambiamento, il pilota resta quello del mezzo.
//! Gli elenchi si allungano solo in fondo e gli id non si riusano: viaggiano nella squadra e nei
//! backup. Un id sconosciuto (versione più nuova) vale «di serie».

use super::pilota::{Posa, G_BUSTO, G_TESTA, PELLE_DI_SERIE};
use super::*;

/// I posti dell'armadietto, dall'alto in basso.
pub const CAPPELLO: usize = 0;
pub const TORSO: usize = 1;
pub const ACCESSORIO: usize = 2;
pub const PANTALONI: usize = 3;
pub const SCARPE: usize = 4;
pub const CAPELLI: usize = 5;
pub const TINTA: usize = 6;
pub const PELLE: usize = 7;
/// Quanti posti; i primi [`VESTITI`] si tolgono, gli altri sono il pilota stesso.
pub const N: usize = 8;
pub const VESTITI: usize = 5;

/// Quello che il pilota porta sulla testa: in prima persona sparisce con lei, ma non conta per
/// la posizione degli occhi.
pub const G_COPRICAPO: i32 = 62;

/// Id e nome dei capi di ogni posto.
pub const CAPI: [&[(&str, &str)]; N] = [
    &[
        ("", "Di serie"),
        ("nudo", "Senza casco"),
        ("berretto", "Berretto"),
        ("lana", "Cuffia di lana"),
        ("cowboy", "Cowboy"),
        ("cilindro", "Cilindro"),
        ("cuoco", "Da cuoco"),
        ("corona", "Corona"),
        ("laurea", "Tocco di laurea"),
        ("mago", "Da mago"),
        ("cantiere", "Da cantiere"),
        ("natale", "Babbo Natale"),
        ("paglia", "Di paglia"),
        ("pirata", "Da pirata"),
        ("fedora", "Fedora"),
        ("marinaio", "Da marinaio"),
        ("festa", "Da festa"),
    ],
    &[
        ("", "Di serie"),
        ("maglietta", "Maglietta"),
        ("felpa", "Felpa"),
        ("hawaii", "Camicia a fiori"),
        ("pelle", "Giacca di pelle"),
        ("smoking", "Smoking"),
        ("camice", "Camice"),
        ("righe", "Maglia a righe"),
        ("piumino", "Piumino"),
        ("canotta", "Canotta"),
        ("scheletro", "Scheletro"),
        ("armatura", "Armatura"),
        ("completo", "Completo blu"),
        ("oversize", "Maglia larga"),
        ("aperta", "Camicia aperta"),
        ("marinaio", "Da marinaio"),
        ("pelo", "Felpa col pelo"),
    ],
    &[
        ("", "Niente"),
        ("zaino", "Zaino"),
        ("sciarpa", "Sciarpa"),
        ("mantello", "Mantello"),
        ("occhiali", "Occhiali da sole"),
        ("cuffie", "Cuffie"),
        ("stetoscopio", "Stetoscopio"),
        ("collana", "Catena d'oro"),
        ("ali", "Ali"),
        ("jetpack", "Jetpack"),
        ("palloncino", "Palloncino"),
        ("chitarra", "Chitarra"),
        ("salvagente", "Salvagente"),
        ("collo-bianche", "Cuffie al collo"),
        ("collo-nere", "Cuffie nere"),
        ("leccalecca", "Leccalecca"),
    ],
    &[
        ("", "Di serie"),
        ("jeans", "Jeans"),
        ("bermuda", "Bermuda"),
        ("mimetici", "Mimetici"),
        ("sportivi", "Sportivi"),
        ("eleganti", "Eleganti"),
        ("kilt", "Kilt"),
        ("pigiama", "Pigiama"),
        ("zampa", "A zampa"),
        ("costume", "Costume"),
        ("scheletro", "Scheletro"),
        ("armatura", "Armatura"),
        ("completo", "Completo blu"),
        ("larghi", "Neri larghi"),
        ("cintura", "Con cintura"),
    ],
    &[
        ("", "Di serie"),
        ("ginnastica", "Da ginnastica"),
        ("corsa", "Da corsa"),
        ("cowboy", "Stivali cowboy"),
        ("gomma", "Stivali di gomma"),
        ("infradito", "Infradito"),
        ("pattini", "Pattini"),
        ("eleganti", "Eleganti"),
        ("coniglio", "Pantofole coniglio"),
        ("pinne", "Pinne"),
        ("tacchi", "Tacchi"),
    ],
    super::capelli::STILI,
    super::capelli::TINTE,
    &[
        ("", "Di serie"),
        ("porcellana", "Porcellana"),
        ("rosata", "Rosata"),
        ("olivastra", "Olivastra"),
        ("ambrata", "Ambrata"),
        ("bronzo", "Bronzo"),
        ("mogano", "Mogano"),
        ("ebano", "Ebano"),
        ("alieno", "Verde alieno"),
        ("blu", "Blu"),
        ("viola", "Viola"),
        ("rossa", "Diavolo"),
        ("zombi", "Zombi"),
        ("argento", "Argento"),
        ("oro", "Oro"),
    ],
];

/// Bit della variante di un modello occupati dagli abiti: sei per posto, dopo «senza pilota»
/// (bit 0) e «in piedi» (bit 1). Così gli abiti entrano da soli in ogni chiave dei disegni.
const BIT: u32 = 6;
const DA: u32 = 2;
/// Variante di «Stile Carletto»: il pilota fermo in piedi (armadietto).
pub const IN_PIEDI: u64 = 2;

/// Gli abiti scelti: per ogni posto il numero del capo in [`CAPI`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Abiti {
    pub capi: [u8; N],
    /// fotogramma (0..8), per quello che sventola
    pub f: u8,
    /// fermo in piedi: niente vento, mantello e sciarpa cadono dritti
    pub fermo: bool,
    /// il pilota è sceso: sul mezzo non c'è nessuno
    pub via: bool,
}

impl Abiti {
    /// Dalla scelta salvata o ricevuta («cowboy,felpa,,jeans»).
    pub fn leggi(s: &str) -> Abiti {
        let mut capi = [0; N];
        for ((n, elenco), id) in capi.iter_mut().zip(CAPI).zip(s.split(',')) {
            *n = elenco.iter().position(|(k, _)| *k == id).unwrap_or(0) as u8;
        }
        Abiti { capi, ..Default::default() }
    }
    /// Come si salva e si manda; le code vuote non si scrivono.
    pub fn scrivi(self) -> String {
        let ids: Vec<&str> = (0..N).map(|p| CAPI[p].get(self.capi[p] as usize).map_or("", |k| k.0)).collect();
        ids.join(",").trim_end_matches(',').to_string()
    }
    /// La variante da dare al modello.
    pub fn variante(self) -> u64 {
        self.capi.iter().enumerate().fold(0, |v, (i, n)| v | (*n as u64) << (DA + BIT * i as u32))
    }
    pub(crate) fn da(v: u64, f: u32) -> Abiti {
        let mut capi = [0; N];
        for (i, n) in capi.iter_mut().enumerate() {
            let k = v >> (DA + BIT * i as u32) & ((1 << BIT) - 1);
            *n = if (k as usize) < CAPI[i].len() { k as u8 } else { 0 };
        }
        Abiti { capi, f: (f % 8) as u8, fermo: v & IN_PIEDI != 0, via: v & 1 != 0 }
    }
    /// Senza niente addosso oltre a quello di serie (pelle e capelli non contano).
    pub fn svestito(self) -> bool {
        self.capi[..VESTITI] == [0; VESTITI]
    }
    /// Toglie i vestiti e tiene pelle e capelli.
    pub fn spoglia(mut self) -> Abiti {
        self.capi[..VESTITI].fill(0);
        self
    }
    /// Il colore della pelle.
    pub(crate) fn pelle(self) -> u32 {
        match self.id(PELLE) {
            "porcellana" => 0xf8dcca,
            "rosata" => 0xf0b8a0,
            "olivastra" => 0xc89a68,
            "ambrata" => 0xb47a4a,
            "bronzo" => 0x94603a,
            "mogano" => 0x754428,
            "ebano" => 0x523020,
            "alieno" => 0x72c850,
            "blu" => 0x4a90e0,
            "viola" => 0xa868d8,
            "rossa" => 0xd8403a,
            "zombi" => 0x9aa886,
            "argento" => 0xb4bcc8,
            "oro" => 0xeab830,
            _ => PELLE_DI_SERIE,
        }
    }
    /// Il capo di un posto cambiato (quelli che non esistono valgono «di serie»).
    pub fn con(mut self, posto: usize, capo: usize) -> Abiti {
        if posto < N {
            self.capi[posto] = if capo < CAPI[posto].len() { capo as u8 } else { 0 };
        }
        self
    }
    pub(crate) fn id(self, posto: usize) -> &'static str {
        CAPI[posto][self.capi[posto] as usize].0
    }
    fn q(self) -> f64 {
        self.f as f64 / 8.0
    }
}

pub(crate) const BIANCO: Pal = p3(0xffffff, 0xeef0f4, 0xaab0bc);
pub(crate) const NERO: Pal = p3(0x4a4c56, 0x24252b, 0x101114);
const ORO: Pal = p3(0xfff0a0, 0xf2c230, 0x9a7010);
const ACCIAIO: Pal = p3(0xf4f7fb, 0xaeb6c4, 0x626a7a);
pub(crate) const ROSSO: Pal = p3(0xff8078, 0xdc3a34, 0x861c1c);
const CUOIO: Pal = p3(0xc08a58, 0x8a5a32, 0x4e3018);
/// Il blu del completo.
const NOTTE: Pal = p3(0x4a5880, 0x202a4a, 0x0e1326);
const AVION: Pal = p3(0xc0d8ee, 0x8fb0d0, 0x587898);
const MARINA: Pal = p3(0x5a90dc, 0x2458a8, 0x12305e);
const PELO: Pal = p3(0xfffaf0, 0xe8dcc8, 0xa89a84);
const PAGLIA: Pal = p3(0xffecb0, 0xe8c878, 0xa07c38);

fn fra(a: V3, b: V3, t: f64) -> V3 {
    add(a, mul(sub(b, a), t))
}
/// Numero a caso ma sempre uguale per una casella (fantasie delle stoffe).
fn caso(a: f64, b: f64) -> u32 {
    let h = (a.floor() as i64 as u32).wrapping_mul(0x9e37_79b1) ^ (b.floor() as i64 as u32).wrapping_mul(0x85eb_ca77);
    (h ^ h >> 13).wrapping_mul(0xc2b2_ae35) >> 16
}

// —— stoffe ——

/// Fiori a file sfalsate, uno per casella: 1 i petali, 2 il cuore, 3 una foglia, 0 il fondo.
fn fiore(u: f64, v: f64) -> u8 {
    let x = modp(u + 0.5 * modp(v.floor(), 2.0), 1.0) - 0.5;
    let y = modp(v, 1.0) - 0.5;
    let d = hypot(x, y);
    match () {
        _ if d < 0.15 => 2,
        _ if d < 0.36 => 1,
        _ if abs(x) > 0.36 && abs(y) < 0.2 => 3,
        _ => 0,
    }
}

/// Il colore del torso in un punto: `t` dal bacino (-1) alle spalle (1), `y` di lato, `x` davanti.
fn stoffa_torso(id: &str, c: u32, pelle: u32, t: f64, y: f64, x: f64) -> Option<Pal> {
    let davanti = x > 0.0;
    Some(match id {
        "maglietta" => {
            // un fulmine del colore del mezzo sul petto: due punte sfalsate
            let u = (t - 0.06) / 0.52;
            let su = u > -0.1 && u < 1.0 && abs(y - u * 0.34) < 0.18;
            let giu = u < 0.14 && u > -1.0 && abs(y - 0.2 - u * 0.34) < 0.22 * (1.0 + u);
            if davanti && (su || giu) {
                pal(c)
            } else {
                BIANCO
            }
        }
        "felpa" => {
            if davanti && t < -0.05 && t > -0.42 && abs(y) < 0.55 {
                pal_k(shade(c, 0.78), 1.2, 0.7)
            } else if davanti && t > 0.35 && abs(abs(y) - 0.18) < 0.07 {
                BIANCO
            } else {
                pal(c)
            }
        }
        "hawaii" => match fiore(y * 1.7, t * 1.7 + 0.2) {
            1 => BIANCO,
            2 => p3(0xfff8c0, 0xffd84a, 0xb88a18),
            3 => p3(0x8ae0a0, 0x36a860, 0x186038),
            _ => p3(0xff8a7a, 0xe8483c, 0x8c2020),
        },
        "pelle" => {
            if davanti && abs(y) < 0.09 {
                ACCIAIO
            } else if davanti && t > 0.45 && abs(y) < 0.5 {
                p3(0x7a5a48, 0x4a3226, 0x281a12)
            } else {
                p3(0x8a6048, 0x553626, 0x2c1a12)
            }
        }
        "smoking" => {
            if davanti && t > -0.1 && abs(y) < 0.14 + (t + 0.1) * 0.42 {
                BIANCO
            } else {
                NERO
            }
        }
        "camice" => {
            if davanti && t > 0.1 && abs(y) < (t - 0.1) * 0.6 {
                p3(0xa0d8f0, 0x5aa8d0, 0x2c6888)
            } else if davanti && (abs(y) < 0.05 || (abs(y + 0.55) < 0.2 && abs(t + 0.08) < 0.04)) {
                // l'abbottonatura e il bordo del taschino
                p3(0xc8ccd6, 0xb0b6c2, 0x808692)
            } else if davanti && abs(y + 0.5) < 0.07 && t > -0.08 && t < 0.14 {
                // la penna
                p3(0x9ac0ff, 0x3a78e0, 0x1c448c)
            } else {
                BIANCO
            }
        }
        "righe" => {
            if modp(t * 3.2, 1.0) < 0.5 {
                p3(0x6a86c8, 0x2c4a94, 0x162654)
            } else {
                BIANCO
            }
        }
        "piumino" => {
            if modp(t * 2.8 + 0.1, 1.0) < 0.2 {
                p3(0xd87a28, 0xb0580f, 0x6e3408)
            } else {
                p3(0xffc078, 0xf58a24, 0xa85210)
            }
        }
        "canotta" => {
            if t > 0.5 && (abs(y) > 0.72 || (abs(y) < 0.34 && davanti)) {
                pal(pelle)
            } else if davanti && t < 0.35 && t > -0.35 && abs(y) < 0.34 && abs(y) > 0.12 {
                BIANCO
            } else {
                pal(c)
            }
        }
        "scheletro" => {
            if abs(y) < 0.14 || (t > -0.3 && t < 0.72 && modp(t * 4.2, 1.0) < 0.42 && abs(y) < 0.8) {
                BIANCO
            } else {
                NERO
            }
        }
        "armatura" => {
            if modp(t * 2.0, 1.0) < 0.12 || (davanti && abs(y) < 0.06) {
                p3(0x9aa2b2, 0x6a7282, 0x3a4252)
            } else {
                ACCIAIO
            }
        }
        "completo" => {
            // camicia bianca e cravatta rossa nello scollo, risvolti un po' più chiari
            let w = 0.12 + (t + 0.2) * 0.42;
            if davanti && t > -0.2 && abs(y) < 0.1 + (0.3 - t).clamp(0.0, 0.5) * 0.1 {
                ROSSO
            } else if davanti && t > -0.2 && abs(y) < w {
                BIANCO
            } else if davanti && t > -0.2 && abs(y) < w + 0.13 {
                p3(0x6a7aa8, 0x344270, 0x18203c)
            } else {
                NOTTE
            }
        }
        "oversize" => {
            // una stella stampata di lato
            let (u, w) = ((y + 0.36) / 0.4, (t + 0.16) / 0.38);
            if davanti && abs(u).powf(0.7) + abs(w).powf(0.7) < 1.0 {
                BIANCO
            } else {
                AVION
            }
        }
        "aperta" => {
            if davanti && t > 0.72 && abs(y) < 0.3 {
                pal(pelle)
            } else if davanti && abs(y) < 0.34 {
                p3(0x8e98ac, 0x646e84, 0x424a5c)
            } else if davanti && abs(y) < 0.44 {
                p3(0xd4dae4, 0xbcc4d0, 0x868e9e)
            } else {
                BIANCO
            }
        }
        "marinaio" => {
            // il colletto: a punta davanti, quadrato dietro, orlato di blu
            let orlo = if davanti { abs(y) - (t - 0.05) * 0.95 } else { 0.32 - t };
            if t > 0.0 && abs(orlo) < 0.09 {
                MARINA
            } else if davanti && t > 0.6 && abs(y) < 0.24 {
                pal(pelle)
            } else {
                BIANCO
            }
        }
        "pelo" => {
            if davanti && t > 0.25 && abs(y) < (t - 0.25) * 0.8 {
                p3(0xf09050, 0xc85a20, 0x78300c)
            } else if davanti && abs(y) < 0.07 {
                ACCIAIO
            } else if davanti && t < -0.05 && t > -0.45 && abs(abs(y) - 0.5) < 0.07 {
                p3(0x34383f, 0x1a1c22, 0x0c0d10)
            } else {
                p3(0x5a606c, 0x2f333c, 0x17191e)
            }
        }
        _ => return None,
    })
}

/// Il colore dei pantaloni: `s` dal bacino (0) alla caviglia (1), `y` di lato, `x` davanti.
fn stoffa_gamba(id: &str, c: u32, s: f64, y: f64, x: f64) -> Option<Pal> {
    // quanto si è lontani dalla cucitura di fianco (radianti)
    let ang = y.atan2(x);
    let cucitura = abs(abs(ang) - PI / 2.0);
    Some(match id {
        "jeans" => {
            if s > 0.9 {
                p3(0xb8cce8, 0x86a4cc, 0x4c6890)
            } else if cucitura < 0.09 {
                p3(0xe0b060, 0xb88838, 0x705020)
            } else {
                p3(0x7a9cd0, 0x3f629c, 0x223a64)
            }
        }
        "bermuda" => match fiore((y + x) * 0.95, s * 5.4 + 0.45) {
            1 => BIANCO,
            2 => p3(0xfff8c0, 0xffd84a, 0xb88a18),
            _ => p3(0x8ae8e0, 0x2fb0aa, 0x186a68),
        },
        "mimetici" => match caso(s * 9.0, (y + x * 0.6) * 1.7 + 50.0) % 4 {
            0 => p3(0x6a7048, 0x464c2c, 0x282c18),
            1 => p3(0xb0a070, 0x8a7a4c, 0x544a2c),
            _ => p3(0x90a060, 0x66763c, 0x3a4622),
        },
        "sportivi" => {
            if cucitura < 0.3 {
                BIANCO
            } else {
                ROSSO
            }
        }
        "eleganti" => {
            if x > 0.8 && abs(y) < 0.2 {
                p3(0x6a6e7c, 0x484c58, 0x282a32)
            } else {
                p3(0x50545f, 0x2c2e36, 0x16171b)
            }
        }
        "kilt" => {
            let (a, b_) = (modp(s * 7.0, 1.0) < 0.3, modp((y + x) * 1.4 + 0.2, 1.0) < 0.3);
            match (a, b_) {
                (true, true) => p3(0xfff0a0, 0xe8c84a, 0x907820),
                (true, false) | (false, true) => p3(0x4a8a58, 0x245c34, 0x10341c),
                _ => p3(0xe86a5a, 0xb42a28, 0x681616),
            }
        }
        "pigiama" => {
            if modp(ang * 8.0 / TAU, 1.0) < 0.3 {
                BIANCO
            } else {
                p3(0xc0dcff, 0x86b4ee, 0x4a74aa)
            }
        }
        "zampa" => p3(0xd89af0, 0x9c4cc4, 0x5a2478),
        "costume" => {
            if cucitura < 0.25 {
                BIANCO
            } else {
                pal(c)
            }
        }
        "scheletro" => {
            if (abs(y) < 0.24 && x > -0.2) || abs(s - 0.5) < 0.06 {
                BIANCO
            } else {
                NERO
            }
        }
        "armatura" => {
            if abs(s - 0.5) < 0.05 {
                p3(0x9aa2b2, 0x6a7282, 0x3a4252)
            } else {
                ACCIAIO
            }
        }
        "completo" => NOTTE,
        "larghi" => {
            if cucitura < 0.08 {
                p3(0x5a5e68, 0x3c4048, 0x202226)
            } else {
                p3(0x484b54, 0x25272d, 0x111215)
            }
        }
        "cintura" => {
            if cucitura < 0.08 {
                p3(0x8a7048, 0x5c4828, 0x342812)
            } else {
                p3(0x5a7090, 0x2e405a, 0x182436)
            }
        }
        _ => return None,
    })
}

// —— pezzi del corpo vestiti ——
//
// Le misure sono in raggi della testa (`R`, mezza larghezza): così lo stesso capo va bene al
// pilota in piedi, in sella e al volante.

/// Quanta manica copre il braccio (1 fino al polso, 0 niente).
fn manica(id: &str) -> f64 {
    match id {
        "maglietta" | "hawaii" => 0.42,
        "marinaio" => 0.45,
        "oversize" => 0.55,
        "canotta" => 0.0,
        _ => 1.0,
    }
}
/// Quanto pantalone copre la gamba (1 fino alla caviglia).
fn gambale(id: &str) -> f64 {
    match id {
        "bermuda" => 0.6,
        "kilt" => 0.42,
        "costume" => 0.26,
        _ => 1.0,
    }
}
/// La giacca di serie: del colore del mezzo, con una fascia chiara sul petto.
fn serie_torso(c: u32, t: f64) -> Pal {
    if t > 0.0 && t < 0.36 {
        BIANCO
    } else {
        pal(c)
    }
}
/// I pantaloni di serie.
const TELA_SCURA: Pal = p3(0x565c70, 0x383c4e, 0x20222e);

/// Il riferimento del busto: origine alle spalle, alto lungo la schiena, in raggi della testa.
pub(crate) fn schiena(o: &Posa) -> Fm {
    Fm::su(o.sh, sub(o.sh, o.hip)).per(o.R)
}

/// Bacino e busto: un cuneo che si allarga dalla vita alle spalle, chiuso in alto da uno smusso.
pub(crate) fn busto(P: &mut Vec<Prim>, o: &Posa, ab: Abiti, c: u32) {
    let (ti, pi, pelle) = (ab.id(TORSO), ab.id(PANTALONI), ab.pelle());
    let f = Fm { o: o.hip, ..schiena(o) };
    let T = len(sub(o.sh, o.hip)) / o.R;
    // quanto è ampio il capo e dove arriva l'orlo
    let (k, orlo): (f64, f64) = match ti {
        "piumino" => (1.16, 0.0),
        "oversize" => (1.13, -0.3),
        "pelo" | "felpa" => (1.08, -0.12),
        "aperta" | "camice" => (1.04, -0.1),
        "armatura" => (1.06, 0.1),
        _ => (1.0, if pi.is_empty() { 0.1 } else { 0.24 }),
    };
    let bacino = f.fr(-0.42, [0.5, 0.95, 0.0], 0.34, [0.66, 1.06, 0.0], 0.25, TELA_SCURA).g(G_BUSTO);
    P.push(dl(bacino, f, move |L, n| {
        let (y, x) = (L[1] / 1.05, if n[0] > 0.4 { 0.9 } else { -0.4 });
        let tela = stoffa_gamba(pi, c, 0.05, y, x)?;
        let cinta = match pi {
            "costume" | "pigiama" => tela,
            "cintura" if x > 0.0 && abs(y) < 0.3 => ACCIAIO,
            "cintura" | "completo" | "larghi" => NERO,
            _ => CUOIO,
        };
        Some(if L[2] > if pi == "cintura" { -0.1 } else { 0.02 } { cinta } else { tela })
    }));
    let (z1, z2) = (T - 0.42, T + 0.12);
    let stoffa = move |L: V3, n: V3| {
        let t = (L[2] - 0.1) / (z2 - 0.1) * 2.0 - 1.0;
        if ti.is_empty() {
            return Some(serie_torso(c, t));
        }
        stoffa_torso(ti, c, pelle, t, L[1] / 1.36, if n[0] > 0.35 { 0.7 } else { -0.7 })
    };
    let (petto, collo) = ([0.84 * k.min(1.1), 1.46, 0.04], [0.5, 0.8, 0.04]);
    P.push(dl(f.fr(orlo, [0.66 * k, 1.08 * k, 0.0], z1, petto, 0.26, pal(c)).g(G_BUSTO), f, stoffa));
    P.push(dl(f.fr(z1, petto, z2, collo, 0.26, pal(c)).g(G_BUSTO), f, stoffa));
    // quello che sporge dal collo
    let q = schiena(o);
    match ti {
        "felpa" => P.push(
            q.fr(-0.5, [0.3, 0.6, -0.84], 0.34, [0.36, 0.86, -0.66], 0.2, pal_k(shade(c, 0.86), 1.25, 0.65)).g(G_BUSTO),
        ),
        "pelle" => {
            for sg in [-1.0, 1.0] {
                P.push(
                    q.a(0.42, 0.52 * sg, 0.0)
                        .gira(rot_x(-0.5 * sg))
                        .fr(-0.24, [0.42, 0.26, 0.0], 0.3, [0.3, 0.12, 0.0], 0.08, p3(0xa87a58, 0x6c4632, 0x382218))
                        .g(G_BUSTO),
                );
            }
        }
        "smoking" => {
            for sg in [-1.0, 1.0] {
                P.push(
                    q.a(0.86, 0.02 * sg, -0.3)
                        .gira(rot_x(-PI / 2.0 * sg))
                        .fr(0.0, [0.1, 0.08, 0.0], 0.38, [0.12, 0.2, 0.0], 0.03, ROSSO)
                        .g(G_COPRICAPO),
                );
            }
        }
        "piumino" => P.push(
            q.fr(0.0, [0.84, 1.0, 0.0], 0.36, [0.8, 0.92, 0.0], 0.3, p3(0xffc078, 0xf58a24, 0xa85210)).g(G_BUSTO),
        ),
        "armatura" => {
            for sg in [-1.0, 1.0] {
                P.push(
                    q.a(0.0, 1.62 * sg, -0.62)
                        .gira(rot_x(-0.28 * sg))
                        .fr(0.0, [0.66, 0.56, 0.0], 0.74, [0.44, 0.34, 0.0], 0.2, ACCIAIO)
                        .g(G_COPRICAPO),
                );
            }
        }
        "marinaio" => {
            P.push(q.a(0.9, 0.0, -0.66).gemma([0.18, 0.2, 0.18], ROSSO).g(G_COPRICAPO));
            for sg in [-1.0, 1.0] {
                P.push(
                    asta(q.p(0.9, 0.05 * sg, -0.74), q.p(0.92, 0.26 * sg, -1.4), 0.08 * o.R, 0.17 * o.R, ROSSO)
                        .g(G_COPRICAPO),
                );
            }
        }
        "pelo" => {
            // il cappuccio foderato, aperto sulle spalle
            let n = p3(0x5a606c, 0x2f333c, 0x17191e);
            P.push(q.fr(-0.55, [0.32, 0.7, -0.86], 0.24, [0.4, 0.95, -0.66], 0.22, n).g(G_BUSTO));
            P.push(q.fr(0.06, [0.5, 1.06, -0.62], 0.44, [0.46, 1.0, -0.62], 0.24, PELO).g(G_BUSTO));
            for sg in [-1.0, 1.0] {
                P.push(
                    asta(q.p(-0.3, 0.98 * sg, 0.2), q.p(0.72, 0.5 * sg, -0.12), 0.24 * o.R, 0.2 * o.R, PELO).g(G_BUSTO),
                );
            }
        }
        _ => {}
    }
}

/// Le falde del camice e della camicia aperta, che dietro sventolano, e il kilt.
pub(crate) fn falde(P: &mut Vec<Prim>, o: &Posa, ab: Abiti, c: u32) {
    let (f, w) = (Fm { o: o.hip, ax: AX, k: o.R }, (ab.q() * TAU).sin());
    let mut telo = |z: V3, la: f64, lz: f64| {
        let a = f.p(-0.42, 0.0, 0.2);
        lembo(P, a, add(a, mul(z, o.R)), la * o.R, lz * o.R, 0.2 * o.R, BIANCO);
    };
    match ab.id(TORSO) {
        "camice" if o.gambe.is_empty() => {}
        "camice" if ab.fermo => {
            // lungo fino al ginocchio, aperto davanti
            let g = f.fr(-2.0, [1.02, 1.4, -0.06], 0.3, [0.8, 1.24, 0.0], 0.2, BIANCO).g(G_BUSTO);
            let g = dl(g, f, |L, n| {
                // le tasche
                (n[0] > 0.6 && abs(L[2] + 0.7) < 0.05 && abs(abs(L[1]) - 0.8) < 0.26).then_some(ACCIAIO)
            });
            P.push(g.cut(move |w, _| {
                let L = f.l(w);
                L[0] > 0.0 && abs(L[1]) < 0.1 - L[2] * 0.1
            }));
        }
        "camice" => telo([-1.7, 0.0, -0.7 + w * 0.3], 1.1, 1.35),
        "aperta" if o.gambe.is_empty() => {}
        "aperta" if ab.fermo => telo([-0.36 - w * 0.06, 0.0, -0.9], 1.1, 1.24),
        "aperta" => telo([-1.0, 0.0, -0.4 + w * 0.24], 1.1, 1.24),
        _ => {}
    }
    if ab.id(PANTALONI) == "kilt" && o.in_piedi {
        // la gonna a pieghe segue il passo solo un poco
        let g = if ab.fermo { f } else { f.gira(rot_y(w * 0.12)) };
        let kilt = g.fr(-1.75, [1.24, 1.42, 0.0], 0.1, [0.74, 1.12, 0.0], 0.3, ROSSO).g(76);
        P.push(dl(kilt, g, move |L, _| stoffa_gamba("kilt", c, -L[2] * 0.24, L[1] * 0.7, L[0] * 0.7)));
    }
}

/// Quanto sono girati gli arti sul loro asse (la stoffa no): un fianco a piombo, alla camera di
/// gara, sta proprio sulla soglia fra due toni e diventa tutto a scacchiera. Fermo nell'armadietto
/// la camera è un'altra e va bene dritto.
fn giro(ab: Abiti) -> M3 {
    rot_z(if ab.fermo { 0.0 } else { 0.24 })
}

/// Un braccio in due pezzi e la mano: spalla, gomito, polso. `g` è il suo gruppo.
pub(crate) fn braccio(P: &mut Vec<Prim>, R: f64, [s0, el, hd]: [V3; 3], ab: Abiti, c: u32, g: i32) {
    let (ti, pelle) = (ab.id(TORSO), ab.pelle());
    let SK = pelle_a_facce(pelle);
    let k = match ti {
        "piumino" | "oversize" => 1.26,
        "felpa" | "pelo" => 1.1,
        _ => 1.0,
    };
    let m = manica(ti);
    let (f1, f2) = (Fm::su(el, sub(s0, el)).per(R), Fm::su(hd, sub(el, hd)).per(R));
    let (g1, g2) = (f1.gira(giro(ab)), f2.gira(giro(ab)));
    let (l1, l2) = (len(sub(s0, el)) / R, len(sub(el, hd)) / R);
    // il disegno della manica: `s` va dalla spalla (0) al polso (1)
    let tela = move |s: f64, L: V3| match ti {
        "" => Some(pal(c)),
        "scheletro" => Some(if abs(L[1]) < 0.14 { BIANCO } else { NERO }),
        "marinaio" => Some(if s > m - 0.12 && s < m - 0.05 { MARINA } else { BIANCO }),
        // niente stampe del petto sulle maniche
        "maglietta" => Some(BIANCO),
        "oversize" => Some(AVION),
        "hawaii" => stoffa_torso(ti, c, pelle, 0.8 - s * 1.6, L[1] + L[0], 0.5),
        "completo" if s > 0.95 => Some(BIANCO),
        _ => stoffa_torso(ti, c, pelle, 0.8 - s * 1.6, 0.7, -0.5),
    };
    let (a, z) = (0.44 * k, 0.42 * k);
    if m > 0.0 {
        // la manica corta si ferma prima del gomito
        let giu = if m < 0.5 { l1 * (1.0 - m * 2.0) } else { -0.2 };
        P.push(dl(g1.fr(giu, [z, z, 0.0], l1 + 0.2, [a, a, 0.0], 0.16, pal(c)).g(g), f1, move |L, _| {
            tela((1.0 - L[2] / l1).clamp(0.0, 1.0) * 0.5, L)
        }));
    }
    if m < 0.5 {
        P.push(g1.fr(-0.16, [0.34, 0.34, 0.0], l1 + 0.1, [0.37, 0.37, 0.0], 0.14, SK).g(g));
    }
    if m >= 1.0 {
        P.push(dl(
            g2.fr(0.0, [z, z, 0.0], l2 + 0.12, [z * 0.98, z * 0.98, 0.0], 0.16, pal(c)).g(g),
            f2,
            move |L, _| tela(1.0 - (L[2] / l2).clamp(0.0, 1.0) * 0.5, L),
        ));
    } else {
        P.push(g2.fr(0.0, [0.32, 0.32, 0.0], l2 + 0.1, [0.35, 0.35, 0.0], 0.14, SK).g(g));
        if m > 0.5 {
            P.push(g2.fr(l2 * 0.8, [z * 1.02, z * 1.02, 0.0], l2 + 0.12, [z, z, 0.0], 0.16, AVION).g(g));
        }
    }
    // il pugno: un blocco smussato, a filo del polso (un gradino si vedeva come una riga di puntini)
    let polso = if m >= 1.0 { 0.38 } else { 0.33 };
    let pugno = match ti {
        "scheletro" => BIANCO,
        "armatura" => ACCIAIO,
        _ => SK,
    };
    P.push(g2.fr(-0.62, [0.36, 0.3, 0.0], 0.06, [polso, polso, 0.0], 0.14, pugno).g(g + 6));
}

/// Una gamba in due pezzi: anca, ginocchio, caviglia. `g` è il suo gruppo.
pub(crate) fn gamba(P: &mut Vec<Prim>, R: f64, [hp, kn, an]: [V3; 3], ab: Abiti, c: u32, g: i32) {
    let pi = ab.id(PANTALONI);
    let SK = pelle_a_facce(ab.pelle());
    let m = gambale(pi);
    // mezze misure di anca, ginocchio e orlo
    let [a, k, z] = match pi {
        "larghi" => [0.64, 0.68, 0.82],
        "costume" => [0.62, 0.7, 0.46],
        "zampa" => [0.6, 0.5, 0.86],
        "pigiama" => [0.64, 0.6, 0.58],
        "bermuda" => [0.64, 0.66, 0.66],
        "sportivi" => [0.62, 0.54, 0.44],
        // da seduti la gonna segue le cosce, svasata
        "kilt" => [0.64, 0.76, 0.46],
        _ => [0.62, 0.56, 0.46],
    };
    let (f1, f2) = (Fm::su(kn, sub(hp, kn)).per(R), Fm::su(an, sub(kn, an)).per(R));
    let (g1, g2) = (f1.gira(giro(ab)), f2.gira(giro(ab)));
    let (l1, l2) = (len(sub(hp, kn)) / R, len(sub(kn, an)) / R);
    let tela = move |s: f64, L: V3, r: f64| stoffa_gamba(pi, c, s, L[1] / r, L[0] / r);
    let giu = if m < 0.5 { l1 * (1.0 - m * 2.0) } else { -k * 0.55 };
    P.push(dl(g1.fr(giu, [k, k, 0.0], l1, [a, a, 0.0], 0.2, TELA_SCURA).g(g), f1, move |L, _| {
        tela((1.0 - L[2] / l1).clamp(0.0, 1.0) * 0.5, L, k)
    }));
    if m < 0.5 {
        P.push(g1.fr(-0.24, [0.42, 0.42, 0.0], l1 * 0.9, [0.48, 0.48, 0.0], 0.16, SK).g(g));
    }
    if m >= 1.0 {
        P.push(dl(
            g2.fr(-0.14, [z, z, 0.0], l2 + k * 0.35, [k * 0.98, k * 0.98, 0.0], 0.2, TELA_SCURA).g(g),
            f2,
            move |L, _| tela(1.0 - (L[2] / l2).clamp(0.0, 1.0) * 0.5, L, z),
        ));
    } else {
        // polpaccio nudo; col kilt i calzettoni bianchi
        let kilt = pi == "kilt";
        P.push(dl(g2.fr(-0.14, [0.34, 0.34, 0.0], l2 + 0.1, [0.42, 0.42, 0.0], 0.16, SK).g(g), f2, move |L, _| {
            (kilt && L[2] < l2 * 0.62).then_some(if L[2] > l2 * 0.52 { ROSSO } else { BIANCO })
        }));
        if m > 0.5 {
            let t = 1.0 - (m - 0.5) * 2.0;
            P.push(dl(
                g2.fr(l2 * t, [z, z, 0.0], l2 + k * 0.35, [k * 0.98, k * 0.98, 0.0], 0.2, TELA_SCURA).g(g),
                f2,
                move |L, _| tela(1.0 - (L[2] / l2).clamp(0.0, 1.0) * 0.5, L, z),
            ));
        }
    }
    if pi == "armatura" {
        P.push(g1.fr(-0.34, [0.64, 0.6, 0.06], 0.3, [0.6, 0.58, 0.06], 0.22, ACCIAIO).g(g));
    }
}

/// Una scarpa: caviglia, direzione della punta e ginocchio. `g` è il suo gruppo.
pub(crate) fn scarpa(P: &mut Vec<Prim>, R: f64, [an, punta, kn]: [V3; 3], ab: Abiti, c: u32, g: i32) {
    let f = Fm::avanti(an, punta).per(R);
    let st = Fm::su(an, sub(kn, an)).per(R);
    // la scarpa di base: collo, tomaia a cuneo e suola che sporge
    let base = |p: Pal, su: Pal| {
        [
            f.fr(-0.62, [0.6, 0.55, 0.04], -0.08, [0.5, 0.5, 0.0], 0.18, p),
            f.fr(-0.62, [0.92, 0.54, 0.42], -0.07, [0.6, 0.44, 0.2], 0.2, p),
            f.fr(-0.82, [0.92, 0.56, 0.43], -0.6, [0.96, 0.58, 0.43], 0.22, su),
        ]
    };
    let gambale = |t: f64, k: f64, p: Pal| st.fr(-0.1, [k, k, 0.0], t, [k * 1.08, k * 1.08, 0.0], 0.2, p);
    let SK = pelle_a_facce(ab.pelle());
    let mut H: Vec<Prim> = vec![];
    match ab.id(SCARPE) {
        "ginnastica" => {
            H.extend(base(BIANCO, ROSSO));
            // la riga del colore del mezzo sul fianco
            H[1] = dl(H[1].clone(), f, move |L, n| {
                (abs(n[1]) > 0.5 && abs(L[0] - 0.3 - L[2] * 0.5) < 0.14).then_some(pal(c))
            });
        }
        "corsa" => H.extend(base(p3(0xe8ff70, 0xc2e82c, 0x7c9c10), p3(0xff7a9a, 0xe04070, 0x982048))),
        "cowboy" => {
            let p = p3(0xd09a60, 0x99622f, 0x583416);
            H.push(dl(gambale(1.0, 0.58, p), st, |L, n| (n[0] > 0.5 && abs(L[1]) < 0.14).then_some(ORO)));
            H.push(f.fr(-0.66, [1.0, 0.46, 0.48], -0.02, [0.6, 0.42, 0.14], 0.26, p));
            H.push(f.fr(-0.82, [0.52, 0.36, 0.98], -0.66, [0.56, 0.4, 0.94], 0.2, NERO));
            H.push(f.fr(-0.82, [0.24, 0.4, -0.3], -0.6, [0.28, 0.44, -0.3], 0.08, NERO));
        }
        "gomma" => {
            let p = p3(0xfff28a, 0xf8cc20, 0xa8820c);
            H.push(gambale(1.05, 0.6, p));
            H.extend([
                f.fr(-0.64, [0.96, 0.62, 0.42], 0.0, [0.62, 0.54, 0.16], 0.3, p),
                f.fr(-0.82, [0.98, 0.64, 0.43], -0.62, [1.0, 0.66, 0.43], 0.3, NERO),
            ]);
        }
        "infradito" => {
            let a = p3(0x7af0e8, 0x20b8b0, 0x106864);
            H.push(f.fr(-0.66, [0.8, 0.46, 0.36], -0.1, [0.4, 0.34, 0.06], 0.2, SK));
            H.push(f.fr(-0.62, [0.18, 0.5, 0.62], -0.36, [0.14, 0.44, 0.5], 0.1, a));
            H.push(f.fr(-0.82, [0.96, 0.58, 0.4], -0.64, [0.96, 0.58, 0.4], 0.26, a));
        }
        "pattini" => {
            H.push(gambale(0.72, 0.56, BIANCO));
            H.push(f.fr(-0.5, [0.84, 0.5, 0.34], 0.06, [0.54, 0.44, 0.12], 0.2, BIANCO));
            H.push(f.fr(-0.62, [0.94, 0.3, 0.38], -0.48, [0.94, 0.34, 0.38], 0.1, ACCIAIO));
            for u in [-0.36, 0.38, 1.12] {
                let q = p3(0xff90c0, 0xf0408c, 0x982050);
                H.push(tubo(f.p(u, -0.24, -0.66), f.p(u, 0.24, -0.66), 0.24 * R, q));
            }
        }
        "eleganti" => H.extend(base(p3(0x9a5c38, 0x6e3c22, 0x3e2012), p3(0x40281a, 0x2c1a10, 0x1a0e08))),
        "coniglio" => {
            let p = p3(0xffe0ec, 0xffb4d0, 0xc07098);
            H.push(dl(f.fr(-0.8, [1.06, 0.72, 0.4], 0.06, [0.7, 0.56, 0.3], 0.34, p), f, |L, n| {
                (n[0] > 0.3 && abs(abs(L[1]) - 0.26) < 0.1 && abs(L[2] + 0.34) < 0.13).then_some(NERO)
            }));
            for sg in [-1.0, 1.0] {
                H.push(asta(f.p(0.5, 0.28 * sg, -0.1), f.p(0.24, 0.4 * sg, 0.96), 0.2 * R, 0.13 * R, p));
            }
        }
        "pinne" => {
            let p = p3(0x8ac8ff, 0x2f86e0, 0x184c88);
            H.push(f.fr(-0.7, [0.8, 0.54, 0.3], -0.04, [0.5, 0.46, 0.06], 0.2, p));
            // la pala si piega quel tanto che serve a non entrare nel terreno
            let pala = (0..8)
                .map(|i| f.a(0.7, 0.0, -0.66).gira(rot_y(PI / 2.0 - 0.2 * i as f64)))
                .find(|g| g.p(0.0, 0.0, 1.5)[2] > 0.3)
                .unwrap_or(f.a(0.7, 0.0, -0.66));
            H.push(dl(pala.fr(0.0, [0.13, 0.5, 0.0], 1.5, [0.07, 1.0, 0.0], 0.05, p), pala, |L, _| {
                (abs(abs(L[1]) - 0.42) < 0.11 && L[2] > 0.3).then_some(p3(0xc8e8ff, 0x7ab8f0, 0x3a70a8))
            }));
        }
        "tacchi" => {
            H.push(f.fr(-0.72, [0.7, 0.42, 0.66], -0.3, [0.44, 0.34, 0.46], 0.18, ROSSO));
            H.push(f.fr(-0.44, [0.5, 0.42, 0.0], 0.0, [0.42, 0.4, -0.02], 0.16, ROSSO));
            H.push(f.fr(-0.82, [0.13, 0.13, -0.34], -0.36, [0.22, 0.26, -0.28], 0.04, ROSSO));
        }
        _ => H.extend(base(BIANCO, pal(c))),
    }
    P.extend(H.into_iter().map(|p| p.g(g)));
}

// —— testa ——

/// La pelle: toni più vicini degli altri materiali, il viso non si spacca in due.
pub(crate) fn pelle_a_facce(p: u32) -> Pal {
    pal_k(p, 1.12, 0.74)
}

/// Il gruppo del viso e dei capelli.
const G_VISO: i32 = super::capelli::G_CAPELLI;
/// Il gruppo delle falde e di quello che sta sopra il cappello.
const G_FALDA: i32 = G_COPRICAPO + 1;

/// La testa: casco di serie (se la posa lo dà), viso, capelli e cappello. `f` è il riferimento
/// della testa in raggi, `tetto` la quota sopra cui niente deve spuntare.
#[allow(dead_code)] // la firma di prima, per chi non sa dello schienale
pub(crate) fn testa(P: &mut Vec<Prim>, f: Fm, ab: Abiti, c: u32, casco: Option<Pal>, tetto: Option<f64>) {
    testa_con(P, f, ab, c, casco, tetto, false);
}

/// Come `testa`, ma se `alto` dietro c'è uno schienale e niente lo attraversa.
pub(crate) fn testa_con(
    P: &mut Vec<Prim>,
    f: Fm,
    ab: Abiti,
    c: u32,
    casco: Option<Pal>,
    tetto: Option<f64>,
    alto: bool,
) {
    let R = f.k;
    // il perno: una palla nascosta dentro la testa, da cui guarda la prima persona
    P.push(e(f.o, [R * 0.84, R * 0.8, R * 0.84], pelle_a_facce(ab.pelle())).g(G_TESTA));
    let id = ab.id(CAPPELLO);
    let da = P.len();
    // chi si è fatto i capelli non li nasconde sotto il casco di serie
    if let (true, true, Some(k)) = (id.is_empty(), ab.id(CAPELLI).is_empty(), casco) {
        elmo(P, f, k);
    } else {
        viso(P, f, ab.pelle());
        // sotto un tetto i cappelli alti si schiacciano
        let h = tetto.map_or(1.0, |t| ((t - f.o[2]) / R - 0.5).clamp(0.5, 1.6) / 1.6);
        // in abitacolo (chi guida al chiuso è più piccolo) il cappello è calcato: il bordo del finestrino
        // taglia la testa poco sopra gli occhi
        let calcato = if tetto.is_some() && R < 3.0 { -0.24 } else { 0.0 };
        // dove il cappello taglia i capelli: poco sopra la fronte, il cono sta in cima
        let taglio = match id {
            "" | "nudo" => None,
            "festa" if calcato < 0.0 => None,
            "festa" if h == 1.0 => Some(1.02),
            // appena dentro il bordo del cappello, che ha gli angoli più smussati dei capelli
            "lana" | "natale" => Some(0.38),
            "berretto" | "marinaio" | "laurea" | "cantiere" => Some(0.46),
            _ => Some(0.5),
        }
        .map(|z| z + calcato);
        super::capelli::capelli(P, f, ab, c, taglio, alto || tetto.is_some());
        cappello(P, f.a(0.0, 0.0, calcato), id, c, ab, h);
    }
    if alto {
        // capelli gonfi e trecce si fermano contro lo schienale
        let n = mul(f.ax[0], -1.0);
        for p in &mut P[da..] {
            sotto(p, n, dot(n, f.p(-1.1, 0.0, 0.0)));
        }
    }
    if let Some(t) = tetto {
        for p in &mut P[da..] {
            sotto(p, [0.0, 0.0, 1.0], t);
        }
    }
}

/// Il viso: mandibola, faccia e cranio, con due tratti scuri per occhi e un naso a spigolo.
fn viso(P: &mut Vec<Prim>, f: Fm, pelle: u32) {
    let SK = pelle_a_facce(pelle);
    // sulle pelli scure gli occhi si vedono dal bianco
    let scura = [16, 8, 0].iter().map(|s| pelle >> s & 255).sum::<u32>() < 0x150;
    let occhi = move |L: V3, n: V3| {
        if n[0] < 0.5 || abs(L[2] + 0.06) > 0.24 {
            return None;
        }
        let d = abs(L[1]) - 0.42;
        if abs(d) < 0.12 {
            Some(Pal::one(0x1c1822))
        } else {
            (scura && d > 0.0 && d < 0.32).then_some(Pal::one(0xf6f2ea))
        }
    };
    let (guance, tempie) = ([0.92, 0.94, 0.02], [0.94, 0.98, 0.0]);
    P.push(dl(f.fr(-1.05, [0.66, 0.56, 0.12], -0.42, guance, 0.28, SK).g(G_VISO), f, occhi));
    P.push(dl(f.fr(-0.42, guance, 0.5, tempie, 0.28, SK).g(G_VISO), f, occhi));
    P.push(f.fr(0.5, tempie, 0.95, [0.6, 0.62, -0.05], 0.28, SK).g(G_VISO));
    P.push(f.fr(-0.38, [0.2, 0.16, 0.92], -0.02, [0.06, 0.08, 0.9], 0.04, SK).g(G_VISO));
}

/// Il casco integrale: mentoniera, visiera e calotta a facce, con la riga chiara in mezzo.
fn elmo(P: &mut Vec<Prim>, f: Fm, k: Pal) {
    const VI: Pal = p3(0x6a80b0, 0x232c48, 0x121728);
    let (a, m) = ([1.1, 1.04, 0.0], [1.16, 1.12, 0.0]);
    let sopra = |L: V3, n: V3| {
        if L[2] > -0.3 && L[2] < 0.34 && L[0] > 0.05 && (n[0] > 0.2 || L[0] > 0.3) {
            return Some(VI);
        }
        (abs(L[1]) < 0.26 && L[2] > 0.4).then_some(BIANCO)
    };
    let presa = |L: V3, n: V3| (n[0] > 0.7 && abs(L[2] + 0.62) < 0.1 && abs(L[1]) < 0.4).then_some(VI);
    P.push(dl(f.fr(-0.98, [0.92, 0.78, 0.14], -0.36, [1.18, 1.06, 0.08], 0.34, k).g(G_VISO), f, presa));
    P.push(dl(f.fr(-0.36, m, 0.42, a, 0.36, k).g(G_VISO), f, sopra));
    P.push(dl(f.fr(0.42, a, 1.08, [0.6, 0.56, -0.12], 0.36, k).g(G_VISO), f, sopra));
}

/// Il cappello `id`; `h` schiaccia quelli alti sotto i tetti.
fn cappello(P: &mut Vec<Prim>, f: Fm, id: &str, c: u32, ab: Abiti, h: f64) {
    let w = (ab.q() * TAU).sin();
    let R = f.k;
    let mut H: Vec<Prim> = vec![];
    // falda larga (x, y) alla quota z
    let falda =
        |x: f64, y: f64, z: f64, p: Pal| f.fr(z, [x, y, 0.0], z + 0.18, [x * 0.97, y * 0.97, 0.0], 0.7, p).g(G_FALDA);
    // cupola in due pezzi: dritta fino a `m`, poi chiusa fino a `t`
    let cupola = |z: f64, m: f64, t: f64, k: f64, p: Pal| {
        [
            f.fr(z, [1.06 * k, 1.08 * k, -0.02], m, [k, k, -0.06], 0.36, p),
            f.fr(m, [k, k, -0.06], t, [0.55 * k, 0.55 * k, -0.1], 0.36, p),
        ]
    };
    match id {
        "berretto" => {
            H.extend(cupola(0.42, 0.86, 1.3, 1.0, pal(c)));
            H[0] = dl(H[0].clone(), f, |L, n| (n[0] > 0.5 && abs(L[1]) < 0.4).then_some(BIANCO));
            H.push(
                f.fr(0.42, [0.62, 0.8, 1.45], 0.58, [0.6, 0.76, 1.4], 0.3, pal_k(shade(c, 0.8), 1.3, 0.62)).g(G_FALDA),
            );
        }
        "lana" => {
            H.extend(cupola(0.5, 1.0, 1.5, 1.04, pal(c)));
            H = H.into_iter().map(|p| dl(p, f, |L, _| (modp(L[2] * 2.6, 1.0) < 0.4).then_some(BIANCO))).collect();
            let q = pal_k(shade(c, 0.85), 1.3, 0.6);
            H.push(f.fr(0.3, [1.14, 1.16, 0.0], 0.66, [1.16, 1.18, 0.0], 0.36, q).g(G_FALDA));
            H.push(f.a(-0.1, 0.0, 1.62).gemma([0.4; 3], BIANCO).g(G_FALDA));
        }
        "cowboy" => {
            const NASTRO: Pal = p3(0x7a4a28, 0x4a2a14, 0x281408);
            H.push(falda(1.75, 1.4, 0.46, CUOIO));
            for sg in [-1.0, 1.0] {
                let q = f.a(0.0, 1.42 * sg, 0.52).gira(rot_x(-0.85 * sg));
                H.push(q.fr(-0.12, [1.5, 0.1, 0.0], 0.5, [1.1, 0.08, 0.0], 0.05, CUOIO).g(G_FALDA));
            }
            let su = 0.6 + 1.0 * h;
            H.push(dl(f.fr(0.6, [1.02, 1.0, 0.0], su, [0.84, 0.66, 0.0], 0.34, CUOIO), f, |L, _| {
                (L[2] < 0.86).then_some(NASTRO)
            }));
            for sg in [-1.0, 1.0] {
                H.push(f.a(0.0, 0.36 * sg, su).fr(-0.1, [0.78, 0.28, 0.0], 0.16, [0.66, 0.16, 0.0], 0.1, CUOIO));
            }
        }
        "cilindro" => {
            H.push(falda(1.5, 1.44, 0.46, NERO));
            H.push(dl(f.fr(0.56, [0.98, 1.0, 0.0], 0.56 + 1.75 * h, [1.12, 1.14, 0.0], 0.4, NERO), f, |L, _| {
                (L[2] < 0.96).then_some(ROSSO)
            }));
        }
        "cuoco" => {
            H.push(f.fr(0.44, [1.06, 1.08, 0.0], 0.5 + 0.7 * h, [1.0, 1.02, 0.0], 0.36, BIANCO));
            let z = 0.5 + 1.15 * h;
            H.push(f.a(0.0, 0.0, z).gemma([1.42, 1.46, 0.66 * h], BIANCO).g(G_FALDA));
            for (x, y) in [(0.5, 0.6), (0.5, -0.6), (-0.7, 0.0)] {
                H.push(f.a(x, y, z + 0.42 * h).gemma([0.62, 0.62, 0.5 * h], BIANCO).g(G_FALDA));
            }
        }
        "corona" => {
            let gemme = |L: V3, n: V3| {
                if n[2] > 0.9 {
                    return Some(ROSSO);
                }
                let t = modp(atan2(L[1], L[0]) / TAU * 8.0 + 0.5, 1.0);
                (abs(t - 0.5) < 0.16 && abs(L[2] - 0.78) < 0.12).then_some(if L[1] > 0.3 {
                    ROSSO
                } else {
                    p3(0x9ad0ff, 0x3a86e0, 0x1a4a88)
                })
            };
            H.push(dl(f.fr(0.5, [1.08, 1.1, 0.0], 1.06, [1.16, 1.18, 0.0], 0.4, ORO), f, gemme));
            for i in 0..8 {
                let a = i as f64 * TAU / 8.0;
                let p = f.p(cos(a) * 1.04, sin(a) * 1.06, 0.98);
                H.push(asta(p, add(p, mul(f.ax[2], 0.62 * R * h)), 0.24 * R, 0.04 * R, ORO));
            }
        }
        "laurea" => {
            H.push(f.fr(0.42, [1.06, 1.08, 0.0], 1.0, [0.96, 0.98, 0.0], 0.36, NERO));
            H.push(
                f.a(0.0, 0.0, 1.0)
                    .gira(rot_z(PI / 4.0))
                    .fr(0.0, [1.36, 1.36, 0.0], 0.18, [1.36, 1.36, 0.0], 0.05, NERO)
                    .g(G_FALDA),
            );
            H.push(f.a(0.0, 0.0, 1.22).gemma([0.18, 0.18, 0.1], ROSSO).g(G_FALDA));
            // la nappa pende di lato e dondola
            let a = f.p(0.9, -1.0, 1.2);
            H.push(asta(f.p(0.0, 0.0, 1.24), a, 0.07 * R, 0.07 * R, ROSSO).g(G_FALDA));
            H.push(asta(a, f.p(0.86 - w * 0.2, -1.04, 0.3), 0.08 * R, 0.2 * R, ROSSO).g(G_FALDA));
        }
        "mago" => {
            let p = p3(0x8a7ae8, 0x4a3ab0, 0x261c66);
            H.push(falda(1.8, 1.74, 0.44, p));
            // il cono si piega all'indietro
            let stelle = |L: V3, _: V3| {
                let (y, z) =
                    (modp(L[1] * 1.5 + 0.4, 1.0) - 0.5, modp(L[2] * 1.7 + (L[1] * 1.5 + 0.4).floor() * 0.5, 1.0) - 0.5);
                (abs(y) + abs(z) < 0.2).then_some(ORO)
            };
            let q = |x: f64, z: f64| f.a(x, 0.0, 0.5 + z * h);
            H.push(dl(f.fr(0.56, [1.02, 1.04, 0.0], 0.5 + 0.95 * h, [0.74, 0.74, -0.08], 0.34, p), f, stelle));
            H.push(dl(
                q(-0.08, 0.92).gira(rot_y(-0.22)).fr(0.0, [0.74, 0.74, 0.0], 0.86 * h, [0.44, 0.44, 0.0], 0.24, p),
                f,
                stelle,
            ));
            H.push(q(-0.28, 1.72).gira(rot_y(-0.7)).fr(0.0, [0.44, 0.44, 0.0], 0.95 * h, [0.06, 0.06, 0.0], 0.14, p));
        }
        "cantiere" => {
            let p = p3(0xfff28a, 0xffcc1c, 0xb08808);
            H.extend(cupola(0.46, 0.92, 1.4, 1.08, p));
            H.push(f.fr(0.9, [1.0, 0.2, -0.06], 1.52, [0.62, 0.18, -0.1], 0.1, p3(0xfffce0, 0xffe670, 0xc0a020)));
            H.push(f.fr(0.4, [1.36, 1.26, 0.18], 0.56, [1.32, 1.22, 0.16], 0.5, p).g(G_FALDA));
        }
        "natale" => {
            H.push(f.fr(0.34, [1.14, 1.16, 0.0], 0.72, [1.16, 1.18, 0.0], 0.36, BIANCO).g(G_FALDA));
            let (a, z) = (f.p(-0.5, 0.0, 0.7 + 1.0 * h), f.p(-1.7, 0.0, 0.75 + w * 0.18));
            H.push(f.fr(0.68, [1.0, 1.02, 0.0], 0.7 + 0.95 * h, [0.56, 0.56, -0.34], 0.34, ROSSO));
            H.push(asta(a, z, 0.56 * R, 0.24 * R, ROSSO));
            H.push(Fm { o: z, ..f }.gemma([0.4; 3], BIANCO).g(G_FALDA));
        }
        "paglia" => {
            H.push(falda(1.76, 1.7, 0.46, PAGLIA));
            H.push(dl(f.fr(0.6, [1.02, 1.04, 0.0], 1.3, [0.92, 0.94, 0.0], 0.36, PAGLIA), f, move |L, _| {
                (L[2] < 0.9).then_some(pal(c))
            }));
        }
        "fedora" => {
            const GRIGIO: Pal = p3(0x565866, 0x32343e, 0x1c1d24);
            H.push(f.gira(rot_y(0.05)).fr(0.46, [1.56, 1.48, 0.0], 0.63, [1.52, 1.44, 0.0], 0.62, GRIGIO).g(G_FALDA));
            let su = 0.6 + 0.92 * h;
            H.push(dl(f.fr(0.6, [1.02, 1.0, 0.0], su, [0.84, 0.62, 0.02], 0.34, GRIGIO), f, |L, n| {
                // il nastro chiaro e la piega in cima
                if L[2] < 0.86 {
                    return Some(p3(0x8a8ea0, 0x646878, 0x3a3d48));
                }
                (n[2] > 0.9 && abs(L[1]) < 0.2).then_some(p3(0x24262e, 0x181a20, 0x101116))
            }));
        }
        "marinaio" => {
            H.push(dl(
                f.fr(0.42, [1.08, 1.1, 0.0], 0.84, [1.06, 1.08, 0.0], 0.36, p3(0x3a68ac, 0x183e7c, 0x0c2244)),
                f,
                |L, n| (n[0] > 0.6 && abs(L[1]) < 0.2 && L[2] > 0.56).then_some(ORO),
            ));
            H.push(f.fr(0.82, [1.12, 1.14, 0.0], 1.06, [1.44, 1.42, 0.02], 0.5, MARINA).g(G_FALDA));
            H.push(f.fr(1.06, [1.44, 1.42, 0.02], 1.06 + 0.26 * h, [1.0, 1.0, 0.0], 0.5, MARINA).g(G_FALDA));
        }
        "festa" => {
            let p = p3(0xffc0d8, 0xf878a8, 0xa83c68);
            // col tetto basso si calca in testa, se no resta tutto fuori
            let (giu, r) = if h < 1.0 { (0.46, 0.94) } else { (0.9, 0.72) };
            let (f, giu, su, r) = if h < 1.0 && R < 3.0 {
                // in abitacolo è scivolato sulla nuca: in cima non si vedrebbe
                (f.a(-0.5, 0.0, 0.34).gira(rot_y(-1.2)), 0.3, 1.9, 0.62)
            } else {
                (f, giu, giu + 1.7 * h, r)
            };
            H.push(dl(f.fr(giu, [r, r, -0.04], su, [0.08, 0.08, -0.04], 0.24, p), f, |L, _| {
                (modp(L[2] * 1.6 + L[1] * 0.5, 1.0) < 0.42).then_some(YL)
            }));
            H.push(Fm { o: f.p(-0.04, 0.0, su), ..f }.gemma([0.28; 3], BIANCO).g(G_FALDA));
        }
        "pirata" => {
            H.extend(cupola(0.44, 0.9, 1.4, 1.0, NERO));
            // la falda alzata davanti, col teschio, e quella dietro
            let q = f.a(0.98, 0.0, 0.4).gira(rot_y(-0.16));
            H.push(dl(
                q.fr(0.0, [0.13, 1.7, 0.0], 0.4 + 1.15 * h, [0.1, 0.6, 0.0], 0.06, NERO).g(G_FALDA),
                q,
                |L, n| {
                    if n[0] < 0.5 {
                        return None;
                    }
                    let (y, z) = (L[1], L[2] - 0.62);
                    if y * y + (z - 0.24).powi(2) < 0.3 * 0.3 {
                        return Some(if abs(abs(y) - 0.13) < 0.075 && abs(z - 0.22) < 0.09 { NERO } else { BIANCO });
                    }
                    (abs(abs(y) * 0.45 - abs(z + 0.28)) < 0.09 && abs(y) < 0.6).then_some(BIANCO)
                },
            ));
            H.push(
                f.a(-1.0, 0.0, 0.4)
                    .gira(rot_y(0.2))
                    .fr(0.0, [0.12, 1.5, 0.0], 1.0 * h, [0.1, 0.7, 0.0], 0.06, NERO)
                    .g(G_FALDA),
            );
        }
        _ => {}
    }
    P.extend(H.into_iter().map(|p| if p.g.is_none() { p.g(G_COPRICAPO) } else { p }));
}

/// Toglie le forme portate sulla testa (prima persona).
pub fn sulla_testa(p: &Prim) -> bool {
    matches!(p.g, Some(g) if (G_TESTA..=super::capelli::G_CAPELLI).contains(&g))
}

// —— accessori ——

/// Dove sta il pilota: all'aperto si vede tutto, in un abitacolo niente dietro la schiena, e di
/// chi spunta solo con la testa (monoposto, razzo, aereo) solo quello che sta sul collo in su.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Dove {
    Aperto,
    /// all'aperto ma con qualcosa sopra la testa (tettoia, disco dell'UFO): niente palloncino
    Tettoia,
    Chiuso,
    SoloTesta,
}

/// Un lembo di stoffa da `a` (stretto `la`) a `z` (largo `lz`), spesso `sp`, di traverso.
fn lembo(P: &mut Vec<Prim>, a: V3, z: V3, la: f64, lz: f64, sp: f64, p: Pal) {
    let v = sub(z, a);
    let f = Fm::su(a, v);
    let s = sp / 2.0;
    P.push(f.fr(0.0, [s, la, 0.0], len(v).max(0.01), [s, lz, 0.0], s * 0.5, p).g(G_BUSTO));
}

/// Come sta la schiena di chi guida seduto: contro uno schienale basso (carrello, vasca), o alto se
/// il busto pende indietro (sedia). Quello che vola non lo deve attraversare.
pub(crate) fn schienale(o: &Posa) -> (bool, bool) {
    // con una coscia che scende dritta si sta in piedi (monopattino), non seduti
    let dritta = |[hp, kn, ..]: &[V3; 4]| hp[2] - kn[2] > 0.6 * len(sub(*kn, *hp));
    if o.in_piedi || o.gambe.is_empty() || o.gambe.iter().any(dritta) {
        return (false, false);
    }
    let x = schiena(o).ax[2][0];
    // il busto dondola: sedia da −0,25 a −0,05; carrello, vasca e trattore da 0,05 a 0,23
    (x > 0.0 && x < 0.24, x <= 0.0)
}

/// L'accessorio scelto, attorno al busto e alla testa (`f`, il suo riferimento).
pub(crate) fn accessorio(P: &mut Vec<Prim>, o: &Posa, f: Fm, ab: Abiti, c: u32) {
    let (da, R) = (P.len(), o.R);
    pezzi(P, o, f, ab, c);
    if o.dove == Dove::SoloTesta && o.braccia.is_empty() && ab.id(ACCESSORIO) != "palloncino" {
        // il collo è dentro l'abitacolo: quello che sventola esce sopra il bordo
        for p in P[da..].iter_mut().filter(|p| p.g == Some(G_BUSTO)) {
            sposta(p, [-0.3 * R, 0.0, 1.5 * R]);
        }
    }
    if schienale(o).1 {
        // quello che sta sulla schiena finisce contro lo schienale, non dall'altra parte
        let b = schiena(o);
        let n = mul(b.ax[0], -1.0);
        for p in &mut P[da..] {
            sotto(p, n, dot(n, b.p(-1.1, 0.0, 0.0)));
        }
    }
}

/// Le forme dell'accessorio, prima degli aggiustamenti di [`accessorio`].
fn pezzi(P: &mut Vec<Prim>, o: &Posa, f: Fm, ab: Abiti, c: u32) {
    let (id, dove, R) = (ab.id(ACCESSORIO), o.dove, o.R);
    // sopra un capo imbottito gli accessori stanno più in fuori, se no ci affondano
    let b = schiena(o).per(
        R * match ab.id(TORSO) {
            "piumino" | "pelo" => 1.18,
            "oversize" => 1.12,
            "felpa" | "armatura" => 1.08,
            "camice" | "aperta" => 1.04,
            _ => 1.0,
        },
    );
    // sul casco di serie e sui capelli gonfi anche quello che sta in testa si allarga
    let elmo = o.casco.is_some() && ab.capi[CAPPELLO] == 0 && ab.capi[CAPELLI] == 0;
    let q = |x: f64, y: f64, z: f64| b.p(x, y, z);
    let a = ab.q() * TAU;
    let lati = [-1.0, 1.0];
    let (basso, alto) = schienale(o);
    match id {
        "occhiali" => {
            let L = p3(0x6a7080, 0x14151a, 0x08090c);
            let f = if elmo { f.a(0.0, 0.0, 0.02).per(R * 1.24) } else { f };
            for sg in lati {
                P.push(
                    f.a(0.98, 0.45 * sg, 0.0).fr(-0.3, [0.1, 0.32, 0.0], 0.26, [0.12, 0.38, 0.0], 0.05, L).g(G_FALDA),
                );
                P.push(f.fr(0.1, [0.5, 0.07, 0.5], 0.24, [0.5, 0.07, 0.5], 0.02, ORO).g(G_FALDA));
                let n = P.len() - 1;
                sposta(&mut P[n], mul(f.ax[1], f.k * sg));
            }
            P.push(f.fr(0.06, [0.1, 0.3, 0.98], 0.2, [0.1, 0.3, 0.98], 0.03, ORO).g(G_FALDA));
        }
        "cuffie" => {
            let k = match ab.id(CAPELLI) {
                _ if elmo => 1.16,
                "afro" => 1.62,
                "ricci" | "dread" => 1.26,
                "lunghi" | "codini" => 1.1,
                _ => 1.0,
            };
            // coi cappelli l'archetto passa dietro la nuca
            let su = if matches!(ab.id(CAPPELLO), "" | "nudo" | "festa") { 0.0 } else { -PI / 2.0 };
            let h = f.per(R * k);
            let g = h.a(-0.05, 0.0, 0.0).gira(rot_y(su));
            for sg in lati {
                // sul casco del colore del mezzo i padiglioni sono neri, se no spariscono
                let p = if elmo { NERO } else { pal(c) };
                P.push(h.a(-0.05, 1.12 * sg, -0.06).gemma([0.46, 0.24, 0.5], p).g(G_FALDA));
                let (p0, p1, p2) = (
                    g.p(0.0, 1.18 * sg, 0.1),
                    g.p(0.0, 0.9 * sg, if elmo { 0.86 } else { 1.2 }),
                    g.p(0.0, 0.0, if elmo { 1.02 } else { 1.38 + (k - 1.0) * 0.18 }),
                );
                P.push(asta(p0, p1, 0.13 * R, 0.13 * R, NERO).g(G_FALDA));
                P.push(asta(fra(p1, p0, 0.05), p2, 0.13 * R, 0.14 * R, NERO).g(G_FALDA));
            }
        }
        "collo-bianche" | "collo-nere" => {
            let p = if id == "collo-nere" {
                p3(0x585c6a, 0x34363f, 0x1c1d24)
            } else {
                // un bianco più ombroso: si stacca anche dalle maglie bianche
                p3(0xffffff, 0xcdd3de, 0x868ea0)
            };
            let cuscini = if id == "collo-nere" { 0x6a707c } else { 0x3a4152 };
            // l'archetto dietro il collo, i padiglioni appoggiati sul petto
            P.push(b.fr(-0.02, [0.3, 0.9, -0.5], 0.24, [0.28, 0.86, -0.5], 0.24, p).g(G_FALDA));
            for sg in lati {
                P.push(asta(q(-0.5, 0.82 * sg, 0.1), q(0.7, 0.74 * sg, 0.0), 0.15 * R, 0.13 * R, p).g(G_FALDA));
                let g = b.a(0.84, 0.66 * sg, -0.12).gira(rot_y(-0.35));
                P.push(tubo(g.p(-0.06, 0.0, 0.0), g.p(0.2, 0.0, 0.0), 0.36 * R, p).g(G_FALDA));
                P.push(tubo(g.p(0.18, 0.0, 0.0), g.p(0.26, 0.0, 0.0), 0.22 * R, pal(cuscini)).g(G_FALDA));
            }
        }
        "sciarpa" => {
            P.push(b.fr(-0.12, [0.86, 0.96, 0.02], 0.34, [0.8, 0.88, 0.02], 0.36, ROSSO).g(G_COPRICAPO));
            // due code che volano indietro a onde
            for (sg, n) in [(-1.0, 4), (1.0, 3)] {
                // con lo schienale alto le code cadono sul petto
                let mut p0 = q(if alto { 0.86 } else { -0.6 }, 0.4 * sg, 0.1);
                let n = if dove == Dove::Chiuso {
                    1
                } else if alto {
                    n - 2
                } else {
                    n
                };
                for i in 0..n {
                    let dz = (a - i as f64 * 1.2 + sg).sin() * 0.28 - 0.16;
                    let v = if alto {
                        [0.12, 0.02 * sg, -0.72]
                    } else if ab.fermo {
                        [-0.1, 0.04 * sg, -0.72]
                    } else {
                        [-0.82, 0.1 * sg, dz]
                    };
                    let p1 = add(p0, mul(v, R));
                    let p = if i % 2 == 1 { ROSSO } else { PAGLIA };
                    let g = Fm::su(p0, sub(p1, p0));
                    let l = len(sub(p1, p0));
                    P.push(
                        g.fr(-0.06 * R, [0.12 * R, 0.3 * R, 0.0], l, [0.12 * R, 0.32 * R, 0.0], 0.05 * R, p).g(G_BUSTO),
                    );
                    p0 = p1;
                }
            }
        }
        "stetoscopio" => {
            let T = p3(0x5a6a80, 0x2c3a50, 0x141c2a);
            for sg in lati {
                P.push(asta(q(-0.3, 0.72 * sg, 0.16), q(0.72, 0.6 * sg, 0.0), 0.12 * R, 0.12 * R, T).g(G_COPRICAPO));
                P.push(asta(q(0.72, 0.6 * sg, 0.04), q(1.0, 0.0, -0.9), 0.12 * R, 0.12 * R, T).g(G_COPRICAPO));
            }
            P.push(asta(q(1.0, 0.0, -0.8), q(0.98, 0.16, -1.5), 0.12 * R, 0.12 * R, T).g(G_COPRICAPO));
            P.push(tubo(q(0.84, 0.16, -1.7), q(1.08, 0.16, -1.7), 0.3 * R, ACCIAIO).g(G_COPRICAPO));
        }
        "collana" => {
            // una catena continua, non palline sparse
            let m = |i: i32| {
                let t = i as f64 / 4.0 - 1.0;
                q(1.0 - t * t * 0.42, t * 0.74, -0.96 + t * t * 1.04)
            };
            for i in 0..8 {
                P.push(asta(m(i), m(i + 1), 0.13 * R, 0.13 * R, ORO).g(G_COPRICAPO));
            }
            P.push(tubo(q(0.84, 0.0, -1.2), q(1.08, 0.0, -1.2), 0.36 * R, ORO).g(G_COPRICAPO));
        }
        _ => {}
    }
    if dove == Dove::Chiuso {
        return;
    }
    if id == "palloncino" {
        if dove == Dove::Tettoia {
            return;
        }
        let b0 = if dove == Dove::SoloTesta { f.p(-0.9, 0.0, 0.0) } else { q(-0.8, 0.0, 0.0) };
        let w = a.sin();
        let z = Fm { o: add(b0, mul([-1.9, w * 0.24, 3.4 + (a + 1.0).sin() * 0.18], R)), ax: AX, k: R };
        // mai più sottile di un pixel: alla scala di gara si spezzava
        let filo = (0.08 * R).max(0.45);
        P.push(asta(b0, z.p(0.0, 0.0, -1.2), filo, filo, BIANCO).g(G_BUSTO));
        P.push(dl(z.gemma([1.04, 1.04, 1.22], pal(c)).g(G_BUSTO), z, |L, _| {
            (L[2] > 0.3 && L[2] < 0.8 && L[0] > 0.1 && L[0] < 0.6 && L[1] < -0.1).then_some(BIANCO)
        }));
        P.push(z.fr(-1.36, [0.2, 0.2, 0.0], -1.12, [0.08, 0.08, 0.0], 0.04, pal(c)).g(G_BUSTO));
        return;
    }
    if id == "mantello" {
        // tre teli che ondeggiano in ritardo l'uno sull'altro, all'indietro
        let onda = |i: f64| (a - i * 1.1).sin();
        // a busto dritto con le gambe giù (animali, monopattino) sotto c'è posto perché cada
        let cavalcioni = !o.gambe.is_empty() && o.gambe[0][1][2] < o.hip[2] - 2.0 && b.ax[2][2] > 0.7;
        let lungo = if dove == Dove::SoloTesta { 0.7 } else { 1.0 } * R;
        let telo = |i: f64, corsa: V3| {
            if ab.fermo {
                [-0.26 + onda(i) * 0.08, 0.0, -1.62]
            } else if basso {
                // sopra lo schienale, tutto nel vento
                [-1.2, 0.0, 0.16 - i * 0.12 + onda(i) * (0.14 + i * 0.16)]
            } else if o.in_piedi {
                // di corsa cade di più: visto di taglio non è un'asse
                [corsa[0] * (0.56 + i * 0.18), 0.0, corsa[2] - 0.54 + i * 0.12]
            } else if cavalcioni {
                [corsa[0] * (0.76 + i * 0.08), 0.0, corsa[2] - 0.36 + i * 0.08]
            } else {
                corsa
            }
        };
        let p0 = q(-0.72, 0.0, 0.0);
        let p1 = add(p0, mul(telo(0.0, [-1.2, 0.0, -0.84 + onda(0.0) * 0.18]), lungo));
        let p2 = add(p1, mul(telo(1.0, [-1.4, 0.0, -0.66 + onda(1.0) * 0.4]), lungo));
        let p3_ = add(p2, mul(telo(2.0, [-1.3, 0.0, -0.36 + onda(2.0) * 0.58]), lungo));
        let p = pal(c);
        if !alto {
            lembo(P, p0, p1, 1.16 * R, 1.42 * R, 0.22 * R, p);
            lembo(P, p1, p2, 1.42 * R, 1.6 * R, 0.22 * R, p);
            lembo(P, p2, p3_, 1.6 * R, 1.76 * R, 0.22 * R, p);
        }
        P.push(b.fr(-0.2, [0.86, 1.2, 0.0], 0.26, [0.7, 0.84, 0.0], 0.34, p).g(G_COPRICAPO));
        P.push(b.a(0.86, 0.0, 0.0).gemma([0.12, 0.2, 0.2], ORO).g(G_COPRICAPO));
        return;
    }
    if dove == Dove::SoloTesta {
        return;
    }
    match id {
        "zaino" => {
            let (p, s) = (p3(0x7ad0a0, 0x2f9a66, 0x18583a), p3(0x4aa078, 0x1c6844, 0x0e3a26));
            P.push(b.fr(-2.2, [0.52, 0.98, -1.3], -0.6, [0.5, 0.94, -1.26], 0.22, p).g(G_BUSTO));
            P.push(b.fr(-0.7, [0.58, 1.02, -1.28], 0.1, [0.34, 0.74, -1.14], 0.24, s).g(G_BUSTO));
            P.push(
                b.fr(-2.1, [0.2, 0.66, -1.92], -1.25, [0.16, 0.6, -1.86], 0.12, p3(0xffd890, 0xf0a83a, 0x986414))
                    .g(G_BUSTO),
            );
            // le bretelle
            for sg in lati {
                P.push(
                    b.a(0.0, 0.74 * sg, 0.0)
                        .fr(-0.42, [0.92, 0.17, 0.0], 0.2, [0.6, 0.16, 0.0], 0.05, s)
                        .g(G_COPRICAPO),
                );
                P.push(
                    b.a(0.0, 0.8 * sg, 0.0)
                        .fr(-1.5, [0.84, 0.16, 0.02], -0.42, [0.94, 0.17, 0.0], 0.05, s)
                        .g(G_COPRICAPO),
                );
            }
        }
        "ali" => {
            let fl = 0.22 * a.sin();
            for sg in lati {
                for (i, (ln, an)) in [(3.2, 1.0), (2.8, 0.55), (2.2, 0.12), (1.6, -0.35)].into_iter().enumerate() {
                    // penne piatte che si aprono a ventaglio
                    let g = an + fl;
                    let r0 = q(-0.9 - 0.08 * i as f64, 0.4 * sg, -0.5);
                    let d = nrm([-0.5, 0.8 * sg * cos(g).max(0.2), sin(g)]);
                    let n = nrm(cross(d, [0.0, 0.0, 1.0]));
                    let t = Fm { o: r0, ax: [n, cross(d, n), d], k: R };
                    P.push(t.fr(0.0, [0.12, 0.26, 0.0], ln * 0.72, [0.1, 0.44, 0.0], 0.05, BIANCO).g(G_BUSTO));
                    P.push(t.fr(ln * 0.72, [0.1, 0.44, 0.0], ln, [0.05, 0.1, 0.0], 0.04, BIANCO).g(G_BUSTO));
                }
            }
        }
        "jetpack" => {
            for sg in lati {
                let y = 0.56 * sg;
                P.push(tubo(q(-1.36, y, -2.2), q(-1.36, y, -0.55), 0.5 * R, ACCIAIO).g(G_BUSTO));
                P.push(b.a(-1.36, y, 0.0).fr(-0.56, [0.5, 0.5, 0.0], 0.14, [0.1, 0.1, 0.0], 0.2, ROSSO).g(G_BUSTO));
                P.push(
                    b.a(-1.36, y, 0.0).fr(-2.56, [0.46, 0.46, 0.0], -2.18, [0.28, 0.28, 0.0], 0.18, NERO).g(G_BUSTO),
                );
                let fl = 0.8 + 0.4 * modp(ab.f as f64 * 0.5 + sg * 0.25, 1.0);
                P.push(asta(q(-1.36, y, -2.5), q(-1.36, y, -2.5 - fl), 0.34 * R, 0.04 * R, FL).g(G_BUSTO));
            }
            P.push(b.fr(-1.7, [0.3, 0.6, -0.95], -0.7, [0.3, 0.6, -0.95], 0.1, NERO).g(G_BUSTO));
        }
        "chitarra" => {
            // di traverso sulla schiena, manico in alto
            let p = p3(0xffc070, 0xd8842c, 0x80460e);
            let g = b.a(-1.2, -0.5, -2.0).gira(rot_x(-0.62));
            P.push(dl(g.fr(-0.95, [0.3, 0.7, 0.0], 0.0, [0.3, 1.06, 0.0], 0.1, p).g(G_BUSTO), g, |L, n| {
                (n[0] < -0.5 && abs(L[1]) < 0.4 && L[2] > -0.5 && L[2] < -0.34).then_some(NERO)
            }));
            P.push(dl(g.fr(0.0, [0.3, 1.06, 0.0], 0.5, [0.3, 0.6, 0.0], 0.1, p).g(G_BUSTO), g, |L, n| {
                (n[0] < -0.5 && L[1] * L[1] + (L[2] - 0.2).powi(2) < 0.1).then_some(NERO)
            }));
            P.push(g.fr(0.5, [0.28, 0.6, 0.0], 1.15, [0.28, 0.72, 0.0], 0.1, p).g(G_BUSTO));
            P.push(g.fr(1.1, [0.12, 0.17, -0.1], 3.3, [0.1, 0.15, -0.1], 0.04, CUOIO).g(G_BUSTO));
            P.push(g.fr(3.3, [0.14, 0.24, -0.1], 3.95, [0.1, 0.34, -0.1], 0.06, NERO).g(G_BUSTO));
            P.push(asta(q(0.72, 0.86, 0.1), q(0.84, -0.92, -2.0), 0.13 * R, 0.13 * R, NERO).g(G_COPRICAPO));
        }
        "leccalecca" => {
            // gigante, di traverso sulla schiena come la chitarra
            let g = b.a(-1.2, 0.7, -3.0).gira(rot_x(0.52));
            P.push(asta(g.p(0.0, 0.0, 0.0), g.p(0.0, 0.0, 2.9), 0.14 * R, 0.14 * R, BIANCO).g(G_BUSTO));
            let gu = g.a(0.0, 0.0, 3.9);
            let mut disco = tubo(gu.p(-0.26, 0.0, 0.0), gu.p(0.26, 0.0, 0.0), 1.3 * R, BIANCO).g(G_BUSTO);
            // il disegno del cilindro è in coordinate sue: le due di faccia sono la prima e la terza
            disco = disco.dec(move |L, _| {
                let giro = atan2(L[2], L[0]) / TAU + hypot(L[0], L[2]) / (1.3 * R) * 0.7;
                Some(match (modp(giro, 1.0) * 6.0) as u32 {
                    0 => ROSSO,
                    1 | 4 => BIANCO,
                    2 => p3(0xffe890, 0xf8c030, 0xa87c10),
                    3 => p3(0x90d0ff, 0x3a90e0, 0x1c5090),
                    _ => p3(0xffb070, 0xff7a2c, 0xa84410),
                })
            });
            P.push(disco);
        }
        "salvagente" => {
            // una papera gonfiabile in vita: due anelli a facce
            let v = Fm { o: fra(o.hip, o.sh, 0.2), ..b };
            let spicchi = |L: V3, _: V3| (modp(atan2(L[1], L[0]) / TAU * 4.0 + 0.5, 1.0) < 0.3).then_some(OR);
            P.push(dl(v.fr(-0.42, [1.1, 1.4, 0.0], 0.0, [1.5, 1.8, 0.0], 0.8, YL).g(G_COPRICAPO), v, spicchi));
            P.push(dl(v.fr(0.0, [1.5, 1.8, 0.0], 0.42, [1.1, 1.4, 0.0], 0.8, YL).g(G_COPRICAPO), v, spicchi));
            P.push(v.fr(0.1, [0.34, 0.34, 1.4], 0.9, [0.3, 0.3, 1.6], 0.14, YL).g(G_COPRICAPO));
            let t = v.a(1.68, 0.0, 1.15);
            P.push(dl(t.gemma([0.52, 0.46, 0.46], YL).g(G_COPRICAPO), t, |L, _| {
                (abs(L[1]) > 0.24 && abs(L[2] - 0.08) < 0.14 && L[0] > 0.08 && L[0] < 0.3).then_some(NERO)
            }));
            P.push(t.fr(-0.2, [0.26, 0.24, 0.62], 0.04, [0.18, 0.2, 0.54], 0.08, OR).g(G_FALDA));
        }
        _ => {}
    }
}

/// Sposta una forma di `t`.
fn sposta(p: &mut Prim, t: V3) {
    p.c = add(p.c, t);
    if let Shape::H { planes, .. } = &mut p.shape {
        for (n, d) in planes {
            *d += dot(*n, t);
        }
    }
}

// —— armadietto ——

/// Il riquadro che contiene il pilota in piedi e di corsa con qualunque abito e da ogni angolo:
/// mezza larghezza, sopra e sotto il punto d'appoggio, a scala 1.
pub const TELA: (f64, f64, f64) = (36.0, 72.0, 26.0);

/// Larghezza e altezza di [`ritratto`].
pub const RITRATTO: (usize, usize) = (72, 64);

/// L'anteprima di un capo addosso al pilota in piedi, inquadrata sul suo posto (ARGB, 0 =
/// trasparente); quello che si porta sulla schiena si vede da dietro.
pub fn ritratto(ab: Abiti, posto: usize, c: u32) -> Vec<u32> {
    let (w, h) = RITRATTO;
    // scala, quota al centro del riquadro e spostamento di lato: il capo intero e al centro
    let (s, zc, lato) = match (posto.min(N - 1), ab.id(posto.min(N - 1))) {
        (CAPPELLO, _) => (2.2, 51.0, 0),
        (TORSO, "camice") => (1.9, 28.0, 0),
        (TORSO, _) => (2.35, 30.0, 0),
        (ACCESSORIO, "palloncino") => (1.35, 44.0, -4),
        (ACCESSORIO, "mantello") => (1.3, 32.0, 0),
        (ACCESSORIO, "zaino" | "jetpack" | "chitarra" | "leccalecca") => (1.45, 35.0, 0),
        (ACCESSORIO, "salvagente") => (1.5, 34.0, 2),
        (ACCESSORIO, _) => (1.6, 40.0, 0),
        (PANTALONI, _) => (2.3, 12.0, 2),
        (SCARPE, "pinne") => (2.4, 8.0, 6),
        (SCARPE, _) => (3.1, 7.5, 5),
        (CAPELLI, _) => (1.75, 47.0, 0),
        (TINTA, _) => (2.4, 45.0, 0),
        _ => (2.2, 40.0, 0),
    };
    // i capelli si scelgono senza cappello
    let ab = if posto == CAPELLI || posto == TINTA { ab.con(CAPPELLO, 0) } else { ab };
    let dietro = posto == ACCESSORIO
        && ["zaino", "mantello", "ali", "jetpack", "chitarra", "leccalecca"].contains(&ab.id(posto))
        || posto == CAPELLI && ab.id(posto) == "treccia";
    // ogni capo dall'angolo in cui le sue facce grandi non cadono a mezza luce
    let az = match ab.id(posto.min(N - 1)) {
        _ if !dietro => 0.75,
        "ali" => 2.5,
        "zaino" => 2.92,
        _ => 2.8,
    };
    let el = 0.2f64;
    let mut out = vec![0; w * h];
    let Some(m) = model("carletto") else { return out };
    let sp = crate::sol::render(&m(c, 0, IN_PIEDI | ab.variante()), az, el, s, crate::sol::Sky::Day);
    let (dx, dy) = (w as i32 / 2 + lato - sp.ox, h as i32 / 2 + (zc * s * cos(el)) as i32 - sp.oy);
    for y in 0..sp.h {
        for x in 0..sp.w {
            let (u, v) = (x as i32 + dx, y as i32 + dy);
            if let (Some(p), true) = (sp.at(x, y), u >= 0 && v >= 0 && u < w as i32 && v < h as i32) {
                out[v as usize * w + u as usize] = 0xff00_0000 | p;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sol::{render, Sky};

    #[test]
    fn si_salvano_e_si_rileggono() {
        let ab = Abiti::leggi("cowboy,felpa,,jeans,");
        assert_eq!(ab.scrivi(), "cowboy,felpa,,jeans");
        assert_eq!(Abiti::da(ab.variante(), 0), ab);
        assert_eq!(Abiti::default().scrivi(), "");
        assert_eq!(Abiti::leggi(""), Abiti::default());
        // un capo di una versione più nuova vale «di serie», gli altri restano
        assert_eq!(Abiti::leggi("tricorno-laser,felpa,x,jeans,y,z").scrivi(), ",felpa,,jeans");
        // togliere i vestiti lascia pelle e capelli
        let ab = Abiti::leggi("cowboy,,,,,afro,rosa,blu").spoglia();
        assert!(ab.svestito());
        assert_eq!(ab.scrivi(), ",,,,,afro,rosa,blu");
        // la variante non tocca i due bit bassi e ogni capo si ritrova
        for (p, elenco) in CAPI.iter().enumerate() {
            assert!(elenco.len() <= 1 << BIT, "posto {p}");
            assert_eq!(elenco[0].0, "");
            for i in 0..elenco.len() {
                let a = Abiti::default().con(p, i);
                assert_eq!(a.variante() & 3, 0);
                assert_eq!(Abiti::da(a.variante(), 0), a);
                assert_eq!(Abiti::leggi(&a.scrivi()), a, "{:?}", elenco[i]);
                assert_eq!(elenco.iter().filter(|k| k.0 == elenco[i].0).count(), 1, "id ripetuto");
            }
        }
    }

    #[test]
    fn ogni_capo_si_vede_in_piedi() {
        let m = model("carletto").unwrap();
        let foto = |ab: Abiti| {
            [0.75, 2.6].map(|az| {
                let s = render(&m(0x2b8fd6, 0, IN_PIEDI | ab.variante()), az, 0.2, 2.0, Sky::Day);
                (s.w, s.h, s.px)
            })
        };
        let base = foto(Abiti::default());
        for (p, elenco) in CAPI.iter().enumerate() {
            for (i, k) in elenco.iter().enumerate().skip(1) {
                if k.0 == "nudo" {
                    continue; // a piedi è già senza casco
                }
                assert_ne!(foto(Abiti::default().con(p, i)), base, "{k:?}");
            }
        }
    }

    #[test]
    fn la_tela_contiene_ogni_abito() {
        let m = model("carletto").unwrap();
        let (side, su, giu) = TELA;
        let ingombranti = [
            "mago,,mantello,,pinne",
            "cilindro,,palloncino,,",
            ",,ali,,",
            "cowboy,,chitarra,,",
            ",,leccalecca,,,torre",
            ",,,,,palma",
            ",,,,,treccia",
            ",,,,,medusa",
            ",,,,,cresta",
            ",,,,,nido",
            "festa",
        ];
        for ab in ingombranti.map(Abiti::leggi) {
            for v in [ab.variante(), IN_PIEDI | ab.variante()] {
                for i in 0..12 {
                    for el in [0.08, 0.32, 1.05] {
                        for f in [0, 2, 5] {
                            let s = render(&m(0x2b8fd6, f, v), i as f64 * TAU / 12.0, el, 1.0, Sky::Day);
                            let (l, r) = (s.ox as f64, (s.w as i32 - s.ox) as f64);
                            assert!(l <= side && r <= side, "{} larghezza {l} {r}", ab.scrivi());
                            assert!(s.oy as f64 <= su, "{} sopra {}", ab.scrivi(), s.oy);
                            assert!((s.h as i32 - s.oy) as f64 <= giu, "{} sotto {}", ab.scrivi(), s.h as i32 - s.oy);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn i_ritratti_mostrano_il_capo() {
        for (p, elenco) in CAPI.iter().enumerate() {
            let base = ritratto(Abiti::default(), p, 0x2b8fd6);
            assert!(base.iter().filter(|p| **p != 0).count() > 300, "posto {p}");
            for (i, k) in elenco.iter().enumerate().skip(1).filter(|(_, k)| k.0 != "nudo") {
                assert_ne!(ritratto(Abiti::default().con(p, i), p, 0x2b8fd6), base, "{k:?}");
            }
        }
    }

    #[test]
    fn in_prima_persona_niente_davanti_agli_occhi() {
        // con qualunque capo le forme che restano sono quelle senza testa, busto e copricapo, e
        // nessuna copre gli occhi
        for skin in SKINS {
            let m = model(skin).unwrap();
            let (_, eye) = crate::intro::cockpit_prims(m(0x808080, 0, 0), skin);
            for (p, elenco) in CAPI.iter().enumerate() {
                for i in 1..elenco.len() {
                    let v = Abiti::default().con(p, i).variante();
                    let (keep, _) = crate::intro::cockpit_prims(m(0x808080, 0, v), skin);
                    assert!(!keep.iter().any(sulla_testa), "{skin} {}", elenco[i].0);
                    let base = crate::intro::cockpit_prims(m(0x808080, 0, 0), skin).0;
                    let vicino = |ps: &[Prim]| ps.iter().filter(|q| len(sub(q.c, eye)) < 3.0).count();
                    assert!(vicino(&keep) <= vicino(&base) + 1, "{skin} {}", elenco[i].0);
                }
            }
        }
    }
}
