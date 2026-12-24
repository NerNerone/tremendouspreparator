//! Le altre macchine: vanno al limite (noi di più, coi moltiplicatori), nella corsia giusta e nel
//! verso giusto; fitte in autostrada e in città, rare in campagna.

use super::dati::Scena;
use super::geo::U;
use super::Strada;
use crate::draw::{skin_item, Item, SkinOpt};
use crate::js::hash;
use crate::scene::Camera;
use crate::sol::{Sky, PI};

struct Auto {
    id: u32,
    s: f64,
    d: f64,
    v0: f64,
    /// di quanto si è scostata per far passare il gruppo
    cede: f64,
    /// corsia (indice nella sezione) e verso
    k: usize,
    verso: f64,
    skin: &'static str,
    c: u32,
    v: u64,
    i: u32,
}

#[derive(Default)]
pub struct Traffico {
    v: Vec<Auto>,
    n: u32,
}

/// Dove vivono le macchine rispetto a chi guarda.
const DIETRO: f64 = 2300.0;
const AVANTI: f64 = 3000.0;

/// Colori spenti: i mezzi del gruppo devono spiccare.
const TINTE: [u32; 9] = [0xd8dadd, 0xaeb4bb, 0x6f7780, 0x3b4048, 0xf0f0ec, 0x5a6b86, 0x7e4a44, 0x4e6456, 0xb8a888];

/// Distanza media fra due macchine nella stessa corsia (unità).
fn passo_corsia(s: Scena) -> f64 {
    U * match s {
        Scena::Autostrada => 62.0,
        Scena::Superstrada => 74.0,
        Scena::Viale => 42.0,
        Scena::Periferia => 60.0,
        Scena::Centro => 90.0,
        Scena::Lungomare => 60.0,
        Scena::Statale => 95.0,
        Scena::Svincolo => 90.0,
        Scena::Campagna | Scena::Montagna => 230.0,
    }
}

/// Lunghezza e larghezza (unità) di una macchina del traffico.
fn misure(skin: &str) -> (f64, f64) {
    match skin {
        "t_camion" => (156.0, 30.0),
        "t_autobus" => (142.0, 31.0),
        "t_furgone" => (67.0, 26.0),
        "t_scooter" => (40.0, 11.0),
        "t_bici" => (38.0, 9.0),
        "t_piccola" => (43.0, 22.0),
        _ => (57.0, 24.0),
    }
}

impl Traffico {
    pub(super) fn tutte(&self) -> Vec<(u32, f64, f64, f64, f64, f64)> {
        self.v.iter().map(|a| (a.id, a.s, a.d, misure(a.skin).0, misure(a.skin).1, a.v0)).collect()
    }

    /// Tutte, per chi le deve scansare: posizione, velocità (negativa se viene incontro), di lato,
    /// lunghezza e larghezza.
    pub(super) fn ostacoli(&self, mut f: impl FnMut(f64, f64, f64, f64, f64)) {
        for a in &self.v {
            let (l, w) = misure(a.skin);
            f(a.s, a.v0, a.d, l, w);
        }
    }

    /// Il traffico è inventato, il gruppo no: chi intralcia si scosta, e se proprio non basta va
    /// avanti lui (chi viene incontro accosta).
    pub(super) fn lascia(&mut self, st: &Strada, g: &super::branco::Branco, dt: f64) {
        let vicine: Vec<(u32, f64, f64, f64, f64)> =
            self.v.iter().map(|a| (a.id, a.s, a.d, misure(a.skin).0, misure(a.skin).1)).collect();
        for a in &mut self.v {
            let (al, aw) = misure(a.skin);
            let (mut serve, mut lato) = (0.0f64, -a.verso);
            for c in g.v.iter().filter(|c| !c.fermo) {
                let dx = a.s - c.x;
                let dv = c.vx - a.v0;
                let ll = (al + c.lungo) / 2.0 + 12.0;
                let fra = if dx.abs() < ll {
                    0.0
                } else if dx * dv > 0.0 {
                    (dx.abs() - ll) / dv.abs()
                } else {
                    99.0
                };
                if fra > 2.2 {
                    continue;
                }
                let ww = (aw + c.largo) / 2.0 + 4.0;
                let (d0, d1) = (c.d.min(c.meta), c.d.max(c.meta));
                let base = a.d - a.cede;
                // verso il proprio bordo; se il gruppo sta già di là, dall'altra parte
                let esce = if a.verso > 0.0 { base - (d0 - ww) } else { (d1 + ww) - base };
                if (d0 - ww..d1 + ww).contains(&base) || esce > 0.0 && dx.abs() < ll {
                    if a.verso > 0.0 && d1 < a.d - 6.0 && dx.abs() < ll {
                        lato = 1.0;
                        serve = serve.max(d1 + ww - base);
                    } else {
                        serve = serve.max(esce);
                    }
                }
            }
            // le soste a bordo strada: le si gira al largo
            for c in g.v.iter().filter(|c| c.fermo && a.verso > 0.0 && (c.x - a.s).abs() < 420.0) {
                let q = c.posto.1 + 17.0 + aw / 2.0 + 3.0 - (a.d - a.cede);
                if q > 0.0 && serve <= 0.0 {
                    (lato, serve) = (1.0, q);
                }
            }
            let (lo, hi) = st.margini(a.s);
            let base = a.d - a.cede;
            let largo = match st.accanto(st.camp(a.s)) {
                Some(q) if a.verso < 0.0 => q.nostra(q.z.fuori(true)).max(hi),
                _ if a.verso < 0.0 => st.sez_u(a.s).fuori(true).min(hi + 24.0).max(hi),
                _ => hi,
            };
            let vuole = (base + lato * serve.min(46.0))
                .clamp((lo + aw / 2.0 - 8.0).min(base), (largo - aw / 2.0).max(base))
                - base;
            let k = if serve > 0.0 { 3.4 } else { 1.0 };
            let r = if a.verso < 0.0 { 130.0 } else { 80.0 };
            let mut passo = ((vuole - a.cede) * (k * dt).min(1.0)).clamp(-r * dt, r * dt);
            for c in g.v.iter().filter(|c| !c.fermo) {
                // non si stringe chi è già a fianco
                let ww = (aw + c.largo) / 2.0 + 1.0;
                let (ora, poi) = ((a.d - c.d).abs(), (a.d + passo - c.d).abs());
                if (a.s - c.x).abs() < (al + c.lungo) / 2.0 + 3.0 && poi < ww && poi < ora {
                    passo = 0.0;
                }
            }
            for o in vicine.iter().filter(|o| o.0 != a.id) {
                let ww = (aw + o.4) / 2.0 + 1.0;
                let (ora, poi) = ((a.d - o.2).abs(), (a.d + passo - o.2).abs());
                if (a.s - o.1).abs() < (al + o.3) / 2.0 + 6.0 && poi < ww && poi < ora {
                    passo = 0.0;
                }
            }
            a.cede += passo;
            a.d += passo;
            // sta a fianco proprio dove qualcuno deve rientrare: alza il piede
            if a.verso > 0.0 {
                for c in g.v.iter().filter(|c| !c.fermo && (c.meta - c.d).abs() > 6.0) {
                    let ll = (al + c.lungo) / 2.0 + 14.0;
                    let ww = (aw + c.largo) / 2.0;
                    if (a.s - c.x).abs() < ll && (a.d - c.meta).abs() < ww {
                        a.v0 -= (a.v0 - 0.55 * c.vx).max(0.0) * (dt / 0.3).min(1.0);
                    }
                }
            }
            // ancora in mezzo: spinge avanti chi va nel nostro verso
            if a.verso > 0.0 {
                for c in g.v.iter().filter(|c| !c.fermo) {
                    let ll = (al + c.lungo) / 2.0 + 3.0;
                    let dx = a.s - c.x;
                    if (a.d - c.d).abs() < (aw + c.largo) / 2.0 + 0.5 && dx.abs() < ll {
                        a.s = c.x + if dx > 0.0 { ll } else { -ll };
                    }
                }
            }
            // e se neanche così basta, sale in banchina
            for c in g.v.iter().filter(|c| !c.fermo) {
                let manca = (aw + c.largo) / 2.0 + 1.5 - (a.d - c.d).abs();
                if (a.s - c.x).abs() < (al + c.lungo) / 2.0 + 6.0 && manca > 0.0 {
                    let q = manca.min(170.0 * dt + 0.5) * if a.d > c.d { 1.0 } else { -1.0 };
                    a.cede += q;
                    a.d += q;
                }
            }
        }
    }

    fn nuova(&mut self, st: &Strada, s: f64, k: usize) {
        self.n = self.n.wrapping_add(1);
        let corsie = st.corsie(s);
        let Some(l) = corsie.get(k) else { return };
        let r = |a: f64| hash(self.n as f64 * 13.0 + a);
        let scena = st.pezzo_u(s).scena;
        let grande = l.camion && r(1.0) > if scena.veloce() { 0.45 } else { 0.8 };
        let c = TINTE[(r(2.0) * 9.0) as usize % 9];
        let (skin, c) = if grande && scena.urbana() {
            ("t_autobus", [0xe07a2a, 0x4a86b8, 0xd8d8d0][(r(3.0) * 3.0) as usize % 3])
        } else if grande {
            ("t_camion", [0x4a6a94, 0x9a4a3a, 0xb0b6ba, 0x5a7a5a][(r(3.0) * 4.0) as usize % 4])
        } else {
            // nelle vie strette del centro si gira in bici e in motorino
            let p = r(4.0);
            let (bi, sc) = match scena {
                Scena::Centro => (0.5, 0.78),
                Scena::Campagna => (0.3, 0.36),
                s if s.urbana() => (0.12, 0.32),
                _ => (0.0, 0.0),
            };
            if p < bi {
                ("t_bici", [0x3a7a6a, 0xb84a3a, 0x3a5a8a, 0xd8d4c8][(r(7.0) * 4.0) as usize % 4])
            } else if p < sc {
                ("t_scooter", c)
            } else if p < sc + 0.12 {
                ("t_furgone", [0xeef0f0, 0xd8dadd, 0xc8b890][(r(5.0) * 3.0) as usize % 3])
            } else if p < 0.55 {
                ("t_piccola", c)
            } else if p < 0.78 {
                ("t_berlina", c)
            } else {
                ("t_suv", c)
            }
        };
        self.v.push(Auto {
            id: self.n,
            s,
            v0: 0.0,
            cede: 0.0,
            d: l.d,
            k,
            verso: l.verso,
            skin,
            c,
            v: (r(6.0) * 16.0) as u64,
            i: self.n % 8,
        });
    }

    pub(super) fn passo(&mut self, st: &Strada, s: f64, dt: f64, salto: bool) {
        if salto {
            self.v.clear();
        }
        for a in &mut self.v {
            let corsie = st.corsie(a.s);
            let p = st.pezzo_u(a.s);
            if let Some(l) = corsie.get(a.k).filter(|l| l.verso == a.verso) {
                // chi va per l'autostrada accanto alla rampa ha il limite dell'autostrada
                let di_la = st.accanto(st.camp(a.s)).filter(|_| a.verso < 0.0);
                let limite = di_la.as_ref().map_or(p.limite, |q| st.t.pezzi[q.pezzo].limite);
                let mut v = l.vel * limite as f64 / 3.6 * U * (0.94 + 0.12 * hash(a.i as f64));
                if a.skin == "t_bici" {
                    v = v.min(19.0 / 3.6 * U);
                }
                // le bici tengono la destra
                let d = l.d - if a.skin == "t_bici" { a.verso * 7.0 } else { 0.0 };
                a.v0 += (a.verso * v - a.v0) * if a.v0 == 0.0 { 1.0 } else { (dt / 0.8).min(1.0) };
                a.s += a.v0 * dt;
                // e segue la sua strada, che si allontana dalla nostra
                if let (Some(q), Some(r)) = (&di_la, st.accanto(st.camp(a.s))) {
                    a.d += r.sta - q.sta;
                }
                let (al, aw) = misure(a.skin);
                let poi = a.d + (d + a.cede - a.d) * (1.0 - 0.1f64.powf(dt));
                let stringe = |c: &super::branco::Corridore| {
                    let ww = (aw + c.largo) / 2.0 + 1.0;
                    !c.fermo
                        && (a.s - c.x).abs() < (al + c.lungo) / 2.0 + 8.0
                        && (poi - c.d).abs() < ww
                        && (poi - c.d).abs() < (a.d - c.d).abs()
                };
                if !st.branco.v.iter().any(stringe) {
                    a.d = poi;
                }
            } else if let Some(k) = corsie.iter().position(|l| l.verso == a.verso) {
                a.k = k;
            } else {
                // la strada non ha più quella corsia: via, se nessuno la vede
                a.s += a.verso * 200.0 * dt;
                if (a.s - s).abs() > 500.0 {
                    a.s = 1e12;
                }
            }
        }
        let l = st.geo.l;
        self.v.retain(|a| a.s > s - DIETRO - 50.0 && a.s < s + AVANTI + 50.0 && a.s > 0.0 && a.s < l);
        // chi sta nella stessa corsia non si sovrappone
        let mut ord: Vec<usize> = (0..self.v.len()).collect();
        ord.sort_by(|a, b| self.v[*a].s.total_cmp(&self.v[*b].s));
        for w in 0..ord.len() {
            for u in w + 1..ord.len() {
                let (i, j) = (ord[w], ord[u]);
                let dist = self.v[j].s - self.v[i].s;
                if dist > 230.0 {
                    break;
                }
                if (self.v[i].d - self.v[j].d).abs() < (misure(self.v[i].skin).1 + misure(self.v[j].skin).1) / 2.0 + 2.0
                    && self.v[i].verso == self.v[j].verso
                {
                    // aspetta chi sta dietro nel verso di marcia
                    let min = (misure(self.v[i].skin).0 + misure(self.v[j].skin).0) / 2.0 + 40.0;
                    let e = min - dist;
                    if e > 0.0 {
                        let d = if self.v[i].verso > 0.0 { i } else { j };
                        let g = self.v[d].verso;
                        self.v[d].s -= g * e.min(400.0 * dt + 1.0);
                    }
                }
            }
        }
        // riempie: tutto il tratto dopo un salto, sennò solo dai bordi dove non si vede
        let nk = st.corsie(s).len().max(st.corsie(s + AVANTI - 100.0).len());
        for k in 0..nk {
            let punti: Vec<f64> = if salto {
                let mut v = vec![];
                let mut x = s - DIETRO;
                while x < s + AVANTI {
                    v.push(x + hash(x * 0.37 + k as f64) * 200.0);
                    x += passo_corsia(st.pezzo_u(x).scena);
                }
                v
            } else {
                vec![s + AVANTI, s - DIETRO]
            };
            for x in punti {
                if x < 60.0 || x > l - 60.0 {
                    continue;
                }
                let (z, corsie) = (st.sez_u(x), st.corsie(x));
                let Some(c) = corsie.get(k) else { continue };
                // da dietro entra solo chi va più veloce o chi ci viene incontro... davanti a noi
                if !salto && x < s {
                    continue;
                }
                // davanti a noi, dove la corsia è una sola, chi va piano è più raro: si supera uno alla volta
                let raro = if c.verso > 0.0 && z.mie.len() < 2 { 1.7 } else { 1.0 };
                let g = raro * passo_corsia(st.pezzo_u(x).scena) * (0.55 + 0.9 * hash(self.n as f64 * 3.0 + k as f64));
                if salto || !self.v.iter().any(|a| (a.d - c.d).abs() < 20.0 && (a.s - x).abs() < g) {
                    self.nuova(st, x, k);
                }
            }
        }
    }

    pub(super) fn disegna(&self, st: &Strada, c: &Camera, mie: &[(f64, f64, f64)], items: &mut Vec<Item>) {
        for a in &self.v {
            let p = st.geo.pt(a.s, a.d);
            let Some(q) = c.proj(p.x, p.y, 0.0) else { continue };
            if q.x < -140.0 || q.x > c.w as f64 + 140.0 || q.s < 0.1 {
                continue;
            }
            let (mezza, alto) = match a.skin {
                "t_camion" => (80.0, 50.0),
                "t_autobus" => (74.0, 38.0),
                _ => (30.0, 24.0),
            };
            // davanti a uno del gruppo: si vede attraverso
            let copre = mie.iter().any(|m| m.1 > q.d && (m.0 - q.x).abs() < mezza * q.s * 0.85 + 30.0 * m.2);
            let _ = alto;
            if copre && (q.s > 1.5 || mezza > 60.0) {
                continue;
            }
            let v = a.v | if st.sky == Sky::Night { 256 } else { 0 };
            let o =
                SkinOpt { skin: a.skin, c: a.c, v, i: a.i, buca: if copre { 0.62 } else { 0.0 }, ..Default::default() };
            // sull'autostrada accanto si guarda dove va lei
            let storta = match (st.accanto(st.camp(a.s - 60.0)), st.accanto(st.camp(a.s + 60.0))) {
                (Some(q), Some(r)) if a.verso < 0.0 => ((r.sta - q.sta) / 120.0).atan(),
                _ => 0.0,
            };
            items.extend(skin_item(c, p.x, p.y, 0.0, p.h + storta + if a.verso < 0.0 { PI } else { 0.0 }, o));
        }
    }
}
