//! Le distanze tra i mezzi in pista. La posizione vera (quanto si è studiato) può mettere due mezzi
//! uno sopra l'altro; per vederli bene ognuno arretra quanto basta per non toccare chi gli sta
//! davanti. Due mezzi in corsie diverse stanno affiancati solo se tra le corsie c'è posto per
//! entrambi interi (visti di tre quarti, quello sulla corsia lontana non deve finire dietro
//! all'altro); altrimenti uno sta dietro all'altro. La pista è un anello: chi
//! è indietro di un giro e passa nello stesso punto viene distanziato come gli altri.
//! Qui anche come si muovono, quadro per quadro, la posizione disegnata e l'arretramento.

/// Un mezzo in pista: posizione vera lungo la pista (anche oltre un giro), corsia (-1, 0, 1) e
/// ingombro del modello (lunghezza e larghezza, in unità di pista).
#[derive(Clone, Copy, Debug)]
pub struct Auto {
    pub s: f64,
    pub corsia: i32,
    pub lungo: f64,
    pub largo: f64,
}

/// Aria tra due mezzi in fila.
const ARIA: f64 = 12.0;

/// Di quanto deve stare dietro `b` rispetto ad `a` (davanti), con le corsie a `passo` di distanza.
fn distanza(a: &Auto, b: &Auto, passo: f64) -> f64 {
    let lato = (a.corsia - b.corsia).abs() as f64 * passo;
    if lato >= a.largo + b.largo {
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

/// Posizione disegnata di un mezzo (in giri) che segue quella data dalla gara: tra un
/// aggiornamento e l'altro avanza alla sua velocità, e quando arriva un dato nuovo recupera lo
/// scarto un po' alla volta (in gara mai all'indietro). Salta solo se lo scarto è enorme
/// (entrata in vista, riallineamenti grossi).
#[derive(Clone, Copy, Debug)]
pub struct Segui {
    /// ultimo dato ricevuto: posizione, velocità e quando è arrivato (secondi)
    f: f64,
    v: f64,
    t: f64,
    /// posizione disegnata e ultimo quadro
    x: f64,
    ultimo: f64,
}

/// Secondi al massimo che si va avanti da soli dopo l'ultimo dato: senza dati nuovi (app in
/// sottofondo, rete ferma) il mezzo si ferma lì invece di correre via.
const AVANTI: f64 = 8.0;

/// Scarto (giri) oltre il quale si salta invece di recuperare.
const SALTO: f64 = 0.05;
/// In quanti secondi si recupera lo scarto.
const RECUPERO: f64 = 0.4;

impl Segui {
    /// `dato`: quando sono stati calcolati `f` e `v`; `t`: adesso (secondi).
    pub fn new(f: f64, v: f64, dato: f64, t: f64) -> Segui {
        let dato = dato.min(t).max(t - AVANTI);
        let x = f + v * (t - dato);
        Segui { f, v, t: dato, x, ultimo: t }
    }

    /// Un quadro: `f` e `v` come li dà la gara (giri, giri al secondo), calcolati all'istante
    /// `dato`; `t` adesso (secondi).
    pub fn passo(&mut self, f: f64, v: f64, dato: f64, t: f64) -> f64 {
        if f != self.f || v != self.v {
            (self.f, self.v, self.t) = (f, v, dato.min(t).max(t - AVANTI));
        }
        let dt = (t - self.ultimo).clamp(0.0, 0.5);
        self.ultimo = t;
        let meta = self.f + self.v * (t - self.t).min(AVANTI);
        // oltre `AVANTI` senza dati non si va più avanti da soli
        let x = if t - self.t < AVANTI { self.x + self.v * dt } else { self.x };
        let err = meta - x;
        self.x = if err.abs() > SALTO || !x.is_finite() {
            meta
        } else {
            let nx = x + err * (1.0 - (-dt / RECUPERO).exp());
            if self.v > 0.0 {
                nx.max(self.x)
            } else {
                nx
            }
        };
        self.x
    }
}

/// Arretramento disegnato che va verso quello voluto come una molla smorzata: parte e si ferma
/// senza strappi (quando uno sorpassa, chi resta dietro scivola indietro).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scivola {
    pub g: f64,
    v: f64,
}

/// Secondi circa per arrivare.
const SCIVOLA: f64 = 0.9;

impl Scivola {
    pub fn new(g: f64) -> Scivola {
        Scivola { g, v: 0.0 }
    }

    /// Un quadro di `dt` secondi verso `voluto`.
    pub fn passo(&mut self, voluto: f64, dt: f64) -> f64 {
        self.passo_in(voluto, dt, SCIVOLA)
    }

    /// Si resta a `g`, con velocità `v`: qualcosa ha fermato la molla.
    pub fn ferma(&mut self, g: f64, v: f64) {
        (self.g, self.v) = (g, v);
    }

    pub fn velocita(&self) -> f64 {
        self.v
    }

    /// Come [`Scivola::passo`], arrivando in circa `secondi`.
    pub fn passo_in(&mut self, voluto: f64, dt: f64, secondi: f64) -> f64 {
        let w = 4.0 / secondi;
        let x = w * dt.clamp(0.0, 0.5);
        let e = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
        let d = self.g - voluto;
        let k = (self.v + w * d) * dt;
        self.v = (self.v - w * k) * e;
        self.g = voluto + (d + k) * e;
        if !self.g.is_finite() {
            *self = Scivola::new(voluto);
        }
        self.g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: f64 = 9000.0;
    fn a(s: f64, corsia: i32) -> Auto {
        Auto { s, corsia, lungo: 66.0, largo: 30.0 }
    }

    /// La gara dà le posizioni in f32, una volta al secondo: anche dopo 2000 giri in un giorno il
    /// mezzo va a velocità costante, senza tremare.
    #[test]
    fn dopo_ore_di_gara_non_trema() {
        for giri in [0.0f64, 200.0, 2000.0] {
            let v = 3.5 / 60.0;
            let mut s = Segui::new(giri, v, 0.0, 0.0);
            let mut x = giri;
            for k in 1..1800 {
                let t = k as f64 / 30.0;
                let dato = t.floor();
                let nx = s.passo((giri + v * dato) as f32 as f64, v as f32 as f64, dato, t);
                if k > 60 {
                    let r = (nx - x) / (v / 30.0);
                    assert!((r - 1.0).abs() < 0.03, "dopo {giri} giri: {r}");
                }
                x = nx;
            }
        }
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
        // anche due corsie più in là non c'è posto per entrambi: in fila
        assert_eq!(d[2], -156.0);
    }

    #[test]
    fn corsie_larghe_affiancati() {
        let d = arretra(&[a(500.0, -1), a(500.0, 0), a(500.0, 1)], L, 62.0);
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
    fn scivola_senza_strappi_e_senza_superare() {
        let mut s = Scivola::new(0.0);
        let (mut x, mut v) = (0.0, 0.0);
        for k in 0..120 {
            let y = s.passo(-78.0, 1.0 / 60.0);
            assert!(y <= x + 1e-9 && y >= -78.0 - 1e-9, "{k}: {y}");
            // la velocità cambia poco da un quadro all'altro
            assert!(((y - x) - v).abs() < 0.6, "{k}: {}", (y - x) - v);
            (x, v) = (y, y - x);
        }
        assert!(x < -77.0);
    }

    /// Gara simulata: aggiornamenti circa ogni secondo, a intervalli irregolari, quadri a 60 al
    /// secondo. La posizione disegnata deve avanzare senza scatti (prima tornava indietro a ogni
    /// aggiornamento e poi saltava avanti).
    #[test]
    fn segui_senza_rimbalzi() {
        let v = 1.0 / 60.0;
        let mut seg: Option<Segui> = None;
        let (mut dato, mut prossimo, mut prossimo_dato) = ((0.0, v), 0.0, 0.0);
        let mut prima: Option<(f64, f64)> = None;
        let mut t = 0.0;
        for k in 0..6000 {
            if t >= prossimo {
                dato = (10.0 + v * t, v);
                prossimo_dato = t;
                prossimo = t + 0.7 + (k % 7) as f64 * 0.11;
            }
            let ora = t + 0.01 + (k % 3) as f64 * 0.002;
            // la posizione è del momento dell'aggiornamento, il quadro arriva un po' dopo
            let s = seg.get_or_insert(Segui::new(dato.0, dato.1, prossimo_dato, ora));
            let x = s.passo(dato.0, dato.1, prossimo_dato, ora);
            if let Some((px, pt)) = prima {
                let vel = (x - px) / (ora - pt);
                assert!((vel - v).abs() < v * 0.05, "{k}: {vel} invece di {v}");
            }
            prima = Some((x, ora));
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn segui_recupera_senza_tornare_indietro_e_salta_se_lontano() {
        let v = 0.01;
        let mut s = Segui::new(5.0, v, 0.0, 0.0);
        let mut x = 5.0;
        // il dato arriva più indietro di quanto disegnato: si rallenta, mai all'indietro
        for k in 1..120 {
            let t = k as f64 / 60.0;
            let y = s.passo(5.0 - 0.01, v, 0.5, t);
            assert!(y >= x, "{k}");
            x = y;
        }
        // molto più avanti (entrata in vista): si salta
        assert_eq!(s.passo(7.0, v, 2.0, 2.0), 7.0);
        // aperta la vista con un dato di mezzo secondo fa: parte già dove deve essere
        let mut s = Segui::new(5.0, v, 1.5, 2.0);
        assert!((s.passo(5.0, v, 1.5, 2.0) - (5.0 + v * 0.5)).abs() < 1e-12);
    }

    /// Vista riaperta dopo minuti in sottofondo, col dato vecchio: il mezzo non scappa avanti di
    /// minuti (prima finiva fuori di 300 s di strada) e senza dati nuovi si ferma dopo `AVANTI`.
    #[test]
    fn segui_con_dato_vecchio_non_scappa() {
        let v = 0.01;
        let mut s = Segui::new(5.0, v, -300.0, 0.0);
        let x = s.passo(5.0, v, -300.0, 0.0);
        assert!(x <= 5.0 + v * AVANTI + 1e-9, "{x}");
        let mut y = x;
        for k in 1..=600 {
            y = s.passo(5.0, v, -300.0, k as f64 / 30.0);
        }
        assert!(y <= 5.0 + v * AVANTI + 1e-9, "{y}");
        // arriva il dato nuovo: si riparte da lì
        assert!((s.passo(5.3, v, 20.0, 20.0) - 5.3).abs() < 1e-9);
    }
}
