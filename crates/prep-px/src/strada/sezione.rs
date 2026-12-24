//! La sezione della strada: che cosa si incontra andando da una parte all'altra. Misure vere
//! (corsie da 3,75 m in autostrada, 3 m in città) e strisce del Codice (art. 138 del regolamento:
//! 4,5 + 7,5 m in autostrada, 3 + 4,5 fuori città, 3 + 3 in città).

use super::dati::{Pezzo, Scena};
use super::geo::U;

/// Di che cosa è fatto il terreno accanto alle corsie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Asfalto,
    Pietra,
    Marciapiede,
    Lastre,
    Cemento,
    Siepe,
    Erba,
    Ghiaia,
    Sosta,
    Sabbia,
    /// da qui in fuori decide il terreno del posto
    Fuori,
}

/// Una striscia per il lungo: dove, larga quanto, tratto e periodo (0 = continua), colore.
#[derive(Clone, Copy, Debug)]
pub struct Riga {
    pub d: f64,
    pub w: f64,
    pub on: f64,
    pub per: f64,
    pub c: u32,
}

/// Una corsia del traffico: dove, verso (1 = come noi) e velocità rispetto al limite.
#[derive(Clone, Copy, Debug)]
pub struct Corsia {
    pub d: f64,
    pub verso: f64,
    pub vel: f64,
    pub camion: bool,
}

#[derive(Clone, Debug)]
pub struct Sez {
    /// bordo dell'asfalto a sinistra (d > 0) e a destra (positivo, d = -dx)
    pub sx: f64,
    pub dx: f64,
    /// bande oltre il bordo: fino a quale distanza dalla linea, di che cosa
    pub bsx: Vec<(f64, Mat)>,
    pub bdx: Vec<(f64, Mat)>,
    pub righe: Vec<Riga>,
    pub gruppo: [f64; 3],
    /// il centro delle corsie nel nostro senso, e la riga di mezzo se di là si viene incontro
    pub mie: Vec<f64>,
    pub mezzeria: Option<f64>,
    pub traffico: Vec<Corsia>,
    /// guardrail: distanza e colore (0 = metallo, 1 = cemento)
    pub barriere: Vec<(f64, bool)>,
    pub lampioni: Option<(f64, f64)>,
    pub alberi: Option<(f64, f64)>,
    pub strada: Mat,
}

const BIANCO: u32 = 0xf4f2ea;

impl Sez {
    pub fn new(p: &Pezzo) -> Sez {
        let n = p.corsie as f64;
        let riga = |d: f64, w: f64| Riga { d, w, on: 0.0, per: 0.0, c: BIANCO };
        let trat = |d: f64, on: f64, off: f64| Riga { d, w: 2.4, on: on * U, per: (on + off) * U, c: BIANCO };
        let mut z = Sez {
            sx: 0.0,
            dx: 0.0,
            bsx: vec![],
            bdx: vec![],
            righe: vec![],
            gruppo: [0.0; 3],
            mie: vec![0.0],
            mezzeria: None,
            traffico: vec![],
            barriere: vec![],
            lampioni: None,
            alberi: None,
            strada: Mat::Asfalto,
        };
        match p.scena {
            Scena::Autostrada | Scena::Superstrada => {
                let auto = p.scena == Scena::Autostrada;
                let (w, em, sin) = if auto { (45.0, 36.0, 9.0) } else { (42.0, 10.0, 6.0) };
                let h = n * w / 2.0;
                z.sx = h + sin;
                z.dx = h + em;
                // spartitraffico, poi l'altra carreggiata (specchiata)
                let sp = if auto { 34.0 } else { 16.0 };
                let a = z.sx + sp;
                let fine = a + sin + n * w + em;
                z.bsx = vec![(z.sx + 4.0, Mat::Cemento), (a - 4.0, if auto { Mat::Siepe } else { Mat::Cemento })];
                z.bsx.extend([(a, Mat::Cemento), (fine, Mat::Asfalto), (fine + 14.0, Mat::Ghiaia), (1e9, Mat::Fuori)]);
                z.bdx = vec![(z.dx + 14.0, Mat::Ghiaia), (1e9, Mat::Fuori)];
                z.righe.extend([riga(h, 3.0), riga(-h, 3.0), riga(a + sin, 3.0), riga(a + sin + n * w, 3.0)]);
                for k in 1..p.corsie {
                    z.righe.push(trat(h - k as f64 * w, 4.5, 7.5));
                    z.righe.push(trat(a + sin + k as f64 * w, 4.5, 7.5));
                }
                // si usano tutte le corsie; a destra i lenti che superiamo
                let c = |k: f64| h - (k + 0.5) * w;
                z.mie = (0..p.corsie).map(|k| c(k as f64)).collect();
                z.gruppo = if n >= 3.0 { [c(0.0), c(1.0), c(0.5)] } else { [c(0.0), c(0.0) - 9.0, c(0.0) + 7.0] };
                for k in 1..p.corsie {
                    z.traffico.push(Corsia {
                        d: c(k as f64),
                        verso: 1.0,
                        vel: 0.95 - 0.12 * k as f64,
                        camion: k == p.corsie - 1,
                    });
                }
                for k in 0..p.corsie {
                    let d = a + sin + (k as f64 + 0.5) * w;
                    z.traffico.push(Corsia { d, verso: -1.0, vel: 1.05 - 0.13 * k as f64, camion: k == p.corsie - 1 });
                }
                z.barriere = vec![(z.sx + 3.0, !auto), (a - 3.0, !auto), (fine + 5.0, false), (-z.dx - 5.0, false)];
            }
            Scena::Svincolo => {
                let h = n * 42.0 / 2.0;
                z.sx = h + 12.0;
                z.dx = h + 14.0;
                z.righe.extend([riga(h, 3.0), riga(-h, 3.0)]);
                for k in 1..p.corsie {
                    z.righe.push(trat(h - k as f64 * 42.0, 3.0, 3.0));
                }
                z.bsx = vec![(z.sx + 12.0, Mat::Ghiaia), (1e9, Mat::Fuori)];
                z.bdx = vec![(z.dx + 12.0, Mat::Ghiaia), (1e9, Mat::Fuori)];
                z.gruppo = if n > 1.0 { [21.0, 21.0, 14.0] } else { [0.0, -7.0, 7.0] };
                z.mie = (0..p.corsie).map(|k| h - (k as f64 + 0.5) * 42.0).collect();
                if n < 2.0 {
                    z.traffico.push(Corsia { d: -8.0, verso: 1.0, vel: 0.78, camion: true });
                }
                if n > 1.0 {
                    z.traffico.push(Corsia { d: -21.0, verso: 1.0, vel: 0.9, camion: true });
                }
                z.barriere = vec![(z.sx + 5.0, false), (-z.dx - 5.0, false)];
            }
            Scena::Statale | Scena::Montagna | Scena::Lungomare => {
                let w = if p.scena == Scena::Montagna { 39.0 } else { 42.0 };
                let (ns, h) = if p.uno { (0.0, n * w / 2.0) } else { (n, n * w) };
                z.sx = h + 12.0;
                z.dx = h + 12.0;
                z.righe.extend([riga(h, 2.4), riga(-h, 2.4)]);
                due_sensi(&mut z, p, w, h, ns, trat(0.0, 3.0, 4.5), 0.9);
                z.bsx = vec![(z.sx + 16.0, Mat::Ghiaia), (1e9, Mat::Fuori)];
                z.bdx = z.bsx.clone();
                if p.scena == Scena::Lungomare {
                    z.bsx = vec![(z.sx + 6.0, Mat::Cemento), (z.sx + 62.0, Mat::Lastre), (z.sx + 66.0, Mat::Cemento)];
                    z.bsx.push((1e9, Mat::Fuori));
                    z.bdx = vec![(z.dx + 4.0, Mat::Cemento), (z.dx + 34.0, Mat::Marciapiede), (1e9, Mat::Fuori)];
                    z.lampioni = Some((z.sx + 14.0, 260.0));
                    z.alberi = Some((z.sx + 34.0, 130.0));
                    if p.mare_dx {
                        (z.bsx, z.bdx) = (z.bdx, z.bsx);
                    }
                } else {
                    z.barriere = vec![(-z.dx - 8.0, false)];
                }
            }
            Scena::Campagna => {
                let w = 33.0;
                let (ns, h) = if p.uno { (0.0, n * w / 2.0) } else { (n, n * w) };
                z.sx = h + 4.0;
                z.dx = h + 4.0;
                due_sensi(&mut z, p, w, h, ns, trat(0.0, 3.0, 4.5), 0.8);
                z.bsx = vec![(z.sx + 8.0, Mat::Ghiaia), (z.sx + 26.0, Mat::Erba), (1e9, Mat::Fuori)];
                z.bdx = z.bsx.clone();
            }
            Scena::Periferia | Scena::Viale => {
                let viale = p.scena == Scena::Viale;
                let w = 39.0;
                let (ns, h) = if p.uno { (0.0, n * w / 2.0) } else { (n, n * w) };
                z.sx = h + 4.0;
                z.dx = h + 4.0;
                due_sensi(&mut z, p, w, h, ns, trat(0.0, 3.0, 3.0), 0.85);
                let so = 26.0;
                z.bsx = vec![
                    (z.sx + so, Mat::Sosta),
                    (z.sx + so + 4.0, Mat::Cemento),
                    (z.sx + so + 34.0, Mat::Marciapiede),
                ];
                z.bsx.push((1e9, Mat::Fuori));
                z.bdx = vec![(z.dx + 4.0, Mat::Cemento), (z.dx + 34.0, Mat::Marciapiede), (1e9, Mat::Fuori)];
                z.lampioni = Some((z.sx + so + 10.0, 300.0));
                z.alberi = viale.then_some((z.sx + so + 12.0, 110.0));
            }
            Scena::Centro => {
                let w = 33.0;
                let (ns, h) = if p.uno { (0.0, n * w / 2.0 + 3.0) } else { (n, n * w) };
                z.sx = h;
                z.dx = h;
                due_sensi(&mut z, p, w, h, ns, trat(0.0, 3.0, 3.0), 0.8);
                // nei centri le strade lastricate non hanno strisce
                z.righe.clear();
                z.strada = Mat::Pietra;
                z.bsx = vec![(z.sx + 4.0, Mat::Cemento), (1e9, Mat::Lastre)];
                z.bdx = z.bsx.clone();
                z.lampioni = Some((z.sx + 12.0, 240.0));
            }
        }
        if p.galleria && p.uno {
            // una canna per senso: chi viene incontro sta nell'altra
            z.traffico.retain(|c| c.verso > 0.0);
            z.barriere.clear();
        }
        z
    }

    /// Il posto dove comincia ciò che sta oltre la strada, a sinistra (o a destra).
    pub fn fuori(&self, sinistra: bool) -> f64 {
        let b = if sinistra { &self.bsx } else { &self.bdx };
        let n = b.len();
        if n < 2 {
            self.sx
        } else {
            b[n - 2].0
        }
    }
}

/// Righe e corsie di una strada a due sensi (o a senso unico se `ns` = 0).
fn due_sensi(z: &mut Sez, p: &Pezzo, w: f64, h: f64, ns: f64, mezzo: Riga, vel: f64) {
    let n = p.corsie as f64;
    let ds = |k: f64| -h + (k + 0.5) * w; // 0 = la più a destra
    if ns > 0.0 {
        if n > 1.0 {
            z.righe.extend([Riga { d: 2.6, per: 0.0, on: 0.0, ..mezzo }, Riga { d: -2.6, per: 0.0, on: 0.0, ..mezzo }]);
        } else {
            z.righe.push(mezzo);
        }
        for k in 0..p.corsie {
            let d = h - (k as f64 + 0.5) * w;
            z.traffico.push(Corsia { d, verso: -1.0, vel, camion: k == 0 && w > 36.0 });
        }
    }
    for k in 1..p.corsie {
        z.righe.push(Riga { d: ds(k as f64 - 0.5), ..mezzo });
        if ns > 0.0 {
            z.righe.push(Riga { d: -ds(k as f64 - 0.5), ..mezzo });
        }
    }
    let c = ds(n - 1.0);
    z.mie = (0..p.corsie).map(|k| ds(k as f64)).collect();
    z.mezzeria = (ns > 0.0).then_some(0.0);
    z.gruppo = if n > 1.0 { [c, c - 5.0, c + 5.0] } else { [c, c - 5.0, c + 4.0] };
    if n > 1.0 {
        z.traffico.push(Corsia { d: ds(0.0), verso: 1.0, vel, camion: false });
    } else {
        // una corsia sola: anche lì c'è chi va piano, tutto a destra, e si supera
        z.traffico.push(Corsia {
            d: ds(0.0) - if ns > 0.0 { 4.0 } else { 9.0 },
            verso: 1.0,
            vel: vel - 0.16,
            camion: false,
        });
    }
}
