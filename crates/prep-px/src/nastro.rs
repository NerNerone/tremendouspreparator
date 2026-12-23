//! Il nastro della mappa a tappe: la strada tra due tappe come tracciato SVG, in pixel logici del
//! riquadro del tratto. La curva parte e arriva dritta in verticale, così i tratti si raccordano.

use std::fmt::Write;

/// Direzioni dei mezzi dall'alto (vedi `mappa::car_sprite`).
pub const DIRS: usize = 16;
const N: usize = 48;

/// Punti della curva con la distanza dall'inizio.
fn curve([x0, y0, x1, y1]: [f64; 4]) -> Vec<[f64; 3]> {
    let ym = (y0 + y1) / 2.0;
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(N + 1);
    for i in 0..=N {
        let t = i as f64 / N as f64;
        let u = 1.0 - t;
        // Bézier con i punti di controllo (x0, ym) e (x1, ym)
        let x = x0 * (u * u * u + 3.0 * u * u * t) + x1 * (3.0 * u * t * t + t * t * t);
        let y = y0 * u * u * u + ym * (3.0 * u * u * t + 3.0 * u * t * t) + y1 * t * t * t;
        let d = out.last().map_or(0.0, |p| p[2] + (x - p[0]).hypot(y - p[1]));
        out.push([x, y, d]);
    }
    out
}

/// Punto a distanza `d` dall'inizio.
fn along(c: &[[f64; 3]], d: f64) -> [f64; 2] {
    let i = c.partition_point(|p| p[2] < d).clamp(1, c.len() - 1);
    let (a, b) = (c[i - 1], c[i]);
    let k = ((d - a[2]) / (b[2] - a[2]).max(1e-9)).clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}

/// Tracciato da `from` a `to` (0–1 della lunghezza). `kind`: 0 puntini, 1 tratteggio, 2 intero.
pub fn path(ends: [f64; 4], kind: i32, from: f64, to: f64) -> String {
    let c = curve(ends);
    let len = c[N][2];
    let (a, b) = (from.clamp(0.0, 1.0) * len, to.clamp(0.0, 1.0) * len);
    let mut s = String::new();
    let mut piece = |a: f64, b: f64| {
        let p = along(&c, a);
        let _ = write!(s, "M{:.1} {:.1}", p[0], p[1]);
        for q in c.iter().filter(|q| q[2] > a && q[2] < b) {
            let _ = write!(s, "L{:.1} {:.1}", q[0], q[1]);
        }
        let p = along(&c, b);
        let _ = write!(s, "L{:.1} {:.1}", p[0], p[1]);
    };
    let (on, step) = match kind {
        0 => (0.5, 13.0),
        1 => (10.0, 22.0),
        _ => {
            if b > a {
                piece(a, b);
            }
            return s;
        }
    };
    let mut d = step / 2.0;
    while d + on <= b {
        if d >= a {
            piece(d, d + on);
        }
        d += step;
    }
    s
}

/// Dove si è a `t` (0–1) del tratto: x, y e la direzione (0–15, dalla destra in senso orario).
pub fn at(ends: [f64; 4], t: f64) -> (f64, f64, usize) {
    let c = curve(ends);
    let d = t.clamp(0.0, 1.0) * c[N][2];
    let p = along(&c, d);
    let (a, b) = (along(&c, d - 3.0), along(&c, d + 3.0));
    let k = (b[1] - a[1]).atan2(b[0] - a[0]) / std::f64::consts::TAU * DIRS as f64;
    (p[0], p[1], (k.round() as i64).rem_euclid(DIRS as i64) as usize)
}

/// Biscotto a `lobes` lobi tra i raggi `r0` e `r1`, girato di `turn` gradi, in un riquadro largo
/// `2·r1`.
pub fn scallop(lobes: i32, r0: f64, r1: f64, turn: f64) -> String {
    use std::f64::consts::TAU;
    let k = lobes.max(0) as f64;
    let n = (lobes.max(4) * 12) as usize;
    let mut s = String::new();
    for i in 0..n {
        let a = i as f64 / n as f64 * TAU;
        let r = r0 + (r1 - r0) * (0.5 + 0.5 * (k * a).cos());
        let (sin, cos) = (a - TAU / 4.0 + turn.to_radians()).sin_cos();
        let _ = write!(s, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, r1 + r * cos, r1 + r * sin);
    }
    s.push('Z');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: [f64; 4] = [250.0, 148.0, 90.0, 0.0];

    #[test]
    fn runs_from_one_stage_to_the_next() {
        let (a, b) = (at(E, 0.0), at(E, 1.0));
        assert_eq!((a.0, a.1, b.0, b.1), (250.0, 148.0, 90.0, 0.0));
        // alle tappe punta in alto (12 = −90°), a metà verso sinistra
        assert!([11, 12].contains(&a.2) && [11, 12].contains(&b.2), "{a:?} {b:?}");
        assert!((8..=10).contains(&at(E, 0.5).2));
        // sempre in avanti
        let ys: Vec<f64> = (0..=20).map(|i| at(E, i as f64 / 20.0).1).collect();
        assert!(ys.windows(2).all(|w| w[1] < w[0]));
    }

    #[test]
    fn draws_only_the_asked_part() {
        let whole = path(E, 2, 0.0, 1.0);
        assert!(whole.starts_with("M250.0 148.0L") && whole.ends_with("L90.0 0.0"));
        assert_eq!(whole.matches('M').count(), 1);
        assert!(path(E, 2, 0.0, 0.0).is_empty());
        let (half, all) = (path(E, 1, 0.0, 0.5), path(E, 1, 0.0, 1.0));
        // i trattini non si spostano mentre la strada avanza
        assert!(!half.is_empty() && all.starts_with(&half) && all.len() > half.len());
        assert!(path(E, 0, 0.0, 1.0).matches('M').count() > all.matches('M').count());
    }

    #[test]
    fn cookies_fit_their_box() {
        for (k, r0) in [(0, 21.0), (8, 17.5), (12, 18.5)] {
            let s = scallop(k, r0, 21.0, 0.0);
            let n: Vec<f64> = s.split(['M', 'L', 'Z', ' ']).filter_map(|x| x.parse().ok()).collect();
            assert!(n.iter().all(|v| (-0.1..=42.1).contains(v)), "{k}");
        }
    }
}
