//! Quello che sta addosso al mezzo: aura di fiamme, corona, triangolo. Non si calcola un punto «più
//! o meno lì»: si parte dai pixel dello sprite già disegnato, in quel fotogramma e da quel lato,
//! perciò non può staccarsi dal corpo.

use super::tela::{caso, Tela};
use super::vista::Vista;
use crate::canvas::{rgb, Frame};
use crate::draw::{veste_item, Item};
use crate::sol::Sprite;

/// Dove si appoggia un disegno.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Posto {
    /// sul punto più alto della sagoma, calzato di qualche pixel
    Testa,
    /// di fianco alla spalla, davanti: a un pixel dal bordo
    Spalla,
}

#[derive(Clone, Debug)]
pub(crate) enum Veste {
    /// Lingue di fuoco che nascono dal bordo della sagoma: alte `alto` pixel, distanti `passo`, si
    /// piegano di `piega` pixel per ogni pixel di salita. Sotto `gambe` pixel da terra non bruciano:
    /// lì c'è il fuoco dei passi.
    Fiamme { alto: f64, passo: f64, piega: f64, gambe: f64, t: f64, sd: i64, st: i32, pal: [u32; 5], bordo: u32 },
    /// Un disegno a caratteri come in [`super::segni::timbro`], spostato di `su` pixel.
    Timbro { d: &'static [&'static str], n: f64, posto: Posto, su: f64, pal: [u32; 5], bordo: u32 },
}

impl Veste {
    /// Disegna attorno allo sprite che ha l'angolo in (sx, sy).
    pub(crate) fn disegna(&self, fr: &mut Frame, spr: &Sprite, sx: i64, sy: i64) {
        match *self {
            Veste::Fiamme { alto, passo, piega, gambe, t, sd, st, ref pal, bordo } => {
                fiamme(fr, spr, (sx, sy), [alto, passo, piega, gambe, t], sd, st, pal, bordo)
            }
            Veste::Timbro { d, n, posto, su, ref pal, bordo } => {
                let (w, h) = (d[0].len() as f64 * n, d.len() as f64 * n);
                let Some((x, y)) = attacco(spr, posto, h) else { return };
                let p = match posto {
                    // calzata sulla testa: sopra sporge solo il bordo, un pixel, perché subito dopo
                    // nell'app c'è il nome (o la foto, sul proprio mezzo)
                    Posto::Testa => (x, y + h / 2.0),
                    Posto::Spalla => (x + 3.0 + w / 2.0, y + h / 2.0),
                };
                let mut te = Tela::foglio(sx as f64 + p.0, sy as f64 + p.1 + su, w, h);
                super::segni::timbro(&mut te, (sx as f64 + p.0, sy as f64 + p.1 + su), d, n);
                let mut out = vec![];
                te.chiudi(0.0, pal, Some(bordo), 0, &mut out);
                out.iter().for_each(|i| i.toppa(fr));
            }
        }
    }
}

/// Il punto della sagoma dove si attacca un disegno alto `h` pixel, in pixel dello sprite.
fn attacco(spr: &Sprite, posto: Posto, h: f64) -> Option<(f64, f64)> {
    let cima: Vec<Option<usize>> = (0..spr.w).map(|x| (0..spr.h).find(|y| spr.px[y * spr.w + x] != 0)).collect();
    match posto {
        Posto::Testa => {
            // il punto più alto, ma vicino al centro: chi guida, non la pinna di coda
            let voto = |x: usize| cima[x].map_or(f64::MAX, |y| y as f64 + 0.9 * (x as f64 - spr.ox as f64).abs());
            let x = (0..spr.w).filter(|x| cima[*x].is_some()).min_by(|a, b| voto(*a).total_cmp(&voto(*b)))?;
            // le colonne attorno quasi alla stessa altezza: la larghezza della testa
            let y = cima[x]?;
            let testa = |x: usize| cima[x].is_some_and(|c| c.abs_diff(y) < 5);
            let a = (0..=x).rev().take_while(|x| testa(*x)).last()?;
            let b = (x..spr.w).take_while(|x| testa(*x)).last()?;
            let m = (a + b) / 2;
            let y = cima[m.max(a + 1) - 1..=(m + 1).min(b)].iter().flatten().min()?;
            // se il mezzo ha qualcosa di più alto (una coda) c'è spazio: la corona sporge un po' di più
            let alto = *cima.iter().flatten().min()?;
            Some(((a + b) as f64 / 2.0, (*y - (*y - alto).min(2)) as f64))
        }
        Posto::Spalla => {
            // a destra di tutto quello che sta alle stesse righe: non copre niente
            let y = *cima.iter().flatten().min()? + 2;
            let x = (0..spr.w).rfind(|x| (y..y + h as usize + 3).any(|y| y < spr.h && spr.px[y * spr.w + x] != 0))?;
            Some((x as f64, y as f64))
        }
    }
}

/// Le fiamme: ogni pixel vuoto guarda giù lungo la piega finché trova il corpo; brucia se è più
/// vicino di quanto è alta la lingua che passa di lì.
#[allow(clippy::too_many_arguments)]
fn fiamme(
    fr: &mut Frame,
    spr: &Sprite,
    (sx, sy): (i64, i64),
    [alto, passo, piega, gambe, t]: [f64; 5],
    sd: i64,
    st: i32,
    pal: &[u32; 5],
    bordo: u32,
) {
    let mar = (alto * piega.abs()).ceil() as usize + 3;
    let su = alto.ceil() as usize + 3;
    let (w, h) = (spr.w + 2 * mar, spr.h + su + 2);
    let pieno = |x: usize, y: usize| {
        x >= mar && y >= su && x - mar < spr.w && y - su < spr.h && spr.px[(y - su) * spr.w + x - mar] != 0
    };
    let Some(cima) = spr.px.iter().position(|p| *p != 0).map(|i| i / spr.w + su) else { return };
    let fondo = spr.px.iter().rposition(|p| *p != 0).map_or(cima, |i| i / spr.w + su);
    let corpo = (fondo - cima).max(1) as f64;
    // quanto è alta la lingua che passa per la colonna `u` (seguendo la piega)
    let lingua = |u: f64| {
        let una = |u: f64, p: f64, k: i64| {
            let q = u / p;
            let i = q.floor() as i64;
            let punta = 1.0 - (2.0 * (q - q.floor()) - 1.0).abs();
            let viva = 0.78 + 0.22 * (t * 9.0 + i as f64 * 2.3 + k as f64).sin();
            punta.powf(0.75) * (0.5 + 0.5 * caso(i, k, sd)) * viva
        };
        una(u, passo, 1).max(una(u + passo * 0.4, passo * 0.62, 2) * 0.72)
    };
    let mut q = vec![0u8; w * h];
    let scarto = |y: usize| ((h - 1 - y) as f64 * piega).round() as i64;
    for c in -(scarto(0).abs() + 1)..w as i64 + scarto(0).abs() + 1 {
        // colonna inclinata, dal basso: a che distanza sta il corpo sotto
        let (mut d, mut radice) = (f64::MAX, 0usize);
        for y in (0..h).rev() {
            let x = c + scarto(y);
            if x < 0 || x >= w as i64 {
                continue;
            }
            let x = x as usize;
            if pieno(x, y) {
                (d, radice) = (0.0, y);
                continue;
            }
            if d == f64::MAX {
                continue;
            }
            d += 1.0;
            // piena sul dorso, più bassa sulla testa (sopra c'è il nome), niente sulle gambe
            let z = (radice - cima) as f64 / corpo;
            let g = if z < 0.22 {
                0.5 + z * 2.2
            } else if ((fondo - radice) as f64) < gambe {
                0.0
            } else {
                1.0
            };
            let on = (d * 0.55 - t * 13.0).sin() * (d / alto).min(1.0) * passo * 0.22;
            // un filo di fuoco resta sempre, anche da lontano
            let l = (alto * g * lingua(c as f64 + on)).max(if g > 0.0 { 1.0 } else { 0.0 });
            if d > l {
                // la lingua finisce qui: niente ciuffi staccati più in alto
                d = f64::MAX;
                continue;
            }
            let e = d / l.max(1.0) + 0.12 * (3 - st) as f64;
            q[y * w + x] = if e < 0.3 && l > 4.0 {
                4
            } else if e < 0.58 && l > 2.5 {
                3
            } else if e < 0.84 {
                2
            } else {
                1
            };
        }
    }
    let buio = rgb(bordo);
    for y in 0..h {
        for x in 0..w {
            let k = q[y * w + x];
            let (a, b) = (sx + x as i64 - mar as i64, sy + y as i64 - su as i64);
            if k != 0 {
                fr.put(a, b, rgb(pal[k as usize - 1]));
            } else if !pieno(x, y) {
                let vicino = (x > 0 && q[y * w + x - 1] != 0)
                    || (x + 1 < w && q[y * w + x + 1] != 0)
                    || (y > 0 && q[(y - 1) * w + x] != 0)
                    || (y + 1 < h && q[(y + 1) * w + x] != 0);
                if vicino {
                    fr.put(a, b, buio);
                }
            }
        }
    }
}

impl Vista<'_> {
    /// Mette `x` addosso al mezzo com'è disegnato adesso, alla profondità `d`.
    pub(super) fn addosso(&self, x: Veste, t: f64, d: f64, out: &mut Vec<Item>) {
        out.extend(veste_item(self.c, self.car.x, self.car.y, self.car.h, self.opzioni(t, 0), x, d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Cache;
    use crate::models::SKINS;
    use crate::sol::Sky;

    /// Ogni macchia disegnata (gruppi di pixel che si toccano) sta a non più di `max` pixel dal
    /// corpo: niente fuochi, corone o cartelli per aria.
    fn staccate(spr: &Sprite, x: &Veste, max: i64) -> usize {
        let (w, h, m) = (spr.w + 120, spr.h + 120, 60i64);
        let mut fr = Frame::new(w, h);
        let vuoto = fr.px[0];
        x.disegna(&mut fr, spr, m, m);
        let corpo = |x: i64, y: i64| {
            let (x, y) = (x - m, y - m);
            x >= 0 && y >= 0 && x < spr.w as i64 && y < spr.h as i64 && spr.px[y as usize * spr.w + x as usize] != 0
        };
        let mut visto = vec![false; w * h];
        let (mut n, mut tot) = (0, 0);
        for i in 0..w * h {
            if visto[i] || fr.px[i] == vuoto {
                continue;
            }
            let (mut pila, mut tocca) = (vec![i], false);
            visto[i] = true;
            while let Some(i) = pila.pop() {
                tot += 1;
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                tocca |= (-max..=max).any(|b| (-max..=max).any(|a| corpo(x + a, y + b)));
                for (a, b) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (x, y) = (x + a, y + b);
                    let j = (y.max(0) * w as i64 + x.max(0)) as usize;
                    if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && !visto[j] && fr.px[j] != vuoto {
                        visto[j] = true;
                        pila.push(j);
                    }
                }
            }
            n += !tocca as usize;
        }
        assert!(tot > 5, "non si vede");
        n
    }

    #[test]
    fn aura_corona_e_triangolo_stanno_attaccati() {
        let mut ca = Cache::exact();
        let pal = [1, 2, 3, 4, 5];
        for skin in SKINS {
            for f in 0..8 {
                // da un lato, dall'altro, di fronte e di spalle; vicino e lontano
                for (az, a) in [(1, -0.96f64), (2, 0.96), (3, 0.1), (4, 2.2), (5, -2.2)] {
                    for s in [1.0f64, 0.5, 0.27] {
                        let spr = ca.sprite(skin, 0x2b8fd6, f, (az, a), (1, 0.26), s, Sky::Day, 0, true).unwrap();
                        let t = 2.0 + f as f64 * 0.13;
                        for (alto, st) in [(8.0, 1), (18.0, 3)] {
                            let (alto, passo, piega) = ((alto * s).max(2.5), (7.5 * s).max(3.0), a.sin() * 1.15);
                            let x = Veste::Fiamme { alto, passo, piega, gambe: 8.0 * s, t, sd: 3, st, pal, bordo: 6 };
                            assert_eq!(staccate(&spr, &x, 1), 0, "{skin} {f} {a} {s}: fiamme");
                        }
                        let d: &[&str] = &["1.1.1", "11111", "11111"];
                        for (posto, max) in [(Posto::Testa, 1), (Posto::Spalla, 6)] {
                            let x = Veste::Timbro { d, n: 1.0, posto, su: 0.0, pal, bordo: 6 };
                            assert_eq!(staccate(&spr, &x, max), 0, "{skin} {f} {a} {s}: {posto:?}");
                        }
                    }
                }
            }
        }
    }
}
