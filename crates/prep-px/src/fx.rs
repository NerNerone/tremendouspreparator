//! Gli effetti della gara. Quelli che stanno nel mondo (fiamme del ritmo, gomme calde, nastri blu
//! della concentrazione, fumo del bloccaggio, raffiche della scia, scia d'oro del primo,
//! paracadute con le funi) entrano in profondità con le skin ([`items`]), così la monoposto li
//! copre quando sono dietro. Quelli che parlano a chi guarda (bandiera gialla, coriandoli del
//! piano, record, «+1»/«-1», cortocircuito) vanno sopra, agganciati alla sagoma ([`overlays`]).

use crate::canvas::{rgb, text_w, Frame};
use crate::draw::{lod2, skin_item, Drawn, Item, Prim, SkinOpt};
use crate::js::{hash, round};
use crate::scene::{Camera, Proj};

pub const RITMO: u32 = 1;
pub const TYRES: u32 = 2;
pub const FOCUS: u32 = 4;
pub const SMOKE: u32 = 8;
pub const DRAFT: u32 = 16;
pub const YELLOW: u32 = 32;
pub const PLAN: u32 = 64;
pub const PB: u32 = 128;
pub const GOLD: u32 = 256;
pub const UP: u32 = 512;
pub const DOWN: u32 = 1024;

/// Una monoposto in gara con i suoi effetti.
#[derive(Clone, Debug, Default)]
pub struct FxCar {
    /// etichetta della skin disegnata (vedi [`SkinOpt::tag`])
    pub tag: u32,
    pub x: f64,
    pub y: f64,
    /// direzione di marcia
    pub h: f64,
    /// colore della monoposto (il paracadute è dello stesso colore)
    pub c: u32,
    /// bit qui sopra, già filtrati con [`gate`]
    pub fx: u32,
    pub zap: bool,
    pub chute: bool,
    /// livello del ritmo, 0..1 (una fiamma in più per gradino)
    pub level: f64,
    /// parte degli obiettivi di oggi fatti (coriandoli)
    pub plan: f64,
    /// sfasa le animazioni
    pub seed: u32,
}

/// Quali effetti si vedono, con le stesse regole della vista di prima: il paracadute spegne
/// fiamme, nastri e scia; fermi ai box niente effetti di corsa; il cortocircuito alza la bandiera.
pub fn gate(fx: u32, racing: bool, parked: bool, chute: bool, zap: bool) -> u32 {
    let chute = chute && !parked;
    let mut out = 0;
    if racing && !chute {
        out |= fx & (RITMO | FOCUS | DRAFT);
    }
    if racing {
        out |= fx & (TYRES | PLAN | PB | GOLD | UP | DOWN);
    }
    if !parked {
        out |= fx & SMOKE;
    }
    if zap || (!parked && fx & YELLOW != 0) {
        out |= YELLOW;
    }
    out
}

/// Opacità dell'ombra sulla livrea col cortocircuito: sfarfalla come prima.
pub fn zap_shade(t: f64, seed: u32) -> f64 {
    let m = (t * 1000.0 + seed as f64 * 377.0).rem_euclid(1300.0);
    if m < 100.0 || (550.0..580.0).contains(&m) || (920.0..950.0).contains(&m) {
        0.7
    } else {
        0.0
    }
}

fn h3(a: f64, b: f64, c: f64) -> f64 {
    hash(a * 7919.0 + b * 104_729.0 + c * 31.0 + 17.0)
}

/// Gli effetti nel mondo di ogni monoposto (prima di [`crate::draw::draw_all`]).
pub fn items(c: &Camera, cars: &[FxCar], t: f64, out: &mut Vec<Item>) {
    for car in cars {
        world(c, car, t, out);
    }
}

fn world(c: &Camera, car: &FxCar, t: f64, out: &mut Vec<Item>) {
    let (ch, sh) = (car.h.cos(), car.h.sin());
    // un punto dietro (distanza `k`), di lato (`l`) e in alto (`z`)
    let at = |k: f64, l: f64, z: f64| -> Option<Proj> { c.proj(car.x - ch * k - sh * l, car.y - sh * k + ch * l, z) };
    let sd = car.seed as f64;
    if car.chute {
        // paracadute aperto, alto dietro; le funi dal bordo della bocca al gancio
        let (back, cz) = (60.0, 34.0);
        let (bx, by) = (car.x - ch * back, car.y - sh * back);
        if let (Some(hook), Some(cp)) = (at(18.0, 0.0, 10.0), c.proj(bx, by, cz)) {
            let fr = ((t * 14.0 + sd).floor() as i64).rem_euclid(8) as u32;
            let o = SkinOpt {
                skin: "paracadute",
                c: car.c,
                i: car.seed,
                fr: Some(fr),
                s: Some(lod2(cp.s)),
                ..Default::default()
            };
            if let Some(mut it) = skin_item(c, bx, by, cz, car.h, o) {
                it.d = cp.d + 2.0;
                out.push(it);
            }
            let mut ps = vec![];
            for (dz, dy) in [(0.0, 13.0), (0.0, -13.0), (11.0, 0.0), (-11.0, 0.0)] {
                if let Some(r) = c.proj(bx + ch * 5.0 - sh * dy, by + sh * 5.0 + ch * dy, cz + dz) {
                    ps.push(Prim::Line(r.x, r.y, hook.x, hook.y, rgb(0x3a404b), 1.0, true));
                }
            }
            out.push(Item::fx(cp.d + 1.0, ps));
        }
    }
    if car.fx & GOLD != 0 {
        // scia d'oro: scintille che restano indietro e brillano
        for i in 0..10 {
            let k = 14.0 + i as f64 * 7.0 + (t * 40.0 + i as f64 * 3.0) % 7.0;
            let l = (h3(sd, i as f64, (t * 6.0).floor()) - 0.5) * 8.0;
            let Some(p) = at(k, l, 2.0 + h3(sd, i as f64, 1.0) * 6.0) else { continue };
            let tw = h3(sd, i as f64, (t * 10.0).floor()) > 0.5;
            let mut ps = vec![Prim::Dot(p.x, p.y, rgb(if tw { 0xfff2a8 } else { 0xffc533 }), 1.0)];
            if tw && p.s > 0.5 {
                ps.push(Prim::Dot(p.x + 1.0, p.y, rgb(0xffc533), 1.0));
                ps.push(Prim::Dot(p.x, p.y - 1.0, rgb(0xffc533), 1.0));
            }
            out.push(Item::fx(p.d, ps));
        }
    }
    if car.fx & FOCUS != 0 {
        // concentrazione: due nastri blu che ondeggiano dietro
        for side in [-1.0, 1.0] {
            let mut prev: Option<Proj> = None;
            for i in 0..12 {
                let k = 10.0 + i as f64 * 4.0;
                let l = side * 5.0 + (k * 0.2 - t * 9.0).sin() * 1.5;
                let Some(p) = at(k, l, 5.0) else { continue };
                if let Some(q) = prev {
                    let col = if i % 3 == 0 { 0x9fd0ff } else { 0x2b8fd6 };
                    let a = 1.0 - i as f64 / 12.0;
                    out.push(Item::fx((p.d + q.d) / 2.0, vec![Prim::Line(q.x, q.y, p.x, p.y, rgb(col), a, false)]));
                }
                prev = Some(p);
            }
        }
    }
    if car.fx & DRAFT != 0 {
        // scia dei compagni: raffiche bianche che corrono indietro sui fianchi
        for i in 0..4 {
            let ph = (t * 1.6 + i as f64 * 0.25) % 1.0;
            let side = if i % 2 == 0 { -9.0 } else { 9.0 };
            let z = 4.0 + i as f64;
            let (Some(a), Some(b)) = (at(-6.0 + ph * 30.0, side, z), at(2.0 + ph * 30.0, side, z)) else {
                continue;
            };
            let col = rgb(0xffffff);
            out.push(Item::fx((a.d + b.d) / 2.0, vec![Prim::Line(a.x, a.y, b.x, b.y, col, 0.7 * (1.0 - ph), false)]));
        }
    }
    if car.fx & SMOKE != 0 {
        // bloccaggio: sbuffi di fumo grigio che crescono e svaniscono
        for i in 0..4 {
            let ph = (t * 1.3 + i as f64 * 0.25) % 1.0;
            let Some(p) = at(10.0 + ph * 22.0, (h3(sd, i as f64, 3.0) - 0.5) * 6.0, 2.0 + ph * 8.0) else {
                continue;
            };
            let rr = (1.5 + ph * 5.0) * p.s.max(0.3);
            let col = rgb(if i % 2 == 0 { 0x9aa1ad } else { 0x6d7584 });
            out.push(Item::fx(p.d, vec![Prim::Ell(p.x, p.y, rr, rr * 0.8, col, 0.55 * (1.0 - ph))]));
        }
    }
    if car.fx & TYRES != 0 {
        // gomme calde: alone rosso sotto le ruote e scintille che saltano via
        for (k, l) in [(-9.0, -7.0), (-9.0, 7.0), (9.0, -7.0), (9.0, 7.0)] {
            let Some(p) = at(k, l, 0.5) else { continue };
            let fl = 0.7 + 0.2 * (t * 23.0 + k + l + sd).sin();
            let (rx, ry) = ((3.6 * p.s).max(1.0), (1.6 * p.s).max(1.0));
            let mut ps = vec![
                Prim::Ell(p.x, p.y, rx, ry, rgb(0xff3d1f), fl),
                Prim::Ell(p.x, p.y, rx * 0.5, ry * 0.5, rgb(0xffb13b), fl),
            ];
            let u = h3(sd, k + l, (t * 12.0).floor());
            if u > 0.6 {
                ps.push(Prim::Dot(p.x + (u - 0.8) * 10.0 * p.s, p.y - 1.0 - u * 2.0, rgb(0xffb13b), 1.0));
            }
            out.push(Item::fx(p.d - 0.5, ps));
        }
    }
    if car.fx & RITMO != 0 {
        // ritmo: fiamma dallo scarico, più lunga a ogni gradino
        let lv = if car.level < 0.34 {
            1
        } else if car.level < 0.67 {
            2
        } else {
            3
        };
        // un getto che si allunga col livello e tremola; la coda esce da dietro le ruote
        let fl = (t * 14.0 + sd).floor() as i64 % 2;
        let n = 4 + lv * 3 + fl;
        for j in 0..n {
            let u = j as f64 / n as f64;
            let Some(p) = at(13.0 + j as f64 * 4.0, 0.0, 5.0 + u * 3.0) else { continue };
            let r = (3.4 * (1.0 - u * 0.7) * p.s).max(0.8);
            let col = if u < 0.25 {
                0xfff3b0
            } else if u < 0.5 {
                0xffd54a
            } else if u < 0.8 {
                0xff9800
            } else {
                0xf4511e
            };
            let jit = if (j + fl) % 2 == 0 { 0.5 } else { -0.5 };
            out.push(Item::fx(p.d, vec![Prim::Ell(p.x, p.y + jit, r * 1.2, r, rgb(col), 1.0)]));
        }
    }
}

/// Gli effetti sopra la sagoma di ogni monoposto (dopo [`crate::draw::draw_all`]).
pub fn overlays(fr: &mut Frame, cars: &[FxCar], drawn: &[Drawn], t: f64) {
    for car in cars {
        let Some(d) = drawn.iter().find(|d| d.tag == car.tag) else { continue };
        over(fr, car, d, t);
    }
}

fn over(fr: &mut Frame, car: &FxCar, d: &Drawn, t: f64) {
    let s = d.s.max(0.2);
    let sd = car.seed as f64;
    let (x0, y0, x1, y1) = d.bounds();
    if x1 <= x0 {
        return;
    }
    let r = |v: f64| round(v) as i64;
    // da lontano (mezzo piccolo) niente scritte, bandiere e coriandoli a grandezza piena: si
    // vedrebbero come se fosse vicino
    let lontano = s < 0.4;
    if car.fx & YELLOW != 0 && !lontano {
        // bandiera gialla sventolata sopra, a destra del muso
        let (fx_, fy) = ((x1 - 3).min(fr.w as i64 - 12), y0 - 1);
        fr.rect(fx_, fy - 10, 1, 12, rgb(0x2a2d33));
        for j in 0..5 {
            let wv = r((t * 10.0 + j as f64).sin());
            fr.rect(fx_ + 1 + j * 2, fy - 10 + wv, 2, 5, rgb(if j % 2 == 0 { 0xffd54a } else { 0xf2c230 }));
        }
    }
    if car.fx & PLAN != 0 && !lontano {
        // piano fatto: coriandoli in proporzione
        let n = 6 + (car.plan.clamp(0.0, 1.0) * 22.0) as i64;
        const COL: [u32; 5] = [0xe53935, 0xffd54a, 0x2b8fd6, 0x1f9d55, 0xa36bff];
        let wdt = (x1 - x0 + 16) as f64;
        for i in 0..n {
            let ph = (t * 0.6 + h3(sd, i as f64, 5.0)) % 1.0;
            let x = x0 as f64 - 8.0 + h3(sd, i as f64, 7.0) * wdt + (t * 4.0 + i as f64).sin() * 2.0;
            let y = y0 as f64 - 18.0 + ph * ((y1 - y0) as f64 + 18.0);
            let c = rgb(COL[i as usize % 5]);
            fr.put(r(x), r(y), c);
            if (i + (t * 8.0) as i64) % 2 == 0 {
                fr.put(r(x) + 1, r(y), c);
            }
        }
    }
    if car.fx & PB != 0 && !lontano {
        // record: raggiera e «PB» in un cartellino giallo
        let (cx, cy) = ((x0 + x1) / 2, y0 - 12);
        for k in 0..8 {
            let a = k as f64 / 8.0 * std::f64::consts::TAU + t * 1.5;
            let (r0, r1) = (9.0, 13.0 + (t * 6.0 + k as f64).sin() * 1.5);
            fr.line(
                cx as f64 + a.cos() * r0,
                cy as f64 + a.sin() * r0 * 0.6,
                cx as f64 + a.cos() * r1,
                cy as f64 + a.sin() * r1 * 0.6,
                rgb(0xffd54a),
                0.9,
                false,
            );
        }
        let tw = text_w("PB", 1);
        fr.rect(cx - tw / 2 - 3, cy - 4, tw + 6, 9, rgb(0x0d0f14));
        fr.rect(cx - tw / 2 - 2, cy - 3, tw + 4, 7, rgb(0xffd54a));
        fr.text("PB", cx - tw / 2, cy - 2, rgb(0x0d0f14), 1);
    }
    for (bit, txt, col) in [(UP, "+1", 0x1f9d55), (DOWN, "-1", 0xe53935)] {
        if car.fx & bit != 0 && !lontano {
            // sorpasso: la scritta sale e svanisce; resta dentro il quadro
            let ph = (t * 0.7) % 1.0;
            let sc = if s > 0.9 { 2 } else { 1 };
            let tw = text_w(txt, sc);
            let x = if x1 + 2 + tw + 2 <= fr.w as i64 { x1 + 2 } else { x0 - tw - 4 };
            let y = (y0 - r(ph * 10.0)).max(3);
            fr.rect_a(x - 2, y - 2, tw + 4, 5 * sc + 4, rgb(0x0d0f14), 1.0 - ph * 0.6);
            fr.text(txt, x, y, rgb(col), sc);
        }
    }
    if car.zap {
        // cortocircuito: archi azzurri che saltano attorno alla sagoma
        let step = (t * 12.0).floor();
        for k in 0..3 {
            let u = h3(sd, k as f64, step);
            let (mut x, mut y) =
                (x0 as f64 + u * (x1 - x0) as f64, y0 as f64 + h3(sd, k as f64, step + 9.0) * (y1 - y0) as f64);
            for j in 0..6 {
                // archi grandi quanto il mezzo (da lontano piccoli anche loro)
                let nx = x + (h3(sd, (k * 7 + j) as f64, step) - 0.5) * 8.0 * s.min(1.0);
                let ny = y + (h3(sd, (k * 5 + j) as f64, step + 3.0) - 0.5) * 6.0 * s.min(1.0);
                fr.line(x, y, nx, ny, rgb(if j % 2 == 0 { 0x8fd8ff } else { 0xffffff }), 1.0, false);
                x = nx;
                y = ny;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regole_come_prima() {
        let all = RITMO | TYRES | FOCUS | SMOKE | DRAFT | YELLOW | PLAN | PB | GOLD;
        assert_eq!(gate(all, true, false, false, false), all);
        // il paracadute spegne fiamme, nastri e scia
        assert_eq!(gate(all, true, false, true, false) & (RITMO | FOCUS | DRAFT), 0);
        // fermi: niente effetti di corsa, ma il fumo e la bandiera restano
        assert_eq!(gate(all, false, false, false, false), SMOKE | YELLOW);
        // ai box niente
        assert_eq!(gate(all, false, true, false, false), 0);
        // il cortocircuito alza la bandiera anche ai box
        assert_eq!(gate(0, false, true, false, true), YELLOW);
    }

    #[test]
    fn sfarfallio() {
        assert!(zap_shade(0.05, 0) > 0.0);
        assert_eq!(zap_shade(0.3, 0), 0.0);
    }
}
