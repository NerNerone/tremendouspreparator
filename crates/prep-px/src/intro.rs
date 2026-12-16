//! «Scendi in pista»: tre secondi in prima persona quando la propria monoposto entra in gara.
//! La scena vera dal posto di guida, davanti quello che si tiene in mano (volante e chiave,
//! manubrio, campanello, leve, maniglia, bordo della vasca, briglie), il semaforo con cinque
//! rosse, «VIA!», la partenza e una dissolvenza a pixel nella gara. Con le animazioni ridotte
//! non si mostra.

use crate::canvas::{rgb, text_w, Frame};
use crate::js::round;
use crate::scene::Camera;

/// Quando si spengono le rosse.
pub const GO: f64 = 2.4;
/// Durata, dissolvenza compresa.
pub const DUR: f64 = 3.5;
/// Dissolvenza in entrata e in uscita.
pub const FADE: f64 = 0.35;

/// Cosa si tiene davanti.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// muso e ruote davanti, volante (monoposto, kart)
    Muso,
    /// cruscotto, montanti e volante, vetri trasparenti
    Volante,
    /// serbatoio e manubrio
    Moto,
    /// manubrio sottile e campanello
    Campanello,
    /// pannello con le leve
    Comandi,
    /// maniglia del carrello
    Maniglia,
    /// braccioli della sedia
    Braccioli,
    /// bordo della vasca e paperella
    Vasca,
    /// testa dell'animale e briglie
    Briglie,
}

/// Il posto di guida di ogni skin.
pub fn seat(skin: &str) -> Seat {
    match skin {
        "mono" | "kart" => Seat::Muso,
        "gabbiano" | "atos" | "taxi" | "furgone" | "trattore" | "motocarro" | "spazzaneve" => Seat::Volante,
        "moto" => Seat::Moto,
        "bici" | "monopattino" => Seat::Campanello,
        "razzo" | "aereo" | "ufo" => Seat::Comandi,
        "carrello" => Seat::Maniglia,
        "sedia" => Seat::Braccioli,
        "vasca" => Seat::Vasca,
        _ => Seat::Briglie,
    }
}

/// Quanto si è avanzati dopo `u` secondi (fermi fino al via, poi in accelerazione).
pub fn advance(u: f64) -> f64 {
    let a = (u - GO).max(0.0);
    170.0 * a * a
}

/// La cinepresa dal posto di guida a (x, y), verso `h`; `foot` = pixel coperti in basso.
pub fn camera(x: f64, y: f64, h: f64, w: usize, hh: usize, foot: f64) -> Camera {
    let f = (w as f64 * 0.8).min((hh as f64 - foot).max(1.0) * 1.3);
    let sh = Some((0.0, -(hh as f64 - foot) * 0.1 - foot / 2.0));
    Camera::new(x, y, 9.0, h, 1.0, f, w, hh, std::f64::consts::PI, 0.0, 80.0, sh)
}

/// Dissolvenza a pixel: `a` = parte coperta di nero (0..1), a trama ordinata.
pub fn dither(fr: &mut Frame, a: f64) {
    const B4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    if a <= 0.0 {
        return;
    }
    let n = (a.min(1.0) * 16.0).round() as u8;
    let (w, h) = (fr.w, fr.h);
    // a blocchi di 2 pixel: si vede la trama anche sul telefono
    for y in 0..h {
        for x in 0..w {
            if B4[(y / 2) % 4][(x / 2) % 4] < n {
                fr.px[y * w + x] = rgb(0x05060a);
            }
        }
    }
}

struct P<'a> {
    fr: &'a mut Frame,
    k: i64,
    cx: i64,
    by: i64,
}

impl P<'_> {
    /// Rettangolo in unità del disegno (larghezza di base 200).
    fn r(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32) {
        let k = self.k;
        self.fr.rect(self.cx + x * k, self.by + y * k, w * k, h * k, rgb(c));
    }
    fn e(&mut self, x: f64, y: f64, rx: f64, ry: f64, c: u32) {
        let k = self.k as f64;
        self.fr.pell(self.cx as f64 + x * k, self.by as f64 + y * k, rx * k, ry * k, rgb(c), 1.0, None);
    }
    fn l(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: u32, th: i64) {
        let k = self.k as f64;
        let (ax, ay, bx, by) =
            (self.cx as f64 + x0 * k, self.by as f64 + y0 * k, self.cx as f64 + x1 * k, self.by as f64 + y1 * k);
        let t = th * self.k;
        for dx in 0..t {
            for dy in 0..t {
                self.fr.line(ax + dx as f64, ay + dy as f64, bx + dx as f64, by + dy as f64, rgb(c), 1.0, false);
            }
        }
    }
    /// Anello (solo la parte alta se il centro è sotto il bordo).
    #[allow(clippy::too_many_arguments)]
    fn ring(&mut self, x: f64, y: f64, rx: f64, ry: f64, th: f64, c: u32, c2: u32) {
        let n = ((rx + ry) * 4.0) as i64;
        for i in 0..n {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            let (px, py) = (x + a.cos() * rx, y + a.sin() * ry);
            let hi = a.sin() < -0.3;
            self.e(px, py, th, th, if hi { c2 } else { c });
        }
    }
    fn text(&mut self, s: &str, x: i64, y: i64, c: u32, sc: i64) {
        let k = self.k;
        let tw = text_w(s, sc * k);
        self.fr.text(s, self.cx + x * k - tw / 2, self.by + y * k, rgb(0x0d0f14), sc * k);
        self.fr.text(s, self.cx + x * k - tw / 2 - k, self.by + y * k - k, rgb(c), sc * k);
    }
    /// Guanto (vista da dietro): dorso e nocche.
    fn glove(&mut self, x: f64, y: f64, c: u32) {
        self.e(x, y, 5.0, 3.5, 0x0d0f14);
        self.e(x, y - 0.5, 4.0, 2.6, c);
        self.r(x as i64 - 3, y as i64 - 3, 6, 1, 0xffffff);
    }
}

fn dark(c: u32, f: f64) -> u32 {
    let ch = |s: u32| ((((c >> s) & 255) as f64 * f) as u32).min(255) << s;
    ch(16) | ch(8) | ch(0)
}

/// Il davanti, il semaforo e il «VIA!» sopra la scena, dopo `u` secondi; `foot` = pixel
/// coperti in basso (il davanti sta sopra).
pub fn overlay(fr: &mut Frame, skin: &str, col: u32, u: f64, foot: i64) {
    let (w, h) = (fr.w as i64, fr.h as i64);
    if w < 8 || h < 8 {
        return;
    }
    let k = ((w as f64 / 210.0).round() as i64).max(1);
    let on = u > 0.55;
    // il motore acceso fa tremare tutto; gli animali invece ondeggiano al passo
    let st = seat(skin);
    let shake = match st {
        Seat::Briglie => round((u * 7.0).sin() * 1.2) as i64,
        Seat::Campanello | Seat::Maniglia | Seat::Braccioli | Seat::Vasca => 0,
        _ if on && u < GO + 0.6 => [0, 1, 0, -1][((u * 22.0) as usize) % 4],
        _ => 0,
    };
    let mut p = P { fr, k, cx: w / 2, by: h - foot.clamp(0, h / 2) + shake * k };
    let glove = dark(col, 0.55);
    match st {
        Seat::Muso => {
            // muso in prospettiva, ala davanti, ruote ai lati, volante col display
            let kart = skin == "kart";
            for (x, y) in [(-62, -26), (48, -26)] {
                p.r(x, y, 14, 26, 0x16181c);
                p.r(x + 2, y + 2, 10, 4, 0x4a4f58);
            }
            for i in 0..24 {
                let u = i as f64 / 24.0;
                let hw = 30.0 - u * 18.0;
                p.r(-hw as i64, -i, (hw * 2.0) as i64, 1, if i % 6 == 0 { dark(col, 0.85) } else { col });
            }
            p.r(-2, -24, 4, 24, 0xeef1f5);
            if !kart {
                p.r(-44, -30, 88, 4, dark(col, 0.7));
            }
            p.r(-22, -12, 44, 12, 0x23262d);
            p.ring(0.0, 8.0, 24.0, 18.0, 2.2, 0x2a2d33, 0x4a4f58);
            p.r(-10, -8, 20, 8, 0x1b1e24);
            for i in 0..5 {
                let lit = on && (i as f64) < (u - 0.55) * 8.0;
                let c = if lit { [0x4cd37b, 0x4cd37b, 0xffd54a, 0xffd54a, 0xff5a52][i as usize] } else { 0x3a404b };
                p.r(-9 + i * 4, -6, 2, 2, c);
            }
            p.glove(-21.0, -6.0, glove);
            p.glove(21.0, -6.0, glove);
            key(&mut p, 32, -6, u);
        }
        Seat::Volante => {
            // montanti e cruscotto; i vetri sono trasparenti, la pista si vede tutta
            let pil = dark(col, 0.6);
            for i in 0..(h / k) {
                let x = i / 3;
                p.r(-(w / k) / 2 + x - 2, -i, 5, 1, pil);
                p.r((w / k) / 2 - x - 3, -i, 5, 1, pil);
            }
            p.r(-(w / k) / 2, -(h / k), w / k, 5, pil);
            p.r(-(w / k) / 2, -28, w / k, 28, 0x23262d);
            p.r(-(w / k) / 2, -29, w / k, 2, col);
            if skin == "taxi" {
                p.r(-12, -40, 24, 7, 0x0d0f14);
                p.text("TAXI", 0, -39, 0xffd54a, 1);
            }
            if skin == "furgone" {
                // il panino profumato appeso allo specchietto
                let sw = (u * 5.0).sin() * 3.0;
                p.l(0.0, -(h / k) as f64 + 5.0, sw, -50.0, 0xeef1f5, 1);
                p.e(sw, -48.0, 4.0, 2.5, 0xd99a4a);
                p.r(sw as i64 - 4, -48, 8, 1, 0x4caf50);
            }
            p.ring(0.0, 4.0, 30.0, 22.0, 2.4, 0x2a2d33, 0x4a4f58);
            p.r(-8, -6, 16, 6, col);
            p.glove(-26.0, -12.0, glove);
            p.glove(26.0, -12.0, glove);
            for i in 0..4 {
                p.r(
                    40 + i * 5,
                    -22,
                    3,
                    2,
                    if on { [0x4cd37b, 0xffd54a, 0x4cd37b, 0xff5a52][i as usize] } else { 0x3a404b },
                );
            }
            key(&mut p, 46, -12, u);
        }
        Seat::Moto => {
            p.e(0.0, 4.0, 26.0, 18.0, dark(col, 0.8));
            p.e(0.0, 2.0, 20.0, 13.0, col);
            p.r(-4, -12, 8, 3, 0xfff6d0);
            p.l(-64.0, -30.0, 64.0, -30.0, 0x2a2d33, 2);
            p.r(-70, -32, 12, 6, 0x0d0f14);
            p.r(58, -32, 12, 6, 0x0d0f14);
            p.e(0.0, -30.0, 7.0, 6.0, 0x0d0f14);
            p.e(0.0, -30.0, 5.5, 4.5, 0xeef1f5);
            let a = if on { -2.6 + ((u - 0.55) * 3.0).min(1.8) + (u * 30.0).sin() * 0.1 } else { -2.6 };
            p.l(0.0, -30.0, a.cos() * 4.0, -30.0 + a.sin() * 4.0, 0xe53935, 1);
            p.glove(-64.0, -29.0, glove);
            // la manopola del gas che gira
            let tw = if (GO - 0.3..GO + 0.8).contains(&u) { 1 } else { 0 };
            p.glove(64.0, -29.0 + tw as f64, glove);
        }
        Seat::Campanello => {
            let mono = skin == "monopattino";
            if mono {
                p.r(-3, -40, 6, 40, 0x9aa1ad);
            } else {
                p.l(0.0, 0.0, 0.0, -30.0, 0x9aa1ad, 2);
                p.e(0.0, 2.0, 16.0, 6.0, 0x16181c);
            }
            p.l(-56.0, -24.0, -20.0, -36.0, 0xb9c0c8, 2);
            p.l(-20.0, -36.0, 20.0, -36.0, 0xb9c0c8, 2);
            p.l(20.0, -36.0, 56.0, -24.0, 0xb9c0c8, 2);
            p.r(-64, -27, 10, 5, 0x2a2d33);
            p.r(54, -27, 10, 5, 0x2a2d33);
            // il campanello a sinistra
            p.e(-36.0, -38.0, 5.0, 4.0, 0x6d7584);
            p.e(-36.0, -38.5, 4.0, 3.2, 0xd5d9de);
            p.r(-37, -43, 2, 2, 0x9aa1ad);
            p.glove(-58.0, -25.0, glove);
            p.glove(58.0, -25.0, glove);
            if (0.5..1.2).contains(&u) || (GO..GO + 0.7).contains(&u) {
                p.text("DRIN!", -40, -58, 0xffd54a, 2);
            }
        }
        Seat::Comandi => {
            p.r(-(w / k) / 2, -30, w / k, 30, 0x1b2230);
            p.r(-(w / k) / 2, -31, w / k, 2, 0x5a6478);
            for i in 0..12 {
                let blink = on && ((u * 6.0) as i64 + i * 7) % 5 != 0;
                let c = if blink { [0x4cd37b, 0xffd54a, 0xff5a52, 0x2b8fd6][(i % 4) as usize] } else { 0x2a3140 };
                p.r(-90 + i * 6, -24, 3, 2, c);
            }
            match skin {
                "ufo" => {
                    p.e(0.0, -14.0, 12.0, 9.0, 0x0d0f14);
                    p.e(0.0, -14.0, 11.0, 8.0, 0x0f3d2a);
                    let a = u * 4.0;
                    p.l(0.0, -14.0, a.cos() * 10.0, -14.0 + a.sin() * 7.0, 0x4cd37b, 1);
                    p.r(4, -18, 2, 2, 0x9fffb0);
                }
                "aereo" => {
                    p.l(-14.0, -30.0, -14.0, -6.0, 0x2a2d33, 3);
                    p.l(14.0, -30.0, 14.0, -6.0, 0x2a2d33, 3);
                    p.l(-14.0, -6.0, 14.0, -6.0, 0x2a2d33, 3);
                    p.glove(-14.0, -24.0, glove);
                    p.glove(14.0, -24.0, glove);
                }
                _ => {
                    p.r(-12, -20, 24, 14, 0x0d0f14);
                    let n = if u < 1.0 {
                        ""
                    } else if u < 1.5 {
                        "3"
                    } else if u < 2.0 {
                        "2"
                    } else if u < GO {
                        "1"
                    } else {
                        "0"
                    };
                    p.text(n, 0, -18, 0xff5a52, 2);
                }
            }
            // la leva della spinta: in fondo fino al via, poi tutta avanti
            let lv = if u < GO { 0.0 } else { ((u - GO) * 5.0).min(1.0) };
            p.r(52, -28, 4, 22, 0x0d0f14);
            let y = -10.0 - lv * 14.0;
            p.l(54.0, -4.0, 54.0, y, 0x9aa1ad, 1);
            p.e(54.0, y, 4.0, 3.0, col);
            p.glove(54.0, y + 4.0, glove);
        }
        Seat::Maniglia => {
            for i in 0..14 {
                let x = -66 + i * 10;
                p.r(x, -26, 1, 26, 0xb9c0c8);
            }
            p.r(-70, -26, 140, 1, 0xb9c0c8);
            p.r(-70, -13, 140, 1, 0x9aa1ad);
            p.r(-74, -34, 148, 6, 0xd84a3a);
            p.r(-74, -34, 148, 1, 0xff8a7a);
            p.glove(-40.0, -31.0, glove);
            p.glove(40.0, -31.0, glove);
        }
        Seat::Braccioli => {
            for s in [-1, 1] {
                p.r(if s < 0 { -(w / k) / 2 } else { (w / k) / 2 - 26 }, -22, 26, 22, 0x2a2d33);
                p.r(if s < 0 { -(w / k) / 2 } else { (w / k) / 2 - 26 }, -22, 26, 3, 0x4a4f58);
                p.glove(s as f64 * ((w / k) / 2 - 14) as f64, -22.0, glove);
            }
            // le gambe del pilota in avanti, scarpe in punta
            for s in [-1.0, 1.0] {
                p.l(s * 12.0, 0.0, s * 9.0, -26.0, 0x2f3746, 7);
                p.e(s * 12.0, -28.0, 6.0, 4.0, 0x1b1e24);
                p.r((s * 12.0) as i64 - 4, -31, 8, 1, 0xf4f6f8);
            }
            p.e(0.0, 6.0, 34.0, 10.0, dark(col, 0.7));
        }
        Seat::Vasca => {
            let hw = ((w / k) / 2) as f64;
            p.e(0.0, 6.0, hw * 0.95, 34.0, 0xf4f6f8);
            p.e(0.0, 8.0, hw * 0.82, 27.0, 0x6fc3f0);
            for i in 0..8 {
                let x = -hw * 0.6 + i as f64 * hw * 0.17;
                let y = -6.0 - ((u * 2.0 + i as f64 * 0.37) % 1.0) * 14.0;
                p.e(x, y, 1.6, 1.6, 0xe8f6ff);
            }
            // la paperella sul bordo
            p.e(hw * 0.5, -24.0, 7.0, 5.0, 0xffd54a);
            p.e(hw * 0.5 + 4.0, -30.0, 4.0, 4.0, 0xffd54a);
            p.r((hw * 0.5) as i64 + 7, -30, 3, 2, 0xff8a1f);
            p.r((hw * 0.5) as i64 + 4, -32, 1, 1, 0x0d0f14);
            if (0.6..1.3).contains(&u) {
                p.text("QUACK!", (hw * 0.5) as i64, -50, 0xffd54a, 1);
            }
        }
        Seat::Briglie => animal(&mut p, skin, col, u, on),
    }
    lights(p.fr, k, u);
}

/// La chiave nel cruscotto: gira e accende.
fn key(p: &mut P, x: i64, y: i64, u: f64) {
    let turn = ((u - 0.25) / 0.3).clamp(0.0, 1.0);
    p.e(x as f64, y as f64, 4.0, 4.0, 0x0d0f14);
    p.e(x as f64, y as f64, 3.0, 3.0, 0x3a404b);
    let a = -std::f64::consts::FRAC_PI_2 * turn;
    let (dx, dy) = (a.cos(), a.sin());
    p.l(x as f64, y as f64, x as f64 + dx * 7.0, y as f64 + dy * 7.0, 0xd9b44a, 1);
    p.e(x as f64 + dx * 8.0, y as f64 + dy * 8.0, 2.5, 2.5, 0xd9b44a);
}

fn animal(p: &mut P, skin: &str, col: u32, u: f64, on: bool) {
    let (body, mane, ear) = match skin {
        "mucca" => (0xf4f6f8, 0x1b1e24, 0xf2a5b5),
        "cavallo" => (0x8a5a2b, 0x3b2414, 0x6e4520),
        "unicorno" => (0xf4f6f8, 0xff5a8a, 0xf2a5b5),
        "patrick" => (0xa98b6b, 0x7d6448, 0xe8c0b0),
        "carletto" => (0x3b2a1f, 0x2f4f7f, 0x3b2a1f),
        "signorina" => (0x111214, 0x111214, 0xd9d4cf),
        "drago" => (0x3f8f4a, 0x2a6a33, 0x5fbf6a),
        "tartaruga" => (0x7fae5a, 0x8a6a3a, 0x6a9a4a),
        "lumaca" => (0x9fb87a, 0xc9883a, 0x9fb87a),
        "papera" => (0xf4f6f8, 0xff8a1f, 0xf4f6f8),
        "pesce" => (0x3f8fd6, 0x9fd0ff, 0x2b6fb0),
        "pinguino" => (0x1b1e24, 0xffb300, 0x1b1e24),
        "orsogufo" => (0xa87a4a, 0xe6e2da, 0x5e4228),
        _ => (0x8a5a2b, 0x3b2414, 0x6e4520),
    };
    let glove = dark(col, 0.55);
    let bob = (u * 7.0).sin() * 1.5;
    let hy = -44.0 + bob;
    match skin {
        "tartaruga" | "lumaca" => {
            // si sta sul guscio: il bordo sotto, la testa piccola davanti
            p.e(0.0, 8.0, 70.0, 22.0, dark(mane, 0.7));
            p.e(0.0, 8.0, 64.0, 18.0, mane);
            for i in 0..5 {
                p.l(-50.0 + i as f64 * 25.0, -10.0, -40.0 + i as f64 * 22.0, 0.0, dark(mane, 0.6), 1);
            }
            p.e(0.0, -22.0 + bob, 9.0, 7.0, body);
            if skin == "lumaca" {
                for s in [-1.0, 1.0] {
                    p.l(s * 4.0, -26.0 + bob, s * 9.0, -46.0 + bob, body, 1);
                    p.e(s * 9.0, -47.0 + bob, 2.5, 2.5, 0xf4f6f8);
                    p.r((s * 9.0) as i64, -48 + bob as i64, 1, 1, 0x0d0f14);
                }
            }
        }
        "orsogufo" => {
            // dorso largo di piume e testa grossa senza collo, coi ciuffi alti
            p.e(0.0, 8.0, 74.0, 26.0, dark(body, 0.7));
            p.e(0.0, 8.0, 68.0, 22.0, body);
            for i in 0..14 {
                let (x, y) = (-52.0 + (i % 7) as f64 * 17.0 + (i / 7) as f64 * 8.0, -8.0 + (i / 7) as f64 * 8.0);
                p.e(x, y, 4.0, 2.4, dark(body, 0.75));
            }
            let hy = hy + 12.0;
            p.e(0.0, hy, 22.0, 17.0, dark(body, 0.8));
            p.e(0.0, hy - 1.0, 20.0, 15.0, body);
            for s in [-1.0, 1.0] {
                p.l(s * 13.0, hy - 10.0, s * 20.0, hy - 28.0, body, 4);
                p.l(s * 19.0, hy - 26.0, s * 21.0, hy - 31.0, ear, 2);
            }
            p.l(-44.0, -6.0, -18.0, hy + 4.0, 0x5a3a1f, 1);
            p.l(44.0, -6.0, 18.0, hy + 4.0, 0x5a3a1f, 1);
            p.glove(-44.0, -6.0, glove);
            p.glove(44.0, -6.0, glove);
        }
        "carletto" | "signorina" => {
            // sulle spalle: testa vista da dietro
            let sk = if skin == "carletto" { 0x2f4f7f } else { 0xd9d4cf };
            p.e(0.0, 6.0, 46.0, 18.0, sk);
            p.e(0.0, hy + 14.0, 14.0, 16.0, body);
            if skin == "carletto" {
                p.e(0.0, hy + 2.0, 16.0, 6.0, 0x2f4f7f);
                p.r(-16, hy as i64 + 4, 32, 2, 0xf4f6f8);
                p.r(-3, hy as i64 - 2, 6, 3, 0xffd54a);
            } else {
                for i in 0..9 {
                    let x = -14.0 + i as f64 * 3.5;
                    p.l(x, hy + 4.0, x + (u * 3.0 + i as f64).sin() * 2.0, hy + 40.0, 0x111214, 1);
                }
            }
        }
        _ => {
            // collo, testa e orecchie; criniera sul collo
            for i in 0..40 {
                let y = -i as f64;
                let hw = 16.0 - i as f64 * 0.2;
                p.e(0.0, y + bob * (i as f64 / 40.0), hw, 1.2, body);
            }
            if skin == "mucca" {
                p.e(-6.0, -14.0, 5.0, 4.0, 0x1b1e24);
                p.e(7.0, -28.0, 4.0, 3.0, 0x1b1e24);
            }
            p.e(0.0, hy, 12.0, 9.0, body);
            let long = skin == "patrick";
            for s in [-1.0, 1.0] {
                if long {
                    p.l(s * 4.0, hy - 6.0, s * 8.0, hy - 30.0, body, 3);
                    p.l(s * 5.0, hy - 8.0, s * 8.5, hy - 26.0, ear, 1);
                } else if skin == "orsogufo" {
                    // ciuffi di piume sulle orecchie
                    p.l(s * 7.0, hy - 6.0, s * 12.0, hy - 18.0, body, 3);
                    p.l(s * 12.0, hy - 18.0, s * 13.0, hy - 21.0, ear, 1);
                } else if skin == "pesce" {
                    p.l(s * 10.0, hy + 4.0, s * 26.0, hy - 4.0, ear, 2);
                } else {
                    p.e(s * 11.0, hy - 6.0, 4.0, 2.5, body);
                    p.e(s * 11.0, hy - 6.0, 2.5, 1.5, ear);
                }
            }
            match skin {
                "mucca" => {
                    for s in [-1.0, 1.0] {
                        p.l(s * 6.0, hy - 8.0, s * 9.0, hy - 13.0, 0xe8dcc0, 1);
                    }
                }
                "unicorno" => {
                    p.l(0.0, hy - 8.0, 0.0, hy - 24.0, 0xf5c542, 2);
                    for (i, c) in [0xff5a5a, 0xffb13b, 0xffd54a, 0x4cd37b, 0x2b8fd6, 0xa36bff].iter().enumerate() {
                        p.r(-2, (hy as i64) + 8 + i as i64 * 5, 4, 5, *c);
                    }
                }
                "drago" => {
                    for i in 0..5 {
                        let y = hy + 10.0 + i as f64 * 7.0;
                        p.l(-2.0, y, 0.0, y - 5.0, mane, 2);
                    }
                    for s in [-1.0, 1.0] {
                        p.l(s * 5.0, hy - 6.0, s * 10.0, hy - 16.0, 0xe8dcc0, 1);
                    }
                    if (GO - 0.1..GO + 0.6).contains(&u) {
                        let q = (u - GO + 0.1) / 0.7;
                        p.e(0.0, hy - 16.0 - q * 20.0, 6.0 + q * 10.0, 4.0 + q * 6.0, 0xff9800);
                        p.e(0.0, hy - 16.0 - q * 20.0, 3.0 + q * 6.0, 2.0 + q * 4.0, 0xffd54a);
                    }
                }
                "pesce" => {
                    p.l(0.0, hy - 4.0, 0.0, hy - 18.0, mane, 2);
                    for i in 0..6 {
                        let ph = (u * 1.5 + i as f64 * 0.17) % 1.0;
                        p.e(-30.0 + i as f64 * 12.0, -10.0 - ph * 30.0, 1.5, 1.5, 0xe8f6ff);
                    }
                }
                "papera" | "pinguino" => p.r(-2, hy as i64 - 10, 4, 2, mane),
                "orsogufo" => {
                    // piume a scaglie sul collo
                    for i in 0..5 {
                        let y = hy + 10.0 + i as f64 * 6.0;
                        p.e(-5.0, y, 3.0, 2.0, mane);
                        p.e(5.0, y + 3.0, 3.0, 2.0, mane);
                    }
                }
                "cavallo" | "patrick" => {
                    for i in 0..6 {
                        p.r(-2, (hy as i64) + 8 + i * 5, 4, 4, mane);
                    }
                }
                _ => {}
            }
            // briglie dalle mani alla testa
            p.l(-46.0, -6.0, -10.0, hy + 4.0, 0x5a3a1f, 1);
            p.l(46.0, -6.0, 10.0, hy + 4.0, 0x5a3a1f, 1);
            p.glove(-46.0, -6.0, glove);
            p.glove(46.0, -6.0, glove);
        }
    }
    let cry = match skin {
        "mucca" => "MUU!",
        "cavallo" | "unicorno" => "IIIH!",
        "papera" => "QUA QUA!",
        "orsogufo" => "HUU HUU!",
        _ => "",
    };
    if on && !cry.is_empty() && (0.6..1.3).contains(&u) {
        p.text(cry, 30, -76, 0xffffff, 1);
    }
}

/// Il semaforo in alto: cinque rosse, poi «VIA!».
fn lights(fr: &mut Frame, k: i64, u: f64) {
    let w = fr.w as i64;
    let n = if u < 0.8 { 0 } else { (((u - 0.8) / 0.3) as i64 + 1).min(5) };
    if u < GO {
        let (bw, x0) = (5 * 11 * k + 3 * k, w / 2 - (5 * 11 * k + 3 * k) / 2);
        fr.rect(x0, 3 * k, bw, 12 * k, rgb(0x1b1f27));
        for i in 0..5 {
            let x = x0 + 2 * k + i * 11 * k;
            fr.rect(x, 5 * k, 9 * k, 8 * k, rgb(0x0d0f14));
            let lit = i < n;
            fr.rect(x + k, 6 * k, 7 * k, 6 * k, rgb(if lit { 0xff3b30 } else { 0x3a1414 }));
            if lit {
                fr.rect(x + 2 * k, 7 * k, 2 * k, 2 * k, rgb(0xff9a8a));
            }
        }
    } else if u < GO + 0.8 {
        let sc = 4 * k;
        let tw = text_w("VIA!", sc);
        let y = 10 * k + round(((u - GO) * 30.0).min(4.0)) as i64 * k;
        fr.text("VIA!", w / 2 - tw / 2 + k, y + k, rgb(0x0d0f14), sc);
        fr.text("VIA!", w / 2 - tw / 2, y, rgb(0x4cd37b), sc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_skin_ha_un_posto() {
        for s in crate::models::SKINS {
            let _ = seat(s);
            for (w, h) in [(0, 0), (1, 1), (8, 8), (37, 61), (220, 140), (420, 300)] {
                let mut fr = Frame::new(w, h);
                for u in [0.0, 0.7, 1.6, GO, GO + 0.3, DUR] {
                    overlay(&mut fr, s, 0xe53935, u, (h / 3) as i64);
                    dither(&mut fr, u / DUR);
                }
            }
        }
        assert_eq!(seat("mucca"), Seat::Briglie);
        assert_eq!(seat("taxi"), Seat::Volante);
    }

    #[test]
    fn fermi_fino_al_via() {
        assert_eq!(advance(GO - 0.01), 0.0);
        assert!(advance(GO + 1.0) > 100.0);
    }
}
