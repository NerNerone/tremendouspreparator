//! Il quadro su cui si disegna: pixel `abgr` (byte r, g, b, a), primitive a pixel interi senza
//! sfumature (rettangoli, poligoni, ellissi, scritte a pixel), sprite.

use crate::js::round;
use crate::sol::Sprite;

#[derive(Clone)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

/// Mescola `c` (abgr) sopra `d` con opacità `a`.
pub fn blend(d: u32, c: u32, a: f64) -> u32 {
    let m = |k: u32| {
        let (x, y) = ((d >> k & 255) as f64, (c >> k & 255) as f64);
        (round(x + (y - x) * a).clamp(0.0, 255.0) as u32) << k
    };
    (255 << 24) | m(16) | m(8) | m(0)
}

/// Da 0xRRGGBB a abgr.
pub fn rgb(c: u32) -> u32 {
    (255 << 24) | (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255)
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame { w, h, px: vec![0xff000000; w * h] }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if self.w != w || self.h != h {
            *self = Frame::new(w, h);
        }
    }

    #[inline]
    pub fn put(&mut self, x: i64, y: i64, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }

    #[inline]
    pub fn put_a(&mut self, x: i64, y: i64, c: u32, a: f64) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.px[i] = if a >= 1.0 { c } else { blend(self.px[i], c, a) };
        }
    }

    /// `fillRect` su coordinate già intere.
    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32) {
        self.rect_a(x, y, w, h, c, 1.0);
    }

    /// Come `fillRect`: larghezza o altezza negative vanno all'indietro.
    pub fn rect_a(&mut self, x: i64, y: i64, w: i64, h: i64, c: u32, a: f64) {
        let (x, w) = if w < 0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0 { (y + h, -h) } else { (y, h) };
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w as i64), (y + h).min(self.h as i64));
        for yy in y0..y1 {
            for xx in x0..x1 {
                let i = yy as usize * self.w + xx as usize;
                self.px[i] = if a >= 1.0 { c } else { blend(self.px[i], c, a) };
            }
        }
    }

    /// Lo sprite con il suo punto d'origine in (x, y) (già arrotondati), con opacità `a`.
    pub fn sprite(&mut self, s: &Sprite, x: i64, y: i64, a: f64) {
        self.sprite_with(s, x, y, a, |c| c);
    }

    /// Come [`Frame::sprite`], ma ogni colore passa da `map` (es. la sagoma scura).
    pub fn sprite_with(&mut self, s: &Sprite, x: i64, y: i64, a: f64, map: impl Fn(u32) -> u32) {
        for sy in 0..s.h {
            let yy = y + sy as i64;
            if yy < 0 || yy >= self.h as i64 {
                continue;
            }
            for sx in 0..s.w {
                let v = s.px[sy * s.w + sx];
                if v == 0 {
                    continue;
                }
                self.put_a(x + sx as i64, yy, map(rgb(v & 0xff_ffff)), a);
            }
        }
    }

    /// Immagine già con la luce (pixel abgr, 0 = vuoto) con l'angolo in alto a sinistra in (x, y).
    pub fn img(&mut self, px: &[u32], w: usize, x: i64, y: i64) {
        let (fw, fh) = (self.w as i64, self.h as i64);
        // colonne del ritaglio dentro il quadro
        let (a, b) = ((-x).clamp(0, w as i64), (fw - x).clamp(0, w as i64));
        if a >= b {
            return;
        }
        for (j, r) in px.chunks_exact(w).enumerate() {
            let yy = y + j as i64;
            if yy < 0 || yy >= fh {
                continue;
            }
            let i = (yy * fw + x + a) as usize;
            for (o, &v) in self.px[i..i + (b - a) as usize].iter_mut().zip(&r[a as usize..b as usize]) {
                if v != 0 {
                    *o = v;
                }
            }
        }
    }

    /// Poligono pieno (o a scacchiera con `dith`), riga per riga come nei mockup.
    pub fn pfill(&mut self, pts: &[[f64; 2]], c: u32, a: f64, dith: bool) {
        let (mut y0, mut y1) = (1e9f64, -1e9f64);
        for p in pts {
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        if !y0.is_finite() || !y1.is_finite() {
            return;
        }
        let (ya, yb) = (round(y0).max(-1.0) as i64, round(y1).min(self.h as f64 + 1.0) as i64);
        for y in ya..=yb {
            let yc = y as f64 + 0.5;
            let (mut lo, mut hi) = (1e9f64, -1e9f64);
            for i in 0..pts.len() {
                let p = pts[i];
                let q = pts[(i + 1) % pts.len()];
                if (p[1] <= yc) != (q[1] <= yc) {
                    let x = p[0] + (yc - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
            }
            if hi < lo {
                continue;
            }
            let (ra, rb) = (round(lo) as i64, round(hi) as i64);
            if !dith {
                self.rect_a(ra, y, (rb - ra).max(1), 1, c, a);
            } else {
                let mut x = ra + ((ra + y) & 1);
                while x < rb {
                    self.put_a(x, y, c, a);
                    x += 2;
                }
            }
        }
    }

    /// Ellisse piena; con `ok` solo sui pixel che lo permettono.
    #[allow(clippy::too_many_arguments)]
    pub fn pell(&mut self, x: f64, y: f64, rx: f64, ry: f64, c: u32, a: f64, ok: Option<&dyn Fn(i64, i64) -> bool>) {
        let rx = round(rx).max(1.0);
        let ry = round(ry).max(1.0) as i64;
        let (X, Y) = (round(x) as i64, round(y) as i64);
        for j in -ry..=ry {
            let w = round(rx * (1.0 - (j as f64 / (ry as f64 + 0.5)).powi(2)).max(0.0).sqrt()) as i64;
            match ok {
                None => self.rect_a(X - w, Y + j, w * 2 + 1, 1, c, a),
                Some(ok) => {
                    for i in -w..=w {
                        if ok(X + i, Y + j) {
                            self.put_a(X + i, Y + j, c, a);
                        }
                    }
                }
            }
        }
    }

    /// Ellisse piena girata: `u` sono i due semiassi (sullo schermo).
    pub fn ombra(&mut self, x: f64, y: f64, u: [[f64; 2]; 2], c: u32, a: f64, ok: Option<&dyn Fn(i64, i64) -> bool>) {
        let [p, q] = u;
        let (mx, my) = (p[0].hypot(q[0]), p[1].hypot(q[1]).max(1.0));
        // mai più sottile di tre righe
        let k = my / p[1].hypot(q[1]).max(1e-6);
        let (p, q) = ([p[0], p[1] * k], [q[0], q[1] * k]);
        let det = p[0] * q[1] - p[1] * q[0];
        if !(det.abs() > 1e-6 && x.is_finite() && y.is_finite()) || mx > 4096.0 || my > 4096.0 {
            return;
        }
        let (X, Y) = (round(x) as i64, round(y) as i64);
        let (rx, ry) = (mx.ceil() as i64, my.ceil() as i64);
        for j in -ry..=ry {
            for i in -rx..=rx {
                let (dx, dy) = (i as f64, j as f64);
                let (e, f) = ((dx * q[1] - dy * q[0]) / det, (dy * p[0] - dx * p[1]) / det);
                if e * e + f * f <= 1.0 && ok.is_none_or(|ok| ok(X + i, Y + j)) {
                    self.put_a(X + i, Y + j, c, a);
                }
            }
        }
    }

    /// Segmento a pixel interi; `dot` lo tratteggia (due accesi, uno spento).
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: u32, a: f64, dot: bool) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().clamp(1.0, 400.0) as i64;
        for i in 0..=n {
            if dot && i % 3 == 2 {
                continue;
            }
            let u = i as f64 / n as f64;
            self.put_a(round(x0 + (x1 - x0) * u) as i64, round(y0 + (y1 - y0) * u) as i64, c, a);
        }
    }

    /// Scritta a pixel (lettere 3×5), scala `sc`.
    pub fn text(&mut self, s: &str, x: i64, y: i64, c: u32, sc: i64) {
        let mut cx = x;
        for ch in s.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for (i, b) in g.bytes().enumerate() {
                if b == b'1' {
                    self.rect(cx + (i as i64 % 3) * sc, y + (i as i64 / 3) * sc, sc, sc, c);
                }
            }
            cx += 4 * sc;
        }
    }
}

pub fn text_w(s: &str, sc: i64) -> i64 {
    s.chars().count() as i64 * 4 * sc - sc
}

fn glyph(c: char) -> &'static str {
    match c {
        'A' => "010101111101101",
        'B' => "110101110101110",
        'C' => "011100100100011",
        'D' => "110101101101110",
        'E' => "111100110100111",
        'F' => "111100110100100",
        'G' => "011100101101011",
        'H' => "101101111101101",
        'I' => "111010010010111",
        'K' => "101101110101101",
        'L' => "100100100100111",
        'M' => "101111111101101",
        'N' => "110101101101101",
        'O' => "010101101101010",
        'P' => "110101110100100",
        'Q' => "010101101110011",
        'R' => "110101110101101",
        'S' => "011100010001110",
        'T' => "111010010010010",
        'U' => "101101101101111",
        'V' => "101101101101010",
        'Z' => "111001010100111",
        'J' => "001001001101010",
        'W' => "101101111111101",
        'X' => "101101010101101",
        'Y' => "101101010010010",
        '0' => "111101101101111",
        '1' => "010110010010111",
        '2' => "110001010100111",
        '3' => "110001010001110",
        '4' => "101101111001001",
        '5' => "111100110001110",
        '6' => "011100111101111",
        '7' => "111001010010010",
        '8' => "111101111101111",
        '9' => "111101111001110",
        '^' => "010111010010010",
        '>' => "100010001010100",
        '<' => "001010100010001",
        '.' => "000000000000010",
        '!' => "010010010000010",
        '-' => "000000111000000",
        '+' => "000010111010000",
        ':' => "000010000010000",
        '\'' => "010010000000000",
        '"' => "101101000000000",
        '&' => "010101010101011",
        '/' => "001001010100100",
        ',' => "000000000010100",
        '(' => "010100100100010",
        ')' => "010001001001010",
        '%' => "101001010100101",
        _ => "000000000000000",
    }
}
