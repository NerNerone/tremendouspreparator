//! Il gruppo in strada: chi corre usa davvero la carreggiata. La posizione vera (metri dai punti)
//! non si tocca; qui si decide **come si vede**: in che posto della strada sta ognuno, quando
//! esce per superare, chi cede il passo, quanto arretra per non toccare chi ha davanti.
//!
//! Le regole, dalla gara di oggi ([`crate::griglia`]): a riposo l'ordine è quello vero e chi sta
//! dietro arretra quanto basta. In più, su una strada aperta: chi è più veloce si sposta prima di
//! arrivare addosso (conta il tempo che manca, non la distanza), chi è davanti gli fa posto a
//! destra, l'altra corsia si usa solo se è libera. Due mezzi non si toccano mai: né di lato né in
//! lungo, perché ogni passo si ferma dove comincia l'altro.

use super::dati::Scena;
use super::geo::U;
use super::Strada;
use crate::js::hash;

/// Aria fra due mezzi in fila e muso di vantaggio fra due affiancati (unità).
const ARIA: f64 = 14.0;
const MUSO: f64 = 12.0;
/// Aria di lato fra due mezzi.
const FIANCO: f64 = 3.0;
/// Secondi di anticipo con cui si guarda la strada.
const VEDE: f64 = 2.8;
/// Un passo di calcolo.
const DT: f64 = 1.0 / 60.0;

/// Uno del gruppo, come si vede.
#[derive(Clone, Debug)]
pub struct Corridore {
    pub tag: u32,
    pub me: bool,
    pub lungo: f64,
    pub largo: f64,
    /// dove è davvero (unità dalla partenza) e a che velocità
    pub vero: f64,
    pub vv: f64,
    /// la velocità che vorrebbe avere: di più se è rimasto dietro a qualcuno
    vp: f64,
    /// dove si vede: avanti e di lato
    pub x: f64,
    pub vx: f64,
    pub d: f64,
    pub vd: f64,
    /// dove sta andando di lato
    pub meta: f64,
    /// -1 freccia a destra, 1 a sinistra, 0 spenta; e fino a quando
    pub freccia: f64,
    spegne: f64,
    da_cambio: f64,
    decide: f64,
    seme: f64,
    /// quanto può giocare avanti e indietro senza cambiare l'ordine
    gioco: f64,
    /// fermo a bordo strada: non occupa la carreggiata
    pub fermo: bool,
    /// il posto dove si ferma: avanti e di lato
    pub posto: (f64, f64),
    /// 1: deve ancora passare chi gli è finito dietro davvero; -1: deve lasciar passare; 0: niente
    modo: f64,
    nuovo: bool,
    vivo: bool,
}

/// Chi c'è in strada, per chi deve scegliere il posto.
#[derive(Clone, Copy, Debug)]
struct Altro {
    x: f64,
    v: f64,
    /// da che lato a che lato può trovarsi il suo centro nei prossimi istanti
    d0: f64,
    d1: f64,
    ora: f64,
    meta: f64,
    lungo: f64,
    largo: f64,
    peso: f64,
    /// posizione vera (solo il gruppo) e che cosa sta facendo
    vero: f64,
    modo: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Branco {
    pub v: Vec<Corridore>,
    t: f64,
    /// la cinepresa segue chi guarda più piano di quanto si muove lui
    pub cam: Option<(f64, f64)>,
}

/// Quello che serve sapere di ognuno: etichetta, sé, mezzo, posizione vera, fermo.
#[derive(Clone, Copy, Debug)]
pub struct Dato {
    pub tag: u32,
    pub me: bool,
    pub lungo: f64,
    pub largo: f64,
    pub s: f64,
    pub fermo: bool,
}

impl Branco {
    pub fn di(&self, tag: u32) -> Option<&Corridore> {
        self.v.iter().find(|c| c.tag == tag)
    }

    /// Un quadro: le posizioni vere di adesso, `dt` secondi dopo le ultime.
    pub fn passo(&mut self, st: &Strada, dati: &[Dato], dt: f64) {
        for c in &mut self.v {
            c.vivo = false;
        }
        for q in dati {
            let seme = q.tag as f64 * 17.0 + 3.0;
            let i = match self.v.iter().position(|c| c.tag == q.tag) {
                Some(i) => i,
                None => {
                    self.v.push(Corridore {
                        tag: q.tag,
                        me: q.me,
                        lungo: q.lungo,
                        largo: q.largo,
                        vero: q.s,
                        vv: 0.0,
                        vp: 0.0,
                        x: q.s,
                        vx: 0.0,
                        d: 0.0,
                        vd: 0.0,
                        meta: 0.0,
                        freccia: 0.0,
                        spegne: 0.0,
                        da_cambio: 9.0,
                        decide: 0.1 * hash(seme),
                        seme,
                        gioco: 0.0,
                        fermo: false,
                        posto: (q.s, 0.0),
                        modo: 0.0,
                        nuovo: true,
                        vivo: true,
                    });
                    self.v.len() - 1
                }
            };
            let c = &mut self.v[i];
            (c.vivo, c.me, c.lungo, c.largo) = (true, q.me, q.lungo, q.largo);
            if (q.s - c.vero).abs() > 40.0 * U + 4000.0 * dt || (c.fermo && !q.fermo && (c.x - q.s).abs() > 200.0) {
                c.nuovo = true;
            }
            if q.fermo && !c.fermo && !c.nuovo {
                // si accosta: qualche metro per rallentare
                let x = c.x + (c.vx * 0.25).min(90.0);
                c.posto = (x, st.piazzola_d(x));
            }
            if !q.fermo && c.fermo && !c.nuovo {
                (c.vx, c.vd, c.meta, c.freccia, c.spegne) = (0.0, 0.0, c.d, 1.0, self.t + 1.4);
            }
            c.fermo = q.fermo;
        }
        self.v.retain(|c| c.vivo);
        // chi arriva adesso si mette dove c'è posto
        if self.v.iter().any(|c| c.nuovo) {
            for q in dati {
                if let Some(c) = self.v.iter_mut().find(|c| c.tag == q.tag && c.nuovo) {
                    (c.vero, c.x, c.vd) = (q.s, q.s, 0.0);
                    if dt == 0.0 || c.vv == 0.0 {
                        c.vv = st.pezzo_u(q.s).limite as f64 / 3.6 * U * 1.5;
                    }
                    (c.vx, c.vp) = (c.vv, c.vv);
                }
            }
            self.schiera(st);
        }
        if dt > 0.0 {
            let n = (dt / DT).ceil().max(1.0);
            let h = dt / n;
            let da: Vec<f64> = dati.iter().map(|q| self.di(q.tag).map_or(q.s, |c| c.vero)).collect();
            for k in 1..=n as usize {
                for (q, a) in dati.iter().zip(&da) {
                    if let Some(c) = self.v.iter_mut().find(|c| c.tag == q.tag) {
                        c.vero = a + (q.s - a) * k as f64 / n;
                        // un salto breve all'indietro (si sposta il cursore) non è una velocità
                        let v = ((q.s - a) / dt).max(0.0);
                        c.vv += (v - c.vv) * (h / 0.15).min(1.0);
                    }
                }
                self.t += h;
                self.muovi(st, h);
            }
        }
        // la cinepresa: davanti e di lato insegue con calma, così lo scarto si vede
        if let Some(c) = self.v.iter().find(|c| c.me) {
            let (g, d) = (c.x - c.vero, c.d);
            let (cg, cd) = self.cam.filter(|_| dt > 0.0).unwrap_or((g, d));
            let k = |s: f64| 1.0 - (-dt / s).exp();
            let (lg, ld) = (16.0, 22.0);
            let (mut a, mut b) = (cg + (g - cg) * k(1.6), cd + (d - cd) * k(0.8));
            (a, b) = (a.clamp(g - lg, g + lg), b.clamp(d - ld, d + ld));
            self.cam = Some((a, b));
        } else {
            self.cam = None;
        }
    }

    /// La prima volta (o dopo un salto): dal primo all'ultimo, ognuno nel posto migliore.
    fn schiera(&mut self, st: &Strada) {
        let mut ord: Vec<usize> = (0..self.v.len()).collect();
        ord.sort_by(|a, b| self.v[*b].vero.total_cmp(&self.v[*a].vero));
        for k in 0..ord.len() {
            let i = ord[k];
            if !self.v[i].nuovo {
                continue;
            }
            if self.v[i].fermo {
                let c = &mut self.v[i];
                c.posto = (c.vero, st.piazzola_d(c.vero));
                (c.x, c.d, c.vx, c.nuovo) = (c.posto.0, c.posto.1, 0.0, false);
                continue;
            }
            let prima: Vec<Altro> =
                ord[..k].iter().filter(|j| !self.v[**j].fermo).map(|j| altro(&self.v[*j])).collect();
            let c = &self.v[i];
            let d = scegli(st, c, self.t, &prima, true).0;
            let mut x = c.vero;
            for j in &ord[..k] {
                let o = &self.v[*j];
                if !o.fermo && (o.d - d).abs() < (o.largo + c.largo) / 2.0 + FIANCO {
                    x = x.min(o.x - (o.lungo + c.lungo) / 2.0 - ARIA);
                }
            }
            let c = &mut self.v[i];
            (c.d, c.meta, c.x, c.nuovo) = (d, d, x, false);
        }
        self.cam = None;
    }

    fn muovi(&mut self, st: &Strada, h: f64) {
        let t = self.t;
        let n = self.v.len();
        let mut traffico: Vec<Altro> = vec![];
        st.traffico.ostacoli(|x, v, d, l, w| {
            traffico.push(Altro {
                x,
                v,
                d0: d,
                d1: d,
                ora: d,
                meta: d,
                lungo: l,
                largo: w,
                peso: if v < 0.0 { 6.0 } else { 3.2 },
                vero: f64::MAX,
                modo: 0.0,
            });
        });
        for c in self.v.iter_mut().filter(|c| c.fermo) {
            let k = (h / 0.22).min(1.0);
            c.vx = (c.posto.0 - c.x) / 0.22;
            (c.x, c.d) = (c.x + (c.posto.0 - c.x) * k, c.d + (c.posto.1 - c.d) * k);
            (c.vd, c.freccia) = (0.0, 0.0);
            // la piazzola è un ostacolo fermo
            traffico.push(Altro {
                x: c.x,
                v: 0.0,
                d0: c.posto.1,
                d1: c.posto.1,
                ora: c.posto.1,
                meta: c.posto.1,
                lungo: 128.0,
                largo: 34.0,
                peso: 6.0,
                vero: f64::MAX,
                modo: 0.0,
            });
        }
        let mut ord: Vec<usize> = (0..n).filter(|i| !self.v[*i].fermo).collect();
        ord.sort_by(|a, b| self.v[*b].vero.total_cmp(&self.v[*a].vero).then(self.v[*a].tag.cmp(&self.v[*b].tag)));

        // — chi è rimasto dietro a chi ha già superato: lui a sinistra, gli altri in fila a destra
        for &i in &ord {
            let c = &self.v[i];
            let (mut su, mut giu) = (false, false);
            for &j in &ord {
                let o = &self.v[j];
                let dx = o.x - c.x;
                if j == i || dx.abs() > 380.0 + c.vv {
                    continue;
                }
                let ll = (c.lungo + o.lungo) / 2.0;
                su |= c.vero > o.vero + 3.0 && dx > -ll * 0.7;
                giu |= o.vero > c.vero + 3.0 && dx < ll * 0.7;
            }
            self.v[i].modo = if su {
                1.0
            } else if giu {
                -1.0
            } else {
                0.0
            };
        }

        // — di lato: ognuno riguarda la strada una decina di volte al secondo
        for &i in &ord {
            let c = &mut self.v[i];
            c.decide -= h;
            c.da_cambio += h;
            if c.decide > 0.0 {
                continue;
            }
            c.decide = 0.1;
            let mut altri: Vec<Altro> = ord.iter().filter(|j| **j != i).map(|j| altro(&self.v[*j])).collect();
            altri.extend(traffico.iter().copied());
            let c = &self.v[i];
            let (d, costo, resto) = scegli(st, c, t, &altri, false);
            // si cambia idea solo se conviene, e non due volte di fila senza motivo
            let conviene = resto - costo > if c.da_cambio < 1.2 { 1.2 } else { 0.22 };
            if conviene {
                let c = &mut self.v[i];
                if (d - c.meta).abs() > 9.0 {
                    c.da_cambio = 0.0;
                }
                c.meta = d;
            }
        }

        // — in lungo: la posizione vera, meno quel che serve a non toccarsi
        let mut voluta = vec![0.0; n];
        for (k, &i) in ord.iter().enumerate() {
            let c = &self.v[i];
            let libero = |j: Option<&usize>| j.map_or(900.0, |j| (self.v[*j].vero - c.vero).abs());
            let spazio = libero(k.checked_sub(1).and_then(|k| ord.get(k))).min(libero(ord.get(k + 1)));
            // da soli si gioca un po', vicini a un altro quasi niente: l'ordine non cambia mai
            let ampio = (spazio * 0.22 - 10.0).clamp(0.0, 26.0).min(c.vv * 0.12);
            let g = c.gioco + (ampio - c.gioco) * (h / 1.2).min(1.0);
            let w = t * (0.55 + 0.25 * hash(c.seme + 1.0)) + c.seme;
            let mut x = c.vero + g * (0.7 * w.sin() + 0.3 * (w * 2.3 + 1.0).sin());
            for &j in &ord[..k] {
                let o = &self.v[j];
                // chi è davvero davanti ma si vede ancora dietro: finché non ha strada libera non si
                // frena (starebbero fermi tutti e due), ci si toglie di mezzo
                if o.x < c.x - 1.0 && (o.d - c.d).abs() < (o.largo + c.largo) / 2.0 + 0.5 {
                    continue;
                }
                let accanto = (o.meta - c.meta).abs() >= (o.largo + c.largo) / 2.0 + FIANCO - 0.5;
                x = x.min(voluta[j] - if accanto { MUSO } else { (o.lungo + c.lungo) / 2.0 + ARIA });
            }
            voluta[i] = x;
            let c = &mut self.v[i];
            c.gioco = g;
            c.vp = c.vv + ((x - c.x) * 1.4).clamp(-0.5 * c.vv, 0.6 * c.vv + 80.0);
        }
        for &i in &ord {
            let c = &self.v[i];
            let mut v = c.vv + ((voluta[i] - c.x) * 2.2).clamp(-0.55 * c.vv - 20.0, 0.5 * c.vv + 60.0);
            // chi ha davanti (davvero, sulla sua traiettoria) frena prima, non addosso
            for &j in &ord {
                let o = &self.v[j];
                if i != j && o.x > c.x && (o.d - c.d).abs() < (o.largo + c.largo) / 2.0 + FIANCO {
                    let aria = o.x - c.x - (o.lungo + c.lungo) / 2.0;
                    v = v.min(o.vx + (aria - 5.0) * 3.0);
                }
            }
            let c = &mut self.v[i];
            let a = 900.0 + c.vv * 0.8;
            c.vx = (c.vx + (v - c.vx).clamp(-a * h, a * h)).max(0.0);
            let (l, r) = ((c.meta - c.d) * 3.4, 86.0);
            let l = l.clamp(-r, r);
            c.vd += (l - c.vd).clamp(-300.0 * h, 300.0 * h);
        }

        // — i passi, che si fermano dove comincia l'altro
        let mut fila = ord.clone();
        fila.sort_by(|a, b| self.v[*b].x.total_cmp(&self.v[*a].x));
        for k in 0..fila.len() {
            let i = fila[k];
            let (mut x, mut d) = (self.v[i].x + self.v[i].vx * h, self.v[i].d + self.v[i].vd * h);
            let (x0, d0) = (self.v[i].x, self.v[i].d);
            for &j in &fila {
                if j == i {
                    continue;
                }
                let (o, c) = (&self.v[j], &self.v[i]);
                let (ll, ww) = ((o.lungo + c.lungo) / 2.0 + 1.0, (o.largo + c.largo) / 2.0 + 1.0);
                let prima_accanto = (o.x - x0).abs() < ll;
                if prima_accanto && (o.d - d).abs() < ww && (o.d - d).abs() < (o.d - d0).abs() {
                    // di lato non si entra
                    let sg = if d0 >= o.d { 1.0 } else { -1.0 };
                    d = if (o.d - d0).abs() >= ww { o.d + sg * ww } else { d0 };
                }
                if !prima_accanto && o.x > x0 && o.x - x < ll && (o.d - d).abs() < ww {
                    x = (o.x - ll).max(x0);
                }
            }
            // di lato non si entra neppure addosso alle altre macchine
            for o in &traffico {
                let c = &self.v[i];
                let (ll, ww) = ((o.lungo + c.lungo) / 2.0 + 4.0, (o.largo + c.largo) / 2.0 + 1.0);
                if (o.x - x0).abs() < ll && (o.ora - d).abs() < ww && (o.ora - d).abs() < (o.ora - d0).abs() {
                    d = if (o.ora - d0).abs() >= ww { o.ora + if d0 >= o.ora { ww } else { -ww } } else { d0 };
                }
            }
            let c = &mut self.v[i];
            (c.vx, c.vd) = ((x - x0) / h, (d - d0) / h);
            (c.x, c.d) = (x, d);
            // la freccia: quando si va davvero dall'altra parte
            let m = c.meta - c.d;
            if m.abs() > 13.0 {
                c.freccia = m.signum();
                c.spegne = t + 0.7;
            } else if t > c.spegne {
                c.freccia = 0.0;
            }
        }
    }
}

fn altro(c: &Corridore) -> Altro {
    Altro {
        x: c.x,
        v: c.vp,
        d0: c.d.min(c.meta),
        d1: c.d.max(c.meta),
        ora: c.d,
        meta: c.meta,
        lungo: c.lungo,
        largo: c.largo,
        peso: 4.0,
        vero: c.vero,
        modo: c.modo,
    }
}

/// Il posto che ognuno terrebbe da solo: cambia ogni tanto, così la strada si usa tutta.
fn casa(st: &Strada, c: &Corridore, x: f64, t: f64, lo: f64, hi: f64) -> f64 {
    let giro = ((t + c.seme) / (7.0 + 5.0 * hash(c.seme))).floor();
    let r = hash(giro * 5.0 + c.seme * 11.0);
    let z = st.sez_u(x);
    let scarto = (hash(giro * 7.0 + c.seme) - 0.5) * 9.0;
    let d = if st.pezzo_u(x).scena == Scena::Centro {
        // sul lastricato non ci sono corsie: ognuno va dove c'è posto, le piazze si usano larghe
        let hi = z.mezzeria.map_or(hi, |m| hi.min(m + 6.0));
        (lo + hi) / 2.0 + (r - 0.5) * 0.62 * (hi - lo)
    } else {
        z.mie[(r * z.mie.len() as f64) as usize % z.mie.len()] + scarto
    };
    d.clamp(lo.min(hi), hi.max(lo))
}

/// Il posto migliore (di lato), quanto costa e quanto costa restare dove si va adesso.
fn scegli(st: &Strada, c: &Corridore, t: f64, altri: &[Altro], subito: bool) -> (f64, f64, f64) {
    let v = c.vp.max(60.0);
    let (mut lo, mut hi) = (f64::MIN, f64::MAX);
    for q in [-20.0, v * 0.35, v * 0.8, v * 1.3] {
        let (a, b) = st.margini(c.x + q);
        (lo, hi) = (lo.max(a), hi.min(b));
    }
    // ali e pinne larghe possono sporgere oltre il ciglio
    let l = c.largo.min(30.0) / 2.0;
    (lo, hi) = (lo + l, hi - l);
    if lo > hi {
        let m = (lo + hi) / 2.0;
        (lo, hi) = (m, m);
    }
    let z = st.sez_u(c.x + v * 0.5);
    let mut casa = casa(st, c, c.x + v * 0.5, t, lo, hi);
    // chi supera tiene la sinistra, chi è superato la destra
    let (mut passa, mut cede) = (false, false);
    for o in altri.iter().filter(|o| o.v > 0.0) {
        let (dx, dv) = (o.x - c.x, v - o.v);
        let ll = (c.lungo + o.lungo) / 2.0;
        let vicino = dx * dv > 0.0 && (dx.abs() - ll) / dv.abs() < VEDE && dv.abs() > 6.0;
        passa |= vicino && dx > 0.0;
        cede |= vicino && dx < 0.0;
    }
    let mut tira = 0.018;
    if c.modo != 0.0 {
        casa = if c.modo > 0.0 { hi } else { lo };
        tira = 0.05;
    } else if passa || cede {
        // chi fa tutt'e due finisce prima il suo sorpasso
        casa = if passa { hi.min(casa.max((lo + hi) / 2.0) + 30.0) } else { lo.max(casa.min((lo + hi) / 2.0) - 30.0) };
        tira = 0.03;
    }
    let costo = |d: f64| {
        let mut k = tira * (d - casa).abs() + 0.006 * (d - c.meta).abs();
        if let Some(m) = z.mezzeria {
            k += 0.012 * (d + c.largo / 2.0 - m).max(0.0);
        }
        // fuori dalla strada: si può dover fare, ma costa
        k += 0.4 * (lo - d).max(d - hi).max(0.0);
        for o in altri {
            // tutti e due devono far posto: chi è dietro davvero frena e l'altro gli va davanti
            if c.modo < 0.0 && o.modo < 0.0 && o.vero < c.vero {
                continue;
            }
            let serve = (c.largo + o.largo) / 2.0 + FIANCO + 1.5;
            let dist = (o.d0 - d).max(d - o.d1).max(0.0);
            let manca = serve - dist;
            let dx = o.x - c.x;
            let ll = (c.lungo + o.lungo) / 2.0 + 10.0;
            let dv = v - o.v;
            // fra quanto ci si trova alla stessa altezza
            let fra = if dx.abs() < ll {
                0.0
            } else if dx * dv > 0.0 {
                (dx.abs() - ll) / dv.abs()
            } else if dx.abs() < ll + 26.0 {
                1.6
            } else {
                99.0
            };
            let vede = if o.v < 0.0 { VEDE * 1.25 } else { VEDE };
            if fra < vede {
                let u = 1.0 - fra / vede;
                // chi viene incontro ha il tempo di accostare: se serve davvero, si passa
                let peso = if o.v < 0.0 && c.modo > 0.0 && fra > 0.7 { 1.6 } else { o.peso };
                if manca > 0.0 {
                    k += peso * (0.25 + 0.75 * u) * (0.35 + 0.65 * (manca / serve).min(1.0));
                }
                // si supera a sinistra
                if o.v > 0.0 && dx.abs() < ll + 900.0 && dv.abs() > 6.0 {
                    let sbagliato = if dx * dv > 0.0 { (d < o.meta) == (dx > 0.0) } else { false };
                    k += if sbagliato { 0.8 * u } else { 0.0 };
                }
                // non si attraversa chi sta a fianco per andare dall'altra parte
                if !subito && fra < 0.25 && (o.ora - c.d) * (d - o.ora) > 0.0 {
                    k += 5.0;
                }
            }
        }
        k
    };
    let mut best = (casa, costo(casa));
    let mut d = lo;
    while d <= hi + 0.01 {
        let k = costo(d);
        if k < best.1 {
            best = (d, k);
        }
        d += 3.0;
    }
    let resto = costo(c.meta);
    (best.0, best.1, resto)
}

#[cfg(test)]
mod prove {
    use super::super::{colori::Stagione, compagni::Compagni, dati::Tratto, Mezzo, Strada};
    use crate::sol::Sky;

    fn prova(t: &str, corsie: u32, limite: u32) -> Strada {
        let x: Vec<String> = (0..=60).map(|i| (i * 50).to_string()).collect();
        let y: Vec<String> = (0..=60).map(|i| format!("{:.1}", 40.0 * (i as f64 * 0.2).sin())).collect();
        let j = format!(
            r#"{{"v":1,"da":"A","a":"B","x":[{}],"y":[{}],"pezzi":[{{"da":0,"a":4000,"t":"{t}","c":{corsie},"lim":{limite}}}]}}"#,
            x.join(","),
            y.join(",")
        );
        Strada::new(Tratto::da_json(&j).unwrap(), Sky::Day, Stagione::Primavera)
    }

    /// Si passa davvero, ma nessuno tocca nessuno, nessuno salta di lato, e chi è davanti nei
    /// punti finisce davanti anche in strada.
    #[test]
    fn si_supera_senza_toccarsi() {
        for (t, c, l) in [("superstrada", 2, 90), ("statale", 1, 70), ("locale", 1, 50)] {
            let mut st = prova(t, c, l);
            let (mut m, dt) = (200.0, 1.0 / 30.0);
            let mut g = Compagni::default();
            g.attorno(4, m);
            let (mut coppie, mut scambi, mut storti, mut tot) = (vec![], 0, 0, 0);
            let mut prima: Vec<(u32, f64)> = vec![];
            while m < 2700.0 {
                m += l as f64 / 3.6 * 1.5 * dt;
                g.passo(&st.t, m, 1.5, dt);
                let mut v = vec![Mezzo { skin: "kart", m, me: true, tag: 1, ..Default::default() }];
                v.extend(g.mezzi(&st.t));
                st.passo(m, dt);
                st.corri(&v, dt);
                let b = &st.branco.v;
                for (i, a) in b.iter().enumerate() {
                    if let Some(p) = prima.iter().find(|p| p.0 == a.tag) {
                        assert!((a.d - p.1).abs() < 100.0 * dt, "{t}: scatto di lato al metro {m:.0}");
                    }
                    for o in &b[i + 1..] {
                        let (dx, dd) = ((a.x - o.x).abs(), (a.d - o.d).abs());
                        assert!(
                            dx >= (a.lungo + o.lungo) / 2.0 || dd >= (a.largo + o.largo) / 2.0,
                            "{t}: si toccano al metro {m:.0}"
                        );
                        let davanti = a.vero > o.vero;
                        match coppie.iter_mut().find(|c: &&mut (u32, u32, bool)| (c.0, c.1) == (a.tag, o.tag)) {
                            Some(c) if c.2 != davanti => {
                                c.2 = davanti;
                                scambi += 1;
                            }
                            Some(_) => {}
                            None => coppie.push((a.tag, o.tag, davanti)),
                        }
                        tot += 1;
                        storti += ((a.x > o.x) != davanti && (a.vero - o.vero).abs() > 30.0) as u32;
                    }
                }
                prima = b.iter().map(|c| (c.tag, c.d)).collect();
            }
            assert!(scambi >= 4, "{t}: solo {scambi} sorpassi");
            assert!(storti * 100 < tot * 6, "{t}: ordine diverso {storti} su {tot}");
        }
    }

    /// Si salta avanti e indietro lungo la strada, anche di poco: niente si rompe e ci si ritrova lì.
    #[test]
    fn si_salta_dove_si_vuole() {
        let mut st = prova("statale", 1, 70);
        let dt = 1.0 / 30.0;
        for salto in [-1.0, -5.0, -20.0, -39.0, -41.0, -300.0, 15.0, 39.0, 300.0] {
            for molt in [1.0, 1.5, 3.5] {
                let mut m = 1200.0;
                let mut g = Compagni::default();
                g.attorno(5, m);
                for k in 0..150 {
                    m += if k == 60 { salto } else { 70.0 / 3.6 * molt * dt };
                    g.passo(&st.t, m, molt, dt);
                    let mut v = vec![Mezzo { skin: "kart", m, me: true, tag: 1, ..Default::default() }];
                    v.extend(g.mezzi(&st.t));
                    st.passo(m, dt);
                    st.corri(&v, dt);
                }
                let c = st.branco.v.iter().find(|c| c.me).unwrap();
                assert!(
                    c.x.is_finite() && (c.x - c.vero).abs() < 60.0 * super::U,
                    "salto {salto} a x{molt}: {} da {}",
                    c.x,
                    c.vero
                );
            }
        }
    }

    /// Chi si ferma lascia la carreggiata, e quando riparte ci torna.
    #[test]
    fn la_sosta_libera_la_strada() {
        let mut st = prova("statale", 1, 70);
        let (dt, mut m) = (1.0 / 30.0, 500.0);
        for k in 0..420 {
            let sosta =
                (90..300).contains(&k).then(|| ((k - 90) as f64 * dt, (k > 250).then(|| (k - 250) as f64 * dt)));
            if !(90..=250).contains(&k) {
                m += 25.0 * dt;
            }
            let v = [Mezzo { skin: "taxi", m, me: true, tag: 1, sosta, ..Default::default() }];
            st.passo(m, dt);
            st.corri(&v, dt);
            let c = &st.branco.v[0];
            let lo = st.margini(c.x).0;
            if (140..250).contains(&k) {
                assert!(c.d + 15.0 < -st.sez_u(c.x).dx, "ancora in strada: {}", c.d);
            } else if !(88..=400).contains(&k) {
                assert!(c.d - c.largo / 2.0 > lo - 16.0, "fuori strada al quadro {k}: {} {lo}", c.d);
            }
        }
    }
}
