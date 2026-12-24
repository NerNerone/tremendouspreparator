//! Strade vere per lo study day, fatte sul momento: percorso di Valhalla, tessere vettoriali di
//! OpenFreeMap, colori e altezze da fonti libere. Qui ci sono solo conti: la rete e le immagini le
//! porta chi chiama ([`Servizi`]), così gira uguale su telefono, computer e browser.
//!
//! La strada si fa a tratte di 30 km e alla fine è un file solo (docs/FORMATI.md, «Study day»).

mod genera;
pub mod luoghi;
mod mvt;
mod nomi;
mod piano;
mod pianta;
mod raccolta;
mod suolo;

pub use raccolta::{prepara, Errore, Immagine, Posto, Richiesta, Servizi};

/// `Math.round`: a metà si va in su, anche sotto zero.
pub(crate) fn tondo(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// File di righe uguali: una lettera per valore e quante volte di fila (base 36).
pub(crate) fn corse(g: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < g.len() {
        let mut j = i;
        while j < g.len() && g[j] == g[i] {
            j += 1;
        }
        s.push((b'a' + g[i]) as char);
        if j - i > 1 {
            let (mut n, mut c) = (j - i, vec![]);
            while n > 0 {
                c.push(b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"[n % 36] as char);
                n /= 36;
            }
            s.extend(c.iter().rev());
        }
        i = j;
    }
    s
}

/// Riempie un poligono con buchi (pari-dispari), riga per riga: `riga` dice dove sta la riga j,
/// `colonna` in che caselle cade un tratto.
pub(crate) fn tagli(anelli: &[Vec<[f64; 2]>], y: f64, t: &mut Vec<f64>) {
    t.clear();
    for p in anelli {
        for w in p.windows(2) {
            let ([ax, ay], [bx, by]) = (w[0], w[1]);
            if (ay > y) != (by > y) {
                t.push(ax + (bx - ax) * (y - ay) / (by - ay));
            }
        }
    }
    t.sort_by(f64::total_cmp);
}
