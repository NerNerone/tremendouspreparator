//! Segnali e arredo: i cartelli veri del tratto (verde in autostrada, blu fuori città, bianco per
//! le località, marrone per i fiumi), limiti, semafori, autovelox, caselli, distributori. Stanno
//! sempre girati verso chi guarda, come i cartelli delle altre piste.

use super::muri::{luce, vedi};
use super::testo::{accorcia, largo, largo3, scrivi, scrivi3};
use crate::canvas::Frame;
use crate::draw::{Cache, Pezzo};
use crate::scene::Camera;
use crate::sol::{Sky, EM, V3};

pub const VERDE: u32 = 0x0f7a48;
pub const BLU: u32 = 0x1f52a8;
pub const MARRONE: u32 = 0x74462a;
const BIANCO: u32 = 0xf6f5ee;
const NERO: u32 = 0x1a1a1e;
const PALO: u32 = 0x9aa1ad;

#[derive(Clone, Debug)]
pub enum Tipo {
    /// righe, fondo, lettere, bordo
    Tavola {
        righe: Vec<String>,
        fondo: u32,
        lettere: u32,
        su: f64,
    },
    Limite(u32),
    /// fine del limite più basso: qui solo per la città
    Semaforo,
    Precedenza,
    Stop,
    Autovelox,
    /// salita (positivo) o discesa ripida, in centesimi
    Pendenza(i32),
    Avviso,
    Fermata,
    Fontana,
    Lampione,
    /// l'insegna che sporge dal muro, col nome del negozio: si legge arrivando
    Bandiera {
        nome: String,
        fondo: u32,
        lettere: u32,
        sx: bool,
    },
    /// il disegno di un negozio: appeso (col braccio) o segnaposto sopra al tetto (`piede`)
    Oggetto {
        i: usize,
        sx: bool,
        piede: bool,
        nome: String,
    },
    Ombrellone {
        a: u32,
        b: u32,
        aperto: bool,
    },
    Cabina(u32),
    /// `su`: quanto la solleva l'onda, da -1 a 1
    Barca {
        vela: bool,
        c: u32,
        su: f64,
    },
}

#[derive(Clone, Debug)]
pub struct Cartello {
    pub p: V3,
    pub t: Tipo,
}

struct Pen<'a> {
    fr: &'a mut Frame,
    sky: Sky,
}

impl Pen<'_> {
    fn r(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32) {
        let c = luce(c, self.sky);
        self.fr.rect(x, y, w, h, c);
    }
}

impl Pezzo for Cartello {
    fn disegna(&self, fr: &mut Frame, c: &Camera, _: &mut Cache, sky: Sky) {
        let Some(b) = vedi(c, self.p) else { return };
        let k = c.f / b[2];
        if k < 0.07 || k > 5.0 {
            return;
        }
        let r = |v: f64| v.round() as i64;
        let (x, y) = (r(b[0]), r(b[1]));
        let alto = |z: f64| vedi(c, [self.p[0], self.p[1], self.p[2] + z]).map_or(y, |v| r(v[1]));
        let mut pen = Pen { fr, sky };
        let pw = r(k * 1.8).max(1);
        let palo = |pen: &mut Pen, z: f64| {
            let t = alto(z);
            pen.r(x - pw / 2, t, pw, y - t, PALO);
        };
        match &self.t {
            Tipo::Tavola { righe, fondo, lettere, su } => {
                let t = alto(*su);
                let grande = k > 0.52;
                let sc = if k > 1.5 { 2 } else { 1 };
                let max = if grande { 120 } else { 72 };
                let m: fn(&str) -> i64 = if grande { largo } else { largo3 };
                let rs: Vec<String> = righe.iter().map(|q| accorcia(q, max, m)).collect();
                let w = rs.iter().map(|q| m(q)).max().unwrap_or(0) * if grande { sc } else { 1 };
                let hr = if grande { 9 * sc } else { 7 };
                let h = rs.len() as i64 * hr + 3;
                pen.r(x - pw / 2 - w / 4, t, pw, y - t, PALO);
                pen.r(x - pw / 2 + w / 4, t, pw, y - t, PALO);
                if k < 0.17 {
                    // lontano: solo la macchia di colore
                    let (w, h) = (r(k * 90.0).max(4), r(k * 40.0).max(3));
                    pen.r(x - w / 2, t - h, w, h, EM | *fondo);
                    return;
                }
                let (w, h) = (w + 8, h + 2);
                let (x0, y0) = (x - w / 2, t - h);
                pen.r(x0 - 2, y0 - 2, w + 4, h + 4, NERO);
                pen.r(x0 - 1, y0 - 1, w + 2, h + 2, EM | *lettere);
                pen.r(x0, y0, w, h, EM | *fondo);
                let col = luce(EM | *lettere, sky);
                for (i, q) in rs.iter().enumerate() {
                    let yy = (y0 + 3 + i as i64 * hr) as f64;
                    if grande {
                        scrivi(pen.fr, q, x - largo(q) * sc / 2, yy, col, sc, 0.0);
                    } else {
                        scrivi3(pen.fr, q, x - largo3(q) / 2, yy, col, 0.0);
                    }
                }
            }
            Tipo::Limite(v) => {
                palo(&mut pen, 30.0);
                let t = alto(30.0);
                tondo_limite(pen.fr, x, t - r(k * 8.0), r(k * 11.0).clamp(2, 26), *v, sky);
            }
            Tipo::Precedenza | Tipo::Stop => {
                palo(&mut pen, 28.0);
                let (t, q) = (alto(28.0), r(k * 9.0).clamp(2, 20));
                let yc = t - q;
                if matches!(self.t, Tipo::Stop) {
                    pen.fr.pell(x as f64, yc as f64, q as f64, q as f64, luce(EM | BIANCO, sky), 1.0, None);
                    pen.fr.pell(
                        x as f64,
                        yc as f64,
                        (q - 1) as f64,
                        (q - 1) as f64,
                        luce(EM | 0xd02a26, sky),
                        1.0,
                        None,
                    );
                    if q >= 8 {
                        scrivi3(pen.fr, "STOP", x - 7, (yc - 2) as f64, luce(EM | BIANCO, sky), 0.0);
                    }
                } else {
                    for j in 0..=2 * q {
                        let w = (2 * q - j) * 58 / 100;
                        pen.r(x - w, yc - q + j, 2 * w + 1, 1, EM | 0xd02a26);
                        if j > q / 4 && w > q / 3 + 1 {
                            pen.r(x - w + q / 3, yc - q + j, 2 * (w - q / 3) + 1, 1, EM | BIANCO);
                        }
                    }
                }
            }
            Tipo::Semaforo => {
                // verde per noi: chi studia non si ferma
                let t = alto(52.0);
                palo(&mut pen, 52.0);
                let q = r(k * 5.0).max(1);
                let (w, h) = (q + 2, 3 * q + 4);
                pen.r(x - w / 2 - 1, t - 1, w + 2, h + 2, 0x3a3f48);
                pen.r(x - w / 2, t, w, h, 0x15171c);
                for (i, c) in [0x5a1a16, 0x5a4a14, EM | 0x3dff86].into_iter().enumerate() {
                    pen.r(x - w / 2 + 1, t + 1 + i as i64 * (q + 1), q, q, c);
                }
            }
            Tipo::Autovelox => {
                // la colonnina arancione col suo occhio
                let (t, w) = (alto(34.0), r(k * 12.0).max(3));
                pen.r(x - w / 2 - 1, t - 1, w + 2, y - t + 2, NERO);
                pen.r(x - w / 2, t, w, y - t, 0xf07a1e);
                pen.r(x - w / 2, t, (w / 4).max(1), y - t, 0xffa24a);
                let o = r(k * 6.0).max(2);
                pen.r(x - o / 2 - 1, t + o / 2, o + 2, o + 1, 0x1c1e24);
                pen.r(x - o / 2 + o / 3, t + o / 2 + o / 4, (o / 2).max(1), (o / 2).max(1), 0x8ad0ff);
                pen.r(x - w / 2, y - r(k * 8.0).max(1), w, r(k * 3.0).max(1), 0xf6f5ee);
            }
            Tipo::Pendenza(p) => {
                palo(&mut pen, 30.0);
                let (t, q) = (alto(30.0), r(k * 24.0).max(6));
                // triangolo rosso, dentro il pendio
                for j in 0..q {
                    let m = |j: i64, q: i64| j * q * 11 / (q * 10).max(1) / 2 + 1;
                    let l = m(j, q);
                    pen.r(x - l - 1, t - q + j, 2 * l + 2, 1, NERO);
                    pen.r(x - l, t - q + j, 2 * l, 1, EM | 0xd8262c);
                    let b = (q / 7).max(1);
                    let l = l - b - b / 2;
                    if l > 0 && j < q - b {
                        pen.r(x - l, t - q + j, 2 * l, 1, EM | BIANCO);
                        // il cuneo nero: sale o scende verso destra
                        let alt = q - b - j;
                        let w = (2 * l - alt * 3).max(0).min(l + l / 2);
                        if alt <= q / 3 && w > 0 {
                            pen.r(if *p > 0 { x + l - w } else { x - l }, t - q + j, w, 1, NERO);
                        }
                    }
                }
                pen.r(x - q / 2, t, q, 1, NERO);
                if q >= 13 {
                    let s = format!("{}%", p.abs());
                    let l = largo3(&s) + 4;
                    pen.r(x - l / 2 - 1, t + 1, l + 2, 9, NERO);
                    pen.r(x - l / 2, t + 2, l, 7, EM | BIANCO);
                    scrivi3(pen.fr, &s, x - l / 2 + 2, (t + 3) as f64, luce(EM | 0x1a1a1e, sky), 0.0);
                }
            }
            Tipo::Avviso => {
                // il cartello che avvisa: blu, con l'occhio della macchinetta
                palo(&mut pen, 26.0);
                let (t, q) = (alto(26.0), r(k * 20.0).max(4));
                let (x0, y0) = (x - q / 2, t - q);
                pen.r(x0 - 2, y0 - 2, q + 4, q + 4, NERO);
                pen.r(x0 - 1, y0 - 1, q + 2, q + 2, EM | BIANCO);
                pen.r(x0, y0, q, q, EM | BLU);
                let u = (q as f64 / 10.0).max(0.6);
                let z = |v: f64| r(v * u).max(1);
                pen.r(x0 + z(2.0), y0 + z(3.0), z(6.0), z(4.4), EM | BIANCO);
                pen.r(x0 + z(3.4), y0 + z(2.0), z(2.4), z(1.4), EM | BIANCO);
                pen.r(x0 + z(4.0), y0 + z(4.0), z(2.2), z(2.2), EM | BLU);
            }
            Tipo::Fermata => {
                palo(&mut pen, 34.0);
                let (t, q) = (alto(34.0), r(k * 10.0).max(2));
                pen.r(x - q / 2 - 1, t - 1, q + 2, q + r(k * 7.0) + 2, NERO);
                pen.r(x - q / 2, t, q, q, EM | 0xf4a020);
                pen.r(x - q / 2, t + q, q, r(k * 7.0), BIANCO);
                if q >= 7 {
                    pen.r(x - q / 4, t + q / 4, q / 2, q / 3, NERO);
                    pen.r(x - q / 4 + 1, t + q / 4 + 1, q / 2 - 2, 1, EM | 0xbfe0ff);
                }
            }
            Tipo::Fontana => {
                let q = r(k * 26.0).max(3);
                let h = r(k * 10.0).max(2);
                pen.r(x - q / 2, y - h, q, h, 0xd0c8b8);
                pen.r(x - q / 2 + 1, y - h, q - 2, (h / 3).max(1), 0x7ac0e0);
                pen.r(x - 1, y - r(k * 26.0), 2.max(q / 8), r(k * 26.0), 0xe4dccc);
                pen.r(x - q / 5, y - r(k * 26.0), q / 5 * 2 + 1, 1, 0xcfeeff);
            }
            Tipo::Bandiera { nome, fondo, lettere, sx } => {
                if k < 0.24 {
                    return;
                }
                let t = alto(0.0);
                let sg = if *sx { 1 } else { -1 };
                if k < 0.34 {
                    let (w, h) = (r(k * 26.0).max(5), r(k * 15.0).max(4));
                    let x0 = if *sx { x } else { x - w };
                    pen.r(x0 - 1, t - 1, w + 2, h + 2, NERO);
                    pen.r(x0, t, w, h, EM | *fondo);
                    return;
                }
                let grande = k > 0.95;
                let m: fn(&str) -> i64 = if grande { largo } else { largo3 };
                let righe = due_righe(nome, if grande { 62 } else { 44 }, m);
                let (hr, w) = (if grande { 9 } else { 7 }, righe.iter().map(|q| m(q)).max().unwrap_or(0) + 6);
                let h = righe.len() as i64 * hr + 3;
                // la staffa verso il muro, poi la tavola dalla parte della strada
                let x0 = if *sx { x + 2 } else { x - 2 - w };
                pen.r(x.min(x - 4 * sg), t + 1, 6, 1.max(r(k * 1.4)), 0x3a3f48);
                pen.r(x0 - 2, t - 2, w + 4, h + 4, NERO);
                pen.r(x0 - 1, t - 1, w + 2, h + 2, EM | *lettere);
                pen.r(x0, t, w, h, EM | *fondo);
                let col = luce(EM | *lettere, sky);
                for (i, q) in righe.iter().enumerate() {
                    let (xx, yy) = (x0 + (w - m(q)) / 2, (t + 2 + i as i64 * hr) as f64);
                    if grande {
                        scrivi(pen.fr, q, xx, yy, col, 1, 0.0);
                    } else {
                        scrivi3(pen.fr, q, xx, yy, col, 0.0);
                    }
                }
            }
            Tipo::Oggetto { i, sx, piede, nome } => {
                if k < if *piede { 0.2 } else { 0.3 } {
                    return;
                }
                let sc = if k > 2.1 {
                    3
                } else if k > 0.55 {
                    2
                } else {
                    1
                };
                let q = 9 * sc;
                if *piede {
                    // un tondo bianco con la punta sul tetto
                    let t = y - q / 2 - 6 - sc * 2;
                    let ra = q as f64 * 0.72 + 2.0;
                    for (e, c) in [(1.6, NERO), (0.0, 0xfffdf4)] {
                        let c = luce(EM | c, sky);
                        pen.fr.pfill(
                            &[
                                [x as f64 - 4.0 - e, t as f64 + ra * 0.7],
                                [x as f64 + 4.0 + e, t as f64 + ra * 0.7],
                                [x as f64, y as f64 + e],
                            ],
                            c,
                            1.0,
                            false,
                        );
                        pen.fr.pell(x as f64, t as f64, ra + e, ra + e, c, 1.0, None);
                    }
                    super::insegne::oggetto(pen.fr, *i, x, t, sc, sky);
                    if !nome.is_empty() {
                        let righe = due_righe(nome, 74, largo);
                        let w = righe.iter().map(|q| largo(q)).max().unwrap_or(0) + 6;
                        let h = righe.len() as i64 * 9 + 2;
                        let (x0, y0) = ((x - w / 2).clamp(1, (pen.fr.w as i64 - w - 1).max(1)), t - ra as i64 - 3 - h);
                        pen.r(x0 - 1, y0 - 1, w + 2, h + 2, NERO);
                        pen.r(x0, y0, w, h, EM | 0xfffdf4);
                        for (j, q) in righe.iter().enumerate() {
                            scrivi(pen.fr, q, x0 + 3, (y0 + 2 + j as i64 * 9) as f64, luce(EM | NERO, sky), 1, 0.0);
                        }
                    }
                    return;
                }
                // il braccio di ferro dal muro, due catenelle, l'oggetto
                let sg = if *sx { 1 } else { -1 };
                let l = q / 2 + 2;
                pen.r(x - l, y - q / 2 - 2 - sc, 2 * l + 1, sc.min(2), 0x2a2e36);
                pen.r(x + sg * l, y - q / 2 - 2 - sc, 4 * sg, sc.min(2), 0x2a2e36);
                for e in [-1, 1] {
                    pen.r(x + e * q / 4, y - q / 2 - 2, 1, 3, 0x6a707a);
                }
                super::insegne::oggetto(pen.fr, *i, x, y + 1, sc, sky);
            }
            Tipo::Ombrellone { a, b, aperto } => {
                // dall'alto è un disco a spicchi, di lato una cupola
                let su = c.f3[2].abs();
                let (rx, t) = (k * 14.0, alto(24.0));
                let ry = rx * (0.34 + 0.6 * su);
                pen.fr.pell(x as f64 + rx * 0.5, y as f64, rx * 0.95, (ry * 0.7).max(0.8), 0xff00_0000, 0.2, None);
                // il lettino accanto
                if k > 0.2 {
                    pen.r(x + r(rx * 0.35), y - r(k * 3.0).max(1), r(k * 17.0).max(2), r(k * 4.0).max(1), 0xfbf7ec);
                }
                pen.r(x, t, 1, y - t, 0xf0ece0);
                if !aperto {
                    pen.r(x - r(k * 2.0), t, r(k * 4.0).max(1), (y - t) * 2 / 3, *a);
                    return;
                }
                let (ix, iy) = (rx.round().max(1.0) as i64, ry.round().max(1.0) as i64);
                for j in -iy..=iy {
                    for i in -ix..=ix {
                        let (u, v) = (i as f64 / (rx + 0.35), j as f64 / (ry + 0.35));
                        let q = u * u + v * v;
                        if q > 1.0 || su < 0.5 && v > 0.45 {
                            continue;
                        }
                        // otto spicchi; il bordo in basso è in ombra
                        let sp = ((v / (0.6 + su * 0.4)).atan2(u) / crate::sol::PI * 4.0 + 8.0) as i64 % 2 == 0;
                        let mut col = if sp || ix < 2 { *a } else { *b };
                        if v > 0.3 && q > 0.55 {
                            col = crate::sol::shade(col, 0.82);
                        }
                        pen.r(x + i, t + j, 1, 1, col);
                    }
                }
            }
            Tipo::Cabina(col) => {
                let (w, t) = (r(k * 22.0).max(3), alto(34.0));
                pen.r(x - w / 2 - 1, t - 1, w + 2, y - t + 2, 0x4a4438);
                for i in 0..w {
                    pen.r(x - w / 2 + i, t, 1, y - t, if (i * 5 / w) % 2 == 0 { *col } else { 0xfbf4e4 });
                }
                pen.r(x - w / 2 - 1, t - 1, w + 2, r(k * 4.0).max(1), 0xf6f0de);
                if w >= 6 {
                    pen.r(x - w / 6, t + (y - t) * 2 / 5, w / 3, (y - t) * 3 / 5, 0x6a5a48);
                }
            }
            Tipo::Barca { vela, c: col, su } => {
                let y = y - r(su * k * 2.0);
                let (w, h) = (r(k * 44.0).max(5), r(k * 9.0).max(2));
                pen.r(x - w / 2 - 1, y, w + 3, 1, 0xdff4f6);
                for j in 0..h {
                    let q = j * w / (h * 5);
                    pen.r(x - w / 2 + q, y - h + j, w - 2 * q, 1, if j == 0 { 0xfbf7ec } else { *col });
                }
                if *vela {
                    let hv = r(k * 62.0).max(7);
                    pen.r(x, y - h - hv, 1, hv, 0x6a5a48);
                    for j in 0..hv {
                        let l = (hv - j) * w * 2 / (hv * 5);
                        pen.r(x + 1, y - h - 1 - j, l.max(1), 1, 0xfbf7ec);
                        pen.r(x - l * 2 / 3, y - h - 1 - j, l * 2 / 3, 1, 0xe6e2d2);
                    }
                } else {
                    pen.r(x - w / 8, y - h - r(k * 9.0).max(2), w / 4, r(k * 9.0).max(2), 0xf0e8d4);
                }
            }
            Tipo::Lampione => {
                let t = alto(74.0);
                let w = r(k * 1.6).max(1);
                pen.r(x - w / 2, t, w, y - t, 0x5a6270);
                let b = r(k * 14.0).max(2);
                pen.r(x, t, b, 1.max(w / 2), 0x5a6270);
                let l = if sky == Sky::Night { EM | 0xffe9b0 } else { 0xe8e4d0 };
                pen.r(x + b - r(k * 5.0).max(1), t, r(k * 6.0).max(2), r(k * 2.4).max(1), l);
            }
        }
    }
}

/// Un nome su una o due righe larghe al massimo `max` pixel.
pub fn due_righe(nome: &str, max: i64, m: fn(&str) -> i64) -> Vec<String> {
    if m(nome) <= max {
        return vec![nome.into()];
    }
    let par: Vec<&str> = nome.split(' ').collect();
    let mut i = par.len();
    while i > 1 && m(&par[..i].join(" ")) > max {
        i -= 1;
    }
    let mut v = vec![accorcia(&par[..i].join(" "), max, m)];
    let resto = accorcia(&par[i..].join(" "), max, m);
    if resto.chars().count() > 2 {
        v.push(resto);
    }
    v
}

/// Il tondo bianco e rosso col numero, di raggio `q` pixel.
pub fn tondo_limite(fr: &mut Frame, x: i64, y: i64, q: i64, v: u32, sky: Sky) {
    let (rosso, bianco) = (luce(EM | 0xd8231f, sky), luce(EM | 0xfbfaf4, sky));
    let (xf, yf, qf) = (x as f64, y as f64, q as f64);
    if q >= 5 {
        fr.pell(xf, yf, qf + 1.0, qf + 1.0, luce(NERO, sky), 1.0, None);
    }
    fr.pell(xf, yf, qf, qf, rosso, 1.0, None);
    let i = (qf * 0.74).floor();
    fr.pell(xf, yf, i, i, bianco, 1.0, None);
    let s = v.to_string();
    let n = luce(EM | 0x15161a, sky);
    if largo(&s) < 2 * i as i64 && i >= 6.0 {
        let sc = if largo(&s) * 2 + 2 <= 2 * i as i64 && i >= 12.0 { 2 } else { 1 };
        scrivi(fr, &s, x - (largo(&s) * sc) / 2, (y - 3 * sc) as f64, n, sc, 0.0);
    } else if largo3(&s) <= 2 * i as i64 + 1 && i >= 3.0 {
        scrivi3(fr, &s, x - largo3(&s) / 2, (y - 2) as f64, n, 0.0);
    }
}
