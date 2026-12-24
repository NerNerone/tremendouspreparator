//! Le cose costruite sulla strada: guardrail, spartitraffico, barriere antirumore, gallerie,
//! portali, caselli, distributori. Piani e scatole in vera prospettiva.

use super::geo::{Geo, U};
use super::muri::{filo, luce, riempi, scritta, Piano, DRITTO};
use crate::canvas::Frame;
use crate::draw::{Cache, Pezzo};
use crate::js::{hash, modp};
use crate::scene::{h2, Camera};
use crate::sol::{shade, Sky, EM, V3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trama {
    Guardrail,
    Cemento,
    /// pannelli antirumore: metallo sotto, trasparenti sopra
    Fono,
    /// parapetto di un ponte
    Parapetto,
    Parete,
    /// la montagna sopra la galleria
    Monte,
    Soffitto,
    /// l'imbocco visto di fronte: mezza larghezza del foro
    Imbocco(f64),
    /// muretto di sassi
    Muretto,
    Tinta(u32),
}

/// Un muro: un piano con la sua trama. `s0` = progressiva dell'inizio (le trame non saltano).
#[derive(Clone, Debug)]
pub struct Muro {
    pub q: Piano,
    pub t: Trama,
    pub s0: f64,
    pub verde: [u32; 3],
}

/// Il piano verticale fra `s0` e `s1` a distanza `d`, da quota `z0` a `z1`.
pub fn parete(g: &Geo, s0: f64, s1: f64, d: f64, z0: f64, z1: f64) -> Piano {
    parete2(g, s0, s1, [d, d], z0, z1)
}

/// Come [`parete`], ma non parallela alla strada: la distanza cambia da un capo all'altro.
pub fn parete2(g: &Geo, s0: f64, s1: f64, d: [f64; 2], z0: f64, z1: f64) -> Piano {
    let (a, b) = (g.pt(s0, d[0]), g.pt(s1, d[1]));
    let l = (b.x - a.x).hypot(b.y - a.y).max(0.01);
    Piano {
        o: [a.x, a.y, z0],
        u: [(b.x - a.x) / l, (b.y - a.y) / l, 0.0],
        v: [0.0, 0.0, 1.0],
        lu: l,
        lv: z1 - z0,
        ..DRITTO
    }
}

impl Pezzo for Muro {
    fn disegna(&self, fr: &mut Frame, c: &Camera, _: &mut Cache, sky: Sky) {
        let (q, s0) = (&self.q, self.s0);
        let nero = luce(0x2c2a2c, sky);
        match self.t {
            Trama::Guardrail => {
                riempi(fr, c, sky, q, |u, v, _| {
                    let post = modp(s0 + u, 48.0) < 2.4;
                    if v < 4.4 {
                        return if post { 0x7d8590 } else { 0 };
                    }
                    if v > 8.2 || v < 5.2 {
                        0xd6dade
                    } else if v > 6.0 && v < 7.4 {
                        0x8e96a0
                    } else {
                        0xb8bec6
                    }
                });
                filo(fr, c, q.p(0.0, q.lv), q.p(q.lu, q.lv), luce(0x6a727c, sky));
            }
            Trama::Cemento => {
                riempi(fr, c, sky, q, |u, v, _| {
                    if v > q.lv - 1.6 {
                        0xe4e0d6
                    } else if modp(s0 + u, 72.0) < 1.2 {
                        0x8a877e
                    } else if v < 3.0 {
                        0xa19d92
                    } else {
                        0xc4c0b4
                    }
                });
            }
            Trama::Parapetto => {
                riempi(fr, c, sky, q, |u, v, _| {
                    if v < 5.0 || modp(s0 + u, 48.0) < 2.4 && v < 13.0 {
                        0xb4b0a6
                    } else if v > 12.0 || (v > 8.0 && v < 9.4) {
                        0x9aa4b0
                    } else {
                        0
                    }
                });
            }
            Trama::Fono => {
                let h = q.lv;
                riempi(fr, c, sky, q, |u, v, _| {
                    if modp(s0 + u, 48.0) < 2.6 {
                        return 0x5c6a66;
                    }
                    if v > h - 2.0 {
                        return 0xd8dcd8;
                    }
                    if v < h * 0.55 {
                        return if modp(v, 4.0) < 1.0 { 0x5f8a72 } else { 0x74a088 };
                    }
                    if modp(v + (s0 + u) * 0.6, 40.0) < 5.0 {
                        0xd4ecee
                    } else {
                        0xa8cdd4
                    }
                });
                filo(fr, c, q.p(0.0, h), q.p(q.lu, h), nero);
            }
            Trama::Parete => {
                riempi(fr, c, sky, q, |u, v, _| {
                    let s = s0 + u;
                    if v > 76.0 && v < 80.0 && modp(s, 96.0) < 60.0 {
                        return EM | 0xffdf9a;
                    }
                    if v < 5.0 {
                        return EM | 0x4c4a48;
                    }
                    if v < 40.0 {
                        // pannelli chiari che riflettono
                        return EM | if modp(s, 48.0) < 1.2 || (v - 22.0).abs() < 0.8 { 0x9a917c } else { 0xc2b89e };
                    }
                    // luce calda che si spegne verso l'alto e fra una lampada e l'altra
                    let l = (modp(s - 30.0, 96.0) - 48.0).abs();
                    EM | if v > 62.0 && l > 22.0 { 0x9a8662 } else { 0x75684f }
                });
            }
            Trama::Soffitto => {
                riempi(fr, c, sky, q, |u, v, _| {
                    let s = s0 + u;
                    let m = (v - q.lv / 2.0).abs();
                    if (m - q.lv * 0.22).abs() < 2.6 && modp(s, 96.0) < 60.0 {
                        EM | 0xffe7ae
                    } else if modp(s, 48.0) < 1.6 {
                        EM | 0x4a4438
                    } else {
                        EM | 0x5e5646
                    }
                });
            }
            Trama::Monte => {
                let v3 = self.verde;
                riempi(fr, c, sky, q, |u, v, k| {
                    let s = s0 + u;
                    // macchie grandi mosse da una grana fine: niente mattoni
                    let g = 5.0f64.max(k * 2.0);
                    let (gs, gv) = ((s / g).floor(), (v / g).floor());
                    let m = h2(gs, gv);
                    let r = 0.55 * h2(((s + 14.0 * m) / 17.0).floor(), ((v + 11.0 * m) / 12.0).floor()) + 0.45 * m;
                    let v = v + 12.0 * (h2(gs, 3.0) - 0.5);
                    if v < 26.0 {
                        return if r > 0.6 { 0x4a443c } else { 0x3c3731 };
                    }
                    if v < 60.0 + 24.0 * hash((s / 60.0).floor()) {
                        if r > 0.66 {
                            0x857a68
                        } else if r > 0.36 {
                            0x746a5a
                        } else {
                            0x62594c
                        }
                    } else {
                        v3[if r > 0.68 {
                            0
                        } else if r < 0.34 {
                            2
                        } else {
                            1
                        }]
                    }
                });
            }
            Trama::Imbocco(mw) => {
                let v3 = self.verde;
                let m = q.lu / 2.0;
                riempi(fr, c, sky, q, |u, v, _| {
                    let x = (u - m).abs();
                    // il foro ad arco
                    let arco =
                        |w: f64| x < w && (v < 52.0 || ((x / w).powi(2) + ((v - 52.0) / (w * 0.62)).powi(2)) < 1.0);
                    if arco(mw) {
                        return if v < 2.0 { 0 } else { EM | 0x0d0c0c };
                    }
                    if arco(mw + 12.0) {
                        return if modp(v + x, 14.0) < 1.6 { 0x8a8478 } else { 0xc4bcac };
                    }
                    if v < 118.0 && x < mw + 70.0 {
                        let f = modp(v, 12.0) < 1.2 || modp(u + (v / 12.0).floor() * 9.0, 22.0) < 1.2;
                        return if f { 0x7c7466 } else { 0xa39a88 };
                    }
                    let cresta = q.lv - x * 0.42 - 16.0 * hash((u / 18.0).floor());
                    if v > cresta {
                        return 0;
                    }
                    let r = h2((u / 14.0).floor(), (v / 14.0).floor());
                    v3[if r > 0.72 {
                        0
                    } else if r < 0.3 {
                        2
                    } else {
                        1
                    }]
                });
            }
            Trama::Muretto => {
                riempi(fr, c, sky, q, |u, v, _| {
                    let s = s0 + u;
                    let row = (v / 4.0).floor();
                    if modp(v, 4.0) < 0.8 || modp(s + row * 5.0, 11.0) < 1.0 {
                        0x7d7462
                    } else if h2((s / 11.0).floor(), row) > 0.6 {
                        0xb4a88e
                    } else {
                        0xa2967c
                    }
                });
            }
            Trama::Tinta(t) => {
                riempi(fr, c, sky, q, |_, _, _| t);
                for (a, b) in [((0.0, 0.0), (q.lu, 0.0)), ((0.0, q.lv), (q.lu, q.lv))] {
                    filo(fr, c, q.p(a.0, a.1), q.p(b.0, b.1), nero);
                }
            }
        }
    }
}

/// Una scatola lungo la strada, con le facce che si vedono e, se serve, un nome sulla faccia
/// verso chi guarda.
#[derive(Clone, Debug)]
pub struct Cassa {
    /// angolo, versore lungo la strada e di lato
    pub o: V3,
    pub u: V3,
    pub n: V3,
    pub l: [f64; 3],
    pub c: u32,
    /// una fascia più chiara o di colore in alto (quota relativa e colore)
    pub fascia: Option<(f64, u32)>,
    pub nome: String,
    pub lettere: u32,
    /// finestre (di notte accese)
    pub vetri: bool,
}

impl Cassa {
    /// Centrata in (s, d): lunga `l[0]` sulla strada, larga `l[1]`, alta `l[2]` da quota `z`.
    pub fn new(g: &Geo, s: f64, d: f64, z: f64, l: [f64; 3], c: u32) -> Cassa {
        let a = g.pt(s, d);
        let (ca, sa) = (a.h.cos(), a.h.sin());
        let (u, n) = ([ca, sa, 0.0], [-sa, ca, 0.0]);
        let o = [a.x - u[0] * l[0] / 2.0 - n[0] * l[1] / 2.0, a.y - u[1] * l[0] / 2.0 - n[1] * l[1] / 2.0, z];
        Cassa { o, u, n, l, c, fascia: None, nome: String::new(), lettere: 0, vetri: false }
    }
    pub fn fondo(&self, c: &Camera) -> f64 {
        let m = [0, 1, 2].map(|k| self.o[k] + self.u[k] * self.l[0] / 2.0 + self.n[k] * self.l[1] / 2.0);
        super::muri::fondo(c, [m[0], m[1], m[2] + c.terra(m[0], m[1])])
    }
}

impl Pezzo for Cassa {
    fn disegna(&self, fr: &mut Frame, c: &Camera, _: &mut Cache, sky: Sky) {
        let [lx, ly, lz] = self.l;
        let su = [0.0, 0.0, 1.0];
        let m = [0, 1].map(|k| self.o[k] + self.u[k] * lx / 2.0 + self.n[k] * ly / 2.0);
        let base = c.terra(m[0], m[1]);
        let p = |a: f64, b: f64, z: f64| {
            [0, 1, 2].map(|k| self.o[k] + self.u[k] * a + self.n[k] * b + if k == 2 { z + base } else { 0.0 })
        };
        let neg = |v: V3| v.map(|k| -k);
        // ogni faccia con u×v verso fuori
        let mut facce = vec![
            (Piano { o: p(0.0, 0.0, 0.0), u: self.u, v: su, lu: lx, lv: lz, ..DRITTO }, 1.0, true),
            (Piano { o: p(lx, ly, 0.0), u: neg(self.u), v: su, lu: lx, lv: lz, ..DRITTO }, 1.0, true),
            (Piano { o: p(lx, 0.0, 0.0), u: self.n, v: su, lu: ly, lv: lz, ..DRITTO }, 0.84, true),
            (Piano { o: p(0.0, ly, 0.0), u: neg(self.n), v: su, lu: ly, lv: lz, ..DRITTO }, 0.84, true),
            (Piano { o: p(0.0, 0.0, lz), u: self.u, v: self.n, lu: lx, lv: ly, ..DRITTO }, 1.18, false),
        ];
        if self.o[2] > 20.0 {
            facce.push((
                Piano { o: p(0.0, ly, 0.0), u: self.u, v: neg(self.n), lu: lx, lv: ly, ..DRITTO },
                0.55,
                false,
            ));
        }
        let nero = luce(0x26262a, sky);
        let notte = sky == Sky::Night;
        for (q, k, lato) in facce {
            if !q.davanti(c) {
                continue;
            }
            let col = shade(self.c, k);
            let fa = self.fascia;
            riempi(fr, c, sky, &q, |u, v, _| {
                if lato {
                    if let Some((z, f)) = fa {
                        if v > z {
                            return if notte { EM | f } else { shade(f, k) };
                        }
                    }
                    if self.vetri && v > lz * 0.4 && v < lz * 0.82 && modp(u, 12.0) > 2.0 {
                        return if notte { EM | 0xffe7a6 } else { 0x5a7088 };
                    }
                }
                col
            });
            for (a, b) in [
                ((0.0, 0.0), (q.lu, 0.0)),
                ((0.0, q.lv), (q.lu, q.lv)),
                ((0.0, 0.0), (0.0, q.lv)),
                ((q.lu, 0.0), (q.lu, q.lv)),
            ] {
                filo(fr, c, q.p(a.0, a.1), q.p(b.0, b.1), nero);
            }
            if lato && !self.nome.is_empty() {
                scritta(fr, c, &q, self.fascia.map_or(0.0, |f| f.0), lz, &self.nome, luce(EM | self.lettere, sky));
            }
        }
    }
}

/// Un distributore: pensilina, colonne, pompe e palo dei prezzi. Colori del genere, non della
/// marca; il nome è quello della mappa.
pub fn distributore(g: &Geo, s: f64, d: f64, nome: &str, seme: f64) -> Vec<Cassa> {
    let tinta = [0xd0453a, 0x2f7a5a, 0x3a6ea8, 0xe0962c][(hash(seme) * 4.0) as usize % 4];
    let sg = d.signum();
    let mut v = vec![];
    for (a, b) in [(-60.0, -26.0), (60.0, -26.0), (-60.0, 26.0), (60.0, 26.0)] {
        v.push(Cassa::new(g, s + a, d + b, 0.0, [5.0, 5.0, 54.0], 0xd8dade));
    }
    for a in [-34.0, 34.0] {
        let mut p = Cassa::new(g, s + a, d, 0.0, [12.0, 9.0, 21.0], 0xeceef0);
        p.fascia = Some((14.0, tinta));
        v.push(p);
    }
    let mut p = Cassa::new(g, s, d, 54.0, [170.0, 84.0, 15.0], 0xf4f5f2);
    p.fascia = Some((2.0, tinta));
    p.nome = nome.to_string();
    p.lettere = 0xfff8e8;
    v.push(p);
    let mut k = Cassa::new(g, s + 10.0, d + sg * 100.0, 0.0, [70.0, 44.0, 34.0], 0xe6e2d8);
    k.vetri = true;
    k.fascia = Some((28.0, tinta));
    v.push(k);
    v
}

/// La barriera del casello: pensilina lunga su tutte le corsie, cabine fra una corsia e l'altra.
pub fn casello(g: &Geo, s: f64, dx: f64, sx: f64, corsia: f64, nome: &str) -> Vec<Cassa> {
    let mut v = vec![];
    let (a, b) = (-dx - 90.0, sx + 150.0);
    let mut d = -corsia * 1.5 - 90.0;
    while d < b {
        if d.abs() > corsia * 0.5 {
            let mut c = Cassa::new(g, s, d, 0.0, [40.0, 13.0, 30.0], 0xe8eaea);
            c.vetri = true;
            v.push(c);
            v.push(Cassa::new(g, s, d, 30.0, [6.0, 6.0, 34.0], 0xc0c6cc));
        }
        d += corsia * 1.5;
    }
    let mut t = Cassa::new(g, s, (a + b) / 2.0, 62.0, [86.0, b - a, 17.0], 0xe4e8ea);
    t.fascia = Some((3.0, super::cartelli::VERDE));
    t.nome = nome.to_string();
    t.lettere = 0xf6f5ee;
    v.push(t);
    v
}

/// Il portale sopra la carreggiata: due montanti e la trave.
pub fn portale(g: &Geo, s: f64, dx: f64, sx: f64) -> Vec<Cassa> {
    vec![
        Cassa::new(g, s, -dx, 0.0, [6.0, 6.0, 84.0], 0xb4bac2),
        Cassa::new(g, s, sx, 0.0, [6.0, 6.0, 84.0], 0xb4bac2),
        Cassa::new(g, s, (sx - dx) / 2.0, 78.0, [7.0, sx + dx, 7.0], 0xc4cad0),
    ]
}

/// Un cavalcavia che ci passa sopra.
pub fn cavalcavia(g: &Geo, s: f64, dx: f64, sx: f64, ferrovia: bool) -> Vec<Cassa> {
    let mut v = vec![
        Cassa::new(g, s, (sx - dx) / 2.0, 72.0, [9.0 * U, sx + dx + 500.0, 16.0], 0xb8b2a4),
        Cassa::new(g, s, sx + 30.0, 0.0, [9.0 * U, 20.0, 72.0], 0x9c968a),
    ];
    if ferrovia {
        v[0].fascia = Some((13.0, 0x5c6a66));
    }
    v
}
