//! Il cruscotto della strada vera: cartello del limite, velocità del mezzo, nome della via; e la
//! foto dell'autovelox, che è un ricordo e non una multa.

use super::cartelli::tondo_limite;
use super::testo::{accorcia, insegna, largo, largo3, scrivi, scrivi3};
use super::{Mezzo, Strada};
use crate::canvas::{rgb, Frame};
use crate::draw::Cache;
use crate::sol::Sky;

/// Secondi fra una foto e l'altra: i dispositivi veri a volte sono a poche centinaia di metri.
const PAUSA: f64 = 60.0;
const DURA: f64 = 3.2;
/// Quanto resta scritto un nome (secondi): il tempo di leggerlo anche a ×3,5.
const LEGGI: f64 = 1.5;
const PAROLE: [&str; 6] = ["SORRIDI!", "CHE POSA!", "VENUTA BENE!", "DA CORNICE!", "BEL PROFILO!", "CHEESE!"];

#[derive(Default)]
pub struct Cruscotto {
    /// metro del quadro prima
    m0: Option<f64>,
    ultima: Option<f64>,
    foto: Option<(f64, Frame, u32, u32, &'static str)>,
    n: usize,
    /// le cose col nome lungo la strada, e quella che si legge adesso (da quando)
    nomi: Vec<(f64, String, u32, u32, u8)>,
    ora: Option<(f64, usize)>,
    /// i posti passati, per la raccolta: tutti quelli della strada e gli ultimi presi (disegno, quando)
    posti: Vec<(f64, usize)>,
    presi: Vec<(usize, f64)>,
    /// niente lampo per chi ha chiesto meno movimento
    pub calmo: bool,
}

fn c(v: u32) -> u32 {
    rgb(v)
}

impl Cruscotto {
    /// Quando si passa davanti a un autovelox vero sopra il limite: scatta la foto.
    pub fn passo(&mut self, st: &mut Strada, cache: &mut Cache, me: &Mezzo, molt: f64, t: f64) {
        let m = me.m;
        let prima = self.m0.replace(m).unwrap_or(m);
        if self.nomi.is_empty() {
            self.nomi = st.nomi();
            self.posti = st.posti_belli();
        }
        self.passa(st, m, prima, molt, t);
        if (m - prima).abs() > 60.0 {
            self.presi.clear();
        }
        if m > prima && m - prima <= 60.0 {
            let i = self.posti.partition_point(|p| p.0 <= prima);
            for p in self.posti[i..].iter().take_while(|p| p.0 <= m) {
                if self.presi.last().is_none_or(|u| t - u.1 > 0.35) {
                    self.presi.push((p.1, t));
                }
            }
            if self.presi.len() > 5 {
                self.presi.remove(0);
            }
        }
        if self.foto.as_ref().is_some_and(|f| t - f.0 > DURA || t < f.0) {
            self.foto = None;
        }
        // un salto lungo il percorso non è un passaggio
        if m <= prima || m - prima > 60.0 || self.ultima.is_some_and(|u| t - u < PAUSA && t >= u) || molt <= 1.0 {
            return;
        }
        if st.velox.iter().any(|v| *v > prima && *v <= m) {
            let l = st.qui(m).limite;
            let f = st.foto(cache, me, t);
            self.foto = Some((t, f, (l as f64 * molt).round() as u32, l, PAROLE[self.n % PAROLE.len()]));
            self.n += 1;
            self.ultima = Some(t);
        }
    }

    /// Il nome scritto adesso, anche per chi ascolta lo schermo.
    pub fn nome(&self) -> Option<&str> {
        self.ora.map(|(_, k)| self.nomi[k].1.as_str())
    }

    /// Sceglie il nome da mostrare: resta almeno [`LEGGI`] secondi, anche se la cosa è già passata.
    fn passa(&mut self, st: &Strada, m: f64, prima: f64, molt: f64, t: f64) {
        if (m - prima).abs() > 60.0 || self.ora.is_some_and(|o| t < o.0) {
            self.ora = None;
        }
        if self.ora.is_some_and(|o| t - o.0 < LEGGI) {
            return;
        }
        // quello che si affianca nel prossimo secondo, prima i più riconoscibili
        let v = st.qui(m).limite as f64 / 3.6 * molt;
        let (a, b) = (m + 1.0, m + v * 1.1 + 6.0);
        let i = self.nomi.partition_point(|n| n.0 < a);
        let gia = self.ora.map(|o| o.1);
        let k = (i..self.nomi.len())
            .take_while(|k| self.nomi[*k].0 < b)
            .filter(|k| Some(*k) != gia)
            .max_by_key(|k| (self.nomi[*k].4, usize::MAX - k));
        if self.m0.is_none() {
            return;
        }
        self.ora = match k {
            Some(k) => Some((t, k)),
            None => self.ora.filter(|o| t - o.0 < LEGGI + 0.6),
        };
    }

    /// L'insegna di ciò che passa: appoggiata sopra (o sotto) il cruscotto, che sta in (x, y).
    pub fn insegna(&self, fr: &mut Frame, x: i64, y: i64) {
        let Some((_, k)) = self.ora else { return };
        let (_, n, fondo, lettere, _) = &self.nomi[k];
        let n = accorcia(n, fr.w as i64 - 2 * x - 10, largo);
        let w = largo(&n) + 8;
        fr.rect(x, y, w, 13, c(0x1a1a1e));
        fr.rect(x + 1, y + 1, w - 2, 11, c(*lettere));
        fr.rect(x + 2, y + 2, w - 4, 9, c(*fondo));
        scrivi(fr, &n, x + 4, (y + 3) as f64, c(*lettere), 1, 0.0);
    }

    /// La raccolta: i posti appena passati entrano uno alla volta accanto al cruscotto, e quanti sono.
    pub fn raccolta(&self, fr: &mut Frame, m: f64, t: f64, x: i64, y: i64) {
        for (j, (i, da)) in self.presi.iter().rev().take(4).enumerate() {
            let e = ((t - da) / 0.3).clamp(0.0, 1.0);
            let su = ((1.0 - e) * (1.0 - e) * 16.0) as i64;
            let (a, b) = (x + 8 + j as i64 * 16, y + 8 - if j == 0 { su } else { 0 });
            fr.pell(a as f64, b as f64, 8.4, 8.4, c(0x15171c), 1.0, None);
            fr.pell(a as f64, b as f64, 7.4, 7.4, c(0xfffdf4), 1.0, None);
            super::insegne::oggetto(fr, *i, a, b, 1, Sky::Day);
        }
        let n = self.posti.partition_point(|p| p.0 <= m);
        let s = format!("{n} POSTI SU {}", self.posti.len());
        fr.rect_a(x, y + 18, largo3(&s) + 6, 9, c(0x0d1220), 0.78);
        scrivi3(fr, &s, x + 3, (y + 20) as f64, c(0xf6f7fb), 0.0);
    }

    /// Il cruscotto con l'angolo in alto a sinistra in (x, y): 28 pixel di altezza.
    pub fn disegna(&self, fr: &mut Frame, st: &Strada, m: f64, molt: f64, x: i64, y: i64) {
        let p = st.qui(m);
        let v = (p.limite as f64 * molt).round() as u32;
        let vs = v.to_string();
        let sc = 3;
        let max = (fr.w as i64 - x - 40).clamp(96, 128);
        let nome = {
            let n = if p.nome.is_empty() {
                p.sigla.clone()
            } else if p.sigla.is_empty() || p.scena.urbana() {
                p.nome.clone()
            } else {
                // la sigla solo se ci sta: meglio il nome intero
                let n = format!("{} {}", p.sigla, p.nome);
                if largo3(&insegna(&n)) <= max {
                    n
                } else {
                    p.nome.clone()
                }
            };
            let n = if !n.is_empty() {
                n
            } else if p.scena == super::dati::Scena::Svincolo {
                "Svincolo".into()
            } else {
                String::new()
            };
            accorcia(&insegna(&n), max, largo3)
        };
        let w = (26 + largo(&vs) * sc + 6 + largo3("KM/H").max(18) + 4).max(largo3(&nome) + 8);
        // lastra scura, leggibile su qualunque cosa
        let (y, alta) = if nome.is_empty() { (y + 10, 26) } else { (y, 36) };
        fr.rect_a(x, y + 1, w, alta - 2, c(0x0d1220), 0.78);
        fr.rect_a(x + 1, y, w - 2, alta, c(0x0d1220), 0.78);
        tondo_limite(fr, x + 13, y + 13, 10, p.limite, Sky::Day);
        // bianca al limite, poi più calda: superare è un merito, non un allarme
        let r = v as f64 / p.limite.max(1) as f64;
        let col = c(if r <= 1.01 {
            0xf6f7fb
        } else if r < 2.0 {
            0xffc940
        } else {
            0xff8a3c
        });
        scrivi(fr, &vs, x + 27, (y + 3) as f64, col, sc, 0.0);
        scrivi3(fr, "KM/H", x + 27 + largo(&vs) * sc + 3, (y + 19) as f64, c(0xb8c0d4), 0.0);
        // quanto si sale o si scende, quando si sente
        let pend = (st.profilo.pendenza(m) * 100.0).round() as i64;
        if pend.abs() >= 3 {
            let (a, b) = (x + 27 + largo(&vs) * sc + 3, y + 4);
            for i in 0..5 {
                let q = if pend > 0 { i + 1 } else { 5 - i };
                fr.rect(a + i, b + 5 - q, 1, q, c(0xf6f7fb));
            }
            scrivi3(fr, &format!("{}%", pend.abs()), a + 7, b as f64, c(0xf6f7fb), 0.0);
        }
        scrivi3(fr, &nome, x + 4, (y + 28) as f64, c(0xdfe5f2), 0.0);
    }

    /// Il lampo (piano, una volta) e la foto ricordo in alto a destra, sotto `y`.
    pub fn ricordo(&self, fr: &mut Frame, t: f64, y: i64) {
        let Some((t0, f, v, l, parola)) = &self.foto else { return };
        let e = t - t0;
        if e < 0.0 {
            return;
        }
        if !self.calmo && e < 0.22 {
            let (w, h) = (fr.w as i64, fr.h as i64);
            fr.rect_a(0, 0, w, h, c(0xffffff), 0.4 * (1.0 - e / 0.22));
        }
        // entra da destra, resta, esce
        let u = (e / 0.35).min(1.0).min(((DURA - e) / 0.35).max(0.0));
        let u = u * u * (3.0 - 2.0 * u);
        let (w, h) = (f.w as i64 + 8, f.h as i64 + 26);
        let x = fr.w as i64 - ((w + 5) as f64 * u).round() as i64;
        fr.rect_a(x + 2, y + 2, w, h, c(0x000000), 0.35);
        fr.rect(x, y, w, h, c(0x2a2620));
        fr.rect(x + 1, y + 1, w - 2, h - 2, c(0xfaf6ea));
        for j in 0..f.h as i64 {
            for i in 0..f.w as i64 {
                fr.put(x + 4 + i, y + 4 + j, f.px[(j * f.w as i64 + i) as usize]);
            }
        }
        let s = format!("{v}");
        let a = x + 5;
        let b = y + 6 + f.h as i64;
        scrivi(fr, &s, a, b as f64, c(0xc8481c), 1, 0.0);
        scrivi3(fr, &format!("SU {l}"), a + largo(&s) + 3, (b + 2) as f64, c(0x5a5248), 0.0);
        scrivi(fr, parola, x + (w - largo(parola)) / 2, (b + 10) as f64, c(0x2a2620), 1, 0.0);
    }
}
