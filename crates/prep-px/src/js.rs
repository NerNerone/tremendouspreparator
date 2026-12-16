//! Aritmetica come nel JavaScript dei mockup: gli stessi numeri «a caso» (posizione di alberi,
//! case, macchie) e gli stessi arrotondamenti, così la scena è identica a quella approvata.

/// `ToInt32` di JavaScript: tronca, poi modulo 2^32 con segno.
pub fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    // un intero sotto 2^63 sta in i64: il troncamento a 32 bit è il modulo 2^32 con segno
    if x.abs() < 9.2e18 {
        return x.trunc() as i64 as i32;
    }
    let m = x.trunc().rem_euclid(4_294_967_296.0);
    (if m >= 2_147_483_648.0 { m - 4_294_967_296.0 } else { m }) as i32
}

/// `x >>> 0` di JavaScript: `ToUint32`.
pub fn to_u32(x: f64) -> u32 {
    to_i32(x) as u32
}

/// `x >>> k` di JavaScript su un intero a 32 bit, rimesso con segno come fa `^`.
fn ushr(x: i32, k: u32) -> i32 {
    ((x as u32) >> k) as i32
}

/// `hash` dei mockup: `h = (n * 374761393) | 0; h = (h ^ (h >>> 13)) * 1274126177;
/// ((h ^ (h >>> 16)) >>> 0) / 4294967296`. La moltiplicazione centrale è in virgola mobile
/// (supera 2^53), come in JS.
pub fn hash(n: f64) -> f64 {
    let h = to_i32(n * 374_761_393.0);
    let a = h ^ ushr(h, 13);
    let h = to_i32(a as f64 * 1_274_126_177.0);
    ((h ^ ushr(h, 16)) as u32) as f64 / 4_294_967_296.0
}

/// `Math.round`: le metà vanno verso +∞.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Resto sempre positivo, come `mod` dei mockup.
pub fn modp(a: f64, n: f64) -> f64 {
    // `%` sui float è una funzione software lenta: per i valori della scena basta la divisione
    if n > 0.0 && a.abs() < 1e12 {
        let r = a - (a / n).floor() * n;
        if r >= n {
            r - n
        } else if r < 0.0 {
            r + n
        } else {
            r
        }
    } else {
        ((a % n) + n) % n
    }
}

pub fn clamp(x: f64, a: f64, b: f64) -> f64 {
    x.max(a).min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_come_in_js() {
        // valori presi dal browser
        let want = [
            (0.0, 0.0),
            (1.0, 0.5081244604662061),
            (7.0, 0.34309475612826645),
            (123.5, 0.5242647058330476),
            (-5.0, 0.7316016727127135),
            (100003.0, 0.7808027495630085),
            (1e9, 0.3679823996499181),
            (3.7e12, 0.6311688767746091),
        ];
        for (n, v) in want {
            assert!((hash(n) - v).abs() < 1e-12, "hash({n}) = {} invece di {v}", hash(n));
        }
    }

    #[test]
    fn to_i32_e_round() {
        assert_eq!(to_i32(4_294_967_296.0 + 5.0), 5);
        assert_eq!(to_i32(-1.5), -1);
        assert_eq!(to_i32(2_147_483_648.0), -2_147_483_648);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(modp(-1.0, 3.0), 2.0);
    }
}
