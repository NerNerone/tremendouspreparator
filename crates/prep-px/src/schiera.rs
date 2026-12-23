//! La schiera: dove si disegna ognuno, quadro per quadro. Parte dalle distanze di [`crate::griglia`] e
//! le raggiunge senza attraversarsi: chi sorpassa prima si allarga, poi passa, poi rientra. Nessuno
//! va mai all'indietro sulla strada. Ai box ognuno frena fino alla sua piazzola, una libera, e ne
//! riparte da fermo. Qui anche il passo: zampe e ruote vanno alla velocità della strada.

use crate::griglia::{arretra, Auto, Scivola};
use crate::models::{agganci::agganci, cadence, ingombro};
use crate::track::Track;
use std::collections::HashMap;

/// Uno da mettere in pista.
#[derive(Clone, Copy, Debug)]
pub struct Corre<'a> {
    pub id: &'a str,
    pub skin: &'static str,
    /// posizione vera lungo la pista (unità, anche oltre un giro) e velocità (unità al secondo)
    pub s: f64,
    pub v: f64,
    /// la sua corsia: -1, 0, 1
    pub corsia: f64,
    /// fermo ai box; dove sono i suoi (distanza dalla linea di mezzo, col segno) e quanto è dentro
    /// ([`crate::sosta::Mezzo::dentro`]), anche mentre ne esce
    pub ai_box: bool,
    pub box_d: f64,
    pub dentro: f64,
    /// secondi da quando è ripartito dai box
    pub via: Option<f64>,
    /// ai box già quando si è aperta la vista: niente frenata, è al suo posto
    pub gia: bool,
}

/// Dove si disegna: strada (come `s`), distanza dalla linea di mezzo, fotogramma dell'andatura.
#[derive(Clone, Copy, Debug, Default)]
pub struct Posto {
    pub s: f64,
    pub d: f64,
    pub fr: u32,
    /// il centro della piazzola, per chi è ai box o ne sta uscendo
    pub piazzola: f64,
}

#[derive(Clone, Copy, Debug)]
struct Stato {
    /// posizione disegnata meno quella vera
    g: Scivola,
    y: Scivola,
    /// ultima posizione disegnata e velocità sulla strada
    x: f64,
    v: f64,
    fase: f64,
    /// il centro della sua piazzola, e quanto ci è dentro
    piazzola: Option<f64>,
    dentro: f64,
}

/// Aria di lato fra due che si affiancano, e di fila fra chi segue e chi aspetta di passare.
const FIANCO: f64 = 3.0;
const FILA: f64 = 4.0;
/// Entro quante unità due mezzi sono alla pari: resta davanti chi c'era già.
const TESTA: f64 = 6.0;
/// Secondi per allargarsi o rientrare.
const ALLARGA: f64 = 0.55;
/// Quanto si frena entrando in piazzola e quanto si accelera al più (unità al secondo, al secondo).
const FRENA: f64 = 420.0;
const SCATTO: f64 = 600.0;
/// Ripartendo dai box: secondi in cui si resta fermi e in cui si è alla propria velocità.
const PARTE: (f64, f64) = (0.3, 1.2);
/// Al più (unità al secondo) andando in piazzola.
const CORSA: f64 = 400.0;
/// Quanto in fretta chi segue chiude la distanza (parte al secondo).
const SEGUE: f64 = 5.0;
/// Quanto è lunga una piazzola, coi suoi attrezzi.
pub const PIAZZOLA: f64 = 116.0;
/// Velocità della strada a cui le ruote vanno al ritmo di sempre: un giro in un minuto sul circuito più corto.
const SOLITA: f64 = 125.0;

#[derive(Clone, Debug, Default)]
pub struct Schiera {
    di: HashMap<String, Stato>,
}

/// Differenza `a - b` su un anello lungo `l`, la più corta.
fn giro(a: f64, b: f64, l: f64) -> f64 {
    (a - b + l / 2.0).rem_euclid(l) - l / 2.0
}

impl Schiera {
    /// Un quadro di `dt` secondi sulla pista `tr`: i posti nell'ordine di `tutti`. Con `fermo`
    /// (animazioni ridotte) ognuno è subito al suo posto. Chi ha una posizione che non è un numero
    /// resta fuori (`s` non finita), e gli altri non se ne accorgono.
    pub fn passo(&mut self, tutti: &[Corre], tr: &Track, dt: f64, fermo: bool) -> Vec<Posto> {
        let buoni: Vec<usize> =
            (0..tutti.len()).filter(|&i| tutti[i].s.is_finite() && tutti[i].v.is_finite()).collect();
        let chi: Vec<Corre> = buoni.iter().map(|&i| tutti[i]).collect();
        let mut out = vec![Posto { s: f64::NAN, ..Default::default() }; tutti.len()];
        for (&i, p) in buoni.iter().zip(self.passo_(&chi, tr, dt, fermo)) {
            out[i] = p;
        }
        out
    }

    fn passo_(&mut self, chi: &[Corre], tr: &Track, dt: f64, fermo: bool) -> Vec<Posto> {
        let (l, hw) = (tr.l, tr.hw);
        let n = chi.len();
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.5) } else { 0.0 };
        let corsia = hw * 0.55;
        self.di.retain(|k, _| chi.iter().any(|c| c.id == k));
        let in_pista: Vec<usize> = (0..n).filter(|&i| !chi[i].ai_box).collect();
        let misura: Vec<(f64, f64)> = chi.iter().map(|c| ingombro(c.skin)).collect();
        let meta = self.meta(chi, &in_pista, &misura, l, corsia, fermo);
        // chi entra in vista è già al suo posto; chi fa un salto (riallineamento) pure
        for (i, c) in chi.iter().enumerate() {
            let salta = self.di.get(c.id).is_none_or(|e| (c.s + e.g.g - e.x).abs() > 4.0 * c.v.max(100.0) * dt + 300.0);
            if fermo || salta {
                let fase = self.di.get(c.id).map_or(0.0, |s| s.fase);
                let piazzola = self.di.get(c.id).and_then(|s| s.piazzola).filter(|_| c.ai_box);
                let x = piazzola.unwrap_or(c.s + meta[i]);
                let y = Scivola::new(c.corsia * corsia);
                self.di.insert(
                    c.id.into(),
                    Stato { g: Scivola::new(x - c.s), y, x, v: c.v, fase, piazzola, dentro: c.dentro },
                );
            }
        }
        self.piazzole(chi, tr, fermo);
        let mut st: Vec<Stato> = chi.iter().map(|c| self.di[c.id]).collect();
        // chi va ai box si tiene sul bordo dalla loro parte
        let orlo = |i: usize| (hw - misura[i].1 * 0.35).max(hw * 0.3);
        let casa = |i: usize| if chi[i].ai_box { chi[i].box_d.signum() * orlo(i) } else { chi[i].corsia * corsia };
        let mut lato: Vec<f64> = (0..n).map(casa).collect();
        let mut tieni = vec![false; n];
        if !fermo {
            incroci(chi, &st, &meta, &misura, &in_pista, (l, hw), &mut lato, &mut tieni);
        }
        // si muove prima chi è davanti: chi segue sa già dove è arrivato
        let da: Vec<f64> = st.iter().map(|e| e.x).collect();
        let mut ord: Vec<usize> = (0..n).collect();
        ord.sort_by(|&a, &b| (st[b].x.rem_euclid(l)).total_cmp(&st[a].x.rem_euclid(l)).then(a.cmp(&b)));
        let mut out = vec![Posto::default(); n];
        for i in ord {
            let c = &chi[i];
            let mut e = st[i];
            if fermo {
                e.x = if c.ai_box { e.x } else { c.s + e.g.g };
            } else {
                let (x, v) = self.avanti(c, &e, meta[i], tieni[i], dt);
                // finché di fianco non c'è posto si resta dietro, rallentando piano
                let mut fin = x;
                for j in (0..n).filter(|&j| j != i) {
                    let (fila, largo) = (contatto(&misura, i, j), affianco(&misura, i, j));
                    let avanti = giro(st[j].x, e.x, l);
                    // (chi rientra dai box conta già come nella sua corsia)
                    let mut di_lato = (e.di_lato(c) - st[j].di_lato(&chi[j])).abs();
                    if !c.ai_box && !chi[j].ai_box {
                        di_lato = di_lato.min((e.y.g - st[j].y.g).abs());
                    }
                    // chi è già uno sull'altro si lascia dividere
                    let mosso = st[j].x - da[j];
                    if di_lato < largo - 0.5 && avanti - mosso > fila * 0.6 {
                        // chi segue si avvicina sempre più piano
                        let resta = avanti - mosso - fila - FILA;
                        fin = fin.min(e.x + (mosso + resta * (1.0 - (-SEGUE * dt).exp())).min(avanti - fila));
                        // si frena forte solo per non toccare
                        let frenata = e.x + (e.v - (1.5 * SCATTO).max(6.0 * c.v) * dt) * dt;
                        fin = fin.max(frenata.min(x).min(e.x + avanti - fila - 1.0));
                    }
                }
                e.x = fin.max(e.x);
                if c.ai_box || c.via.is_some_and(|w| w < PARTE.1) {
                    e.g = Scivola::new(e.x - c.s);
                } else {
                    let g = e.x - c.s;
                    e.g.ferma(
                        g,
                        if fin < x - 1e-9 {
                            if dt > 0.0 {
                                (g - e.g.g) / dt
                            } else {
                                0.0
                            }
                        } else {
                            v
                        },
                    );
                }
            }
            // nel box si entra solo arrivati alla propria piazzola, passando sulla strada davanti alle altre
            e.dentro = match e.piazzola {
                Some(p) if c.ai_box => c.dentro.min(1.0 - ((p - e.x - 8.0) / 70.0).clamp(0.0, 1.0)),
                _ => c.dentro.min(e.dentro),
            };
            let y0 = e.y.g;
            if fermo {
                e.y = Scivola::new(lato[i]);
            } else {
                e.y.passo_in(lato[i], dt, ALLARGA);
                // non si stringe addosso a chi è di fianco
                for j in (0..n).filter(|&j| j != i && !chi[j].ai_box && !c.ai_box) {
                    let largo = affianco(&misura, i, j);
                    let (v, w) = (y0 - st[j].y.g, e.y.g - st[j].y.g);
                    if giro(st[j].x, e.x, l).abs() < contatto(&misura, i, j) + 2.0 * FILA
                        && w * v.signum() < largo
                        && w.abs() < v.abs()
                    {
                        e.y.ferma(if v.abs() < largo { y0 } else { st[j].y.g + v.signum() * largo }, 0.0);
                    }
                }
            }
            if dt > 0.0 {
                e.v = ((e.x - da[i]) / dt).clamp(0.0, 4.0 * c.v.max(100.0));
                e.fase = (e.fase + andatura(c.skin, e.v) * dt).rem_euclid(8.0);
            }
            st[i] = e;
            let piazzola = e.piazzola.unwrap_or(e.x);
            out[i] = Posto { s: e.x, d: e.di_lato(c), fr: e.fase as u32 % 8, piazzola };
        }
        for (c, e) in chi.iter().zip(st) {
            self.di.insert(c.id.into(), e);
        }
        out
    }

    /// Dove si arriverebbe in questo quadro con la strada libera, e la velocità della molla.
    fn avanti(&self, c: &Corre, e: &Stato, meta: f64, tieni: bool, dt: f64) -> (f64, f64) {
        let spinta = |v: f64| e.x + v.min(e.v + SCATTO.max(3.0 * c.v) * dt) * dt;
        if let Some(p) = e.piazzola.filter(|_| c.ai_box) {
            // si frena in modo da arrivarci fermi
            let resta = (p - e.x).max(0.0);
            return (spinta((2.0 * FRENA * resta).sqrt().min(CORSA)).min(p.max(e.x)), 0.0);
        }
        if let Some(w) = c.via.filter(|w| *w < PARTE.1) {
            // fermo finché cade dai martinetti, poi prende velocità
            let u = ((w - PARTE.0) / (PARTE.1 - PARTE.0)).clamp(0.0, 1.0);
            return (e.x + c.v * u * u * (3.0 - 2.0 * u) * dt, 0.0);
        }
        // mai all'indietro: al più si rallenta a un terzo; al più si va a due volte e mezza
        let g0 = e.g.g;
        let (a, b) = (g0 + (-0.66 * c.v).min(-2.0) * dt, g0 + (1.5 * c.v).max(30.0) * dt);
        let mut m = e.g;
        m.passo(if tieni { meta.max(g0) } else { meta }, dt);
        let g = m.g.clamp(a, b);
        let g = g.min(spinta(f64::MAX) - c.s).max(a);
        let v = if g == m.g {
            m.velocita()
        } else if dt > 0.0 {
            (g - g0) / dt
        } else {
            0.0
        };
        (c.s + g, v)
    }

    /// Di quanto arretra ognuno per non toccare chi ha davanti: chi sta già davanti ci resta finché
    /// l'altro non lo supera davvero.
    fn meta(
        &self,
        chi: &[Corre],
        in_pista: &[usize],
        misura: &[(f64, f64)],
        l: f64,
        corsia: f64,
        fermo: bool,
    ) -> Vec<f64> {
        let auto: Vec<Auto> = in_pista
            .iter()
            .map(|&i| {
                let c = &chi[i];
                let dietro = in_pista.iter().filter(|&&j| {
                    let (Some(a), Some(b)) = (self.di.get(c.id), self.di.get(chi[j].id)) else { return false };
                    j != i && !fermo && giro(c.s, chi[j].s, l).abs() < TESTA && giro(a.x, b.x, l) > 0.0
                });
                let s = c.s + dietro.count() as f64 * TESTA;
                Auto { s, corsia: c.corsia.round() as i32, lungo: misura[i].0, largo: misura[i].1 }
            })
            .collect();
        let mut meta = vec![0.0; chi.len()];
        for ((&i, a), d) in in_pista.iter().zip(&auto).zip(arretra(&auto, l, corsia)) {
            meta[i] = (a.s + d - chi[i].s).min(0.0);
        }
        meta
    }

    /// Le piazzole: chi si ferma frena fino alla prima libera davanti a sé, dalla sua parte.
    fn piazzole(&mut self, chi: &[Corre], tr: &Track, fermo: bool) {
        for (i, c) in chi.iter().enumerate() {
            let e = self.di[c.id];
            let nuova = match (c.ai_box, e.piazzola) {
                (false, _) if c.via.is_none() => None,
                (true, None) => {
                    let subito = fermo || c.gia;
                    let p = e.x + if subito { 0.0 } else { e.v.min(320.0).powi(2) / (2.0 * FRENA) };
                    let dove = |s: f64| {
                        let a = tr.posa(s, c.box_d);
                        (a.x, a.y)
                    };
                    let altre: Vec<(f64, f64)> = (0..chi.len())
                        .filter(|&j| j != i && chi[j].box_d * c.box_d > 0.0)
                        .filter_map(|j| self.di.get(chi[j].id)?.piazzola.map(dove))
                        .collect();
                    let libera = |s: f64| {
                        let a = dove(s);
                        altre.iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) >= PIAZZOLA)
                    };
                    // la più vicina a dove ci si fermerebbe: più in qua se si fa in tempo, se no più in là
                    let p = (0..400)
                        .flat_map(|k| [p - k as f64 * 4.0, p + k as f64 * 4.0])
                        .find(|&s| (s > e.x + 4.0 || subito) && libera(s))
                        .unwrap_or(p);
                    Some(p)
                }
                (_, p) => p,
            };
            if let Some(e) = self.di.get_mut(c.id) {
                e.piazzola = nuova;
            }
        }
    }
}

/// Quanto devono stare lontani i centri di due mezzi in fila, e di fianco, per non toccarsi.
fn contatto(m: &[(f64, f64)], i: usize, j: usize) -> f64 {
    (m[i].0 + m[j].0) / 2.0
}
fn affianco(m: &[(f64, f64)], i: usize, j: usize) -> f64 {
    (m[i].1 + m[j].1) / 2.0 + 1.0
}

impl Stato {
    /// Distanza dalla linea di mezzo, box compresi.
    fn di_lato(&self, c: &Corre) -> f64 {
        self.dentro * c.box_d + (1.0 - self.dentro) * self.y.g
    }
}

/// Chi deve scambiarsi di posto lo fa uno alla volta: tutti e due si allargano, e solo allora si passa.
/// Gli altri aspettano in fila (`tieni`: chi sta davanti intanto non rallenta).
#[allow(clippy::too_many_arguments)]
fn incroci(
    chi: &[Corre],
    st: &[Stato],
    meta: &[f64],
    misura: &[(f64, f64)],
    in_pista: &[usize],
    (l, hw): (f64, f64),
    lato: &mut [f64],
    tieni: &mut [bool],
) {
    // le coppie vicine: quanto manca al contatto, chi sta dietro, chi davanti, se si devono scambiare
    let mut cp: Vec<(f64, usize, usize, bool)> = vec![];
    for (k, &i) in in_pista.iter().enumerate() {
        for &j in &in_pista[k + 1..] {
            let dx = giro(st[j].x, st[i].x, l);
            let (i, j, dx) = if dx >= 0.0 { (i, j, dx) } else { (j, i, -dx) };
            let fila = contatto(misura, i, j) + FILA;
            if dx < 2.0 * fila {
                let scambio = giro(chi[j].s + meta[j], chi[i].s + meta[i], l) < 0.0;
                cp.push((dx - fila, i, j, scambio));
            }
        }
    }
    // prima chi è già affiancato, poi i più vicini
    cp.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut preso = vec![false; chi.len()];
    for (manca, i, j, scambio) in cp {
        let serve = affianco(misura, i, j) + FIANCO;
        let accanto = manca < 0.0;
        if (accanto || scambio) && !preso[i] && !preso[j] && (lato[i] - lato[j]).abs() < serve {
            (preso[i], preso[j]) = (true, true);
            // ognuno verso la sua parte; stessa corsia: chi passa sta dalla parte più larga
            let (c, v) = (chi[i].corsia - chi[j].corsia, st[i].y.g - st[j].y.g);
            let verso = if v.abs() > 4.0 {
                v.signum()
            } else if c != 0.0 {
                c.signum()
            } else if chi[j].corsia > 0.0 {
                -1.0
            } else {
                1.0
            };
            // al più con un terzo del fianco sul bordo della strada
            let orlo = |k: usize| (hw - misura[k].1 * 0.35).max(hw * 0.3);
            let yi = (lato[j] + verso * serve).clamp(-orlo(i), orlo(i));
            let yj = (yi - verso * serve).clamp(-orlo(j), orlo(j));
            // chi non deve spostarsi resta nella sua corsia
            (lato[i], lato[j]) = (yi, if verso * (yi - lato[j]) >= serve { lato[j] } else { yj });
        }
        if scambio && (st[i].y.g - st[j].y.g).abs() < affianco(misura, i, j) {
            tieni[j] = true;
        }
    }
}

/// Quanto va veloce la strada sotto i piedi appoggiati al passo di sempre (unità al secondo), per
/// chi corre sulle zampe.
fn piede(id: &str) -> Option<f64> {
    let a = agganci(id);
    if a.ruote || a.volo > 0.0 {
        return None;
    }
    let (mut d, mut n) = (0.0, 0);
    for f in 0..8 {
        for (x, y) in a.pose[f].terra.iter().zip(&a.pose[(f + 1) % 8].terra) {
            if x.tocca && y.tocca && y.p[0] < x.p[0] - 0.05 {
                d += x.p[0] - y.p[0];
                n += 1;
            }
        }
    }
    let v = if n > 3 { d / n as f64 * cadence(id) } else { 0.0 };
    // (chi striscia non ha passi)
    (v > 20.0).then_some(v)
}

/// Fotogrammi al secondo dell'andatura a `v` unità al secondo: i piedi stanno attaccati alla strada
/// finché le gambe reggono (di più si vedrebbe solo sfarfallare), da fermi non si muove niente.
pub fn andatura(id: &'static str, v: f64) -> f64 {
    static PIEDI: std::sync::Mutex<Vec<(&str, Option<f64>)>> = std::sync::Mutex::new(vec![]);
    let c = cadence(id);
    if crate::fx::famiglia(id) == crate::fx::Famiglia::Vola {
        // chi vola batte l'aria, non la strada
        return c;
    }
    let mut t = PIEDI.lock().unwrap_or_else(|e| e.into_inner());
    let p = match t.iter().find(|x| x.0 == id) {
        Some(x) => x.1,
        None => {
            let p = piede(id);
            t.push((id, p));
            p
        }
    };
    let v = v.max(0.0);
    match p {
        Some(p) => (c * v / p).min(c.max((c * SPRINT).min(28.0))),
        None => (c * v / SOLITA).min(c * 1.15),
    }
}

/// Quanto più in fretta del solito possono andare le gambe.
const SPRINT: f64 = 1.6;
