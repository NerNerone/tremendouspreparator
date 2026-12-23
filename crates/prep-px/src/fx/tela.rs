//! La tela degli effetti: un ritaglio di schermo dove ogni pixel è un tono (0 = vuoto), non un
//! colore. Le forme si fondono per tono, come le fiamme disegnate a mano: prima si timbra tutto
//! il tono scuro, poi quello più chiaro sopra; alla fine la tavolozza dà i colori e un contorno
//! solo chiude tutta la macchia. Niente trasparenze: chi svanisce si buca a retino.

use crate::canvas::rgb;
use crate::draw::{Item, Prim};
use crate::scene::Camera;

/// Soglie del retino 4×4.
const RETINO: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

pub(super) type P2 = (f64, f64);

pub(super) struct Tela {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    px: Vec<u8>,
    /// le righe di un poligono, da riusare
    righe: Vec<(f64, f64)>,
    /// il riquadro davvero timbrato (x0, y0, x1, y1), nella tela
    usato: [i32; 4],
    /// quanto resta del timbro: 1 pieno, 0 niente (retino)
    pub pieno: f64,
    /// un tono più scuro non copre uno più chiaro
    pub fondi: bool,
}

impl Tela {
    /// La tela che contiene i punti con un margine `m`, tagliata sul quadro.
    pub fn attorno(c: &Camera, pt: &[P2], m: f64) -> Tela {
        let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for p in pt {
            a = (a.0.min(p.0), a.1.min(p.1));
            b = (b.0.max(p.0), b.1.max(p.1));
        }
        let f = |v: f64, hi: usize| v.clamp(-2.0, hi as f64 + 2.0) as i32;
        let (x0, y0) = (f(a.0 - m, c.w), f(a.1 - m, c.h));
        let (x1, y1) = (f(b.0 + m + 1.0, c.w), f(b.1 + m + 1.0, c.h));
        let (w, h) = ((x1 - x0).max(0), (y1 - y0).max(0));
        Tela {
            x0,
            y0,
            w,
            h,
            px: vec![0; (w * h) as usize],
            righe: vec![],
            usato: [w, h, -1, -1],
            pieno: 1.0,
            fondi: true,
        }
    }
    /// Una tela larga `w` e alta `h` attorno a (x, y), senza tagliarla sul quadro.
    pub fn foglio(x: f64, y: f64, w: f64, h: f64) -> Tela {
        let (w, h) = (w.ceil() as i32 + 6, h.ceil() as i32 + 6);
        Tela {
            x0: x as i32 - w / 2,
            y0: y as i32 - h / 2,
            w,
            h,
            px: vec![0; (w * h) as usize],
            righe: vec![],
            usato: [w, h, -1, -1],
            pieno: 1.0,
            fondi: true,
        }
    }
    /// Una riga di pixel, da `xa` a `xb` compresi (coordinate dello schermo).
    fn riga(&mut self, y: i32, xa: i32, xb: i32, k: u8) {
        let yy = y - self.y0;
        if yy < 0 || yy >= self.h {
            return;
        }
        let (a, b) = ((xa - self.x0).max(0), (xb - self.x0).min(self.w - 1));
        if b < a {
            return;
        }
        let u = &mut self.usato;
        *u = [u[0].min(a), u[1].min(yy), u[2].max(b), u[3].max(yy)];
        let i = (yy * self.w) as usize;
        let fondi = self.fondi;
        let r = &mut self.px[i + a as usize..=i + b as usize];
        if self.pieno >= 1.0 {
            if fondi {
                r.iter_mut().for_each(|v| *v = (*v).max(k));
            } else {
                r.fill(k);
            }
        } else {
            let s = (self.pieno * 16.0) as u8;
            let base = ((y & 3) << 2) as usize;
            for (j, v) in r.iter_mut().enumerate() {
                let x = a + self.x0 + j as i32;
                if RETINO[base | (x & 3) as usize] < s && (!fondi || k > *v) {
                    *v = k;
                }
            }
        }
    }
    pub fn punto(&mut self, p: P2, k: u8) {
        let x = tondo(p.0);
        self.riga(tondo(p.1), x, x, k);
    }
    /// Quadrato di lato `n` pixel centrato in `p`.
    pub fn dado(&mut self, p: P2, n: i32, k: u8) {
        let (x, y) = (tondo(p.0 - (n - 1) as f64 / 2.0), tondo(p.1 - (n - 1) as f64 / 2.0));
        for j in 0..n {
            self.riga(y + j, x, x + n - 1, k);
        }
    }
    pub fn disco(&mut self, p: P2, r: f64, k: u8) {
        self.ovale(p, r, r, k);
    }
    pub fn ovale(&mut self, p: P2, rx: f64, ry: f64, k: u8) {
        if !(rx > 0.2 && ry > 0.2) {
            return;
        }
        if rx < 0.75 && ry < 0.75 {
            return self.punto(p, k);
        }
        let (ya, yb) = (tondo(p.1 - ry), tondo(p.1 + ry));
        let inv = 1.0 / (ry + 0.35);
        for y in ya.max(self.y0)..=yb.min(self.y0 + self.h - 1) {
            let d = (y as f64 - p.1) * inv;
            let q = 1.0 - d * d;
            if q > 0.0 {
                let w = rx * q.sqrt();
                self.riga(y, tondo(p.0 - w), tondo(p.0 + w), k);
            }
        }
    }
    /// Tratto da `a` (mezzo spessore `ra`) a `b` (`rb`).
    pub fn tratto(&mut self, a: P2, b: P2, ra: f64, rb: f64, k: u8) {
        let l = (b.0 - a.0).abs().max((b.1 - a.1).abs()).min(500.0);
        let passo = (ra.min(rb) * 0.8).max(1.0);
        let n = (l / passo).ceil().max(1.0) as i32;
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let p = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            let r = ra + (rb - ra) * u;
            if r < 0.75 {
                self.punto(p, k);
            } else {
                self.disco(p, r, k);
            }
        }
    }
    /// Spezzata: ogni punto col suo mezzo spessore.
    pub fn nastro(&mut self, v: &[(P2, f64)], k: u8) {
        for q in v.windows(2) {
            self.tratto(q[0].0, q[1].0, q[0].1, q[1].1, k);
        }
    }
    /// Poligono pieno (convesso o quasi: una striscia per riga).
    pub fn poli(&mut self, v: &[P2], k: u8) {
        let lo = v.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let hi = v.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        if v.is_empty() || !lo.is_finite() || !hi.is_finite() {
            return;
        }
        let (ya, yb) = (tondo(lo).max(self.y0), tondo(hi).min(self.y0 + self.h - 1));
        if ya > yb {
            return;
        }
        // lato per lato: ogni riga tiene il punto più a sinistra e quello più a destra
        let quota = |y: i32| (y as f64).clamp(lo + 0.01, (hi - 0.01).max(lo + 0.01));
        let mut righe = std::mem::take(&mut self.righe);
        righe.clear();
        righe.resize((yb - ya + 1) as usize, (f64::MAX, f64::MIN));
        for i in 0..v.len() {
            let (p, q) = (v[i], v[(i + 1) % v.len()]);
            let k = (q.0 - p.0) / (q.1 - p.1);
            let (a, b) = (p.1.min(q.1), p.1.max(q.1));
            for y in (tondo(a) - 1).max(ya)..=(tondo(b) + 1).min(yb) {
                let yc = quota(y);
                if (p.1 <= yc) != (q.1 <= yc) {
                    let x = p.0 + (yc - p.1) * k;
                    let r = &mut righe[(y - ya) as usize];
                    *r = (r.0.min(x), r.1.max(x));
                }
            }
        }
        for (y, (a, b)) in (ya..).zip(&righe) {
            if a <= b {
                self.riga(y, tondo(*a), tondo(*b), k);
            }
        }
        self.righe = righe;
    }
    /// Scintilla a quattro punte: bracci lunghi `r`, nucleo `k` e punte `k2`.
    pub fn stella(&mut self, p: P2, r: f64, k: u8, k2: u8) {
        let n = tondo(r);
        let (x, y) = (tondo(p.0), tondo(p.1));
        for i in -n..=n {
            let t = if i.abs() * 2 > n { k2 } else { k };
            self.riga(y, x + i, x + i, t);
            self.riga(y + i, x, x, t);
        }
        if n >= 3 {
            self.riga(y - 1, x - 1, x + 1, k);
            self.riga(y + 1, x - 1, x + 1, k);
        }
    }
    /// Svuota dentro un ovale: gli sbuffi si aprono da dentro.
    pub fn buca(&mut self, p: P2, r: f64) {
        let f = std::mem::replace(&mut self.fondi, false);
        self.disco(p, r, 0);
        self.fondi = f;
    }
    /// Il disegno finito: `pal[k - 1]` è il colore del tono `k`; il contorno gira attorno a tutto
    /// tranne ai toni in `nudi` (un bit per tono).
    pub fn chiudi(self, d: f64, pal: &[u32], contorno: Option<u32>, nudi: u32, out: &mut Vec<Item>) {
        let [ux, uy, vx, vy] = self.usato;
        if vx < ux {
            return;
        }
        // solo la parte timbrata, con un pixel attorno per il contorno
        let (ax, ay) = ((ux - 1).max(0) as usize, (uy - 1).max(0) as usize);
        let (bx, by) = ((vx + 2).min(self.w) as usize, (vy + 2).min(self.h) as usize);
        let (w, h, sw) = (bx - ax, by - ay, self.w as usize);
        let mut col = [0u32; 16];
        for (c, p) in col[1..].iter_mut().zip(pal) {
            *c = rgb(*p);
        }
        let bordo = contorno.map_or(0, rgb);
        // una copia con una cornice vuota: ogni pixel ha i suoi quattro vicini
        let l = w + 2;
        let mut q = vec![0u8; l * (h + 2)];
        for y in 0..h {
            let i = (ay + y) * sw + ax;
            q[(y + 1) * l + 1..][..w].copy_from_slice(&self.px[i..i + w]);
        }
        // chi non vuole il contorno, per i vicini è come se non ci fosse
        let m = if nudi == 0 {
            None
        } else {
            Some(q.iter().map(|k| if nudi >> (k & 31) & 1 == 0 { *k } else { 0 }).collect::<Vec<u8>>())
        };
        let m = m.as_deref().unwrap_or(&q);
        let mut px = vec![0u32; w * h];
        for (y, o) in px.chunks_exact_mut(w).enumerate() {
            let i = (y + 1) * l + 1;
            let (r, su, giu) = (&q[i..i + w], &m[i - l..i - l + w], &m[i + l..i + l + w]);
            let (sin, des) = (&m[i - 1..i - 1 + w], &m[i + 1..i + 1 + w]);
            for x in 0..w {
                // il contorno sta fuori, sui pixel vuoti che toccano la macchia
                o[x] = if r[x] != 0 {
                    col[(r[x] & 15) as usize]
                } else if su[x] | giu[x] | sin[x] | des[x] != 0 {
                    bordo
                } else {
                    0
                };
            }
        }
        out.push(Item::fx(d, vec![Prim::Toppa(self.x0 as i64 + ax as i64, self.y0 as i64 + ay as i64, w, px)]));
    }
}

/// All'intero più vicino (metà in su), senza passare dal `floor` di libreria, lento dove il
/// processore non ha l'istruzione.
#[inline(always)]
fn tondo(x: f64) -> i32 {
    let v = x + 0.5;
    let i = v as i32;
    i.saturating_sub((i as f64 > v) as i32)
}

/// Un numero «a caso» fra 0 e 1, sempre lo stesso per gli stessi tre numeri.
pub(super) fn caso(a: i64, b: i64, c: i64) -> f64 {
    let mut x = (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (b as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ (c as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    x = x.wrapping_mul(0xd6e8_feb8_6659_fd93);
    x ^= x >> 32;
    (x >> 40) as f64 / (1u64 << 24) as f64
}

/// Parte frazionaria, sempre positiva.
pub(super) fn fra(x: f64) -> f64 {
    x - x.floor()
}
