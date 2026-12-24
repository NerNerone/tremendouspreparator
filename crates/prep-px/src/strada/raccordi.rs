//! Dove la strada cambia misura: le sezioni si raccordano in qualche decina di metri, e quando da
//! un'autostrada si esce (o ci si entra) con una rampa l'autostrada prosegue per conto suo.

use super::geo::{Geo, PS, U};
use super::sezione::{Corsia, Mat, Sez};
use super::{Scena, Strada, Tratto};

/// Ha di là l'altra carreggiata?
fn doppia(z: &Sez) -> bool {
    z.bsx.len() > 4
}

/// Le bande di un lato dalla sezione `p` portate verso l'altra: `e` è il bordo dell'asfalto adesso,
/// `v` quanto manca al confine (1 = ci siamo).
fn bande(p: &[(f64, Mat)], ep: f64, q: &[(f64, Mat)], e: f64, u: f64, v: f64, chiude: bool) -> Vec<(f64, Mat)> {
    let uguali = p.len() == q.len() && p.iter().zip(q).all(|(a, b)| a.1 == b.1);
    p.iter()
        .enumerate()
        .map(|(i, &(d, m))| {
            let n = if d > 1e8 {
                d
            } else if uguali {
                d + (q[i].0 - d) * u
            } else {
                e + (d - ep) * if chiude { 1.0 - v } else { 1.0 }
            };
            (n, m)
        })
        .collect()
}

/// La sezione a metà fra due: `u` da 0 (tutta `a`) a 1 (tutta `b`). Le corsie sono quelle della più
/// vicina, spostate; l'altra carreggiata di una superstrada che finisce si chiude a cuneo.
pub fn fra(a: &Sez, b: &Sez, u: f64) -> Sez {
    let (p, q, v, up) = if u < 0.5 { (a, b, u * 2.0, u) } else { (b, a, (1.0 - u) * 2.0, 1.0 - u) };
    let mut z = p.clone();
    z.sx = p.sx + (q.sx - p.sx) * up;
    z.dx = p.dx + (q.dx - p.dx) * up;
    let chiude = doppia(p) && !doppia(q);
    z.bsx = bande(&p.bsx, p.sx, &q.bsx, z.sx, up, v, chiude);
    z.bdx = bande(&p.bdx, p.dx, &q.bdx, z.dx, up, v, false);
    // tutto il resto segue i bordi: fra un segno e l'altro in proporzione
    let nodi = |e: f64, b: &[(f64, Mat)]| -> Vec<f64> {
        [0.0, e].into_iter().chain(b.iter().map(|x| x.0).filter(|d| *d < 1e8)).collect()
    };
    let porta = |d: f64| -> f64 {
        let (da, a) =
            if d >= 0.0 { (nodi(p.sx, &p.bsx), nodi(z.sx, &z.bsx)) } else { (nodi(p.dx, &p.bdx), nodi(z.dx, &z.bdx)) };
        let x = d.abs();
        let r = match da.windows(2).position(|w| x <= w[1]) {
            Some(i) => a[i] + (a[i + 1] - a[i]) * (x - da[i]) / (da[i + 1] - da[i]).max(1e-9),
            None => x - da[da.len() - 1] + a[a.len() - 1],
        };
        r.copysign(d)
    };
    z.righe.iter_mut().for_each(|r| r.d = porta(r.d));
    z.gruppo.iter_mut().for_each(|d| *d = porta(*d));
    z.mie.iter_mut().for_each(|d| *d = porta(*d));
    z.traffico.iter_mut().for_each(|c| c.d = porta(c.d));
    z.barriere.iter_mut().for_each(|c| c.0 = porta(c.0));
    for l in [&mut z.lampioni, &mut z.alberi].into_iter().flatten() {
        l.0 = porta(l.0);
    }
    if chiude && v > 0.4 {
        // nel cuneo non ci sta più nessuno
        z.traffico.retain(|c| c.verso > 0.0);
        z.righe.retain(|r| r.d <= z.sx);
    }
    z
}

/// Per ogni campione, quale sezione: quella del pezzo o una dei raccordi (aggiunte in fondo a `sez`).
pub(super) fn raccorda(t: &Tratto, di: &[u16], um: f64, sez: &mut Vec<Sez>, code: &[Coda]) -> Vec<u32> {
    let mut zi: Vec<u32> = di.iter().map(|d| *d as u32).collect();
    for k in 1..t.pezzi.len() {
        let (a, b) = (&t.pezzi[k - 1], &t.pezzi[k]);
        let stessa = a.scena == b.scena && a.corsie == b.corsie && a.uno == b.uno && a.mare_dx == b.mare_dx;
        if stessa || a.galleria || b.galleria || code.iter().any(|c| c.confine == k) {
            continue;
        }
        let lungo: f64 = if doppia(&sez[k - 1]) || doppia(&sez[k]) { 60.0 } else { 26.0 };
        let (la, lb) = (lungo.min((a.a - a.da) * 0.45), lungo.min((b.a - b.da) * 0.45));
        let (s0, s1) = ((a.a - la) * um / PS, (b.da + lb) * um / PS);
        let (i0, i1) = (s0.ceil().max(0.0) as usize, (s1 as usize).min(di.len() - 1));
        let (za, zb) = (sez[k - 1].clone(), sez[k].clone());
        // al confine esatto cambia anche il pezzo: lì si è a metà strada
        let c = b.da * um / PS;
        let mut i = i0;
        while i <= i1 {
            let x = i as f64 + 0.5;
            let u = if x < c { 0.5 * (x - s0) / (c - s0).max(0.5) } else { 0.5 + 0.5 * (x - c) / (s1 - c).max(0.5) };
            let u = u.clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            let fine = (i + if lungo > 40.0 { 2 } else { 1 }).min(i1 + 1);
            // mai a cavallo del confine
            let fine = if (i as f64) < c.ceil() { fine.min(c.ceil() as usize).max(i + 1) } else { fine };
            zi[i..fine].fill(sez.len() as u32);
            sez.push(fra(&za, &zb, u));
            i = fine;
        }
    }
    zi
}

/// L'autostrada che prosegue accanto a una rampa: di quanto sta a sinistra della nostra linea,
/// campione per campione dal confine in poi (o all'indietro, se si sta entrando).
pub(super) struct Coda {
    /// il confine: fra il pezzo `confine - 1` e questo
    pub confine: usize,
    /// il pezzo d'autostrada
    pub pezzo: usize,
    i0: usize,
    /// spostamento, coseno fra le due strade, quanto è ancora larga (1 = tutta)
    v: Vec<[f32; 3]>,
}

/// Per quanti metri si vede proseguire, e in quanti alla fine si stringe.
const LUNGA: f64 = 460.0;
const PUNTA: f64 = 140.0;

pub(super) fn code(t: &Tratto, g: &Geo, um: f64, sez: &[Sez]) -> Vec<Coda> {
    let mut o = vec![];
    for k in 1..t.pezzi.len() {
        let rampa = |i: usize| t.pezzi[i].scena == Scena::Svincolo;
        let (esce, entra) = (doppia(&sez[k - 1]) && rampa(k), rampa(k - 1) && doppia(&sez[k]));
        if !esce && !entra || t.pezzi[k - 1].galleria || t.pezzi[k].galleria {
            continue;
        }
        // finché dura la rampa
        let mut r = if esce { k } else { k - 1 };
        let mut lungo = 0.0;
        loop {
            lungo += t.pezzi[r].a - t.pezzi[r].da;
            let poi = if esce { Some(r + 1) } else { r.checked_sub(1) };
            match poi.filter(|i| *i < t.pezzi.len() && rampa(*i) && !t.pezzi[*i].galleria) {
                Some(i) if lungo < LUNGA => r = i,
                _ => break,
            }
        }
        // altre rampe d'autostrada subito dopo: ognuna ha la sua metà
        let lungo = (lungo * if lungo < LUNGA { 0.92 } else { 1.0 }).min(LUNGA) * um;
        let s0 = t.pezzi[k].da * um;
        let c = (s0 / PS).ceil() as usize;
        let p = g.at(s0);
        let (n0x, n0y) = (-p.h.sin(), p.h.cos());
        let mut v = vec![];
        for j in 0..(lungo / PS) as usize {
            let i = if esce { c + j } else { c.wrapping_sub(1 + j) };
            if i >= g.n() {
                break;
            }
            let q = g.at(i as f64 * PS);
            let cs = (q.h - p.h).cos();
            if cs < 0.3 {
                break;
            }
            let dritta = -((q.x - p.x) * n0x + (q.y - p.y) * n0y) / cs;
            // anche se la rampa va dritta, le due strade piano piano si aprono
            let m = j as f64 * PS / U;
            let apre = 112.0 * (m / 100.0).powi(2) / (1.0 + m / 500.0);
            let d = if dritta >= apre { (dritta, cs) } else { (apre, 1.0) };
            v.push([d.0 as f32, d.1 as f32, 1.0]);
        }
        let n = v.len();
        let punta = (PUNTA * U / PS).min(n as f64 * 0.5);
        for (j, q) in v.iter_mut().enumerate() {
            q[2] = ((n - j) as f64 / punta).min(1.0) as f32;
        }
        if n < 8 {
            continue;
        }
        if entra {
            v.reverse();
        }
        o.push(Coda { confine: k, pezzo: if esce { k - 1 } else { k }, i0: if esce { c } else { c - n }, v });
    }
    o
}

/// Dove cade un punto rispetto all'autostrada che prosegue.
pub(super) struct Accanto<'a> {
    pub z: &'a Sez,
    pub pezzo: usize,
    /// di quanto sta a sinistra della nostra linea
    pub sta: f64,
    cs: f64,
    larga: f64,
}

impl Accanto<'_> {
    /// Da distanza dalla nostra linea a distanza dalla sua, e al contrario.
    pub fn sua(&self, d: f64) -> f64 {
        let m = (self.z.fuori(true) - self.z.dx) / 2.0;
        ((d - self.sta) * self.cs - m) / self.larga.max(0.02) + m
    }
    pub fn nostra(&self, d: f64) -> f64 {
        let m = (self.z.fuori(true) - self.z.dx) / 2.0;
        self.sta + ((d - m) * self.larga + m) / self.cs
    }
    /// Sull'asfalto, lo spartitraffico o la banchina, con un margine.
    pub fn sopra(&self, d: f64, m: f64) -> bool {
        let e = self.sua(d);
        e > -self.z.fuori(false) - m && e < self.z.fuori(true) + m
    }
}

impl Strada {
    /// L'autostrada accanto al campione `i`, se c'è.
    #[inline]
    pub(super) fn accanto(&self, i: usize) -> Option<Accanto<'_>> {
        let c = self.code.iter().find(|c| i >= c.i0 && i < c.i0 + c.v.len())?;
        let [d, cs, l] = c.v[i - c.i0].map(f64::from);
        Some(Accanto { z: &self.sez[c.pezzo], pezzo: c.pezzo, sta: d, cs, larga: l })
    }

    /// Le corsie del traffico in `s`: sulle rampe anche quelle di chi, di là, va per l'autostrada.
    pub(super) fn corsie(&self, s: f64) -> std::borrow::Cow<'_, [Corsia]> {
        let z = self.sez_u(s);
        match self.accanto(self.camp(s)).filter(|a| a.larga > 0.9) {
            None => (&z.traffico[..]).into(),
            Some(a) => {
                let mut v = z.traffico.clone();
                v.extend(a.z.traffico.iter().filter(|c| c.verso < 0.0).map(|c| Corsia { d: a.nostra(c.d), ..*c }));
                v.into()
            }
        }
    }

    /// Un palo accanto alla rampa non sta in mezzo all'autostrada: appena fuori.
    pub(super) fn scosta(&self, s: f64, d: f64, m: f64) -> f64 {
        match self.accanto(self.camp(s)) {
            Some(a) if d < 0.0 && a.sopra(d, m) => a.nostra(-a.z.dx - 4.0 - m),
            _ => d,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sol::Sky;
    use crate::strada::colori::Stagione;

    fn strada(curva: f64) -> Strada {
        // un chilometro d'autostrada, poi una rampa che gira
        let mut p = vec![[0.0, 0.0], [1000.0, 0.0]];
        let mut h = 0.0f64;
        for _ in 0..60 {
            h += curva;
            let q: [f64; 2] = p[p.len() - 1];
            p.push([q[0] + 10.0 * h.cos(), q[1] + 10.0 * h.sin()]);
        }
        let (x, y): (Vec<f64>, Vec<f64>) = p.iter().map(|q| (q[0], q[1])).unzip();
        let j = format!(
            r#"{{"da":"A","a":"B","m":1600,"x":{x:?},"y":{y:?},"pezzi":[
            {{"da":0,"a":1000,"t":"autostrada","c":3,"lim":130,"uno":1}},
            {{"da":1000,"a":1400,"t":"rampa","c":1,"lim":60,"uno":1}},
            {{"da":1400,"a":1600,"t":"via","c":1,"lim":50,"urb":1}}]}}"#
        );
        Strada::new(Tratto::da_json(&j).unwrap(), Sky::Day, Stagione::Estate)
    }

    #[test]
    fn l_autostrada_prosegue_accanto_alla_rampa() {
        for curva in [-0.02, 0.0, 0.02] {
            let st = strada(curva);
            assert_eq!(st.code.len(), 1);
            let i = |m: f64| st.camp(st.u(m));
            assert!(st.accanto(i(990.0)).is_none());
            // al confine le due strade coincidono, poi l'autostrada sta sempre a sinistra
            let a = st.accanto(i(1003.0)).unwrap();
            assert!(a.sta.abs() < 4.0 && a.sopra(0.0, 0.0) && (a.nostra(a.sua(37.0)) - 37.0).abs() < 1e-6);
            let b = st.accanto(i(1200.0)).unwrap();
            assert!(b.sta > 200.0 && !b.sopra(0.0, 10.0), "{curva} {}", b.sta);
            // di là si viene ancora incontro
            assert!(st.corsie(st.u(1100.0)).iter().any(|c| c.verso < 0.0 && c.d > 100.0));
        }
        // girando a destra l'autostrada va davvero dritta
        let st = strada(-0.02);
        let s = st.u(1150.0);
        let a = st.accanto(st.camp(s)).unwrap();
        let y = st.geo.pt(st.camp(s) as f64 * PS, a.sta).y;
        assert!(y.abs() < 40.0, "{y}");
    }

    #[test]
    fn le_misure_cambiano_piano() {
        let st = strada(0.0);
        // dalla rampa alla via: mai più di mezza corsia da un campione all'altro
        let v: Vec<f64> =
            (st.camp(st.u(1340.0))..st.camp(st.u(1460.0))).map(|i| st.sez[st.zi[i] as usize].sx).collect();
        assert!(v.windows(2).all(|w| (w[1] - w[0]).abs() < 4.0), "{v:?}");
        assert!(v[0] != v[v.len() - 1]);
        // agli estremi sono quelle dei due pezzi
        let (a, b) = (&st.sez[1], &st.sez[2]);
        assert_eq!(fra(a, b, 0.0).sx, a.sx);
        assert_eq!(fra(a, b, 1.0).sx, b.sx);
        // una superstrada che finisce: l'altra carreggiata si chiude
        let z = fra(&st.sez[0], b, 0.45);
        assert!(z.fuori(true) - z.sx < 30.0 && z.bsx.windows(2).all(|w| w[0].0 <= w[1].0));
    }
}
