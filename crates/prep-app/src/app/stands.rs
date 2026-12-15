//! Spalti del Gran Premio: un riquadro di pubblico visto dall'alto per lato della pista,
//! disegnato una volta all'inizio della gara con il colore dell'accento (seggiolini, cappellini,
//! bandiere), come nel mockup. Tre versioni: tranquilli, in piedi che esultano, e in bianco e nero
//! per il foto finish. Si ripete in orizzontale: le due corsie fra i gradini cadono sui bordi.

use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

/// Larghezza del riquadro (due campate fra le corsie), in pixel della scena.
pub(crate) const TW: f32 = 576.0;
/// Altezza: muretto, rete e 24 file di gradini.
pub(crate) const TH: f32 = 470.0;
const ROWS: i32 = 24;
const SP: f32 = 18.0;
const ROW_H: f32 = 19.0;
/// Corsia fra i gradini ogni 16 posti.
const AS: f32 = 16.0 * SP;

const SHIRT: [u32; 10] =
    [0xe53935, 0x1e88e5, 0xfdd835, 0x43a047, 0xf4f4f4, 0x8e24aa, 0xfb8c00, 0x263238, 0x00acc1, 0xf06292];
const SKIN: [u32; 5] = [0xf1c27d, 0xe0ac69, 0xc68642, 0x8d5524, 0xffdbac];
const HAIR: [u32; 6] = [0x2b1d14, 0x4a3021, 0x111111, 0xb5893e, 0x6d4c41, 0x9e9e9e];
const FLAGS: [u32; 7] = [0xffd84a, 0xe5484d, 0x2fb36d, 0x3b82f6, 0xf2a33a, 0xffffff, 0xb48cff];

/// Numero fisso in 0..1 per (a, b, c), come `hsh` del mockup.
pub(crate) fn hsh(a: f64, b: f64, c: f64) -> f64 {
    let v = (a * 127.1 + b * 311.7 + c * 74.7).sin() * 43758.5453;
    v - v.floor()
}

fn paint(rgb: u32, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (a.clamp(0.0, 1.0) * 255.0) as u8);
    p.anti_alias = true;
    p
}

fn shade(rgb: u32, k: f32) -> u32 {
    let f = |v: u32| ((v & 255) as f32 * k) as u32;
    (f(rgb >> 16) << 16) | (f(rgb >> 8) << 8) | f(rgb)
}

struct Cv {
    pm: Pixmap,
    tr: Transform,
}

impl Cv {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: u32, a: f32) {
        if let Some(r) = Rect::from_xywh(x, y, w.max(0.01), h.max(0.01)) {
            self.pm.fill_rect(r, &paint(rgb, a), self.tr, None);
        }
    }
    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgb: u32, a: f32) {
        if let Some(r) = Rect::from_xywh(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry) {
            if let Some(p) = PathBuilder::from_oval(r) {
                self.pm.fill_path(&p, &paint(rgb, a), FillRule::Winding, self.tr, None);
            }
        }
    }
    fn lines(&mut self, segs: &[(f32, f32, f32, f32)], w: f32, rgb: u32, a: f32, round: bool) {
        let mut pb = PathBuilder::new();
        for &(x0, y0, x1, y1) in segs {
            pb.move_to(x0, y0);
            pb.line_to(x1, y1);
        }
        if let Some(p) = pb.finish() {
            let st =
                Stroke { width: w, line_cap: if round { LineCap::Round } else { LineCap::Butt }, ..Default::default() };
            self.pm.stroke_path(&p, &paint(rgb, a), &st, self.tr, None);
        }
    }
}

/// Un riquadro di spalti. `top`: sopra la pista (i tifosi guardano in giù); `cheer`: in piedi
/// che esultano; `accent`: colore dell'accento (0xRRGGBB); `scale`: pixel per pixel della scena.
pub(crate) fn tile(top: bool, cheer: bool, accent: u32, scale: f32) -> Pixmap {
    let (w, h) = ((TW * scale).ceil() as u32, (TH * scale).ceil() as u32);
    let mut cv = Cv { pm: Pixmap::new(w.max(1), h.max(1)).expect("spalti"), tr: Transform::from_scale(scale, scale) };
    let s: f32 = if top { -1.0 } else { 1.0 };
    let edge = if top { TH } else { 0.0 };
    let dy = -s; // verso la pista
    let (seat, seat_d) = (shade(accent, 0.85), shade(accent, 0.5));
    cv.rect(0.0, 0.0, TW, TH, 0x1f2126, 1.0);
    for k in 0..ROWS {
        let yk = edge + s * (16.0 + k as f32 * ROW_H);
        cv.rect(0.0, yk - ROW_H / 2.0, TW, ROW_H, if k % 2 == 1 { 0x26282e } else { 0x2c2f35 }, 1.0);
        cv.rect(0.0, yk + s * ROW_H / 2.0 - 1.0, TW, 2.0, 0xffffff, 0.06);
        // corsie fra i gradini
        let mut a = 0.0;
        while a <= TW {
            cv.rect(a - 8.0, yk - ROW_H / 2.0, 16.0, ROW_H, if k % 2 == 1 { 0x3a3d44 } else { 0x43464e }, 1.0);
            cv.rect(a - 8.0, yk + s * ROW_H / 2.0 - 1.0, 16.0, 2.0, 0xffffff, 0.12);
            a += AS;
        }
        let off = (k % 2) as f32 * SP / 2.0;
        for i in -1i32..=32 {
            // il riquadro si ripete: stessi tifosi ogni 32 posti
            let ii = i.rem_euclid(32) as f64;
            let (kk, ss) = (k as f64, s as f64);
            let (r1, r2, r3) = (hsh(ii, kk, ss), hsh(kk, ii, ss + 3.0), hsh(ii + 7.0, kk - 3.0, ss));
            let x = i as f32 * SP + off + (r2 as f32 - 0.5) * 3.0;
            let y = yk + (r3 as f32 - 0.5) * 2.0;
            let wx = x.rem_euclid(AS);
            if !(12.0..=AS - 12.0).contains(&wx) {
                continue;
            }
            // seggiolino dietro la persona
            cv.rect(x - 6.5, y - dy * 6.0 - 2.5, 13.0, 5.0, seat_d, 1.0);
            cv.rect(x - 6.5, y - dy * 6.0 - 2.5, 13.0, 3.0, seat, 1.0);
            if r1 < 0.05 {
                cv.rect(x - 6.5, y - 3.0, 13.0, 7.0, seat, 1.0);
                continue;
            }
            let e = if cheer { 0.45 + 0.55 * r2 as f32 } else { 0.0 };
            let b = e * (r3 as f32 * 6.0).sin().abs() * 3.0;
            let yy = y + dy * b * 0.6;
            let sk = SKIN[(r1 * 97.0) as usize % SKIN.len()];
            let sh = SHIRT[(r2 * 71.0) as usize % SHIRT.len()];
            if e > 0.45 {
                cv.lines(
                    &[(x - 5.0, yy, x - 8.0, yy + dy * (5.0 + b)), (x + 5.0, yy, x + 8.0, yy + dy * (5.0 + b))],
                    2.4,
                    sk,
                    1.0,
                    true,
                );
            }
            cv.ellipse(x, yy - dy * 1.6, 7.4, 4.6, 0x000000, 0.35);
            cv.ellipse(x, yy, 7.0, 4.6, sh, 1.0);
            cv.ellipse(x, yy + dy * 1.4, 5.0, 2.4, 0xffffff, 0.18);
            let cap = hsh(ii + 3.0, kk + 5.0, ss) < 0.16;
            let hc = if cap {
                if hsh(ii, kk + 9.0, ss) < 0.5 {
                    accent
                } else {
                    0xf4f4f4
                }
            } else {
                HAIR[(r3 * 53.0) as usize % HAIR.len()]
            };
            cv.ellipse(x, yy + dy * 2.4, 3.2, 3.2, sk, 1.0);
            cv.ellipse(x, yy + dy * 0.9, 3.9, 3.9, hc, 1.0);
            if cap {
                cv.ellipse(x, yy + dy * 4.2, 3.6, 1.6, hc, 1.0);
            }
            cv.ellipse(x - 1.2, yy + dy * 0.2, 1.3, 1.3, 0xffffff, 0.22);
            // bandiere
            if r3 < 0.07 {
                let fl =
                    if r2 < 0.5 { accent } else { FLAGS[(i.rem_euclid(32) as usize * 5 + k as usize) % FLAGS.len()] };
                let wv = 0.5;
                cv.lines(&[(x + 6.0, yy, x + 6.0, yy + dy * 16.0)], 1.2, 0xdddddd, 1.0, false);
                let mut pb = PathBuilder::new();
                pb.move_to(x + 6.0, yy + dy * 16.0);
                pb.quad_to(x + 14.0, yy + dy * (13.0 + wv * 6.0), x + 20.0 + wv * 3.0, yy + dy * 13.0);
                pb.line_to(x + 18.0 + wv * 3.0, yy + dy * 7.0);
                pb.quad_to(x + 13.0, yy + dy * (8.0 + wv * 5.0), x + 6.0, yy + dy * 8.0);
                pb.close();
                if let Some(p) = pb.finish() {
                    cv.pm.fill_path(&p, &paint(fl, 1.0), FillRule::Winding, cv.tr, None);
                }
            }
        }
        // le file più lontane si scuriscono
        if k > 1 {
            cv.rect(0.0, yk - ROW_H / 2.0 - 3.0, TW, ROW_H + 3.0, 0x08090c, ((k - 1) as f32 * 0.045).min(0.5));
        }
    }
    // muretto e rete di protezione
    let wy = if top { edge - 6.0 } else { edge };
    cv.rect(0.0, wy, TW, 6.0, 0xcfd3d9, 1.0);
    let (fy0, fy1) = if top { (edge - 6.0, edge - 15.0) } else { (edge + 6.0, edge + 15.0) };
    let mut segs = Vec::new();
    let mut x = 0.0;
    while x < TW {
        segs.push((x, fy0, x + 5.0, fy1));
        segs.push((x + 5.0, fy0, x, fy1));
        x += 5.0;
    }
    cv.lines(&segs, 1.0, 0xdce1e8, 0.35, false);
    let mut x = 0.0;
    while x < TW {
        cv.rect(x - 1.0, fy0.min(fy1), 2.0, 9.0, 0x9aa0a8, 1.0);
        x += 60.0;
    }
    cv.pm
}

/// In bianco e nero, più contrastato (il fermo immagine del foto finish).
pub(crate) fn mono(pm: &Pixmap) -> Pixmap {
    let mut out = pm.clone();
    for px in out.data_mut().as_chunks_mut::<4>().0 {
        let l = 0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32;
        let a = px[3] as f32;
        let v = (((l - a / 2.0) * 1.35 + a / 2.0) * 1.05).clamp(0.0, a) as u8;
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
    out
}

/// Per Slint (i pixel di tiny-skia sono già premoltiplicati).
pub(crate) fn image(pm: &Pixmap) -> slint::Image {
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(pm.data(), pm.width(), pm.height());
    slint::Image::from_rgba8_premultiplied(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_have_people_and_mono_is_grey() {
        let a = tile(true, false, 0x1a73e8, 1.0);
        assert_eq!((a.width(), a.height()), (TW as u32, TH as u32));
        // gente diversa da chi esulta, e il bianco e nero è grigio
        let c = tile(true, true, 0x1a73e8, 1.0);
        assert_ne!(a.data(), c.data());
        let m = mono(&a);
        assert!(m.data().as_chunks::<4>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    }
}
