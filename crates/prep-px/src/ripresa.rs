//! La ripresa della gara: la cinepresa che segue un mezzo e i cartellini sopra tutti. Il mezzo seguito
//! sta sempre allo stesso posto e alla stessa misura; la cinepresa gira con la strada, non coi
//! quadri disegnati, e cambiando mezzo scivola se è vicino, se no stacca netta. I cartellini non
//! si coprono, non escono dal quadro, non finiscono sotto i pannelli e non ballano col passo.

use crate::draw::{Drawn, PASSI};
use crate::griglia::Scivola;
use crate::scene::{Camera, AZ0, EL0};
use crate::track::Track;
use std::collections::HashMap;

/// Entro quante unità di pista, cambiando mezzo, la cinepresa scivola invece di staccare.
const VICINO: f64 = 260.0;
/// Secondi per scivolarci.
const PASSA: f64 = 0.7;
/// Larghezza e altezza del quadro (pixel) da cui il mezzo seguito sta a grandezza piena, col suo
/// cartellino.
const PIENA: (f64, f64) = (165.0, 150.0);
/// Il tratto di strada, dietro e davanti, che dà il verso alla cinepresa.
const STRADA: (f64, f64) = (60.0, 100.0);
/// Più piccoli di così (scala) i mezzi lontani sono macchie: non si disegnano.
pub const MINIMO: f64 = 0.09;

/// Dove sta e come guarda la cinepresa in questo quadro.
#[derive(Clone, Copy, Debug)]
pub struct Quadro {
    pub s: f64,
    pub d: f64,
    pub h: f64,
    /// grandezza del mezzo seguito
    pub misura: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Ripresa {
    chi: Option<String>,
    s: f64,
    d: f64,
    /// quanto manca per arrivare sul mezzo nuovo, lungo la strada e di lato
    ds: Scivola,
    dd: Scivola,
}

/// Con la targhetta di chi si segue in alto la scena sta più giù di tanto (punti): il cartellino ha il
/// suo posto.
pub const TARGHETTA: f64 = 30.0;

/// Grandezza del mezzo seguito in un quadro di `w` per `h` pixel: piena, o meno se non ci sta.
pub fn misura(w: usize, h: usize) -> f64 {
    let z = (w as f64 / PIENA.0).min(h as f64 / PIENA.1).min(1.0);
    PASSI.iter().copied().find(|s| *s <= z + 1e-9).unwrap_or(PASSI[PASSI.len() - 1])
}

impl Ripresa {
    /// Un quadro di `dt` secondi, `w` per `h` pixel: si segue `chi`, disegnato in (`s`, `d`) sulla pista
    /// `tr`.
    pub fn passo(
        &mut self,
        tr: &Track,
        chi: &str,
        (s, d): (f64, f64),
        (w, h): (usize, usize),
        dt: f64,
        fermo: bool,
    ) -> Quadro {
        let (s, d) = if s.is_finite() && d.is_finite() { (s, d) } else { (self.s, self.d) };
        if self.chi.as_deref() != Some(chi) {
            let salto = (self.s - s + tr.l / 2.0).rem_euclid(tr.l) - tr.l / 2.0;
            let scivola = self.chi.is_some() && salto.abs() < VICINO && !fermo;
            self.ds = Scivola::new(if scivola { salto } else { 0.0 });
            self.dd = Scivola::new(if scivola { self.d - d } else { 0.0 });
            self.chi = Some(chi.into());
        }
        (self.s, self.d) = (s + self.ds.passo_in(0.0, dt, PASSA), d + self.dd.passo_in(0.0, dt, PASSA));
        let verso = tr.verso(self.s, STRADA.0, STRADA.1);
        Quadro { s: self.s, d: self.d, h: verso, misura: misura(w, h) }
    }
}

impl Quadro {
    /// La cinepresa per un quadro di `w` per `h` pixel, alzata di `su` pixel (il foglio in basso).
    pub fn cinepresa(&self, tr: &Track, w: usize, h: usize, su: f64) -> Camera {
        let a = tr.at(self.s);
        let (x, y) = (a.x - a.h.sin() * self.d, a.y + a.h.cos() * self.d);
        let f = (w as f64 * 0.95).min(h as f64 * 1.5);
        let z = self.misura;
        let c = Camera::new(x, y, 14.0, self.h, f * 1.02 / z, f, w, h, AZ0, EL0, 34.0, Some((0.0, -su)));
        Camera { misura: z, ..c }
    }
}

/// Un cartellino da mettere sopra un mezzo disegnato (misure in punti dello schermo).
#[derive(Clone, Copy, Debug)]
pub struct Nome<'a> {
    pub id: &'a str,
    /// l'indice del suo disegno
    pub d: usize,
    /// larghezza del nome (0 = solo la foto) e lato della foto
    pub largo: f64,
    pub foto: f64,
    /// chi conta di più passa davanti (chi si segue)
    pub primo: bool,
}

/// Dove va: centro e bordo di sotto, e se c'è posto anche per il nome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posato {
    /// l'indice in `nomi`
    pub i: usize,
    pub x: f64,
    pub y: f64,
    pub nome: bool,
}

/// Altezza del nome con la freccia, sotto la foto, e aria sopra il mezzo e fra due cartellini.
const PILLOLA: f64 = 23.0;
const ARIA: f64 = 4.0;
/// Sotto questa scala niente nome, e sotto quest'altra niente cartellino.
const NOME_DA: f64 = 0.3;
const FOTO_DA: f64 = 0.16;

#[derive(Clone, Copy, Debug)]
struct Appeso {
    /// quanto è alto il mezzo sopra il suo punto a terra, a scala 1
    alto: f64,
    /// di quanto è spostato dal suo posto
    su: Scivola,
    /// quanti punti in alto lo si voleva, l'ultima volta
    scelto: f64,
    /// 0 niente, 1 solo la foto, 2 anche il nome; da quanto vorrebbe cambiare
    modo: u8,
    attesa: f64,
}

/// I cartellini, quadro per quadro.
#[derive(Clone, Debug, Default)]
pub struct Cartellini {
    di: HashMap<String, Appeso>,
}

type Riq = [f64; 4];

fn tocca(a: &Riq, b: &Riq) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

impl Cartellini {
    /// `k`: punti dello schermo per pixel del quadro; `(w, h)`: misura del riquadro in punti;
    /// `pannelli`: quello che ci sta sopra (x, y, larghezza, altezza).
    pub fn passo(
        &mut self,
        disegni: &[Drawn],
        nomi: &[Nome],
        k: f64,
        (w, h): (f64, f64),
        pannelli: &[Riq],
        dt: f64,
    ) -> Vec<Posato> {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.5) } else { 0.0 };
        self.di.retain(|id, _| nomi.iter().any(|n| n.id == id));
        let mut ord: Vec<usize> = (0..nomi.len()).filter(|&i| nomi[i].d < disegni.len()).collect();
        // prima chi si segue, poi i più vicini
        ord.sort_by(|&a, &b| {
            let s = |i: usize| disegni[nomi[i].d].s;
            nomi[b].primo.cmp(&nomi[a].primo).then(s(b).total_cmp(&s(a))).then(a.cmp(&b))
        });
        let mut presi: Vec<Riq> = pannelli.to_vec();
        let mut out = vec![];
        for i in ord {
            let (n, d) = (&nomi[i], &disegni[nomi[i].d]);
            // la cima del mezzo: sale subito, scende piano, così non balla col passo
            let alto = (d.y - d.bounds().1 as f64) / d.s.max(0.01);
            let nuovo = !self.di.contains_key(n.id);
            let e = self.di.entry(n.id.into()).or_insert(Appeso {
                alto,
                su: Scivola::default(),
                scelto: 0.0,
                modo: 0,
                attesa: 0.0,
            });
            // chi si comincia a seguire non aspetta
            let nuovo = nuovo || n.primo && e.modo == 0;
            if nuovo {
                e.alto = alto;
            }
            e.alto = if alto > e.alto {
                e.alto + (alto - e.alto) * (1.0 - (-dt / 0.12).exp())
            } else {
                e.alto + (alto - e.alto) * (1.0 - (-dt / 4.0).exp())
            };
            let (x, y) = (d.x * k, (d.y - e.alto * d.s) * k - ARIA);
            let riq = |modo: u8, su: f64| -> Riq {
                let (l, a) = if modo == 2 { (n.largo.max(n.foto), n.foto + PILLOLA) } else { (n.foto, n.foto) };
                // chi è sul bordo ha comunque il cartellino intero
                [(x - l / 2.0).min(w - l - 2.0).max(2.0), y - su - a, l, a]
            };
            let fuori = x < 0.0 || x > w || y < -0.6 * h || y - ARIA > h;
            // il posto più vicino al suo, entro un cartellino e mezzo; chi si segue può anche scendere di più
            let posto = |modo: u8, stretto: f64| -> Option<f64> {
                let a = riq(modo, 0.0);
                let libero = |su: f64| {
                    let r = riq(modo, su);
                    let g = [r[0] - stretto, r[1] - stretto, r[2] + 2.0 * stretto, r[3] + 2.0 * stretto];
                    r[1] >= 1.0 && r[1] + r[3] <= h && !presi.iter().any(|p| tocca(&g, p))
                };
                let mut v = vec![0.0, a[1] - 2.0, e.scelto];
                for p in presi.iter().filter(|p| p[0] < a[0] + a[2] + 3.0 && a[0] < p[0] + p[2] + 3.0) {
                    v.push(a[1] + a[3] - p[1] + stretto + 2.5);
                    v.push(a[1] - p[1] - p[3] - stretto - 2.5);
                }
                let (giu, su) = if n.primo { (-90.0, 60.0) } else { (-26.0, 60.0) };
                v.retain(|v| (giu..=su).contains(v) && libero(*v));
                // a parità quasi si resta dove si era
                let costo = |v: f64| v.abs() + if (v - e.scelto).abs() < 3.0 { 0.0 } else { 8.0 };
                v.into_iter().min_by(|a, b| costo(*a).total_cmp(&costo(*b)))
            };
            let max = if fuori || (d.s < FOTO_DA && !n.primo) {
                0
            } else if n.largo <= 0.0 || d.s < NOME_DA {
                1
            } else {
                2
            };
            let mut scelta = (0u8, 0.0);
            for modo in (1..=max).rev() {
                // per crescere serve un po' più di posto che per restare
                if let Some(su) = posto(modo, if modo > e.modo && !nuovo { 4.0 } else { 0.0 }) {
                    scelta = (modo, su);
                    break;
                }
            }
            // si cresce solo se il posto c'è da un po'
            if scelta.0 > e.modo && !nuovo && max > 0 {
                e.attesa += dt;
                if e.attesa < 0.35 {
                    scelta = (e.modo, if e.modo == 0 { 0.0 } else { posto(e.modo, 0.0).unwrap_or(scelta.1) });
                }
            } else {
                e.attesa = 0.0;
            }
            if scelta.0 != e.modo {
                e.attesa = 0.0;
            }
            if e.modo == 0 || nuovo {
                e.su = Scivola::new(scelta.1);
            }
            (e.modo, e.scelto) = scelta;
            if e.modo == 0 {
                continue;
            }
            e.su.passo_in(scelta.1, dt, 0.35);
            let mut r = riq(e.modo, e.su.g);
            // mentre scivola non deve toccare nessuno: allora è già arrivato
            if r[1] < 0.0 || presi.iter().any(|p| tocca(&r, p)) {
                e.su = Scivola::new(scelta.1);
                r = riq(e.modo, scelta.1);
            }
            presi.push(r);
            out.push(Posato { i, x: r[0] + r[2] / 2.0, y: r[1] + r[3], nome: e.modo == 2 });
        }
        out
    }
}

/// Larghezza di un cartellino col nome `n` (punti): scritta da 11, grassa, e il bordo.
pub fn largo_nome(n: &str) -> f64 {
    let l = |c: char| match c {
        'i' | 'j' | 'l' | 'I' | '\'' | '.' | ' ' => 3.8,
        'f' | 't' | 'r' => 5.0,
        'm' | 'w' | 'M' | 'W' => 10.5,
        c if c.is_uppercase() => 8.2,
        _ => 7.0,
    };
    n.chars().map(l).sum::<f64>() + 10.0
}
