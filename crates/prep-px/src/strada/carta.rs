//! Tutto il tratto visto dall'alto: la forma vera, il terreno ai lati, le città coi nomi e dove
//! sono tutti. Il fondo si disegna una volta e si riusa a ogni quadro.

use super::cartelli::{BLU, VERDE};
use super::colori::Terreno;
use super::costa::{Pianta, LAGO, MARE};
use super::dati::Via;
use super::testo::{accorcia, insegna, largo, largo3, scrivi, scrivi3};
use super::{Mezzo, Strada};
use crate::canvas::Frame;
use crate::draw::{draw_all, skin_item, Cache, Drawn, SkinOpt};
use crate::js::hash;
use crate::scene::{h2, tint, Camera};
use crate::sol::{mix, PI};

pub struct Carta {
    fondo: Frame,
    /// un punto ogni `passo` metri, in pixel, con la direzione
    punti: Vec<[f64; 3]>,
    passo: f64,
    /// larghezza minima dei mezzi sullo schermo
    s: f64,
}

/// Bordo libero attorno alla strada.
const MARGINE: [f64; 4] = [26.0, 26.0, 26.0, 40.0]; // sinistra, destra, sopra, sotto

impl Carta {
    pub fn new(st: &Strada, w: usize, h: usize) -> Carta {
        Carta::fatta(st, w, h, true)
    }

    /// `nomi`: coi nomi dei paesi e la rosa dei venti, o muta (per l'arrivo).
    pub fn fatta(st: &Strada, w: usize, h: usize, nomi: bool) -> Carta {
        let n = 420usize;
        let g = &st.geo;
        let gr: Vec<[f64; 2]> = (0..=n).map(|i| g.at(g.l * i as f64 / n as f64)).map(|p| [p.x, p.y]).collect();
        // si gira perché l'arrivo stia in alto (schermo stretto) o a destra (largo)
        let (a, b) = (gr[0], gr[n]);
        let dir = (b[1] - a[1]).atan2(b[0] - a[0]);
        let gira = if h >= w { PI / 2.0 - dir } else { -dir };
        // a passi di 45 gradi il nord resta facile da capire
        let gira = (gira / (PI / 4.0)).round() * (PI / 4.0);
        let (sn, cs) = gira.sin_cos();
        let ruota = |p: [f64; 2]| [p[0] * cs - p[1] * sn, -(p[0] * sn + p[1] * cs)];
        let r: Vec<[f64; 2]> = gr.iter().map(|p| ruota(*p)).collect();
        let lim = r.iter().fold([1e18, -1e18, 1e18, -1e18], |m: [f64; 4], p| {
            [m[0].min(p[0]), m[1].max(p[0]), m[2].min(p[1]), m[3].max(p[1])]
        });
        // senza nomi è la scena dell'arrivo: in alto c'è il titolo
        let sopra = MARGINE[2] + if nomi { 0.0 } else { 34.0 };
        let (lw, lh) = (w as f64 - MARGINE[0] - MARGINE[1], h as f64 - sopra - MARGINE[3]);
        let sc = (lw / (lim[1] - lim[0]).max(1.0)).min(lh / (lim[3] - lim[2]).max(1.0));
        let ox = MARGINE[0] + (lw - (lim[1] - lim[0]) * sc) / 2.0 - lim[0] * sc;
        let oy = sopra + (lh - (lim[3] - lim[2]) * sc) / 2.0 - lim[2] * sc;
        let mut punti: Vec<[f64; 3]> = r.iter().map(|p| [p[0] * sc + ox, p[1] * sc + oy, 0.0]).collect();
        for i in 0..=n {
            let (p, q) = (punti[i.saturating_sub(2)], punti[(i + 2).min(n)]);
            punti[i][2] = (q[1] - p[1]).atan2(q[0] - p[0]);
        }
        let mut c = Carta { fondo: Frame::new(w, h), punti, passo: st.t.m / n as f64, s: 0.40 };
        match st.t.pianta.clone() {
            Some(p) => c.pianta(st, &p, |x, y| {
                // dal pixel al posto vero (metri)
                let (a, b) = ((x - ox) / sc, -(y - oy) / sc);
                [a * cs + b * sn, -a * sn + b * cs]
            }),
            None => c.terreno(st),
        }
        c.strada(st);
        if nomi {
            c.nomi(st, [sn, cs]);
        }
        c
    }

    /// Da giorno a sera; le luci si prendono dalla stessa carta di notte.
    pub fn sera(&mut self, notte: &Carta) {
        for (p, n) in self.fondo.px.iter_mut().zip(&notte.fondo.px) {
            let v = |c: u32, k: u32| (c >> (8 * k) & 255) as f64;
            // i pixel del buffer sono rosso, verde, blu dal byte basso
            if v(*n, 0) > 200.0 && v(*n, 0) > v(*n, 2) + 50.0 {
                *p = *n;
                continue;
            }
            let g = |k: u32, m: f64, b: f64| ((v(*p, k) * m + b).min(255.0) as u32) << (8 * k);
            *p = *p & 0xff00_0000 | g(0, 0.46, 6.0) | g(1, 0.56, 10.0) | g(2, 0.74, 34.0);
        }
    }

    /// Il punto della carta al metro `m`.
    pub fn a(&self, m: f64) -> [f64; 3] {
        let k = (m / self.passo).clamp(0.0, (self.punti.len() - 1) as f64);
        let i = (k as usize).min(self.punti.len() - 2);
        let u = k - i as f64;
        let (p, q) = (self.punti[i], self.punti[i + 1]);
        [p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u, p[2]]
    }

    /// La zona com'è: costa, boschi, paesi e rilievi veri, coi colori medi del posto.
    fn pianta(&mut self, st: &Strada, p: &Pianta, vero: impl Fn(f64, f64) -> [f64; 2]) {
        // la geometria è in unità
        let vero = |x: f64, y: f64| vero(x, y).map(|v| v / super::geo::U);
        let (w, h) = (self.fondo.w, self.fondo.h);
        let ti = |c: u32| tint(c, st.sky);
        let media = |f: &dyn Fn(&super::colori::Tavolozza) -> u32| {
            let n = st.t.fondi.len().max(1);
            let mut v = [0u64; 3];
            for i in 0..n {
                let c = f(st.tavolozza(i));
                for (k, q) in v.iter_mut().enumerate() {
                    *q += (c >> (16 - 8 * k) & 255) as u64;
                }
            }
            v.iter().fold(0u32, |a, q| a << 8 | (q / n as u64) as u32)
        };
        let erba = mix(media(&|t| t.erba[1]), 0xd8d49a, 0.30);
        let campo = mix(media(&|t| t.campi[0]), 0xe4d6a0, 0.38);
        let bosco = media(&|t| t.chioma[1]);
        let a = |x: f64, y: f64| {
            let q = vero(x, y);
            p.acqua(q[0], q[1])
        };
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let q = vero(fx, fy);
                let nz = h2(x as f64, y as f64);
                let col = if p.acqua(q[0], q[1]) > 0.5 {
                    // la riva: un filo chiaro, acqua bassa, poi fonda
                    let giro = |r: f64| {
                        (0..8).any(|i| {
                            let (s, c) = (i as f64 * PI / 4.0).sin_cos();
                            a(fx + c * r, fy + s * r) <= 0.5
                        })
                    };
                    if giro(1.0) {
                        0xb4e2e0
                    } else if giro(3.2) {
                        0x7cc8d2
                    } else if giro(7.0) {
                        0x58b0cc
                    } else {
                        // qualche onda, tutte uguali e in file sfalsate
                        let r = (y / 7) as i64;
                        let u = (x as i64 + r * 11) % 26;
                        if y % 7 == 3 && u < 4 && h2(((x as i64 + r * 11) / 26) as f64, r as f64) > 0.55 {
                            0x6ebcd4
                        } else {
                            0x4a9fc4
                        }
                    }
                } else {
                    let mut k = p.cosa(q[0], q[1]);
                    // una cella di mare rimasta di qua dalla linea liscia è terra
                    if k == MARE {
                        k = 1;
                    }
                    let riva =
                        [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().any(|d| a(fx + d.0, fy + d.1) > 0.5);
                    let base = match k {
                        _ if riva => 0xeedcab,
                        LAGO => 0x5aaecb,
                        3 => {
                            if h2((x / 2) as f64, (y / 2) as f64) > 0.7 {
                                mix(bosco, 0x10301a, 0.16)
                            } else {
                                bosco
                            }
                        }
                        2 => mix(bosco, erba, 0.55),
                        4 => 0xb4ac9c,
                        5 => {
                            // tetti a gruppi, con le vie in mezzo
                            if st.sky == crate::sol::Sky::Night {
                                // di notte i paesi sono le loro luci
                                if nz > 0.66 {
                                    crate::sol::EM | if nz > 0.86 { 0xffe9a8 } else { 0xf0a84a }
                                } else {
                                    0x8a7a68
                                }
                            } else if x % 4 == 3 || y % 4 == 3 {
                                0xe0d6bc
                            } else if h2((x / 4) as f64, (y / 4) as f64) > 0.5 {
                                0xc9785a
                            } else {
                                0xd9936c
                            }
                        }
                        1 => erba,
                        8 => {
                            if (x + y) % 4 == 0 && nz > 0.4 {
                                mix(bosco, campo, 0.45)
                            } else {
                                campo
                            }
                        }
                        _ => mix(campo, erba, if h2((x / 9) as f64, (y / 6) as f64) > 0.5 { 0.0 } else { 0.35 }),
                    };
                    // il sole da nord-ovest: versanti in luce e in ombra, a scatti
                    let passo = p.l / 96.0;
                    let pend = (p.quota(q[0] + passo, q[1] - passo) - p.quota(q[0] - passo, q[1] + passo)) * 10.0
                        / (passo * 2.8);
                    let o = (pend * 7.0).clamp(-1.0, 1.0);
                    let o = (o * 3.0).round() / 3.0;
                    if k == LAGO || riva {
                        base
                    } else if o > 0.0 {
                        mix(base, 0x24345c, 0.30 * o)
                    } else {
                        mix(base, 0xfff6d0, -0.26 * o)
                    }
                };
                // di notte resta un po' di sera: si deve capire dove si è passati
                let v = ti(col);
                self.fondo.px[y * w + x] = if st.sky == crate::sol::Sky::Night {
                    crate::canvas::blend(v, tint(col, crate::sol::Sky::Sunset), 0.3)
                } else {
                    v
                };
            }
        }
    }

    fn terreno(&mut self, st: &Strada) {
        let (w, h) = (self.fondo.w, self.fondo.h);
        let ti = |c: u32| tint(c, st.sky);
        for y in 0..h {
            for x in 0..w {
                // bordi delle macchie mossi
                let mo = |k: f64| (h2((x as f64 / k).floor(), (y as f64 / k).floor()) - 0.5) * k * 1.4;
                let (px, py) = (x as f64 + 0.5 + mo(5.0), y as f64 + 0.5 + mo(3.0));
                let (mut best, mut k) = (1e18, 0);
                for (i, p) in self.punti.iter().enumerate().step_by(2) {
                    let d = (p[0] - px).powi(2) + (p[1] - py).powi(2);
                    if d < best {
                        (best, k) = (d, i);
                    }
                }
                let p = self.punti[k];
                let sin = (px - p[0]) * p[2].sin() - (py - p[1]) * p[2].cos() > 0.0;
                let d = best.sqrt();
                // allontanandosi si pesca più in là lungo la strada: macchie larghe, non raggi
                let q = h2((x as f64 / 9.0).floor() + 3.0, (y as f64 / 7.0).floor());
                let m = (k as f64 + (q - 0.5) * d * 0.3) * self.passo;
                let (f, ter) = st.fondo(st.u(m.clamp(0.0, st.t.m)), sin);
                let tav = st.tavolozza(f);
                let nz = h2(x as f64, y as f64);
                let col = match ter {
                    Terreno::Bosco | Terreno::Macchia => {
                        // chiome a ciuffi di due pixel, poco contrasto
                        let n2 = h2((x / 2) as f64, (y / 2) as f64);
                        let c = tav.chioma[1];
                        if n2 > 0.75 {
                            mix(c, tav.chioma[0], 0.45)
                        } else if n2 < 0.3 {
                            mix(c, tav.chioma[2], 0.45)
                        } else {
                            c
                        }
                    }
                    Terreno::Campi | Terreno::Vigna | Terreno::Ulivi => {
                        // campi vicini di colore: a questa distanza si fondono
                        let c = mix(tav.campi[(q * 17.0) as usize % tav.campi.len()], tav.erba[1], 0.45);
                        if nz > 0.9 {
                            mix(c, 0x000000, 0.06)
                        } else {
                            c
                        }
                    }
                    Terreno::Paese | Terreno::Citta | Terreno::Industria => {
                        // tetti fitti vicino alla strada, poi campagna
                        let c = h2((x / 3) as f64, (y / 3) as f64);
                        let bordo = x % 3 == 2 || y % 3 == 2;
                        if d < 34.0 * (0.5 + q) && c > 0.25 {
                            if bordo {
                                0xb8b0a0
                            } else if c > 0.7 {
                                tav.tetti[1]
                            } else {
                                tav.tetti[0]
                            }
                        } else {
                            tav.erba[1]
                        }
                    }
                    Terreno::Mare => tav.acqua[0],
                    _ => {
                        tav.erba[if nz > 0.88 {
                            0
                        } else if nz < 0.12 {
                            2
                        } else {
                            1
                        }]
                    }
                };
                // lontano dalla strada non sappiamo: tinta unita, più chiara
                let col = if d > 46.0 && h2(x as f64 + 9.0, y as f64) < (d - 46.0) / 40.0 {
                    mix(tav.erba[1], 0xc8c8a0, 0.25)
                } else {
                    col
                };
                self.fondo.px[y * w + x] = ti(col);
            }
        }
        // i fiumi veri attraversano la strada dove la attraversano davvero
        for q in
            st.t.segnali.iter().filter(|q| {
                q.k == "fiume" && (q.n.contains("Arno") || q.n.contains("Fiume") || q.n.contains("Scolmatore"))
            })
        {
            let p = self.a(q.s);
            let (sx, sy) = (-p[2].sin(), p[2].cos());
            let largo = if q.n.contains("Arno") { 2 } else { 1 };
            for j in -60i64..=60 {
                if hash(j as f64 * 3.0) < (j.abs() as f64 - 40.0) / 20.0 {
                    continue;
                }
                let k = j as f64;
                let o = ((k * 0.13 + q.s).sin() * 3.0 + (k * 0.05).sin() * 4.0) * (k.abs() / 20.0).min(1.0);
                let (x, y) = (p[0] + sx * k + p[2].cos() * o, p[1] + sy * k + p[2].sin() * o);
                self.fondo.rect(x as i64, y as i64, largo + 1, largo, ti(0x4a93b8));
            }
        }
    }

    fn strada(&mut self, st: &Strada) {
        let n = self.punti.len();
        for giro in 0..2 {
            for i in 0..n * 4 {
                let m = i as f64 * self.passo / 4.0;
                if m > st.t.m {
                    break;
                }
                let p = self.a(m);
                let (x, y) = (p[0].round() as i64, p[1].round() as i64);
                if giro == 0 {
                    self.fondo.rect(x - 2, y - 2, 5, 5, tint(0x22262e, st.sky));
                } else {
                    let q = st.qui(m);
                    let c = match q.via {
                        Via::Autostrada => VERDE,
                        Via::Superstrada | Via::Statale | Via::Provinciale => BLU,
                        _ => 0xf4f2ea,
                    };
                    let c = if q.via == Via::Autostrada {
                        0x22b06a
                    } else if c == BLU {
                        0x4a84e0
                    } else {
                        c
                    };
                    self.fondo.rect(x - 1, y - 1, 3, 3, c << 16 & 0xff0000 | c & 0xff00 | c >> 16 | 0xff000000);
                }
            }
        }
    }

    fn nomi(&mut self, st: &Strada, nord: [f64; 2]) {
        let ab = |c: u32| (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff | 0xff00_0000;
        let (w, h) = (self.fondo.w as i64, self.fondo.h as i64);
        // la rosa sta in basso a sinistra; se lì passa la strada, più su
        let vicina =
            |y: i64| self.punti.iter().any(|p| p[0] < 44.0 && p[1] > y as f64 - 20.0 && p[1] < y as f64 + 40.0);
        let ry = [h - 48, h / 2 - 14, 24].into_iter().find(|y| !vicina(*y)).unwrap_or(h - 48);
        let mut occupati: Vec<[i64; 4]> = vec![
            // la rosa, e quello che l'app ci mette sopra: posto, bollino LIVE, Segui/Mappa
            [0, ry, 28, ry + 28],
            [0, 0, 84, 20],
            [w - 72, 0, w, 28],
            [w - 72, h - 26, w, h],
        ];
        // partenza e arrivo per primi, poi i paesi, poi le uscite
        let mut voci: Vec<(f64, String, u8)> = vec![(0.0, insegna(&st.t.da), 0), (st.t.m, insegna(&st.t.a), 0)];
        for (tipo, k) in [(1u8, "localita"), (2, "uscita"), (3, "casello")] {
            for q in st.t.segnali.iter().filter(|q| q.k == k && !q.n.is_empty() && q.n.len() < 22) {
                let n = insegna(&q.n);
                if !voci.iter().any(|v| v.1 == n || (v.0 - q.s).abs() < 900.0)
                    && n != "AUTOSTRADA"
                    && !n.starts_with("ADS")
                    && !n.contains("SERVIZIO")
                {
                    voci.push((q.s, n, tipo));
                }
            }
        }
        for (m, n, tipo) in voci {
            let p = self.a(m);
            let grande = tipo == 0;
            let n = accorcia(&n, if grande { 114 } else { 88 }, if grande { largo } else { largo3 });
            let (tw, th) = if grande { (largo(&n) + 6, 11) } else { (largo3(&n) + 4, 8) };
            let (x, y) = (p[0].round() as i64, p[1].round() as i64);
            let posti = [
                // il nome d'arrivo sotto al suo punto, anche contro il bordo
                if grande {
                    ((x - tw / 2).clamp(2, (w - tw - 2).max(2)), y + 12 - th / 2)
                } else {
                    (x + 8, y - th / 2)
                },
                (x + 8, y - th / 2),
                (x - 8 - tw, y - th / 2),
                (x - tw / 2, y - 14 - th / 2),
                (x - tw / 2, y + 12 - th / 2),
                (x + 12, y - 12),
                (x - 12 - tw, y + 8),
            ];
            let libero = |a: i64, b: i64| {
                a >= 2
                    && b >= 2
                    && a + tw <= w - 2
                    && b + th <= h - 2
                    && !occupati.iter().any(|o| a < o[2] + 2 && a + tw + 2 > o[0] && b < o[3] + 2 && b + th + 2 > o[1])
                    && !self.punti.iter().any(|p| {
                        p[0] > (a - 3) as f64
                            && p[0] < (a + tw + 3) as f64
                            && p[1] > (b - 3) as f64
                            && p[1] < (b + th + 3) as f64
                    })
            };
            let scelto = posti.into_iter().find(|p| libero(p.0, p.1));
            let Some((a, b)) =
                scelto
                    .or(grande
                        .then(|| ((x - tw / 2).clamp(2, (w - tw - 2).max(2)), (y + 8).clamp(2, (h - th - 2).max(2)))))
            else {
                continue;
            };
            occupati.push([a, b, a + tw, b + th]);
            self.fondo.rect(a, b, tw, th, ab(if tipo == 2 || tipo == 3 { VERDE } else { 0xf8f7f0 }));
            let ink = ab(if tipo >= 2 { 0xf8f7f0 } else { 0x1a1a1e });
            if grande {
                scrivi(&mut self.fondo, &n, a + 3, (b + 2) as f64, ink, 1, 0.0);
                self.fondo.pell(p[0], p[1], 4.0, 4.0, ab(0x1a1a1e), 1.0, None);
                self.fondo.pell(p[0], p[1], 3.0, 3.0, ab(if m == 0.0 { 0xf8f7f0 } else { 0xff5a4a }), 1.0, None);
            } else {
                scrivi3(&mut self.fondo, &n, a + 2, b as f64 + 1.5, ink, 0.0);
                self.fondo.rect(x - 1, y - 1, 3, 3, ab(0x1a1a1e));
            }
        }
        // la rosa: la punta rossa guarda il nord
        let (cx, cy) = (14.0, ry as f64 + 14.0);
        self.fondo.pell(cx, cy, 11.0, 11.0, ab(0x0d1220), 1.0, None);
        let (dx, dy) = (-nord[0], -nord[1]);
        let pt = |k: f64, l: f64| [cx + dx * k - dy * l, cy + dy * k + dx * l];
        self.fondo.pfill(&[pt(10.0, 0.0), pt(4.0, 3.4), pt(4.0, -3.4)], ab(0xff5a4a), 1.0, false);
        scrivi(
            &mut self.fondo,
            "N",
            (cx - dx * 2.0).round() as i64 - 2,
            (cy - dy * 2.0 - 3.0).round(),
            ab(0xf6f7fb),
            1,
            0.0,
        );
    }

    /// La carta coi mezzi sopra; chi guarda è cerchiato.
    pub fn disegna(&self, st: &Strada, fr: &mut Frame, cache: &mut Cache, mezzi: &[Mezzo], t: f64) -> Vec<Drawn> {
        fr.px.copy_from_slice(&self.fondo.px);
        self.sopra(st, fr, cache, mezzi, t)
    }

    /// Solo i mezzi, su quello che c'è già.
    pub fn sopra(&self, st: &Strada, fr: &mut Frame, cache: &mut Cache, mezzi: &[Mezzo], t: f64) -> Vec<Drawn> {
        cache.begin_frame();
        let cam = Camera::new(0.0, 0.0, 0.0, 0.0, 1e7, 1.0, fr.w, fr.h, -PI / 2.0, 0.96, 0.0, None);
        let mut items = vec![];
        let mut messi: Vec<[f64; 2]> = vec![];
        for (i, m) in mezzi.iter().enumerate() {
            let p = self.a(m.m);
            // chi è nello stesso punto si scosta di lato, a turno: di lato rispetto al viaggio, non
            // alla curva di quel punto, se no uno sembrerebbe più avanti di un altro
            let (a, b) = (self.a((m.m - st.t.m * 0.12).max(0.0)), self.a((m.m + st.t.m * 0.12).min(st.t.m)));
            let di = (b[1] - a[1]).atan2(b[0] - a[0]);
            let mut q = [p[0], p[1]];
            for k in 0..6 {
                if !messi.iter().any(|o| (o[0] - q[0]).hypot((o[1] - q[1]) * 1.3) < 15.0) {
                    break;
                }
                let d = (k / 2 + 1) as f64 * 17.0 * if k % 2 == 0 { 1.0 } else { -1.0 };
                q = [p[0] - di.sin() * d, p[1] + di.cos() * d];
            }
            // nessuno esce dal foglio
            let q = [q[0].clamp(12.0, (fr.w as f64 - 12.0).max(12.0)), q[1].clamp(14.0, (fr.h as f64 - 8.0).max(14.0))];
            messi.push(q);
            if q != [p[0], p[1]] {
                fr.line(p[0], p[1], q[0], q[1], 0xff1e_1a1a, 0.8, false);
            }
            if m.me {
                let r = 11.0 + (t * 3.0).sin();
                fr.pell(q[0], q[1] - 1.0, r, r * 0.8, 0xffff_ffff, 0.85, None);
            }
            let o = SkinOpt {
                skin: m.skin,
                c: m.c,
                v: m.v,
                i: i as u32,
                s: Some(self.s),
                fr: Some(0),
                at: Some((q[0], q[1] + 4.0)),
                gat: Some((q[0], q[1] + 4.0)),
                tag: m.tag,
                ..Default::default()
            };
            if let Some(mut it) = skin_item(&cam, 0.0, 0.0, 0.0, -p[2], o) {
                it.d = 1e6 - q[1] + if m.me { -1e4 } else { 0.0 };
                items.push(it);
            }
        }
        draw_all(fr, &st.world, &cam, cache, &mut items, t)
    }
}

/// Dove si ferma ognuno: i metri fatti davvero; chi sarebbe addosso a un altro si ferma appena
/// dietro, che si vedano tutti.
pub fn in_fila(fatti: &[f64], gap: f64) -> Vec<f64> {
    let mut ordine: Vec<usize> = (0..fatti.len()).collect();
    ordine.sort_by(|a, b| fatti[*b].total_cmp(&fatti[*a]));
    let mut o = fatti.to_vec();
    for w in ordine.windows(2) {
        o[w[1]] = o[w[1]].min(o[w[0]] - gap).max(0.0);
    }
    o
}

/// Che punto della strada è, dopo `fatti` metri di avanti e indietro: metro, e se si sta tornando.
pub fn avanti_e_indietro(fatti: f64, m: f64) -> (f64, bool) {
    let giro = fatti.max(0.0).rem_euclid(2.0 * m);
    if giro > m {
        (2.0 * m - giro, true)
    } else {
        (giro, false)
    }
}

impl Carta {
    /// Quanti metri di strada fanno un pixel di carta.
    fn metri(&self) -> f64 {
        let l: f64 = self.punti.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        self.passo * (self.punti.len() - 1) as f64 / l.max(1.0)
    }

    /// La distanza fra un mezzo e il successivo quando vanno in fila (metri).
    pub fn passo_fila(&self) -> f64 {
        24.0 * self.metri()
    }

    /// Dopo `fatti` metri: posto sulla carta e direzione. Si va da una parte e si torna dall'altra,
    /// come in strada: chi torna incrocia chi arriva; in fondo si gira.
    fn corsia(&self, fatti: f64, m: f64) -> [f64; 3] {
        let (s, torna) = avanti_e_indietro(fatti, m);
        let px = self.metri();
        let g = 9.0 * px;
        let fondo = if s > m / 2.0 {
            m - s
        } else if fatti > m {
            s
        } else {
            1e18
        };
        // in fondo si gira largo, che chi torna non passi sopra a chi arriva
        let u = (fondo / g).min(1.0);
        let u = (u * (2.0 - u)).sqrt();
        let largo = 6.0 + 5.0 * (1.0 - ((fondo / px - 14.0) / 26.0).clamp(0.0, 1.0));
        let lato = if torna { -largo } else { largo } * u;
        // la direzione media, che un mezzo non tremi a ogni curva
        let (a, b) = (self.a((s - g).max(0.0)), self.a((s + g).min(m)));
        let h = (b[1] - a[1]).atan2(b[0] - a[0]);
        let p = self.a(s);
        let verso = if s > m / 2.0 { PI / 2.0 * (1.0 - u) } else { -PI / 2.0 * (1.0 - u) };
        let giro = if torna { PI - verso } else { verso };
        [p[0] - h.sin() * lato, p[1] + h.cos() * lato, h + giro]
    }

    /// La squadra in fila indiana: ogni mezzo coi metri fatti fin lì, avanti e indietro. Restituisce
    /// dove sta ognuno sulla carta.
    pub fn fila(
        &self,
        st: &Strada,
        fr: &mut Frame,
        cache: &mut Cache,
        mezzi: &[(usize, Mezzo)],
        t: f64,
    ) -> Vec<(usize, [f64; 2])> {
        cache.begin_frame();
        let cam = Camera::new(0.0, 0.0, 0.0, 0.0, 1e7, 1.0, fr.w, fr.h, -PI / 2.0, 0.96, 0.0, None);
        let (mut items, mut dove) = (vec![], vec![]);
        for (i, m) in mezzi {
            let p = self.corsia(m.m, st.t.m);
            let q = [p[0].clamp(11.0, (fr.w as f64 - 11.0).max(11.0)), p[1].clamp(12.0, (fr.h as f64 - 8.0).max(12.0))];
            dove.push((*i, q));
            if m.me {
                let r = 11.0 + (t * 3.0).sin();
                fr.pell(q[0], q[1] - 1.0, r, r * 0.8, 0xffff_ffff, 0.85, None);
            }
            let at = Some((q[0], q[1] + 4.0));
            let o = SkinOpt {
                skin: m.skin,
                c: m.c,
                v: m.v,
                i: *i as u32,
                s: Some(0.36),
                fr: Some(0),
                at,
                gat: at,
                tag: m.tag,
                ..Default::default()
            };
            if let Some(mut it) = skin_item(&cam, 0.0, 0.0, 0.0, -p[2], o) {
                it.d = 1e6 - q[1];
                items.push(it);
            }
        }
        draw_all(fr, &st.world, &cam, cache, &mut items, t);
        dove
    }

    /// I nomi accanto ai mezzi, dalla parte dove c'è posto.
    pub fn nomina(&self, fr: &mut Frame, dove: &[(usize, [f64; 2])], nome: impl Fn(usize) -> String) {
        let ab = crate::canvas::rgb;
        let mut messi: Vec<[i64; 3]> = Vec::new();
        for (i, p) in dove {
            let n = insegna(&nome(*i));
            let l = largo3(&n) + 4;
            let (px, py) = (p[0].round() as i64, p[1].round() as i64 - 4);
            let [x, y] = posto_nome([px, py], l, [fr.w as i64, fr.h as i64], &messi);
            messi.push([x, y, l]);
            fr.rect(x, y, l, 8, ab(0x10141f));
            scrivi3(fr, &n, x + 2, y as f64 + 1.5, ab(0xf8f7f0), 0.0);
        }
    }

    /// La carta del giorno: tutti in fila, ognuno coi metri fatti (oltre la meta si torna).
    pub fn giorno(
        &self,
        st: &Strada,
        fr: &mut Frame,
        cache: &mut Cache,
        mezzi: &[Mezzo],
        t: f64,
    ) -> Vec<(usize, [f64; 2])> {
        fr.px.copy_from_slice(&self.fondo.px);
        let posti = in_fila(&mezzi.iter().map(|m| m.m).collect::<Vec<_>>(), self.passo_fila());
        let g: Vec<_> =
            mezzi.iter().zip(posti).enumerate().map(|(i, (m, p))| (i, Mezzo { m: p, ..m.clone() })).collect();
        self.fila(st, fr, cache, &g, t)
    }

    /// La strada del ritorno: un filo celeste sulla corsia di chi torna, fin dove è arrivato il primo.
    pub fn ritorno(&self, st: &Strada, fr: &mut Frame, fatti: f64) {
        let m = st.t.m;
        let passo = self.metri() * 0.5;
        let mut s = m;
        while s < fatti.min(2.0 * m) {
            let p = self.a(2.0 * m - s);
            let p = [p[0] + p[2].sin() * 3.0, p[1] - p[2].cos() * 3.0];
            fr.rect(p[0].round() as i64, p[1].round() as i64, 2, 2, crate::canvas::rgb(0x9ff0ff));
            s += passo;
        }
    }

    /// La carta senza mezzi, con la strada accesa fino al metro `testa`; con `spenta` il resto
    /// si vede buio e i paesi si accendono al passaggio.
    pub fn accendi(&self, st: &Strada, fr: &mut Frame, testa: f64, t: f64, spenta: bool) {
        fr.px.copy_from_slice(&self.fondo.px);
        let ab = crate::canvas::rgb;
        let n = self.punti.len() * 3;
        let m = |i: usize| i as f64 * self.passo / 3.0;
        for giro in 0..3 {
            for i in 0..n {
                let s = m(i);
                if s > st.t.m {
                    break;
                }
                let p = self.a(s);
                let (x, y) = (p[0].round() as i64, p[1].round() as i64);
                if s > testa {
                    if spenta && giro == 0 {
                        fr.rect(x - 1, y - 1, 3, 3, ab(0x4a5468));
                    }
                    continue;
                }
                // appena accesa è bianca, poi oro; ogni tanto passa un bagliore
                let fresca = (1.0 - (testa - s) / (st.t.m * 0.09)).clamp(0.0, 1.0);
                let onda = if testa >= st.t.m && spenta {
                    (1.0 - ((s / st.t.m - (t * 0.32).fract() * 1.3 + 0.1).abs() * 14.0)).max(0.0)
                } else {
                    0.0
                };
                match giro {
                    0 => fr.pell(p[0], p[1], 6.0 + 3.0 * fresca, 6.0 + 3.0 * fresca, ab(0xffa83a), 0.045, None),
                    1 => fr.rect(x - 1, y - 1, 3, 3, ab(0xff9a2a)),
                    _ => fr.rect(
                        x,
                        y,
                        if fresca + onda > 0.4 { 2 } else { 1 },
                        if fresca + onda > 0.4 { 2 } else { 1 },
                        ab(mix(0xffe07a, 0xffffff, (fresca + onda).min(1.0))),
                    ),
                }
            }
        }
        if !spenta {
            return;
        }
        // i paesi si accendono al passaggio
        for q in st.t.segnali.iter().filter(|q| q.k == "localita") {
            let e = (testa - q.s) / (st.t.m * 0.05);
            if e > 0.0 {
                let p = self.a(q.s);
                if e < 1.0 {
                    fr.pell(p[0], p[1], 3.0 + 9.0 * e, 3.0 + 9.0 * e, ab(0xfff0b0), 0.5 * (1.0 - e), None);
                }
                fr.rect(p[0].round() as i64 - 1, p[1].round() as i64 - 1, 3, 3, ab(0xffffff));
            }
        }
    }
}

/// Il nome sotto un mezzo della carta.
pub fn etichetta(fr: &mut Frame, d: &Drawn, nome: &str) {
    let n = insegna(nome);
    let (x0, _, x1, y1) = d.bounds();
    let w = largo3(&n);
    let x = ((x0 + x1 - w) / 2).clamp(2, (fr.w as i64 - w - 2).max(2));
    fr.rect_a(x - 2, y1 + 1, w + 4, 8, crate::canvas::rgb(0x0d1220), 0.8);
    scrivi3(fr, &n, x, (y1 + 2) as f64, crate::canvas::rgb(0xf6f7fb), 0.0);
}

/// Dove va un cartellino lungo `l`: a destra del mezzo, a sinistra, sotto o sopra; mai fuori dal
/// disegno, e se si può non sopra un altro nome.
fn posto_nome([px, py]: [i64; 2], l: i64, [w, h]: [i64; 2], messi: &[[i64; 3]]) -> [i64; 2] {
    let dentro = |x: i64| x.clamp(1, (w - l - 1).max(1));
    let mezzo = dentro(px - l / 2);
    let posti = [[px + 13, py], [px - 13 - l, py], [mezzo, py + 14], [mezzo, py - 16]];
    let sta = |p: &[i64; 2]| p[0] == dentro(p[0]) && p[1] >= 1 && p[1] + 9 < h;
    let libero = |p: &[i64; 2]| !messi.iter().any(|m| p[0] < m[0] + m[2] && m[0] < p[0] + l && (p[1] - m[1]).abs() < 9);
    posti.iter().find(|p| sta(p) && libero(p)).or_else(|| posti.iter().find(|p| sta(p))).copied().unwrap_or([mezzo, py])
}

#[cfg(test)]
mod tests {
    use super::{avanti_e_indietro, posto_nome};

    #[test]
    fn i_nomi_restano_nel_disegno() {
        let q = [100, 80];
        assert_eq!(posto_nome([20, 40], 30, q, &[]), [33, 40]);
        assert_eq!(posto_nome([80, 40], 30, q, &[]), [37, 40]);
        // né a destra né a sinistra: sotto, tutto intero
        assert_eq!(posto_nome([50, 40], 70, q, &[]), [15, 54]);
        assert_eq!(posto_nome([95, 75], 90, q, &[]), [9, 59]);
        // destra già presa da un altro nome
        assert_eq!(posto_nome([50, 40], 30, q, &[[60, 42, 30]]), [7, 40]);
    }

    #[test]
    fn chi_arriva_torna_indietro() {
        assert_eq!(avanti_e_indietro(-5.0, 100.0), (0.0, false));
        assert_eq!(avanti_e_indietro(60.0, 100.0), (60.0, false));
        assert_eq!(avanti_e_indietro(100.0, 100.0), (100.0, false));
        assert_eq!(avanti_e_indietro(130.0, 100.0), (70.0, true));
        assert_eq!(avanti_e_indietro(210.0, 100.0), (10.0, false));
    }

    #[test]
    fn nomi_lunghi_su_tela_stretta_non_vanno_in_panic() {
        let j = r#"{"v":1,"da":"Località Molto Lunga Uno","a":"Località Molto Lunga Due","m":1000,
            "x":[0,500,1000],"y":[0,100,0],"pezzi":[{"da":0,"a":1000,"t":"statale","c":1,"lim":70}]}"#;
        let t = super::super::Tratto::da_json(j).unwrap();
        let st = super::super::Strada::new(t, crate::sol::Sky::Day, super::super::Stagione::Estate);
        let c = super::Carta::new(&st, 120, 120);
        let mut fr = crate::canvas::Frame::new(120, 120);
        let mut cache = crate::draw::Cache::default();
        let _ = c.disegna(&st, &mut fr, &mut cache, &[], 0.0);
    }
}
