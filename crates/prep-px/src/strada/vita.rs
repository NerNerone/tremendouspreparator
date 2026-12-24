//! La vita della strada: passanti, tavolini, fioriere, panchine, bici legate, auto in sosta; e
//! quello che sta per terra: ombre dei palazzi, numeri del limite, frecce, tombini.
//! Le posizioni dei negozi sono vere, le persone e gli arredi sono inventati.

use super::dati::Scena;
use super::geo::{PS, U};
use super::{Modo, Strada};
use crate::draw::{skin_item, Item, SkinOpt};
use crate::js::{hash, modp};
use crate::scene::Camera;
use crate::sol::{Sky, PI};

/// Una cosa ferma: dove, che modello, girata come.
#[derive(Clone, Debug)]
pub(super) struct Arredo {
    pub s: f64,
    pub d: f64,
    pub skin: &'static str,
    pub c: u32,
    pub v: u64,
    pub yaw: f64,
    /// quanto spazio prende di lato e in lungo (mezze misure)
    pub mezzo: (f64, f64),
}

/// Un segno grande sull'asfalto.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scritta {
    pub s: f64,
    pub d: f64,
    /// 0 = freccia dritta, altrimenti il numero del limite
    pub n: u32,
}

/// Cifre 3×5, una riga per bit di tre.
const CIFRE: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

impl Scritta {
    /// C'è vernice a `s`, `d`?
    #[inline]
    pub fn segno(&self, s: f64, d: f64) -> bool {
        // u: da sinistra a destra per chi guida; v: dal fondo (vicino) alla cima (lontano)
        let (u, v) = (self.d - d, s - self.s);
        if self.n == 0 {
            let l = 58.0;
            return (0.0..l).contains(&v)
                && if v < l * 0.55 { u.abs() < 1.9 } else { u.abs() < 8.5 * (1.0 - (v - l * 0.55) / (l * 0.45)) };
        }
        let testo = self.n;
        let k = if testo >= 100 { 3 } else { 2 };
        let largo = k as f64 * 8.0 - 2.0;
        let x = u + largo / 2.0;
        if !(0.0..largo).contains(&x) || !(0.0..50.0).contains(&v) {
            return false;
        }
        let g = (x / 8.0) as u32;
        let cx = ((x - g as f64 * 8.0) / 2.0) as u32;
        let cifra = testo / 10u32.pow(k - 1 - g) % 10;
        cx < 3 && CIFRE[cifra as usize][4 - (v / 10.0) as usize] >> (2 - cx) & 1 == 1
    }
}

impl Strada {
    /// Quanto dista il muro, per campione: [a destra, a sinistra].
    pub(super) fn muri_veri(&self) -> Vec<[f32; 2]> {
        let mut muro = vec![[1e6f32; 2]; self.di.len()];
        for p in &self.palazzi {
            let (a, b) = (self.camp(p.s0), self.camp(p.s1));
            for q in &mut muro[a..=b] {
                let q = &mut q[p.sinistra as usize];
                *q = q.min(p.d as f32);
            }
        }
        muro
    }

    /// Mette le cose ferme. Si chiama una volta, prima di sapere quanto spazio resta.
    pub(super) fn popola(&self, muro: &[[f32; 2]]) -> Vec<Arredo> {
        let mut v: Vec<Arredo> = vec![];
        let libero = |s: f64, sin: bool, w: f64| {
            // il muro lì è dritto e niente strisce davanti
            let (a, b) = (self.camp(s - 16.0), self.camp(s + 16.0));
            self.libero(s, if sin { w - 10.0 } else { 10.0 - w }, 20.0)
                && muro[a..=b].iter().all(|q| (q[sin as usize] as f64 - w).abs() < 8.0)
                && self.segni[a..=b].iter().all(|q| *q == 0)
        };
        for p in &self.palazzi {
            let Some((k, _)) = &p.negozio else { continue };
            let bar = matches!(
                k.as_str(),
                "bar" | "pub" | "ristorante" | "pizzeria" | "gelateria" | "pasticceria" | "enoteca"
            );
            let sm = (p.s0 + p.s1) / 2.0;
            if !bar || p.d < 80.0 || self.pezzo_u(sm).scena != Scena::Centro {
                continue;
            }
            let sg = if p.sinistra { 1.0 } else { -1.0 };
            let c = super::palazzi::genere(k).map_or(0xb03a2e, |g| g.tenda[0]);
            let n = (((p.s1 - p.s0) - 14.0) / 34.0).floor().clamp(1.0, 3.0);
            for j in 0..n as u32 {
                let s = sm + (j as f64 - (n - 1.0) / 2.0) * 34.0;
                if libero(s, p.sinistra, p.d) {
                    let o = (hash(s) > 0.72) as u64;
                    v.push(Arredo {
                        s,
                        d: sg * (p.d - 17.0),
                        skin: "t_dehors",
                        c,
                        v: o,
                        yaw: 0.0,
                        mezzo: (15.0, 15.0),
                    });
                }
            }
            for e in [-1.0, 1.0] {
                let s = sm + e * (n * 17.0 + 7.0);
                if libero(s, p.sinistra, p.d) {
                    let c = 0x9a6a48;
                    v.push(Arredo {
                        s,
                        d: sg * (p.d - 17.0),
                        skin: "t_fioriera",
                        c,
                        v: (s / 9.0) as u64 & 3,
                        yaw: PI / 2.0,
                        mezzo: (11.0, 5.0),
                    });
                }
            }
        }
        let occupato =
            |v: &[Arredo], s: f64, d: f64| v.iter().rev().take(60).any(|a| a.d * d > 0.0 && (a.s - s).abs() < 34.0);
        v.sort_by(|a, b| a.s.total_cmp(&b.s));
        let mut nuovi: Vec<Arredo> = vec![];
        let mut s = 60.0;
        while s < self.geo.l - 60.0 {
            let (p, z) = (self.pezzo_u(s), self.sez_u(s));
            for sin in [true, false] {
                let sg = if sin { 1.0 } else { -1.0 };
                let r = hash(s * 0.31 + sg * 7.0);
                let w = muro[self.camp(s)][sin as usize] as f64;
                match p.scena {
                    _ if p.ponte || p.galleria => {}
                    Scena::Centro if w < 400.0 && libero(s, sin, w) => {
                        let vicino = v.partition_point(|a| a.s < s + 60.0);
                        if occupato(&v[..vicino], s, sg) {
                            continue;
                        }
                        let (skin, c, d, m): (&'static str, u32, f64, f64) = if w > 92.0 && r > 0.9 {
                            ("t_panchina", 0x9a6a3c, w - 12.0, 4.0)
                        } else if w > 80.0 && r > 0.8 {
                            ("t_fioriera", 0xb0a898, w - 10.0, 5.0)
                        } else if r > 0.7 {
                            ("t_bici", [0x3a7a6a, 0xb84a3a, 0x3a5a8a, 0xe0d8c4][(r * 997.0) as usize % 4], w - 6.0, 4.0)
                        } else if w > 60.0 && r > 0.62 {
                            ("t_scooter", [0xd8453a, 0x4a9ac0, 0xe8e4da][(r * 997.0) as usize % 3], w - 7.0, 5.0)
                        } else {
                            continue;
                        };
                        if skin == "t_bici" || skin == "t_scooter" {
                            // legati, senza nessuno sopra
                            nuovi.push(Arredo { s, d: sg * d, skin, c, v: 64, yaw: 0.0, mezzo: (m, 18.0) });
                        } else {
                            let yaw = if skin == "t_panchina" && !sin { 0.0 } else { PI };
                            nuovi.push(Arredo {
                                s,
                                d: sg * d,
                                skin,
                                c,
                                v: (r * 97.0) as u64 & 3,
                                yaw,
                                mezzo: (m, 11.0),
                            });
                        }
                    }
                    Scena::Periferia | Scena::Viale if sin && r > 0.36 => {
                        // nei posti a strisce, uno ogni cinque metri e mezzo
                        let s = (s / 66.0).floor() * 66.0 + 34.0;
                        let (a, b) = (self.camp(s - 50.0), self.camp(s + 50.0));
                        if self.segni[a..=b].iter().any(|q| *q != 0)
                            || !self.libero(s, z.sx + 13.0, 34.0)
                            || self.sez_u(s).sx != z.sx
                        {
                            continue;
                        }
                        let q = hash(s * 1.7);
                        let skin = if q > 0.93 {
                            "t_furgone"
                        } else if q > 0.7 {
                            "t_suv"
                        } else if q > 0.4 {
                            "t_berlina"
                        } else {
                            "t_piccola"
                        };
                        let c = [0xe8e8ea, 0x2a2c30, 0x8a9098, 0xb8bcc2, 0x7a2428, 0x2a4a78, 0xc8b898, 0x3a5a4a]
                            [(q * 991.0) as usize % 8];
                        nuovi.push(Arredo { s, d: z.sx + 13.0, skin, c, v: 0, yaw: 0.0, mezzo: (0.0, 0.0) });
                    }
                    _ => {}
                }
            }
            s += 66.0;
        }
        v.extend(nuovi);
        v.sort_by(|a, b| a.s.total_cmp(&b.s));
        v
    }

    /// Ombre dei palazzi sulla via: il sole sta a sud, l'ombra va verso nord. Per campione, da che
    /// distanza a che distanza (con segno) è in ombra.
    pub(super) fn ombre_case(&self) -> Vec<[f32; 2]> {
        let mut o = vec![[0.0f32; 2]; self.di.len()];
        for p in &self.palazzi {
            let i0 = self.camp(p.s0);
            for (n, q) in o[i0..=self.camp(p.s1)].iter_mut().enumerate() {
                let i = i0 + n;
                // di quanto l'ombra va a sinistra della strada, per unità di altezza
                let k = 0.62 * self.geo.at(i as f64 * PS).h.cos();
                if (k > 0.0) != p.sinistra && k.abs() > 0.1 && p.d < 60.0 * U {
                    let (d0, l) = (if p.sinistra { p.d } else { -p.d }, p.h * k);
                    // tiene quella che entra di più
                    let nuovo = [d0.min(d0 + l) as f32, d0.max(d0 + l) as f32];
                    if *q == [0.0; 2] || (nuovo[0] < q[0] && l < 0.0) || (nuovo[1] > q[1] && l > 0.0) {
                        *q = nuovo;
                    }
                }
            }
        }
        o
    }

    /// Numeri del limite e frecce: dove cambia il limite e prima dei semafori.
    pub(super) fn scrivi_a_terra(&self) -> Vec<Scritta> {
        let mut v: Vec<Scritta> = vec![];
        let buono = |s: f64| {
            let p = self.pezzo_u(s);
            !p.scena.veloce() && !matches!(p.scena, Scena::Centro | Scena::Svincolo) && self.geo.curva(s).abs() < 0.002
        };
        let mut m = 120.0;
        while m < self.t.m - 60.0 {
            let s = self.u(m);
            let p = self.pezzo_u(s);
            if buono(s) && self.t.pezzo(m + 60.0).limite == p.limite {
                for d in &self.sez_u(s).mie {
                    v.push(Scritta { s, d: *d, n: p.limite });
                }
            }
            m += 340.0;
        }
        for q in self.t.segnali.iter().filter(|q| q.k == "semaforo") {
            let s = self.u(q.s) - 130.0;
            if s > 100.0 && buono(s) && !v.iter().any(|a| (a.s - s).abs() < 260.0) {
                for d in &self.sez_u(s).mie {
                    v.push(Scritta { s, d: *d, n: 0 });
                }
            }
        }
        v.sort_by(|a, b| a.s.total_cmp(&b.s));
        v
    }

    /// Persone e cose da disegnare in questo quadro.
    pub(super) fn vita(
        &self,
        c: &Camera,
        modo: Modo,
        s0: f64,
        s1: f64,
        t: f64,
        mie: &[(f64, f64, f64)],
        items: &mut Vec<Item>,
    ) {
        let (s0, s1) = (s0.max(self.s - 1300.0), s1.min(self.s + 1700.0));
        let alto = modo == Modo::Alto;
        let mut metti = |s: f64, d: f64, h: f64, mut o: SkinOpt, grande: f64| {
            let p = self.geo.pt(s, d);
            let Some(q) = c.proj(p.x, p.y, 0.0) else { return };
            let m = grande * q.s;
            if q.x < -m || q.x > c.w as f64 + m || q.y < -10.0 || q.y - 40.0 * q.s > c.h as f64 || q.s < 0.13 {
                return;
            }
            // fra la cinepresa e i mezzi del gruppo non si mette niente
            if modo == Modo::Segui && mie.iter().any(|m| m.1 > q.d && (m.0 - q.x).abs() < grande * q.s + 34.0 * m.2) {
                return;
            }
            if alto {
                o.s = Some(0.52);
            }
            items.extend(skin_item(c, p.x, p.y, 0.0, p.h + h, o));
        };
        let i = self.arredi.partition_point(|a| a.s < s0);
        for a in self.arredi[i..].iter().take_while(|a| a.s < s1) {
            // all'arrivo il parcheggio è libero: si vede la squadra
            if self.vuota && (a.s - self.s).abs() < 420.0 || self.in_piazzola(a.s, a.d, 90.0) {
                continue;
            }
            let o = SkinOpt { skin: a.skin, c: a.c, v: a.v, fr: Some(0), ..Default::default() };
            metti(a.s, a.d, a.yaw, o, 30.0);
        }
        // chi passeggia: ognuno va su e giù per il suo pezzo di marciapiede
        const CELLA: f64 = 52.0;
        let notte = self.sky == Sky::Night;
        for k in (s0 / CELLA).floor() as i64..(s1 / CELLA).ceil() as i64 {
            let k = k as f64;
            for sin in [true, false] {
                let sg = if sin { 1.0 } else { -1.0 };
                let r = |n: f64| hash(k * 5.0 + n + sg * 3000.0);
                let largo = 110.0 + 160.0 * r(1.0);
                let passi = (10.0 + 6.0 * r(2.0)) * t + r(3.0) * 2.0 * largo;
                let u = modp(passi, 2.0 * largo);
                let (ds, verso) = if u < largo { (u, 1.0) } else { (2.0 * largo - u, -1.0) };
                let s = k * CELLA + ds - largo / 2.0;
                if s < 30.0 || s > self.geo.l - 30.0 {
                    continue;
                }
                let (p, z) = (self.pezzo_u(s), self.sez_u(s));
                let tanti = match p.scena {
                    Scena::Centro => 0.66,
                    Scena::Viale => 0.4,
                    Scena::Lungomare => 0.4,
                    Scena::Periferia => 0.24,
                    _ => 0.0,
                } * if notte { 0.5 } else { 1.0 };
                if self.vuota || r(4.0) > tanti || p.ponte || p.galleria || self.in_piazzola(s, sg, 80.0) {
                    continue;
                }
                let (lo, hi) = self.margini(s);
                let d = match p.scena {
                    Scena::Centro => (if sin { hi } else { -lo }) + 5.0,
                    Scena::Lungomare => (if sin { z.sx } else { z.dx }) + 18.0,
                    _ => (if sin { z.sx + 30.0 } else { z.dx + 4.0 }) + 12.0 + 9.0 * r(5.0),
                };
                // sull'isola di una rotonda non si passeggia
                if self.incroci.sul_giro(self.camp(s), &self.geo.pt(s, sg * d)) {
                    continue;
                }
                let q = (r(6.0) * 12.0) as u64;
                let giacca = [
                    0xc8553d, 0x3f6fa8, 0xe0c068, 0x5a8a5a, 0x7a5a90, 0xd8d0c0, 0x2f3a4a, 0xd87a9a, 0x3a9a94, 0x8a3a3a,
                    0x9aa8b8, 0xe08a3a,
                ][q as usize];
                // quasi tutti camminano, qualcuno si è fermato
                let fermo = r(7.0) > 0.86;
                let (s, fr) = if fermo { (k * CELLA, 0) } else { (s, (passi / 2.2).floor() as i64 as u32 % 8) };
                let o = SkinOpt {
                    skin: "t_persona",
                    c: giacca,
                    v: q * 23 + 1 + if fermo { 1024 } else { 0 },
                    fr: Some(fr),
                    ..Default::default()
                };
                metti(s, sg * d, if verso > 0.0 { 0.0 } else { PI } + if fermo { sg * PI / 2.0 } else { 0.0 }, o, 8.0);
            }
        }
    }
}
