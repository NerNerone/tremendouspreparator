//! Le distanze tra i mezzi in pista. La posizione vera (quanto si è studiato) può mettere due mezzi
//! uno sopra l'altro; per vederli bene ognuno arretra quanto basta per non toccare chi gli sta
//! davanti. Due mezzi in corsie vicine possono stare affiancati solo se le corsie sono abbastanza
//! distanti per la loro larghezza; altrimenti uno sta dietro all'altro. La pista è un anello: chi
//! è indietro di un giro e passa nello stesso punto viene distanziato come gli altri.

/// Un mezzo in pista: posizione vera lungo la pista (anche oltre un giro), corsia (-1, 0, 1) e
/// ingombro del modello (lunghezza e larghezza, in unità di pista).
#[derive(Clone, Copy, Debug)]
pub struct Auto {
    pub s: f64,
    pub corsia: i32,
    pub lungo: f64,
    pub largo: f64,
}

/// Aria tra due mezzi in fila e tra due affiancati.
const ARIA: f64 = 12.0;
const ARIA_LATO: f64 = 3.0;

/// Di quanto deve stare dietro `b` rispetto ad `a` (davanti), con le corsie a `passo` di distanza.
fn distanza(a: &Auto, b: &Auto, passo: f64) -> f64 {
    let lato = (a.corsia - b.corsia).abs() as f64 * passo;
    if lato >= (a.largo + b.largo) / 2.0 + ARIA_LATO {
        0.0
    } else {
        (a.lungo + b.lungo) / 2.0 + ARIA
    }
}

/// Di quanto arretra ognuno (zero o negativo), su una pista lunga `l` con le corsie a `passo`.
/// Chi è davanti resta davanti; si parte da chi ha più strada libera davanti a sé.
pub fn arretra(auto: &[Auto], l: f64, passo: f64) -> Vec<f64> {
    let n = auto.len();
    if n == 0 {
        return vec![];
    }
    let p: Vec<f64> = auto.iter().map(|a| a.s.rem_euclid(l)).collect();
    let mut ord: Vec<usize> = (0..n).collect();
    ord.sort_by(|&a, &b| p[b].total_cmp(&p[a]).then(a.cmp(&b)));
    // chi ha più strada libera davanti apre la fila
    let mut start = ord[0];
    let mut best = f64::NEG_INFINITY;
    for k in 0..n {
        let i = ord[k];
        let ahead = if k == 0 { p[ord[n - 1]] + l } else { p[ord[k - 1]] };
        if ahead - p[i] > best + 1e-9 {
            best = ahead - p[i];
            start = i;
        }
    }
    // posizioni srotolate all'indietro da chi apre la fila
    let u: Vec<f64> = (0..n).map(|i| p[start] - (p[start] - p[i]).rem_euclid(l)).collect();
    let mut ord: Vec<usize> = (0..n).collect();
    ord.sort_by(|&a, &b| u[b].total_cmp(&u[a]).then(a.cmp(&b)));
    let mut d = vec![0.0; n];
    for (k, &i) in ord.iter().enumerate() {
        let mut x = u[i];
        for &j in &ord[..k] {
            x = x.min(d[j] - distanza(&auto[j], &auto[i], passo));
        }
        d[i] = x;
    }
    (0..n).map(|i| d[i] - u[i]).collect()
}

/// Avvicina dolcemente l'arretramento disegnato a quello voluto (`dt` in secondi): quando uno
/// sorpassa, chi resta dietro scivola indietro invece di saltare.
pub fn verso(ora: f64, voluto: f64, dt: f64) -> f64 {
    ora + (voluto - ora) * (1.0 - 0.9f64.powf(dt * 60.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: f64 = 9000.0;
    fn a(s: f64, corsia: i32) -> Auto {
        Auto { s, corsia, lungo: 66.0, largo: 30.0 }
    }

    #[test]
    fn soli_non_si_spostano() {
        assert_eq!(arretra(&[a(500.0, 0)], L, 23.0), vec![0.0]);
        assert_eq!(arretra(&[a(500.0, 0), a(100.0, 0)], L, 23.0), vec![0.0, 0.0]);
    }

    #[test]
    fn corsie_strette_in_fila() {
        // 23 di passo, larghi 30: affiancati si toccherebbero
        let d = arretra(&[a(500.0, -1), a(500.0, 0), a(500.0, 1)], L, 23.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], -78.0);
        // due corsie più in là c'è spazio: si affianca al primo, ma resta dietro al secondo
        assert_eq!(d[2], -156.0);
    }

    #[test]
    fn corsie_larghe_affiancati() {
        let d = arretra(&[a(500.0, -1), a(500.0, 0), a(500.0, 1)], L, 49.5);
        assert_eq!(d, vec![0.0, 0.0, 0.0]);
    }

    #[test]
    fn sul_traguardo_e_tra_giri_diversi() {
        // l'una appena passata dal via, l'altra appena prima: la prima è davanti
        let d = arretra(&[a(L - 5.0, 0), a(5.0, 0)], L, 23.0);
        assert_eq!(d[1], 0.0);
        assert_eq!(d[0], -68.0);
        // indietro di un giro, nello stesso punto: distanziate lo stesso
        let d = arretra(&[a(3.0 * L + 400.0, 0), a(L + 400.0, 0)], L, 23.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], -78.0);
    }

    #[test]
    fn nessuno_si_tocca_e_l_ordine_resta() {
        let auto: Vec<Auto> = (0..12).map(|i| a(1000.0 - i as f64 * 3.0, [-1, 0, 1][i % 3])).collect();
        let d = arretra(&auto, L, 23.0);
        let x: Vec<f64> = auto.iter().zip(&d).map(|(a, d)| a.s + d).collect();
        for i in 1..x.len() {
            assert!(x[i] <= x[i - 1], "{i}: {x:?}");
        }
        for i in 0..x.len() {
            for j in 0..i {
                assert!(x[j] - x[i] >= distanza(&auto[j], &auto[i], 23.0) - 1e-9, "{j} {i}");
            }
        }
    }

    #[test]
    fn verso_si_avvicina_senza_superare() {
        let mut x = 0.0;
        for _ in 0..60 {
            let y = verso(x, 100.0, 1.0 / 60.0);
            assert!(y > x && y <= 100.0);
            x = y;
        }
        assert!(x > 99.0);
    }
}
