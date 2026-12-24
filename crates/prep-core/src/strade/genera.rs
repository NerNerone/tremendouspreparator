//! Una tratta di strada dalle sue fonti: pezzi, limiti, segnali, case, negozi, terreno, riva,
//! colori e quote. Si lavora con 600 m in più dai due capi e poi si taglia: ai tagli non cambia
//! niente. Tutto in metri dalla partenza; di lato, d > 0 = a sinistra di chi viaggia.

use super::mvt::{Cosa, Tessera};
use super::nomi::{da_buttare, grande, negozio, sigla, taglia, terra};
use super::piano::{lat, lon, Percorso, Z};
use super::pianta::Pianta;
use super::{corse, tagli, tondo};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const BORDO: f64 = 600.0;
const PASSO: f64 = 60.0;
const PC: f64 = 20.0;
const QP: f64 = 50.0;
const NB: usize = 32;
const LONTANO: f64 = 1000.0;

/// Una strada che si stacca a un incrocio.
#[derive(Debug, Clone, Default)]
pub struct Ramo {
    pub verso: f64,
    pub classe: String,
    pub uso: String,
    pub chiusa: bool,
}

/// Un lato della rete stradale (Valhalla), coi metri sulla nostra linea.
#[derive(Debug, Clone, Default)]
pub struct Lato {
    pub da: f64,
    pub a: f64,
    pub nomi: Vec<String>,
    pub limite: u32,
    pub corsie: u32,
    pub classe: String,
    pub uso: String,
    pub galleria: bool,
    pub ponte: bool,
    pub rotonda: bool,
    pub pedaggio: bool,
    pub semaforo: bool,
    /// si va in tutti e due i sensi
    pub doppio: bool,
    pub verso: f64,
    /// quanto è abitata la zona (0-15)
    pub densa: u32,
    pub casello: bool,
    pub rami: Vec<Ramo>,
}

/// Quello che si aggiunge alla mappa, se c'è.
#[derive(Default)]
pub struct Fonti<'a> {
    pub colore: Option<&'a dyn Fn([f64; 2]) -> Option<[u8; 3]>>,
    pub quota: Option<&'a dyn Fn([f64; 2]) -> f64>,
    pub terra: Option<&'a dyn Fn([f64; 2]) -> &'static str>,
    pub pianta: Option<&'a Pianta>,
    pub velox: &'a [[f64; 2]],
}

/// Una tratta fatta, nel formato del file.
#[derive(Debug, Clone, Default)]
pub struct Parte {
    pub linea: Vec<[f64; 2]>,
    pub pezzi: Vec<Value>,
    pub segnali: Vec<Value>,
    pub incroci: Vec<[i64; 3]>,
    pub rotonde: Vec<Value>,
    pub lati: Vec<Value>,
    pub palazzi: Vec<[i64; 4]>,
    pub alti: Vec<i64>,
    pub fondo: Vec<FondoTratto>,
    pub tinte: Vec<String>,
    pub costa: Vec<Costa>,
    pub acque: Vec<Quadri>,
    pub orizzonte: Vec<i64>,
    pub quota: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FondoTratto {
    pub da: i64,
    pub a: i64,
    pub sx: bool,
    pub k: String,
    pub c: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Costa {
    pub sx: bool,
    pub lago: bool,
    pub da: i64,
    pub m: Vec<i64>,
    pub b: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quadri {
    pub p: i64,
    pub b: Vec<(i64, i64, String)>,
}

/// Un poligono in metri col suo riquadro.
struct Area {
    f: Cosa,
    b: [f64; 4],
    k: &'static str,
}

impl Area {
    fn new(f: Cosa, k: &'static str) -> Rc<Area> {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for [x, y] in f.g.iter().flatten() {
            b = [b[0].min(*x), b[1].min(*y), b[2].max(*x), b[3].max(*y)];
        }
        Rc::new(Area { f, b, k })
    }

    fn dentro(&self, [x, y]: [f64; 2]) -> bool {
        let b = self.b;
        if x < b[0] || y < b[1] || x > b[2] || y > b[3] {
            return false;
        }
        let mut o = false;
        for r in &self.f.g {
            for w in r.windows(2) {
                let ([ax, ay], [bx, by]) = (w[0], w[1]);
                if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                    o = !o;
                }
            }
        }
        o
    }

    /// Un lago vero (o il mare chiamato lago), non un fiume né una pozza.
    fn lago(&self) -> bool {
        if self.f.class == "river" || self.f.intermittente {
            return false;
        }
        let (w, h) = (self.b[2] - self.b[0], self.b[3] - self.b[1]);
        let a = self.f.g.iter().map(|r| area(r)).sum::<f64>().abs();
        w.min(h) > 350.0 && a > 2e5 && a / (w * h) > 0.2
    }
}

fn area(r: &[[f64; 2]]) -> f64 {
    -r.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum::<f64>()
}

fn luce(c: &[f64; 3]) -> f64 {
    c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1
}

/// I colori che riassumono una zona, dal più diffuso.
fn medie(p: &[[f64; 3]], n: usize) -> Vec<[f64; 3]> {
    let mut p = p.to_vec();
    p.sort_by(|a, b| luce(a).total_cmp(&luce(b)));
    let n = n.min(p.len());
    let mut c: Vec<[f64; 3]> =
        (0..n).map(|i| p[((i as f64 + 0.5) * p.len() as f64 / n as f64).floor() as usize]).collect();
    let mut q = vec![];
    for _ in 0..8 {
        q = vec![[0.0; 4]; n];
        for v in &p {
            let (mut b, mut bd) = (0, 1e9);
            for (i, c) in c.iter().enumerate() {
                let d = (0..3).map(|j| (c[j] - v[j]).powi(2)).sum::<f64>();
                if d < bd {
                    (bd, b) = (d, i);
                }
            }
            for j in 0..3 {
                q[b][j] += v[j];
            }
            q[b][3] += 1.0;
        }
        for (c, q) in c.iter_mut().zip(&q) {
            if q[3] > 0.0 {
                *c = [q[0] / q[3], q[1] / q[3], q[2] / q[3]];
            }
        }
    }
    let mut o: Vec<_> = c.into_iter().zip(q.iter().map(|q| q[3])).filter(|o| o.1 > 0.0).collect();
    o.sort_by(|a, b| b.1.total_cmp(&a.1));
    o.into_iter().map(|o| o.0).collect()
}

/// La linea della tratta, con quello che serve a sapere dove cade un punto.
struct Linea {
    l: Vec<[f64; 2]>,
    q: Vec<f64>,
    g: HashMap<(i64, i64), Vec<usize>>,
}

const C: f64 = 100.0;

fn cella([x, y]: [f64; 2]) -> (i64, i64) {
    ((x / C).floor() as i64, (y / C).floor() as i64)
}

impl Linea {
    fn new((l, q): (Vec<[f64; 2]>, Vec<f64>)) -> Linea {
        let mut g: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for i in 1..l.len() {
            let n = ((q[i] - q[i - 1]) / 40.0).ceil().max(1.0);
            let mut v = HashSet::new();
            for k in 0..=n as usize {
                v.insert(cella([0, 1].map(|j| l[i - 1][j] + (l[i][j] - l[i - 1][j]) * k as f64 / n)));
            }
            for c in v {
                g.entry(c).or_default().push(i);
            }
        }
        Linea { l, q, g }
    }

    /// Punto più vicino della strada: (metri, distanza di lato).
    fn vicino(&self, [x, y]: [f64; 2], max: f64) -> Option<(f64, f64)> {
        let (mut b, mut bd) = (None, max);
        let g = (max / C).ceil() as i64;
        let (cx, cy) = cella([x, y]);
        for ax in -g..=g {
            for ay in -g..=g {
                for &i in self.g.get(&(cx + ax, cy + ay)).into_iter().flatten() {
                    let ([ux, uy], [wx, wy]) = (self.l[i - 1], self.l[i]);
                    let (vx, vy) = (wx - ux, wy - uy);
                    let l = vx * vx + vy * vy;
                    if l == 0.0 {
                        continue;
                    }
                    let t = (((x - ux) * vx + (y - uy) * vy) / l).clamp(0.0, 1.0);
                    let (e, f) = (x - ux - vx * t, y - uy - vy * t);
                    let d = e.hypot(f);
                    if d < bd {
                        bd = d;
                        b = Some((self.q[i - 1] + l.sqrt() * t, if vx * f - vy * e > 0.0 { d } else { -d }));
                    }
                }
            }
        }
        b
    }

    /// Posto e direzione a `s` metri.
    fn punto(&self, s: f64) -> [f64; 4] {
        let l = self.q.partition_point(|q| *q < s).clamp(1, self.q.len() - 1);
        let d = self.q[l] - self.q[l - 1];
        let q = if d == 0.0 { 1.0 } else { d };
        let t = (s - self.q[l - 1]) / q;
        let (dx, dy) = ((self.l[l][0] - self.l[l - 1][0]) / q, (self.l[l][1] - self.l[l - 1][1]) / q);
        [self.l[l - 1][0] + dx * q * t, self.l[l - 1][1] + dy * q * t, dx, dy]
    }

    /// Dove una linea della mappa taglia la strada.
    fn incontri(&self, f: &Cosa, mut fa: impl FnMut(f64)) {
        'r: for r in &f.g {
            for w in r.windows(2) {
                let ([a, b], [c, d]) = (w[0], w[1]);
                let max = (c - a).hypot(d - b) / 2.0 + 2.0;
                // un tratto lunghissimo (tessera rotta) non fa cercare in mezza Italia
                if max > 5000.0 {
                    continue;
                }
                let Some(q) = self.vicino([(a + c) / 2.0, (b + d) / 2.0], max) else { continue };
                let k = self.q.partition_point(|v| *v < q.0).max(1);
                for j in k.saturating_sub(2).max(1)..=(k + 2).min(self.l.len() - 1) {
                    let ([e, g], [h, l]) = (self.l[j - 1], self.l[j]);
                    let dd = (c - a) * (l - g) - (d - b) * (h - e);
                    if dd.abs() < 1e-6 {
                        continue;
                    }
                    let t = ((e - a) * (l - g) - (g - b) * (h - e)) / dd;
                    let u = ((e - a) * (d - b) - (g - b) * (c - a)) / dd;
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                        fa(self.q[j - 1] + (self.q[j] - self.q[j - 1]) * u);
                        continue 'r;
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Pezzo {
    da: f64,
    a: f64,
    t: &'static str,
    c: u32,
    n: String,
    sigla: String,
    lim: u32,
    lim_ded: bool,
    c_ded: bool,
    uno: bool,
    urb: bool,
    gal: bool,
    ponte: bool,
    rot: bool,
    ped: bool,
    sem: bool,
    casello: bool,
}

impl Pezzo {
    fn veloce(&self) -> bool {
        matches!(self.t, "autostrada" | "superstrada" | "rampa")
    }

    fn json(&self, da: i64, a: i64) -> Value {
        let mut o = Map::new();
        o.insert("da".into(), da.into());
        o.insert("a".into(), a.into());
        o.insert("t".into(), self.t.into());
        o.insert("c".into(), self.c.into());
        o.insert("lim".into(), self.lim.into());
        for (k, v) in [
            ("uno", self.uno),
            ("urb", self.urb),
            ("gal", self.gal),
            ("ponte", self.ponte),
            ("rot", self.rot),
            ("ped", self.ped),
        ] {
            if v {
                o.insert(k.into(), 1.into());
            }
        }
        for (k, v) in [("lim_v", self.lim_ded), ("c_v", self.c_ded)] {
            if v {
                o.insert(k.into(), 0.into());
            }
        }
        for (k, v) in [("n", &self.n), ("sigla", &self.sigla)] {
            if !v.is_empty() {
                o.insert(k.into(), v.as_str().into());
            }
        }
        o.into()
    }

    /// Lo stesso tipo di strada, a parte i metri e quello che sta in fondo.
    fn uguale(&self, b: &Pezzo) -> bool {
        let f = |p: &Pezzo| Pezzo { da: 0.0, a: 0.0, sem: false, casello: false, ..p.clone() };
        f(self) == f(b)
    }
}

struct Cartello {
    s: i64,
    k: &'static str,
    o: Map<String, Value>,
}

/// Un lato della riva: dove comincia la sabbia (`b`) e dove l'acqua (`m`), ogni 20 m.
struct Riva {
    m: Vec<f64>,
    b: Vec<f64>,
    t: Vec<u8>,
}

fn mediana(v: &[f64]) -> Vec<f64> {
    let n = v.len();
    (0..n)
        .map(|i| {
            let mut w =
                [v[i.saturating_sub(2)], v[i.saturating_sub(1)], v[i], v[(i + 1).min(n - 1)], v[(i + 2).min(n - 1)]];
            w.sort_by(f64::total_cmp);
            w[2]
        })
        .collect()
}

/// Il quadro vero: tutto quello che c'è in una tratta, prima di tagliarla.
struct Lavoro<'a> {
    ss: &'a Percorso,
    li: Linea,
    m: f64,
    /// aree della mappa, in ordine: acqua, uso, terreno
    pol: Vec<Rc<Area>>,
    griglia: HashMap<(i64, i64), Vec<usize>>,
    np: usize,
    densi: [Vec<u32>; 2],
}

const CP: f64 = 500.0;

impl Lavoro<'_> {
    /// Il punto a `d` metri dal bordo a metà del passo `i`, dal lato `g` (1 sinistra, -1 destra).
    fn lato(&self, i: usize, g: f64, d: f64) -> [f64; 2] {
        self.accanto(((i as f64 + 0.5) * PASSO).min(self.m), g, d)
    }

    fn accanto(&self, s: f64, g: f64, d: f64) -> [f64; 2] {
        let [x, y, ux, uy] = self.li.punto(s.min(self.m));
        [x - uy * g * d, y + ux * g * d]
    }

    fn cosa(&self, p: [f64; 2]) -> &'static str {
        let c = ((p[0] / CP).floor() as i64, (p[1] / CP).floor() as i64);
        let v = self.griglia.get(&c).into_iter().flatten();
        v.map(|i| &self.pol[*i]).find(|a| a.dentro(p)).map_or("", |a| a.k)
    }

    fn citta(&self, s: f64, fondo: &[FondoTratto]) -> bool {
        let i = ((s / PASSO).floor() as usize).min(self.np - 1);
        let v = i.saturating_sub(1)..=(i + 1).min(self.np - 1);
        v.map(|k| self.densi[0][k] + self.densi[1][k]).sum::<u32>() >= 5
            || fondo.iter().any(|f| f.da as f64 <= s && f.a as f64 > s && f.k == "negozi")
    }

    /// La riva vera: per ogni lato, ogni 20 m, dove finisce la terra, dove comincia la sabbia e
    /// dove l'acqua.
    fn riva(&self, g: f64, acq: &[Rc<Area>], sab: &[Rc<Area>]) -> Riva {
        let nc = (self.m / PC).ceil() as usize + 1;
        let (mut m, mut b) = (vec![LONTANO; nc], vec![LONTANO; nc]);
        if acq.is_empty() {
            return Riva { m, b, t: vec![] };
        }
        let dentro = |l: &[&Rc<Area>], p| l.iter().any(|a| a.dentro(p));
        let sabbia: Vec<&Rc<Area>> = sab.iter().collect();
        for i in 0..nc {
            let s = i as f64 * PC;
            let [x, y, ..] = self.li.punto(s.min(self.m));
            let vic: Vec<&Rc<Area>> = acq
                .iter()
                .filter(|a| {
                    let b = a.b;
                    x > b[0] - 310.0 && x < b[2] + 310.0 && y > b[1] - 310.0 && y < b[3] + 310.0
                })
                .collect();
            if vic.is_empty() {
                continue;
            }
            let q = |d: f64| self.accanto(s, g, d);
            if let Some(d) = (1..=50).map(|k| k as f64 * 6.0).find(|d| dentro(&vic, q(*d))) {
                let (mut a, mut z) = (d - 6.0, d);
                for _ in 0..3 {
                    let c = (a + z) / 2.0;
                    if dentro(&vic, q(c)) {
                        z = c
                    } else {
                        a = c
                    }
                }
                m[i] = z;
                let mut d = z - 2.0;
                while d > 4.0 && dentro(&sabbia, q(d)) {
                    d -= 2.0;
                }
                b[i] = if z - d < 5.0 { z } else { d };
            }
        }
        // un punto solo che salta è un difetto del disegno della mappa, non della costa
        let t = (0..nc)
            .map(|i| {
                if m[i] >= LONTANO {
                    return 0;
                }
                let p = self.accanto(i as f64 * PC, g, m[i] + 1.0);
                if acq.iter().any(|a| a.k == "mare" && a.dentro(p)) {
                    1
                } else {
                    2
                }
            })
            .collect();
        let m = mediana(&m);
        let b = mediana(&b).into_iter().zip(&m).map(|(b, m)| b.min(*m)).collect();
        Riva { m, b, t }
    }

    /// La forma vera di acqua e spiaggia attorno alla strada, a celle di `p` metri: 1 mare,
    /// 2 sabbia, 3 acqua dolce.
    fn quadri(&self, p: f64, largo: f64, c0: f64, c1: f64, strati: &[(Rc<Area>, u8)]) -> Option<Quadri> {
        let l = NB as f64 * p;
        let (mut bl, mut visti) = (vec![], HashSet::new());
        let mut q = c0;
        while q <= c1 {
            let [x, y, ..] = self.li.punto(q);
            for i in ((x - largo) / l).floor() as i64..=((x + largo) / l).floor() as i64 {
                for j in ((y - largo) / l).floor() as i64..=((y + largo) / l).floor() as i64 {
                    if visti.insert((i, j)) {
                        bl.push((i, j));
                    }
                }
            }
            q += l / 4.0;
        }
        let mut o: Vec<(i64, i64, Vec<u8>)> = vec![];
        let (mut fatti, mut t) = (HashSet::new(), vec![]);
        for (i, j) in bl {
            let (x, y) = (i as f64 * l, (j + 1) as f64 * l);
            let mut g = vec![0u8; NB * NB];
            let mut n = 0;
            for (a, c) in strati {
                let b = a.b;
                if b[0] > x + l || b[2] < x || b[1] > y || b[3] < y - l {
                    continue;
                }
                for r in 0..NB {
                    tagli(&a.f.g, y - (r as f64 + 0.5) * p, &mut t);
                    for w in t.as_chunks::<2>().0 {
                        let i = ((w[0] - x) / p - 0.5).ceil().max(0.0);
                        let e = ((w[1] - x) / p - 0.5).floor().min(NB as f64 - 1.0);
                        if e < i {
                            continue;
                        }
                        for v in &mut g[r * NB + i as usize..=r * NB + e as usize] {
                            if *c != 2 || *v == 0 {
                                *v = *c;
                                n += 1;
                            }
                        }
                    }
                }
            }
            if n > 0 {
                fatti.insert((i, j));
                o.push((i, j, g));
            }
        }
        // attorno all'acqua si dice anche dov'è terra
        for k in 0..o.len() {
            for (a, b) in (-1..2).flat_map(|a| (-1..2).map(move |b| (a, b))) {
                let k = (o[k].0 + a, o[k].1 + b);
                if visti.contains(&k) && fatti.insert(k) {
                    o.push((k.0, k.1, vec![0; NB * NB]));
                }
            }
        }
        (!o.is_empty()).then(|| Quadri { p: p as i64, b: o.into_iter().map(|(i, j, g)| (i, j, corse(&g))).collect() })
    }
}

/// Il tipo di strada e le sue scritte.
fn pezzi_di(e: &[Lato], e0: f64, e1: f64, m: f64) -> Vec<Pezzo> {
    let mut pz = vec![];
    for l in e {
        let (da, a) = ((l.da - e0).max(0.0), (l.a - e0).min(m));
        if a - da < 0.5 {
            continue;
        }
        let sg = l.nomi.iter().map(|x| x.split_whitespace().collect::<String>());
        // «EXSS554» era la SS554, «A12-SVIN» è la A12
        let sg = sg.map(|x| x.strip_prefix("EX").map_or(x.clone(), String::from));
        let sg = sg.into_iter().find(|x| sigla(x, false) && !x.starts_with('E')).unwrap_or_default();
        let sg = sg.split('-').next().unwrap_or_default().to_string();
        let nome = l.nomi.iter().find(|x| {
            let b = x.to_lowercase();
            !sigla(x, true)
                && !["strada statale", "strada provinciale", "strada regionale"].iter().any(|p| b.starts_with(p))
        });
        let uno = !l.doppio && !l.rotonda;
        let t = match l.classe.as_str() {
            _ if l.uso == "ramp" || l.uso == "turn_channel" => "rampa",
            "motorway" => "autostrada",
            "trunk" if uno => "superstrada",
            "trunk" | "primary" => "statale",
            _ if sg.starts_with("SS") => "statale",
            "secondary" => "provinciale",
            _ if sg.starts_with("SP") || sg.starts_with("SR") => "provinciale",
            "tertiary" => "locale",
            _ => "via",
        };
        let lim = if (5..=150).contains(&l.limite) { l.limite } else { 0 };
        let mut c = l.corsie.clamp(1, 8);
        if l.corsie == 0 && uno && matches!(t, "autostrada" | "superstrada") {
            c = 2;
        }
        pz.push(Pezzo {
            da,
            a,
            t,
            c,
            n: taglia(nome.map_or("", |n| n)),
            sigla: sg.chars().take(8).collect(),
            lim,
            lim_ded: lim == 0,
            c_ded: l.corsie == 0,
            uno,
            urb: false,
            gal: l.galleria,
            ponte: l.ponte,
            rot: l.rotonda,
            ped: l.pedaggio,
            sem: l.semaforo && l.a < e1,
            casello: l.casello,
        });
    }
    if pz.is_empty() {
        // senza lati la strada resta: una via qualunque
        let via = Lato { a: e1, da: e0, doppio: true, ..Default::default() };
        return pezzi_di(&[via], e0, e1, m);
    }
    pz[0].da = 0.0;
    let u = pz.len() - 1;
    pz[u].a = m;
    pz
}

/// Una tessera con zoom, colonna e riga.
type Presa = ((u32, u32, u32), Rc<Tessera>);

/// Genera la tratta da `s0` a `s1`. `e` = i lati di Valhalla attorno, `tess` = le tessere prese.
#[allow(clippy::too_many_lines)]
pub fn genera(ss: &Percorso, (s0, s1): (f64, f64), e: &[Lato], tess: &[Presa], partenza: &str, op: &Fonti) -> Parte {
    let (e0, e1) = ((s0 - BORDO).max(0.0), (s1 + BORDO).min(ss.m));
    let li = Linea::new(ss.fetta(e0, e1));
    let m = li.q[li.q.len() - 1];

    // tutto il contenuto delle tessere in metri: prima le più dettagliate
    let mut st: HashMap<&str, Vec<Cosa>> = HashMap::new();
    let mut ord: Vec<_> = tess.iter().collect();
    ord.sort_by_key(|t| std::cmp::Reverse(t.0 .0));
    for ((z, x0, y0), t) in ord {
        let q = 2f64.powi(Z as i32 - *z as i32);
        let punto = |[x, y]: &[f64; 2]| ss.p.xy([lat((*y0 as f64 + y) * q), lon((*x0 as f64 + x) * q)]);
        for (n, v) in t.iter() {
            st.entry(n.as_str()).or_default().extend(v.iter().map(|f| Cosa {
                g: f.g.iter().map(|r| r.iter().map(punto).collect()).collect(),
                class: f.class.clone(),
                subclass: f.subclass.clone(),
                brunnel: f.brunnel.clone(),
                nome: f.nome.clone(),
                ..*f
            }));
        }
    }
    let mut strato = |n: &str| st.remove(n).unwrap_or_default();

    // ---- terreno: che cosa c'è attorno
    let mut pol = vec![];
    for f in strato("water").into_iter().filter(|f| f.t == 3) {
        let k = if f.class == "ocean" { "mare" } else { "acqua" };
        pol.push(Area::new(f, k));
    }
    for f in strato("landuse").into_iter().filter(|f| f.t == 3) {
        let k = terra(&f.class);
        pol.push(Area::new(f, k));
    }
    for f in strato("landcover").into_iter().filter(|f| f.t == 3) {
        let k = [terra(&f.subclass), terra(&f.class)].into_iter().find(|k| !k.is_empty()).unwrap_or("");
        pol.push(Area::new(f, k));
    }
    pol.retain(|a| !a.k.is_empty() && a.b[0] <= a.b[2] && (a.b[2] - a.b[0]).max(a.b[3] - a.b[1]) < 1e6);
    let mut griglia: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (n, a) in pol.iter().enumerate() {
        let c = a.b.map(|v| (v / CP).floor() as i64);
        for i in c[0]..=c[2] {
            for j in c[1]..=c[3] {
                griglia.entry((i, j)).or_default().push(n);
            }
        }
    }
    let np = (m / PASSO).ceil().max(1.0) as usize;
    let mut w = Lavoro { ss, li, m, pol, griglia, np, densi: [vec![0; np + 1], vec![0; np + 1]] };

    // ---- palazzi: solo la prima fila
    struct Fila {
        s0: f64,
        s1: f64,
        d: f64,
        sx: bool,
        h: f64,
    }
    let mut cas = vec![];
    for f in strato("building") {
        for r in f.g.iter().filter(|r| r.len() >= 4 && area(r) > 0.0) {
            if w.li.vicino(r[0], 90.0).is_none() {
                continue;
            }
            let (mut a, mut b, mut d, mut sx) = (1e9f64, -1e9f64, 1e9f64, false);
            for q in r.iter().filter_map(|p| w.li.vicino(*p, 120.0)) {
                (a, b) = (a.min(q.0), b.max(q.0));
                if q.1.abs() < d {
                    (d, sx) = (q.1.abs(), q.1 > 0.0);
                }
            }
            if d > 70.0 || b - a > 220.0 {
                continue;
            }
            if let Some(n) = w.densi[usize::from(!sx)].get_mut(((a + b) / 2.0 / PASSO).floor() as usize) {
                *n += 1;
            }
            if d <= 45.0 {
                let h = if f.alto == 5.0 { 0.0 } else { f.alto };
                cas.push(Fila { s0: a, s1: b.max(a + 5.0), d: d.max(3.0), sx, h });
            }
        }
    }
    let mut pal: Vec<([i64; 3], i64)> = vec![];
    for l in [true, false] {
        let mut v: Vec<&Fila> = cas.iter().filter(|c| c.sx == l).collect();
        v.sort_by(|a, b| a.d.total_cmp(&b.d));
        let mut occ = vec![false; (m / 4.0).ceil() as usize + 2];
        for c in v {
            let (i, j) = ((c.s0 / 4.0).floor() as usize, (c.s1 / 4.0).floor() as usize);
            let lib = (i..=j).filter(|k| !occ.get(*k).copied().unwrap_or(false)).count();
            if (lib as f64) / ((j - i + 1) as f64) < 0.6 {
                continue;
            }
            (i..=j).for_each(|k| {
                if let Some(o) = occ.get_mut(k) {
                    *o = true;
                }
            });
            let d = if l { c.d } else { -c.d };
            pal.push(([tondo((c.s0 + c.s1) / 2.0), tondo(d), tondo(c.s1 - c.s0).max(5)], tondo(c.h)));
        }
    }
    pal.sort_by_key(|p| p.0[0]);

    // ---- riva e acqua
    let acq: Vec<Rc<Area>> = w.pol.iter().filter(|a| a.k == "mare" || a.k == "acqua" && a.lago()).cloned().collect();
    let sab: Vec<Rc<Area>> = w.pol.iter().filter(|a| a.k == "spiaggia").cloned().collect();
    let rive = [1.0, -1.0].map(|g| w.riva(g, &acq, &sab));
    let mut costa = vec![];
    for (li, r) in rive.iter().enumerate() {
        let mut i = 0;
        while i < r.m.len() {
            let n = r.m[i..].iter().take_while(|v| **v < LONTANO).count();
            if n > 2 {
                let lago = r.t[i..i + n].iter().filter(|t| **t == 2).count() * 2 > n;
                let v = |v: &[f64]| v[i..i + n].iter().map(|v| tondo(*v)).collect();
                costa.push(Costa { sx: li == 0, lago, da: i as i64 * PC as i64, m: v(&r.m), b: v(&r.b) });
            }
            i += n.max(1);
        }
    }
    let (c0, c1) = (s0 - e0, s1 - e0);
    let strati: Vec<(Rc<Area>, u8)> = [("mare", 1), ("acqua", 3), ("spiaggia", 2)]
        .iter()
        .flat_map(|(k, c)| w.pol.iter().filter(move |a| a.k == *k).map(move |a| (a.clone(), *c)))
        .collect();
    let mut acque: Vec<Quadri> = w.quadri(8.0, 330.0, c0, c1, &strati).into_iter().collect();
    if let Some(p) = op.pianta.filter(|_| !acq.is_empty()) {
        let strati: Vec<(Rc<Area>, u8)> = p
            .acque(ss)
            .into_iter()
            .map(|(f, mare)| (Area::new(f, ""), if mare { 1 } else { 3 }))
            .filter(|(a, c)| *c == 1 || a.lago())
            .collect();
        acque.extend(w.quadri(32.0, 1500.0, c0, c1, &strati));
    }

    let fondo = fondi(&w, &rive, op);
    let (fondo, tinte) = colori(&w, fondo, op);

    // ---- l'orizzonte vero: ogni 2 km, 36 direzioni, decimi di grado
    let mut orizzonte = vec![];
    if let Some(quota) = op.quota {
        let mut s = s0;
        while s < s1 {
            let [a, b, ..] = w.li.punto(s - e0);
            let z0 = quota(ss.p.geo([a, b])) + 2.0;
            for i in 0..36 {
                let (u, v) = (f64::from(i * 10)).to_radians().sin_cos();
                let (mut alto, mut d) = (0f64, 1500.0);
                while d < 28_000.0 {
                    let z = quota(ss.p.geo([a + u * d, b + v * d]));
                    if z > 0.0 {
                        alto = alto.max((z - z0 - d * d / 14.7e6) / d);
                    }
                    d *= 1.06;
                }
                orizzonte.push(tondo(alto.atan().to_degrees() * 10.0));
            }
            s += 2000.0;
        }
    }

    // ---- in città o fuori, e i limiti che mancano
    let mut pezzi: Vec<Pezzo> = vec![];
    for p in pezzi_di(e, e0, e1, m) {
        let n = if p.veloce() { 1 } else { tondo((p.a - p.da) / 250.0).max(1) };
        for i in 0..n {
            let mut o = p.clone();
            o.da = p.da + (p.a - p.da) * i as f64 / n as f64;
            o.a = p.da + (p.a - p.da) * (i + 1) as f64 / n as f64;
            if i < n - 1 {
                (o.casello, o.sem) = (false, false);
            }
            o.urb = !p.veloce() && !p.gal && p.lim <= 60 && w.citta((o.da + o.a) / 2.0, &fondo);
            pezzi.push(o);
        }
    }
    // un buco breve fra due tratti di paese è ancora paese
    let mut i = 0;
    while i < pezzi.len() {
        let n = pezzi[i..].iter().take_while(|p| !p.urb && !p.veloce() && !p.gal && p.lim <= 60).count();
        if n > 0 && i > 0 && i + n < pezzi.len() && pezzi[i + n - 1].a - pezzi[i].da < 400.0 {
            let tutti = pezzi[i - 1].urb && pezzi[i + n].urb;
            pezzi[i..i + n].iter_mut().for_each(|p| p.urb = tutti);
        }
        i += n.max(1);
    }
    for p in pezzi.iter_mut().filter(|p| p.lim == 0) {
        p.lim = match p.t {
            "superstrada" if p.uno => 110,
            "superstrada" => 90,
            _ if p.urb => 50,
            "autostrada" => 130,
            "via" => 50,
            "rampa" => 60,
            _ => 90,
        };
    }
    credibili(&w.li, &mut pezzi);
    let pezzo = |s: f64| pezzi.iter().find(|p| s <= p.a);

    // ---- segnali
    let mut sgn: Vec<Cartello> = vec![];
    fn metti(v: &mut Vec<Cartello>, s: f64, k: &'static str, o: Value) {
        let o = if let Value::Object(o) = o { o } else { Map::new() };
        v.push(Cartello { s: tondo(s), k, o });
    }
    let mut lim = 0;
    for p in &pezzi {
        if p.lim != lim {
            let o = if p.lim_ded { json!({"v": p.lim, "ded": 1}) } else { json!({"v": p.lim}) };
            metti(&mut sgn, p.da, "limite", o);
            lim = p.lim;
        }
        if p.sem {
            metti(&mut sgn, p.a, "semaforo", Value::Null);
        }
        if p.casello {
            metti(&mut sgn, p.a, "casello", Value::Null);
        }
    }
    for q in &ss.man {
        let s = q.s - e0;
        if s < 0.0 || s > m {
            continue;
        }
        let g = &q.j["sign"];
        let testi = |k: &str| -> Vec<String> {
            let v = g[k].as_array().into_iter().flatten();
            v.filter_map(|x| x["text"].as_str()).map(taglia).collect()
        };
        let verso = testi("exit_toward_elements");
        let uscita = !verso.is_empty();
        let dir: Vec<String> = verso.into_iter().chain(testi("guide_toward_elements")).take(3).collect();
        let num = testi("exit_number_elements").into_iter().next();
        if num.is_some() || uscita {
            let mut o = json!({"dir": dir});
            if let Some(n) = num {
                o["num"] = n.into();
            }
            if let Some(n) = testi("exit_name_elements").into_iter().next() {
                o["n"] = n.into();
            }
            metti(&mut sgn, (s - 60.0).max(0.0), "uscita", o);
        } else if !dir.is_empty() {
            metti(&mut sgn, (s - 80.0).max(0.0), "direzioni", json!({"dir": dir}));
        }
    }
    let gia = |v: &[Cartello], k: &str, s: f64, d: f64| v.iter().any(|q| q.k == k && (q.s as f64 - s).abs() < d);
    let in_gal = |s: f64| pezzi.iter().any(|p| p.gal && s >= p.da && s <= p.a);
    for f in strato("waterway").iter().filter(|f| !f.nome.is_empty() && f.brunnel != "tunnel") {
        w.li.incontri(f, |s| {
            if !gia(&sgn, "fiume", s, 250.0) && !in_gal(s) {
                metti(&mut sgn, s, "fiume", json!({"n": taglia(&f.nome)}));
            }
        });
    }
    for f in strato("transportation").iter().filter(|f| f.class.contains("rail") && f.brunnel != "tunnel") {
        w.li.incontri(f, |s| {
            if !gia(&sgn, "ferrovia", s, 120.0) && !in_gal(s) {
                let o = if f.brunnel == "bridge" { json!({"sopra": 1}) } else { Value::Null };
                metti(&mut sgn, s, "ferrovia", o);
            }
        });
    }

    // ---- le strade che si staccano o attraversano: metro, direzione (gradi da nord), larghezza
    let mut incroci = vec![];
    for l in e {
        let s = l.a - e0;
        let Some(p) = pezzi.iter().find(|p| s <= p.a + 0.5) else { continue };
        if p.gal || p.ponte || matches!(p.t, "autostrada" | "superstrada") || s < 15.0 || s > m - 15.0 {
            continue;
        }
        for r in l.rami.iter().filter(|r| !r.chiusa) {
            let uso = if r.uso.is_empty() { "road" } else { &r.uso };
            const USI: [&str; 8] =
                ["road", "ramp", "turn_channel", "living_street", "alley", "driveway", "service_road", "residential"];
            let g = (((r.verso - l.verso) % 180.0 + 270.0) % 180.0 - 90.0).abs();
            if !USI.contains(&uso) || g < 25.0 {
                continue;
            }
            let largo = match (uso, r.classe.as_str()) {
                ("driveway" | "alley", _) => 4,
                ("ramp", _) => 5,
                (_, "primary" | "trunk") => 9,
                (_, "secondary") => 8,
                (_, "tertiary") => 7,
                _ => 6,
            };
            incroci.push([tondo(s), tondo(r.verso), largo]);
        }
    }

    // le rotonde: centro e raggio dal giro che si percorre
    let mut rotonde = vec![];
    let mut i = 0;
    while i < pezzi.len() {
        let n = pezzi[i..].iter().take_while(|p| p.rot).count();
        if n > 0 {
            let (a, b) = (pezzi[i].da, pezzi[i + n - 1].a);
            let [p, q, r] = [a, (a + b) / 2.0, b].map(|s| w.li.punto(s));
            let d = 2.0 * (p[0] * (q[1] - r[1]) + q[0] * (r[1] - p[1]) + r[0] * (p[1] - q[1]));
            if b - a > 8.0 && d.abs() > 1.0 {
                let [u, v, z] = [p, q, r].map(|p| p[0] * p[0] + p[1] * p[1]);
                let x = (u * (q[1] - r[1]) + v * (r[1] - p[1]) + z * (p[1] - q[1])) / d;
                let y = (u * (r[0] - q[0]) + v * (p[0] - r[0]) + z * (q[0] - p[0])) / d;
                let raggio = (x - p[0]).hypot(y - p[1]);
                if raggio > 4.0 && raggio < 90.0 {
                    rotonde.push(([x, y, raggio], tondo(a), tondo(b)));
                }
            }
        }
        i += n.max(1);
    }

    // ---- negozi e posti
    let (mut lati, mut visti) = (vec![], HashSet::new());
    for f in strato("poi") {
        let Some(p) = f.g.first().and_then(|r| r.first()) else { continue };
        if da_buttare(&f.subclass) || da_buttare(&f.class) {
            continue;
        }
        let n = taglia(&f.nome);
        let primo = |f1: fn(&str) -> &'static str| {
            [f1(&f.subclass), f1(&f.class)].into_iter().find(|k| !k.is_empty()).unwrap_or("")
        };
        let gr = primo(grande);
        let k = match (gr, primo(negozio)) {
            ("", "") if f.class == "shop" => "negozio",
            ("", k) => k,
            (g, _) => g,
        };
        if k.is_empty() || k != "fermata" && n.is_empty() {
            continue;
        }
        let Some(q) = w.li.vicino(*p, if gr.is_empty() { 40.0 } else { 130.0 }) else { continue };
        let Some(p) = pezzo(q.0) else { continue };
        let interno = matches!(k, "scuola" | "universita" | "biblioteca" | "museo") && q.1.abs() > 40.0;
        if p.gal || gr.is_empty() && p.veloce() || interno || !visti.insert((k, n.clone(), tondo(q.0 / 60.0))) {
            continue;
        }
        let d = tondo(q.1);
        lati.push((tondo(q.0), if d == 0 { 1 } else { d }, k, if k == "fermata" { String::new() } else { n }));
    }
    lati.sort_by_key(|l| l.0);

    // ---- cartelli dei paesi: dove cominciano le case, col nome del posto più vicino
    struct Luogo {
        p: [f64; 2],
        n: String,
        r: f64,
        k: String,
    }
    let (mut luoghi, mut visti): (Vec<Luogo>, _) = (vec![], HashSet::new());
    for f in strato("place") {
        let r = match f.class.as_str() {
            "city" => 4000.0,
            "town" => 3000.0,
            "village" => 1800.0,
            "suburb" => 1200.0,
            "hamlet" => 900.0,
            _ => continue,
        };
        if let Some(p) = f.g.first().and_then(|r| r.first()).filter(|_| !f.nome.is_empty()) {
            if visti.insert(f.nome.clone()) {
                luoghi.push(Luogo { p: *p, n: f.nome, r, k: f.class });
            }
        }
    }
    // (il posto più vicino in proporzione a quanto è grande, entro `max`)
    let piu_vicino = |s: f64, max: f64| {
        let [x, y, ..] = w.li.punto(s);
        let v = luoghi.iter().map(|l| (l, (l.p[0] - x).hypot(l.p[1] - y) / l.r)).filter(|l| l.1 < max);
        v.min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let (mut u, mut ul, mut us) = (-1e9, String::new(), -1e9);
    for p in pezzi.iter().filter(|p| p.urb) {
        let nuovo = p.da - u > 400.0;
        if nuovo || p.da - us > 800.0 {
            if let Some((l, d)) = piu_vicino(p.da, 1.0) {
                if l.n != ul && (nuovo || d < 0.4 && matches!(l.k.as_str(), "town" | "village")) {
                    metti(&mut sgn, p.da, "localita", json!({"n": taglia(&l.n), "ded": 1}));
                    (ul, us) = (l.n.clone(), p.da);
                }
            }
        }
        u = p.a;
    }
    if s0 == 0.0 && !sgn.iter().any(|q| q.k == "localita" && q.s < 300) {
        metti(&mut sgn, 0.0, "localita", json!({"n": partenza, "ded": 1}));
    }

    // ---- autovelox: sulla strada o sul bordo destro; quello dell'altra carreggiata non è per chi
    // va di qua
    let mut velox: Vec<f64> = op
        .velox
        .iter()
        .map(|p| ss.p.xy(*p))
        .filter(|p| w.li.g.contains_key(&cella(*p)))
        .filter_map(|p| w.li.vicino(p, 14.0))
        .filter(|q| pezzo(q.0).is_some_and(|p| q.1 < if p.uno { 5.0 } else { 9.0 } && !p.rot))
        .map(|q| q.0)
        .filter(|s| *s > 30.0 && *s < m - 30.0)
        .collect();
    velox.sort_by(f64::total_cmp);
    let mut uv = -1e9;
    for s in velox {
        if s - uv > 200.0 {
            metti(&mut sgn, s, "autovelox", Value::Null);
            uv = s;
        }
    }
    sgn.sort_by_key(|q| q.s);

    // ---- unisce i pezzi uguali, poi taglia alla tratta e passa ai metri dall'inizio della strada
    let mut un: Vec<(i64, i64, &Pezzo)> = vec![];
    for p in &pezzi {
        let a = tondo(p.a);
        match un.last_mut() {
            Some(q) if q.2.uguale(p) => q.1 = a,
            Some(q) if a > q.1 => {
                let da = q.1;
                un.push((da, a, p));
            }
            None if a > 0 => un.push((0, a, p)),
            _ => {}
        }
    }
    let fine = s1 >= ss.m;
    let base = tondo(e0);
    let qui = |s: i64| s as f64 >= c0 && ((s as f64) < c1 || fine);
    let tra = |da: i64, a: i64| {
        let v = (tondo((da as f64).max(c0) + e0), tondo((a as f64).min(c1) + e0));
        (v.1 > v.0).then_some(v)
    };
    let mut quota = vec![];
    if ss.el.len() > 1 {
        // le quote di Valhalla sono ogni 50 dei suoi metri: si riportano sui nostri
        let n = ss.el.len() - 1;
        let mut s = s0;
        while s < s1 + if fine { QP } else { 0.0 } {
            let u = (s / ss.m).min(1.0) * n as f64;
            let i = (u.floor() as usize).min(n - 1);
            quota.push(tondo(ss.el[i] + (ss.el[i + 1] - ss.el[i]) * (u - i as f64)));
            s += QP;
        }
    }
    let costa = costa.into_iter().filter_map(|c| {
        let da = c.da as f64;
        let i = ((c0 - da) / PC).ceil().max(0.0) as usize;
        let j = (((if fine { m + PC } else { c1 } - da) / PC).ceil().max(0.0) as usize).min(c.m.len());
        (j > i).then(|| Costa {
            da: c.da + i as i64 * PC as i64 + base,
            m: c.m[i..j].to_vec(),
            b: c.b[i..j].to_vec(),
            ..c
        })
    });
    let pal: Vec<([i64; 3], i64)> = pal.into_iter().filter(|p| qui(p.0[0])).collect();
    Parte {
        linea: ss.fetta(s0, s1).0,
        pezzi: un.iter().filter_map(|(da, a, p)| tra(*da, *a).map(|(da, a)| p.json(da, a))).collect(),
        segnali: sgn
            .into_iter()
            .filter(|q| qui(q.s))
            .map(|q| {
                let mut o = Map::new();
                o.insert("s".into(), (q.s + base).into());
                o.insert("k".into(), q.k.into());
                o.extend(q.o);
                o.into()
            })
            .collect(),
        incroci: incroci.into_iter().filter(|q| qui(q[0])).map(|q| [q[0] + base, q[1], q[2]]).collect(),
        rotonde: rotonde
            .into_iter()
            .filter(|(_, a, b)| qui((a + b) / 2))
            .map(|(q, a, b)| {
                let [x, y, r] = q.map(|v| tondo(v * 10.0) as f64 / 10.0);
                json!([x, y, r, a + base, b + base])
            })
            .collect(),
        lati: lati
            .into_iter()
            .filter(|q| qui(q.0))
            .map(|(s, d, k, n)| {
                let mut o = json!({"s": s + base, "d": d, "k": k});
                if !n.is_empty() {
                    o["n"] = n.into();
                }
                o
            })
            .collect(),
        palazzi: pal
            .iter()
            .map(|([s, d, l], h)| {
                if *h > 0 {
                    return [s + base, *d, *l, 0];
                }
                // dove l'altezza non si sa: più alte vicino al centro di un posto grande
                let c = piu_vicino(*s as f64, 1e9);
                let q = (s * 7 + d.abs() * 3).rem_euclid(5);
                let piani = match c.as_ref().map_or(("", 1e9), |(l, d)| (l.k.as_str(), *d)) {
                    (_, d) if d > 1.6 => 1 + i64::from(q > 2),
                    ("city" | "suburb", _) => 3 + i64::from(q > 1) + i64::from(q > 3),
                    ("town", _) => 2 + i64::from(q > 1) + i64::from(q > 3),
                    _ => 2 + i64::from(q > 3),
                };
                [s + base, *d, *l, piani]
            })
            .collect(),
        alti: pal.iter().map(|p| p.1).collect(),
        fondo: fondo.into_iter().filter_map(|f| tra(f.da, f.a).map(|(da, a)| FondoTratto { da, a, ..f })).collect(),
        tinte: tinte
            .iter()
            .map(|c| {
                let [r, g, b] = c.map(|v| tondo(v).clamp(0, 255));
                format!("#{r:02x}{g:02x}{b:02x}")
            })
            .collect(),
        costa: costa.collect(),
        acque,
        orizzonte,
        quota,
    }
}

/// Un limite dedotto (non scritto nella mappa) dev'essere credibile: né 90 per duecento metri fra
/// due tratti di paese, né 90 fra i tornanti.
fn credibili(li: &Linea, pezzi: &mut [Pezzo]) {
    let libero = |p: &Pezzo| p.lim_ded && !p.urb && !p.veloce();
    // quanto gira la strada: radianti per chilometro
    let giro = |a: f64, b: f64| {
        let (mut g, mut prima, mut s) = (0.0, None, a);
        while s < b {
            let [_, _, x, y] = li.punto(s);
            let k = y.atan2(x);
            if let Some(h) = prima {
                let d: f64 = k - h;
                g += d.sin().atan2(d.cos()).abs();
            }
            prima = Some(k);
            s += 25.0;
        }
        g / ((b - a) / 1000.0).max(0.2)
    };
    let mut i = 0;
    while i < pezzi.len() {
        let n = pezzi[i..].iter().take_while(|p| libero(p)).count();
        if n == 0 {
            i += 1;
            continue;
        }
        let (a, b) = (pezzi[i].da, pezzi[i + n - 1].a);
        let lento = |p: Option<&Pezzo>| p.is_none_or(|p| p.lim <= 60);
        let stretto = b - a < 700.0 && lento(i.checked_sub(1).map(|i| &pezzi[i])) && lento(pezzi.get(i + n));
        for p in &mut pezzi[i..i + n] {
            let c = (p.da + p.a) / 2.0;
            let g = if stretto { 9.0 } else { giro((c - 400.0).max(a), (c + 400.0).min(b)) };
            let max = if g > 7.0 {
                50
            } else if g > 3.5 {
                70
            } else {
                150
            };
            p.lim = p.lim.min(max);
        }
        i += n;
    }
}

/// Che cosa si vede dai due lati, ogni 60 m: la mappa a 45 m dal bordo, e dove tace il satellite.
fn fondi(w: &Lavoro, rive: &[Riva; 2], op: &Fonti) -> Vec<FondoTratto> {
    let mut fondo = vec![];
    for (li, r) in rive.iter().enumerate() {
        let g = if li == 0 { 1.0 } else { -1.0 };
        let mut v: Vec<(bool, &'static str)> = Vec::with_capacity(w.np);
        for i in 0..w.np {
            let s = ((i as f64 + 0.5) * PASSO).min(w.m);
            let q = |d: f64| w.cosa(w.accanto(s, g, d));
            let mut k = q(45.0);
            let c = (tondo((i as f64 + 0.5) * PASSO / PC) as usize).min(r.m.len() - 1);
            let (rb, rm) = (r.b[c], r.m[c]);
            if rm < LONTANO {
                // in riva: quello che c'è fra la strada e la sabbia
                k = "";
                let mut d = rb.min(rm) - 6.0;
                while d > 5.0 && matches!(k, "" | "spiaggia" | "mare" | "acqua") {
                    k = q(d);
                    d -= 8.0;
                }
                if matches!(k, "" | "mare" | "acqua") {
                    k = if rb < rm - 8.0 && rb < 30.0 { "spiaggia" } else { "prato" };
                }
            } else if matches!(k, "mare" | "acqua") {
                k = "prato";
            }
            if w.densi[li][i] > 2 && matches!(k, "" | "campo" | "prato") {
                k = "case";
            }
            let mut sat = false;
            if let Some(terra) = op.terra.filter(|_| k.is_empty()) {
                let mut c: Vec<(&'static str, u32)> = vec![];
                for d in [60.0, 90.0, 120.0] {
                    let t = terra(w.ss.p.geo(w.lato(i, g, d)));
                    if t.is_empty() || t == "acqua" {
                        continue;
                    }
                    match c.iter_mut().find(|c| c.0 == t) {
                        Some(c) => c.1 += 1,
                        None => c.push((t, 1)),
                    }
                }
                c.sort_by_key(|c| std::cmp::Reverse(c.1));
                if let Some(c) = c.first() {
                    (sat, k) = (true, c.0);
                }
            }
            v.push((sat, k));
        }
        // un passo solo diverso dai due accanto non si vede
        for i in 1..v.len().saturating_sub(1) {
            if v[i] != v[i - 1] && v[i - 1] == v[i + 1] {
                v[i] = v[i - 1];
            }
        }
        let mut i = 0;
        while i < v.len() {
            let n = v[i..].iter().take(60).take_while(|k| **k == v[i]).count();
            fondo.push(FondoTratto {
                da: (i as f64 * PASSO) as i64,
                a: tondo(w.m).min(((i + n) as f64 * PASSO) as i64),
                sx: li == 0,
                k: v[i].1.into(),
                c: vec![],
            });
            i += n;
        }
    }
    fondo
}

/// I colori veri di ogni lato: una tavolozza della tratta e, per ogni fondo, quali usa.
fn colori(w: &Lavoro, mut fondo: Vec<FondoTratto>, op: &Fonti) -> (Vec<FondoTratto>, Vec<[f64; 3]>) {
    let Some(colore) = op.colore else { return (fondo, vec![]) };
    let gr: Vec<Vec<[f64; 3]>> = fondo
        .iter()
        .map(|f| {
            let g = if f.sx { 1.0 } else { -1.0 };
            let mut p = vec![];
            for i in f.da as usize / 60..(f.a as usize).div_ceil(60) {
                for d in [45.0, 70.0, 100.0, 130.0] {
                    p.extend(colore(w.ss.p.geo(w.lato(i, g, d))).map(|c| c.map(f64::from)));
                }
            }
            let n = (1 + p.len() / 4).min(4);
            medie(&p, n)
        })
        .collect();
    let mut tinte = medie(&gr.concat(), 28);
    tinte.sort_by(|a, b| luce(a).total_cmp(&luce(b)));
    for (f, g) in fondo.iter_mut().zip(gr) {
        let mut c: Vec<usize> = vec![];
        for q in g {
            let (mut b, mut bd) = (0, 1e9);
            for (j, t) in tinte.iter().enumerate() {
                let d = (t[0] - q[0]).powi(2) * 0.3 + (t[1] - q[1]).powi(2) * 0.6 + (t[2] - q[2]).powi(2) * 0.1;
                if d < bd {
                    (bd, b) = (d, j);
                }
            }
            if !c.contains(&b) {
                c.push(b);
            }
        }
        // almeno tre: se no il campo è una tinta piatta
        if let Some(&primo) = c.first() {
            for e in 1..4 {
                for z in [primo.checked_sub(e), Some(primo + e)].into_iter().flatten() {
                    if c.len() < 3 && z < tinte.len() && !c.contains(&z) {
                        c.push(z);
                    }
                }
            }
        }
        f.c = c;
    }
    (fondo, tinte)
}
