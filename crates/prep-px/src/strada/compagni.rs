//! Amici inventati per le prove: corrono coi loro bonus attorno a chi guarda. Le velocità sono
//! quelle vere (limite × bonus); di inventato c'è solo che cambiano bonus al momento giusto, così
//! nessuno sparisce lontano e i sorpassi si vedono spesso. Nell'app le posizioni vengono dai punti.

use super::dati::Tratto;
use super::Mezzo;
use crate::js::hash;

/// Nome, mezzo, colore, metri di distacco alla partenza.
pub const AMICI: [(&str, &str, u32, f64); 6] = [
    ("Bea", "mono", 0x2b6fd6, -9.0),
    ("Carlo", "vasca", 0x1f9d55, 8.0),
    ("Dario", "trattore", 0xd8602a, -19.0),
    ("Tullio", "moto", 0x8e5bd0, 21.0),
    ("Elsa", "taxi", 0xe0a020, -34.0),
    ("Ivo", "lumaca", 0xc04a86, 33.0),
];

#[derive(Clone, Debug)]
pub struct Compagno {
    pub m: f64,
    pub molt: f64,
    /// sta risalendo o si fa riprendere
    su: bool,
    giri: f64,
    /// in pausa: non avanza
    pub fermo: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Compagni {
    pub v: Vec<Compagno>,
}

impl Compagni {
    /// Rimette tutti attorno al metro `m`.
    pub fn attorno(&mut self, n: usize, m: f64) {
        self.v = AMICI[..n.min(6)]
            .iter()
            .enumerate()
            .map(|(i, a)| Compagno { m: m + a.3, molt: 1.0, su: a.3 < 0.0, giri: i as f64, fermo: false })
            .collect();
    }

    /// `m` e `molt` di chi guarda, dopo aver fatto il suo passo.
    pub fn passo(&mut self, t: &Tratto, m: f64, molt: f64, dt: f64) {
        for (i, c) in self.v.iter_mut().enumerate() {
            if c.fermo {
                continue;
            }
            let lim = t.pezzo(c.m).limite as f64 / 3.6;
            let giri = c.giri;
            let r = |k: f64| hash(giri * 7.0 + i as f64 * 31.0 + k);
            // chi è andato avanti abbastanza perde bonus, chi è dietro ne prende
            let (avanti, dietro) = (16.0 + 40.0 * r(1.0), 14.0 + 36.0 * r(2.0));
            if c.su && c.m - m > avanti || !c.su && m - c.m > dietro {
                c.su = !c.su;
                c.giri += 6.0;
            }
            let scarto = (1.3 + 2.4 * r(3.0)) / lim
                * if lim > 20.0 { 1.7 } else { 1.0 }
                * if (c.m - m).abs() > 75.0 { 4.0 } else { 1.0 };
            let vuole = if c.su { molt + scarto } else { (molt - scarto).max(1.0) };
            c.molt += (vuole - c.molt) * if c.molt == 1.0 { 1.0 } else { (dt / 0.6).min(1.0) };
            c.m += lim * c.molt * dt;
            if (c.m - m).abs() > 320.0 {
                c.m = m - 140.0 - 20.0 * i as f64;
                c.su = true;
            }
        }
    }

    pub fn mezzi(&self, t: &Tratto) -> Vec<Mezzo> {
        self.v
            .iter()
            .enumerate()
            .filter(|(_, c)| c.m > 1.0 && c.m < t.m - 1.0)
            .map(|(i, c)| Mezzo { skin: AMICI[i].1, c: AMICI[i].2, m: c.m, tag: i as u32 + 2, ..Default::default() })
            .collect()
    }
}
