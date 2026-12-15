//! Gran Premio del mese: la gara cinematografica che apre il primo giorno del mese (dal mockup
//! approvato). Qui c'è solo la regia, pura e provata: chi fa cosa secondo la posizione finale,
//! le traiettorie, il tempo della scena (rallentatori e fermo immagine), la camera e, fotogramma
//! per fotogramma, dove sta ogni cosa sullo schermo. Il disegno è in `ui/gp.slint`, gli spalti
//! in [`stands`].

use std::f32::consts::{PI, TAU};

/// Arrivo (tempo della scena, secondi): fermo immagine del foto finish.
pub(crate) const FIN: f32 = 13.85;
/// Fine della scena: classifica completa.
pub(crate) const END: f32 = 17.4;
/// Velocità della strada, larghezze dello schermo al secondo.
const V: f32 = 1.6;
/// La strada: dal 31% al 69% dell'altezza, il resto è pubblico.
pub(crate) const RT: f32 = 0.31;
pub(crate) const RH: f32 = 0.38;
/// Al più tante macchine in pista (gli altri restano nella classifica finale).
pub(crate) const MAX_CARS: usize = 12;
/// Fantasmi dietro ogni macchina nel testa a testa.
pub(crate) const GHOSTS: usize = 3;

pub(crate) fn cl(x: f32, a: f32, b: f32) -> f32 {
    x.max(a).min(b)
}
pub(crate) fn sm(x: f32) -> f32 {
    let x = cl(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub(crate) fn dec(x: f32) -> f32 {
    1.0 - (1.0 - cl(x, 0.0, 1.0)).powi(3)
}

/// Che cosa fa una macchina in gara, secondo la posizione finale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// i primi tre: il testa a testa (0 = chi vince)
    Lead(u8),
    /// quarto: il paracadute si apre e lo tira indietro
    Chute,
    /// quinto: il fulmine dal cielo
    Zap,
    /// dal sesto: contatto e testacoda (n = quale dei due, poi gli altri dietro)
    Crash(u8),
}

/// Una macchina in pista.
#[derive(Debug, Clone)]
pub(crate) struct Racer {
    pub role: Role,
    /// traiettoria: [tempo, x (larghezze dello schermo), corsia 0..1]
    k: Vec<[f32; 3]>,
    /// quando succede il suo effetto
    te: f32,
    /// verso del testacoda
    sp: f32,
    /// quando compare il nome sulla griglia
    intro: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Subj {
    Wide,
    Crash,
    Zap,
    Chute,
    Lead,
    Finish,
    Winner,
}

/// La regia per `n` macchine (dalla prima all'ultima in classifica).
#[derive(Debug, Clone)]
pub(crate) struct Race {
    pub racers: Vec<Racer>,
    /// [da, a, velocità, fermo]: rallentatori e fermo immagine
    seg: Vec<[f32; 4]>,
    shots: Vec<(f32, Subj, f32)>,
    /// sorpassi: [quando, chi, scritta]
    pass: Vec<(f32, usize, &'static str)>,
    /// la griglia: dalla più arretrata alla prima (larghezze dello schermo)
    grid: (f32, f32),
    /// tempo reale in cui si accende «Continua»
    pub r_go: f32,
}

// traiettorie del mockup (Marco, Giulia, Tu, Sara, Luca, Anna, Pietro)
const K_LEAD: [&[[f32; 3]]; 3] = [
    &[
        [0.0, 0.56, 0.38],
        [3.4, 0.56, 0.38],
        [5.0, 0.4, 0.85],
        [9.6, 0.4, 0.85],
        [10.4, 0.502, 0.62],
        [11.0, 0.528, 0.62],
        [11.6, 0.81, 0.62],
        [12.4, 0.775, 0.62],
        [13.4, 0.775, 0.66],
        [14.2, 0.872, 0.66],
        [15.4, 0.502, 0.50],
    ],
    &[
        [0.0, 0.8, 0.38],
        [3.4, 0.8, 0.38],
        [4.6, 0.8, 0.15],
        [9.5, 0.722, 0.15],
        [10.2, 0.696, 0.15],
        [10.8, 0.669, 0.15],
        [11.6, 0.616, 0.15],
        [12.4, 0.845, 0.15],
        [12.8, 0.792, 0.28],
        [13.4, 0.775, 0.30],
        [14.2, 0.854, 0.30],
        [15.4, 0.24, 0.20],
    ],
    &[
        [0.0, 0.68, 0.62],
        [3.4, 0.68, 0.62],
        [5.0, 0.62, 0.38],
        [9.5, 0.564, 0.38],
        [10.2, 0.722, 0.38],
        [10.8, 0.775, 0.38],
        [11.6, 0.722, 0.38],
        [12.4, 0.652, 0.38],
        [13.4, 0.581, 0.45],
        [14.2, 0.634, 0.45],
        [15.4, 0.24, 0.80],
    ],
];
const K_CHUTE: &[[f32; 3]] =
    &[[0.0, 0.44, 0.62], [3.4, 0.44, 0.62], [5.0, 0.66, 0.62], [7.8, 0.66, 0.62], [9.6, -0.35, 0.62]];
const K_ZAP: &[[f32; 3]] =
    &[[0.0, 0.32, 0.38], [3.4, 0.32, 0.38], [5.0, 0.46, 0.15], [6.5, 0.46, 0.15], [8.6, -0.35, 0.15]];
const K_CRASH: [&[[f32; 3]]; 2] = [
    &[[0.0, 0.20, 0.62], [3.4, 0.20, 0.62], [5.0, 0.26, 0.45], [5.8, 0.20, 0.36], [7.0, -0.35, 0.30]],
    &[[0.0, 0.08, 0.38], [3.4, 0.08, 0.38], [5.0, 0.25, 0.56], [5.8, 0.17, 0.66], [7.0, -0.35, 0.78]],
];

/// Ordine sulla griglia (dalla prima fila): come nel mockup chi vince parte terzo.
fn grid_order(r: Role) -> usize {
    match r {
        Role::Lead(1) => 0,
        Role::Lead(2) => 1,
        Role::Lead(_) => 2,
        Role::Chute => 3,
        Role::Zap => 4,
        Role::Crash(i) => 5 + i as usize,
    }
}

/// Chi fa cosa con `n` in gara: i primi tre il testa a testa, poi paracadute, fulmine e
/// schianti. Con meno macchine via prima gli schianti, poi il fulmine.
pub(crate) fn roles(n: usize) -> Vec<Role> {
    (0..n.min(MAX_CARS))
        .map(|i| match i {
            0..=2 => Role::Lead(i as u8),
            3 => Role::Chute,
            4 => Role::Zap,
            _ => Role::Crash((i - 5) as u8),
        })
        .collect()
}

impl Race {
    pub(crate) fn new(n: usize) -> Race {
        let roles = roles(n);
        let n = roles.len();
        let has = |f: fn(&Role) -> bool| roles.iter().any(f);
        let crash = has(|r| matches!(r, Role::Crash(_)));
        let zap = has(|r| *r == Role::Zap);
        let chute = has(|r| *r == Role::Chute);
        let mut racers: Vec<Racer> = roles
            .iter()
            .map(|&role| {
                let (k, te, sp) = match role {
                    Role::Lead(i) => (K_LEAD[i as usize].to_vec(), 0.0, 0.0),
                    Role::Chute => (K_CHUTE.to_vec(), 7.8, 0.0),
                    Role::Zap => (K_ZAP.to_vec(), 6.5, 0.0),
                    Role::Crash(i) => {
                        let j = i as usize;
                        let mut k = K_CRASH[j % 2].to_vec();
                        // gli altri dietro: stesso schianto, un po' più indietro e un attimo dopo
                        let back = 0.09 * (j / 2) as f32;
                        for p in k.iter_mut().skip(2) {
                            p[1] -= back;
                            p[2] =
                                cl(p[2] + if j.is_multiple_of(2) { -0.12 } else { 0.12 } * (j / 2) as f32, 0.08, 0.92);
                        }
                        (k, 5.0 + 0.06 * (j / 2) as f32, if j.is_multiple_of(2) { 1.0 } else { -1.0 })
                    }
                };
                Racer { role, k, te, sp, intro: 0.0 }
            })
            .collect();
        // griglia: con più di sette si stringe; il nome compare dall'ultima fila alla prima
        let mut by_grid: Vec<usize> = (0..n).collect();
        by_grid.sort_by_key(|&i| grid_order(racers[i].role));
        let step = if n > 7 { 0.72 / (n - 1) as f32 } else { 0.12 };
        for (g, &i) in by_grid.iter().enumerate() {
            let r = &mut racers[i];
            if n > 7 {
                let x = 0.80 - g as f32 * step;
                // quattro corsie: due macchine sulla stessa corsia non si toccano
                let lane = [0.15, 0.38, 0.62, 0.85][g % 4];
                r.k[0] = [0.0, x, lane];
                r.k[1] = [3.4, x, lane];
            }
            let from_back = (n - 1 - g) as f32;
            r.intro = 0.2 + from_back * 0.3 * if n > 7 { 6.0 / (n - 1) as f32 } else { 1.0 };
        }
        let gx: Vec<f32> = racers.iter().map(|r| r.k[0][1]).collect();
        let grid = (gx.iter().copied().fold(f32::MAX, f32::min), gx.iter().copied().fold(f32::MIN, f32::max));
        let mut seg = Vec::new();
        if crash {
            seg.push([4.95, 5.65, 0.33, 0.0]);
        }
        if zap {
            seg.push([6.45, 6.95, 0.4, 0.0]);
        }
        // in pochi non succede niente tra il via e il testa a testa: si va veloci
        if !crash && !zap && !chute {
            seg.push([5.0, 9.0, 3.0, 0.0]);
        } else if !crash && !zap {
            seg.push([5.0, 7.3, 2.5, 0.0]);
        }
        seg.extend([[13.4, FIN, 0.3, 0.0], [FIN, FIN, 0.0, 0.9], [FIN, 14.2, 0.35, 0.0]]);
        let all = [
            (3.0, Subj::Wide, 1.0),
            (4.6, Subj::Wide, 1.05),
            (4.85, Subj::Crash, 2.2),
            (5.9, Subj::Crash, 2.0),
            (6.15, Subj::Wide, 1.0),
            (6.32, Subj::Zap, 2.0),
            (7.35, Subj::Zap, 1.8),
            (7.6, Subj::Chute, 1.9),
            (8.8, Subj::Chute, 1.6),
            (9.2, Subj::Lead, 1.3),
            (13.15, Subj::Lead, 1.35),
            (13.45, Subj::Finish, 2.3),
            (14.25, Subj::Finish, 2.1),
            (14.7, Subj::Winner, 1.4),
            (END, Subj::Winner, 1.4),
        ];
        let shots = all
            .into_iter()
            .filter(|(_, s, _)| match s {
                Subj::Crash => crash,
                Subj::Zap => zap,
                Subj::Chute => chute,
                _ => true,
            })
            .collect();
        let pass = if n >= 3 {
            vec![(10.3, 2, "+1"), (11.2, 0, "+2"), (12.0, 1, "+2")]
        } else {
            vec![(11.2, 0, "+1"), (12.0, 1, "+1")]
        };
        let mut race = Race { racers, seg, shots, pass, grid, r_go: 0.0 };
        race.r_go = race.real_of(14.2);
        race
    }

    /// Tempo reale → tempo della scena e, nel fermo immagine, a che punto (0..1).
    pub(crate) fn warp(&self, r: f32) -> (f32, Option<f32>) {
        let (mut r, mut s) = (r.max(0.0), 0.0);
        for &[a, b, k, hold] in &self.seg {
            let d = a - s;
            if r <= d {
                return (s + r, None);
            }
            r -= d;
            s = a;
            if hold > 0.0 {
                if r <= hold {
                    return (s, Some(r / hold));
                }
                r -= hold;
                continue;
            }
            let l = (b - a) / k;
            if r <= l {
                return (s + r * k, None);
            }
            r -= l;
            s = b;
        }
        (s + r, None)
    }

    /// Il tempo reale in cui la scena arriva a `t`.
    pub(crate) fn real_of(&self, t: f32) -> f32 {
        let (mut lo, mut hi) = (0.0f32, 40.0f32);
        for _ in 0..40 {
            let m = (lo + hi) / 2.0;
            if self.warp(m).0 < t {
                lo = m;
            } else {
                hi = m;
            }
        }
        hi
    }

    /// Fine della scena, in tempo reale.
    pub(crate) fn real_end(&self) -> f32 {
        self.real_of(END)
    }

    fn lead(&self, i: u8) -> Option<&Racer> {
        self.racers.iter().find(|r| r.role == Role::Lead(i))
    }
}

/// Posizione sulla traiettoria al tempo `t`: (x, corsia).
pub(crate) fn kf(k: &[[f32; 3]], t: f32) -> (f32, f32) {
    if t <= k[0][0] {
        return (k[0][1], k[0][2]);
    }
    for w in k.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b[0] {
            let f = sm((t - a[0]) / (b[0] - a[0]));
            return (a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f);
        }
    }
    let l = k[k.len() - 1];
    (l[1], l[2])
}

/// Strada percorsa (larghezze dello schermo): parte, va, frena dopo l'arrivo.
pub(crate) fn dist(t: f32) -> f32 {
    let a = cl(t, 3.4, 4.4) - 3.4;
    let b = cl(t, 4.4, 14.4) - 4.4;
    let d = cl(t, 14.4, 15.4) - 14.4;
    V * a * a / 2.0 + V * b + V * (d - d * d / 2.0)
}

/// Il pubblico si scalda: schianto, fulmine, finale.
pub(crate) fn hype(t: f32) -> f32 {
    let mut h: f32 = 0.0;
    if t > 5.0 && t < 6.8 {
        h = 1.0 - cl((t - 6.2) / 0.6, 0.0, 1.0);
    }
    if t > 6.45 && t < 7.4 {
        h = h.max(1.0 - cl((t - 7.0) / 0.4, 0.0, 1.0));
    }
    if t > 12.6 && t < FIN {
        h = h.max(0.55);
    }
    if t > FIN {
        h = 1.0;
    }
    h
}

/// La camera: centro (coordinate della scena) e zoom, più lo scossone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cam {
    pub fx: f32,
    pub fy: f32,
    pub z: f32,
    pub sx: f32,
    pub sy: f32,
}

/// Un elemento disegnato: rettangolo (anche tondo) in coordinate dello schermo.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Dot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// raggio degli angoli
    pub r: f32,
    /// rotazione (gradi)
    pub rot: f32,
    pub color: u32,
    pub a: f32,
}

/// Una macchina sullo schermo (o un suo fantasma).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct CarF {
    /// centro, sullo schermo
    pub x: f32,
    pub y: f32,
    /// rotazione (gradi)
    pub rot: f32,
    /// scala della monoposto (36 × 20)
    pub s: f32,
    pub a: f32,
    pub flame: bool,
    pub chute: bool,
    pub zap: bool,
    pub gold: bool,
    /// trasparenza della sagoma scura (fulminato)
    pub shade: f32,
    /// nome: trasparenza, posizione (centro) e grandezza del testo
    pub pill: f32,
    pub py: f32,
    pub big: bool,
}

/// Una scritta sullo schermo (sorpassi, «Testa a testa»).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Label {
    pub x: f32,
    pub y: f32,
    pub text: &'static str,
    pub a: f32,
}

/// Un fotogramma.
#[derive(Debug, Clone, Default)]
pub(crate) struct Frame {
    pub cam: Option<Cam>,
    /// strada sullo schermo: alto e altezza
    pub road_y: f32,
    pub road_h: f32,
    /// spalti: chi esulta (0..1) e quanto salta
    pub hype: f32,
    pub bounce: f32,
    /// riquadri degli spalti sullo schermo: x, y, larghezza, altezza, sopra la pista
    pub tiles: Vec<(f32, f32, f32, f32, bool)>,
    /// l'ola: strisce dello schermo (x, larghezza) dove il pubblico è in piedi
    pub olas: Vec<(f32, f32)>,
    /// fermo immagine in bianco e nero
    pub mono: bool,
    /// macchine: per ognuna [fantasmi…, macchina], nell'ordine di `Race::racers`
    pub cars: Vec<CarF>,
    /// sotto le macchine: strisce, griglia, traguardo, fumo, pezzi
    pub under: Vec<Dot>,
    /// sopra: coriandoli, linee di velocità
    pub over: Vec<Dot>,
    /// fulmine (comandi del tracciato, in coordinate dello schermo) e trasparenza
    pub bolt: Option<String>,
    /// lampo a tutto schermo: colore e trasparenza
    pub flash: (u32, f32),
    /// semaforo: rosse accese (−1 = spento), «VIA!» (trasparenza, scala)
    pub lights: i32,
    pub lights_a: f32,
    pub via: (f32, f32),
    /// «TRAGUARDO» sopra la linea (x sullo schermo, trasparenza)
    pub finish_label: (f32, f32, f32),
    pub labels: Vec<Label>,
    /// il vincitore sbatte sullo schermo (trasparenza, scala)
    pub slam: (f32, f32),
    /// bande da cinema (altezza, frazione dello schermo)
    pub bars: f32,
    /// titolo e classifica completa (trasparenza)
    pub title_a: f32,
    pub res_a: f32,
}

const SMOKE: usize = 34;
const DEBRIS: usize = 14;
const SPARKS: usize = 26;
const CONF: usize = 160;
const SPEED: usize = 14;

/// Numeri pseudo-casuali fissi (come nel mockup).
fn rnd_seq(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed as u64;
    (0..n)
        .map(|_| {
            s = (s * 16807) % 2147483647;
            s as f32 / 2147483647.0
        })
        .collect()
}

const CONF_COLORS: [u32; 7] = [0xffffd84a, 0xffe5484d, 0xff2fb36d, 0xff3b82f6, 0xfff2a33a, 0xffffffff, 0xffb48cff];

/// Colore in grigio per il fermo immagine (contrasto 1,35, luce 1,05).
pub(crate) fn mono(c: u32) -> u32 {
    let (r, g, b) = (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
    let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let l = cl(((l - 128.0) * 1.35 + 128.0) * 1.05, 0.0, 255.0) as u32;
    (c & 0xff000000) | (l << 16) | (l << 8) | l
}

impl Race {
    fn pos(&self, r: &Racer, t: f32, w: f32, h: f32) -> (f32, f32) {
        let (x, l) = kf(&r.k, t);
        (x * w, ly(l, h))
    }

    fn subj(&self, s: Subj, t: f32, w: f32, h: f32) -> (f32, f32) {
        let crashers: Vec<&Racer> = self.racers.iter().filter(|r| matches!(r.role, Role::Crash(_))).take(2).collect();
        let of = |role: Role| self.racers.iter().find(|r| r.role == role);
        match s {
            Subj::Wide => (w / 2.0, h / 2.0),
            Subj::Crash if !crashers.is_empty() => {
                let ps: Vec<_> = crashers.iter().map(|r| self.pos(r, t, w, h)).collect();
                let n = ps.len() as f32;
                (ps.iter().map(|p| p.0).sum::<f32>() / n + 20.0, ps.iter().map(|p| p.1).sum::<f32>() / n)
            }
            Subj::Zap if of(Role::Zap).is_some() => self.pos(of(Role::Zap).unwrap(), t, w, h),
            Subj::Chute if of(Role::Chute).is_some() => {
                let p = self.pos(of(Role::Chute).unwrap(), t, w, h);
                (p.0 - 30.0, p.1)
            }
            Subj::Finish => {
                let a = self.lead(0).map(|r| self.pos(r, t, w, h)).unwrap_or((w / 2.0, h / 2.0));
                let b = self.lead(1).map(|r| self.pos(r, t, w, h)).unwrap_or(a);
                ((a.0 + b.0) / 2.0 + 30.0, (a.1 + b.1) / 2.0)
            }
            Subj::Winner => self.lead(0).map(|r| self.pos(r, t, w, h)).unwrap_or((w / 2.0, h / 2.0)),
            _ => {
                let ps: Vec<_> = self
                    .racers
                    .iter()
                    .filter(|r| matches!(r.role, Role::Lead(_)))
                    .map(|r| self.pos(r, t, w, h))
                    .collect();
                let n = ps.len().max(1) as f32;
                (ps.iter().map(|p| p.0).sum::<f32>() / n, ps.iter().map(|p| p.1).sum::<f32>() / n)
            }
        }
    }

    /// La camera al tempo `t`: all'inizio un carrello sulla griglia, poi le inquadrature, con uno
    /// scatto (frusta) di 0,3 s dall'una all'altra.
    pub(crate) fn cam(&self, t: f32, w: f32, h: f32) -> Cam {
        let (z, fx, fy);
        if t < 3.0 {
            let q = cl(t / 2.4, 0.0, 1.0);
            let (g0, g1) = self.grid;
            let gx = (g0 + (g1 - g0) * sm(q)) * w;
            let k = if t < 2.4 { 0.0 } else { sm((t - 2.4) / 0.6) };
            z = if t < 2.4 { 2.0 } else { 2.0 - k };
            fx = gx + (w / 2.0 - gx) * k;
            fy = ly(0.5, h) + (h / 2.0 - ly(0.5, h)) * k;
        } else {
            let s = &self.shots;
            let mut i = 0;
            while i < s.len() - 2 && t > s[i + 1].0 {
                i += 1;
            }
            let (a, b) = (s[i], s[i + 1]);
            let f = sm((t - a.0) / (b.0 - a.0).clamp(0.001, 0.3));
            let (pa, pb) = (self.subj(a.1, t, w, h), self.subj(b.1, t, w, h));
            let g = if a.1 == b.1 { 1.0 } else { f };
            fx = pa.0 + (pb.0 - pa.0) * g;
            fy = pa.1 + (pb.1 - pa.1) * g;
            let zk = if a.1 == b.1 { sm((t - a.0) / (b.0 - a.0)) } else { f };
            z = a.2 + (b.2 - a.2) * zk;
        }
        // scossoni: schianto, fulmine, arrivo
        let mut sh = 0.0;
        let crash = self.racers.iter().any(|r| matches!(r.role, Role::Crash(_)));
        let zap = self.racers.iter().any(|r| r.role == Role::Zap);
        for (t0, a, on) in [(5.0, 7.0, crash), (6.5, 9.0, zap), (FIN, 6.0, true)] {
            if on && t > t0 && t < t0 + 0.45 {
                sh += a * (1.0 - (t - t0) / 0.45);
            }
        }
        Cam { fx, fy, z, sx: (t * 91.0).sin() * sh, sy: (t * 77.0).cos() * sh }
    }

    /// Il fotogramma al tempo della scena `t` (`freeze`: dentro il fermo immagine).
    pub(crate) fn frame(&self, t: f32, freeze: Option<f32>, w: f32, h: f32) -> Frame {
        let cam = self.cam(t, w, h);
        let sc = |x: f32, y: f32| ((x - cam.fx) * cam.z + w / 2.0 + cam.sx, (y - cam.fy) * cam.z + h / 2.0 + cam.sy);
        let z = cam.z;
        // grandezza della monoposto: su schermi larghi non cresce oltre l'altezza
        let s = car_scale(w, h);
        let top = RT * h;
        let rh = RH * h;
        let d = dist(t) * w;
        let mono_on = freeze.is_some();
        let col = |c: u32| if mono_on { mono(c) } else { c };
        let mut f = Frame { mono: mono_on, hype: hype(t), lights: -1, ..Default::default() };
        let (_, ry0) = sc(0.0, top);
        f.road_y = ry0;
        f.road_h = rh * z;
        let (vx0, vx1) = (cam.fx - w / (2.0 * z) - 60.0, cam.fx + w / (2.0 * z) + 60.0);
        // spalti: riquadri che scorrono con la strada
        {
            use super::stands::{TH, TW};
            let mut x = ((vx0 + d) / TW).floor() * TW - d;
            while x < vx1 {
                for (y, up) in [(top - TH, true), (top + rh, false)] {
                    let (sx, sy) = sc(x, y);
                    f.tiles.push((sx, sy, TW * z, TH * z, up));
                }
                x += TW;
            }
        }
        f.bounce = if f.hype > 0.0 { (t * 13.0).sin().abs() * 2.0 * z * f.hype } else { 0.0 };
        // l'ola: un'onda di gente in piedi che corre lungo gli spalti
        if t > 3.4 && !mono_on {
            let per = TAU / 0.21 * 18.0;
            let ph = (PI / 2.0 + 4.2 * t) / 0.21 * 18.0 - d;
            let mut c = ph - ((ph - vx0) / per).floor() * per;
            while c < vx1 + 40.0 {
                let (sx, _) = sc(c - 36.0, 0.0);
                f.olas.push((sx, 72.0 * z));
                c += per;
            }
        }
        // flash dei telefoni sugli spalti
        if t > 3.0 && !mono_on {
            let m = if f.hype > 0.5 { 23 } else { 61 };
            let tick = (t * 10.0).floor() as i64;
            for side in [-1.0f32, 1.0] {
                let edge = if side < 0.0 { top } else { top + rh };
                for k in 0..24i64 {
                    let yk = edge + side * (16.0 + k as f32 * 19.0);
                    let off = (k % 2) as f32 * 9.0;
                    let i0 = ((vx0 + d - off) / 18.0).floor() as i64;
                    let i1 = ((vx1 + d - off) / 18.0).ceil() as i64;
                    for i in i0..=i1 {
                        if (i * 7 + k * 13 + tick).rem_euclid(m) != 0 {
                            continue;
                        }
                        let ii = i.rem_euclid(32) as f64;
                        let (r2, r3) = (
                            super::stands::hsh(k as f64, ii, side as f64 + 3.0),
                            super::stands::hsh(ii + 7.0, k as f64 - 3.0, side as f64),
                        );
                        let x = i as f32 * 18.0 - d + off + (r2 as f32 - 0.5) * 3.0;
                        let wx = (x + d).rem_euclid(288.0);
                        if !(12.0..=276.0).contains(&wx) {
                            continue;
                        }
                        let y = yk + (r3 as f32 - 0.5) * 2.0 - side * 6.0;
                        let (cx, cy) = sc(x, y);
                        f.over.push(circle(cx, cy, 9.0 * z, 0xffffffff, 0.35));
                        f.over.push(circle(cx, cy, 1.5 * z, 0xffffffff, 1.0));
                    }
                }
            }
        }
        // strisce della corsia, tratteggio 26/30 che scorre
        for l in [0.27, 0.5, 0.73] {
            let y = top + l * rh;
            let mut x = ((vx0 + d) / 56.0).floor() * 56.0 - d;
            while x < vx1 {
                let (sx, sy) = sc(x, y);
                f.under.push(Dot {
                    x: sx,
                    y: sy - 1.5 * z,
                    w: 26.0 * z,
                    h: 3.0 * z,
                    color: 0x55ffffff,
                    a: 1.0,
                    ..Default::default()
                });
                x += 56.0;
            }
        }
        // linea della griglia e traguardo a scacchi
        let gx = 0.92 * w - d;
        if gx > vx0 - 10.0 && gx < vx1 {
            let (sx, sy) = sc(gx, top);
            f.under.push(Dot { x: sx, y: sy, w: 4.0 * z, h: rh * z, color: 0xffffffff, a: 1.0, ..Default::default() });
        }
        let fx2 = 0.86 * w + (dist(FIN) - dist(t)) * w;
        if fx2 > vx0 - 40.0 && fx2 < vx1 {
            let sq = 10.0;
            let rows = (rh / sq).ceil() as usize;
            for j in 0..rows {
                for i in 0..3 {
                    let (sx, sy) = sc(fx2 + i as f32 * sq, top + j as f32 * sq);
                    let hh = (rh - j as f32 * sq).min(sq);
                    f.under.push(Dot {
                        x: sx,
                        y: sy,
                        w: sq * z,
                        h: hh * z,
                        color: if (i + j) % 2 == 1 { 0xff111111 } else { 0xfff2f2f2 },
                        a: 1.0,
                        ..Default::default()
                    });
                }
            }
            let (lx, ly_) = sc(fx2 + 15.0, top - 16.0);
            f.finish_label = (lx, ly_, 1.0);
        }
        // fumo delle gomme al via
        if t > 3.4 && t < 4.6 {
            for r in &self.racers {
                let (x, y) = self.pos(r, t, w, h);
                for k in 0..4 {
                    let q = ((t - 3.4) * 2.0 + k as f32 / 4.0) % 1.0;
                    let rad = 4.0 + 12.0 * q;
                    let (cx, cy) = sc(x - s * 18.0 - q * 60.0, y + if k % 2 == 1 { 8.0 } else { -8.0 });
                    f.under.push(circle(cx, cy, rad * z, col(0xffd7dade), 0.5 * (1.0 - q) * (1.0 - (t - 3.4) / 1.2)));
                }
            }
        }
        // fumo degli schianti
        for r in self.racers.iter().filter(|r| matches!(r.role, Role::Crash(_))) {
            for i in 0..SMOKE {
                let tb = r.te + i as f32 * 0.07;
                if t < tb {
                    continue;
                }
                let age = t - tb;
                if age > 1.9 {
                    continue;
                }
                let q = age / 1.9;
                let (px, pl) = kf(&r.k, tb);
                let x = px * w - age * 0.45 * w;
                let y = ly(pl, h) - 18.0 * q + (i as f32 * 2.3).sin() * 10.0 * q;
                let (cx, cy) = sc(x, y);
                f.under.push(circle(
                    cx,
                    cy,
                    (6.0 + 26.0 * q) * z,
                    col(if i % 3 != 0 { 0xff8d939c } else { 0xffd7dade }),
                    0.8 * (1.0 - q),
                ));
            }
        }
        // pezzi e scintille dello schianto, palla di fuoco
        if let Some(a) = self.racers.iter().find(|r| r.role == Role::Crash(0)) {
            let te = a.te;
            if t > te && t < te + 1.4 {
                let (px, py) = self.pos(a, t, w, h);
                let q = t - te;
                let rn = rnd_seq(DEBRIS * 4, 11);
                for i in 0..DEBRIS {
                    let (vx, vy, va, dw) = (
                        (rn[i * 4] - 0.5) * 220.0,
                        (rn[i * 4 + 1] - 0.5) * 220.0,
                        (rn[i * 4 + 2] - 0.5) * 14.0,
                        4.0 + rn[i * 4 + 3] * 8.0,
                    );
                    let (cx, cy) = sc(px - 10.0 + vx * q, py + 10.0 + vy * q + 60.0 * q * q);
                    f.under.push(Dot {
                        x: cx - dw * z / 2.0,
                        y: cy - 2.0 * z,
                        w: dw * z,
                        h: 4.0 * z,
                        rot: (va * q).to_degrees(),
                        color: col(if i % 2 == 0 { 0xff14b8a6 } else { 0xffc7cbd3 }),
                        a: cl(1.0 - q / 1.4, 0.0, 1.0),
                        ..Default::default()
                    });
                }
                let qq = q / 0.5;
                if qq <= 1.0 {
                    for k in 0..SPARKS {
                        let ang = k as f32 / SPARKS as f32 * TAU;
                        let v = 60.0 + ((k * 37) % 70) as f32;
                        let (cx, cy) = sc(px - 10.0 + ang.cos() * v * q, py + 10.0 + ang.sin() * v * q);
                        f.under.push(Dot {
                            x: cx,
                            y: cy,
                            w: 3.0 * z,
                            h: 3.0 * z,
                            color: col(if qq < 0.4 { 0xfffff4c4 } else { 0xffff9a1f }),
                            a: 1.0 - qq,
                            ..Default::default()
                        });
                    }
                }
                if q < 0.4 {
                    let k = q / 0.4;
                    let (cx, cy) = sc(px, py + 18.0);
                    f.under.push(circle(cx, cy, (10.0 + 70.0 * k) * z, col(0xffffb347), 1.0 - k));
                }
            }
        }
        // fulmine dal cielo
        if let Some(lz) = self.racers.iter().find(|r| r.role == Role::Zap) {
            if t > lz.te - 0.05 && t < lz.te + 0.45 {
                let (x, y) = self.pos(lz, t, w, h);
                let seed = (t * 25.0).floor();
                let mut p = String::new();
                for i in 0..=12 {
                    let fi = i as f32 / 12.0;
                    let yy = -h + (y + h) * fi;
                    let xx = x
                        + 40.0 * (1.0 - fi)
                        + if i > 0 && i < 12 { (seed * 1.7 + i as f32 * 3.1).sin() * 24.0 } else { 0.0 };
                    let (sx, sy) = sc(xx, yy);
                    p.push_str(&format!("{}{:.1} {:.1} ", if i == 0 { "M " } else { "L " }, sx, sy));
                }
                f.bolt = Some(p);
                let (cx, cy) = sc(x, y);
                f.under.push(circle(cx, cy, 70.0 * z, 0xffbdf4ff, 0.5 * (1.0 - (t - lz.te + 0.05) / 0.5)));
            }
        }
        // macchine
        for (idx, r) in self.racers.iter().enumerate() {
            let (x, mut y) = self.pos(r, t, w, h);
            let lead = matches!(r.role, Role::Lead(_));
            // fantasmi nel testa a testa
            for g in 1..=GHOSTS {
                let mut c = CarF::default();
                if lead && t > 9.6 && t < FIN {
                    let (gx, gl) = kf(&r.k, t - g as f32 * 0.06);
                    let (cx, cy) = sc(gx * w - g as f32 * 10.0, ly(gl, h));
                    c = CarF { x: cx, y: cy, s: s * z, a: 0.14 * (4 - g) as f32 / 3.0, ..Default::default() };
                }
                f.cars.push(c);
            }
            let mut rot = 0.0;
            let mut c = CarF::default();
            if let Role::Crash(_) = r.role {
                if t > r.te {
                    rot = r.sp * dec((t - r.te) / 1.6) * PI * 3.2;
                }
            }
            if r.role == Role::Zap && t > r.te {
                y += (t * 70.0).sin() * 2.2;
                c.zap = true;
                c.shade = if ((t * 1000.0) % 320.0) < 70.0 { 0.45 } else { 0.0 };
            }
            c.chute = r.role == Role::Chute && t > r.te;
            c.gold = r.role == Role::Lead(0) && t > FIN;
            let att = self.pass.iter().any(|p| p.1 == lead_idx(r.role) && t > p.0 - 0.6 && t < p.0 + 0.6)
                || (t > 12.6 && t < 14.2 && matches!(r.role, Role::Lead(0) | Role::Lead(1)));
            c.flame = att && !mono_on;
            let (cx, cy) = sc(x, y);
            c.x = cx;
            c.y = cy;
            c.rot = rot.to_degrees();
            c.s = s * z;
            c.a = if cx < -w || cx > 2.0 * w { 0.0 } else { 1.0 };
            c.pill = if t > r.intro && t < 14.3 {
                cl((t - r.intro) / 0.2, 0.0, 1.0) * cl((14.3 - t) / 0.2, 0.0, 1.0)
            } else {
                0.0
            };
            c.py = cy - (s * 10.0 + 14.0) * z;
            c.big = t < 3.0;
            let _ = idx;
            f.cars.push(c);
        }
        // sorpassi
        for &(tp, who, txt) in &self.pass {
            if t < tp || t > tp + 1.1 {
                continue;
            }
            if let Some(r) = self.lead(who as u8) {
                let (x, y) = self.pos(r, t, w, h);
                let (cx, cy) = sc(x + s * 24.0, y);
                f.labels.push(Label { x: cx, y: cy, text: txt, a: 1.0 - cl((t - tp - 0.8) / 0.3, 0.0, 1.0) });
            }
        }
        // testa a testa
        if self.racers.len() >= 2 && t > 9.8 && t < 12.8 {
            f.labels.push(Label {
                x: w / 2.0,
                y: h * 0.83,
                text: "Testa a testa per la vittoria",
                a: cl((t - 9.8) / 0.2, 0.0, 1.0) * cl((12.8 - t) / 0.2, 0.0, 1.0),
            });
        }
        // coriandoli sul vincitore
        if t > FIN && freeze.is_none() {
            if let Some(m) = self.lead(0) {
                let (mx, ml) = kf(&m.k, FIN);
                let dt = t - FIN;
                let rn = rnd_seq(CONF * 5, 7);
                for i in 0..CONF {
                    let (vx, vy, a0, va, cw) = (
                        (rn[i * 5] - 0.5) * 520.0,
                        -rn[i * 5 + 1] * 620.0 - 180.0,
                        rn[i * 5 + 2] * 6.0,
                        (rn[i * 5 + 3] - 0.5) * 9.0,
                        5.0 + rn[i * 5 + 4] * 5.0,
                    );
                    let (cx, cy) = sc(mx * w + vx * dt, ly(ml, h) + vy * dt + 520.0 * dt * dt);
                    if cy > h + 20.0 {
                        continue;
                    }
                    f.over.push(Dot {
                        x: cx - cw * z / 2.0,
                        y: cy - 2.5 * z,
                        w: cw * z,
                        h: 5.0 * z,
                        rot: (a0 + va * dt).to_degrees(),
                        color: CONF_COLORS[i % CONF_COLORS.len()],
                        a: 1.0,
                        ..Default::default()
                    });
                }
            }
        }
        // linee di velocità a schermo
        if t > 3.6 && t < FIN && freeze.is_none() {
            let n = if t > 9.4 { SPEED } else { 8 };
            for k in 0..n {
                let y = ((k * 97 + 13) as f32) % h;
                let x = w - ((t * 1400.0 + k as f32 * 211.0) % (w + 300.0));
                f.over.push(Dot {
                    x,
                    y: y - 1.0,
                    w: 80.0 + (k % 3) as f32 * 40.0,
                    h: 2.0,
                    color: 0x38ffffff,
                    a: 1.0,
                    ..Default::default()
                });
            }
        }
        // lampi a tutto schermo
        if self.racers.iter().any(|r| r.role == Role::Zap) && t > 6.45 && t < 6.62 {
            f.flash = (0xffdff8ff, 0.75 * (1.0 - (t - 6.45) / 0.17));
        }
        if t > FIN && t < FIN + 0.25 && freeze.is_none() {
            f.flash = (0xffffffff, 0.6 * (1.0 - (t - FIN) / 0.25));
        }
        // semaforo e «VIA!»
        if t > 2.1 && t < 4.1 {
            let off = t > 3.35;
            f.lights = if off { 0 } else { (((t - 2.1) / 0.2).floor() as i32 + 1).min(5) };
            f.lights_a = 1.0 - cl((t - 3.8) / 0.3, 0.0, 1.0);
            if off {
                let k = cl((t - 3.35) / 0.2, 0.0, 1.0);
                f.via = (1.0 - cl((t - 3.8) / 0.3, 0.0, 1.0), 2.0 - dec(k));
            }
        }
        // il vincitore sbatte sullo schermo
        if t > FIN && freeze.is_none() {
            let k = cl((t - FIN) / 0.22, 0.0, 1.0);
            f.slam = (k, 2.4 - 1.4 * dec(k));
        }
        f.bars = 0.1 * if t < 14.6 { sm(t / 0.5) } else { 1.0 - sm((t - 14.6) / 0.5) };
        f.title_a =
            if t > 0.4 && t < 2.1 { cl((t - 0.4) / 0.2, 0.0, 1.0) * cl((2.1 - t) / 0.2, 0.0, 1.0) } else { 0.0 };
        f.res_a = cl((t - 15.6) / 0.3, 0.0, 1.0);
        f.cam = Some(cam);
        f
    }
}

fn lead_idx(r: Role) -> usize {
    match r {
        Role::Lead(i) => i as usize,
        _ => usize::MAX,
    }
}

fn circle(x: f32, y: f32, r: f32, color: u32, a: f32) -> Dot {
    Dot { x: x - r, y: y - r, w: 2.0 * r, h: 2.0 * r, r, rot: 0.0, color, a: a.max(0.0) }
}

/// Scala della monoposto (36 × 20): un sesto abbondante della larghezza, ma su schermi
/// larghi (computer, tablet in orizzontale) legata all'altezza, così resta dentro la corsia.
pub(crate) fn car_scale(w: f32, h: f32) -> f32 {
    w.min(h * 0.47) * 0.17 / 36.0
}

/// Corsia (0..1) → y della scena.
pub(crate) fn ly(l: f32, h: f32) -> f32 {
    let top = RT * h;
    let rh = RH * h;
    top + 19.0 + l * (rh - 38.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_drop_crashes_first_then_the_bolt() {
        use Role::*;
        assert_eq!(roles(2), [Lead(0), Lead(1)]);
        assert_eq!(roles(3), [Lead(0), Lead(1), Lead(2)]);
        assert_eq!(roles(4), [Lead(0), Lead(1), Lead(2), Chute]);
        assert_eq!(roles(5), [Lead(0), Lead(1), Lead(2), Chute, Zap]);
        assert_eq!(roles(6), [Lead(0), Lead(1), Lead(2), Chute, Zap, Crash(0)]);
        assert_eq!(roles(7)[5..], [Crash(0), Crash(1)]);
        assert_eq!(roles(9)[5..], [Crash(0), Crash(1), Crash(2), Crash(3)]);
        assert_eq!(roles(40).len(), MAX_CARS);
    }

    #[test]
    fn warp_slows_and_freezes_like_the_mockup() {
        let r = Race::new(7);
        // prima del primo rallentatore il tempo scorre uguale
        assert_eq!(r.warp(2.0), (2.0, None));
        // dentro lo schianto: un terzo della velocità
        let (t, f) = r.warp(4.95 + 0.33);
        assert!((t - (4.95 + 0.33 * 0.33)).abs() < 1e-4 && f.is_none());
        // fermo immagine sull'arrivo
        let r_fin = r.real_of(FIN);
        let (t, f) = r.warp(r_fin + 0.45);
        assert!((t - FIN).abs() < 1e-3);
        assert!((f.unwrap() - 0.5).abs() < 0.02);
        // real_of è l'inversa
        for t in [1.0, 5.2, 6.7, 9.0, 13.6, 14.1, 16.0] {
            assert!((r.warp(r.real_of(t)).0 - t).abs() < 1e-3, "{t}");
        }
        // senza schianti e fulmine la scena è più corta
        assert!(Race::new(3).real_end() < r.real_end());
        assert!(r.r_go > r.real_of(FIN) && r.r_go < r.real_end());
    }

    #[test]
    fn keyframes_and_road() {
        let k = K_LEAD[0];
        assert_eq!(kf(k, -1.0), (0.56, 0.38));
        assert_eq!(kf(k, 99.0), (0.502, 0.5));
        let (x, _) = kf(k, 10.0);
        assert!(x > 0.4 && x < 0.502);
        assert_eq!(dist(0.0), 0.0);
        assert!(dist(10.0) > dist(5.0));
        // dopo l'arrivo frena e si ferma
        assert!((dist(16.0) - dist(15.4)).abs() < 1e-6);
    }

    #[test]
    fn winner_is_ahead_at_the_line_for_every_size() {
        for n in 2..=MAX_CARS {
            let r = Race::new(n);
            let x = |i: u8| kf(&r.lead(i).unwrap().k, FIN).0;
            assert!(x(0) > x(1), "{n}");
            if n >= 3 {
                assert!(x(1) > x(2), "{n}");
            }
            // tutti fuori dallo schermo o dietro ai primi all'arrivo
            for rc in &r.racers {
                if !matches!(rc.role, Role::Lead(_)) {
                    assert!(kf(&rc.k, FIN).0 < 0.0, "{n} {:?}", rc.role);
                }
            }
        }
    }

    #[test]
    fn camera_and_frame_are_sane() {
        let (w, h) = (420.0, 900.0);
        for n in [2, 3, 5, 7, 10] {
            let r = Race::new(n);
            let mut t = 0.0;
            while t <= END {
                let c = r.cam(t, w, h);
                assert!(c.z >= 0.99 && c.z <= 2.31, "{n} {t} {}", c.z);
                assert!(c.fx.is_finite() && c.fy.is_finite());
                let f = r.frame(t, None, w, h);
                assert_eq!(f.cars.len(), r.racers.len() * (GHOSTS + 1));
                t += 0.05;
            }
            // il fermo immagine è in bianco e nero
            assert!(r.frame(FIN, Some(0.5), w, h).mono);
        }
        // griglia stretta con tanti: tutti sullo schermo all'inizio
        let r = Race::new(10);
        assert!(r.racers.iter().all(|x| x.k[0][1] >= 0.079 && x.k[0][1] <= 0.801));
    }

    #[test]
    fn mono_keeps_alpha() {
        assert_eq!(mono(0x80ffffff) >> 24, 0x80);
        let g = mono(0xffe5484d);
        assert_eq!((g >> 16) & 255, g & 255);
    }
}
