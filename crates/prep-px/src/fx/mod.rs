//! Gli effetti della gara, disegnati da zero in stile sala giochi: poche pose, toni netti, un
//! contorno solo, niente trasparenze. Ogni effetto ha un significato (chi corre a ritmo, chi ha le
//! gomme calde, chi è concentrato…) e un'idea diversa per ciascuna [`Famiglia`] di mezzi: ruote,
//! zampe, chi striscia o galleggia, chi vola.
//!
//! Quasi tutto entra in profondità con le skin ([`items`]): ciò che resta indietro sta sempre
//! dietro al mezzo e a chi lo segue. Solo le scritte vanno sopra ([`overlays`]). Tutto dipende solo
//! dal tempo e dal seme: lo stesso istante dà lo stesso quadro.

mod corsa;
mod segni;
mod tela;
mod veste;
mod vista;

use crate::canvas::Frame;
use crate::draw::{Drawn, Item};
use crate::scene::Camera;
pub(crate) use veste::Veste;
use vista::Vista;
pub use vista::{famiglia, Famiglia};

pub const RITMO: u32 = 1;
pub const TYRES: u32 = 2;
pub const FOCUS: u32 = 4;
pub const SMOKE: u32 = 8;
pub const DRAFT: u32 = 16;
pub const YELLOW: u32 = 32;
pub const PLAN: u32 = 64;
pub const PB: u32 = 128;
pub const GOLD: u32 = 256;
pub const UP: u32 = 512;
pub const DOWN: u32 = 1024;

/// Quanti effetti di un mezzo si vedono a piena grandezza; gli altri si fanno più piccoli.
const PIENI: usize = 3;
/// Oltre questi, i meno importanti si riducono al segno essenziale. Nessuno sparisce mai.
const RIDOTTI: usize = 6;

/// Un mezzo in gara con i suoi effetti.
#[derive(Clone, Debug, Default)]
pub struct FxCar {
    /// etichetta della skin disegnata (vedi [`SkinOpt::tag`](crate::draw::SkinOpt::tag))
    pub tag: u32,
    /// il mezzo, e come è disegnato: gli stessi valori dati a [`SkinOpt`](crate::draw::SkinOpt)
    pub skin: &'static str,
    pub i: u32,
    pub v: u64,
    pub s: Option<f64>,
    pub big: bool,
    pub fr: Option<u32>,
    pub yaw: f64,
    pub x: f64,
    pub y: f64,
    /// direzione di marcia
    pub h: f64,
    /// strada fatta, in unità di pista: orme e segni restano fermi sull'asfalto
    pub pos: f64,
    /// colore del mezzo (il paracadute è dello stesso colore)
    pub c: u32,
    /// bit qui sopra, già filtrati con [`gate`]
    pub fx: u32,
    pub zap: bool,
    pub chute: bool,
    /// livello del ritmo, 0..1: a 1/3 e a 2/3 il ritmo cambia forma, non solo misura
    pub level: f64,
    /// parte degli obiettivi di oggi fatti
    pub plan: f64,
    /// sfasa le animazioni
    pub seed: u32,
}

/// Quali effetti si vedono, con le stesse regole della vista di prima: il paracadute spegne
/// fiamme, nastri e scia; fermi ai box niente effetti di corsa; il cortocircuito alza la bandiera.
pub fn gate(fx: u32, racing: bool, parked: bool, chute: bool, zap: bool) -> u32 {
    let chute = chute && !parked;
    let mut out = 0;
    if racing && !chute {
        out |= fx & (RITMO | FOCUS | DRAFT);
    }
    if racing {
        out |= fx & (TYRES | PLAN | PB | GOLD | UP | DOWN);
    }
    if !parked {
        out |= fx & SMOKE;
    }
    if zap || (!parked && fx & YELLOW != 0) {
        out |= YELLOW;
    }
    out
}

/// Opacità dell'ombra sulla livrea col cortocircuito: due colpi ogni secondo e un terzo (mai più di
/// tre al secondo, per chi è sensibile ai lampeggi).
pub fn zap_shade(t: f64, seed: u32) -> f64 {
    let m = (t * 1000.0 + seed as f64 * 377.0).rem_euclid(1300.0);
    if m < 110.0 || (650.0..740.0).contains(&m) {
        0.75
    } else {
        0.0
    }
}

/// Gli effetti nel mondo di ogni mezzo (prima di [`crate::draw::draw_all`]).
pub fn items(c: &Camera, cars: &[FxCar], t: f64, out: &mut Vec<Item>) {
    for car in cars {
        if car.fx == 0 && !car.zap && !car.chute {
            continue;
        }
        let Some(v) = Vista::new(c, car, t) else { continue };
        // dal più importante: i primi tre a piena grandezza, gli altri ridotti
        let ordine = [PB, UP, DOWN, SMOKE, YELLOW, RITMO, FOCUS, GOLD, PLAN, DRAFT, TYRES];
        let mut n = car.zap as usize + car.chute as usize;
        for bit in ordine {
            if car.fx & bit == 0 {
                continue;
            }
            // il +1 e il -1 sono piccoli e brevi: non tolgono grandezza a nessuno
            n += (bit & (UP | DOWN) == 0) as usize;
            let forza = match n {
                n if n <= PIENI => 1.0,
                n if n <= RIDOTTI => 0.5,
                _ if v.lontano() => 0.5,
                _ => 0.35,
            };
            match bit {
                PB => segni::record(&v, t, forza, out),
                SMOKE => segni::fumo(&v, t, forza, out),
                YELLOW => segni::gialla(&v, t, forza, out),
                RITMO => corsa::ritmo(&v, t, forza, out),
                FOCUS => {
                    corsa::focus(&v, t, forza, out);
                    if v.fam == Famiglia::Zampe {
                        corsa::echi(&v, t, forza, out);
                    }
                }
                GOLD => corsa::oro(&v, t, forza, out),
                DRAFT => corsa::scia(&v, t, forza, out),
                PLAN => segni::piano(&v, t, forza, out),
                TYRES => corsa::gomme(&v, t, forza, out),
                _ => segni::sorpasso(&v, t, bit == UP, out),
            }
        }
        if car.zap {
            segni::corto(&v, t, out);
        }
        if car.chute {
            segni::freno(&v, t, out);
        }
    }
}

/// Le scritte sopra la sagoma di ogni mezzo (dopo [`crate::draw::draw_all`]).
pub fn overlays(fr: &mut Frame, c: &Camera, cars: &[FxCar], drawn: &[Drawn], t: f64) {
    for car in cars {
        if car.fx & (PB | UP | DOWN) == 0 || !drawn.iter().any(|d| d.tag == car.tag) {
            continue;
        }
        let Some(v) = Vista::new(c, car, t) else { continue };
        // da lontano niente scritte: si leggerebbero come se fosse vicino; e niente scritte di chi è
        // fuori dal quadro
        if v.lontano() || !v.nel_quadro() {
            continue;
        }
        if car.fx & PB != 0 {
            segni::scritta(&v, fr, t);
        }
        for (bit, su) in [(UP, true), (DOWN, false)] {
            if car.fx & bit != 0 {
                segni::numero(&v, fr, t, su);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regole_come_prima() {
        let all = RITMO | TYRES | FOCUS | SMOKE | DRAFT | YELLOW | PLAN | PB | GOLD;
        assert_eq!(gate(all, true, false, false, false), all);
        // il paracadute spegne fiamme, nastri e scia
        assert_eq!(gate(all, true, false, true, false) & (RITMO | FOCUS | DRAFT), 0);
        // fermi: niente effetti di corsa, ma il fumo e la bandiera restano
        assert_eq!(gate(all, false, false, false, false), SMOKE | YELLOW);
        // ai box niente
        assert_eq!(gate(all, false, true, false, false), 0);
        // il cortocircuito alza la bandiera anche ai box
        assert_eq!(gate(0, false, true, false, true), YELLOW);
    }
}
