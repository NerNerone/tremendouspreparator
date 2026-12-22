//! Gran Premio del mese: la regia, pura e provata. Chi fa cosa secondo la posizione finale, le
//! traiettorie, il tempo della scena (rallentatori e fermo immagine) e la cinepresa. Il disegno è in
//! [`crate::vittoria`]. Le posizioni sono in tratti di strada (0..1 = quello che si vede in larghezza)
//! e in corsie (0..1).

/// Arrivo (tempo della scena, secondi): fermo immagine del foto finish.
pub const FIN: f64 = 13.85;
/// Fine della scena.
pub const END: f64 = 17.4;
/// Velocità della strada, tratti al secondo.
const V: f64 = 1.6;
/// Al più tanti mezzi in pista (gli altri restano nella classifica finale).
pub const MAX_CARS: usize = 12;

pub(crate) fn sm(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub(crate) fn dec(x: f64) -> f64 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// Che cosa fa un mezzo in gara, secondo la posizione finale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// i primi tre: il testa a testa (0 = chi vince)
    Lead(u8),
    /// quarto: il paracadute si apre e lo tira indietro
    Chute,
    /// quinto: il fulmine dal cielo
    Zap,
    /// dal sesto: contatto e testacoda (n = quale dei due, poi gli altri dietro)
    Crash(u8),
}

/// Traiettoria: tempo, tratto di strada, corsia.
type Via = Vec<[f64; 3]>;

#[derive(Debug, Clone)]
pub struct Racer {
    pub role: Role,
    pub(crate) k: Via,
    /// quando succede il suo effetto
    pub(crate) te: f64,
    /// verso del testacoda
    pub(crate) sp: f64,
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

/// La regia per `n` mezzi (dal primo all'ultimo in classifica).
#[derive(Debug, Clone)]
pub struct Race {
    pub racers: Vec<Racer>,
    /// da, a, velocità, fermo: rallentatori e fermo immagine
    seg: Vec<[f64; 4]>,
    shots: Vec<(f64, Subj, f64)>,
    /// sorpassi: quando, chi, scritta
    pub(crate) pass: Vec<(f64, usize, &'static str)>,
    /// la griglia: dalla più arretrata alla prima
    grid: (f64, f64),
}

const K_LEAD: [&[[f64; 3]]; 3] = [
    &[
        [0.0, 0.56, 0.38],
        [3.4, 0.56, 0.38],
        [5.0, 0.55, 0.85],
        [7.4, 0.55, 0.85],
        [9.6, 0.4, 0.85],
        [10.4, 0.502, 0.62],
        [11.0, 0.528, 0.62],
        [11.6, 0.81, 0.62],
        [12.4, 0.775, 0.62],
        [13.4, 0.775, 0.66],
        [14.2, 0.872, 0.66],
        [15.4, 0.502, 0.5],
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
        [13.4, 0.775, 0.3],
        [14.2, 0.854, 0.3],
        [15.4, 0.24, 0.2],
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
        [15.4, 0.24, 0.8],
    ],
];
const K_CHUTE: [[f64; 3]; 5] =
    [[0.0, 0.44, 0.62], [3.4, 0.44, 0.62], [5.0, 0.66, 0.62], [7.8, 0.66, 0.62], [9.6, -0.35, 0.62]];
const K_ZAP: [[f64; 3]; 5] =
    [[0.0, 0.32, 0.38], [3.4, 0.32, 0.38], [5.0, 0.46, 0.15], [6.5, 0.46, 0.15], [8.6, -0.35, 0.15]];
const K_CRASH: [[[f64; 3]; 5]; 2] = [
    [[0.0, 0.2, 0.62], [3.4, 0.2, 0.62], [5.0, 0.26, 0.45], [5.8, 0.2, 0.36], [7.0, -0.35, 0.3]],
    [[0.0, 0.08, 0.38], [3.4, 0.08, 0.38], [5.0, 0.25, 0.56], [5.8, 0.17, 0.66], [7.0, -0.35, 0.78]],
];

/// Chi fa cosa con `n` in gara: i primi tre il testa a testa, poi paracadute, fulmine e schianti.
/// Con meno mezzi via prima gli schianti, poi il fulmine.
pub fn roles(n: usize) -> Vec<Role> {
    (0..n.min(MAX_CARS))
        .map(|i| match i {
            0..=2 => Role::Lead(i as u8),
            3 => Role::Chute,
            4 => Role::Zap,
            _ => Role::Crash((i - 5) as u8),
        })
        .collect()
}

/// Ordine sulla griglia (dalla prima fila): chi vince parte terzo.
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

impl Race {
    pub fn new(n: usize) -> Race {
        let roles = roles(n);
        let n = roles.len();
        let crash = roles.iter().any(|r| matches!(r, Role::Crash(_)));
        let zap = roles.contains(&Role::Zap);
        let chute = roles.contains(&Role::Chute);
        let mut racers: Vec<Racer> = roles
            .iter()
            .map(|&role| {
                let (k, te, sp) = match role {
                    Role::Lead(i) => (K_LEAD[i as usize].to_vec(), 0.0, 0.0),
                    Role::Chute => (K_CHUTE.to_vec(), 7.8, 0.0),
                    Role::Zap => (K_ZAP.to_vec(), 6.5, 0.0),
                    Role::Crash(i) => {
                        let (j, fila) = (i as usize % 2, (i / 2) as f64);
                        let verso = if j == 0 { 1.0 } else { -1.0 };
                        let mut k = K_CRASH[j].to_vec();
                        // gli altri dietro: stesso schianto, un po' più indietro e un attimo dopo
                        for p in k.iter_mut().skip(2) {
                            p[1] -= 0.09 * fila;
                            p[2] = (p[2] - 0.12 * verso * fila).clamp(0.08, 0.92);
                        }
                        (k, 5.0 + 0.06 * fila, verso)
                    }
                };
                Racer { role, k, te, sp }
            })
            .collect();
        // griglia: con più di sette si stringe, su quattro corsie
        if n > 7 {
            let mut by_grid: Vec<usize> = (0..n).collect();
            by_grid.sort_by_key(|&i| grid_order(racers[i].role));
            for (g, &i) in by_grid.iter().enumerate() {
                let x = 0.80 - g as f64 * 0.72 / (n - 1) as f64;
                let lane = [0.15, 0.38, 0.62, 0.85][g % 4];
                racers[i].k[0] = [0.0, x, lane];
                racers[i].k[1] = [3.4, x, lane];
            }
        }
        let gx = || racers.iter().map(|r| r.k[0][1]);
        let grid = (gx().fold(1.0, f64::min), gx().fold(0.0, f64::max));
        let mut seg = vec![];
        if crash {
            seg.push([4.95, 5.65, 0.33, 0.0]);
        }
        if zap {
            seg.push([6.45, 6.95, 0.4, 0.0]);
        }
        // in pochi non succede niente tra il via e il testa a testa: si va veloci
        if !crash && !zap {
            seg.push(if chute { [5.0, 7.3, 2.5, 0.0] } else { [5.0, 9.0, 3.0, 0.0] });
        }
        seg.extend([[13.4, FIN, 0.3, 0.0], [FIN, FIN, 0.0, 0.9], [FIN, 14.2, 0.35, 0.0]]);
        let shots = [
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
            (14.7, Subj::Winner, 2.5),
            (18.0, Subj::Winner, 2.7),
        ]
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
        Race { racers, seg, shots, pass, grid }
    }

    /// Tempo reale → tempo della scena, e se si è nel fermo immagine.
    pub fn warp(&self, r: f64) -> (f64, bool) {
        let (mut r, mut s) = (r.max(0.0), 0.0);
        for &[a, b, k, hold] in &self.seg {
            let d = a - s;
            if r <= d {
                return (s + r, false);
            }
            r -= d;
            s = a;
            if hold > 0.0 {
                if r <= hold {
                    return (s, true);
                }
                r -= hold;
                continue;
            }
            let l = (b - a) / k;
            if r <= l {
                return (s + r * k, false);
            }
            r -= l;
            s = b;
        }
        (s + r, false)
    }

    /// Il tempo reale in cui la scena arriva a `t`.
    pub fn real_of(&self, t: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 40.0);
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

    /// Il centro dell'inquadratura: tratto di strada e corsia.
    fn subj(&self, s: Subj, t: f64) -> (f64, f64) {
        let avg = |f: fn(&Role) -> bool| {
            let v: Vec<_> = self.racers.iter().filter(|r| f(&r.role)).take(3).map(|r| kf(&r.k, t)).collect();
            let n = v.len().max(1) as f64;
            (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n)
        };
        let (d, p) = match s {
            Subj::Wide => return (0.5, 0.5),
            Subj::Crash => (0.02, avg(|r| matches!(r, Role::Crash(0 | 1)))),
            Subj::Zap => (0.0, avg(|r| *r == Role::Zap)),
            Subj::Chute => (-0.03, avg(|r| *r == Role::Chute)),
            Subj::Finish => (0.03, avg(|r| matches!(r, Role::Lead(0 | 1)))),
            Subj::Winner => (0.0, avg(|r| *r == Role::Lead(0))),
            Subj::Lead => (0.0, avg(|r| matches!(r, Role::Lead(_)))),
        };
        (p.0 + d, p.1)
    }

    /// La cinepresa (tratto, corsia, ingrandimento): all'inizio un carrello sulla griglia, poi le
    /// inquadrature, con uno scatto di 0,3 s dall'una all'altra.
    pub fn cam(&self, t: f64) -> (f64, f64, f64) {
        if t < 3.0 {
            let g = self.grid.0 + (self.grid.1 - self.grid.0) * sm(t / 2.4);
            let k = sm((t - 2.4) / 0.6);
            return (g + (0.5 - g) * k, 0.5, 2.0 - k);
        }
        let s = &self.shots;
        let mut i = 0;
        while i < s.len() - 2 && t > s[i + 1].0 {
            i += 1;
        }
        let (a, b) = (s[i], s[i + 1]);
        let f = sm((t - a.0) / (b.0 - a.0).clamp(0.001, 0.3));
        let (g, zk) = if a.1 == b.1 { (1.0, sm((t - a.0) / (b.0 - a.0))) } else { (f, f) };
        let (pa, pb) = (self.subj(a.1, t), self.subj(b.1, t));
        (pa.0 + (pb.0 - pa.0) * g, pa.1 + (pb.1 - pa.1) * g, a.2 + (b.2 - a.2) * zk)
    }

    /// Lo scossone (schianto, fulmine, arrivo).
    pub(crate) fn scossa(&self, t: f64) -> f64 {
        let has = |f: fn(&Role) -> bool| self.racers.iter().any(|r| f(&r.role));
        [(5.0, 7.0, has(|r| matches!(r, Role::Crash(_)))), (6.5, 9.0, has(|r| *r == Role::Zap)), (FIN, 6.0, true)]
            .iter()
            .filter(|(t0, _, on)| *on && t > *t0 && t < t0 + 0.45)
            .map(|(t0, a, _)| a * (1.0 - (t - t0) / 0.45))
            .sum()
    }
}

/// Posizione sulla traiettoria al tempo `t`: tratto, corsia.
pub(crate) fn kf(k: &[[f64; 3]], t: f64) -> (f64, f64) {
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

/// Strada percorsa (tratti): parte, va, frena dopo l'arrivo.
pub fn dist(t: f64) -> f64 {
    let a = t.clamp(3.4, 4.4) - 3.4;
    let b = t.clamp(4.4, 14.4) - 4.4;
    let d = t.clamp(14.4, 15.4) - 14.4;
    V * (a * a / 2.0 + b + d - d * d / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_drop_crashes_first_then_the_bolt() {
        use Role::*;
        assert_eq!(roles(2), [Lead(0), Lead(1)]);
        assert_eq!(roles(4), [Lead(0), Lead(1), Lead(2), Chute]);
        assert_eq!(roles(5), [Lead(0), Lead(1), Lead(2), Chute, Zap]);
        assert_eq!(roles(9)[5..], [Crash(0), Crash(1), Crash(2), Crash(3)]);
        assert_eq!(roles(40).len(), MAX_CARS);
    }

    #[test]
    fn warp_slows_and_freezes() {
        let r = Race::new(7);
        assert_eq!(r.warp(2.0), (2.0, false));
        // dentro lo schianto: un terzo della velocità
        let (t, f) = r.warp(4.95 + 0.33);
        assert!((t - (4.95 + 0.33 * 0.33)).abs() < 1e-6 && !f);
        // fermo immagine sull'arrivo
        let (t, f) = r.warp(r.real_of(FIN) + 0.45);
        assert!((t - FIN).abs() < 1e-6 && f);
        // real_of è l'inversa
        for t in [1.0, 5.2, 6.7, 9.0, 13.6, 14.1, 16.0] {
            assert!((r.warp(r.real_of(t)).0 - t).abs() < 1e-6, "{t}");
        }
        // senza schianti e fulmine la scena è più corta
        assert!(Race::new(3).real_of(END) < r.real_of(END));
    }

    #[test]
    fn road_starts_and_stops() {
        assert_eq!(dist(0.0), 0.0);
        assert!(dist(10.0) > dist(5.0));
        assert!((dist(16.0) - dist(15.4)).abs() < 1e-9);
    }

    #[test]
    fn winner_is_ahead_at_the_line_for_every_size() {
        for n in 2..=MAX_CARS {
            let r = Race::new(n);
            let x = |i: usize| kf(&r.racers[i].k, FIN).0;
            assert!(x(0) > x(1), "{n}");
            assert!(n < 3 || x(1) > x(2), "{n}");
            for rc in r.racers.iter().skip(3) {
                assert!(kf(&rc.k, FIN).0 < 0.0, "{n} {:?}", rc.role);
            }
            // griglia: tutti dentro l'inquadratura
            assert!(r.racers.iter().all(|x| (0.079..=0.801).contains(&x.k[0][1])));
            let mut t = 0.0;
            while t < 20.0 {
                let (x, l, z) = r.cam(t);
                assert!(x.is_finite() && l.is_finite() && (0.99..=2.71).contains(&z), "{n} {t} {z}");
                t += 0.05;
            }
        }
    }
}
