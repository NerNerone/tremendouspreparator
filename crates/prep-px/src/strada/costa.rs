//! La costa vera: per ogni punto della strada il file dice dove comincia la sabbia e dove l'acqua.
//! Così una baia è una baia: lungomare, spiaggia larga com'è davvero, battigia, acqua bassa e fonda.
//! Più in là di mezzo chilometro la riva opposta viene dalla pianta della zona.

use super::cartelli::{Cartello, Tipo};
use super::colori::Tavolozza;
use super::dati::{Scena, Tratto};
use super::geo::{PS, U};
use super::{Modo, Strada};
use crate::draw::{skin_item, Item, SkinOpt};
use crate::js::{hash, modp};
use crate::scene::{h2, Camera};
use crate::sol::{mix, Sky, PI};
use std::rc::Rc;

/// Nessuna riva da questa parte.
pub const LONTANA: f32 = 1e9;

/// La riva da un lato: distanze in metri dalla strada, un valore ogni `passo` metri da `da`.
#[derive(Clone, Debug, Default)]
pub struct Riva {
    pub sinistra: bool,
    pub da: f64,
    pub passo: f64,
    pub mare: Vec<f64>,
    pub sabbia: Vec<f64>,
}

impl Riva {
    /// (sabbia, acqua) al metro `m`; oltre gli estremi la costa si allontana, non si taglia.
    pub fn a(&self, m: f64) -> Option<(f64, f64)> {
        let n = self.mare.len();
        if n == 0 {
            return None;
        }
        let u = (m - self.da) / self.passo;
        let fuori = (-u).max(u - (n - 1) as f64).max(0.0) * self.passo;
        if fuori > 160.0 {
            return None;
        }
        let u = u.clamp(0.0, (n - 1) as f64);
        let (i, f) = (u as usize, u.fract());
        let j = (i + 1).min(n - 1);
        let l = |v: &[f64]| v[i] * (1.0 - f) + v[j] * f;
        let via = (fuori / 160.0).powi(2) * 420.0;
        Some((l(&self.sabbia) + via, l(&self.mare) + via))
    }
    pub fn gira(&mut self, m: f64) {
        self.da = m - self.da - (self.mare.len().max(1) - 1) as f64 * self.passo;
        self.sinistra = !self.sinistra;
        self.mare.reverse();
        self.sabbia.reverse();
    }
}

/// Tutta la zona dall'alto, orientata a nord: `n` x `n` celle, più una griglia rada di altezze.
#[derive(Clone, Debug, Default)]
pub struct Pianta {
    pub x: f64,
    pub y: f64,
    pub l: f64,
    pub n: usize,
    pub k: Vec<u8>,
    pub na: usize,
    pub alt: Vec<f32>,
}

pub const MARE: u8 = 6;
pub const LAGO: u8 = 7;

impl Pianta {
    pub fn leggi(x: f64, y: f64, l: f64, n: usize, k: &str, na: usize, alt: Vec<f32>) -> Option<Pianta> {
        if !(2..=2048).contains(&n) || na > 2048 {
            return None;
        }
        let v = corse(k, n * n)?;
        let alt = if alt.len() == na * na { alt } else { vec![] };
        (l > 0.0).then_some(Pianta { x, y, l, n, k: v, na: if alt.is_empty() { 0 } else { na }, alt })
    }
    /// Che cosa c'è nel punto (metri, x a est e y a nord).
    pub fn cosa(&self, x: f64, y: f64) -> u8 {
        let q = self.n as f64 / self.l;
        let c = |v: f64| (v.max(0.0) as usize).min(self.n - 1);
        self.k[c((self.y - y) * q) * self.n + c((x - self.x) * q)]
    }
    /// Quanto è acqua il punto: 0 terra, 1 mare, con la costa che passa liscia a 0,5.
    pub fn acqua(&self, x: f64, y: f64) -> f64 {
        let q = self.n as f64 / self.l;
        let m = (self.n - 1) as f64;
        let (u, v) = (((x - self.x) * q - 0.5).clamp(0.0, m), ((self.y - y) * q - 0.5).clamp(0.0, m));
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u.fract(), v.fract());
        let e = |i: usize, j: usize| (self.k[j.min(self.n - 1) * self.n + i.min(self.n - 1)] == MARE) as u8 as f64;
        (e(i, j) * (1.0 - fu) + e(i + 1, j) * fu) * (1.0 - fv) + (e(i, j + 1) * (1.0 - fu) + e(i + 1, j + 1) * fu) * fv
    }
    /// L'altezza (decine di metri), liscia.
    pub fn quota(&self, x: f64, y: f64) -> f64 {
        if self.na < 2 {
            return 0.0;
        }
        let q = self.na as f64 / self.l;
        let m = (self.na - 1) as f64;
        let (u, v) = (((x - self.x) * q - 0.5).clamp(0.0, m), ((self.y - y) * q - 0.5).clamp(0.0, m));
        let (i, j) = (u as usize, v as usize);
        let s = |f: f64| f * f * (3.0 - 2.0 * f);
        let (fu, fv) = (s(u.fract()), s(v.fract()));
        let e = |i: usize, j: usize| self.alt[j.min(self.na - 1) * self.na + i.min(self.na - 1)] as f64;
        (e(i, j) * (1.0 - fu) + e(i + 1, j) * fu) * (1.0 - fv) + (e(i, j + 1) * (1.0 - fu) + e(i + 1, j + 1) * fu) * fv
    }
}

/// La forma vera dell'acqua e della sabbia attorno alla strada, a quadri di celle quadrate: di ogni
/// cella si tiene la distanza (metri, positiva dentro) dalla riva e dal bordo della spiaggia.
#[derive(Clone, Debug)]
pub struct Acque {
    /// lato di una cella in metri
    p: f64,
    /// celle per lato di un quadro
    n: usize,
    i0: i64,
    j0: i64,
    largo: usize,
    /// quale quadro sta in ogni casella (0 = nessuno)
    dove: Vec<u16>,
    quadri: Vec<Vec<[f32; 2]>>,
}

/// Fin dove si misura la distanza dalla riva, in celle.
const RAGGIO: usize = 16;

/// Distanza in celle dal bordo di ciò che è `dentro`: positiva dentro, negativa fuori.
fn distanza(l: usize, dentro: &[bool]) -> Vec<f32> {
    const D: f32 = std::f32::consts::SQRT_2;
    let max = RAGGIO as f32 - 1.0;
    let verso = |v: bool| {
        let mut d: Vec<f32> = dentro.iter().map(|q| if *q == v { max } else { 0.0 }).collect();
        for j in 0..l {
            for i in 0..l {
                let mut m = d[j * l + i];
                if i > 0 {
                    m = m.min(d[j * l + i - 1] + 1.0);
                }
                if j > 0 {
                    m = m.min(d[(j - 1) * l + i] + 1.0);
                    if i > 0 {
                        m = m.min(d[(j - 1) * l + i - 1] + D);
                    }
                    if i + 1 < l {
                        m = m.min(d[(j - 1) * l + i + 1] + D);
                    }
                }
                d[j * l + i] = m;
            }
        }
        for j in (0..l).rev() {
            for i in (0..l).rev() {
                let mut m = d[j * l + i];
                if i + 1 < l {
                    m = m.min(d[j * l + i + 1] + 1.0);
                }
                if j + 1 < l {
                    m = m.min(d[(j + 1) * l + i] + 1.0);
                    if i > 0 {
                        m = m.min(d[(j + 1) * l + i - 1] + D);
                    }
                    if i + 1 < l {
                        m = m.min(d[(j + 1) * l + i + 1] + D);
                    }
                }
                d[j * l + i] = m;
            }
        }
        d
    };
    let (a, b) = (verso(true), verso(false));
    dentro.iter().zip(a.iter().zip(b)).map(|(q, (a, b))| if *q { a - 0.5 } else { 0.5 - b }).collect()
}

impl Acque {
    /// `b`: i quadri (colonna, riga, celle da nord-ovest: 0 terra, 1 mare, 2 sabbia, 3 lago o fiume).
    pub fn nuove(p: f64, n: usize, b: &[(i64, i64, Vec<u8>)]) -> Option<Acque> {
        let (i0, i1) = (b.iter().map(|q| q.0).min()?, b.iter().map(|q| q.0).max()?);
        let (j0, j1) = (b.iter().map(|q| q.1).min()?, b.iter().map(|q| q.1).max()?);
        let (largo, alto) = ((i1 - i0 + 1) as usize, (j1 - j0 + 1) as usize);
        if n < RAGGIO
            || p <= 0.0
            || b.len() > 60_000
            || largo.checked_mul(alto)? > 4_000_000
            || b.iter().any(|q| q.2.len() != n * n)
        {
            return None;
        }
        let mut dove = vec![0u16; largo * alto];
        for (k, q) in b.iter().enumerate() {
            dove[(q.1 - j0) as usize * largo + (q.0 - i0) as usize] = k as u16 + 1;
        }
        let mut o = Acque { p, n, i0, j0, largo, dove, quadri: vec![] };
        let l = n + 2 * RAGGIO;
        for (bi, bj, celle) in b {
            // il quadro con un bordo dei vicini; dove il vicino manca si ripete la cella più vicina
            let mut w = vec![0u8; l * l];
            for y in 0..l {
                for x in 0..l {
                    let (u, v) = (x as i64 - RAGGIO as i64, y as i64 - RAGGIO as i64);
                    let m = n as i64;
                    let k = o.casella(bi + u.div_euclid(m), bj - v.div_euclid(m));
                    w[y * l + x] = if k > 0 {
                        b[k - 1].2[(v.rem_euclid(m) * m + u.rem_euclid(m)) as usize]
                    } else {
                        celle[(v.clamp(0, m - 1) * m + u.clamp(0, m - 1)) as usize]
                    };
                }
            }
            let campo = |f: &dyn Fn(u8) -> bool| distanza(l, &w.iter().map(|c| f(*c)).collect::<Vec<_>>());
            let (acqua, riva) = (campo(&|c| c & 1 == 1), campo(&|c| c > 0));
            // resta una cella di bordo: basta per passare lisci da un quadro all'altro
            let mut q = Vec::with_capacity((n + 2) * (n + 2));
            for y in RAGGIO - 1..=RAGGIO + n {
                for x in RAGGIO - 1..=RAGGIO + n {
                    q.push([acqua[y * l + x] * p as f32, riva[y * l + x] * p as f32]);
                }
            }
            o.quadri.push(q);
        }
        Some(o)
    }
    fn casella(&self, i: i64, j: i64) -> usize {
        let (a, b) = (i - self.i0, j - self.j0);
        if a < 0 || b < 0 || a as usize >= self.largo {
            return 0;
        }
        self.dove.get(b as usize * self.largo + a as usize).map_or(0, |k| *k as usize)
    }
    /// (acqua, spiaggia): metri dentro l'acqua e dentro la spiaggia o l'acqua, nel punto in metri.
    #[inline]
    pub fn a(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let l = self.p * self.n as f64;
        let (i, j) = ((x / l).floor(), (y / l).floor());
        let k = self.casella(i as i64, j as i64);
        if k == 0 {
            return None;
        }
        let q = &self.quadri[k - 1];
        let (u, v) = ((x - i * l) / self.p + 0.5, ((j + 1.0) * l - y) / self.p + 0.5);
        let (a, b) = (u as usize, v as usize);
        let (fu, fv) = (u.fract(), v.fract());
        let w = self.n + 2;
        let (a, b) = (a.min(w - 2), b.min(w - 2));
        let e = |k: usize| {
            let z = |a: usize, b: usize| q[b * w + a][k] as f64;
            (z(a, b) * (1.0 - fu) + z(a + 1, b) * fu) * (1.0 - fv)
                + (z(a, b + 1) * (1.0 - fu) + z(a + 1, b + 1) * fu) * fv
        };
        Some((e(0), e(1)))
    }
}

/// Le celle si scrivono in corse: una lettera e quante volte (base 36).
pub fn corse(k: &str, n: usize) -> Option<Vec<u8>> {
    let mut v = Vec::with_capacity(n);
    let b = k.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i].wrapping_sub(b'a');
        i += 1;
        let da = i;
        while i < b.len() && !b[i].is_ascii_lowercase() {
            i += 1;
        }
        let q = if i == da { 1 } else { usize::from_str_radix(k.get(da..i)?, 36).ok()? };
        if v.len() + q > n {
            return None;
        }
        v.resize(v.len() + q, c);
    }
    (v.len() == n).then_some(v)
}

impl Tratto {
    /// Quanto si è dentro l'acqua e dentro la spiaggia (metri), nel punto in metri: prima le celle
    /// fini attorno alla strada, più in là quelle larghe.
    pub fn acqua(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.acque.iter().find_map(|a| a.a(x, y))
    }
    /// (sabbia, acqua) in metri dalla strada, da quel lato, se il mare è vicino.
    pub fn riva(&self, m: f64, sinistra: bool) -> Option<(f64, f64)> {
        self.costa.iter().filter(|r| r.sinistra == sinistra).filter_map(|r| r.a(m)).min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Le onde sulla battigia: di quanto l'acqua sale (positivo) in quel punto.
fn onda(s: f64, t: f64) -> f64 {
    6.0 * (s * 0.021).sin() + 4.0 * (s * 0.053 + 1.0).sin() + 7.0 * (t * 0.7 + s * 0.004).sin()
}

/// L'acqua a `q` unità dalla battigia: schiuma, acqua bassa, poi fonda, a fasce pulite.
fn acqua(q: f64, s: f64, k: f64, t: f64, night: bool) -> u32 {
    let mosso = q + 10.0 * (s * 0.011 + 2.0).sin();
    if q < 5f64.max(k * 0.9) {
        return 0xf4fbff;
    }
    // la seconda onda, spezzata, che arriva piano
    let u = 78.0 - modp(t * 9.0 + 40.0 * hash((s / 190.0).floor()), 78.0);
    if k < 6.0 && (q - u - 8.0).abs() < 1.8f64.max(k * 0.5) && modp(s, 190.0) < 120.0 {
        return 0xdff4f6;
    }
    let base = if mosso < 80.0 {
        0x8ed6d4
    } else if mosso < 210.0 {
        0x62c0d0
    } else if mosso < 520.0 {
        0x43a4c6
    } else {
        0x3690ba
    };
    // increspature: trattini lungo la riva, pochi e tutti dello stesso verso
    let (a, b) = (26f64.max(k * 5.0), 11f64.max(k * 2.0));
    let riga = (q / b).floor();
    let cella = ((s + riga * 17.0) / a).floor();
    let vivo = h2(cella + (t * 0.55 + hash(riga) * 3.0).floor() * 7.0, riga) > 0.93;
    if vivo && modp(q, b) < (k * 1.1).max(2.2) {
        return if night { 0x8fb4d8 } else { mix(base, 0xffffff, 0.38) };
    }
    base
}

fn sabbia(w: f64, a: f64, s: f64, k: f64, nz: f64) -> u32 {
    if w < 17.0 {
        0xc9ae7c
    } else if w < 30.0 {
        0xdcc592
    } else if a < 7f64.max(k) {
        0xd9c58e
    } else if k < 5.0 && modp(w + 5.0 * (s * 0.03).sin(), 46.0) < 1.6 {
        // i segni del trattore che la pettina
        0xe2cd98
    } else if nz > 0.93 {
        0xf6e8c0
    } else {
        0xeedcab
    }
}

impl Strada {
    /// Le distanze della riva per campione: [sabbia, acqua] a destra e a sinistra (unità).
    pub(super) fn rive(&self) -> Vec<[f32; 4]> {
        (0..self.di.len())
            .map(|i| {
                let m = i as f64 * PS / self.um;
                let z = &self.sez[self.di[i] as usize];
                let lungo = self.t.pezzi[self.di[i] as usize].scena == Scena::Lungomare;
                let mut o = [LONTANA; 4];
                for sin in [false, true] {
                    if let Some((b, a)) = self.t.riva(m, sin) {
                        // la strada disegnata è un po' più larga: la riva non ci passa sotto
                        let min = if sin { z.sx } else { z.dx } + if lungo { 74.0 } else { 34.0 };
                        let a = (a * U).max(min + 26.0);
                        o[sin as usize * 2] = (b * U).max(min).min(a) as f32;
                        o[sin as usize * 2 + 1] = a as f32;
                    }
                }
                o
            })
            .collect()
    }

    /// (sabbia, acqua) in unità al campione `i`, da quel lato.
    #[inline]
    pub(super) fn riva_i(&self, i: usize, sinistra: bool) -> (f64, f64) {
        let r = &self.riva[i.min(self.riva.len() - 1)][if sinistra { 2..4 } else { 0..2 }];
        (r[0] as f64, r[1] as f64)
    }

    /// Il colore se lì c'è la spiaggia o l'acqua, sennò niente (decide il terreno). `d` è la distanza
    /// dalla strada, `x` e `y` il punto del mondo: la forma viene dal mondo, mai dalla strada, così
    /// in curva la riva non si piega.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub(super) fn costa(&self, d: f64, x: f64, y: f64, k: f64, nz: f64, t: f64) -> Option<u32> {
        if self.t.acque.is_empty() {
            return None;
        }
        let night = self.sky == Sky::Night;
        // lungo la riva: una coordinata del mondo, che non dipende dalla strada
        let s = x * 0.8 + y * 0.6;
        let fine = self.t.acque[0].a(x / U, y / U);
        let q = match fine {
            Some(q) => q,
            // attorno alla strada le celle fini dicono tutto: se tacciono è terra
            None if d.abs() < 300.0 * U => return None,
            None => match self.t.acque.get(1).and_then(|a| a.a(x / U, y / U)) {
                Some(q) => q,
                None => {
                    let p = self.t.pianta.as_ref()?;
                    return (p.acqua(x / U, y / U) > 0.5).then(|| acqua(1e4, s, k, t, night));
                }
            },
        };
        let (mare, riva) = (q.0 * U, q.1 * U);
        let e = if k < 12.0 && mare.abs() < 60.0 { onda(s, t) } else { 0.0 };
        if mare + e > 0.0 {
            return Some(acqua(mare + e, s, k, t, night));
        }
        (riva > 0.0).then(|| sabbia(-mare - e, riva, s, k, nz))
    }

    /// C'è acqua in quel punto (unità), con `m` metri di margine?
    pub(super) fn bagnato(&self, x: f64, y: f64, m: f64) -> bool {
        self.t.acque.first().and_then(|a| a.a(x / U, y / U)).is_some_and(|q| q.0 > -m)
    }

    /// Sulla sabbia o in acqua, o a meno di `m` metri?
    pub(super) fn spiaggiato(&self, x: f64, y: f64, m: f64) -> bool {
        self.t.acque.first().and_then(|a| a.a(x / U, y / U)).is_some_and(|q| q.1 > -m)
    }

    /// Il giardino fra il lungomare e la sabbia: prato, vialetti, siepe bassa.
    pub(super) fn giardino(&self, x: f64, y: f64, k: f64, nz: f64, c: &Tavolozza) -> u32 {
        // una siepe al bordo della sabbia e vialetti a rete larga, dritti nel mondo
        let sab = -self.t.acqua(x / U, y / U).map_or(-1e3, |q| q.1) * U;
        let (u, v) = (modp(x * 0.8 + y * 0.6, 520.0), modp(y * 0.8 - x * 0.6, 390.0));
        if sab < 14.0 || u < 24.0 || v < 24.0 {
            return if nz > 0.9 { 0xd2cbb8 } else { 0xc8c0ac };
        }
        if sab < 24.0 || u < 31.0 || v < 31.0 || u > 513.0 || v > 383.0 {
            return c.chioma[if nz > 0.6 { 0 } else { 1 }];
        }
        if k < 7.0 && nz > 0.985 {
            return [0xf4f0e0, 0xffd54a, 0xe89aa8][(nz * 1e4) as usize % 3];
        }
        // annaffiato: più verde della campagna attorno
        mix(c.erba[if nz > 0.92 { 0 } else { 1 }], 0x6fae4a, 0.55)
    }

    /// Ombrelloni, cabine, gente e barche. Solo dal lato che si guarda.
    pub(super) fn spiaggia(&self, c: &Camera, modo: Modo, s0: f64, s1: f64, t: f64, items: &mut Vec<Item>) {
        if self.t.costa.is_empty() {
            return;
        }
        let (s0, s1) = (s0.max(0.0), s1.min(self.geo.l));
        for sin in [true, false] {
            if modo == Modo::Segui && sin == (self.lato > 0.0) {
                continue;
            }
            let sg = if sin { 1.0 } else { -1.0 };
            let mut metti = |s: f64, d: f64, t: Tipo| {
                let a = self.geo.pt(s, sg * d);
                let barca = matches!(t, Tipo::Barca { .. });
                let Some(z) = self.t.acqua(a.x / U, a.y / U) else { return };
                if if barca { z.0 < 12.0 } else { z.0 > -3.0 || z.1 < 1.5 } {
                    return;
                }
                let Some(q) = c.proj(a.x, a.y, 0.0) else { return };
                if q.x > -60.0 && q.x < c.w as f64 + 60.0 && q.y < c.h as f64 + 40.0 {
                    items.push(Item::pezzo(q.d, Rc::new(Cartello { p: [a.x, a.y, 0.0], t })));
                }
            };
            const P: f64 = 50.0;
            for j in (s0 / P).floor() as i64..(s1 / P).ceil() as i64 {
                let s = (j as f64 + 0.5) * P;
                let i = self.camp(s);
                let p = self.pezzo_u(s);
                let (sab, mare) = self.riva_i(i, sin);
                if mare > 1e8 || p.galleria || p.ponte {
                    continue;
                }
                // i lidi: ognuno coi suoi colori, fra uno e l'altro la spiaggia libera
                let lido = (s / 800.0).floor();
                let r = hash(lido * 5.0 + sg);
                let largo = mare - sab;
                let col = [
                    (0xe0483c, 0xfbf4e4),
                    (0x2f6fb8, 0xfbf4e4),
                    (0xf0b429, 0xfbf4e4),
                    (0x2f9a6a, 0xfbf4e4),
                    (0xe8794a, 0xf6dfa8),
                ][(r * 997.0) as usize % 5];
                let dentro = modp(s, 800.0) > 70.0 && modp(s, 800.0) < 730.0;
                if largo > 110.0 && p.scena == Scena::Lungomare && self.sky != Sky::Night {
                    if r > 0.34 && dentro {
                        let mut d = mare - 74.0;
                        let mut fila = 0;
                        while d > sab + 46.0 && fila < 7 {
                            if hash(j as f64 * 3.0 + fila as f64 * 71.0) > 0.12 {
                                metti(
                                    s,
                                    d,
                                    Tipo::Ombrellone {
                                        a: col.0,
                                        b: col.1,
                                        aperto: hash(j as f64 + fila as f64 * 13.0) > 0.1,
                                    },
                                );
                            }
                            d -= 46.0;
                            fila += 1;
                        }
                        if largo > 170.0 && j % 2 == 0 {
                            metti(s, sab + 16.0, Tipo::Cabina(if j % 4 == 0 { col.0 } else { 0x8fc4d8 }));
                        }
                    } else if hash(j as f64 * 7.0) > 0.55 {
                        // spiaggia libera: ognuno col suo colore, dove capita
                        let k = hash(j as f64 * 11.0);
                        let a = [0xe86a8a, 0x3a9ad0, 0xf4d050, 0x9a6ac0, 0xe0483c][(k * 997.0) as usize % 5];
                        metti(s, mare - 70.0 - k * (largo - 110.0), Tipo::Ombrellone { a, b: 0xfbf4e4, aperto: true });
                    }
                }
                // barche a vela e gozzi, larghi e pochi
                if j % 11 == 3 {
                    let k = hash(j as f64 * 1.7 + sg);
                    if k > 0.35 {
                        let d = mare + 230.0 + 1500.0 * hash(j as f64 * 2.9);
                        metti(
                            s + 16.0 * (t * 0.05 + k * 9.0).sin(),
                            d,
                            Tipo::Barca {
                                vela: k > 0.55,
                                c: [0xe0483c, 0x2f6fb8, 0xf0b429][(k * 991.0) as usize % 3],
                                su: (t * 1.3 + k * 30.0).sin(),
                            },
                        );
                    }
                }
            }
            // chi passeggia sulla battigia
            if modo == Modo::Prima {
                continue;
            }
            for j in (s0.max(self.s - 1300.0) / 170.0).floor() as i64..(s1 / 170.0).ceil() as i64 {
                let r = |n: f64| hash(j as f64 * 9.0 + n + sg * 500.0);
                let u = modp(t * (9.0 + 5.0 * r(1.0)) + r(2.0) * 600.0, 600.0);
                let (ds, verso) = if u < 300.0 { (u, 0.0) } else { (600.0 - u, PI) };
                let s = j as f64 * 170.0 + ds;
                let (sab, mare) = self.riva_i(self.camp(s), sin);
                if mare > 1e8 || mare - sab < 90.0 || r(3.0) > 0.6 || self.pezzo_u(s).scena != Scena::Lungomare {
                    continue;
                }
                let a = self.geo.pt(s, sg * (mare - 26.0 - 12.0 * r(4.0)));
                if self.bagnato(a.x, a.y, 0.0) || !self.spiaggiato(a.x, a.y, 0.0) {
                    continue;
                }
                let Some(q) = c.proj(a.x, a.y, 0.0) else { continue };
                if q.s < 0.13 || q.x < -10.0 || q.x > c.w as f64 + 10.0 {
                    continue;
                }
                let o = SkinOpt {
                    skin: "t_persona",
                    c: [0xe86a8a, 0x3a9ad0, 0xf4d050, 0x5a8a5a][(r(5.0) * 4.0) as usize % 4],
                    v: (r(6.0) * 12.0) as u64 * 23 + 1,
                    s: (modo == Modo::Alto).then_some(0.52),
                    fr: Some((t * (4.0 + r(7.0))) as u32 % 8),
                    ..Default::default()
                };
                items.extend(skin_item(c, a.x, a.y, 0.0, a.h + verso, o));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pianta_si_legge_e_la_costa_e_liscia() {
        // 4 x 4: le due colonne a ovest sono mare
        let p = Pianta::leggi(0.0, 400.0, 400.0, 4, "g2a2g2a2g2a2g2a2", 0, vec![]).unwrap();
        assert_eq!((p.cosa(50.0, 350.0), p.cosa(350.0, 50.0)), (MARE, 0));
        assert!(p.acqua(60.0, 200.0) > 0.99 && p.acqua(340.0, 200.0) < 0.01);
        assert!((p.acqua(200.0, 200.0) - 0.5).abs() < 1e-9);
        assert!(Pianta::leggi(0.0, 0.0, 400.0, 4, "gZ", 0, vec![]).is_none());
    }

    #[test]
    fn la_riva_passa_liscia_da_un_quadro_all_altro() {
        // due quadri affiancati: mare a ovest, dieci celle di sabbia, poi terra
        let riga = |da: usize| {
            (0..32 * 32)
                .map(|k| {
                    if k % 32 + da < 20 {
                        1
                    } else if k % 32 + da < 30 {
                        2
                    } else {
                        0
                    }
                })
                .collect::<Vec<u8>>()
        };
        let a = Acque::nuove(8.0, 32, &[(0, 0, riga(0)), (1, 0, riga(32))]).unwrap();
        // la riva sta a 160 m, la fine della sabbia a 240
        assert!(a.a(150.0, 100.0).unwrap().0 > 0.0 && a.a(170.0, 100.0).unwrap().0 < 0.0);
        assert!((a.a(200.0, 128.0).unwrap().0 + 40.0).abs() < 1e-3);
        assert!(a.a(236.0, 100.0).unwrap().1 > 0.0 && a.a(244.0, 100.0).unwrap().1 < 0.0);
        let (p, q) = (a.a(255.99, 77.0).unwrap(), a.a(256.01, 77.0).unwrap());
        assert!((p.0 - q.0).abs() < 0.1 && (p.1 - q.1).abs() < 0.1);
        assert!(a.a(-5.0, 100.0).is_none() && a.a(600.0, 100.0).is_none());
    }

    #[test]
    fn la_riva_si_allontana_agli_estremi_e_si_gira() {
        let mut r = Riva {
            sinistra: true,
            da: 100.0,
            passo: 20.0,
            mare: vec![80.0, 60.0, 40.0],
            sabbia: vec![50.0, 45.0, 40.0],
        };
        assert_eq!(r.a(110.0), Some((47.5, 70.0)));
        assert!(r.a(60.0).unwrap().1 > 80.0 && r.a(320.0).is_none());
        r.gira(1000.0);
        assert!(!r.sinistra);
        assert_eq!(r.a(1000.0 - 110.0), Some((47.5, 70.0)));
    }
}
