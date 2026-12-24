//! I colori del posto. Il file del tratto porta, per ogni pezzo, 3-5 colori letti dalle viste
//! satellitari aperte: dall'alto sono scuri e spenti, quindi qui si riportano su una tavolozza
//! leggibile (stessa tinta, chiarezza e forza nei limiti del motore). Senza dati, tavolozze pronte
//! per stagione.

/// Che cosa si vede dal finestrino.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Terreno {
    Campi,
    Vigna,
    Ulivi,
    Prato,
    Bosco,
    Macchia,
    Roccia,
    Sabbia,
    Acqua,
    Mare,
    Paese,
    Citta,
    Industria,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stagione {
    Primavera,
    Estate,
    Autunno,
    Inverno,
}

/// I colori pronti da usare (0xRRGGBB): di ogni cosa chiaro, medio, scuro.
#[derive(Clone, Debug, PartialEq)]
pub struct Tavolozza {
    pub erba: [u32; 3],
    pub campi: Vec<u32>,
    pub chioma: [u32; 3],
    pub terra: u32,
    pub acqua: [u32; 2],
    pub tetti: [u32; 2],
}

/// Da 0xRRGGBB a (chiarezza, a, b) di OKLab: qui le distanze sono quelle dell'occhio.
pub fn oklab(c: u32) -> [f64; 3] {
    let f = |s: u32| {
        let v = (c >> s & 255) as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (f(16), f(8), f(0));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

/// Il contrario di [`oklab`].
pub fn da_oklab(v: [f64; 3]) -> u32 {
    let l = (v[0] + 0.3963377774 * v[1] + 0.2158037573 * v[2]).powi(3);
    let m = (v[0] - 0.1055613458 * v[1] - 0.0638541728 * v[2]).powi(3);
    let s = (v[0] - 0.0894841775 * v[1] - 1.291485548 * v[2]).powi(3);
    let f = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u32
    };
    (f(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s) << 16)
        | (f(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s) << 8)
        | f(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)
}

/// Quanto due colori sono diversi per l'occhio (0 = uguali; 0,1 si distingue bene).
pub fn distanza(a: u32, b: u32) -> f64 {
    let (p, q) = (oklab(a), oklab(b));
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// Un colore con un'altra chiarezza (stessa tinta).
pub fn luce(c: u32, dl: f64) -> u32 {
    let v = oklab(c);
    da_oklab([(v[0] + dl).clamp(0.05, 0.98), v[1], v[2]])
}

/// Chiarezza e forza (croma) ammesse per un ruolo, e la fascia di tinte in gradi.
struct Ruolo {
    l: [f64; 2],
    c: [f64; 2],
    h: [f64; 2],
}
const ERBA: Ruolo = Ruolo { l: [0.59, 0.72], c: [0.07, 0.115], h: [98.0, 140.0] };
const CAMPO: Ruolo = Ruolo { l: [0.52, 0.80], c: [0.04, 0.11], h: [48.0, 140.0] };
const CHIOMA: Ruolo = Ruolo { l: [0.44, 0.60], c: [0.06, 0.12], h: [105.0, 150.0] };
const TERRA: Ruolo = Ruolo { l: [0.50, 0.68], c: [0.03, 0.09], h: [40.0, 95.0] };
const ACQUA: Ruolo = Ruolo { l: [0.53, 0.66], c: [0.05, 0.10], h: [150.0, 222.0] };
const TETTO: Ruolo = Ruolo { l: [0.50, 0.66], c: [0.05, 0.12], h: [28.0, 65.0] };

impl Ruolo {
    /// Il colore portato nel ruolo: tinta e differenze del posto, chiarezza e forza leggibili.
    /// `media` = chiarezza media dei colori di quel pezzo (l'ombra della foto si toglie).
    fn porta(&self, c: u32, media: f64) -> u32 {
        let v = oklab(c);
        let (lm, cr) = ((self.l[0] + self.l[1]) / 2.0, v[1].hypot(v[2]));
        let l = (lm + (v[0] - media) * 1.1).clamp(self.l[0], self.l[1]);
        let k = (cr * 2.3).clamp(self.c[0], self.c[1]);
        let h = v[2].atan2(v[1]).to_degrees().rem_euclid(360.0);
        let h = if cr < 0.012 { (self.h[0] + self.h[1]) / 2.0 } else { h.clamp(self.h[0], self.h[1]) }.to_radians();
        da_oklab([l, k * h.cos(), k * h.sin()])
    }
}

fn tinta(c: u32) -> (f64, f64, f64) {
    let v = oklab(c);
    (v[0], v[1].hypot(v[2]), v[2].atan2(v[1]).to_degrees().rem_euclid(360.0))
}

fn tre(c: u32, su: f64, giu: f64) -> [u32; 3] {
    [luce(c, su), c, luce(c, -giu)]
}

impl Tavolozza {
    /// La tavolozza generica: quando il file non ha colori.
    pub fn stagione(s: Stagione) -> Tavolozza {
        let (erba, campi, chioma, terra) = match s {
            Stagione::Primavera => (0x6aa84a, [0x7fb552, 0x9cc25e, 0xc9b26a, 0x6b9c48], 0x4f9a3f, 0x9a7a52),
            Stagione::Estate => (0x7f9f4a, [0xd8b85e, 0xc8a452, 0x93a852, 0xb98f56], 0x4f8f3f, 0xa8845a),
            Stagione::Autunno => (0x86984a, [0xa8834f, 0x9a9450, 0xb79a5a, 0x7f7a44], 0x7f8436, 0x8f6c48),
            Stagione::Inverno => (0x72904c, [0x8f7552, 0x7d9a50, 0xa08a62, 0x6f8c4a], 0x5a7f45, 0x856a4c),
        };
        Tavolozza {
            erba: tre(erba, 0.06, 0.07),
            campi: campi.to_vec(),
            chioma: tre(chioma, 0.12, 0.14),
            terra,
            acqua: [0x4f97b0, 0x458aa2],
            tetti: [0xc0604a, 0xb06a48],
        }
    }

    /// Dai colori della foto satellitare di un pezzo (3-5, in ordine di quanto spazio occupano).
    pub fn satellite(colori: &[u32], ter: Terreno, s: Stagione) -> Tavolozza {
        let base = Tavolozza::stagione(s);
        if colori.is_empty() {
            return base;
        }
        let media = colori.iter().map(|c| tinta(*c).0).sum::<f64>() / colori.len() as f64;
        // chi fa che cosa: il più verde è l'erba, il più scuro fra i verdi la chioma, il più rosso
        // (non verde) terra e tetti, i freddi l'acqua
        let caldo = |c: &u32| {
            let (_, k, h) = tinta(*c);
            k > 0.012 && !(100.0..330.0).contains(&h)
        };
        let verde = |c: &u32| {
            let (_, k, h) = tinta(*c);
            k > 0.008 && (85.0..175.0).contains(&h)
        };
        let freddo = |c: &u32| {
            let (_, k, h) = tinta(*c);
            k > 0.012 && (175.0..290.0).contains(&h)
        };
        let ch = |c: &&u32| (tinta(**c).0 * 1e4) as i64;
        let verdi: Vec<u32> = colori.iter().copied().filter(|c| verde(c)).collect();
        // dove di verde non ce n'è (tetti, piazzali) il verde si ricava dal colore più diffuso: un
        // prato generico acceso in mezzo ai colori del posto si noterebbe
        let erba = verdi.iter().max_by_key(ch).or(colori.first()).map_or(base.erba[1], |c| ERBA.porta(*c, media));
        let chioma = verdi
            .iter()
            .min_by_key(ch)
            .or(colori.iter().min_by_key(ch))
            .map_or(base.chioma[1], |c| CHIOMA.porta(*c, media.min(0.45)));
        let terra = colori
            .iter()
            .filter(|c| caldo(c))
            .max_by_key(ch)
            .or(colori.iter().max_by_key(ch))
            .map_or(base.terra, |c| TERRA.porta(*c, media));
        let mut campi: Vec<u32> =
            colori.iter().filter(|c| !freddo(c) || ter == Terreno::Campi).map(|c| CAMPO.porta(*c, media)).collect();
        campi.dedup();
        // campi tutti uguali: dall'aereo si vedrebbe un tappeto
        while campi.len() < 3 {
            let k = campi.len() as f64;
            let c = campi.first().copied().unwrap_or(erba);
            // più scuro o più chiaro, ma sempre dentro la fascia leggibile
            let dl = 0.05 * k * if campi.len().is_multiple_of(2) { -1.0 } else { 1.0 };
            campi.push(luce(c, dl.max(CAMPO.l[0] - 0.02 - oklab(c)[0])));
        }
        let acqua = colori.iter().find(|c| freddo(c)).map_or(base.acqua[0], |c| ACQUA.porta(*c, media));
        let urbano = matches!(ter, Terreno::Citta | Terreno::Paese | Terreno::Industria);
        let tetto = colori
            .iter()
            .filter(|c| urbano && caldo(c))
            .max_by_key(|c| (tinta(**c).1 * 1e4) as i64)
            .map_or(base.tetti[0], |c| TETTO.porta(*c, media));
        Tavolozza {
            erba: tre(erba, 0.06, 0.07),
            campi,
            chioma: tre(chioma, 0.12, 0.13),
            terra,
            acqua: [acqua, luce(acqua, -0.05)],
            tetti: [tetto, luce(tetto, -0.05)],
        }
    }

    /// Tutti i colori che finiscono dietro ai mezzi.
    pub fn tutti(&self) -> Vec<u32> {
        let mut v = self.campi.clone();
        v.extend(self.erba);
        v.extend(self.acqua);
        v.push(self.terra);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_andata_e_ritorno() {
        for c in [0xe53935, 0x2b8fd6, 0x43a047, 0x808080, 0x10141a, 0xffffff] {
            assert!(distanza(c, da_oklab(oklab(c))) < 0.004, "{c:06x}");
        }
    }

    /// Qualunque cosa arrivi dalla foto, il terreno resta staccato dal contorno scuro dei mezzi,
    /// dall'asfalto e dai colori vivi delle skin.
    #[test]
    fn terreno_leggibile_dietro_i_mezzi() {
        let mut n = 0u32;
        let mut caso = || {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            n >> 8
        };
        for k in 0..3000 {
            let quanti = k % 5 + 1;
            let col: Vec<u32> = (0..quanti).map(|_| caso() & 0xff_ffff).collect();
            for ter in [Terreno::Campi, Terreno::Bosco, Terreno::Citta] {
                let t = Tavolozza::satellite(&col, ter, Stagione::Estate);
                for c in t.tutti() {
                    let v = oklab(c);
                    assert!(v[0] > 0.40 && v[0] < 0.90, "{c:06x} chiarezza {}", v[0]);
                    assert!(v[1].hypot(v[2]) < 0.14, "{c:06x} troppo vivo");
                    assert!(distanza(c, 0x15161a) > 0.24, "{c:06x} si confonde col contorno");
                    for m in [0xe53935, 0x2b8fd6, 0x8e24aa, 0xff5fa2, 0xffd23a] {
                        assert!(distanza(c, m) > 0.06, "{c:06x} si confonde con {m:06x}");
                    }
                }
            }
        }
    }
}
